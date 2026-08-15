import type {
	AgentContext,
	AgentEvent,
	AgentHarnessOptions,
	AgentHarnessStreamOptions,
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
	StreamFn,
	ThinkingLevel,
	UserMessage,
} from "./types.js";
import { streamSimple } from "@earendil-works/vimai-ai";
import { runAgentLoop } from "../agent-loop.js";
import { convertToLlm } from "./messages.js";
import { AgentHarnessError, toError } from "./types.js";
import {
	applyStreamOptionsPatch,
	cloneStreamOptions,
	createFailureMessage,
	createUserMessage,
	mergeHeaders,
	normalizeHookError,
	type AgentHarnessHandler,
	type AgentHarnessTurnState,
} from "./agent-harness-utils.js";
import {
	emitAny,
	emitBeforeProviderPayload,
	emitBeforeProviderRequest,
	emitHook,
	emitOwn,
	emitQueueUpdate,
} from "./agent-harness-events.js";

export function createContext<
	TSkill extends Skill = Skill,
	TPromptTemplate extends PromptTemplate = PromptTemplate,
	TTool extends AgentTool = AgentTool,
>(
	turnState: AgentHarnessTurnState<TSkill, TPromptTemplate, TTool>,
	systemPrompt?: string,
): AgentContext {
	return {
		systemPrompt: systemPrompt ?? turnState.systemPrompt,
		messages: turnState.messages.slice(),
		tools: turnState.activeTools.slice(),
	};
}

export function createStreamFn<
	TSkill extends Skill = Skill,
	TPromptTemplate extends PromptTemplate = PromptTemplate,
	TTool extends AgentTool = AgentTool,
>(
	handlers: Map<string, Set<AgentHarnessHandler>>,
	getApiKeyAndHeaders: undefined | ((model: Model<any>) => Promise<{ apiKey?: string; headers?: Record<string, string> } | undefined>),
	getTurnState: () => AgentHarnessTurnState<TSkill, TPromptTemplate, TTool>,
): StreamFn {
	return async (model: Model<any>, context: any, options?: any) => {
		const turnState = getTurnState();
		const auth = await getApiKeyAndHeaders?.(model);
		const snapshotOptions: AgentHarnessStreamOptions = {
			...turnState.streamOptions,
			headers: mergeHeaders(turnState.streamOptions.headers, auth?.headers),
		};
		const requestOptions = await emitBeforeProviderRequest(handlers, model, turnState.sessionId, snapshotOptions);
		return streamSimple(model, { systemPrompt: context.systemPrompt, messages: convertToLlm(context.messages), tools: context.tools }, {
			cacheRetention: requestOptions.cacheRetention,
			headers: requestOptions.headers,
			maxRetries: requestOptions.maxRetries,
			maxRetryDelayMs: requestOptions.maxRetryDelayMs,
			metadata: requestOptions.metadata,
			onPayload: async (payload: unknown) => await emitBeforeProviderPayload(handlers, model, payload),
			onResponse: async (response: unknown) => {
				await emitOwn<TSkill, TPromptTemplate>(handlers, { type: "after_provider_response", response }, options?.signal);
			},
			reasoning: options?.reasoning,
			signal: options?.signal,
			sessionId: turnState.sessionId,
			timeoutMs: requestOptions.timeoutMs,
			transport: requestOptions.transport,
			apiKey: auth?.apiKey,
		});
	};
}

export async function flushPendingSessionWrites(
	session: Session,
	pendingWrites: PendingSessionWrite[],
): Promise<void> {
	while (pendingWrites.length > 0) {
		const write = pendingWrites[0]!;
		if (write.type === "message") await session.appendMessage(write.message);
		else if (write.type === "model_change") await session.setModel({ provider: write.provider, modelId: write.modelId });
		else if (write.type === "thinking_level_change") await session.appendCustomEntry("thinking_level_change", { thinkingLevel: write.thinkingLevel });
		else if (write.type === "custom") await session.appendCustomEntry(write.customType, write.data);
		else if (write.type === "custom_message") await session.appendCustomMessageEntry(write.customType, write.content, write.display, write.details);
		else if (write.type === "label") await session.setLabel(write.targetId, write.label);
		else if (write.type === "session_info") await session.appendCustomEntry("session_info", { name: write.name ?? "" });
		else if (write.type === "leaf") await session.getStorage().setLeafId(write.targetId);
		pendingWrites.shift();
	}
}

export async function handleAgentEvent<TSkill extends Skill, TPromptTemplate extends PromptTemplate>(
	session: Session,
	handlers: Map<string, Set<AgentHarnessHandler>>,
	pendingWrites: PendingSessionWrite[],
	nextTurnQueue: AgentMessage[],
	setPhase: (phase: "idle" | "turn" | "compaction" | "branch_summary") => void,
	event: AgentEvent,
	signal?: AbortSignal,
): Promise<void> {
	if (event.type === "message_end") {
		await session.appendMessage(event.message);
		await emitAny(handlers, event, signal);
		return;
	}
	if (event.type === "turn_end") {
		let eventError: unknown;
		try { await emitAny(handlers, event, signal); } catch (error) { eventError = error; }
		const hadPendingMutations = pendingWrites.length > 0;
		await flushPendingSessionWrites(session, pendingWrites);
		if (eventError) throw eventError;
		await emitOwn<TSkill, TPromptTemplate>(handlers, { type: "save_point", hadPendingMutations });
		return;
	}
	if (event.type === "agent_end") {
		await flushPendingSessionWrites(session, pendingWrites);
		setPhase("idle");
		await emitAny(handlers, event, signal);
		await emitOwn<TSkill, TPromptTemplate>(handlers, { type: "settled", nextTurnCount: nextTurnQueue.length }, signal);
		return;
	}
	await emitAny(handlers, event, signal);
}

export async function emitRunFailure<TSkill extends Skill, TPromptTemplate extends PromptTemplate>(
	session: Session,
	handlers: Map<string, Set<AgentHarnessHandler>>,
	pendingWrites: PendingSessionWrite[],
	nextTurnQueue: AgentMessage[],
	setPhase: (phase: "idle" | "turn" | "compaction" | "branch_summary") => void,
	model: Model<any>,
	error: unknown,
	aborted: boolean,
	signal: AbortSignal,
): Promise<AgentMessage[]> {
	const failureMessage = createFailureMessage(model, error, aborted);
	const handle = (e: AgentEvent) => handleAgentEvent(session, handlers, pendingWrites, nextTurnQueue, setPhase, e, signal);
	await handle({ type: "message_start", message: failureMessage });
	await handle({ type: "message_end", message: failureMessage });
	await handle({ type: "turn_end", message: failureMessage, toolResults: [] });
	await handle({ type: "agent_end", messages: [failureMessage] });
	return [failureMessage];
}
