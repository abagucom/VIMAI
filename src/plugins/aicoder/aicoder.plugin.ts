import { formatLogPath, pluginLog, pluginLogPath, SidebarPlugin, SidebarCommand } from '../../core/plugins.js';
import { Config } from '../../core/config.js';
import { Rect } from '../../core/layout.js';
import fs from 'fs-extra';
import path from 'path';
import { AICoderService } from './aicoder.service.js';
import { AICoderViewBuilder } from './view-builder.js';
import { NavigationService } from './navigation.service.js';
import { KeyboardController } from './keyboard.controller.js';
import { AICoderMessage, AICoderOptions, Attachment } from './aicoder.types.js';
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
const DEFAULT_AICODER_TEMPERATURE = 0.7;
const DEFAULT_AICODER_TOP_P = 0.9;
const DEFAULT_AICODER_TOP_K = 40;
const DEFAULT_AICODER_REPEAT_PENALTY = 1.1;
const AICODER_TOP_K_MIN = 10;
const AICODER_TOP_K_MAX = 100;
const AICODER_TOP_K_STEP = 10;
const AICODER_MAX_CONTEXT_SIZE = 32768;
const AICODER_DECIMAL_STEP = 0.1;
const AICODER_MIN_DECIMAL_OPTION = 0;
const AICODER_MAX_TEMPERATURE = 2.0;
const AICODER_MAX_TOP_P = 1.0;
const AICODER_MAX_REPEAT_PENALTY = 2.0;

type StreamingLogKind = 'thinking' | 'assistant';

function createDefaultOptions(numCtx: number): AICoderOptions {
    return {
        temperature: DEFAULT_AICODER_TEMPERATURE,
        top_p: DEFAULT_AICODER_TOP_P,
        top_k: DEFAULT_AICODER_TOP_K,
        num_ctx: numCtx,
        repeat_penalty: DEFAULT_AICODER_REPEAT_PENALTY,
    };
}

interface AICoderRuntimeState {
    endpoint: string;
    model: string;
    useThinkingModel: boolean;
    noOfParallelRequests: number;
    sendShortcut: string[];
    clearShortcut: string[];
    menuShortcut: string[];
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
    private defaultOptions: AICoderOptions = createDefaultOptions(DEFAULT_AICODER_TOKEN_COUNT);
    private options: AICoderOptions = createDefaultOptions(DEFAULT_AICODER_TOKEN_COUNT);
    private providerOpen: boolean = false;
    private modelOpen: boolean = false;
    private optionsOpen: boolean = false;
    private selectedOptionIdx: number = 0;
    private markdownParsed: boolean = true;
    private cwd: string = '';
    private messages: AICoderMessage[] = [];
    private attachments: Attachment[] = [];
    private openFiles: string[] = [];
    private draft: string = '';
    private runtimeState: AICoderRuntimeState = {
        endpoint: DEFAULT_AICODER_ENDPOINT,
        model: DEFAULT_AICODER_MODEL,
        useThinkingModel: true,
        noOfParallelRequests: 1,
        sendShortcut: ['enter'],
        clearShortcut: ['ctrl+l'],
        menuShortcut: ['space', 'enter'],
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
    private nextRequestId: number = 1;
    private requestRender: () => void;
    private pendingLogWrites: Promise<void> = Promise.resolve();
    private logDirectoryReady: Promise<void> | null = null;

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

    private ensureLogDirectory(): Promise<void> {
        if (!this.logDirectoryReady) {
            this.logDirectoryReady = fs.ensureDir(path.dirname(pluginLogPath(this.id)));
        }

        return this.logDirectoryReady;
    }

    private queueLogWrite(line: string): void {
        const logPath = pluginLogPath(this.id);
        this.pendingLogWrites = this.pendingLogWrites.then(async () => {
            await this.ensureLogDirectory();
            await fs.appendFile(logPath, line);
        });
    }

    private appendStreamingLog(requestId: string, kind: StreamingLogKind, text: string): void {
        if (!text) {
            return;
        }

        const prefix = kind === 'thinking' ? AICODER_LOG_THINKING_PREFIX : AICODER_LOG_ASSISTANT_PREFIX;
        this.queueLogWrite(`${new Date().toISOString()} [${requestId}] ${prefix}${text}\n`);
    }

    private flushPendingLogWrites(): Promise<void> {
        return this.pendingLogWrites;
    }

    private createRequestId(): string {
        const requestId = String(this.nextRequestId);
        this.nextRequestId += 1;
        return requestId;
    }

    private findPendingMessageIndex(requestId: string): number {
        return this.messages.findIndex(message => message.pending && message.requestId === requestId);
    }

    private isRequestPending(requestId: string | undefined): boolean {
        return typeof requestId === 'string' && this.messages.some(message => message.pending && message.requestId === requestId);
    }

    private buildRequestMessages(requestId: string): Array<{ role: AICoderMessage['role']; content: string }> {
        return this.messages
            .filter(message => !message.pending)
            .filter(message => !message.requestId || message.requestId === requestId || !this.isRequestPending(message.requestId))
            .map(message => ({ role: message.role, content: message.content }));
    }

    private updatePendingMessage(requestId: string, chunk: { content?: string; thinking?: string }): void {
        const messageIndex = this.findPendingMessageIndex(requestId);
        if (messageIndex === -1) {
            return;
        }

        const currentMessage = this.messages[messageIndex];
        this.messages[messageIndex] = {
            ...currentMessage,
            content: `${currentMessage.content}${chunk.content ?? ''}`,
            thinking: `${currentMessage.thinking ?? ''}${chunk.thinking ?? ''}`,
        };

        if (chunk.thinking) {
            this.appendStreamingLog(requestId, 'thinking', chunk.thinking);
        }

        if (chunk.content) {
            this.appendStreamingLog(requestId, 'assistant', chunk.content);
        }

        this.notifyRender();
    }

    private finalizePendingMessage(requestId: string, body: string, thinking: string): void {
        const messageIndex = this.findPendingMessageIndex(requestId);
        if (messageIndex === -1) {
            return;
        }

        if (!body && !thinking) {
            this.messages.splice(messageIndex, 1);
            return;
        }

        this.messages[messageIndex] = {
            role: 'assistant',
            content: body,
            ...(thinking ? { thinking } : {}),
        };
    }

    private failPendingMessage(requestId: string, error: unknown): void {
        const messageIndex = this.findPendingMessageIndex(requestId);
        const content = `Error: ${String(error)}`;

        if (messageIndex === -1) {
            this.messages.push({ role: 'system', content });
            return;
        }

        this.messages[messageIndex] = { role: 'system', content };
    }

    private resetOptions(): void {
        this.options = { ...this.defaultOptions };
    }

    private activeRequestIds(): Set<string> {
        return new Set(
            this.messages
                .filter(message => message.pending && typeof message.requestId === 'string')
                .map(message => message.requestId as string),
        );
    }

    private openOptionsMenu(): void {
        this.optionsOpen = true;
        this.modelOpen = false;
        this.providerOpen = false;
        this.selectedOptionIdx = Math.max(0, Math.min(this.selectedOptionIdx, constants.AICODER_OPTION_DEFINITIONS.length - 1));
    }

    private isOptionsToggleKey(key: any): boolean {
        return this.matchesShortcut(key, this.runtimeState.menuShortcut);
    }

    private shouldOpenOptionsMenu(key: any): boolean {
        return !this.optionsOpen
            && !this.modelOpen
            && !this.providerOpen
            && this.draft.length === 0
            && this.isOptionsToggleKey(key);
    }

    private moveSelectedOption(step: 1 | -1): void {
        if (constants.AICODER_OPTION_DEFINITIONS.length === 0) {
            this.selectedOptionIdx = 0;
            return;
        }

        this.selectedOptionIdx = (this.selectedOptionIdx + step + constants.AICODER_OPTION_DEFINITIONS.length)
            % constants.AICODER_OPTION_DEFINITIONS.length;
    }

    private adjustDecimalOption(key: constants.AICoderOptionKey, step: 1 | -1, max: number): void {
        const currentValue = Number(this.options[key] ?? AICODER_MIN_DECIMAL_OPTION);
        let nextValue = Number((currentValue + (step * AICODER_DECIMAL_STEP)).toFixed(1));
        if (nextValue > max) {
            nextValue = AICODER_MIN_DECIMAL_OPTION;
        } else if (nextValue < AICODER_MIN_DECIMAL_OPTION) {
            nextValue = max;
        }

        this.options[key] = nextValue;
    }

    private adjustSelectedOption(step: 1 | -1): void {
        const option = constants.AICODER_OPTION_DEFINITIONS[this.selectedOptionIdx];
        if (!option) {
            return;
        }

        switch (option.key) {
            case 'temperature':
                this.adjustDecimalOption(option.key, step, AICODER_MAX_TEMPERATURE);
                return;
            case 'top_p':
                this.adjustDecimalOption(option.key, step, AICODER_MAX_TOP_P);
                return;
            case 'repeat_penalty':
                this.adjustDecimalOption(option.key, step, AICODER_MAX_REPEAT_PENALTY);
                return;
            case 'top_k': {
                const currentValue = Number(this.options.top_k ?? AICODER_TOP_K_MIN);
                this.options.top_k = step > 0
                    ? (currentValue >= AICODER_TOP_K_MAX ? AICODER_TOP_K_MIN : currentValue + AICODER_TOP_K_STEP)
                    : (currentValue <= AICODER_TOP_K_MIN ? AICODER_TOP_K_MAX : currentValue - AICODER_TOP_K_STEP);
                return;
            }
            case 'num_ctx': {
                const currentValue = Number(this.options.num_ctx ?? LOWEST_AICODER_TOKEN_COUNT);
                this.options.num_ctx = step > 0
                    ? (currentValue >= AICODER_MAX_CONTEXT_SIZE ? LOWEST_AICODER_TOKEN_COUNT : currentValue * 2)
                    : (currentValue <= LOWEST_AICODER_TOKEN_COUNT ? AICODER_MAX_CONTEXT_SIZE : Math.max(LOWEST_AICODER_TOKEN_COUNT, Math.floor(currentValue / 2)));
                return;
            }
            case 'reset':
                this.resetOptions();
                return;
        }
    }

    private handleOptionsKey(key: any, config: Config): SidebarCommand[] {
        if (key.name === 'escape') {
            this.optionsOpen = false;
            return [];
        }

        if (InputDispatcher.matchesShortcutBindings(key, config.shortcuts.nav_up)) {
            this.moveSelectedOption(-1);
            return [];
        }

        if (InputDispatcher.matchesShortcutBindings(key, config.shortcuts.nav_down)) {
            this.moveSelectedOption(1);
            return [];
        }

        if (this.isOptionsToggleKey(key)) {
            this.optionsOpen = false;
            return [];
        }

        if (InputDispatcher.matchesShortcutBindings(key, config.shortcuts.nav_left)) {
            this.adjustSelectedOption(-1);
            return [];
        }

        if (InputDispatcher.matchesShortcutBindings(key, config.shortcuts.nav_right)) {
            this.adjustSelectedOption(1);
            return [];
        }

        return [];
    }

    private handleModelMenuKey(key: any, config: Config): SidebarCommand[] | null {
        if (!this.modelOpen) {
            return null;
        }

        if (key.name === 'escape' || InputDispatcher.matchesShortcutBindings(key, config.shortcuts.nav_left)) {
            this.modelOpen = false;
            return [];
        }

        if (this.availableModels.length === 0) {
            return [];
        }

        if (InputDispatcher.matchesShortcutBindings(key, config.shortcuts.nav_up)) {
            this.selectedModelIdx = (this.selectedModelIdx - 1 + this.availableModels.length) % this.availableModels.length;
            return [];
        }

        if (InputDispatcher.matchesShortcutBindings(key, config.shortcuts.nav_down)) {
            this.selectedModelIdx = (this.selectedModelIdx + 1) % this.availableModels.length;
            return [];
        }

        if (InputDispatcher.matchesShortcutBindings(key, config.shortcuts.nav_right) || this.isOptionsToggleKey(key)) {
            this.userSelectedModel = true;
            this.modelOpen = false;
            return [{ type: 'SetStatus' as any, payload: `Model switched to: ${this.selectedModel()}` }];
        }

        return [];
    }

    private handleProviderMenuKey(key: any, config: Config): SidebarCommand[] | null {
        if (!this.providerOpen) {
            return null;
        }

        if (
            key.name === 'escape'
            || this.isOptionsToggleKey(key)
            || InputDispatcher.matchesShortcutBindings(key, config.shortcuts.nav_left)
            || InputDispatcher.matchesShortcutBindings(key, config.shortcuts.nav_right)
        ) {
            this.providerOpen = false;
            return [];
        }

        return [];
    }

    private handleMenuKey(key: any, config: Config): SidebarCommand[] | null {
        const providerCommands = this.handleProviderMenuKey(key, config);
        if (providerCommands !== null) {
            return providerCommands;
        }

        const modelCommands = this.handleModelMenuKey(key, config);
        if (modelCommands !== null) {
            return modelCommands;
        }

        if (this.optionsOpen) {
            return this.handleOptionsKey(key, config);
        }

        if (this.shouldOpenOptionsMenu(key)) {
            this.openOptionsMenu();
            return [];
        }

        return null;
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
        const previousDefaultOptions = this.defaultOptions;

        this.runtimeState = {
            endpoint: aicoderConfig.endpoint,
            model: aicoderConfig.model,
            useThinkingModel: aicoderConfig.use_thinking_model,
            noOfParallelRequests: Math.max(1, aicoderConfig.no_of_parallel_requests),
            sendShortcut: [...aicoderConfig.send_shortcut],
            clearShortcut: [...aicoderConfig.clear_shortcut],
            menuShortcut: [...aicoderConfig.menu_shortcut],
            attachShortcut: [...aicoderConfig.attach_shortcut],
            refreshShortcut: [...aicoderConfig.refresh_shortcut],
            summaryTriggerPercent: aicoderConfig.summary_trigger_percent,
            outputBufferPercent: aicoderConfig.output_buffer_percent,
            summaryPercent: aicoderConfig.summary_percent,
            defaultShowMode: aicoderConfig.default_show_mode,
        };

        this.service.setEndpoint(this.runtimeState.endpoint);
        this.defaultOptions = createDefaultOptions(nextTokenCount);

        if (!this.hasAppliedConfig) {
            this.markdownParsed = this.runtimeState.defaultShowMode.toLowerCase() !== 'raw';
            this.resetOptions();
        } else if (this.options.num_ctx === previousDefaultOptions.num_ctx) {
            this.options = {
                ...this.options,
                num_ctx: this.defaultOptions.num_ctx,
            };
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
            '',
            '',
            innerWidth,
            this.nav.getScroll(),
            this.nav.getCursorCol(),
            {
                model: this.selectedModel(),
                options: this.options,
                modelOpen: this.modelOpen,
                optionsOpen: this.optionsOpen,
                selectedOptionIdx: this.selectedOptionIdx,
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
            '',
            '',
            innerWidth,
            this.nav.getScroll(),
            this.nav.getCursorCol(),
            {
                model: this.selectedModel(),
                options: this.options,
                modelOpen: this.modelOpen,
                optionsOpen: this.optionsOpen,
                selectedOptionIdx: this.selectedOptionIdx,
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

        const menuCommands = this.handleMenuKey(key, config);
        if (menuCommands !== null) {
            return menuCommands;
        }

        const result = KeyboardController.handle(
            ch,
            key,
            { draft: this.draft, cursorCol: this.nav.getCursorCol() },
            {
                send: this.runtimeState.sendShortcut,
                clear: this.runtimeState.clearShortcut,
            },
            {
                sendMessage: () => this.sendMessage(),
                clearMessages: () => {
                    const activeRequestIds = this.activeRequestIds();
                    this.messages = this.messages.filter(message => typeof message.requestId === 'string' && activeRequestIds.has(message.requestId));
                },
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
        const requestId = this.createRequestId();
        const requestAttachments = [...this.attachments];
        const userMsg: AICoderMessage = { role: 'user', content: originalDraft, requestId };
        const assistantMsg: AICoderMessage = { role: 'assistant', content: '', thinking: '', pending: true, requestId };
        this.messages.push(userMsg, assistantMsg);
        this.log(
            `sent prompt with ${requestAttachments.length} attachments using ${this.selectedModel()} `
            + `(${this.runtimeState.useThinkingModel ? 'thinking on' : 'thinking off'}): ${this.summarizePrompt(originalDraft)}`,
        );

        this.draft = '';
        this.nav.resetCursor(0);
        this.attachments = [];
        this.activeRequests += 1;
        this.notifyRender();

        try {
            const stream = this.service.chat(this.cwd, this.buildRequestMessages(requestId), requestAttachments, {
                endpoint: this.runtimeState.endpoint,
                model: this.selectedModel(),
                useThinkingModel: this.runtimeState.useThinkingModel,
            });
            let fullResponse = '';
            let fullThinking = '';
            for await (const chunk of stream) {
                this.updatePendingMessage(requestId, chunk);
                if (chunk.content) {
                    fullResponse += chunk.content;
                }
                if (chunk.thinking) {
                    fullThinking += chunk.thinking;
                }
            }
            const completedThinkingText = fullThinking.trim();
            const parsedResponse = this.parseSummaryResponse(fullResponse.trim());
            if (parsedResponse.summary) {
                updateHistorySummary(parsedResponse.summary);
                this.log('received a summary update');
            }

            this.finalizePendingMessage(requestId, parsedResponse.body, completedThinkingText);
            await this.flushPendingLogWrites();

            if (parsedResponse.body) {
                updateHistoryMemory(originalDraft, parsedResponse.body);
                recomputeHistorySummary(
                    this.options.num_ctx,
                    this.runtimeState.summaryTriggerPercent,
                    this.runtimeState.outputBufferPercent,
                    this.runtimeState.summaryPercent,
                );
                this.log(`received response from ${this.selectedModel()} (${parsedResponse.body.length} chars)`);
            }
            this.notifyRender();
        } catch (e) {
            this.failPendingMessage(requestId, e);
            await this.flushPendingLogWrites();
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

    private optionsToggleRow(): number {
        return this.modelOpen ? this.availableModels.length + 3 : 1;
    }

    private optionsStartRow(): number {
        return this.optionsToggleRow() + 1;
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
        if (this.modelOpen && row >= 2 && row < this.availableModels.length + 2) {
            const idx = row - 2; // Offset for header and border
            if (idx >= 0 && idx < this.availableModels.length) {
                this.selectedModelIdx = idx;
                this.userSelectedModel = true;
                this.modelOpen = false;
                return [{ type: 'SetStatus' as any, payload: `Model switched to: ${this.availableModels[idx]}` }];
            }
        }

        // Options toggling
        if (row === this.optionsToggleRow()) {
            if (this.optionsOpen) {
                this.optionsOpen = false;
            } else {
                this.openOptionsMenu();
            }
            return [];
        }

        // Parameter adjustment in Options menu
        if (this.optionsOpen && row >= this.optionsStartRow() && row < this.optionsStartRow() + constants.AICODER_OPTION_DEFINITIONS.length) {
            const keyIdx = row - this.optionsStartRow();
            if (keyIdx >= 0 && keyIdx < constants.AICODER_OPTION_DEFINITIONS.length) {
                this.selectedOptionIdx = keyIdx;
                this.adjustSelectedOption(1);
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
