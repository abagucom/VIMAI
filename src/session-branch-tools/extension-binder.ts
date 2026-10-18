import { basename, dirname } from "node:path";
import type {
	ExtensionRunner,
	ExtensionUIContext,
	ExtensionCommandContextActions,
	ShutdownHandler,
	ExtensionErrorListener,
	ToolDefinition,
	AgentTool,
	Agent,
} from "../plugins-tool-view/index.js";
import { createAllToolDefinitions, ExtensionRunner as ExtensionRunnerClass } from "../plugins-tool-view/index.js";
import type { ResourceLoader } from "../plugins-runner-events/resource-loader.js";
import type { SlashCommandInfo } from "../ai-prompts/slash-commands.js";
import type { SessionManager } from "../session-storage-io/session-manager.js";
import type { SettingsManager } from "../system-settings/settings-manager.js";
import type { ModelRegistry } from "../ai-models-registry/model-registry.js";
import type { ExtensionBindings } from "../session-branch-types/types.js";
import { createToolDefinitionFromAgentTool, ToolRegistryManager } from "./tool-registry.js";

export function getExtensionSourceLabel(extensionPath: string): string {
	if (extensionPath.startsWith("<")) return `extension:${extensionPath.replace(/[<>]/g, "")}`;
	return `extension:${basename(extensionPath).replace(/\.(ts|js)$/, "")}`;
}

export function buildExtensionResourcePaths(entries: Array<{ path: string; extensionPath: string }>): Array<{
	path: string;
	metadata: { source: string; scope: "temporary"; origin: "top-level"; baseDir?: string };
}> {
	return entries.map((entry) => ({
		path: entry.path,
		metadata: {
			source: getExtensionSourceLabel(entry.extensionPath),
			scope: "temporary",
			origin: "top-level",
			baseDir: entry.extensionPath.startsWith("<") ? undefined : dirname(entry.extensionPath),
		},
	}));
}

export interface ExtensionBinderContext {
	agent: Agent;
	cwd: string;
	resourceLoader: ResourceLoader;
	sessionManager: SessionManager;
	modelRegistry: ModelRegistry;
	settingsManager: SettingsManager;
	toolManager: ToolRegistryManager;
	customTools: ToolDefinition[];
	allowedToolNames?: Set<string>;
	baseToolsOverride?: Record<string, AgentTool>;
	extensionRunnerRef?: { current?: ExtensionRunner };
	onToolsChanged: (validToolNames: string[]) => void;
	sendCustomMessage: (msg: any, opts: any) => Promise<void>;
	sendUserMessage: (content: any, opts: any) => Promise<void>;
	setSessionName: (name: string) => void;
	setModel: (model: any) => Promise<void>;
	setThinkingLevel: (level: any) => void;
	getThinkingLevel: () => any;
	getContextUsage: () => any;
	compact: (instructions?: string) => Promise<any>;
	abort: () => Promise<void>;
}

export class ExtensionBinder {
	private _extensionUIContext?: ExtensionUIContext;
	private _extensionCommandContextActions?: ExtensionCommandContextActions;
	private _extensionAbortHandler?: () => void;
	private _extensionShutdownHandler?: ShutdownHandler;
	private _extensionErrorListener?: ExtensionErrorListener;
	private _extensionErrorUnsubscriber?: () => void;
	private _baseToolDefinitions: Map<string, ToolDefinition> = new Map();

	get baseToolDefinitions(): Map<string, ToolDefinition> {
		return this._baseToolDefinitions;
	}

	buildRuntime(
		ctx: ExtensionBinderContext,
		options: { activeToolNames?: string[]; flagValues?: Map<string, boolean | string>; includeAllExtensionTools?: boolean },
	): ExtensionRunner {
		const shellCommandPrefix = ctx.settingsManager.getShellCommandPrefix();
		const shellPath = ctx.settingsManager.getShellPath();
		const baseToolDefs = ctx.baseToolsOverride
			? Object.fromEntries(Object.entries(ctx.baseToolsOverride).map(([name, tool]) => [name, createToolDefinitionFromAgentTool(tool)]))
			: createAllToolDefinitions(ctx.cwd, { bash: { commandPrefix: shellCommandPrefix, shellPath } });

		this._baseToolDefinitions = new Map(Object.entries(baseToolDefs).map(([name, tool]) => [name, tool as ToolDefinition]));
		const extensionsResult = ctx.resourceLoader.getExtensions();
		if (options.flagValues) {
			for (const [name, value] of options.flagValues) extensionsResult.runtime.flagValues.set(name, value);
		}

		const runner = new ExtensionRunnerClass(extensionsResult.extensions, extensionsResult.runtime, ctx.cwd, ctx.sessionManager, ctx.modelRegistry);
		if (ctx.extensionRunnerRef) ctx.extensionRunnerRef.current = runner;

		this.bindExtensionCore(runner, ctx);
		this.applyExtensionBindings(runner);

		const defaultActive = ctx.baseToolsOverride ? Object.keys(ctx.baseToolsOverride) : ["read", "bash", "edit", "write"];
		ctx.toolManager.refreshToolRegistry(
			ctx.agent, runner, this._baseToolDefinitions, ctx.customTools, ctx.allowedToolNames, ctx.onToolsChanged,
			{ activeToolNames: options.activeToolNames ?? defaultActive, includeAllExtensionTools: options.includeAllExtensionTools },
		);
		return runner;
	}

	applyExtensionBindings(runner: ExtensionRunner): void {
		runner.setUIContext(this._extensionUIContext);
		runner.bindCommandContext(this._extensionCommandContextActions);
		this._extensionErrorUnsubscriber?.();
		this._extensionErrorUnsubscriber = this._extensionErrorListener ? runner.onError(this._extensionErrorListener) : undefined;
	}

	async bindExtensions(
		runner: ExtensionRunner,
		bindings: ExtensionBindings,
		sessionStartEvent: any,
		extendResources: (reason: "startup" | "reload") => Promise<void>,
	): Promise<void> {
		if (bindings.uiContext !== undefined) this._extensionUIContext = bindings.uiContext;
		if (bindings.commandContextActions !== undefined) this._extensionCommandContextActions = bindings.commandContextActions;
		if (bindings.abortHandler !== undefined) this._extensionAbortHandler = bindings.abortHandler;
		if (bindings.shutdownHandler !== undefined) this._extensionShutdownHandler = bindings.shutdownHandler;
		if (bindings.onError !== undefined) this._extensionErrorListener = bindings.onError;

		this.applyExtensionBindings(runner);
		await runner.emit(sessionStartEvent);
		await extendResources(sessionStartEvent.reason === "reload" ? "reload" : "startup");
	}

	async extendResourcesFromExtensions(
		runner: ExtensionRunner,
		resourceLoader: ResourceLoader,
		cwd: string,
		reason: "startup" | "reload",
		onResourcesExtended: () => void,
	): Promise<void> {
		if (!runner.hasHandlers("resources_discover")) return;
		const { skillPaths, promptPaths, themePaths } = await runner.emitResourcesDiscover(cwd, reason);
		if (skillPaths.length === 0 && promptPaths.length === 0 && themePaths.length === 0) return;

		resourceLoader.extendResources({
			skillPaths: buildExtensionResourcePaths(skillPaths),
			promptPaths: buildExtensionResourcePaths(promptPaths),
			themePaths: buildExtensionResourcePaths(themePaths),
		});
		onResourcesExtended();
	}

	bindExtensionCore(runner: ExtensionRunner, ctx: ExtensionBinderContext): void {
		const getCommands = (): SlashCommandInfo[] => [
			...runner.getRegisteredCommands().map((c: any) => ({ name: c.invocationName, description: c.description, source: "extension" as const, sourceInfo: c.sourceInfo })),
			...ctx.resourceLoader.getPrompts().prompts.map((t: any) => ({ name: t.name, description: t.description, source: "prompt" as const, sourceInfo: t.sourceInfo })),
			...ctx.resourceLoader.getSkills().skills.map((s: any) => ({ name: `skill:${s.name}`, description: s.description, source: "skill" as const, sourceInfo: s.sourceInfo })),
		];

		const refreshModel = () => {
			const current = ctx.agent.state.model;
			if (current) {
				const refreshed = ctx.modelRegistry.find(current.provider, current.id);
				if (refreshed && refreshed !== current) ctx.agent.state.model = refreshed;
			}
		};

		runner.bindCore(
			{
				sendMessage: (msg: any, opts: any) => { ctx.sendCustomMessage(msg, opts).catch((err) => runner.emitError({ extensionPath: "<runtime>", event: "send_message", error: err instanceof Error ? err.message : String(err) })); },
				sendUserMessage: (c: any, opts: any) => { ctx.sendUserMessage(c, opts).catch((err) => runner.emitError({ extensionPath: "<runtime>", event: "send_user_message", error: err instanceof Error ? err.message : String(err) })); },
				appendEntry: (t: any, d: any) => ctx.sessionManager.appendCustomEntry(t, d),
				setSessionName: (n: any) => ctx.setSessionName(n),
				getSessionName: () => ctx.sessionManager.getSessionName(),
				setLabel: (id: any, l: any) => ctx.sessionManager.appendLabelChange(id, l),
				getActiveTools: () => ctx.toolManager.getActiveToolNames(ctx.agent),
				getAllTools: () => ctx.toolManager.getAllTools(),
				setActiveTools: (names: any) => ctx.toolManager.setActiveToolsByName(ctx.agent, names, ctx.onToolsChanged),
				refreshTools: () => ctx.toolManager.refreshToolRegistry(ctx.agent, runner, this._baseToolDefinitions, ctx.customTools, ctx.allowedToolNames, ctx.onToolsChanged),
				getCommands,
				setModel: async (m: any) => { if (!ctx.modelRegistry.hasConfiguredAuth(m)) return false; await ctx.setModel(m); return true; },
				getThinkingLevel: () => ctx.getThinkingLevel(),
				setThinkingLevel: (l: any) => ctx.setThinkingLevel(l),
			},
			{
				getModel: () => ctx.agent.state.model,
				isIdle: () => !ctx.agent.state.isStreaming,
				getSignal: () => ctx.agent.signal,
				abort: () => { if (this._extensionAbortHandler) this._extensionAbortHandler(); else void ctx.abort(); },
				hasPendingMessages: () => ctx.agent.hasQueuedMessages(),
				shutdown: () => this._extensionShutdownHandler?.(),
				getContextUsage: () => ctx.getContextUsage(),
				compact: (opts: any) => {
					void (async () => {
						try { const res = await ctx.compact(opts?.customInstructions); opts?.onComplete?.(res); }
						catch (e) { opts?.onError?.(e instanceof Error ? e : new Error(String(e))); }
					})();
				},
				getSystemPrompt: () => ctx.agent.state.systemPrompt,
			},
			{
				registerProvider: (name: any, cfg: any) => { ctx.modelRegistry.registerProvider(name, cfg); refreshModel(); },
				unregisterProvider: (name: any) => { ctx.modelRegistry.unregisterProvider(name); refreshModel(); },
			},
		);
	}
}
