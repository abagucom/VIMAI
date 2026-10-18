import { ChatResponseMetadata } from '../../src/ai-core/ai.service.js';
import { AICoderMessage } from '../aicoder/core/aicoder.types.js';

export function findPendingMessageIndex(messages: AICoderMessage[], requestId: string): number {
    return messages.findIndex(message => message.pending && message.requestId === requestId);
}

export function isRequestPending(messages: AICoderMessage[], requestId: string | undefined): boolean {
    return typeof requestId === 'string' && messages.some(message => message.pending && message.requestId === requestId);
}

export function buildRequestMessages(messages: AICoderMessage[], requestId: string): Array<{ role: AICoderMessage['role']; content: string }> {
    return messages
        .filter(message => !message.pending)
        .filter(message => !message.requestId || message.requestId === requestId || !isRequestPending(messages, message.requestId))
        .map(message => ({ role: message.role, content: message.content }));
}

export function mergeMetadata(
    current: ChatResponseMetadata | undefined,
    next: ChatResponseMetadata | undefined,
): ChatResponseMetadata | undefined {
    if (!next) {
        return current;
    }

    return {
        ...(current ?? {}),
        ...next,
    };
}

export function parseSummaryResponse(content: string): { summary: string | null; body: string } {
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

export function updatePendingMessage(
    messages: AICoderMessage[],
    messageTree: Record<string, AICoderMessage>,
    requestId: string,
    chunk: { content?: string; thinking?: string; metadata?: ChatResponseMetadata },
    appendStreamingLog: (requestId: string, kind: 'thinking' | 'assistant', text: string) => void,
    stopProgressUpdatesIfIdle: () => void,
    syncTranscriptAfterContentChange: () => void,
    notifyRender: () => void,
): void {
    const messageIndex = findPendingMessageIndex(messages, requestId);
    if (messageIndex === -1) {
        return;
    }

    const currentMessage = messages[messageIndex];
    const hasVisibleResponse = !!chunk.content || !!chunk.thinking;
    messages[messageIndex] = {
        ...currentMessage,
        content: `${currentMessage.content}${chunk.content ?? ''}`,
        thinking: `${currentMessage.thinking ?? ''}${chunk.thinking ?? ''}`,
        metadata: mergeMetadata(currentMessage.metadata, chunk.metadata),
        awaitingResponse: hasVisibleResponse ? false : currentMessage.awaitingResponse,
        pendingStatusFrame: hasVisibleResponse ? undefined : currentMessage.pendingStatusFrame,
    };
    messageTree[currentMessage.id] = messages[messageIndex];

    if (chunk.thinking) {
        appendStreamingLog(requestId, 'thinking', chunk.thinking);
    }

    if (chunk.content) {
        appendStreamingLog(requestId, 'assistant', chunk.content);
    }

    stopProgressUpdatesIfIdle();
    syncTranscriptAfterContentChange();
    notifyRender();
}

export function finalizePendingMessage(
    messages: AICoderMessage[],
    messageTree: Record<string, AICoderMessage>,
    requestId: string,
    body: string,
    thinking: string,
    metadata: ChatResponseMetadata | undefined,
    stopProgressUpdatesIfIdle: () => void,
    syncTranscriptAfterContentChange: () => void,
): void {
    const messageIndex = findPendingMessageIndex(messages, requestId);
    if (messageIndex === -1) {
        return;
    }

    const currentMessage = messages[messageIndex];
    if (!body && !thinking && !metadata) {
        messages.splice(messageIndex, 1);
        return;
    }

    messages[messageIndex] = {
        id: currentMessage.id,
        parentId: currentMessage.parentId,
        role: 'assistant',
        content: body,
        ...(thinking ? { thinking } : {}),
        ...(metadata ? { metadata } : {}),
        ...(currentMessage.metadataOpen ? { metadataOpen: currentMessage.metadataOpen } : {}),
    };
    messageTree[currentMessage.id] = messages[messageIndex];

    stopProgressUpdatesIfIdle();
    syncTranscriptAfterContentChange();
}

export function failPendingMessage(
    messages: AICoderMessage[],
    messageTree: Record<string, AICoderMessage>,
    requestId: string,
    error: unknown,
    generateId: () => string,
    stopProgressUpdatesIfIdle: () => void,
    syncTranscriptAfterContentChange: () => void,
): void {
    const messageIndex = findPendingMessageIndex(messages, requestId);
    const content = `Error: ${String(error)}`;

    if (messageIndex === -1) {
        const parentId = messages.length > 0 ? messages[messages.length - 1].id : null;
        const msg: AICoderMessage = { id: generateId(), parentId, role: 'system', content };
        messages.push(msg);
        messageTree[msg.id] = msg;
        stopProgressUpdatesIfIdle();
        return;
    }

    const currentMessage = messages[messageIndex];
    messages[messageIndex] = { id: currentMessage.id, parentId: currentMessage.parentId, role: 'system', content };
    messageTree[currentMessage.id] = messages[messageIndex];
    stopProgressUpdatesIfIdle();
    syncTranscriptAfterContentChange();
}

