import type {
	AgentHarnessOptions,
	AgentLoopConfig,
	AgentMessage,
	AgentTool,
	AssistantMessage,
	ExecutionEnv,
	Model,
	PendingSessionWrite,
	PromptTemplate,
	QueueMode,
	Session,
	Skill,
	ThinkingLevel,
	UserMessage,
} from "../agent-core/types.js";
import { runAgentLoop } from "../agent-loop/agent-loop.js";
import { convertToLlm } from "./messages.js";
import { AgentHarnessError, toError } from "../agent-core/types.js";
import {
	cloneStreamOptions,
	createUserMessage,
	normalizeHookError,
	type AgentHarnessHandler,
	type AgentHarnessTurnState,
} from "./agent-harness-utils.js";
import {
	emitHook,
	emitQueueUpdate,
} from "../harness-output-stream/agent-harness-events.js";
import {
	createContext,
	createStreamFn,
	emitRunFailure,
	flushPendingSessionWrites,
	handleAgentEvent,
} from "../harness-output-stream/agent-harness-loop.js";

export async function createTurnState<
	TSkill extends Skill = Skill,
	TPromptTemplate extends PromptTemplate = PromptTemplate,
	TTool extends AgentTool = AgentTool,
>(
	session: Session,
	env: ExecutionEnv,
	model: Model<any>,
	thinkingLevel: ThinkingLevel,
	tools: Map<string, TTool>,
	activeToolNames: string[],
	streamOptions: AgentHarnessOptions["streamOptions"],
	systemPromptConfig: AgentHarnessOptions<TSkill, TPromptTemplate, TTool>["systemPrompt"],
	resources: AgentHarnessOptions<TSkill, TPromptTemplate, TTool>["resources"],
): Promise<AgentHarnessTurnState<TSkill, TPromptTemplate, TTool>> {
	const context = await session.buildContext();
	const currentResources = { skills: resources?.skills?.slice(), promptTemplates: resources?.promptTemplates?.slice() };
	const sessionMetadata = await session.getMetadata();
	const allTools = [...tools.values()];
	const activeTools = activeToolNames
		.map((name) => tools.get(name))
		.filter((tool): tool is TTool => tool !== undefined);
	let systemPrompt = "You are a helpful assistant.";
	if (typeof systemPromptConfig === "string") {
		systemPrompt = systemPromptConfig;
	} else if (systemPromptConfig) {
		systemPrompt = await systemPromptConfig({
			env,
			session,
			model,
			thinkingLevel,
			activeTools,
			resources: currentResources,
		});
	}
	return {
		messages: context.messages,
		resources: currentResources,
		streamOptions: cloneStreamOptions(streamOptions),
		sessionId: sessionMetadata.id,
		systemPrompt,
		model,
		thinkingLevel,
		tools: allTools,
		activeTools,
	};
}

export async function executeTurn<
	TSkill extends Skill = Skill,
	TPromptTemplate extends PromptTemplate = PromptTemplate,
	TTool extends AgentTool = AgentTool,
>(
	session: Session,
	handlers: Map<string, Set<AgentHarnessHandler>>,
	pendingWrites: PendingSessionWrite[],
	steerQueue: UserMessage[],
	followUpQueue: UserMessage[],
	nextTurnQueue: AgentMessage[],
	steeringMode: QueueMode,
	followUpMode: QueueMode,
	getApiKeyAndHeaders: undefined | ((model: Model<any>) => Promise<{ apiKey?: string; headers?: Record<string, string> } | undefined>),
	setPhase: (phase: "idle" | "turn" | "compaction" | "branch_summary") => void,
	setAbortController: (ac: AbortController | undefined) => void,
	turnState: AgentHarnessTurnState<TSkill, TPromptTemplate, TTool>,
	text: string,
	getLatestTurnState?: () => Promise<AgentHarnessTurnState<TSkill, TPromptTemplate, TTool>>,
): Promise<AssistantMessage> {
	let activeTurnState = turnState;
	let messages: AgentMessage[] = [createUserMessage(text)];
	if (nextTurnQueue.length > 0) {
		const queuedMessages = nextTurnQueue.splice(0);
		try {
			await emitQueueUpdate<TSkill, TPromptTemplate>(handlers, steerQueue, followUpQueue, nextTurnQueue);
		} catch (error) {
			nextTurnQueue.unshift(...queuedMessages);
			throw normalizeHookError(error);
		}
		messages = [...queuedMessages, messages[0]!];
	}

	const beforeResult = await emitHook(handlers, {
		type: "before_agent_start",
		prompt: text,
		systemPrompt: turnState.systemPrompt,
		resources: turnState.resources,
	});
	if (beforeResult?.messages) messages = [...messages, ...beforeResult.messages];

	const abortController = new AbortController();
	const getTurnState = () => activeTurnState;
	const setTurnState = (nextState: AgentHarnessTurnState<TSkill, TPromptTemplate, TTool>) => {
		activeTurnState = nextState;
	};
	setAbortController(abortController);

	const drainQueuedMessages = async (queue: AgentMessage[], mode: QueueMode): Promise<AgentMessage[]> => {
		const drained = mode === "all" ? queue.splice(0) : queue.splice(0, 1);
		if (drained.length === 0) return drained;
		try {
			await emitQueueUpdate<TSkill, TPromptTemplate>(handlers, steerQueue, followUpQueue, nextTurnQueue);
			return drained;
		} catch (error) {
			queue.unshift(...drained);
			throw normalizeHookError(error);
		}
	};

	const loopConfig: AgentLoopConfig = {
		model: turnState.model,
		reasoning: (turnState.thinkingLevel as string) === "off" ? undefined : (turnState.thinkingLevel as any),
		convertToLlm,
		transformContext: async (msgs: AgentMessage[]) => {
			const res = await emitHook(handlers, {
				type: "context",
				messages: [...msgs],
				thinkingLevel: turnState.thinkingLevel as any,
				model: turnState.model,
			});
			return res?.messages ?? msgs;
		},
		beforeToolCall: async ({ assistantMessage, toolCall, args }) => {
			const res = (await emitHook(handlers, {
				type: "tool_call",
				toolCallId: toolCall.id,
				toolName: toolCall.name,
				input: (args || {}) as Record<string, unknown>,
				name: toolCall.name,
				args: (args || {}) as Record<string, unknown>,
				message: assistantMessage,
			} as any)) as any;
			return res ? { block: res.block, reason: res.reason } : undefined;
		},
		afterToolCall: async ({ assistantMessage, toolCall, args, result, isError }) => {
			const patch = (await emitHook(handlers, {
				type: "tool_result",
				toolCallId: toolCall.id,
				toolName: toolCall.name,
				input: (args || {}) as Record<string, unknown>,
				name: toolCall.name,
				args: (args || {}) as Record<string, unknown>,
				message: {
					role: "toolResult",
					toolCallId: toolCall.id,
					toolName: toolCall.name,
					content: result.content,
					isError,
					timestamp: Date.now(),
				},
			} as any)) as any;
			return patch ? { content: patch.content, details: patch.details, isError: patch.isError, terminate: patch.terminate } : undefined;
		},
		prepareNextTurn: async () => {
			await flushPendingSessionWrites(session, pendingWrites);
			const nextState = getLatestTurnState
				? await getLatestTurnState()
				: await createTurnState(
						session,
						activeTurnState as any,
						activeTurnState.model,
						activeTurnState.thinkingLevel,
						new Map(activeTurnState.tools.map((t) => [t.name, t as TTool])),
						activeTurnState.activeTools.map((t) => t.name),
						activeTurnState.streamOptions,
						undefined,
						activeTurnState.resources,
					);
			setTurnState(nextState);
			return { context: createContext(nextState), model: nextState.model, thinkingLevel: nextState.thinkingLevel };
		},
		getSteeringMessages: async () => drainQueuedMessages(steerQueue, steeringMode),
		getFollowUpMessages: async () => drainQueuedMessages(followUpQueue, followUpMode),
	};

	const runResultPromise = (async () => {
		try {
			return await runAgentLoop(
				messages,
				createContext(turnState, beforeResult?.systemPrompt),
				loopConfig,
				(event) => handleAgentEvent(session, handlers, pendingWrites, nextTurnQueue, setPhase, event, abortController.signal),
				abortController.signal,
				createStreamFn(handlers, getApiKeyAndHeaders, getTurnState),
			);
		} catch (error) {
			try {
				return await emitRunFailure(session, handlers, pendingWrites, nextTurnQueue, setPhase, activeTurnState.model, error, abortController.signal.aborted, abortController.signal);
			} catch (failureError) {
				const cause = new AggregateError([toError(error), toError(failureError)], "Agent run failed and failure reporting failed");
				throw new AgentHarnessError("unknown", cause.message, cause);
			}
		}
	})();

	try {
		const newMessages = await runResultPromise;
		for (let i = newMessages.length - 1; i >= 0; i--) {
			const message = newMessages[i]!;
			if (message.role === "assistant") return message;
		}
		throw new AgentHarnessError("invalid_state", "AgentHarness prompt completed without an assistant message");
	} finally {
		try {
			await flushPendingSessionWrites(session, pendingWrites);
		} finally {
			setAbortController(undefined);
		}
	}
}
