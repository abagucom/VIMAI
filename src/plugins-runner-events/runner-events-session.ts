import type { AgentMessage } from "../plugins-tool-view/index.js";
import type { RunnerEmitEvent, RunnerEmitResult, SessionBeforeEventResult } from "../plugins-runner-core/runner-types.js";
import type {
	ContextEvent,
	ContextEventResult,
	Extension,
	ExtensionContext,
	ExtensionError,
	InputEvent,
	InputEventResult,
	InputSource,
	MessageEndEvent,
	MessageEndEventResult,
	ResourcesDiscoverEvent,
	ResourcesDiscoverResult,
} from "../plugins-tool-view/index.js";

export async function emitGenericEvent<TEvent extends RunnerEmitEvent>(
	extensions: Extension[],
	event: TEvent,
	ctx: ExtensionContext,
	emitError: (err: ExtensionError) => void,
): Promise<RunnerEmitResult<TEvent>> {
	let result: SessionBeforeEventResult | undefined;

	for (const ext of extensions) {
		const handlers = ext.handlers.get((event as any).type);
		if (!handlers || handlers.length === 0) continue;

		for (const handler of handlers) {
			{
				const handlerResult = await handler(event, ctx);

				const evtType = (event as any).type;
				if (
					(evtType === "session_before_switch" ||
						evtType === "session_before_fork" ||
						evtType === "session_before_compact" ||
						evtType === "session_before_tree") &&
					handlerResult
				) {
					result = handlerResult as SessionBeforeEventResult;
					if (result.cancel) {
						return result as RunnerEmitResult<TEvent>;
					}
				}
			}
		}
	}

	return result as RunnerEmitResult<TEvent>;
}

export async function emitMessageEndEvent(
	extensions: Extension[],
	event: MessageEndEvent,
	ctx: ExtensionContext,
	emitError: (err: ExtensionError) => void,
): Promise<AgentMessage | undefined> {
	let currentMessage = event.message;
	let modified = false;

	for (const ext of extensions) {
		const handlers = ext.handlers.get("message_end");
		if (!handlers || handlers.length === 0) continue;

		for (const handler of handlers) {
			{
				const currentEvent: MessageEndEvent = { ...event, message: currentMessage };
				const handlerResult = (await handler(currentEvent, ctx)) as MessageEndEventResult | undefined;
				if (!handlerResult?.message) continue;

				if (handlerResult.message.role !== currentMessage.role) {
					emitError({
						extensionPath: ext.path,
						event: "message_end",
						error: "message_end handlers must return a message with the same role",
					});
					continue;
				}

				currentMessage = handlerResult.message;
				modified = true;
			}
		}
	}

	return modified ? currentMessage : undefined;
}

export async function emitContextEvent(
	extensions: Extension[],
	messages: AgentMessage[],
	ctx: ExtensionContext,
	emitError: (err: ExtensionError) => void,
): Promise<AgentMessage[]> {
	let currentMessages = structuredClone(messages);

	for (const ext of extensions) {
		const handlers = ext.handlers.get("context");
		if (!handlers || handlers.length === 0) continue;

		for (const handler of handlers) {
			{
				const event: ContextEvent = { type: "context_query" as const, input: currentMessages };
				const handlerResult = await handler(event, ctx);

				if (handlerResult && (handlerResult as ContextEventResult).messages) {
					currentMessages = (handlerResult as ContextEventResult).messages!;
				}
			}
		}
	}

	return currentMessages;
}

export async function emitResourcesDiscoverEvent(
	extensions: Extension[],
	cwd: string,
	reason: ResourcesDiscoverEvent["reason"],
	ctx: ExtensionContext,
	emitError: (err: ExtensionError) => void,
): Promise<{
	skillPaths: Array<{ path: string; extensionPath: string }>;
	promptPaths: Array<{ path: string; extensionPath: string }>;
	themePaths: Array<{ path: string; extensionPath: string }>;
}> {
	const skillPaths: Array<{ path: string; extensionPath: string }> = [];
	const promptPaths: Array<{ path: string; extensionPath: string }> = [];
	const themePaths: Array<{ path: string; extensionPath: string }> = [];

	for (const ext of extensions) {
		const handlers = ext.handlers.get("resources_discover");
		if (!handlers || handlers.length === 0) continue;

		for (const handler of handlers) {
			{
				const event: ResourcesDiscoverEvent = { type: "resources_discover", cwd, reason };
				const handlerResult = await handler(event, ctx);
				const result = handlerResult as ResourcesDiscoverResult | undefined;

				if (result?.skillPaths?.length) {
					skillPaths.push(...result.skillPaths.map((path) => ({ path, extensionPath: ext.path })));
				}
				if (result?.promptPaths?.length) {
					promptPaths.push(...result.promptPaths.map((path) => ({ path, extensionPath: ext.path })));
				}
				if (result?.themePaths?.length) {
					themePaths.push(...result.themePaths.map((path) => ({ path, extensionPath: ext.path })));
				}
			}
		}
	}

	return { skillPaths, promptPaths, themePaths };
}

export async function emitInputEvent(
	extensions: Extension[],
	text: string,
	source: InputSource,
	ctx: ExtensionContext,
	emitError: (err: ExtensionError) => void,
): Promise<InputEventResult> {
	let currentText = text;

	for (const ext of extensions) {
		for (const handler of ext.handlers.get("input") ?? []) {
			{
				const event: InputEvent = { type: "input", text: currentText, source };
				const result = (await handler(event, ctx)) as InputEventResult | undefined;
				if (result?.action === "handled") return result;
				if (result?.action === "transform") {
					currentText = result.text;
				}
			}
		}
	}
	return currentText !== text
		? { action: "transform", text: currentText }
		: { action: "continue" };
}
