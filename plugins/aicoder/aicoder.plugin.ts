import { BuiltinPluginContext, formatLogPath, pluginLog, pluginLogPath, SidebarPlugin, SidebarCommand } from '../../src/core/plugins.js';
import { Config } from '../../src/core/config.js';
import { Rect } from '../../src/core/layout.js';
import { ChatResponseMetadata } from '../../src/core/ai.service.js';
import fs from 'fs-extra';
import path from 'path';
import { AICoderService } from './aicoder.service.js';
import { ClipboardService } from './clipboard.service.js';
import { AICoderViewBuilder } from './view-builder.js';
import { NavigationService } from './navigation.service.js';
import { KeyboardController } from './keyboard.controller.js';
import { AICoderHeaderSection, AICoderMessage, AICoderOptions, AICoderQueuedPrompt, AICoderViewLayout, AICoderViewRow, Attachment } from './aicoder.types.js';
import * as constants from './aicoder.constants.js';
import { InputDispatcher } from '../../src/app/input-dispatch.js';
import { Skill } from '../../src/core/skills.js';
import { PromptTemplate, expandPromptTemplate, parseCommandArgs } from '../../src/core/prompt-templates.js';
import {
    executeCompaction,
    getHistorySnapshot,
    updateHistoryMemory,
    updateHistorySummary,
    getRuntime
} from '../../src/core/history-memory.js';
import { AuthStorage } from '../../src/core/auth-storage.js';
import { ModelRegistry } from '../../src/core/model-registry.js';
import { exportFromFile } from '../../src/core/export-html/index.js';
import { BUILTIN_SLASH_COMMANDS } from '../../src/core/slash-commands.js';

const DEFAULT_AICODER_ENDPOINT = 'http://127.0.0.1:11434/api/generate';
const DEFAULT_AICODER_MODEL = 'model';
const DEFAULT_AICODER_TOKEN_COUNT = 2048;
const LOWEST_AICODER_TOKEN_COUNT = 512;
const DEFAULT_AICODER_PROVIDER = 'Ollama';
const DEFAULT_AVAILABLE_PROVIDERS = [DEFAULT_AICODER_PROVIDER];
const MODEL_REFRESH_STATUS = 'Refreshed available models';
const MODEL_REFRESH_ERROR = 'Unable to refresh models';
const AICODER_LOG_PROMPT_PREVIEW_LENGTH = 80;
const AICODER_LOG_THINKING_PREFIX = 'thinking> ';
const AICODER_LOG_ASSISTANT_PREFIX = 'assistant> ';
const AICODER_PROVIDER_SWITCHED_PREFIX = 'Provider switched to: ';
const AICODER_QUEUED_PROMPT_LOG_PREFIX = 'queued prompt';
const AICODER_SELECTION_LOG_ACTION = 'selected';
const AICODER_COPY_LOG_ACTION = 'copied';
const AICODER_CUT_LOG_ACTION = 'cut';
const AICODER_PASTE_LOG_ACTION = 'pasted';
const AICODER_PROMPT_SCOPE = 'prompt';
const AICODER_TRANSCRIPT_SCOPE = 'transcript';
const AICODER_GENERIC_MOUSE_SCOPE = 'generic';
const AICODER_PROMPT_MOUSE_SCOPE = 'prompt';
const AICODER_TRANSCRIPT_MOUSE_SCOPE = 'transcript';
const AICODER_COMPOSER_CONTENT_OFFSET = 2;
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
const DEFAULT_AICODER_VIEWPORT_HEIGHT = constants.AICODER_DEFAULT_VIEWPORT_HEIGHT;
const DEFAULT_AICODER_SIDEBAR_WIDTH = 80;
const AICODER_RECENT_SESSION_LIMIT = 5;
const AICODER_TEMP_SESSION_DIR = 'temp';
const AICODER_CHANGELOG_FILE_LIMIT = 5;
const AICODER_CHANGELOG_LINE_LIMIT = 8;
const AICODER_SUPPORTED_SLASH_COMMAND_NAMES = new Set([
    'settings',
    'model',
    'scoped-models',
    'export',
    'import',
    'copy',
    'login',
    'logout',
    'name',
    'session',
    'changelog',
    'hotkeys',
    'fork',
    'clone',
    'tree',
    'new',
    'compact',
    'resume',
    'reload',
    'quit',
]);
const AICODER_IMPORT_USAGE = 'Usage: /import <session.jsonl>';
const AICODER_RESUME_USAGE = 'Usage: /resume <session.jsonl>';
const AICODER_EXPORT_USAGE = 'Usage: /export [output.html|output.jsonl]';
const AICODER_FORK_USAGE = 'Usage: /fork <node-id>';
const AICODER_SCOPED_MODELS_USAGE = 'Usage: /scoped-models <model-id...>|reset';
const AICODER_LOGIN_USAGE = 'Usage: /login <provider> <api-key>';
const AICODER_LOGOUT_USAGE = 'Usage: /logout [provider]';
const AICODER_NO_ASSISTANT_COPY = 'No assistant response is available to copy yet.';
const AICODER_QUIT_HINT = 'Use Ctrl+C in the terminal to quit VIMAI.';

export const pluginId = constants.AICODER_SIDEBAR_PLUGIN_ID;
export const pluginOrder = 60;

export function createBuiltinPlugin(context: BuiltinPluginContext): AICoderPlugin {
    return new AICoderPlugin(context.requestRender, context.config, context.skills, context.promptTemplates);
}

type StreamingLogKind = 'thinking' | 'assistant';

type AICoderSelection =
    | { row: number; kind: 'header'; section: AICoderHeaderSection }
    | { row: number; kind: 'provider-item'; index: number }
    | { row: number; kind: 'model-item'; index: number }
    | { row: number; kind: 'options-toggle' }
    | { row: number; kind: 'option-item'; index: number }
    | { row: number; kind: 'metadata-toggle'; messageIndex: number }
    | { row: number; kind: 'metadata-view-toggle'; messageIndex: number }
    | { row: number; kind: 'prompt' }
    | { row: number; kind: 'slash-command'; index: number }
    | { row: number; kind: 'tree-item'; index: number }
    | { row: number; kind: 'content' };

type AICoderClipboardScope = typeof AICODER_PROMPT_SCOPE | typeof AICODER_TRANSCRIPT_SCOPE;
type AICoderMouseScope = typeof AICODER_GENERIC_MOUSE_SCOPE | typeof AICODER_PROMPT_MOUSE_SCOPE | typeof AICODER_TRANSCRIPT_MOUSE_SCOPE;

interface AICoderMouseInteraction {
    scope: AICoderMouseScope;
    moved: boolean;
    anchorPromptOffset?: number;
    anchorTranscriptIndex?: number;
}

function createDefaultOptions(numCtx: number): AICoderOptions {
    return {
        temperature: DEFAULT_AICODER_TEMPERATURE,
        top_p: DEFAULT_AICODER_TOP_P,
        top_k: DEFAULT_AICODER_TOP_K,
        num_ctx: numCtx,
        repeat_penalty: DEFAULT_AICODER_REPEAT_PENALTY,
        steeringMode: 'all',
        compaction: {
            enabled: true,
            reserveTokens: 16384,
            keepRecentTokens: 20000,
        },
    };
}

interface AICoderRuntimeState {
    endpoint: string;
    model: string;
    useThinkingModel: boolean;
    noOfParallelRequests: number;
    navigateUpShortcut: string[];
    navigateDownShortcut: string[];
    navigateLeftShortcut: string[];
    navigateRightShortcut: string[];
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

interface QueuedPromptEntry extends AICoderQueuedPrompt {
    onSettled?: () => void;
}

export class AICoderPlugin implements SidebarPlugin {
    id = pluginId;
    label = 'aicoder';
    private service: AICoderService;
    private authStorage: AuthStorage;
    private modelRegistry: ModelRegistry;
    private nav: NavigationService;
    private availableModels: string[] = [];
    private selectedModelIdx: number = 0;
    private defaultOptions: AICoderOptions = createDefaultOptions(DEFAULT_AICODER_TOKEN_COUNT);
    private options: AICoderOptions = createDefaultOptions(DEFAULT_AICODER_TOKEN_COUNT);
    private providerOpen: boolean = false;
    private modelOpen: boolean = false;
    private optionsOpen: boolean = false;
    private treeOpen: boolean = false;
    private treeNodes: { id: string; prefix: string; label: string; isSelected: boolean }[] = [];
    private selectedTreeIdx: number = 0;
    private selectedHeaderSection: AICoderHeaderSection = 'model';
    private selectedOptionIdx: number = 0;
    private metadataParsed: boolean = true;
    private cwd: string = '';
    private skills: Skill[] = [];
    private promptTemplates: PromptTemplate[] = [];
    private messages: AICoderMessage[] = [];
    private messageTree: Record<string, AICoderMessage> = {};
    private attachments: Attachment[] = [];
    private openFiles: string[] = [];
    private draft: string = '';
    private selectedSlashCommandIdx: number = 0;
    private promptQueue: QueuedPromptEntry[] = [];
    private steeringMessages: QueuedPromptEntry[] = [];
    private followUpMessages: QueuedPromptEntry[] = [];
    private activePromptDisplays: AICoderQueuedPrompt[] = [];
    private promptSelectionAnchorCol: number | null = null;
    private transcriptSelectionStartRow: number | null = null;
    private transcriptSelectionEndRow: number | null = null;
    private lastInnerWidth: number = DEFAULT_AICODER_SIDEBAR_WIDTH;
    private lastViewportHeight: number = DEFAULT_AICODER_VIEWPORT_HEIGHT;
    private transcriptScroll: number = 0;
    private followTranscriptOutput: boolean = true;
    private mouseInteraction: AICoderMouseInteraction | null = null;
    private runtimeState: AICoderRuntimeState = {
        endpoint: DEFAULT_AICODER_ENDPOINT,
        model: DEFAULT_AICODER_MODEL,
        useThinkingModel: true,
        noOfParallelRequests: 1,
        navigateUpShortcut: ['up'],
        navigateDownShortcut: ['down'],
        navigateLeftShortcut: ['left'],
        navigateRightShortcut: ['right'],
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
    private nextQueuedPromptId: number = 1;
    private requestRender: () => void;
    private pendingLogWrites: Promise<void> = Promise.resolve();
    private logDirectoryReady: Promise<void> | null = null;
    private progressTimer: NodeJS.Timeout | null = null;

    constructor(requestRender: () => void = () => undefined, initialConfig?: Partial<Config>, skills: Skill[] = [], promptTemplates: PromptTemplate[] = []) {
        this.requestRender = requestRender;
        this.skills = skills;
        this.promptTemplates = promptTemplates;
        this.authStorage = AuthStorage.create();
        this.modelRegistry = ModelRegistry.create(this.authStorage);
        this.service = new AICoderService(DEFAULT_AICODER_ENDPOINT, this.modelRegistry);
        this.nav = new NavigationService();
        this.nav.resetCursor(0);
        this.availableModels = [DEFAULT_AICODER_MODEL];
        this.configureRuntimeResources();
        if (initialConfig) {
            this.applyRuntimeConfig(initialConfig);
        }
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

    private logTextInteraction(action: string, scope: AICoderClipboardScope, text: string): void {
        this.log(`${scope} ${action} (${text.length} chars): ${JSON.stringify(text)}`);
    }

    private notifyRender(): void {
        this.requestRender();
    }

    private hasAwaitingResponses(): boolean {
        return this.messages.some(message => message.pending && message.awaitingResponse);
    }

    private stopProgressUpdatesIfIdle(): void {
        if (this.hasAwaitingResponses() || !this.progressTimer) {
            return;
        }

        clearInterval(this.progressTimer);
        this.progressTimer = null;
    }

    private startProgressUpdates(): void {
        if (this.progressTimer || !this.hasAwaitingResponses()) {
            return;
        }

        this.progressTimer = setInterval(() => {
            let updated = false;
            this.messages = this.messages.map(message => {
                if (!message.pending || !message.awaitingResponse) {
                    return message;
                }

                updated = true;
                return {
                    ...message,
                    pendingStatusFrame: ((message.pendingStatusFrame ?? 0) + 1) % constants.AICODER_PROGRESS_FRAMES.length,
                };
            });

            if (updated) {
                this.notifyRender();
                return;
            }

            this.stopProgressUpdatesIfIdle();
        }, constants.AICODER_PROGRESS_INTERVAL_MS);

        this.progressTimer.unref?.();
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

    private createQueuedPromptId(): string {
        const promptId = String(this.nextQueuedPromptId);
        this.nextQueuedPromptId += 1;
        return promptId;
    }

    private generateId(): string {
        return Math.random().toString(36).substring(2, 10);
    }

    private configureRuntimeResources(): void {
        getRuntime().setResources({
            skills: this.skills,
            promptTemplates: this.promptTemplates,
        });
    }

    private resetComposerState(): void {
        this.draft = '';
        this.clearPromptSelection();
        this.clearTranscriptSelection();
        this.clearMouseInteraction();
        this.selectedSlashCommandIdx = 0;
        this.attachments = [];
        this.nav.resetCursor(0);
        this.followTranscriptOutput = true;
        this.scrollTranscriptToBottom();
    }

    private appendSystemMessage(content: string): void {
        const parentId = this.messages.length > 0 ? this.messages[this.messages.length - 1].id : null;
        const message: AICoderMessage = {
            id: this.generateId(),
            parentId,
            role: 'system',
            content,
        };

        this.messages.push(message);
        this.messageTree[message.id] = message;
        this.syncTranscriptAfterContentChange();
        this.notifyRender();
    }

    private extractSessionMessageText(content: string | Array<{ type: string; text?: string }>): string {
        if (typeof content === 'string') {
            return content;
        }

        return content
            .filter((part): part is { type: 'text'; text: string } => part.type === 'text' && typeof part.text === 'string')
            .map((part) => part.text)
            .join('');
    }

    private rebuildMessagesFromHistorySnapshot(): void {
        const sessionEntries = getRuntime().sessionManager.getEntries();
        const rebuiltMessages: AICoderMessage[] = [];
        const rebuiltTree: Record<string, AICoderMessage> = {};
        let parentId: string | null = null;
        let pendingUserMessage: AICoderMessage | null = null;

        for (const entry of sessionEntries) {
            if (entry.type !== 'message') {
                continue;
            }

            const legacyMessage = entry.message as { request?: unknown; response?: unknown };
            const legacyRequest = typeof legacyMessage.request === 'string' ? legacyMessage.request : '';
            const legacyResponse = typeof legacyMessage.response === 'string' ? legacyMessage.response : '';
            if (legacyRequest || legacyResponse) {
                const userMessage: AICoderMessage = {
                    id: this.generateId(),
                    parentId,
                    role: 'user',
                    content: legacyRequest,
                };
                const assistantMessage: AICoderMessage = {
                    id: this.generateId(),
                    parentId: userMessage.id,
                    role: 'assistant',
                    content: legacyResponse,
                };

                rebuiltMessages.push(userMessage, assistantMessage);
                rebuiltTree[userMessage.id] = userMessage;
                rebuiltTree[assistantMessage.id] = assistantMessage;
                parentId = assistantMessage.id;
                pendingUserMessage = null;
                continue;
            }

            if (entry.message.role === 'user') {
                const request = this.extractSessionMessageText(entry.message.content);
                if (!request) {
                    pendingUserMessage = null;
                    continue;
                }

                pendingUserMessage = {
                    id: this.generateId(),
                    parentId,
                    role: 'user',
                    content: request,
                };
                continue;
            }

            if (entry.message.role !== 'assistant' || !pendingUserMessage) {
                continue;
            }

            const response = this.extractSessionMessageText(entry.message.content);
            const assistantMessage: AICoderMessage = {
                id: this.generateId(),
                parentId: pendingUserMessage.id,
                role: 'assistant',
                content: response,
            };

            rebuiltMessages.push(pendingUserMessage, assistantMessage);
            rebuiltTree[pendingUserMessage.id] = pendingUserMessage;
            rebuiltTree[assistantMessage.id] = assistantMessage;
            parentId = assistantMessage.id;
            pendingUserMessage = null;
        }

        this.messages = rebuiltMessages;
        this.messageTree = rebuiltTree;
        this.promptQueue = [];
        this.steeringMessages = [];
        this.followUpMessages = [];
        this.activePromptDisplays = [];
        this.activeRequests = 0;
        this.treeOpen = false;
        this.selectedTreeIdx = 0;
        this.stopProgressUpdatesIfIdle();
        this.transcriptScroll = 0;
        this.followTranscriptOutput = true;
        this.scrollTranscriptToBottom();
    }

    private resolveSlashCommandPath(rawPath: string): string {
        if (path.isAbsolute(rawPath)) {
            return path.normalize(rawPath);
        }

        return path.resolve(this.cwd || process.cwd(), rawPath);
    }

    private async writeTemporarySessionFile(): Promise<string> {
        const runtime = getRuntime();
        const sessionManager = runtime.sessionManager;
        const header = sessionManager.getHeader() ?? {
            type: 'session' as const,
            version: 3,
            id: this.generateId(),
            timestamp: new Date().toISOString(),
            cwd: this.cwd || process.cwd(),
        };
        const tempDir = path.join(this.cwd || process.cwd(), AICODER_TEMP_SESSION_DIR);
        const tempFilePath = path.join(tempDir, `vimai-session-${Date.now()}.jsonl`);
        const content = [
            JSON.stringify(header),
            ...sessionManager.getEntries().map(entry => JSON.stringify(entry)),
        ].join('\n') + '\n';

        await fs.ensureDir(tempDir);
        await fs.writeFile(tempFilePath, content, 'utf8');
        return tempFilePath;
    }

    private async listRecentSessionFiles(limit: number): Promise<string[]> {
        const runtime = getRuntime();
        const sessionDir = runtime.sessionManager.getSessionDir();
        if (!sessionDir || !(await fs.pathExists(sessionDir))) {
            return [];
        }

        const currentSessionFile = runtime.sessionManager.getSessionFile();
        const sessionFiles = (await fs.readdir(sessionDir))
            .filter(fileName => fileName.endsWith('.jsonl'))
            .map(fileName => path.join(sessionDir, fileName));

        const filesWithStats = await Promise.all(sessionFiles.map(async filePath => ({
            filePath,
            stats: await fs.stat(filePath),
        })));

        return filesWithStats
            .sort((left, right) => right.stats.mtimeMs - left.stats.mtimeMs)
            .map(entry => entry.filePath)
            .filter(filePath => filePath !== currentSessionFile)
            .slice(0, limit);
    }

    private parseSlashCommand(text: string): { name: string; argsText: string } {
        const trimmedText = text.trim();
        const firstSpaceIndex = trimmedText.indexOf(' ');

        return {
            name: (firstSpaceIndex === -1 ? trimmedText.slice(1) : trimmedText.slice(1, firstSpaceIndex)).toLowerCase(),
            argsText: firstSpaceIndex === -1 ? '' : trimmedText.slice(firstSpaceIndex + 1).trim(),
        };
    }

    private getSupportedBuiltinSlashCommands() {
        return BUILTIN_SLASH_COMMANDS.filter(command => AICODER_SUPPORTED_SLASH_COMMAND_NAMES.has(command.name));
    }

    private getKnownProviderIds(): string[] {
        const providers = new Set<string>();
        for (const model of this.modelRegistry.getAll()) {
            providers.add(model.provider.toLowerCase());
        }

        providers.add(DEFAULT_AICODER_PROVIDER.toLowerCase());
        return [...providers].sort((left, right) => left.localeCompare(right));
    }

    private resolveProviderId(rawProvider: string): string {
        const normalizedProvider = rawProvider.trim().toLowerCase();
        const knownProviders = this.getKnownProviderIds();
        const match = knownProviders.find(provider => provider.toLowerCase() === normalizedProvider);
        return match ?? normalizedProvider;
    }

    private extractUnreleasedChangelogLines(content: string): string[] {
        const lines = content.split(/\r?\n/);
        const unreleasedIndex = lines.findIndex(line => /^##\s*\[?unreleased\]?/i.test(line.trim()));
        if (unreleasedIndex === -1) {
            return [];
        }

        const sectionLines: string[] = [];
        for (let index = unreleasedIndex + 1; index < lines.length; index += 1) {
            const line = lines[index];
            const trimmed = line.trim();
            if (/^##\s+/.test(trimmed)) {
                break;
            }

            if (!trimmed) {
                continue;
            }

            sectionLines.push(trimmed);
        }

        return sectionLines;
    }

    private async handleScopedModelsCommand(argsText: string): Promise<void> {
        const requestedModels = parseCommandArgs(argsText).map(model => model.trim()).filter(Boolean);
        if (requestedModels.length === 0) {
            const lines = [
                AICODER_SCOPED_MODELS_USAGE,
                `Scoped models: ${this.availableModels.join(', ')}`,
            ];
            this.appendSystemMessage(lines.join('\n'));
            return;
        }

        if (requestedModels.length === 1 && ['reset', 'all'].includes(requestedModels[0].toLowerCase())) {
            this.userSelectedModel = false;
            await this.refreshAvailableModels();
            this.appendSystemMessage('Model scope reset to all available models.');
            return;
        }

        const knownModelLookup = new Map<string, string>();
        for (const model of this.modelRegistry.getAll()) {
            knownModelLookup.set(model.id.toLowerCase(), model.id);
        }
        for (const model of this.availableModels) {
            knownModelLookup.set(model.toLowerCase(), model);
        }

        const scopedModels = Array.from(new Set(
            requestedModels
                .map(model => knownModelLookup.get(model.toLowerCase()))
                .filter((model): model is string => typeof model === 'string'),
        ));

        if (scopedModels.length === 0) {
            this.appendSystemMessage(`${AICODER_SCOPED_MODELS_USAGE}\nNone of the requested models are available.`);
            return;
        }

        const previousModel = this.selectedModel();
        this.availableModels = scopedModels;
        const retainedModelIndex = this.availableModels.indexOf(previousModel);
        this.selectedModelIdx = retainedModelIndex === -1 ? 0 : retainedModelIndex;
        this.userSelectedModel = retainedModelIndex !== -1;

        const unknownModels = requestedModels.filter(model => !knownModelLookup.has(model.toLowerCase()));
        const lines = [
            `Scoped models updated: ${this.availableModels.join(', ')}`,
            `Active model: ${this.selectedModel()}`,
        ];

        if (unknownModels.length > 0) {
            lines.push(`Ignored unknown models: ${unknownModels.join(', ')}`);
        }

        this.appendSystemMessage(lines.join('\n'));
    }

    private async handleLoginCommand(argsText: string): Promise<void> {
        const [rawProvider, apiKey] = parseCommandArgs(argsText);
        if (!rawProvider || !apiKey) {
            const knownProviders = this.getKnownProviderIds();
            const lines = [
                AICODER_LOGIN_USAGE,
                `Known providers: ${knownProviders.length > 0 ? knownProviders.join(', ') : '(none detected)'}`,
            ];
            this.appendSystemMessage(lines.join('\n'));
            return;
        }

        const provider = this.resolveProviderId(rawProvider);
        this.authStorage.setRuntimeApiKey(provider, apiKey);
        this.modelRegistry.refresh();
        await this.refreshAvailableModels();
        this.appendSystemMessage(`Configured runtime auth for provider "${provider}".`);
        this.log(`configured runtime auth for provider ${provider}`);
    }

    private async handleLogoutCommand(argsText: string): Promise<void> {
        const [rawProvider] = parseCommandArgs(argsText);
        const knownProviders = this.getKnownProviderIds();

        if (!rawProvider) {
            for (const provider of knownProviders) {
                this.authStorage.removeRuntimeApiKey(provider);
            }
            this.modelRegistry.refresh();
            await this.refreshAvailableModels();
            this.appendSystemMessage(`${AICODER_LOGOUT_USAGE}\nCleared runtime auth overrides for known providers.`);
            this.log('cleared runtime auth overrides');
            return;
        }

        const provider = this.resolveProviderId(rawProvider);
        this.authStorage.removeRuntimeApiKey(provider);
        if (this.authStorage.has(provider)) {
            this.authStorage.remove(provider);
        }

        this.modelRegistry.refresh();
        await this.refreshAvailableModels();
        this.appendSystemMessage(`Removed auth for provider "${provider}".`);
        this.log(`removed auth for provider ${provider}`);
    }

    private async handleChangelogCommand(argsText: string): Promise<void> {
        const [rawFilter] = parseCommandArgs(argsText);
        const workspaceRoot = this.cwd || process.cwd();
        const changelogFiles: string[] = [];

        const rootChangelogPath = path.join(workspaceRoot, 'CHANGELOG.md');
        if (await fs.pathExists(rootChangelogPath)) {
            changelogFiles.push(rootChangelogPath);
        }

        const packagesPath = path.join(workspaceRoot, 'packages');
        if (await fs.pathExists(packagesPath)) {
            const packageNames = await fs.readdir(packagesPath);
            for (const packageName of packageNames) {
                const changelogPath = path.join(packagesPath, packageName, 'CHANGELOG.md');
                if (await fs.pathExists(changelogPath)) {
                    changelogFiles.push(changelogPath);
                }
            }
        }

        if (changelogFiles.length === 0) {
            this.appendSystemMessage('No CHANGELOG.md files were found in the current workspace.');
            return;
        }

        const normalizedFilter = rawFilter?.trim().toLowerCase();
        const filteredFiles = normalizedFilter
            ? changelogFiles.filter(filePath => filePath.toLowerCase().includes(normalizedFilter))
            : changelogFiles;

        if (filteredFiles.length === 0) {
            this.appendSystemMessage(`No changelog files matched "${rawFilter}".`);
            return;
        }

        const lines = ['Changelog (Unreleased)'];
        let sectionCount = 0;
        for (const filePath of filteredFiles.slice(0, AICODER_CHANGELOG_FILE_LIMIT)) {
            const content = await fs.readFile(filePath, 'utf-8');
            const unreleasedLines = this.extractUnreleasedChangelogLines(content).slice(0, AICODER_CHANGELOG_LINE_LIMIT);
            if (unreleasedLines.length === 0) {
                continue;
            }

            lines.push(path.relative(workspaceRoot, filePath) || path.basename(filePath));
            for (const line of unreleasedLines) {
                lines.push(`  ${line}`);
            }
            sectionCount += 1;
        }

        if (sectionCount === 0) {
            this.appendSystemMessage('No [Unreleased] changelog entries were found in the selected files.');
            return;
        }

        if (filteredFiles.length > AICODER_CHANGELOG_FILE_LIMIT) {
            lines.push(`Showing first ${AICODER_CHANGELOG_FILE_LIMIT} changelog files. Use /changelog <filter> to narrow.`);
        }

        this.appendSystemMessage(lines.join('\n'));
    }

    private async handleReloadCommand(): Promise<void> {
        this.modelRegistry.refresh();
        this.configureRuntimeResources();
        await this.refreshAvailableModels();
        this.appendSystemMessage('Reloaded models, skills, and prompt templates.');
        this.log('reloaded runtime resources');
    }

    private handleQuitCommand(): void {
        this.appendSystemMessage(AICODER_QUIT_HINT);
    }

    private async handleCopyCommand(): Promise<void> {
        const lastAssistantMessage = [...this.messages].reverse().find(message => message.role === 'assistant' && message.content.trim().length > 0);
        if (!lastAssistantMessage) {
            this.appendSystemMessage(AICODER_NO_ASSISTANT_COPY);
            return;
        }

        await ClipboardService.writeText(lastAssistantMessage.content);
        this.logTextInteraction(AICODER_COPY_LOG_ACTION, AICODER_TRANSCRIPT_SCOPE, lastAssistantMessage.content);
        this.appendSystemMessage('Copied the last assistant response to the clipboard.');
    }

    private handleNameCommand(argsText: string): void {
        const runtime = getRuntime();
        if (!argsText) {
            this.appendSystemMessage(`Session name: ${runtime.sessionManager.getSessionName() ?? '(unnamed)'}`);
            return;
        }

        runtime.sessionManager.appendSessionInfo(argsText);
        this.appendSystemMessage(`Session name set to: ${argsText}`);
    }

    private handleSessionCommand(): void {
        const runtime = getRuntime();
        const snapshot = getHistorySnapshot();
        const sessionManager = runtime.sessionManager;
        const header = sessionManager.getHeader();
        const lines = [
            'Session Info',
            `Name: ${sessionManager.getSessionName() ?? '(unnamed)'}`,
            `Turns: ${snapshot.items.length}`,
            `Summary: ${snapshot.summary ? 'present' : 'none'}`,
            `Cwd: ${sessionManager.getCwd()}`,
            `File: ${sessionManager.getSessionFile() ?? '(in memory)'}`,
        ];

        if (header?.parentSession) {
            lines.push(`Parent: ${header.parentSession}`);
        }

        this.appendSystemMessage(lines.join('\n'));
    }

    private handleHotkeysCommand(): void {
        const lines = [
            'Hotkeys',
            `Send: ${this.runtimeState.sendShortcut.join(', ')}`,
            `Clear: ${this.runtimeState.clearShortcut.join(', ')}`,
            `Attach: ${this.runtimeState.attachShortcut.join(', ')}`,
            `Refresh models: ${this.runtimeState.refreshShortcut.join(', ')}`,
            `Navigate up: ${this.runtimeState.navigateUpShortcut.join(', ')}`,
            `Navigate down: ${this.runtimeState.navigateDownShortcut.join(', ')}`,
            `Navigate left: ${this.runtimeState.navigateLeftShortcut.join(', ')}`,
            `Navigate right: ${this.runtimeState.navigateRightShortcut.join(', ')}`,
            `Menu/action: ${this.runtimeState.menuShortcut.join(', ')}`,
            'Type / in the composer to browse slash commands.',
        ];

        this.appendSystemMessage(lines.join('\n'));
    }

    private async handleExportCommand(argsText: string): Promise<void> {
        const [rawTargetPath] = parseCommandArgs(argsText);
        const runtime = getRuntime();
        let sourceSessionFile = runtime.sessionManager.getSessionFile();

        if (!sourceSessionFile) {
            sourceSessionFile = await this.writeTemporarySessionFile();
        }

        const defaultOutputPath = path.join(
            this.cwd || process.cwd(),
            `${path.basename(sourceSessionFile, '.jsonl')}.html`,
        );
        const outputPath = rawTargetPath ? this.resolveSlashCommandPath(rawTargetPath) : defaultOutputPath;

        await fs.ensureDir(path.dirname(outputPath));

        if (outputPath.endsWith('.jsonl')) {
            if (path.resolve(outputPath) !== path.resolve(sourceSessionFile)) {
                await fs.copy(sourceSessionFile, outputPath);
            }
        } else {
            await exportFromFile(sourceSessionFile, outputPath);
        }

        this.log(`exported session to ${this.describePath(outputPath)}`);
        this.appendSystemMessage(`Exported session to ${outputPath}`);
    }

    private async handleImportCommand(argsText: string): Promise<void> {
        const [rawSourcePath] = parseCommandArgs(argsText);
        if (!rawSourcePath) {
            this.appendSystemMessage(AICODER_IMPORT_USAGE);
            return;
        }

        const sourcePath = this.resolveSlashCommandPath(rawSourcePath);
        await getRuntime().importFromJsonl(sourcePath);
        this.cwd = getRuntime().cwd;
        this.rebuildMessagesFromHistorySnapshot();
        this.appendSystemMessage(`Imported session from ${sourcePath}`);
        this.log(`imported session from ${this.describePath(sourcePath)}`);
    }

    private async handleResumeCommand(argsText: string): Promise<void> {
        const [rawSessionPath] = parseCommandArgs(argsText);
        if (!rawSessionPath) {
            const recentSessions = await this.listRecentSessionFiles(AICODER_RECENT_SESSION_LIMIT);
            if (recentSessions.length === 0) {
                this.appendSystemMessage(`${AICODER_RESUME_USAGE}\nNo recent session files were found.`);
                return;
            }

            const lines = [AICODER_RESUME_USAGE, 'Recent sessions:'];
            for (const sessionPath of recentSessions) {
                lines.push(`- ${sessionPath}`);
            }
            this.appendSystemMessage(lines.join('\n'));
            return;
        }

        const sessionPath = this.resolveSlashCommandPath(rawSessionPath);
        await getRuntime().switchSession(sessionPath);
        this.cwd = getRuntime().cwd;
        this.rebuildMessagesFromHistorySnapshot();
        this.appendSystemMessage(`Resumed session ${sessionPath}`);
        this.log(`resumed session ${this.describePath(sessionPath)}`);
    }

    private async handleForkCommand(nodeId: string): Promise<void> {
        if (!nodeId) {
            this.appendSystemMessage(AICODER_FORK_USAGE);
            return;
        }

        if (!this.messageTree[nodeId]) {
            this.appendSystemMessage(`Node ${nodeId} not found.`);
            return;
        }

        const runtime = getRuntime();
        await runtime.fork(nodeId);
        this.messages = this.getMessagePath(nodeId);
        this.log(`Forked conversation from node ${nodeId}`);
        this.notifyRender();
    }

    private async handleNewCommand(): Promise<void> {
        const runtime = getRuntime();
        await runtime.newSession();
        this.messages = [];
        this.messageTree = {};
        this.log('Started new session');
        this.notifyRender();
    }

    private handleTreeCommand(): void {
        this.treeOpen = !this.treeOpen;
        if (this.treeOpen) {
            this.updateTreeNodes();
            this.selectedTreeIdx = this.treeNodes.findIndex(node => node.id === this.currentLeafId());
            if (this.selectedTreeIdx === -1) {
                this.selectedTreeIdx = 0;
            }
        }
        this.notifyRender();
    }

    private async handleCloneCommand(): Promise<void> {
        const runtime = getRuntime();
        await runtime.fork(this.currentLeafId(), 'at');
        this.log('Cloned current session');
        this.notifyRender();
    }

    private handleCompactCommand(): void {
        this.log('Manually triggering context compaction...');
        if (!this.options.compaction) {
            this.appendSystemMessage('Compaction settings are not configured.');
            return;
        }

        executeCompaction(
            this.options.compaction.enabled,
            this.options.compaction.reserveTokens,
            this.options.compaction.keepRecentTokens,
            this.options.num_ctx,
            this.runtimeState.endpoint,
            this.selectedModel(),
            true,
        ).catch(err => {
            this.log(`Failed to compact session: ${err}`);
            this.appendSystemMessage(`Compaction failed: ${String(err)}`);
        });
    }

    private async tryHandleSlashCommand(draftText: string): Promise<boolean> {
        if (!draftText.startsWith('/')) {
            return false;
        }

        const { name, argsText } = this.parseSlashCommand(draftText);
        if (!AICODER_SUPPORTED_SLASH_COMMAND_NAMES.has(name)) {
            return false;
        }

        this.resetComposerState();
        this.notifyRender();

        try {
            switch (name) {
                case 'settings':
                    this.openOptionsMenu();
                    this.setCursorRow(this.rowIndexFor('options-toggle'));
                    this.notifyRender();
                    return true;
                case 'model':
                    await this.openModelMenuWithInstalledModels();
                    return true;
                case 'scoped-models':
                    await this.handleScopedModelsCommand(argsText);
                    return true;
                case 'copy':
                    await this.handleCopyCommand();
                    return true;
                case 'login':
                    await this.handleLoginCommand(argsText);
                    return true;
                case 'logout':
                    await this.handleLogoutCommand(argsText);
                    return true;
                case 'name':
                    this.handleNameCommand(argsText);
                    return true;
                case 'session':
                    this.handleSessionCommand();
                    return true;
                case 'changelog':
                    await this.handleChangelogCommand(argsText);
                    return true;
                case 'hotkeys':
                    this.handleHotkeysCommand();
                    return true;
                case 'export':
                    await this.handleExportCommand(argsText);
                    return true;
                case 'import':
                    await this.handleImportCommand(argsText);
                    return true;
                case 'resume':
                    await this.handleResumeCommand(argsText);
                    return true;
                case 'fork':
                    await this.handleForkCommand(argsText);
                    return true;
                case 'new':
                    await this.handleNewCommand();
                    return true;
                case 'tree':
                    this.handleTreeCommand();
                    return true;
                case 'clone':
                    await this.handleCloneCommand();
                    return true;
                case 'compact':
                    this.handleCompactCommand();
                    return true;
                case 'reload':
                    await this.handleReloadCommand();
                    return true;
                case 'quit':
                    this.handleQuitCommand();
                    return true;
                default:
                    return false;
            }
        } catch (error) {
            const errorMessage = error instanceof Error ? error.message : String(error);
            this.log(`command /${name} failed: ${errorMessage}`);
            this.appendSystemMessage(`/${name} failed: ${errorMessage}`);
            return true;
        }
    }

    private getMessagePath(headId: string): AICoderMessage[] {
        const path: AICoderMessage[] = [];
        let currentId: string | null = headId;
        while (currentId && this.messageTree[currentId]) {
            path.push(this.messageTree[currentId]);
            currentId = this.messageTree[currentId].parentId;
        }
        return path.reverse();
    }

    private viewQueuedPrompts(): AICoderQueuedPrompt[] {
        const activePrompts = this.activePromptDisplays.map(prompt => ({
            id: prompt.id,
            content: prompt.content,
            attachments: [...prompt.attachments],
            status: 'active' as const,
        }));

        const queuedPrompts = this.promptQueue.map(prompt => ({
            id: prompt.id,
            content: prompt.content,
            attachments: [...prompt.attachments],
            status: 'queued' as const,
        }));

        const steeringPrompts = this.steeringMessages.map(prompt => ({
            id: prompt.id,
            content: `[Steering] ${prompt.content}`,
            attachments: [...prompt.attachments],
            status: 'queued' as const,
        }));

        const followUpPrompts = this.followUpMessages.map(prompt => ({
            id: prompt.id,
            content: `[Follow-Up] ${prompt.content}`,
            attachments: [...prompt.attachments],
            status: 'queued' as const,
        }));

        return [...activePrompts, ...queuedPrompts, ...steeringPrompts, ...followUpPrompts];
    }

    private persistedQueuedPrompts(): AICoderQueuedPrompt[] {
        return this.promptQueue.map(prompt => ({
            id: prompt.id,
            content: prompt.content,
            attachments: [...prompt.attachments],
        }));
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

    private mergeMetadata(current: ChatResponseMetadata | undefined, next: ChatResponseMetadata | undefined): ChatResponseMetadata | undefined {
        if (!next) {
            return current;
        }

        return {
            ...(current ?? {}),
            ...next,
        };
    }

    private updatePendingMessage(requestId: string, chunk: { content?: string; thinking?: string; metadata?: ChatResponseMetadata }): void {
        const messageIndex = this.findPendingMessageIndex(requestId);
        if (messageIndex === -1) {
            return;
        }

        const currentMessage = this.messages[messageIndex];
        const hasVisibleResponse = !!chunk.content || !!chunk.thinking;
        this.messages[messageIndex] = {
            ...currentMessage,
            content: `${currentMessage.content}${chunk.content ?? ''}`,
            thinking: `${currentMessage.thinking ?? ''}${chunk.thinking ?? ''}`,
            metadata: this.mergeMetadata(currentMessage.metadata, chunk.metadata),
            awaitingResponse: hasVisibleResponse ? false : currentMessage.awaitingResponse,
            pendingStatusFrame: hasVisibleResponse ? undefined : currentMessage.pendingStatusFrame,
        };
        this.messageTree[currentMessage.id] = this.messages[messageIndex];

        if (chunk.thinking) {
            this.appendStreamingLog(requestId, 'thinking', chunk.thinking);
        }

        if (chunk.content) {
            this.appendStreamingLog(requestId, 'assistant', chunk.content);
        }

        this.stopProgressUpdatesIfIdle();
        this.syncTranscriptAfterContentChange();
        this.notifyRender();
    }

    private finalizePendingMessage(requestId: string, body: string, thinking: string, metadata?: ChatResponseMetadata): void {
        const messageIndex = this.findPendingMessageIndex(requestId);
        if (messageIndex === -1) {
            return;
        }

        const currentMessage = this.messages[messageIndex];

        if (!body && !thinking && !metadata) {
            this.messages.splice(messageIndex, 1);
            return;
        }

        this.messages[messageIndex] = {
            id: currentMessage.id,
            parentId: currentMessage.parentId,
            role: 'assistant',
            content: body,
            ...(thinking ? { thinking } : {}),
            ...(metadata ? { metadata } : {}),
            ...(currentMessage.metadataOpen ? { metadataOpen: currentMessage.metadataOpen } : {}),
        };
        this.messageTree[currentMessage.id] = this.messages[messageIndex];

        this.stopProgressUpdatesIfIdle();
        this.syncTranscriptAfterContentChange();
    }

    private failPendingMessage(requestId: string, error: unknown): void {
        const messageIndex = this.findPendingMessageIndex(requestId);
        const content = `Error: ${String(error)}`;

        if (messageIndex === -1) {
            const parentId = this.messages.length > 0 ? this.messages[this.messages.length - 1].id : null;
            const msg: AICoderMessage = { id: this.generateId(), parentId, role: 'system', content };
            this.messages.push(msg);
            this.messageTree[msg.id] = msg;
            this.stopProgressUpdatesIfIdle();
            return;
        }

        const currentMessage = this.messages[messageIndex];
        this.messages[messageIndex] = { id: currentMessage.id, parentId: currentMessage.parentId, role: 'system', content };
        this.messageTree[currentMessage.id] = this.messages[messageIndex];
        this.stopProgressUpdatesIfIdle();
        this.syncTranscriptAfterContentChange();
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

    private headerSections(): AICoderHeaderSection[] {
        return ['provider', 'model'];
    }

    private selectedProvider(): string {
        return DEFAULT_AVAILABLE_PROVIDERS[0];
    }

    private promptSelectionRange(): { start: number; end: number } | null {
        if (this.promptSelectionAnchorCol === null || this.promptSelectionAnchorCol === this.nav.getCursorCol()) {
            return null;
        }

        return {
            start: Math.min(this.promptSelectionAnchorCol, this.nav.getCursorCol()),
            end: Math.max(this.promptSelectionAnchorCol, this.nav.getCursorCol()),
        };
    }

    private clearPromptSelection(): void {
        this.promptSelectionAnchorCol = null;
    }

    private transcriptSelectionRange(): { start: number; end: number } | null {
        if (this.transcriptSelectionStartRow === null || this.transcriptSelectionEndRow === null) {
            return null;
        }

        return {
            start: Math.min(this.transcriptSelectionStartRow, this.transcriptSelectionEndRow),
            end: Math.max(this.transcriptSelectionStartRow, this.transcriptSelectionEndRow),
        };
    }

    private clearTranscriptSelection(): void {
        this.transcriptSelectionStartRow = null;
        this.transcriptSelectionEndRow = null;
    }

    private clearMouseInteraction(): void {
        this.mouseInteraction = null;
    }

    private buildViewLayout(
        innerWidth: number = this.lastInnerWidth,
        selectedRow: number = this.selectedRow(),
        viewportHeight: number = this.lastViewportHeight,
    ): AICoderViewLayout {
        const promptSelection = this.promptSelectionRange();
        const layout = AICoderViewBuilder.buildLayout(
            this.messages,
            this.attachments,
            this.draft,
            '',
            '',
            innerWidth,
            this.transcriptScroll,
            this.nav.getCursorCol(),
            {
                provider: this.selectedProvider(),
                availableProviders: DEFAULT_AVAILABLE_PROVIDERS,
                model: this.selectedModel(),
                options: this.options,
                modelOpen: this.modelOpen,
                optionsOpen: this.optionsOpen,
                treeOpen: this.treeOpen,
                treeNodes: this.treeNodes,
                selectedTreeIdx: this.selectedTreeIdx,
                selectedOptionIdx: this.selectedOptionIdx,
                providerOpen: this.providerOpen,
                availableModels: this.availableModels,
                metadataParsed: this.metadataParsed,
                queuedPrompts: this.viewQueuedPrompts(),
                selectedHeaderSection: this.selectedHeaderSection,
                selectedRow,
                promptSelectionStart: promptSelection?.start,
                promptSelectionEnd: promptSelection?.end,
                transcriptSelectionStartRow: this.transcriptSelectionStartRow ?? undefined,
                transcriptSelectionEndRow: this.transcriptSelectionEndRow ?? undefined,
                availableSlashCommands: this.getAvailableSlashCommands(),
                selectedSlashCommandIdx: this.selectedSlashCommandIdx,
            },
            viewportHeight,
        );
        this.transcriptScroll = layout.transcriptScroll;
        return layout;
    }

    private buildViewRows(
        innerWidth: number = this.lastInnerWidth,
        selectedRow: number = this.selectedRow(),
        viewportHeight: number = this.lastViewportHeight,
    ): AICoderViewRow[] {
        return this.buildViewLayout(innerWidth, selectedRow, viewportHeight).rows;
    }

    private clampTranscriptScroll(): void {
        const layout = this.buildViewLayout(this.lastInnerWidth, this.nav.getCursorRow() === 0 ? 0 : 1, this.lastViewportHeight);
        const maxScroll = Math.max(0, layout.transcriptRows.length - layout.transcriptViewportHeight);
        this.transcriptScroll = Math.max(0, Math.min(this.transcriptScroll, maxScroll));
    }

    private isTranscriptAtBottom(): boolean {
        const layout = this.buildViewLayout(this.lastInnerWidth, this.nav.getCursorRow() === 0 ? 0 : 1, this.lastViewportHeight);
        const maxScroll = Math.max(0, layout.transcriptRows.length - layout.transcriptViewportHeight);
        return this.transcriptScroll >= maxScroll;
    }

    private updateTranscriptFollowStateAfterNavigation(step: 1 | -1): void {
        if (step < 0) {
            this.followTranscriptOutput = false;
            return;
        }

        this.followTranscriptOutput = this.currentSelection().kind === 'prompt' && this.isTranscriptAtBottom();
    }

    private syncTranscriptAfterContentChange(): void {
        if (this.followTranscriptOutput) {
            this.scrollTranscriptToBottom();
            return;
        }

        this.clampTranscriptScroll();
    }

    private scrollTranscriptToBottom(): void {
        const layout = this.buildViewLayout(this.lastInnerWidth, this.nav.getCursorRow() === 0 ? 0 : 1, this.lastViewportHeight);
        this.transcriptScroll = Math.max(0, layout.transcriptRows.length - layout.transcriptViewportHeight);
    }

    private rowIndexFor(
        kind: AICoderViewRow['kind'],
        index?: number,
        messageIndex?: number,
        innerWidth: number = this.lastInnerWidth,
        viewportHeight: number = this.lastViewportHeight,
    ): number {
        const rows = this.buildViewRows(innerWidth, this.selectedRow(), viewportHeight);
        const rowIndex = rows.findIndex(row => {
            if (row.kind !== kind) {
                return false;
            }

            if (typeof index === 'number' && row.index !== index) {
                return false;
            }

            if (typeof messageIndex === 'number' && row.messageIndex !== messageIndex) {
                return false;
            }

            return true;
        });

        return rowIndex === -1 ? 0 : rowIndex;
    }

    private lastPromptRowIndex(innerWidth: number = this.lastInnerWidth, viewportHeight: number = this.lastViewportHeight): number {
        const rows = this.buildViewRows(innerWidth, this.selectedRow(), viewportHeight);
        for (let index = rows.length - 1; index >= 0; index -= 1) {
            if (rows[index]?.kind === 'prompt') {
                return index;
            }
        }

        return Math.max(0, rows.length - 1);
    }

    private normalizeSelectableRow(
        row: number,
        totalLines: number,
        innerWidth: number = this.lastInnerWidth,
        viewportHeight: number = this.lastViewportHeight,
    ): number {
        const clampedRow = Math.max(0, Math.min(totalLines - 1, row));
        const rows = this.buildViewRows(innerWidth, clampedRow, viewportHeight);
        if (rows[clampedRow]?.kind !== 'spacer') {
            return clampedRow;
        }

        for (let down = clampedRow + 1; down < rows.length; down += 1) {
            if (rows[down]?.kind !== 'spacer') {
                return down;
            }
        }

        for (let up = clampedRow - 1; up >= 0; up -= 1) {
            if (rows[up]?.kind !== 'spacer') {
                return up;
            }
        }

        return clampedRow;
    }

    private viewRowAt(
        row: number,
        innerWidth: number = this.lastInnerWidth,
        viewportHeight: number = this.lastViewportHeight,
    ): AICoderViewRow | null {
        const rows = this.buildViewRows(innerWidth, this.selectedRow(), viewportHeight);
        if (rows.length === 0) {
            return null;
        }

        return rows[Math.max(0, Math.min(rows.length - 1, row))] ?? null;
    }

    private effectiveCursorRow(
        totalLines: number = this.getRenderedLineCount(),
        innerWidth: number = this.lastInnerWidth,
        viewportHeight: number = this.lastViewportHeight,
    ): number {
        const cursorRow = this.nav.getCursorRow();
        if (cursorRow === -1) {
            // Sticky bottom: start from the last row but skip spacers so we always
            // land on a real selectable row (e.g. the prompt composer).
            return this.normalizeSelectableRow(Math.max(0, totalLines - 1), totalLines, innerWidth, viewportHeight);
        }

        return this.normalizeSelectableRow(cursorRow, totalLines, innerWidth, viewportHeight);
    }

    private setCursorRow(row: number, totalLines: number = this.getRenderedLineCount()): void {
        const nextRow = this.normalizeSelectableRow(row, totalLines);
        this.nav.resetCursor(this.nav.getCursorCol(), nextRow);
        this.syncContextSelection();
    }

    private selectedRow(): number {
        return this.effectiveCursorRow(this.getRenderedLineCount(), this.lastInnerWidth, this.lastViewportHeight);
    }

    selectedIndex(): number | null {
        return this.selectedRow();
    }

    private currentSelection(innerWidth: number = this.lastInnerWidth): AICoderSelection {
        const totalLines = Math.max(1, this.getRenderedLineCount(innerWidth, this.lastViewportHeight));
        const row = this.effectiveCursorRow(totalLines, innerWidth, this.lastViewportHeight);
        const viewRow = this.viewRowAt(row, innerWidth, this.lastViewportHeight);

        if (!viewRow || viewRow.kind === 'header') {
            return { row, kind: 'header', section: this.selectedHeaderSection };
        }

        if (viewRow.kind === 'provider-item') {
            return { row, kind: 'provider-item', index: viewRow.index ?? 0 };
        }

        if (viewRow.kind === 'model-item') {
            return { row, kind: 'model-item', index: viewRow.index ?? 0 };
        }

        if (viewRow.kind === 'options-toggle') {
            return { row, kind: 'options-toggle' };
        }

        if (viewRow.kind === 'option-item') {
            return { row, kind: 'option-item', index: viewRow.index ?? 0 };
        }

        if (viewRow.kind === 'metadata-toggle') {
            return { row, kind: 'metadata-toggle', messageIndex: viewRow.messageIndex ?? -1 };
        }

        if (viewRow.kind === 'metadata-view-toggle') {
            return { row, kind: 'metadata-view-toggle', messageIndex: viewRow.messageIndex ?? -1 };
        }

        if (viewRow.kind === 'prompt') {
            return { row, kind: 'prompt' };
        }

        if (viewRow.kind === 'slash-command') {
            return { row, kind: 'slash-command', index: viewRow.index ?? 0 };
        }

        if (viewRow.kind === 'tree-item') {
            return { row, kind: 'tree-item', index: viewRow.index ?? 0 };
        }

        return { row, kind: 'content' };
    }

    private syncContextSelection(): void {
        const selection = this.currentSelection();
        if (selection.kind === 'option-item') {
            this.selectedOptionIdx = selection.index;
        } else if (selection.kind === 'slash-command') {
            this.selectedSlashCommandIdx = selection.index;
        } else if (selection.kind === 'tree-item') {
            this.selectedTreeIdx = selection.index;
        }
    }

    private moveSelectionVertical(step: -1 | 1, totalLines: number): void {
        const currentRow = this.effectiveCursorRow(totalLines, this.lastInnerWidth, this.lastViewportHeight);
        const layout = this.buildViewLayout(this.lastInnerWidth, currentRow, this.lastViewportHeight);

        const visibleTranscriptCount = Math.min(
            layout.transcriptViewportHeight,
            Math.max(0, layout.transcriptRows.length - layout.transcriptScroll),
        );

        if (visibleTranscriptCount > 0) {
            const transcriptStartRow = layout.fixedRows.length;
            const transcriptEndRow = transcriptStartRow + visibleTranscriptCount - 1;
            const maxTranscriptScroll = Math.max(0, layout.transcriptRows.length - layout.transcriptViewportHeight);

            if (step < 0 && currentRow === transcriptStartRow && layout.transcriptScroll > 0) {
                this.transcriptScroll -= 1;
                this.nav.resetCursor(this.nav.getCursorCol(), currentRow);
                this.syncContextSelection();
                this.updateTranscriptFollowStateAfterNavigation(step);
                return;
            }

            if (step > 0 && currentRow === transcriptEndRow && layout.transcriptScroll < maxTranscriptScroll) {
                this.transcriptScroll += 1;
                this.nav.resetCursor(this.nav.getCursorCol(), currentRow);
                this.syncContextSelection();
                this.updateTranscriptFollowStateAfterNavigation(step);
                return;
            }
        }

        const rows = layout.rows;
        let nextRow = currentRow;

        while (true) {
            const candidate = Math.max(0, Math.min(totalLines - 1, nextRow + step));
            if (candidate === nextRow) {
                break;
            }

            nextRow = candidate;
            if (rows[nextRow]?.kind !== 'spacer') {
                this.nav.resetCursor(this.nav.getCursorCol(), nextRow);
                this.syncContextSelection();
                this.updateTranscriptFollowStateAfterNavigation(step);
                return;
            }
        }
    }

    private selectedPromptText(): string | null {
        const selection = this.promptSelectionRange();
        if (!selection) {
            return null;
        }

        return this.draft.slice(selection.start, selection.end);
    }

    private selectedTranscriptText(): string | null {
        const selection = this.transcriptSelectionRange();
        if (!selection) {
            return null;
        }

        const layout = this.buildViewLayout(this.lastInnerWidth, this.selectedRow(), this.lastViewportHeight);
        const selectedRows = layout.transcriptRows.slice(selection.start, selection.end + 1);
        if (selectedRows.length === 0) {
            return null;
        }

        return selectedRows.map(row => row.plainText ?? '').join('\n');
    }

    private setTranscriptSelection(startRow: number, endRow: number, shouldLog: boolean = false): void {
        this.clearPromptSelection();
        this.transcriptSelectionStartRow = startRow;
        this.transcriptSelectionEndRow = endRow;
        this.followTranscriptOutput = false;

        if (shouldLog) {
            const text = this.selectedTranscriptText();
            if (text) {
                this.logTextInteraction(AICODER_SELECTION_LOG_ACTION, AICODER_TRANSCRIPT_SCOPE, text);
            }
        }
    }

    private replacePromptSelection(replacement: string): void {
        this.clearTranscriptSelection();
        const selection = this.promptSelectionRange();
        if (!selection) {
            const cursorCol = this.nav.getCursorCol();
            this.draft = this.draft.slice(0, cursorCol) + replacement + this.draft.slice(cursorCol);
            this.nav.resetCursor(cursorCol + replacement.length, this.nav.getCursorRow());
            this.clearPromptSelection();
            this.clampTranscriptScroll();
            return;
        }

        this.draft = this.draft.slice(0, selection.start) + replacement + this.draft.slice(selection.end);
        this.nav.resetCursor(selection.start + replacement.length, this.nav.getCursorRow());
        this.clearPromptSelection();
        this.clampTranscriptScroll();
    }

    private selectAllPrompt(): void {
        this.clearTranscriptSelection();
        this.promptSelectionAnchorCol = 0;
        this.nav.resetCursor(this.draft.length, this.nav.getCursorRow());
        const text = this.selectedPromptText();
        if (text) {
            this.logTextInteraction(AICODER_SELECTION_LOG_ACTION, AICODER_PROMPT_SCOPE, text);
        }
    }

    private selectAllTranscript(): void {
        const layout = this.buildViewLayout(this.lastInnerWidth, this.selectedRow(), this.lastViewportHeight);
        if (layout.transcriptRows.length === 0) {
            return;
        }

        this.setTranscriptSelection(0, layout.transcriptRows.length - 1, true);
    }

    private async copyPromptSelection(): Promise<SidebarCommand[]> {
        const text = this.selectedPromptText();
        if (!text) {
            return [];
        }

        try {
            await ClipboardService.writeText(text);
            this.logTextInteraction(AICODER_COPY_LOG_ACTION, AICODER_PROMPT_SCOPE, text);
            return [];
        } catch (error) {
            return [{ type: 'SetError' as any, payload: `${constants.AICODER_CLIPBOARD_COPY_ERROR_PREFIX}${String(error)}` }];
        }
    }

    private async copyTranscriptSelection(): Promise<SidebarCommand[]> {
        const text = this.selectedTranscriptText();
        if (!text) {
            return [];
        }

        try {
            await ClipboardService.writeText(text);
            this.logTextInteraction(AICODER_COPY_LOG_ACTION, AICODER_TRANSCRIPT_SCOPE, text);
            return [];
        } catch (error) {
            return [{ type: 'SetError' as any, payload: `${constants.AICODER_CLIPBOARD_COPY_ERROR_PREFIX}${String(error)}` }];
        }
    }

    private async cutPromptSelection(): Promise<SidebarCommand[]> {
        const text = this.selectedPromptText();
        if (!text) {
            return [];
        }

        try {
            await ClipboardService.writeText(text);
            this.replacePromptSelection('');
            this.logTextInteraction(AICODER_CUT_LOG_ACTION, AICODER_PROMPT_SCOPE, text);
            return [];
        } catch (error) {
            return [{ type: 'SetError' as any, payload: `${constants.AICODER_CLIPBOARD_CUT_ERROR_PREFIX}${String(error)}` }];
        }
    }

    private async pastePromptClipboard(): Promise<SidebarCommand[]> {
        try {
            const text = await ClipboardService.readText();
            if (!text) {
                return [];
            }

            this.replacePromptSelection(text);
            this.logTextInteraction(AICODER_PASTE_LOG_ACTION, AICODER_PROMPT_SCOPE, text);
            return [];
        } catch (error) {
            return [{ type: 'SetError' as any, payload: `${constants.AICODER_CLIPBOARD_PASTE_ERROR_PREFIX}${String(error)}` }];
        }
    }

    private hasTranscriptSelection(): boolean {
        return this.transcriptSelectionRange() !== null;
    }

    private selectionTargetsTranscript(selection: AICoderSelection): boolean {
        const row = this.viewRowAt(selection.row, this.lastInnerWidth, this.lastViewportHeight);
        return typeof row?.transcriptIndex === 'number';
    }

    private async handleClipboardShortcut(key: any, selection: AICoderSelection): Promise<SidebarCommand[] | null> {
        const promptSelected = selection.kind === 'prompt';
        const transcriptSelected = this.hasTranscriptSelection() || this.selectionTargetsTranscript(selection);

        if (this.matchesShortcut(key, constants.AICODER_SELECT_ALL_SHORTCUTS)) {
            if (promptSelected) {
                this.selectAllPrompt();
                return [];
            }

            if (transcriptSelected) {
                this.selectAllTranscript();
            }

            return [];
        }

        if (this.matchesShortcut(key, constants.AICODER_COPY_SHORTCUTS)) {
            if (promptSelected) {
                return await this.copyPromptSelection();
            }

            if (transcriptSelected) {
                return await this.copyTranscriptSelection();
            }

            return [];
        }

        if (this.matchesShortcut(key, constants.AICODER_CUT_SHORTCUTS)) {
            return promptSelected ? await this.cutPromptSelection() : [];
        }

        if (this.matchesShortcut(key, constants.AICODER_PASTE_SHORTCUTS)) {
            return promptSelected ? await this.pastePromptClipboard() : [];
        }

        return null;
    }

    private promptRowsRange(layout: AICoderViewLayout): { start: number; end: number } | null {
        const promptRows = layout.rows.reduce<number[]>((indexes, row, index) => {
            if (row.kind === 'prompt') {
                indexes.push(index);
            }

            return indexes;
        }, []);

        if (promptRows.length <= 1) {
            return null;
        }

        return {
            start: promptRows[1] ?? promptRows[0],
            end: promptRows[promptRows.length - 1] ?? promptRows[0],
        };
    }

    private transcriptRowsRange(layout: AICoderViewLayout): { start: number; end: number } | null {
        const visibleCount = Math.min(
            layout.transcriptViewportHeight,
            Math.max(0, layout.transcriptRows.length - layout.transcriptScroll),
        );

        if (visibleCount === 0) {
            return null;
        }

        return {
            start: layout.fixedRows.length,
            end: layout.fixedRows.length + visibleCount - 1,
        };
    }

    private promptPointerTarget(
        row: number,
        col: number,
        clampToComposer: boolean,
        innerWidth: number = this.lastInnerWidth,
        viewportHeight: number = this.lastViewportHeight,
    ): { row: number; offset: number } | null {
        const layout = this.buildViewLayout(innerWidth, this.selectedRow(), viewportHeight);
        const range = this.promptRowsRange(layout);
        if (!range) {
            return null;
        }

        if (!clampToComposer && (row < range.start || row > range.end)) {
            return null;
        }

        const targetRow = Math.max(range.start, Math.min(range.end, row));
        const targetViewRow = layout.rows[targetRow];
        if (!targetViewRow || targetViewRow.kind !== 'prompt' || typeof targetViewRow.textStart !== 'number' || typeof targetViewRow.textEnd !== 'number') {
            return null;
        }

        const contentCol = Math.max(0, col - constants.AICODER_ROW_MARKER_WIDTH - AICODER_COMPOSER_CONTENT_OFFSET);
        const textOffset = Math.max(
            targetViewRow.textStart,
            Math.min(targetViewRow.textEnd, targetViewRow.textStart + contentCol),
        );

        return { row: targetRow, offset: textOffset };
    }

    private transcriptPointerTarget(
        row: number,
        clampToTranscript: boolean,
        innerWidth: number = this.lastInnerWidth,
        viewportHeight: number = this.lastViewportHeight,
    ): { row: number; transcriptIndex: number } | null {
        const layout = this.buildViewLayout(innerWidth, this.selectedRow(), viewportHeight);
        const range = this.transcriptRowsRange(layout);
        if (!range) {
            return null;
        }

        if (!clampToTranscript && (row < range.start || row > range.end)) {
            return null;
        }

        const targetRow = Math.max(range.start, Math.min(range.end, row));
        const targetViewRow = layout.rows[targetRow];
        if (!targetViewRow || typeof targetViewRow.transcriptIndex !== 'number') {
            return null;
        }

        return { row: targetRow, transcriptIndex: targetViewRow.transcriptIndex };
    }

    private logPromptSelectionIfPresent(): void {
        const text = this.selectedPromptText();
        if (text) {
            this.logTextInteraction(AICODER_SELECTION_LOG_ACTION, AICODER_PROMPT_SCOPE, text);
        }
    }

    private moveHeaderSection(step: 1 | -1): void {
        const sections = this.headerSections();
        const currentIndex = sections.indexOf(this.selectedHeaderSection);
        const nextIndex = (currentIndex + step + sections.length) % sections.length;
        this.selectedHeaderSection = sections[nextIndex] || 'model';
    }

    private headerSectionForColumn(col: number): AICoderHeaderSection {
        const adjustedCol = Math.max(0, col - constants.AICODER_ROW_MARKER_WIDTH);
        const sections: Array<{ section: AICoderHeaderSection; text: string }> = [
            {
                section: 'provider',
                text: `${this.selectedHeaderSection === 'provider' ? '>' : ''}${constants.providerHeaderText(this.selectedProvider(), this.providerOpen)}`,
            },
            {
                section: 'model',
                text: `${this.selectedHeaderSection === 'model' ? '>' : ''}${constants.modelHeaderText(this.selectedModel(), this.modelOpen)}`,
            },
        ];
        let currentCol = 0;

        for (const item of sections) {
            const visibleLength = item.text.replace(/\{[^}]+\}/g, '').length;
            if (adjustedCol >= currentCol && adjustedCol < currentCol + visibleLength) {
                return item.section;
            }

            currentCol += visibleLength + 3;
        }

        return this.selectedHeaderSection;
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

    private isMessageMetadataOpen(messageIndex: number): boolean {
        return !!this.messages[messageIndex]?.metadataOpen;
    }

    private ensureTranscriptIndexVisible(targetIndex: number): void {
        const layout = this.buildViewLayout(this.lastInnerWidth, this.selectedRow(), this.lastViewportHeight);
        if (layout.transcriptViewportHeight <= 0 || targetIndex < 0) {
            return;
        }

        if (targetIndex < this.transcriptScroll) {
            this.transcriptScroll = targetIndex;
        } else if (targetIndex >= this.transcriptScroll + layout.transcriptViewportHeight) {
            this.transcriptScroll = targetIndex - layout.transcriptViewportHeight + 1;
        }

        this.clampTranscriptScroll();
    }

    private firstVisibleMetadataTranscriptIndex(messageIndex: number): number | null {
        const layout = this.buildViewLayout(this.lastInnerWidth, this.selectedRow(), this.lastViewportHeight);
        const metadataViewIndex = layout.transcriptRows.findIndex(row => row.kind === 'metadata-view-toggle' && row.messageIndex === messageIndex);
        if (metadataViewIndex === -1) {
            return null;
        }

        const metadataContentIndexes = layout.transcriptRows.reduce<number[]>((indexes, row, index) => {
            if (index > metadataViewIndex && row.messageIndex === messageIndex && row.kind === 'content') {
                indexes.push(index);
            }

            return indexes;
        }, []);

        if (metadataContentIndexes.length === 0) {
            return metadataViewIndex;
        }

        const preferredMetadataIndex = metadataContentIndexes[1] ?? metadataContentIndexes[0];
        return preferredMetadataIndex;
    }

    private ensureMetadataVisible(messageIndex: number): void {
        const transcriptIndex = this.firstVisibleMetadataTranscriptIndex(messageIndex);
        if (transcriptIndex !== null) {
            this.ensureTranscriptIndexVisible(transcriptIndex);
        }
    }

    private toggleMessageMetadata(messageIndex: number): void {
        if (messageIndex < 0 || messageIndex >= this.messages.length) {
            return;
        }

        const message = this.messages[messageIndex];
        if (!message || message.role !== 'assistant' || !message.metadata) {
            return;
        }

        const shouldOpen = !message.metadataOpen;
        this.messages[messageIndex] = {
            ...message,
            metadataOpen: shouldOpen,
        };

        if (shouldOpen) {
            this.ensureMetadataVisible(messageIndex);
            return;
        }

        this.clampTranscriptScroll();
    }

    private toggleMetadataViewMode(messageIndex: number): void {
        this.metadataParsed = !this.metadataParsed;
        if (this.isMessageMetadataOpen(messageIndex)) {
            this.ensureMetadataVisible(messageIndex);
        }
    }

    private toggleProviderMenu(): void {
        const shouldOpen = !this.providerOpen;
        this.providerOpen = shouldOpen;
        this.modelOpen = false;
        this.optionsOpen = false;

        if (!shouldOpen) {
            this.setCursorRow(0);
            return;
        }

        this.setCursorRow(this.rowIndexFor('provider-item', 0));
    }

    private toggleModelMenu(): void {
        const shouldOpen = !this.modelOpen;
        this.modelOpen = shouldOpen;
        this.providerOpen = false;
        this.optionsOpen = false;

        if (!shouldOpen) {
            this.setCursorRow(0);
            return;
        }

        this.setCursorRow(this.rowIndexFor('model-item', 0));
    }

    private toggleOptionsMenu(): void {
        const toggleRow = this.rowIndexFor('options-toggle');
        const shouldOpen = !this.optionsOpen;
        this.optionsOpen = shouldOpen;
        this.providerOpen = false;
        this.modelOpen = false;

        if (!shouldOpen) {
            this.setCursorRow(toggleRow);
            return;
        }

        this.openOptionsMenu();
        this.setCursorRow(this.rowIndexFor('options-toggle'));
    }

    private dispatchQueuedPrompts(): void {
        while (this.activeRequests < this.runtimeState.noOfParallelRequests && this.promptQueue.length > 0) {
            const nextPrompt = this.promptQueue.shift();
            if (!nextPrompt) {
                return;
            }

            void this.executeQueuedPrompt(nextPrompt);
        }
    }

    private async executeQueuedPrompt(prompt: QueuedPromptEntry): Promise<void> {
        const requestId = this.createRequestId();
        const requestAttachments = [...prompt.attachments];
        const parentId = this.messages.length > 0 ? this.messages[this.messages.length - 1].id : null;
        const userMsg: AICoderMessage = { id: this.generateId(), parentId, role: 'user', content: prompt.content, requestId };
        const assistantMsg: AICoderMessage = {
            id: this.generateId(),
            parentId: userMsg.id,
            role: 'assistant',
            content: '',
            thinking: '',
            pending: true,
            requestId,
            awaitingResponse: true,
            pendingStatusFrame: 0,
            requestStartedAt: Date.now(),
        };

        this.messageTree[userMsg.id] = userMsg;
        this.messageTree[assistantMsg.id] = assistantMsg;

        this.activePromptDisplays.push({
            id: prompt.id,
            content: prompt.content,
            attachments: [...prompt.attachments],
            status: 'active',
        });
        this.messages.push(userMsg, assistantMsg);
        this.activeRequests += 1;
        this.startProgressUpdates();
        this.syncTranscriptAfterContentChange();
        this.notifyRender();

        this.log(
            `sent prompt with ${requestAttachments.length} attachments using ${this.selectedModel()} `
            + `(${this.runtimeState.useThinkingModel ? 'thinking on' : 'thinking off'}): ${this.summarizePrompt(prompt.content)}`,
        );

        try {
            let chatEndpoint = this.runtimeState.endpoint;
            let chatHeaders: Record<string, string> | undefined = undefined;

            if (this.modelRegistry) {
                const selected = this.modelRegistry.getAll().find(m => m.id === this.selectedModel());
                if (selected) {
                    if (selected.baseUrl) {
                        chatEndpoint = selected.baseUrl;
                    }
                    const auth = await this.modelRegistry.getApiKeyAndHeaders(selected);
                    if (auth.ok) {
                        chatHeaders = auth.headers;
                    }
                }
            }

            const stream = this.service.chat(this.cwd, this.buildRequestMessages(requestId), requestAttachments, {
                endpoint: chatEndpoint,
                model: this.selectedModel(),
                useThinkingModel: this.runtimeState.useThinkingModel,
                steeringMode: this.options.steeringMode || 'all',
            }, this.skills, chatHeaders, {
                getSteeringMessages: () => {
                    const messages = [...this.steeringMessages];
                    this.steeringMessages = [];
                    return messages;
                }
            });

            let fullResponse = '';
            let fullThinking = '';
            let metadata: ChatResponseMetadata | undefined;
            for await (const chunk of stream) {
                this.updatePendingMessage(requestId, chunk);
                if (chunk.content) {
                    fullResponse += chunk.content;
                }
                if (chunk.thinking) {
                    fullThinking += chunk.thinking;
                }
                metadata = this.mergeMetadata(metadata, chunk.metadata);
            }

            const completedThinkingText = fullThinking.trim();
            const parsedResponse = this.parseSummaryResponse(fullResponse.trim());
            if (parsedResponse.summary) {
                updateHistorySummary(parsedResponse.summary);
                this.log('received a summary update');
            }

            this.finalizePendingMessage(requestId, parsedResponse.body, completedThinkingText, metadata);
            await this.flushPendingLogWrites();

            if (parsedResponse.body) {
                updateHistoryMemory(prompt.content, parsedResponse.body);
                if (this.options.compaction) {
                    await executeCompaction(
                        this.options.compaction.enabled,
                        this.options.compaction.reserveTokens,
                        this.options.compaction.keepRecentTokens,
                        this.options.num_ctx,
                        this.runtimeState.endpoint,
                        this.selectedModel()
                    );
                }
                this.log(`received response from ${this.selectedModel()} (${parsedResponse.body.length} chars)`);
            }

            this.notifyRender();
        } catch (error) {
            this.failPendingMessage(requestId, error);
            await this.flushPendingLogWrites();
            this.log(`request failed: ${String(error)}`);
            this.notifyRender();
        } finally {
            this.activeRequests = Math.max(0, this.activeRequests - 1);
            this.stopProgressUpdatesIfIdle();
            this.activePromptDisplays = this.activePromptDisplays.filter(activePrompt => activePrompt.id !== prompt.id);
            prompt.onSettled?.();

            if (this.activeRequests === 0 && this.followUpMessages.length > 0) {
                const followUps = [...this.followUpMessages];
                this.followUpMessages = [];
                this.promptQueue.push(...followUps);
            }

            this.notifyRender();
            this.dispatchQueuedPrompts();
        }
    }

    private selectModelByIndex(index: number): SidebarCommand[] {
        if (index < 0 || index >= this.availableModels.length) {
            return [];
        }

        this.selectedModelIdx = index;
        this.userSelectedModel = true;
        this.modelOpen = false;
        this.setCursorRow(0);
        return [{ type: 'SetStatus' as any, payload: `Model switched to: ${this.selectedModel()}` }];
    }

    private async openModelMenuWithInstalledModels(): Promise<void> {
        await this.refreshAvailableModels();
        this.toggleModelMenu();
    }

    private selectProviderByIndex(index: number): SidebarCommand[] {
        if (index < 0 || index >= DEFAULT_AVAILABLE_PROVIDERS.length) {
            return [];
        }

        this.providerOpen = false;
        this.setCursorRow(0);
        return [{ type: 'SetStatus' as any, payload: `${AICODER_PROVIDER_SWITCHED_PREFIX}${DEFAULT_AVAILABLE_PROVIDERS[index]}` }];
    }

    private matchesNavigateUp(key: any, selectionKind?: string): boolean {
        if (selectionKind === 'prompt' && key?.full && key.full.length === 1) {
            return false;
        }
        return this.matchesShortcut(key, this.runtimeState.navigateUpShortcut);
    }

    private matchesNavigateDown(key: any, selectionKind?: string): boolean {
        if (selectionKind === 'prompt' && key?.full && key.full.length === 1) {
            return false;
        }
        return this.matchesShortcut(key, this.runtimeState.navigateDownShortcut);
    }

    private matchesNavigateLeft(key: any): boolean {
        return this.matchesShortcut(key, this.runtimeState.navigateLeftShortcut);
    }

    private matchesNavigateRight(key: any): boolean {
        return this.matchesShortcut(key, this.runtimeState.navigateRightShortcut);
    }

    private handleHorizontalNavigation(step: 1 | -1, selection: AICoderSelection): SidebarCommand[] | null {
        switch (selection.kind) {
            case 'header':
                this.moveHeaderSection(step);
                return [];
            case 'provider-item':
                if (step < 0) {
                    this.providerOpen = false;
                    this.setCursorRow(0);
                    return [];
                }
                return [];
            case 'model-item':
                if (step < 0) {
                    this.modelOpen = false;
                    this.setCursorRow(0);
                    return [];
                }
                return [];
            case 'option-item':
                this.adjustSelectedOption(step);
                return [];
            case 'metadata-toggle':
                if ((step > 0 && !this.isMessageMetadataOpen(selection.messageIndex)) || (step < 0 && this.isMessageMetadataOpen(selection.messageIndex))) {
                    this.toggleMessageMetadata(selection.messageIndex);
                }
                return [];
            case 'metadata-view-toggle':
                this.toggleMetadataViewMode(selection.messageIndex);
                return [];
            default:
                return null;
        }
    }

    private handleActionKey(selection: AICoderSelection): SidebarCommand[] | null {
        switch (selection.kind) {
            case 'header':
                if (selection.section === 'provider') {
                    this.toggleProviderMenu();
                    return [];
                }

                this.toggleModelMenu();
                return [];
            case 'provider-item':
                return this.selectProviderByIndex(selection.index);
            case 'model-item':
                return this.selectModelByIndex(selection.index);
            case 'options-toggle':
                this.toggleOptionsMenu();
                return [];
            case 'option-item': {
                const option = constants.AICODER_OPTION_DEFINITIONS[selection.index];
                if (option?.key === 'reset') {
                    this.resetOptions();
                    return [];
                }

                return null;
            }
            case 'metadata-toggle':
                this.toggleMessageMetadata(selection.messageIndex);
                return [];
            case 'metadata-view-toggle':
                this.toggleMetadataViewMode(selection.messageIndex);
                return [];
            case 'slash-command': {
                const cmd = this.getAvailableSlashCommands()[selection.index];
                if (cmd) {
                    this.draft = `/${cmd.name} `;
                    this.nav.resetCursor(this.draft.length, this.getRenderedLineCount());
                    this.selectedSlashCommandIdx = 0;
                    this.scrollTranscriptToBottom();
                }
                return [];
            }
            case 'tree-item': {
                const node = this.treeNodes[selection.index];
                if (node) {
                    this.treeOpen = false;
                    getRuntime().fork(node.id, 'at').then(() => {
                        this.messages = this.getMessagePath(node.id);
                        this.log(`Switched to branch at node ${node.id}`);
                        this.scrollTranscriptToBottom();
                        this.notifyRender();
                    }).catch(err => {
                        this.log(`Failed to switch branch: ${err}`);
                    });
                }
                return [];
            }
            default:
                return null;
        }
    }

    private getAvailableSlashCommands() {
        const text = this.draft.trimStart();
        if (!text.startsWith('/')) return [];
        const query = text.slice(1).toLowerCase();
        const commandMap = new Map<string, { name: string; description: string }>();

        for (const command of this.getSupportedBuiltinSlashCommands()) {
            commandMap.set(command.name, { name: command.name, description: command.description });
        }

        const templateCommands = this.promptTemplates.map(t => ({
            name: t.name,
            description: t.description || t.argumentHint || 'Prompt template',
        }));

        for (const command of templateCommands) {
            commandMap.set(command.name, command);
        }

        for (const skill of this.skills) {
            commandMap.set(`skill:${skill.name}`, {
                name: `skill:${skill.name}`,
                description: skill.description || 'Skill',
            });
        }

        return [...commandMap.values()].filter(command => command.name.startsWith(query));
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
                this.metadataParsed = this.runtimeState.defaultShowMode.toLowerCase() !== 'raw';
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
            navigateUpShortcut: [...aicoderConfig.navigate_up_shortcut],
            navigateDownShortcut: [...aicoderConfig.navigate_down_shortcut],
            navigateLeftShortcut: [...aicoderConfig.navigate_left_shortcut],
            navigateRightShortcut: [...aicoderConfig.navigate_right_shortcut],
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

        if (this.availableModels.length === 0 || (this.availableModels.length === 1 && this.availableModels[0] === previousConfiguredModel)) {
            this.availableModels = [this.runtimeState.model];
        }

        if (!this.hasAppliedConfig) {
            this.metadataParsed = this.runtimeState.defaultShowMode.toLowerCase() !== 'raw';
            this.resetOptions();
        } else if (this.options.num_ctx === previousDefaultOptions.num_ctx) {
            this.options = {
                ...this.options,
                num_ctx: this.defaultOptions.num_ctx,
            };
        }

        if (!this.userSelectedModel || previousConfiguredModel !== this.runtimeState.model) {
            this.selectedModelIdx = Math.max(0, this.availableModels.indexOf(this.runtimeState.model));
        }

        if (this.selectedModelIdx >= this.availableModels.length) {
            this.selectedModelIdx = 0;
        }

        this.hasAppliedConfig = true;

        if (this.promptQueue.length > 0 && this.activeRequests < this.runtimeState.noOfParallelRequests) {
            this.dispatchQueuedPrompts();
        }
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
            this.availableModels = Array.from(new Set(models));
            const preferredModel = this.userSelectedModel ? selectedModel : this.runtimeState.model;
            const preferredIndex = this.availableModels.indexOf(preferredModel);
            this.selectedModelIdx = preferredIndex === -1 ? 0 : preferredIndex;
            this.log(`loaded ${models.length} models from ${this.runtimeState.endpoint}`);
        } catch {
            if (this.availableModels.length === 0) {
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

    private getRenderedLineCount(
        innerWidth: number = this.lastInnerWidth,
        viewportHeight: number = this.lastViewportHeight,
    ): number {
        return this.buildViewRows(innerWidth, this.nav.getCursorRow() === 0 ? 0 : 1, viewportHeight).length;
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

    renderLines(innerWidth: number, viewportHeight: number = this.lastViewportHeight): string[] {
        this.lastInnerWidth = innerWidth;
        this.lastViewportHeight = viewportHeight;
        const promptSelection = this.promptSelectionRange();
        this.clampTranscriptScroll();
        // Debug: log render state
        this.log(`[render] draft=${JSON.stringify(this.draft)} msgs=${this.messages.length} userMsgs=${JSON.stringify(this.messages.filter(m => m.role === 'user').map(m => m.content.slice(0, 20)))}`);
        return AICoderViewBuilder.renderLines(
            this.messages,
            this.attachments,
            this.draft,
            '',
            '',
            innerWidth,
            this.transcriptScroll,
            this.nav.getCursorCol(),
            {
                provider: this.selectedProvider(),
                availableProviders: DEFAULT_AVAILABLE_PROVIDERS,
                model: this.selectedModel(),
                options: this.options,
                modelOpen: this.modelOpen,
                optionsOpen: this.optionsOpen,
                treeOpen: this.treeOpen,
                treeNodes: this.treeNodes,
                selectedTreeIdx: this.selectedTreeIdx,
                selectedOptionIdx: this.selectedOptionIdx,
                providerOpen: this.providerOpen,
                availableModels: this.availableModels,
                metadataParsed: this.metadataParsed,
                queuedPrompts: this.viewQueuedPrompts(),
                selectedHeaderSection: this.selectedHeaderSection,
                selectedRow: this.selectedRow(),
                promptSelectionStart: promptSelection?.start,
                promptSelectionEnd: promptSelection?.end,
                transcriptSelectionStartRow: this.transcriptSelectionStartRow ?? undefined,
                transcriptSelectionEndRow: this.transcriptSelectionEndRow ?? undefined,
                availableSlashCommands: this.getAvailableSlashCommands(),
                selectedSlashCommandIdx: this.selectedSlashCommandIdx,
            },
            viewportHeight,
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

        const totalLines = Math.max(1, this.getRenderedLineCount());
        const selection = this.currentSelection();

        if (key?.name === 'escape') {
            if (this.providerOpen) {
                this.providerOpen = false;
                this.setCursorRow(0, totalLines);
                return [];
            }

            if (this.modelOpen) {
                this.modelOpen = false;
                this.setCursorRow(0, totalLines);
                return [];
            }

            if (this.optionsOpen) {
                this.optionsOpen = false;
                this.setCursorRow(this.rowIndexFor('options-toggle'));
                return [];
            }
        }

        if (this.matchesNavigateUp(key, selection.kind)) {
            this.moveSelectionVertical(-1, totalLines);
            return [];
        }

        if (this.matchesNavigateDown(key, selection.kind)) {
            this.moveSelectionVertical(1, totalLines);
            return [];
        }

        if (this.matchesNavigateLeft(key)) {
            const commands = this.handleHorizontalNavigation(-1, selection);
            if (commands !== null) {
                return commands;
            }
        }

        if (this.matchesNavigateRight(key)) {
            const commands = this.handleHorizontalNavigation(1, selection);
            if (commands !== null) {
                return commands;
            }
        }

        if (this.isOptionsToggleKey(key) && this.optionsOpen && selection.kind === 'option-item') {
            const option = constants.AICODER_OPTION_DEFINITIONS[selection.index];
            if (option?.key !== 'reset') {
                this.toggleOptionsMenu();
                return [];
            }
        }

        if (this.isOptionsToggleKey(key) && selection.kind === 'header' && selection.section === 'model' && !this.modelOpen) {
            await this.openModelMenuWithInstalledModels();
            return [];
        }

        if (this.isOptionsToggleKey(key) && selection.kind !== 'prompt') {
            const commands = this.handleActionKey(selection);
            if (commands !== null) {
                return commands;
            }
        }

        if (key?.name === 'tab' && selection.kind === 'prompt') {
            const available = this.getAvailableSlashCommands();
            if (available.length > 0) {
                const cmd = available[this.selectedSlashCommandIdx] || available[0];
                this.draft = `/${cmd.name} `;
                this.nav.resetCursor(this.draft.length, totalLines);
                this.selectedSlashCommandIdx = 0;
                this.scrollTranscriptToBottom();
                return [];
            }
        }

        const previousPromptSelection = this.promptSelectionRange();
        const clipboardCommands = await this.handleClipboardShortcut(key, selection);
        if (clipboardCommands !== null) {
            return clipboardCommands;
        }

        const result = KeyboardController.handle(
            ch,
            key,
            { draft: this.draft, cursorCol: this.nav.getCursorCol(), selectionAnchorCol: this.promptSelectionAnchorCol },
            {
                editingEnabled: selection.kind === 'prompt',
                sendEnabled: selection.kind === 'prompt',
            },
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
                pasteClipboard: async () => {
                    const clipboardImageModule = await import('../../src/utils/clipboard-image.js');
                    const image = await clipboardImageModule.readClipboardImage();
                    if (image) {
                        this.attachments.push({
                            path: `clipboard-${Date.now()}.${image.mimeType.split('/')[1] || 'png'}`,
                            type: 'image',
                            mimeType: image.mimeType,
                            data: Buffer.from(image.bytes)
                        });
                        this.log(`pasted image (${image.mimeType})`);
                        this.notifyRender();
                    } else {
                        const text = await ClipboardService.readText();
                        if (text) {
                            this.draft = this.draft.slice(0, this.nav.getCursorCol()) + text + this.draft.slice(this.nav.getCursorCol());
                            this.nav.resetCursor(this.nav.getCursorCol() + text.length, this.nav.getCursorRow());
                            this.notifyRender();
                        }
                    }
                }
            }
        );
        this.draft = result.draft;
        this.promptSelectionAnchorCol = result.selectionAnchorCol;
        this.nav.resetCursor(result.cursorCol, this.nav.getCursorRow());
        this.clampTranscriptScroll();

        // Debug: log per-keystroke state to trace hidden-typing issue
        this.log(`[dbg] key=${JSON.stringify(ch)} sel=${selection.kind} editingEnabled=${selection.kind === 'prompt'} draft=${JSON.stringify(this.draft)} cursorRow=${this.nav.getCursorRow()}`);

        const nextPromptSelection = this.promptSelectionRange();

        if (
            nextPromptSelection
            && (
                !previousPromptSelection
                || previousPromptSelection.start !== nextPromptSelection.start
                || previousPromptSelection.end !== nextPromptSelection.end
            )
        ) {
            this.logPromptSelectionIfPresent();
        }

        return result.commands;
    }

    private currentLeafId(): string {
        return this.messages.length > 0 ? this.messages[this.messages.length - 1].id : '';
    }

    private updateTreeNodes(): void {
        const runtime = getRuntime();
        const tree = runtime.sessionManager.getTree();

        // Dynamic import to avoid circular dependencies if any, or static import at top.
        // For simplicity, assuming flattenSessionTree is available or we use a require.
        const { flattenSessionTree } = require('../../src/utils/tree-visualizer.js');
        const flatNodes = flattenSessionTree(tree, this.currentLeafId());

        this.treeNodes = flatNodes.map((n: any) => {
            const entry = n.node.entry;
            let label = entry.id.substring(0, 8);
            if (entry.type === 'message') {
                const contentStr = typeof entry.message.content === 'string'
                    ? entry.message.content
                    : JSON.stringify(entry.message.content);
                label += ` | ${entry.message.role}: ${contentStr.substring(0, 30).replace(/\n/g, ' ')}...`;
            } else if (entry.type === 'session_info' && entry.name) {
                label += ` | Session: ${entry.name}`;
            } else {
                label += ` | [${entry.type}]`;
            }
            return {
                id: entry.id,
                prefix: n.prefix,
                label,
                isSelected: false
            };
        });
    }

    async sendMessage() {
        if (!this.draft.trim()) {
            return;
        }

        const draftText = this.draft.trim();
        if (await this.tryHandleSlashCommand(draftText)) {
            return;
        }

        const isFollowUp = draftText.startsWith('/followup ');
        const promptContent = isFollowUp ? draftText.slice(10).trim() : draftText;

        const queuedPrompt: QueuedPromptEntry = {
            id: this.createQueuedPromptId(),
            content: expandPromptTemplate(promptContent, this.promptTemplates),
            attachments: [...this.attachments],
        };
        const completion = new Promise<void>(resolve => {
            queuedPrompt.onSettled = resolve;
        });

        if (this.activeRequests > 0) {
            if (isFollowUp) {
                this.followUpMessages.push(queuedPrompt);
                this.log(`${AICODER_QUEUED_PROMPT_LOG_PREFIX} Follow-Up: ${this.summarizePrompt(queuedPrompt.content)}`);
            } else {
                this.steeringMessages.push(queuedPrompt);
                this.log(`${AICODER_QUEUED_PROMPT_LOG_PREFIX} Steering: ${this.summarizePrompt(queuedPrompt.content)}`);
            }
        } else {
            const queuePosition = this.promptQueue.length + 1;
            this.promptQueue.push(queuedPrompt);
            this.log(`${AICODER_QUEUED_PROMPT_LOG_PREFIX} ${queuePosition}: ${this.summarizePrompt(queuedPrompt.content)}`);
        }

        this.resetComposerState();
        this.notifyRender();
        this.dispatchQueuedPrompts();

        return completion;
    }

    onActivated(): SidebarCommand[] {
        if (this.availableModels.length <= 1) {
            void this.refreshAvailableModels();
        }

        this.dispatchQueuedPrompts();

        return [];
    }

    handleClick(area: Rect, col: number, row: number): SidebarCommand[] {
        this.clearMouseInteraction();
        const totalLines = Math.max(1, this.getRenderedLineCount());
        const clickedRow = this.viewRowAt(row)?.kind === 'spacer'
            ? this.lastPromptRowIndex()
            : row;

        const clickedViewRow = this.viewRowAt(clickedRow);
        if (clickedViewRow?.kind !== 'prompt') {
            this.clearPromptSelection();
        }

        if (typeof clickedViewRow?.transcriptIndex !== 'number') {
            this.clearTranscriptSelection();
        }

        this.setCursorRow(clickedRow, totalLines);

        if (clickedRow === 0) {
            this.selectedHeaderSection = this.headerSectionForColumn(col);
        }

        const selection = this.currentSelection();
        const commands = this.handleActionKey(selection);
        if (commands !== null) {
            return commands;
        }

        if (selection.kind === 'option-item') {
            const option = constants.AICODER_OPTION_DEFINITIONS[selection.index];
            if (option?.key !== 'reset') {
                this.adjustSelectedOption(1);
            }
        }

        return [];
    }

    handleMouseDown(area: Rect, col: number, row: number): SidebarCommand[] {
        const totalLines = Math.max(1, this.getRenderedLineCount());
        const promptTarget = this.promptPointerTarget(row, col, false);
        if (promptTarget) {
            this.clearTranscriptSelection();
            this.promptSelectionAnchorCol = promptTarget.offset;
            this.nav.resetCursor(promptTarget.offset, promptTarget.row);
            this.mouseInteraction = {
                scope: AICODER_PROMPT_MOUSE_SCOPE,
                moved: false,
                anchorPromptOffset: promptTarget.offset,
            };
            return [];
        }

        const transcriptTarget = this.transcriptPointerTarget(row, false);
        if (transcriptTarget) {
            this.setTranscriptSelection(transcriptTarget.transcriptIndex, transcriptTarget.transcriptIndex);
            this.setCursorRow(transcriptTarget.row, totalLines);
            this.mouseInteraction = {
                scope: AICODER_TRANSCRIPT_MOUSE_SCOPE,
                moved: false,
                anchorTranscriptIndex: transcriptTarget.transcriptIndex,
            };
            return [];
        }

        this.mouseInteraction = {
            scope: AICODER_GENERIC_MOUSE_SCOPE,
            moved: false,
        };
        return [];
    }

    handleMouseDrag(area: Rect, col: number, row: number): SidebarCommand[] {
        if (!this.mouseInteraction) {
            return [];
        }

        const totalLines = Math.max(1, this.getRenderedLineCount());
        this.mouseInteraction.moved = true;

        if (this.mouseInteraction.scope === AICODER_PROMPT_MOUSE_SCOPE) {
            const promptTarget = this.promptPointerTarget(row, col, true);
            if (!promptTarget) {
                return [];
            }

            this.clearTranscriptSelection();
            this.promptSelectionAnchorCol = this.mouseInteraction.anchorPromptOffset ?? promptTarget.offset;
            this.nav.resetCursor(promptTarget.offset, promptTarget.row);
            return [];
        }

        if (this.mouseInteraction.scope === AICODER_TRANSCRIPT_MOUSE_SCOPE) {
            const transcriptTarget = this.transcriptPointerTarget(row, true);
            if (!transcriptTarget) {
                return [];
            }

            this.setTranscriptSelection(this.mouseInteraction.anchorTranscriptIndex ?? transcriptTarget.transcriptIndex, transcriptTarget.transcriptIndex);
            this.setCursorRow(transcriptTarget.row, totalLines);
            return [];
        }

        return [];
    }

    handleMouseUp(area: Rect, col: number, row: number): SidebarCommand[] {
        const interaction = this.mouseInteraction;
        this.mouseInteraction = null;

        if (!interaction) {
            return this.handleClick(area, col, row);
        }

        if (interaction.scope === AICODER_PROMPT_MOUSE_SCOPE) {
            const promptTarget = this.promptPointerTarget(row, col, true);
            if (!promptTarget) {
                this.clearPromptSelection();
                return [];
            }

            this.clearTranscriptSelection();
            this.promptSelectionAnchorCol = interaction.anchorPromptOffset ?? promptTarget.offset;
            this.nav.resetCursor(promptTarget.offset, promptTarget.row);

            if (this.promptSelectionRange()) {
                this.logPromptSelectionIfPresent();
                return [];
            }

            this.clearPromptSelection();
            return [];
        }

        if (interaction.scope === AICODER_TRANSCRIPT_MOUSE_SCOPE) {
            const transcriptTarget = this.transcriptPointerTarget(row, true);
            if (!transcriptTarget) {
                return [];
            }

            this.setTranscriptSelection(
                interaction.anchorTranscriptIndex ?? transcriptTarget.transcriptIndex,
                transcriptTarget.transcriptIndex,
                true,
            );
            this.setCursorRow(transcriptTarget.row, Math.max(1, this.getRenderedLineCount()));
            return [];
        }

        return this.handleClick(area, col, row);
    }

    handleWheelUp(area: Rect, col: number, row: number): SidebarCommand[] {
        this.followTranscriptOutput = false;
        const totalLines = Math.max(1, this.getRenderedLineCount());
        const maxTranscriptScroll = Math.max(0, this.buildViewLayout(this.lastInnerWidth, this.selectedRow(), this.lastViewportHeight).transcriptRows.length - this.lastViewportHeight);

        this.transcriptScroll = Math.max(0, this.transcriptScroll - 3);
        const transcriptStartRow = this.buildViewLayout(this.lastInnerWidth, this.selectedRow(), this.lastViewportHeight).fixedRows.length;
        this.setCursorRow(Math.max(0, transcriptStartRow), totalLines);
        this.clampTranscriptScroll();
        return [];
    }

    handleWheelDown(area: Rect, col: number, row: number): SidebarCommand[] {
        const totalLines = Math.max(1, this.getRenderedLineCount());
        const layout = this.buildViewLayout(this.lastInnerWidth, this.selectedRow(), this.lastViewportHeight);
        const maxScroll = Math.max(0, layout.transcriptRows.length - layout.transcriptViewportHeight);

        this.transcriptScroll = Math.min(maxScroll, this.transcriptScroll + 3);
        const transcriptStartRow = layout.fixedRows.length;
        this.setCursorRow(Math.max(0, transcriptStartRow), totalLines);

        if (this.transcriptScroll >= maxScroll) {
            this.followTranscriptOutput = true;
        } else {
            this.followTranscriptOutput = false;
        }

        this.clampTranscriptScroll();
        return [];
    }

    restoreState(cwd: string, state: any): void {
        this.cwd = cwd;
        this.configureRuntimeResources();
        this.transcriptScroll = 0;
        this.followTranscriptOutput = true;
        this.activePromptDisplays = [];
        this.clearPromptSelection();
        this.clearTranscriptSelection();
        this.clearMouseInteraction();
        if (state) {
            this.draft = state.draft || '';
            this.messages = state.messages || [];
            this.messageTree = state.messageTree || {};
            this.attachments = state.attachments || [];
            this.promptQueue = Array.isArray(state.promptQueue)
                ? state.promptQueue.map((prompt: Partial<AICoderQueuedPrompt>) => ({
                    id: typeof prompt.id === 'string' ? prompt.id : this.createQueuedPromptId(),
                    content: typeof prompt.content === 'string' ? prompt.content : '',
                    attachments: Array.isArray(prompt.attachments) ? prompt.attachments : [],
                    status: 'queued',
                }))
                : [];
            this.steeringMessages = Array.isArray(state.steeringMessages)
                ? state.steeringMessages.map((prompt: Partial<AICoderQueuedPrompt>) => ({
                    id: typeof prompt.id === 'string' ? prompt.id : this.createQueuedPromptId(),
                    content: typeof prompt.content === 'string' ? prompt.content : '',
                    attachments: Array.isArray(prompt.attachments) ? prompt.attachments : [],
                    status: 'queued',
                }))
                : [];
            this.followUpMessages = Array.isArray(state.followUpMessages)
                ? state.followUpMessages.map((prompt: Partial<AICoderQueuedPrompt>) => ({
                    id: typeof prompt.id === 'string' ? prompt.id : this.createQueuedPromptId(),
                    content: typeof prompt.content === 'string' ? prompt.content : '',
                    attachments: Array.isArray(prompt.attachments) ? prompt.attachments : [],
                    status: 'queued',
                }))
                : [];
            this.selectedModelIdx = state.selectedModelIdx || 0;
            this.options = state.options || this.options;
            this.userSelectedModel = typeof state.selectedModelIdx === 'number';
            this.nav.resetCursor(this.draft.length);

            const maxPromptId = this.promptQueue.reduce((result, prompt) => {
                const parsedId = Number.parseInt(prompt.id, 10);
                return Number.isFinite(parsedId) ? Math.max(result, parsedId) : result;
            }, 0);
            this.nextQueuedPromptId = Math.max(this.nextQueuedPromptId, maxPromptId + 1);
        }

        this.scrollTranscriptToBottom();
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
            messageTree: this.messageTree,
            attachments: this.attachments,
            promptQueue: this.persistedQueuedPrompts(),
            steeringMessages: this.steeringMessages,
            followUpMessages: this.followUpMessages,
            selectedModelIdx: this.selectedModelIdx,
            options: this.options
        };
    }
}
