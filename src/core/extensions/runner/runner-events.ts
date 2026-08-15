import type { ImageContent } from "@earendil-works/vimai-ai";
import type { BuildSystemPromptOptions } from "../../system-prompt.js";
import type { BeforeAgentStartCombinedResult } from "./runner-types.js";
import type {
	BeforeAgentStartEvent,
	BeforeAgentStartEventResult,
	BeforeProviderRequestEvent,
	Extension,
	ExtensionContext,
	ExtensionError,
	ToolCallEvent,
	ToolCallEventResult,
	ToolResultEvent,
	ToolResultEventResult,
	UserBashEvent,
	UserBashEventResult,
} from "../types/types.js";

export * from "./runner-events-session.js";

export async function emitToolResultEvent(
	extensions: Extension[],
	event: ToolResultEvent,
	ctx: ExtensionContext,
	emitError: (err: ExtensionError) => void,
): Promise<ToolResultEventResult | undefined> {
	const currentEvent: ToolResultEvent = { ...event };
	let modified = false;

	for (const ext of extensions) {
		const handlers = ext.handlers.get("tool_result");
		if (!handlers || handlers.length === 0) continue;

		for (const handler of handlers) {
			try {
				const handlerResult = (await handler(currentEvent, ctx)) as ToolResultEventResult | undefined;
				if (!handlerResult) continue;

				if (handlerResult.content !== undefined) {
					currentEvent.content = handlerResult.content;
					modified = true;
				}
				if (handlerResult.details !== undefined) {
					currentEvent.details = handlerResult.details;
					modified = true;
				}
				if (handlerResult.isError !== undefined) {
					currentEvent.isError = handlerResult.isError;
					modified = true;
				}
			} catch (err) {
				const message = err instanceof Error ? err.message : String(err);
				const stack = err instanceof Error ? err.stack : undefined;
				emitError({ extensionPath: ext.path, event: "tool_result", error: message, stack });
			}
		}
	}

	if (!modified) return undefined;
	return { content: currentEvent.content, details: currentEvent.details, isError: currentEvent.isError };
}

export async function emitToolCallEvent(
	extensions: Extension[],
	event: ToolCallEvent,
	ctx: ExtensionContext,
): Promise<ToolCallEventResult | undefined> {
	let result: ToolCallEventResult | undefined;

	for (const ext of extensions) {
		const handlers = ext.handlers.get("tool_call");
		if (!handlers || handlers.length === 0) continue;

		for (const handler of handlers) {
			const handlerResult = await handler(event, ctx);
			if (handlerResult) {
				result = handlerResult as ToolCallEventResult;
				if (result.block) return result;
			}
		}
	}
	return result;
}

export async function emitUserBashEvent(
	extensions: Extension[],
	event: UserBashEvent,
	ctx: ExtensionContext,
	emitError: (err: ExtensionError) => void,
): Promise<UserBashEventResult | undefined> {
	for (const ext of extensions) {
		const handlers = ext.handlers.get("user_bash");
		if (!handlers || handlers.length === 0) continue;

		for (const handler of handlers) {
			try {
				const handlerResult = await handler(event, ctx);
				if (handlerResult) return handlerResult as UserBashEventResult;
			} catch (err) {
				const message = err instanceof Error ? err.message : String(err);
				const stack = err instanceof Error ? err.stack : undefined;
				emitError({ extensionPath: ext.path, event: "user_bash", error: message, stack });
			}
		}
	}
	return undefined;
}

export async function emitBeforeProviderRequestEvent(
	extensions: Extension[],
	payload: unknown,
	ctx: ExtensionContext,
	emitError: (err: ExtensionError) => void,
): Promise<unknown> {
	let currentPayload = payload;

	for (const ext of extensions) {
		const handlers = ext.handlers.get("before_provider_request");
		if (!handlers || handlers.length === 0) continue;

		for (const handler of handlers) {
			try {
				const event: BeforeProviderRequestEvent = {
					type: "before_provider_request",
					payload: currentPayload,
				};
				const handlerResult = await handler(event, ctx);
				if (handlerResult !== undefined) {
					currentPayload = handlerResult;
				}
			} catch (err) {
				const message = err instanceof Error ? err.message : String(err);
				const stack = err instanceof Error ? err.stack : undefined;
				emitError({ extensionPath: ext.path, event: "before_provider_request", error: message, stack });
			}
		}
	}

	return currentPayload;
}

export async function emitBeforeAgentStartEvent(
	extensions: Extension[],
	prompt: string,
	images: ImageContent[] | undefined,
	systemPrompt: string,
	systemPromptOptions: BuildSystemPromptOptions,
	createContextWithSystemPrompt: (sysPromptGetter: () => string) => ExtensionContext,
	emitError: (err: ExtensionError) => void,
): Promise<BeforeAgentStartCombinedResult | undefined> {
	let currentSystemPrompt = systemPrompt;
	const ctx = createContextWithSystemPrompt(() => currentSystemPrompt);
	const messages: NonNullable<BeforeAgentStartEventResult["message"]>[] = [];
	let systemPromptModified = false;

	for (const ext of extensions) {
		const handlers = ext.handlers.get("before_agent_start");
		if (!handlers || handlers.length === 0) continue;

		for (const handler of handlers) {
			try {
				const event: BeforeAgentStartEvent = {
					type: "before_agent_start",
					prompt,
					images,
					systemPrompt: currentSystemPrompt,
					systemPromptOptions,
				};
				const handlerResult = await handler(event, ctx);

				if (handlerResult) {
					const result = handlerResult as BeforeAgentStartEventResult;
					if (result.message) {
						messages.push(result.message);
					}
					if (result.systemPrompt !== undefined) {
						currentSystemPrompt = result.systemPrompt;
						systemPromptModified = true;
					}
				}
			} catch (err) {
				const message = err instanceof Error ? err.message : String(err);
				const stack = err instanceof Error ? err.stack : undefined;
				emitError({ extensionPath: ext.path, event: "before_agent_start", error: message, stack });
			}
		}
	}

	if (messages.length > 0 || systemPromptModified) {
		return {
			messages: messages.length > 0 ? messages : undefined,
			systemPrompt: systemPromptModified ? currentSystemPrompt : undefined,
		};
	}

	return undefined;
}
