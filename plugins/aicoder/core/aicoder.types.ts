import { ChatResponseMetadata } from '../../../src/core/ai/ai-service/part1/ai.service.js';

export interface Attachment {
    path: string;
    type: 'file' | 'context' | 'image';
    mimeType?: string;
    data?: Buffer;
}

export interface AICoderQueuedPrompt {
    id: string;
    content: string;
    attachments: Attachment[];
    status?: 'queued' | 'active';
}

export type AICoderHeaderSection = 'provider' | 'model';

export type AICoderViewRowKind = 'header' | 'provider-item' | 'model-item' | 'options-toggle' | 'option-item' | 'metadata-toggle' | 'metadata-view-toggle' | 'prompt' | 'queued-prompt' | 'slash-command' | 'tree-item' | 'spacer' | 'content';


export interface AICoderViewRow {
    line: string;
    kind: AICoderViewRowKind;
    index?: number;
    messageIndex?: number;
    plainText?: string;
    textStart?: number;
    textEnd?: number;
    transcriptIndex?: number;
}

export interface AICoderViewLayout {
    rows: AICoderViewRow[];
    fixedRows: AICoderViewRow[];
    transcriptRows: AICoderViewRow[];
    composerRows: AICoderViewRow[];
    transcriptViewportHeight: number;
    transcriptScroll: number;
}

export interface AICoderViewState {
    provider: string;
    availableProviders: string[];
    model: string;
    options: AICoderOptions;
    modelOpen: boolean;
    optionsOpen: boolean;
    treeOpen: boolean;
    selectedOptionIdx: number;
    providerOpen: boolean;
    availableModels: string[];
    metadataParsed: boolean;
    queuedPrompts?: AICoderQueuedPrompt[];
    steeringMessages?: AICoderQueuedPrompt[];
    followUpMessages?: AICoderQueuedPrompt[];
    selectedHeaderSection: AICoderHeaderSection;
    selectedRow: number;
    promptSelectionStart?: number;
    promptSelectionEnd?: number;
    transcriptSelectionStartRow?: number;
    transcriptSelectionEndRow?: number;
    availableSlashCommands?: { name: string; description: string }[];
    selectedSlashCommandIdx?: number;
    treeNodes?: { id: string; prefix: string; label: string; isSelected: boolean }[];
    selectedTreeIdx?: number;
}

export interface AICoderMessage {
    id: string;
    parentId: string | null;
    role: 'user' | 'assistant' | 'system';
    content: string;
    thinking?: string;
    metadata?: ChatResponseMetadata;
    metadataOpen?: boolean;
    awaitingResponse?: boolean;
    pendingStatusFrame?: number;
    requestStartedAt?: number;
    pending?: boolean;
    requestId?: string;
}

export interface AICoderOptions {
    temperature: number;
    top_p: number;
    top_k: number;
    num_ctx: number;
    repeat_penalty: number;
    steeringMode?: 'all' | 'one-at-a-time';
    compaction?: {
        enabled: boolean;
        reserveTokens: number;
        keepRecentTokens: number;
    };
}

export interface AICoderState {
    draft: string;
    messages: AICoderMessage[];
    attachments: Attachment[];
    promptQueue?: AICoderQueuedPrompt[];
    steeringMessages?: AICoderQueuedPrompt[];
    followUpMessages?: AICoderQueuedPrompt[];
    messageTree?: Record<string, AICoderMessage>;
}
