/**
 * AgentSession - Core abstraction for agent lifecycle and session management.
 */

import type { Agent, AgentEvent, AgentMessage, AgentState, ThinkingLevel, ToolDefinition, ToolInfo, ExtensionRunner, ReplacedSessionContext, PromptTemplate, CompactionResult, SessionStartEvent } from "../plugins-tool-view/index.js";
import type { AssistantMessage, Model, TextContent } from "@earendil-works/vimai-ai";
import { cleanupSessionResources, resetApiProviders } from "@earendil-works/vimai-ai";
import { type BashResult } from "../system-core/bash-executor.js";
import { emitSessionShutdownEvent } from "../plugins-runner-core/runner.js";
import { loadPromptTemplates as expandPromptTemplate } from "../plugins-tool-view/index.js";
import type { ResourceLoader } from "../plugins-runner-events/resource-loader.js";
import type { BranchSummaryEntry, SessionManager } from "../session-storage-io/session-manager.js";
import type { SettingsManager } from "../system-settings/settings-manager.js";
import type { ModelRegistry } from "../ai-models-registry/model-registry.js";
import type { CustomMessage } from "../../packages/agent/src/harness-output-text/messages.js";
import type { AgentSessionConfig, AgentSessionEvent, AgentSessionEventListener, ExtensionBindings, ModelCycleResult, PromptOptions, SessionStats } from "../session-branch-types/types.js";
import { PromptQueue } from "../session-branch-queue/prompt-queue.js";
import { expandSkillCommand, throwIfExtensionCommand } from "../session-branch-queue/skill-executor.js";
import { dispatchCustomMessage, dispatchPrompt, dispatchUserMessage } from "../session-branch-queue/prompt-dispatcher.js";
import { handleSessionAgentEvent } from "../session-branch-queue/session-events.js";
import { applySetModel, cycleAvailableModel, cycleScopedModel } from "../session-branch-models/model-selection.js";
import { applySetThinkingLevel, cycleThinkingLevel, getAvailableThinkingLevels, getThinkingLevelForModelSwitch, supportsThinking } from "../session-branch-models/thinking-level.js";
import { BashExecutionManager } from "../session-branch-execution/bash-execution.js";
import { isRetryableError, RetryController } from "../session-branch-execution/retry-control.js";
import { createReplacedSessionContext, exportToHtml, exportToJsonl, getContextUsage, getLastAssistantText, getSessionStats } from "../session-branch-execution/session-export.js";
import { CompactionController } from "../session-branch-compaction/compaction-control.js";
import { getUserMessagesForForking, navigateTree } from "../session-branch-compaction/tree-navigation.js";
import { installAgentToolHooks, ToolRegistryManager } from "../session-branch-tools/tool-registry.js";
import { rebuildSystemPrompt } from "../session-branch-tools/system-prompt-builder.js";
import { ExtensionBinder } from "../session-branch-tools/extension-binder.js";

export * from "../session-branch-types/types.js";

export class AgentSession {
	readonly agent: Agent;
	readonly sessionManager: SessionManager;
	readonly settingsManager: SettingsManager;

	private _scopedModels: Array<{ model: Model<any>; thinkingLevel?: ThinkingLevel }>;
	private _unsubscribeAgent?: () => void;
	private _eventListeners: AgentSessionEventListener[] = [];
	private _lastAssistantMessageRef: { current?: AssistantMessage } = {};
	private _turnIndexRef = { current: 0 };
	private _resourceLoader: ResourceLoader;
	private _cwd: string;
	private _sessionStartEvent: SessionStartEvent;
	private _modelRegistry: ModelRegistry;
	private _baseSystemPrompt = "";

	private _queue = new PromptQueue();
	private _bash = new BashExecutionManager();
	private _retry = new RetryController();
	private _compaction = new CompactionController();
	private _tools = new ToolRegistryManager();
	private _binder = new ExtensionBinder();
	private _extensionRunner!: ExtensionRunner;

	constructor(config: AgentSessionConfig) {
		this.agent = config.agent;
		this.sessionManager = config.sessionManager;
		this.settingsManager = config.settingsManager;
		this._scopedModels = config.scopedModels ?? [];
		this._resourceLoader = config.resourceLoader;
		this._cwd = config.cwd;
		this._modelRegistry = config.modelRegistry;
		this._sessionStartEvent = config.sessionStartEvent ?? { type: "session_start", reason: "startup" };

		this._unsubscribeAgent = this.agent.subscribe(this._handleAgentEvent);
		installAgentToolHooks(this.agent, () => this._extensionRunner);
		this._extensionRunner = this._binder.buildRuntime(this._makeBinderContext(), {
			activeToolNames: config.initialActiveToolNames,
			includeAllExtensionTools: true,
		});
	}

	private _updateSystemPrompt(valid: string[]): void {
		const res = rebuildSystemPrompt(this._cwd, this._resourceLoader, valid, this._tools.toolRegistry, this._tools.toolPromptSnippets, this._tools.toolPromptGuidelines);
		this._baseSystemPrompt = res.prompt;
		this.agent.state.systemPrompt = res.prompt;
	}

	private _makeBinderContext() {
		return {
			agent: this.agent, cwd: this._cwd, resourceLoader: this._resourceLoader, sessionManager: this.sessionManager,
			modelRegistry: this._modelRegistry, settingsManager: this.settingsManager, toolManager: this._tools, customTools: [],
			onToolsChanged: (v: string[]) => this._updateSystemPrompt(v),
			sendCustomMessage: (m: any, o: any) => this.sendCustomMessage(m, o),
			sendUserMessage: (c: any, o: any) => this.sendUserMessage(c, o),
			setSessionName: (n: string) => this.setSessionName(n),
			setModel: (m: any) => this.setModel(m),
			setThinkingLevel: (l: any) => this.setThinkingLevel(l),
			getThinkingLevel: () => this.thinkingLevel,
			getContextUsage: () => this.getContextUsage(),
			compact: (i?: string) => this.compact(i),
			abort: () => this.abort(),
		};
	}

	get modelRegistry(): ModelRegistry { return this._modelRegistry; }
	private _emit(event: AgentSessionEvent): void { for (const l of this._eventListeners) l(event); }
	private _emitQueueUpdate = (): void => { this._emit({ type: "queue_update", steering: [...this._queue.getSteeringMessages()], followUp: [...this._queue.getFollowUpMessages()] }); };

	private _handleAgentEvent = async (event: AgentEvent): Promise<void> => {
		return handleSessionAgentEvent({
			sessionManager: this.sessionManager, settingsManager: this.settingsManager, extensionRunner: this._extensionRunner,
			queue: this._queue, retry: this._retry, compaction: this._compaction, turnIndexRef: this._turnIndexRef,
			lastAssistantMessageRef: this._lastAssistantMessageRef, emit: (e) => this._emit(e), emitQueueUpdate: this._emitQueueUpdate,
			getModel: () => this.model,
		}, event);
	};

	subscribe(listener: AgentSessionEventListener): () => void {
		this._eventListeners.push(listener);
		return () => { const i = this._eventListeners.indexOf(listener); if (i !== -1) this._eventListeners.splice(i, 1); };
	}
	private _disconnectFromAgent(): void { if (this._unsubscribeAgent) { this._unsubscribeAgent(); this._unsubscribeAgent = undefined; } }
	private _reconnectToAgent(): void { if (!this._unsubscribeAgent) this._unsubscribeAgent = this.agent.subscribe(this._handleAgentEvent); }
	dispose(): void {
		this._extensionRunner.invalidate("This extension ctx is stale after session replacement or reload.");
		this._disconnectFromAgent();
		this._eventListeners = [];
		cleanupSessionResources(this.sessionId);
	}

	get state(): AgentState { return this.agent.state; }
	get model(): Model<any> | undefined { return this.agent.state.model; }
	get thinkingLevel(): ThinkingLevel { return this.agent.state.thinkingLevel; }
	get isStreaming(): boolean { return this.agent.state.isStreaming; }
	get systemPrompt(): string { return this.agent.state.systemPrompt; }
	get retryAttempt(): number { return this._retry.retryAttempt; }
	getActiveToolNames(): string[] { return this._tools.getActiveToolNames(this.agent); }
	getAllTools(): ToolInfo[] { return this._tools.getAllTools(); }
	getToolDefinition(name: string): ToolDefinition | undefined { return this._tools.getToolDefinition(name); }
	setActiveToolsByName(toolNames: string[]): void { this._tools.setActiveToolsByName(this.agent, toolNames, (valid) => this._updateSystemPrompt(valid)); }

	get isCompacting(): boolean { return this._compaction.isCompacting; }
	get messages(): AgentMessage[] { return this.agent.state.messages; }
	get steeringMode(): "all" | "one-at-a-time" { return this.agent.steeringMode; }
	get followUpMode(): "all" | "one-at-a-time" { return this.agent.followUpMode; }
	get sessionFile(): string | undefined { return this.sessionManager.getSessionFile(); }
	get sessionId(): string { return this.sessionManager.getSessionId(); }
	get sessionName(): string | undefined { return this.sessionManager.getSessionName(); }
	get scopedModels(): ReadonlyArray<{ model: Model<any>; thinkingLevel?: ThinkingLevel }> { return this._scopedModels; }
	setScopedModels(s: Array<{ model: Model<any>; thinkingLevel?: ThinkingLevel }>): void { this._scopedModels = s; }
	get promptTemplates(): ReadonlyArray<PromptTemplate> { return this._resourceLoader.getPrompts().prompts; }

	private async _runAgentPrompt(messages: AgentMessage | AgentMessage[]): Promise<void> {
		try {
			await this.agent.prompt(messages);
			while (await this._handlePostAgentRun()) await this.agent.continue();
		} finally { this._bash.flushPendingBashMessages(this.agent, this.sessionManager); }
	}

	private async _handlePostAgentRun(): Promise<boolean> {
		const msg = this._lastAssistantMessageRef.current;
		this._lastAssistantMessageRef.current = undefined;
		if (!msg) return false;
		if (isRetryableError(msg, this.model) && (await this._retry.prepareRetry(msg, this.agent, this.settingsManager, (e) => this._emit(e)))) return true;
		if (msg.stopReason === "error" && this._retry.retryAttempt > 0) {
			this._emit({ type: "auto_retry_end", success: false, attempt: this._retry.retryAttempt, finalError: msg.errorMessage });
			this._retry.resetAttempt();
		}
		return await this._compaction.checkCompaction(this._makeCompactionContext(), msg);
	}

	private _makePromptContext() {
		return {
			agent: this.agent, model: this.model, modelRegistry: this._modelRegistry, resourceLoader: this._resourceLoader,
			promptTemplates: this.promptTemplates, extensionRunner: this._extensionRunner, queue: this._queue,
			baseSystemPrompt: this._baseSystemPrompt, compaction: this._compaction,
			getCompactionContext: () => this._makeCompactionContext(), handlePostAgentRun: () => this._handlePostAgentRun(),
			flushPendingBashMessages: () => this._bash.flushPendingBashMessages(this.agent, this.sessionManager),
			emitQueueUpdate: this._emitQueueUpdate, runAgentPrompt: (m: any) => this._runAgentPrompt(m),
		};
	}

	async prompt(text: string, options?: PromptOptions): Promise<void> { return dispatchPrompt(this._makePromptContext(), text, options); }
	async steer(text: string): Promise<void> {
		if (text.startsWith("/")) throwIfExtensionCommand(this._extensionRunner, text);
		const exp = (await (expandPromptTemplate as any)(expandSkillCommand(this._resourceLoader, this._extensionRunner, text), [...this.promptTemplates])) as string;
		this._queue.queueSteer(this.agent, exp, this._emitQueueUpdate);
	}
	async followUp(text: string): Promise<void> {
		if (text.startsWith("/")) throwIfExtensionCommand(this._extensionRunner, text);
		const exp = (await (expandPromptTemplate as any)(expandSkillCommand(this._resourceLoader, this._extensionRunner, text), [...this.promptTemplates])) as string;
		this._queue.queueFollowUp(this.agent, exp, this._emitQueueUpdate);
	}

	async sendCustomMessage<T = unknown>(message: Pick<CustomMessage<T>, "customType" | "content" | "display" | "details">, options?: { triggerTurn?: boolean; deliverAs?: "steer" | "followUp" | "nextTurn" }): Promise<void> {
		return dispatchCustomMessage(this._makePromptContext(), this.sessionManager, (e) => this._emit(e), message, options);
	}
	async sendUserMessage(content: string | TextContent[], options?: { deliverAs?: "steer" | "followUp" }): Promise<void> {
		return dispatchUserMessage(this._makePromptContext(), content, options);
	}

	clearQueue(): { steering: string[]; followUp: string[] } { return this._queue.clearQueue(this.agent, this._emitQueueUpdate); }
	get pendingMessageCount(): number { return this._queue.pendingMessageCount; }
	getSteeringMessages(): readonly string[] { return this._queue.getSteeringMessages(); }
	getFollowUpMessages(): readonly string[] { return this._queue.getFollowUpMessages(); }
	get resourceLoader(): ResourceLoader { return this._resourceLoader; }
	async abort(): Promise<void> { this._retry.abortRetry(); this.agent.abort(); await this.agent.waitForIdle(); }

	private _makeModelContext() {
		return {
			agent: this.agent, modelRegistry: this._modelRegistry, sessionManager: this.sessionManager,
			settingsManager: this.settingsManager, extensionRunner: this._extensionRunner, scopedModels: this._scopedModels,
			getThinkingLevelForModelSwitch: (l?: ThinkingLevel) => getThinkingLevelForModelSwitch(this.model, this.thinkingLevel, this.settingsManager, l),
			setThinkingLevel: (l: ThinkingLevel) => this.setThinkingLevel(l),
			getThinkingLevel: () => this.thinkingLevel,
		};
	}

	async setModel(model: Model<any>): Promise<void> { return applySetModel(this._makeModelContext(), model); }
	async cycleModel(direction: "forward" | "backward" = "forward"): Promise<ModelCycleResult | undefined> {
		return this._scopedModels.length > 0 ? cycleScopedModel(this._makeModelContext(), direction) : cycleAvailableModel(this._makeModelContext(), direction);
	}

	setThinkingLevel(level: ThinkingLevel): void {
		applySetThinkingLevel({ agent: this.agent, sessionManager: this.sessionManager, settingsManager: this.settingsManager, extensionRunner: this._extensionRunner, emit: (e) => this._emit(e) }, level);
	}
	cycleThinkingLevel(): ThinkingLevel | undefined {
		return cycleThinkingLevel({ agent: this.agent, sessionManager: this.sessionManager, settingsManager: this.settingsManager, extensionRunner: this._extensionRunner, emit: (e) => this._emit(e) });
	}
	getAvailableThinkingLevels(): ThinkingLevel[] { return getAvailableThinkingLevels(this.model); }
	supportsThinking(): boolean { return supportsThinking(this.model); }
	setSteeringMode(mode: "all" | "one-at-a-time"): void { this.agent.steeringMode = mode; this.settingsManager.setSteeringMode(mode); }
	setFollowUpMode(mode: "all" | "one-at-a-time"): void { this.agent.followUpMode = mode; this.settingsManager.setFollowUpMode(mode); }

	private _makeCompactionContext() {
		return {
			agent: this.agent, sessionManager: this.sessionManager, settingsManager: this.settingsManager,
			modelRegistry: this._modelRegistry, extensionRunner: this._extensionRunner, thinkingLevel: this.thinkingLevel,
			abort: async () => this.abort(), emit: (e: any) => this._emit(e),
			disconnectFromAgent: () => this._disconnectFromAgent(), reconnectToAgent: () => this._reconnectToAgent(),
		};
	}

	async compact(customInstructions?: string): Promise<CompactionResult> { return this._compaction.compact(this._makeCompactionContext(), customInstructions); }
	abortCompaction(): void { this._compaction.abortCompaction(); }
	abortBranchSummary(): void { this._compaction.abortBranchSummary(); }
	setAutoCompactionEnabled(enabled: boolean): void { this.settingsManager.setCompactionEnabled(enabled); }
	get autoCompactionEnabled(): boolean { return this.settingsManager.getCompactionEnabled(); }

	async bindExtensions(bindings: ExtensionBindings): Promise<void> {
		return this._binder.bindExtensions(this._extensionRunner, bindings, this._sessionStartEvent, async (reason) => {
			await this._binder.extendResourcesFromExtensions(this._extensionRunner, this._resourceLoader, this._cwd, reason, () => this._updateSystemPrompt(this.getActiveToolNames()));
		});
	}

	async reload(): Promise<void> {
		const flagVals = this._extensionRunner.getFlagValues();
		await ((emitSessionShutdownEvent as any) || (async () => {}))(this._extensionRunner, { type: "session_shutdown", reason: "reload" });
		await this.settingsManager.reload();
		((resetApiProviders as any) || (() => {}))();
		await this._resourceLoader.reload();
		this._extensionRunner = this._binder.buildRuntime(this._makeBinderContext(), { activeToolNames: this.getActiveToolNames(), flagValues: flagVals, includeAllExtensionTools: true });
		await this._extensionRunner.emit({ type: "session_start", reason: "reload" });
	}

	abortRetry(): void { this._retry.abortRetry(); }
	get isRetrying(): boolean { return this._retry.isRetrying; }
	get autoRetryEnabled(): boolean { return this.settingsManager.getRetryEnabled(); }
	setAutoRetryEnabled(enabled: boolean): void { this.settingsManager.setRetryEnabled(enabled); }

	async executeBash(command: string, onChunk?: (chunk: string) => void, options?: { excludeFromContext?: boolean; operations?: any }): Promise<BashResult> {
		return this._bash.executeBash(this.agent, this.sessionManager, this.settingsManager, command, onChunk, options);
	}
	recordBashResult(command: string, result: BashResult, options?: { excludeFromContext?: boolean }): void {
		this._bash.recordBashResult(this.agent, this.sessionManager, command, result, options);
	}
	abortBash(): void { this._bash.abortBash(); }
	get isBashRunning(): boolean { return this._bash.isBashRunning; }
	get hasPendingBashMessages(): boolean { return this._bash.hasPendingBashMessages; }
	setSessionName(name: string): void { this.sessionManager.appendSessionInfo(name); this._emit({ type: "session_info_changed", name: this.sessionManager.getSessionName() }); }

	async navigateTree(targetId: string, options: { summarize?: boolean; customInstructions?: string; replaceInstructions?: boolean; label?: string } = {}): Promise<{ editorText?: string; cancelled: boolean; aborted?: boolean; summaryEntry?: BranchSummaryEntry }> {
		return navigateTree({
			agent: this.agent, sessionManager: this.sessionManager, settingsManager: this.settingsManager,
			modelRegistry: this._modelRegistry, extensionRunner: this._extensionRunner,
			setBranchSummaryAbortController: (c) => this._compaction.setBranchSummaryAbortController(c),
		}, targetId, options);
	}

	getUserMessagesForForking(): Array<{ entryId: string; text: string }> { return getUserMessagesForForking(this.sessionManager); }
	getSessionStats(): SessionStats { return getSessionStats(this.state, this.sessionManager, this.getContextUsage()); }
	getContextUsage() { return getContextUsage(this.model, this.messages, this.sessionManager); }
	async exportToHtml(outputPath?: string): Promise<string> { return exportToHtml(this.sessionManager, this.state, this.settingsManager, (n) => this.getToolDefinition(n), outputPath); }
	exportToJsonl(outputPath?: string): string { return exportToJsonl(this.sessionManager, outputPath); }
	getLastAssistantText(): string | undefined { return getLastAssistantText(this.messages); }
	createReplacedSessionContext(): ReplacedSessionContext { return createReplacedSessionContext(this._extensionRunner, (m, o) => this.sendCustomMessage(m, o), (c, o) => this.sendUserMessage(c, o)); }
	hasExtensionHandlers(eventType: string): boolean { return this._extensionRunner.hasHandlers(eventType); }
	get extensionRunner(): ExtensionRunner { return this._extensionRunner; }
}
