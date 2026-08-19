import type { Model, PromptTemplate, Skill } from "../agent-core/types.js";
import type {
	AgentHarnessEvent,
	AgentHarnessEventResultMap,
	AgentHarnessOwnEvent,
	AgentHarnessStreamOptions,
	AgentMessage,
	UserMessage,
} from "../agent-core/types.js";
import {
	applyStreamOptionsPatch,
	cloneStreamOptions,
	normalizeHookError,
	SUBSCRIBER_EVENT_TYPE,
	type AgentHarnessHandler,
} from "../harness-output-text/agent-harness-utils.js";

export async function emitOwn<TSkill extends Skill, TPromptTemplate extends PromptTemplate>(
	handlers: Map<string, Set<AgentHarnessHandler>>,
	event: AgentHarnessOwnEvent<TSkill, TPromptTemplate>,
	signal?: AbortSignal,
): Promise<void> {
	for (const listener of handlers.get(SUBSCRIBER_EVENT_TYPE) ?? []) {
		try {
			await listener(event, signal);
		} catch (error) {
			throw normalizeHookError(error);
		}
	}
}

export async function emitAny<TSkill extends Skill, TPromptTemplate extends PromptTemplate>(
	handlers: Map<string, Set<AgentHarnessHandler>>,
	event: AgentHarnessEvent<TSkill, TPromptTemplate>,
	signal?: AbortSignal,
): Promise<void> {
	for (const listener of handlers.get(SUBSCRIBER_EVENT_TYPE) ?? []) {
		try {
			await listener(event, signal);
		} catch (error) {
			throw normalizeHookError(error);
		}
	}
}

export async function emitHook<TType extends keyof AgentHarnessEventResultMap>(
	handlers: Map<string, Set<AgentHarnessHandler>>,
	event: Extract<AgentHarnessOwnEvent, { type: TType }>,
): Promise<AgentHarnessEventResultMap[TType] | undefined> {
	const registered = handlers.get(String(event.type));
	if (!registered || registered.size === 0) return undefined;
	let lastResult: AgentHarnessEventResultMap[TType] | undefined;
	for (const handler of registered) {
		try {
			const result = await handler(event);
			if (result !== undefined) {
				lastResult = result;
			}
		} catch (error) {
			throw normalizeHookError(error);
		}
	}
	return lastResult;
}

export async function emitBeforeProviderRequest(
	handlers: Map<string, Set<AgentHarnessHandler>>,
	model: Model<any>,
	sessionId: string,
	streamOptions: AgentHarnessStreamOptions,
): Promise<AgentHarnessStreamOptions> {
	const registered = handlers.get("before_provider_request");
	let current = cloneStreamOptions(streamOptions);
	if (!registered || registered.size === 0) return current;
	for (const handler of registered) {
		try {
			const result = await handler({
				type: "before_provider_request",
				model,
				sessionId,
				streamOptions: cloneStreamOptions(current),
			});
			if (result?.streamOptions) {
				current = applyStreamOptionsPatch(current, result.streamOptions);
			}
		} catch (error) {
			throw normalizeHookError(error);
		}
	}
	return current;
}

export async function emitBeforeProviderPayload(
	handlers: Map<string, Set<AgentHarnessHandler>>,
	model: Model<any>,
	payload: unknown,
): Promise<unknown> {
	const registered = handlers.get("before_provider_payload");
	let current = payload;
	if (!registered || registered.size === 0) return current;
	for (const handler of registered) {
		try {
			const result = await handler({ type: "before_provider_payload", model, payload: current });
			if (result !== undefined) {
				current = result.payload;
			}
		} catch (error) {
			throw normalizeHookError(error);
		}
	}
	return current;
}

export async function emitQueueUpdate<TSkill extends Skill, TPromptTemplate extends PromptTemplate>(
	handlers: Map<string, Set<AgentHarnessHandler>>,
	steerQueue: UserMessage[],
	followUpQueue: UserMessage[],
	nextTurnQueue: AgentMessage[],
): Promise<void> {
	await emitOwn(handlers, {
		type: "queue_update",
		steer: [...steerQueue],
		followUp: [...followUpQueue],
		nextTurn: [...nextTurnQueue],
	});
}
