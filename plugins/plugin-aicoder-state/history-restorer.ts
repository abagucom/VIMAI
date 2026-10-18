import { getRuntime } from '../../src/session-core/agent-session-runtime.js';
import { AICoderMessage, AICoderQueuedPrompt } from '../aicoder/core/aicoder.types.js';

export function extractSessionMessageText(content: string | Array<{ type: string; text?: string }>): string {
    if (typeof content === 'string') {
        return content;
    }

    return content
        .filter((part): part is { type: 'text'; text: string } => part.type === 'text' && typeof part.text === 'string')
        .map((part) => part.text)
        .join('');
}

export function rebuildMessagesFromHistorySnapshot(generateId: () => string): {
    messages: AICoderMessage[];
    messageTree: Record<string, AICoderMessage>;
} {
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
                id: generateId(),
                parentId,
                role: 'user',
                content: legacyRequest,
            };
            const assistantMessage: AICoderMessage = {
                id: generateId(),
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
            const request = extractSessionMessageText(entry.message.content);
            if (!request) {
                pendingUserMessage = null;
                continue;
            }

            pendingUserMessage = {
                id: generateId(),
                parentId,
                role: 'user',
                content: request,
            };
            continue;
        }

        if (entry.message.role !== 'assistant' || !pendingUserMessage) {
            continue;
        }

        const response = extractSessionMessageText(entry.message.content);
        const assistantMessage: AICoderMessage = {
            id: generateId(),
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

    return { messages: rebuiltMessages, messageTree: rebuiltTree };
}

export function getMessagePath(messageTree: Record<string, AICoderMessage>, headId: string): AICoderMessage[] {
    const path: AICoderMessage[] = [];
    let currentId: string | null = headId;
    while (currentId && messageTree[currentId]) {
        path.push(messageTree[currentId]);
        currentId = messageTree[currentId].parentId;
    }
    return path.reverse();
}

export function restoreState(ctx: any, cwd: string, state: any): void {
    ctx.cwd = cwd;
    ctx.configureRuntimeResources();
    ctx.transcriptScroll = 0;
    ctx.followTranscriptOutput = true;
    ctx.activePromptDisplays = [];
    ctx.clearPromptSelection();
    ctx.clearTranscriptSelection();
    ctx.clearMouseInteraction();
    if (state) {
        ctx.draft = state.draft || '';
        ctx.messages = state.messages || [];
        ctx.messageTree = state.messageTree || {};
        ctx.attachments = state.attachments || [];
        ctx.promptQueue = Array.isArray(state.promptQueue)
            ? state.promptQueue.map((prompt: Partial<AICoderQueuedPrompt>) => ({
                id: typeof prompt.id === 'string' ? prompt.id : ctx.createQueuedPromptId(),
                content: typeof prompt.content === 'string' ? prompt.content : '',
                attachments: Array.isArray(prompt.attachments) ? prompt.attachments : [],
                status: 'queued',
            }))
            : [];
        ctx.steeringMessages = Array.isArray(state.steeringMessages)
            ? state.steeringMessages.map((prompt: Partial<AICoderQueuedPrompt>) => ({
                id: typeof prompt.id === 'string' ? prompt.id : ctx.createQueuedPromptId(),
                content: typeof prompt.content === 'string' ? prompt.content : '',
                attachments: Array.isArray(prompt.attachments) ? prompt.attachments : [],
                status: 'queued',
            }))
            : [];
        ctx.followUpMessages = Array.isArray(state.followUpMessages)
            ? state.followUpMessages.map((prompt: Partial<AICoderQueuedPrompt>) => ({
                id: typeof prompt.id === 'string' ? prompt.id : ctx.createQueuedPromptId(),
                content: typeof prompt.content === 'string' ? prompt.content : '',
                attachments: Array.isArray(prompt.attachments) ? prompt.attachments : [],
                status: 'queued',
            }))
            : [];
        ctx.selectedModelIdx = state.selectedModelIdx || 0;
        ctx.options = state.options || ctx.options;
        ctx.userSelectedModel = typeof state.selectedModelIdx === 'number';
        ctx.nav.resetCursor(ctx.draft.length);

        const maxPromptId = ctx.promptQueue.reduce((result: number, prompt: any) => {
            const parsedId = Number.parseInt(prompt.id, 10);
            return Number.isFinite(parsedId) ? Math.max(result, parsedId) : result;
        }, 0);
        ctx.nextQueuedPromptId = Math.max(ctx.nextQueuedPromptId, maxPromptId + 1);
    }

    ctx.scrollTranscriptToBottom();
}

export function persistState(ctx: any): any {
    return {
        draft: ctx.draft,
        messages: ctx.messages,
        messageTree: ctx.messageTree,
        attachments: ctx.attachments,
        promptQueue: ctx.persistedQueuedPrompts(),
        steeringMessages: ctx.steeringMessages,
        followUpMessages: ctx.followUpMessages,
        selectedModelIdx: ctx.selectedModelIdx,
        options: ctx.options,
    };
}

