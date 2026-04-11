import { formatLogPath, pluginLog, pluginLogPath, SidebarPlugin, SidebarCommand } from '../../core/plugins.js';
import { Config } from '../../core/config.js';
import { Rect } from '../../core/layout.js';
import fs from 'fs-extra';
import path from 'path';
import { AICoderService } from './aicoder.service.js';
import { AICoderViewBuilder } from './view-builder.js';
import { NavigationService } from './navigation.service.js';
import { KeyboardController } from './keyboard.controller.js';
import { Attachment } from './aicoder.types.js';
import * as constants from './aicoder.constants.js';
import { InputDispatcher } from '../../app/input-dispatch.js';
import {
    recomputeHistorySummary,
    updateHistoryMemory,
    updateHistorySummary,
} from '../history_memory/history_memory.plugin.js';

const DEFAULT_AICODER_ENDPOINT = 'http://127.0.0.1:11434/api/generate';
const DEFAULT_AICODER_MODEL = 'model';
const DEFAULT_AICODER_TOKEN_COUNT = 2048;
const LOWEST_AICODER_TOKEN_COUNT = 512;
const DEFAULT_AVAILABLE_MODELS = ['llama3', 'qwen2.5', 'codegemma', 'deepseek-r1', 'mistral'];
const MODEL_REFRESH_STATUS = 'Refreshed available models';
const MODEL_REFRESH_ERROR = 'Unable to refresh models';
const AICODER_REQUEST_LIMIT_MESSAGE = 'Error: request limit reached';
const AICODER_LOG_PROMPT_PREVIEW_LENGTH = 80;
const AICODER_LOG_THINKING_PREFIX = 'thinking> ';
const AICODER_LOG_ASSISTANT_PREFIX = 'assistant> ';

type StreamingLogKind = 'thinking' | 'assistant';

interface AICoderRuntimeState {
    endpoint: string;
    model: string;
    useThinkingModel: boolean;
    noOfParallelRequests: number;
    attachShortcut: string[];
    refreshShortcut: string[];
    summaryTriggerPercent: number;
    outputBufferPercent: number;
    summaryPercent: number;
    defaultShowMode: string;
}

export class AICoderPlugin implements SidebarPlugin {
    id = constants.AICODER_SIDEBAR_PLUGIN_ID;
    label = 'aicoder';
    private service: AICoderService;
    private nav: NavigationService;
    private availableModels: string[] = [];
    private selectedModelIdx: number = 0;
    private options: Record<string, any> = {
        temperature: 0.7,
        top_p: 0.9,
        top_k: 40,
        num_ctx: DEFAULT_AICODER_TOKEN_COUNT,
        repeat_penalty: 1.1
    };
    private providerOpen: boolean = false;
    private modelOpen: boolean = false;
    private optionsOpen: boolean = false;
    private markdownParsed: boolean = true;
    private cwd: string = '';
    private messages: any[] = [];
    private attachments: any[] = [];
    private openFiles: string[] = [];
    private draft: string = '';
    private streamingText: string = '';
    private streamingThinkingText: string = '';
    private runtimeState: AICoderRuntimeState = {
        endpoint: DEFAULT_AICODER_ENDPOINT,
        model: DEFAULT_AICODER_MODEL,
        useThinkingModel: true,
        noOfParallelRequests: 1,
        attachShortcut: ['@'],
        refreshShortcut: ['ctrl+r'],
        summaryTriggerPercent: 0.8,
        outputBufferPercent: 0.5,
        summaryPercent: 0.2,
        defaultShowMode: 'parsed',
    };
    private hasAppliedConfig: boolean = false;
    private userSelectedModel: boolean = false;
    private activeRequests: number = 0;
    private requestRender: () => void;
    private activeStreamingLogKind: StreamingLogKind | null = null;

    constructor(requestRender: () => void = () => undefined) {
        this.requestRender = requestRender;
        this.service = new AICoderService(DEFAULT_AICODER_ENDPOINT);
        this.nav = new NavigationService();
        this.availableModels = [DEFAULT_AICODER_MODEL, ...DEFAULT_AVAILABLE_MODELS];
    }

    commandLabel() { return 'aicoder'; }

    private log(message: string): void {
        pluginLog(this.id, message);
    }

    private describePath(targetPath: string): string {
        return formatLogPath(this.cwd || process.cwd(), targetPath);
    }

    private summarizePrompt(text: string): string {
        const normalized = text.replace(/\s+/g, ' ').trim();
        return normalized.length > AICODER_LOG_PROMPT_PREVIEW_LENGTH
            ? `${normalized.slice(0, AICODER_LOG_PROMPT_PREVIEW_LENGTH - 3)}...`
            : normalized;
    }

    private notifyRender(): void {
        this.requestRender();
    }

    private ensureStreamingLog(kind: StreamingLogKind): void {
        if (this.activeStreamingLogKind === kind) {
            return;
        }

        this.finalizeStreamingLog();
        const logPath = pluginLogPath(this.id);
        fs.ensureDirSync(path.dirname(logPath));
        fs.appendFileSync(
            logPath,
            `${new Date().toISOString()} ${kind === 'thinking' ? AICODER_LOG_THINKING_PREFIX : AICODER_LOG_ASSISTANT_PREFIX}`,
        );
        this.activeStreamingLogKind = kind;
    }

    private appendStreamingLog(kind: StreamingLogKind, text: string): void {
        if (!text) {
            return;
        }

        this.ensureStreamingLog(kind);
        fs.appendFileSync(pluginLogPath(this.id), text);
    }

    private finalizeStreamingLog(): void {
        if (this.activeStreamingLogKind === null) {
            return;
        }

        fs.appendFileSync(pluginLogPath(this.id), '\n');
        this.activeStreamingLogKind = null;
    }

    private clearStreamingState(): void {
        this.streamingText = '';
        this.streamingThinkingText = '';
        this.finalizeStreamingLog();
    }

    private appendStreamingChunk(chunk: { content?: string; thinking?: string }): void {
        if (chunk.thinking) {
            this.streamingThinkingText += chunk.thinking;
            this.appendStreamingLog('thinking', chunk.thinking);
        }

        if (chunk.content) {
            this.streamingText += chunk.content;
            this.appendStreamingLog('assistant', chunk.content);
        }

        this.notifyRender();
    }

    private static parseTokenCount(tokenCount: string): number {
        if (tokenCount === 'lowest') {
            return LOWEST_AICODER_TOKEN_COUNT;
        }

        const parsed = Number.parseInt(tokenCount, 10);
        return Number.isFinite(parsed) && parsed > 0 ? parsed : DEFAULT_AICODER_TOKEN_COUNT;
    }

    private matchesShortcut(key: any, bindings: string[]): boolean {
        if (InputDispatcher.matchesShortcutBindings(key, bindings)) {
            return true;
        }

        const normalizedFull = String(key?.full || '')
            .toLowerCase()
            .replace(/^c-/, 'ctrl+')
            .replace(/^m-/, 'alt+');

        if (normalizedFull && bindings.some(binding => binding.toLowerCase() === normalizedFull)) {
            return true;
        }

        const sequence = typeof key?.sequence === 'string' ? key.sequence : '';
        return sequence.length === 1 && bindings.some(binding => binding === sequence);
    }

    private applyRuntimeConfig(config?: Partial<Config>): void {
        const aicoderConfig = config?.aicoder;
        if (!aicoderConfig) {
            if (!this.hasAppliedConfig) {
                this.markdownParsed = this.runtimeState.defaultShowMode.toLowerCase() !== 'raw';
                this.hasAppliedConfig = true;
            }
            return;
        }

        const previousConfiguredModel = this.runtimeState.model;
        const nextTokenCount = AICoderPlugin.parseTokenCount(aicoderConfig.token_count);

        this.runtimeState = {
            endpoint: aicoderConfig.endpoint,
            model: aicoderConfig.model,
            useThinkingModel: aicoderConfig.use_thinking_model,
            noOfParallelRequests: Math.max(1, aicoderConfig.no_of_parallel_requests),
            attachShortcut: [...aicoderConfig.attach_shortcut],
            refreshShortcut: [...aicoderConfig.refresh_shortcut],
            summaryTriggerPercent: aicoderConfig.summary_trigger_percent,
            outputBufferPercent: aicoderConfig.output_buffer_percent,
            summaryPercent: aicoderConfig.summary_percent,
            defaultShowMode: aicoderConfig.default_show_mode,
        };

        this.service.setEndpoint(this.runtimeState.endpoint);
        this.options = {
            ...this.options,
            num_ctx: nextTokenCount,
        };

        if (!this.hasAppliedConfig) {
            this.markdownParsed = this.runtimeState.defaultShowMode.toLowerCase() !== 'raw';
        }

        if (!this.availableModels.includes(this.runtimeState.model)) {
            this.availableModels = [this.runtimeState.model, ...this.availableModels.filter(model => model !== this.runtimeState.model)];
        }

        if (!this.userSelectedModel || previousConfiguredModel !== this.runtimeState.model) {
            this.selectedModelIdx = Math.max(0, this.availableModels.indexOf(this.runtimeState.model));
        }

        this.hasAppliedConfig = true;
    }

    private selectedModel(): string {
        return this.availableModels[this.selectedModelIdx] || this.runtimeState.model;
    }

    private async refreshAvailableModels(): Promise<void> {
        try {
            const models = await this.service.listModels(this.runtimeState.endpoint);
            if (models.length === 0) {
                this.log('model refresh returned no models');
                return;
            }

            const selectedModel = this.selectedModel();
            this.availableModels = [this.runtimeState.model, ...models.filter(model => model !== this.runtimeState.model)];
            const preferredModel = this.userSelectedModel ? selectedModel : this.runtimeState.model;
            const preferredIndex = this.availableModels.indexOf(preferredModel);
            this.selectedModelIdx = preferredIndex === -1 ? 0 : preferredIndex;
            this.log(`loaded ${models.length} models from ${this.runtimeState.endpoint}`);
        } catch {
            if (!this.availableModels.includes(this.runtimeState.model)) {
                this.availableModels = [this.runtimeState.model];
                this.selectedModelIdx = 0;
            }
            this.log(`model refresh failed for ${this.runtimeState.endpoint}`);
        }
    }

    private parseSummaryResponse(content: string): { summary: string | null; body: string } {
        if (!content.startsWith('SUMMARY_UPDATE:')) {
            return { summary: null, body: content };
        }

        const bodyMarker = '\nBODY:';
        const markerIndex = content.indexOf(bodyMarker);
        if (markerIndex === -1) {
            return { summary: content.slice('SUMMARY_UPDATE:'.length).trim() || null, body: '' };
        }

        return {
            summary: content.slice('SUMMARY_UPDATE:'.length, markerIndex).trim() || null,
            body: content.slice(markerIndex + bodyMarker.length).trim(),
        };
    }

    private getRenderedLineCount(innerWidth: number = 80): number {
        return AICoderViewBuilder.renderLines(
            this.messages,
            this.attachments,
            this.draft,
            this.streamingText,
            this.streamingThinkingText,
            innerWidth,
            this.nav.getScroll(),
            this.nav.getCursorCol(),
            {
                model: this.selectedModel(),
                options: this.options,
                modelOpen: this.modelOpen,
                optionsOpen: this.optionsOpen,
                providerOpen: this.providerOpen,
                availableModels: this.availableModels,
                markdownParsed: this.markdownParsed,
            }
        ).length;
    }

    private addAttachment() {
        const preferredOpenFile = this.openFiles[this.openFiles.length - 1];
        if (preferredOpenFile) {
            this.attachments.push({ path: preferredOpenFile, type: 'file' });
            this.log(`attached ${this.describePath(preferredOpenFile)}`);
            return;
        }

        const workspaceRoot = this.cwd || process.cwd();
        const preferredPath = path.join(workspaceRoot, 'vimai.toml');
        const attachmentPath = fs.existsSync(preferredPath) ? preferredPath : workspaceRoot;
        this.attachments.push({ path: attachmentPath, type: 'context' });
        this.log(`attached ${this.describePath(attachmentPath)}`);
    }

    renderLines(innerWidth: number): string[] {
        return AICoderViewBuilder.renderLines(
            this.messages,
            this.attachments,
            this.draft,
            this.streamingText,
            this.streamingThinkingText,
            innerWidth,
            this.nav.getScroll(),
            this.nav.getCursorCol(),
            {
                model: this.selectedModel(),
                options: this.options,
                modelOpen: this.modelOpen,
                optionsOpen: this.optionsOpen,
                providerOpen: this.providerOpen,
                availableModels: this.availableModels,
                markdownParsed: this.markdownParsed,
            }
        );
    }

    async handleKey(ch: string, key: any, config: Config): Promise<SidebarCommand[]> {
        this.applyRuntimeConfig(config);

        if (this.matchesShortcut(key, this.runtimeState.attachShortcut)) {
            this.addAttachment();
            return [];
        }

        if (this.modelOpen && this.matchesShortcut(key, this.runtimeState.refreshShortcut)) {
            try {
                await this.refreshAvailableModels();
                return [{ type: 'SetStatus' as any, payload: MODEL_REFRESH_STATUS }];
            } catch {
                return [{ type: 'SetError' as any, payload: MODEL_REFRESH_ERROR }];
            }
        }

        const result = KeyboardController.handle(
            ch,
            key,
            { draft: this.draft, cursorCol: this.nav.getCursorCol() },
            {
                sendMessage: () => this.sendMessage(),
                clearMessages: () => { this.messages = []; },
                addAttachment: () => { this.addAttachment(); }
            }
        );
        this.draft = result.draft;
        this.nav.resetCursor(result.cursorCol);

        // Handle vertical movement (from NavigationService)
        const totalLines = Math.max(1, this.getRenderedLineCount());
        if (key?.name === 'up') {
            this.nav.moveCursorVertical(-1, totalLines, 20);
        } else if (key?.name === 'down') {
            this.nav.moveCursorVertical(1, totalLines, 20);
        }

        return result.commands;
    }

    async sendMessage() {
        if (!this.draft.trim()) return;
        if (this.activeRequests >= this.runtimeState.noOfParallelRequests) {
            this.messages.push({ role: 'system', content: AICODER_REQUEST_LIMIT_MESSAGE });
            this.log('request ignored because the parallel request limit was reached');
            this.notifyRender();
            return;
        }

        const originalDraft = this.draft;
        const userMsg = { role: 'user' as const, content: originalDraft };
        this.messages.push(userMsg);
        this.log(
            `sent prompt with ${this.attachments.length} attachments using ${this.selectedModel()} `
            + `(${this.runtimeState.useThinkingModel ? 'thinking on' : 'thinking off'}): ${this.summarizePrompt(originalDraft)}`,
        );

        this.draft = '';
        this.nav.resetCursor(0);
        this.clearStreamingState();
        this.activeRequests += 1;
        this.notifyRender();

        try {
            const stream = this.service.chat(this.cwd, this.messages, this.attachments, {
                endpoint: this.runtimeState.endpoint,
                model: this.selectedModel(),
                useThinkingModel: this.runtimeState.useThinkingModel,
            });
            let fullResponse = '';
            for await (const chunk of stream) {
                this.appendStreamingChunk(chunk);
                if (chunk.content) {
                    fullResponse += chunk.content;
                }
            }
            const parsedResponse = this.parseSummaryResponse(fullResponse.trim());
            if (parsedResponse.summary) {
                updateHistorySummary(parsedResponse.summary);
                this.log('received a summary update');
            }

            if (parsedResponse.body) {
                this.messages.push({ role: 'assistant', content: parsedResponse.body });
                updateHistoryMemory(originalDraft, parsedResponse.body);
                recomputeHistorySummary(
                    this.options.num_ctx,
                    this.runtimeState.summaryTriggerPercent,
                    this.runtimeState.outputBufferPercent,
                    this.runtimeState.summaryPercent,
                );
                this.log(`received response from ${this.selectedModel()} (${parsedResponse.body.length} chars)`);
            }
            this.clearStreamingState();
            this.attachments = [];
            this.notifyRender();
        } catch (e) {
            this.clearStreamingState();
            this.messages.push({ role: 'system', content: `Error: ${e}` });
            this.log(`request failed: ${String(e)}`);
            this.notifyRender();
        } finally {
            this.activeRequests = Math.max(0, this.activeRequests - 1);
        }
    }

    onActivated(): SidebarCommand[] {
        if (this.availableModels.length <= 1) {
            void this.refreshAvailableModels();
        }

        return [];
    }

    handleClick(area: Rect, col: number, row: number): SidebarCommand[] {
        // Logic to toggle menus based on click coordinates
        // Row 0 is the header: AICODER | Provider: Ollama | Model: ... | View: ...
        if (row === 0) {
            const lineText = `AICODER | Provider: Ollama | Model: ${this.availableModels[this.selectedModelIdx]} | View: ${this.markdownParsed ? 'Parsed' : 'Raw'}`;
            const parts = lineText.split('|');
            let currentPos = 0;
            for (let i = 0; i < parts.length; i++) {
                const partLen = parts[i].length;
                if (col >= currentPos && col < currentPos + partLen) {
                    if (parts[i].includes('Provider')) {
                        this.providerOpen = !this.providerOpen;
                        if (this.providerOpen) { this.modelOpen = false; this.optionsOpen = false; }
                    } else if (parts[i].includes('Model')) {
                        this.modelOpen = !this.modelOpen;
                        if (this.modelOpen) { this.providerOpen = false; this.optionsOpen = false; }
                    } else if (parts[i].includes('View')) {
                        this.markdownParsed = !this.markdownParsed;
                    }
                    return [];
                }
                currentPos += partLen + 1;
            }
        }

        // Row 1-N if Model Menu is open
        if (this.modelOpen && row >= 1 && row <= this.availableModels.length + 1) {
            const idx = row - 2; // Offset for header and border
            if (idx >= 0 && idx < this.availableModels.length) {
                this.selectedModelIdx = idx;
                this.userSelectedModel = true;
                this.modelOpen = false;
                return [{ type: 'SetStatus' as any, payload: `Model switched to: ${this.availableModels[idx]}` }];
            }
        }

        // Options toggling
        if (row === (this.modelOpen ? this.availableModels.length + 2 : 1)) {
            if (col < 15) { // Clicking "Options: [+]"
                this.optionsOpen = !this.optionsOpen;
                if (this.optionsOpen) { this.modelOpen = false; this.providerOpen = false; }
                return [];
            }
        }

        // Parameter adjustment in Options menu
        if (this.optionsOpen && row > 1 && row < 8) {
            const optKeys = ['temperature', 'top_p', 'top_k', 'num_ctx', 'repeat_penalty'];
            const keyIdx = row - (this.modelOpen ? this.availableModels.length + 3 : 2);
            if (keyIdx >= 0 && keyIdx < optKeys.length) {
                const key = optKeys[keyIdx];
                if (key === 'num_ctx') {
                    this.options[key] = this.options[key] >= 32768 ? 512 : this.options[key] * 2;
                } else if (key === 'top_k') {
                    this.options[key] = this.options[key] >= 100 ? 10 : this.options[key] + 10;
                } else {
                    this.options[key] = Number((this.options[key] + 0.1).toFixed(1));
                    if (this.options[key] > 2.0) this.options[key] = 0.0;
                }
            }
        }

        return [];
    }

    restoreState(cwd: string, state: any): void {
        this.cwd = cwd;
        if (state) {
            this.draft = state.draft || '';
            this.messages = state.messages || [];
            this.attachments = state.attachments || [];
            this.selectedModelIdx = state.selectedModelIdx || 0;
            this.options = state.options || this.options;
            this.userSelectedModel = typeof state.selectedModelIdx === 'number';
            this.nav.resetCursor(this.draft.length);
        }
    }

    onOpenFilesChanged(files: string[]): void {
        this.openFiles = [...files];
    }

    onRootsChanged(roots: string[]): void {
        if (roots.length > 0) {
            this.cwd = roots[0];
            this.log(`changed workspace root to ${this.describePath(roots[0])}`);
        }
    }

    persistState(): any {
        return {
            draft: this.draft,
            messages: this.messages,
            attachments: this.attachments,
            selectedModelIdx: this.selectedModelIdx,
            options: this.options
        };
    }
}
