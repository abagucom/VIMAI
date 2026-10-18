import { BuiltinPluginContext, formatLogPath, pluginLog, SidebarPlugin, SidebarCommand } from '../../../src/plugins-tool-read/plugins.js';
import { Config } from '../../../src/app/app-entry/config.js';
import { Rect } from '../../../src/system-layout/layout.js';
import { AICoderService } from './aicoder.service.js';
import { NavigationService } from '../services/navigation.service.js';
import { AICoderHeaderSection, AICoderMessage, AICoderOptions, AICoderQueuedPrompt, AICoderViewLayout, Attachment } from './aicoder.types.js';
import * as constants from './aicoder.constants.js';
import type { Skill, PromptTemplate } from '../../../packages/agent/src/harness-types/types-events.js';
import { getRuntime } from '../../../src/session-core/agent-session-runtime.js';
import { AuthStorage } from '../../../src/system-core/auth-storage.js';
import { ModelRegistry } from '../../../src/ai-models-registry/model-registry.js';
import { BUILTIN_SLASH_COMMANDS } from '../../../src/ai-prompts/slash-commands.js';

import { executeSlashCommand } from '../../plugin-aicoder-commands/slash-commands.js';
import { AICoderSelection, AICoderMouseInteraction, promptSelectionRange, transcriptSelectionRange, selectedPromptText, selectedTranscriptText, replacePromptSelection, promptRowsRange, transcriptRowsRange, promptPointerTarget, transcriptPointerTarget } from '../../plugin-aicoder-selection/selection-range.js';
import { copyPrompt, copyTranscript, cutPrompt, pastePrompt, handleClipboardShortcut } from '../../plugin-aicoder-selection/clipboard-actions.js';
import { QueuedPromptEntry, viewQueuedPrompts, persistedQueuedPrompts, activeRequestIds, enqueuePrompt, dispatchQueuedPrompts, executeQueuedPrompt } from '../../plugin-aicoder-execution/queue-execution.js';
import { startProgressUpdates, stopProgressUpdatesIfIdle, queueLogWrite, appendStreamingLog, flushPendingLogWrites, hasAwaitingResponses } from '../../plugin-aicoder-execution/logger-progress.js';
import { matchesShortcut, matchesNavigateUp, matchesNavigateDown, matchesNavigateLeft, matchesNavigateRight, handleHorizontalNavigation, handleActionKey, getAvailableSlashCommands, addAttachment, handleKey } from '../../plugin-aicoder-handlers/key-dispatcher.js';
import { applyRuntimeConfig, createDefaultOptions, refreshAvailableModels } from '../../plugin-aicoder-handlers/runtime-config.js';
import { moveHeaderSection, headerSectionForColumn, openOptionsMenu, adjustDecimalOption, adjustSelectedOption, isMessageMetadataOpen, ensureMetadataVisible, toggleMessageMetadata, toggleMetadataViewMode, toggleProviderMenu, toggleModelMenu, toggleOptionsMenu, selectModelByIndex, selectProviderByIndex } from '../../plugin-aicoder-handlers/menu-options.js';
import { handleClick, handleMouseDown, handleMouseDrag, handleMouseUp, handleWheelUp, handleWheelDown } from '../../plugin-aicoder-handlers/mouse-dispatcher.js';
import { rebuildMessagesFromHistorySnapshot, restoreState, persistState, getMessagePath } from '../../plugin-aicoder-state/history-restorer.js';
import { buildViewLayout, buildViewRows, clampTranscriptScroll, isTranscriptAtBottom, updateTranscriptFollowStateAfterNavigation, syncTranscriptAfterContentChange, scrollTranscriptToBottom, rowIndexFor, lastPromptRowIndex, normalizeSelectableRow, viewRowAt, effectiveCursorRow, currentSelection, moveSelectionVertical } from '../../plugin-aicoder-state/scroll-layout.js';
import { renderLines } from '../../plugin-aicoder-state/render-layout.js';

export const pluginId = constants.AICODER_SIDEBAR_PLUGIN_ID;
export const pluginOrder = 60;

export function createBuiltinPlugin(context: BuiltinPluginContext): AICoderPlugin {
    return new AICoderPlugin(context.requestRender, context.config, context.skills, context.promptTemplates);
}

export class AICoderPlugin implements SidebarPlugin {
    id = pluginId;
    label = 'aicoder';
    service: AICoderService;
    authStorage: AuthStorage;
    modelRegistry: ModelRegistry;
    nav: NavigationService;
    availableModels: string[] = ['model'];
    selectedModelIdx: number = 0;
    defaultOptions: AICoderOptions = createDefaultOptions(2048);
    options: AICoderOptions = createDefaultOptions(2048);
    providerOpen: boolean = false;
    modelOpen: boolean = false;
    optionsOpen: boolean = false;
    treeOpen: boolean = false;
    treeNodes: { id: string; prefix: string; label: string; isSelected: boolean }[] = [];
    selectedTreeIdx: number = 0;
    selectedHeaderSection: AICoderHeaderSection = 'model';
    selectedOptionIdx: number = 0;
    metadataParsed: boolean = true;
    cwd: string = '';
    skills: Skill[] = [];
    promptTemplates: PromptTemplate[] = [];
    messages: AICoderMessage[] = [];
    messageTree: Record<string, AICoderMessage> = {};
    attachments: Attachment[] = [];
    openFiles: string[] = [];
    draft: string = '';
    selectedSlashCommandIdx: number = 0;
    promptQueue: QueuedPromptEntry[] = [];
    steeringMessages: QueuedPromptEntry[] = [];
    followUpMessages: QueuedPromptEntry[] = [];
    activePromptDisplays: AICoderQueuedPrompt[] = [];
    promptSelectionAnchorCol: number | null = null;
    transcriptSelectionStartRow: number | null = null;
    transcriptSelectionEndRow: number | null = null;
    lastInnerWidth: number = 80;
    lastViewportHeight: number = constants.AICODER_DEFAULT_VIEWPORT_HEIGHT;
    transcriptScroll: number = 0;
    followTranscriptOutput: boolean = true;
    mouseInteraction: AICoderMouseInteraction | null = null;
    runtimeState = {
        endpoint: 'http://127.0.0.1:11434/api/generate', model: 'model', useThinkingModel: true, noOfParallelRequests: 1,
        navigateUpShortcut: ['up'], navigateDownShortcut: ['down'], navigateLeftShortcut: ['left'], navigateRightShortcut: ['right'],
        sendShortcut: ['enter'], clearShortcut: ['ctrl+l'], menuShortcut: ['space', 'enter'], attachShortcut: ['@'], refreshShortcut: ['ctrl+r'],
        summaryTriggerPercent: 0.8, outputBufferPercent: 0.5, summaryPercent: 0.2, defaultShowMode: 'parsed',
    };
    hasAppliedConfig: boolean = false;
    userSelectedModel: boolean = false;
    activeRequests: number = 0;
    nextRequestId: number = 1;
    nextQueuedPromptId: number = 1;
    requestRender: () => void;
    pendingLogWrites: Promise<void> = Promise.resolve();
    logDirectoryReady: Promise<void> | null = null;
    progressTimer: NodeJS.Timeout | null = null;

    constructor(requestRender: () => void = () => undefined, initialConfig?: Partial<Config>, skills: Skill[] = [], promptTemplates: PromptTemplate[] = []) {
        this.requestRender = requestRender;
        this.skills = skills;
        this.promptTemplates = promptTemplates;
        this.authStorage = AuthStorage.create();
        this.modelRegistry = ModelRegistry.create(this.authStorage);
        this.service = new AICoderService('http://127.0.0.1:11434/api/generate', this.modelRegistry);
        this.nav = new NavigationService();
        this.nav.resetCursor(0);
        this.configureRuntimeResources();
        if (initialConfig) this.applyRuntimeConfig(initialConfig);
    }

    commandLabel() { return 'aicoder'; }
    log(message: string): void { pluginLog(this.id, message); }
    describePath(p: string): string { return formatLogPath(this.cwd || process.cwd(), p); }
    summarizePrompt(t: string): string { const n = t.replace(/\s+/g, ' ').trim(); return n.length > 80 ? `${n.slice(0, 77)}...` : n; }
    logTextInteraction(a: string, s: 'prompt' | 'transcript', t: string): void { this.log(`${s} ${a} (${t.length} chars): ${JSON.stringify(t)}`); }
    notifyRender(): void { this.requestRender(); }
    hasAwaitingResponses(): boolean { return hasAwaitingResponses(this); }
    stopProgressUpdatesIfIdle(): void { stopProgressUpdatesIfIdle(this); }
    startProgressUpdates(): void { startProgressUpdates(this); }
    queueLogWrite(l: string): void { queueLogWrite(this, l); }
    appendStreamingLog(reqId: string, kind: 'thinking' | 'assistant', text: string): void { appendStreamingLog(this, reqId, kind, text); }
    flushPendingLogWrites(): Promise<void> { return flushPendingLogWrites(this); }
    createRequestId(): string { const id = String(this.nextRequestId); this.nextRequestId += 1; return id; }
    createQueuedPromptId(): string { const id = String(this.nextQueuedPromptId); this.nextQueuedPromptId += 1; return id; }
    generateId(): string { return Math.random().toString(36).substring(2, 10); }
    configureRuntimeResources(): void { getRuntime().setResources({ skills: this.skills, promptTemplates: this.promptTemplates }); }
    resetComposerState(): void { this.draft = ''; this.clearPromptSelection(); this.clearTranscriptSelection(); this.clearMouseInteraction(); this.selectedSlashCommandIdx = 0; this.attachments = []; this.nav.resetCursor(0); this.followTranscriptOutput = true; this.scrollTranscriptToBottom(); }
    appendSystemMessage(content: string): void {
        const parentId = this.messages.length > 0 ? this.messages[this.messages.length - 1].id : null;
        const msg: AICoderMessage = { id: this.generateId(), parentId, role: 'system', content };
        this.messages.push(msg); this.messageTree[msg.id] = msg;
        this.syncTranscriptAfterContentChange(); this.notifyRender();
    }
    selectedModel(): string { return this.availableModels[this.selectedModelIdx] || this.runtimeState.model; }
    selectedProvider(): string { return 'Ollama'; }
    refreshAvailableModels(): Promise<void> { return refreshAvailableModels(this); }
    headerSections(): AICoderHeaderSection[] { return ['provider', 'model']; }
    promptSelectionRange() { return promptSelectionRange(this.promptSelectionAnchorCol, this.nav.getCursorCol()); }
    clearPromptSelection() { this.promptSelectionAnchorCol = null; }
    transcriptSelectionRange() { return transcriptSelectionRange(this.transcriptSelectionStartRow, this.transcriptSelectionEndRow); }
    clearTranscriptSelection() { this.transcriptSelectionStartRow = null; this.transcriptSelectionEndRow = null; }
    clearMouseInteraction() { this.mouseInteraction = null; }
    buildViewLayout(w: number = this.lastInnerWidth, r: number = this.selectedRow(), h: number = this.lastViewportHeight) { return buildViewLayout(this, w, r, h); }
    buildViewRows(w: number = this.lastInnerWidth, r: number = this.selectedRow(), h: number = this.lastViewportHeight) { return buildViewRows(this, w, r, h); }
    clampTranscriptScroll() { clampTranscriptScroll(this); }
    isTranscriptAtBottom() { return isTranscriptAtBottom(this); }
    updateTranscriptFollowStateAfterNavigation(step: 1 | -1) { updateTranscriptFollowStateAfterNavigation(this, step); }
    syncTranscriptAfterContentChange() { syncTranscriptAfterContentChange(this); }
    scrollTranscriptToBottom() { scrollTranscriptToBottom(this); }
    rowIndexFor(k: any, idx?: number, midx?: number, w?: number, h?: number) { return rowIndexFor(this, k, idx, midx, w, h); }
    lastPromptRowIndex(w?: number, h?: number) { return lastPromptRowIndex(this, w, h); }
    normalizeSelectableRow(r: number, t: number, w?: number, h?: number) { return normalizeSelectableRow(this, r, t, w, h); }
    viewRowAt(r: number, w?: number, h?: number) { return viewRowAt(this, r, w, h); }
    effectiveCursorRow(t?: number, w?: number, h?: number) { return effectiveCursorRow(this, t, w, h); }
    setCursorRow(r: number, t: number = this.getRenderedLineCount()) { const nr = this.normalizeSelectableRow(r, t); this.nav.resetCursor(this.nav.getCursorCol(), nr); this.syncContextSelection(); }
    selectedRow(): number { return this.effectiveCursorRow(this.getRenderedLineCount(), this.lastInnerWidth, this.lastViewportHeight); }
    selectedIndex(): number | null { return this.selectedRow(); }
    currentSelection(w?: number) { return currentSelection(this, w); }
    syncContextSelection(): void {
        const s = this.currentSelection();
        if (s.kind === 'option-item') this.selectedOptionIdx = s.index;
        else if (s.kind === 'slash-command') this.selectedSlashCommandIdx = s.index;
        else if (s.kind === 'tree-item') this.selectedTreeIdx = s.index;
    }
    moveSelectionVertical(step: -1 | 1, totalLines: number) { moveSelectionVertical(this, step, totalLines); }
    selectedPromptText() { return selectedPromptText(this.draft, this.promptSelectionAnchorCol, this.nav.getCursorCol()); }
    selectedTranscriptText() { return selectedTranscriptText(this.buildViewLayout(), this.transcriptSelectionStartRow, this.transcriptSelectionEndRow); }
    setTranscriptSelection(s: number, e: number, log: boolean = false) { this.clearPromptSelection(); this.transcriptSelectionStartRow = s; this.transcriptSelectionEndRow = e; this.followTranscriptOutput = false; if (log) { const t = this.selectedTranscriptText(); if (t) this.logTextInteraction('selected', 'transcript', t); } }
    replacePromptSelection(r: string) { const res = replacePromptSelection(this.draft, this.promptSelectionAnchorCol, this.nav.getCursorCol(), r); this.draft = res.draft; this.nav.resetCursor(res.nextCursorCol, this.nav.getCursorRow()); this.clearPromptSelection(); this.clampTranscriptScroll(); }
    selectAllPrompt() { this.clearTranscriptSelection(); this.promptSelectionAnchorCol = 0; this.nav.resetCursor(this.draft.length, this.nav.getCursorRow()); const t = this.selectedPromptText(); if (t) this.logTextInteraction('selected', 'prompt', t); }
    selectAllTranscript() { const l = this.buildViewLayout(); if (l.transcriptRows.length > 0) this.setTranscriptSelection(0, l.transcriptRows.length - 1, true); }
    copyPromptSelection() { return copyPrompt(this); }
    copyTranscriptSelection() { return copyTranscript(this); }
    cutPromptSelection() { return cutPrompt(this); }
    pastePromptClipboard() { return pastePrompt(this); }
    hasTranscriptSelection() { return this.transcriptSelectionRange() !== null; }
    selectionTargetsTranscript(s: AICoderSelection) { return typeof this.viewRowAt(s.row)?.transcriptIndex === 'number'; }
    handleClipboardShortcut(k: any, s: AICoderSelection) { return handleClipboardShortcut(k, s, this); }
    promptRowsRange(l: AICoderViewLayout) { return promptRowsRange(l); }
    transcriptRowsRange(l: AICoderViewLayout) { return transcriptRowsRange(l); }
    promptPointerTarget(r: number, c: number, cl: boolean, w?: number, h?: number) { return promptPointerTarget(this.buildViewLayout(w, this.selectedRow(), h), r, c, cl); }
    transcriptPointerTarget(r: number, cl: boolean, w?: number, h?: number) { return transcriptPointerTarget(this.buildViewLayout(w, this.selectedRow(), h), r, cl); }
    logPromptSelectionIfPresent() { const t = this.selectedPromptText(); if (t) this.logTextInteraction('selected', 'prompt', t); }
    moveHeaderSection(step: 1 | -1) { moveHeaderSection(this, step); }
    headerSectionForColumn(col: number) { return headerSectionForColumn(this, col); }
    openOptionsMenu() { openOptionsMenu(this); }
    isOptionsToggleKey(k: any) { return this.matchesShortcut(k, this.runtimeState.menuShortcut); }
    adjustDecimalOption(k: constants.AICoderOptionKey, s: 1 | -1, m: number) { adjustDecimalOption(this.options, k, s, m); }
    adjustSelectedOption(s: 1 | -1) { adjustSelectedOption(this, s); }
    resetOptions() { this.options = { ...this.defaultOptions }; }
    isMessageMetadataOpen(idx: number) { return isMessageMetadataOpen(this.messages, idx); }
    ensureMetadataVisible(idx: number) { ensureMetadataVisible(this, idx); }
    toggleMessageMetadata(idx: number) { toggleMessageMetadata(this, idx); }
    toggleMetadataViewMode(idx: number) { toggleMetadataViewMode(this, idx); }
    toggleProviderMenu() { toggleProviderMenu(this); }
    toggleModelMenu() { toggleModelMenu(this); }
    toggleOptionsMenu() { toggleOptionsMenu(this); }
    selectModelByIndex(idx: number) { return selectModelByIndex(this, idx); }
    selectProviderByIndex(idx: number) { return selectProviderByIndex(this, idx); }
    async openModelMenuWithInstalledModels() { await this.refreshAvailableModels(); this.toggleModelMenu(); }
    viewQueuedPrompts() { return viewQueuedPrompts(this.activePromptDisplays, this.promptQueue, this.steeringMessages, this.followUpMessages); }
    persistedQueuedPrompts() { return persistedQueuedPrompts(this.promptQueue); }
    activeRequestIds() { return activeRequestIds(this.messages); }
    dispatchQueuedPrompts() { dispatchQueuedPrompts(this as any); }
    executeQueuedPrompt(p: QueuedPromptEntry) { return executeQueuedPrompt(this as any, p); }
    enqueuePrompt(p: QueuedPromptEntry, f: boolean) { enqueuePrompt(this as any, p, f); }
    matchesNavigateUp(k: any, s?: string) { return matchesNavigateUp(k, this.runtimeState.navigateUpShortcut, s); }
    matchesNavigateDown(k: any, s?: string) { return matchesNavigateDown(k, this.runtimeState.navigateDownShortcut, s); }
    matchesNavigateLeft(k: any) { return matchesNavigateLeft(k, this.runtimeState.navigateLeftShortcut); }
    matchesNavigateRight(k: any) { return matchesNavigateRight(k, this.runtimeState.navigateRightShortcut); }
    handleHorizontalNavigation(s: 1 | -1, sel: AICoderSelection) { return handleHorizontalNavigation(this, s, sel); }
    handleActionKey(sel: AICoderSelection) { return handleActionKey(this, sel); }
    getAvailableSlashCommands() { return getAvailableSlashCommands(this.draft, BUILTIN_SLASH_COMMANDS, this.promptTemplates, this.skills); }
    matchesShortcut(k: any, b: string[]) { return matchesShortcut(k, b); }
    addAttachment() { addAttachment(this); }
    currentLeafId(): string { return this.messages.length > 0 ? this.messages[this.messages.length - 1].id : ''; }
    updateTreeNodes(): void {
        const runtime = getRuntime();
        const tree = runtime.sessionManager.getTree();
        let flatNodes: any[] = [];
        {
            const { flattenSessionTree } = require('../../../src/interactive-ui/selectors-more/session-selector-tree.js');
            flatNodes = flattenSessionTree ? flattenSessionTree(tree, this.currentLeafId()) : [];
        }
        this.treeNodes = flatNodes.map((n: any) => ({ id: n.node?.entry?.id ?? '', prefix: n.prefix ?? '', label: n.node?.entry?.id?.substring(0, 8) ?? '', isSelected: false }));
    }
    rebuildMessagesFromHistorySnapshot() { const res = rebuildMessagesFromHistorySnapshot(this.generateId); this.messages = res.messages; this.messageTree = res.messageTree; this.promptQueue = []; this.steeringMessages = []; this.followUpMessages = []; this.activePromptDisplays = []; this.activeRequests = 0; this.treeOpen = false; this.selectedTreeIdx = 0; this.stopProgressUpdatesIfIdle(); this.transcriptScroll = 0; this.followTranscriptOutput = true; this.scrollTranscriptToBottom(); }
    getMessagePath(headId: string) { return getMessagePath(this.messageTree, headId); }
    tryHandleSlashCommand(t: string) { return executeSlashCommand(this as any, t); }
    getRenderedLineCount(w: number = this.lastInnerWidth, h: number = this.lastViewportHeight) { return this.buildViewRows(w, this.nav.getCursorRow() === 0 ? 0 : 1, h).length; }
    applyRuntimeConfig(config?: Partial<Config>) { applyRuntimeConfig(this, config); }
    renderLines(innerWidth: number, viewportHeight: number = this.lastViewportHeight): string[] { return renderLines(this, innerWidth, viewportHeight); }
    handleKey(ch: string, key: any, config: Config): Promise<SidebarCommand[]> { return handleKey(this, ch, key, config); }

    async sendMessage() {
        if (!this.draft.trim()) return;
        const draftText = this.draft.trim();
        if (await this.tryHandleSlashCommand(draftText)) return;
        const isFollowUp = draftText.startsWith('/followup ');
        const promptContent = isFollowUp ? draftText.slice(10).trim() : draftText;
        const queuedPrompt: QueuedPromptEntry = { id: this.createQueuedPromptId(), content: promptContent, attachments: [...this.attachments] };
        const completion = new Promise<void>((resolve, reject) => {
            queuedPrompt.onSettled = (error?: unknown) => {
                if (error) {
                    reject(error);
                } else {
                    resolve();
                }
            };
        });
        this.enqueuePrompt(queuedPrompt, isFollowUp);
        this.resetComposerState(); this.notifyRender(); this.dispatchQueuedPrompts();
        return completion;
    }

    onActivated(): SidebarCommand[] { if (this.availableModels.length <= 1) void this.refreshAvailableModels(); this.dispatchQueuedPrompts(); return []; }
    handleClick(area: Rect, col: number, row: number) { return handleClick(this, area, col, row); }
    handleMouseDown(area: Rect, col: number, row: number) { return handleMouseDown(this, area, col, row); }
    handleMouseDrag(area: Rect, col: number, row: number) { return handleMouseDrag(this, area, col, row); }
    handleMouseUp(area: Rect, col: number, row: number) { return handleMouseUp(this, area, col, row); }
    handleWheelUp(area: Rect, col: number, row: number) { return handleWheelUp(this, area, col, row); }
    handleWheelDown(area: Rect, col: number, row: number) { return handleWheelDown(this, area, col, row); }
    restoreState(cwd: string, state: any) { restoreState(this, cwd, state); }
    onOpenFilesChanged(files: string[]) { this.openFiles = [...files]; }
    onRootsChanged(roots: string[]) { if (roots.length > 0) { this.cwd = roots[0]; this.log(`changed workspace root to ${this.describePath(roots[0])}`); } }
    persistState() { return persistState(this); }
}
