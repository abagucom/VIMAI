import type { AgentMessage } from "@earendil-works/vimai-agent-core";
import type { Model } from "@earendil-works/vimai-ai";
import type { KeyId } from "@earendil-works/vimai-tui";
import type { ResourceDiagnostic } from '../../packages/ai/src/utils-helpers/diagnostics.js';
import type { KeybindingsConfig } from '../../packages/tui/src/keyboard-matchers/keybindings.js';
import type { ModelRegistry } from '../ai-core4/model-registry.js';
import type { SessionManager } from '../session-core8/session-manager.js';
import type { BuildSystemPromptOptions } from '../../packages/agent/src/harness-prompts/system-prompt.js';
import { resolveRegisteredCommands } from "../plugins-core10/runner-commands.js";
import {
	emitBeforeAgentStartEvent, emitBeforeProviderRequestEvent, emitContextEvent, emitGenericEvent,
	emitInputEvent, emitMessageEndEvent, emitResourcesDiscoverEvent, emitToolCallEvent, emitToolResultEvent, emitUserBashEvent,
} from "../plugins-core10/runner-events.js";
import { resolveShortcuts } from "./runner-shortcuts.js";
import {
	noOpUIContext, type BeforeAgentStartCombinedResult, type ExtensionErrorListener, type ForkHandler,
	type NavigateTreeHandler, type NewSessionHandler, type ReloadHandler, type RunnerEmitEvent,
	type RunnerEmitResult, type ShutdownHandler, type SwitchSessionHandler,
} from "./runner-types.js";
import type {
	CompactOptions, ContextUsage, Extension, ExtensionActions, ExtensionCommandContext,
	ExtensionCommandContextActions, ExtensionContext, ExtensionContextActions, ExtensionError,
	ExtensionFlag, ExtensionRuntime, ExtensionShortcut, ExtensionUIContext, InputEventResult,
	InputSource, MessageEndEvent, MessageRenderer, ProviderConfig, RegisteredTool, ResolvedCommand,
	ResourcesDiscoverEvent, SessionShutdownEvent, ToolCallEvent, ToolCallEventResult,
	ToolResultEvent, ToolResultEventResult, UserBashEvent, UserBashEventResult,
} from "../../packages/agent/src/agent-core/types.js";

export * from "./runner-types.js";
export * from "./runner-shortcuts.js";
export * from "../plugins-core10/runner-commands.js";

export async function emitSessionShutdownEvent(extensionRunner: ExtensionRunner, event: SessionShutdownEvent): Promise<boolean> {
	if (extensionRunner.hasHandlers("session_shutdown")) {
		await extensionRunner.emit(event);
		return true;
	}
	return false;
}

export class ExtensionRunner {
	private extensions: Extension[];
	private runtime: ExtensionRuntime;
	private uiContext: ExtensionUIContext = noOpUIContext;
	private cwd: string;
	private sessionManager: SessionManager;
	private modelRegistry: ModelRegistry;
	private errorListeners: Set<ExtensionErrorListener> = new Set();
	private getModel: () => Model<any> | undefined = () => undefined;
	private isIdleFn: () => boolean = () => true;
	private getSignalFn: () => AbortSignal | undefined = () => undefined;
	private waitForIdleFn: () => Promise<void> = async () => {};
	private abortFn: () => void = () => {};
	private hasPendingMessagesFn: () => boolean = () => false;
	private getContextUsageFn: () => ContextUsage | undefined = () => undefined;
	private compactFn: (options?: CompactOptions) => void = () => {};
	private getSystemPromptFn: () => string = () => "";
	private newSessionHandler: NewSessionHandler = async () => ({ cancelled: false });
	private forkHandler: ForkHandler = async () => ({ cancelled: false });
	private navigateTreeHandler: NavigateTreeHandler = async () => ({ cancelled: false });
	private switchSessionHandler: SwitchSessionHandler = async () => ({ cancelled: false });
	private reloadHandler: ReloadHandler = async () => {};
	private shutdownHandler: ShutdownHandler = () => {};
	private shortcutDiagnostics: ResourceDiagnostic[] = [];
	private commandDiagnostics: ResourceDiagnostic[] = [];
	private staleMessage: string | undefined;

	constructor(extensions: Extension[], runtime: ExtensionRuntime, cwd: string, sessionManager: SessionManager, modelRegistry: ModelRegistry) {
		this.extensions = extensions;
		this.runtime = runtime;
		this.cwd = cwd;
		this.sessionManager = sessionManager;
		this.modelRegistry = modelRegistry;
	}

	bindCore(actions: ExtensionActions, contextActions: ExtensionContextActions, providerActions?: { registerProvider?: (name: string, config: ProviderConfig) => void; unregisterProvider?: (name: string) => void }): void {
		this.runtime.sendMessage = actions.sendMessage;
		this.runtime.sendUserMessage = actions.sendUserMessage;
		this.runtime.appendEntry = actions.appendEntry;
		this.runtime.setSessionName = actions.setSessionName;
		this.runtime.getSessionName = actions.getSessionName;
		this.runtime.setLabel = actions.setLabel;
		this.runtime.getActiveTools = actions.getActiveTools;
		this.runtime.getAllTools = actions.getAllTools;
		this.runtime.setActiveTools = actions.setActiveTools;
		this.runtime.refreshTools = actions.refreshTools;
		this.runtime.getCommands = actions.getCommands;
		this.runtime.setModel = actions.setModel;
		this.runtime.getThinkingLevel = actions.getThinkingLevel;
		this.runtime.setThinkingLevel = actions.setThinkingLevel;

		this.getModel = contextActions.getModel;
		this.isIdleFn = contextActions.isIdle;
		this.getSignalFn = contextActions.getSignal;
		this.abortFn = contextActions.abort;
		this.hasPendingMessagesFn = contextActions.hasPendingMessages;
		this.shutdownHandler = contextActions.shutdown;
		this.getContextUsageFn = contextActions.getContextUsage;
		this.compactFn = contextActions.compact;
		this.getSystemPromptFn = contextActions.getSystemPrompt;

		for (const { name, config, extensionPath } of this.runtime.pendingProviderRegistrations) {
			try {
				if (providerActions?.registerProvider) providerActions.registerProvider(name, config);
				else this.modelRegistry.registerProvider(name, config);
			} catch (err) {
				this.emitError({ extensionPath, event: "register_provider", error: err instanceof Error ? err.message : String(err), stack: err instanceof Error ? err.stack : undefined });
			}
		}
		this.runtime.pendingProviderRegistrations = [];

		this.runtime.registerProvider = (name, config) => {
			if (providerActions?.registerProvider) providerActions.registerProvider(name, config);
			else this.modelRegistry.registerProvider(name, config);
		};
		this.runtime.unregisterProvider = (name) => {
			if (providerActions?.unregisterProvider) providerActions.unregisterProvider(name);
			else this.modelRegistry.unregisterProvider(name);
		};
	}

	bindCommandContext(actions?: ExtensionCommandContextActions): void {
		if (actions) {
			this.waitForIdleFn = actions.waitForIdle;
			this.newSessionHandler = actions.newSession;
			this.forkHandler = actions.fork;
			this.navigateTreeHandler = actions.navigateTree;
			this.switchSessionHandler = actions.switchSession;
			this.reloadHandler = actions.reload;
			return;
		}
		this.waitForIdleFn = async () => {};
		this.newSessionHandler = async () => ({ cancelled: false });
		this.forkHandler = async () => ({ cancelled: false });
		this.navigateTreeHandler = async () => ({ cancelled: false });
		this.switchSessionHandler = async () => ({ cancelled: false });
		this.reloadHandler = async () => {};
	}

	setUIContext(uiContext?: ExtensionUIContext): void { this.uiContext = uiContext ?? noOpUIContext; }
	getUIContext(): ExtensionUIContext { return this.uiContext; }
	hasUI(): boolean { return this.uiContext !== noOpUIContext; }
	getExtensionPaths(): string[] { return this.extensions.map((e) => e.path); }

	getAllRegisteredTools(): RegisteredTool[] {
		const toolsByName = new Map<string, RegisteredTool>();
		for (const ext of this.extensions) {
			for (const tool of ext.tools.values()) {
				if (!toolsByName.has(tool.definition.name)) toolsByName.set(tool.definition.name, tool);
			}
		}
		return Array.from(toolsByName.values());
	}

	getToolDefinition(toolName: string): RegisteredTool["definition"] | undefined {
		for (const ext of this.extensions) {
			const tool = ext.tools.get(toolName);
			if (tool) return tool.definition;
		}
		return undefined;
	}

	getFlags(): Map<string, ExtensionFlag> {
		const allFlags = new Map<string, ExtensionFlag>();
		for (const ext of this.extensions) {
			for (const [name, flag] of ext.flags) {
				if (!allFlags.has(name)) allFlags.set(name, flag);
			}
		}
		return allFlags;
	}

	setFlagValue(name: string, value: boolean | string): void { this.runtime.flagValues.set(name, value); }
	getFlagValues(): Map<string, boolean | string> { return new Map(this.runtime.flagValues); }

	getShortcuts(resolvedKeybindings: KeybindingsConfig): Map<KeyId, ExtensionShortcut> {
		const res = resolveShortcuts(this.extensions, resolvedKeybindings, this.hasUI());
		this.shortcutDiagnostics = res.diagnostics;
		return res.shortcuts;
	}

	getShortcutDiagnostics(): ResourceDiagnostic[] { return this.shortcutDiagnostics; }

	invalidate(message = "This extension ctx is stale after session replacement or reload."): void {
		if (!this.staleMessage) {
			this.staleMessage = message;
			this.runtime.invalidate(message);
		}
	}

	private assertActive(): void { if (this.staleMessage) throw new Error(this.staleMessage); }

	onError(listener: ExtensionErrorListener): () => void {
		this.errorListeners.add(listener);
		return () => this.errorListeners.delete(listener);
	}

	emitError(error: ExtensionError): void {
		for (const listener of this.errorListeners) listener(error);
	}

	hasHandlers(eventType: string): boolean {
		for (const ext of this.extensions) {
			const handlers = ext.handlers.get(eventType);
			if (handlers && handlers.length > 0) return true;
		}
		return false;
	}

	getMessageRenderer(customType: string): MessageRenderer | undefined {
		for (const ext of this.extensions) {
			const renderer = ext.messageRenderers.get(customType);
			if (renderer) return renderer;
		}
		return undefined;
	}

	getRegisteredCommands(): ResolvedCommand[] {
		this.commandDiagnostics = [];
		return resolveRegisteredCommands(this.extensions);
	}

	getCommandDiagnostics(): ResourceDiagnostic[] { return this.commandDiagnostics; }
	getCommand(name: string): ResolvedCommand | undefined { return resolveRegisteredCommands(this.extensions).find((command) => command.invocationName === name); }
	shutdown(): void { this.shutdownHandler(); }

	createContext(): ExtensionContext {
		const runner = this;
		const getModel = this.getModel;
		return {
			get ui() { runner.assertActive(); return runner.uiContext; },
			get hasUI() { runner.assertActive(); return runner.hasUI(); },
			get cwd() { runner.assertActive(); return runner.cwd; },
			get sessionManager() { runner.assertActive(); return runner.sessionManager; },
			get modelRegistry() { runner.assertActive(); return runner.modelRegistry; },
			get model() { runner.assertActive(); return getModel(); },
			isIdle: () => { runner.assertActive(); return runner.isIdleFn(); },
			get signal() { runner.assertActive(); return runner.getSignalFn(); },
			abort: () => { runner.assertActive(); runner.abortFn(); },
			hasPendingMessages: () => { runner.assertActive(); return runner.hasPendingMessagesFn(); },
			shutdown: () => { runner.assertActive(); runner.shutdownHandler(); },
			getContextUsage: () => { runner.assertActive(); return runner.getContextUsageFn(); },
			compact: (options) => { runner.assertActive(); runner.compactFn(options); },
			getSystemPrompt: () => { runner.assertActive(); return runner.getSystemPromptFn(); },
		};
	}

	createCommandContext(): ExtensionCommandContext {
		const context = Object.defineProperties({}, Object.getOwnPropertyDescriptors(this.createContext())) as ExtensionCommandContext;
		context.waitForIdle = () => { this.assertActive(); return this.waitForIdleFn(); };
		context.newSession = (options) => { this.assertActive(); return this.newSessionHandler(options); };
		context.fork = (entryId, options) => { this.assertActive(); return this.forkHandler(entryId, options); };
		context.navigateTree = (targetId, options) => { this.assertActive(); return this.navigateTreeHandler(targetId, options); };
		context.switchSession = (sessionPath, options) => { this.assertActive(); return this.switchSessionHandler(sessionPath, options); };
		context.reload = () => { this.assertActive(); return this.reloadHandler(); };
		return context;
	}

	async emit<TEvent extends RunnerEmitEvent>(event: TEvent): Promise<RunnerEmitResult<TEvent>> { return emitGenericEvent(this.extensions, event, this.createContext(), (err) => this.emitError(err)); }
	async emitMessageEnd(event: MessageEndEvent): Promise<AgentMessage | undefined> { return emitMessageEndEvent(this.extensions, event, this.createContext(), (err) => this.emitError(err)); }
	async emitToolResult(event: ToolResultEvent): Promise<ToolResultEventResult | undefined> { return emitToolResultEvent(this.extensions, event, this.createContext(), (err) => this.emitError(err)); }
	async emitToolCall(event: ToolCallEvent): Promise<ToolCallEventResult | undefined> { return emitToolCallEvent(this.extensions, event, this.createContext()); }
	async emitUserBash(event: UserBashEvent): Promise<UserBashEventResult | undefined> { return emitUserBashEvent(this.extensions, event, this.createContext(), (err) => this.emitError(err)); }
	async emitContext(messages: AgentMessage[]): Promise<AgentMessage[]> { return emitContextEvent(this.extensions, messages, this.createContext(), (err) => this.emitError(err)); }
	async emitBeforeProviderRequest(payload: unknown): Promise<unknown> { return emitBeforeProviderRequestEvent(this.extensions, payload, this.createContext(), (err) => this.emitError(err)); }
	async emitBeforeAgentStart(prompt: string, systemPrompt: string, systemPromptOptions: BuildSystemPromptOptions): Promise<BeforeAgentStartCombinedResult | undefined> {
		return emitBeforeAgentStartEvent(this.extensions, prompt, systemPrompt, systemPromptOptions, (sysPromptGetter) => {
			const ctx = Object.defineProperties({}, Object.getOwnPropertyDescriptors(this.createContext())) as ExtensionContext;
			ctx.getSystemPrompt = () => { this.assertActive(); return sysPromptGetter(); };
			return ctx;
		}, (err) => this.emitError(err));
	}
	async emitResourcesDiscover(cwd: string, reason: ResourcesDiscoverEvent["reason"]): Promise<{ skillPaths: Array<{ path: string; extensionPath: string }>; promptPaths: Array<{ path: string; extensionPath: string }>; themePaths: Array<{ path: string; extensionPath: string }> }> { return emitResourcesDiscoverEvent(this.extensions, cwd, reason, this.createContext(), (err) => this.emitError(err)); }
	async emitInput(text: string, source: InputSource): Promise<InputEventResult> { return emitInputEvent(this.extensions, text, source, this.createContext(), (err) => this.emitError(err)); }
}
