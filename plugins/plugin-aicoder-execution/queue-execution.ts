import { ChatResponseMetadata } from '../../src/ai-core/ai.service.js';
import { executeCompaction, updateHistoryMemory, updateHistorySummary } from '../../src/session-core/agent-session-runtime.js';
import { AICoderMessage, AICoderQueuedPrompt } from '../aicoder/core/aicoder.types.js';
import {
    buildRequestMessages,
    failPendingMessage,
    finalizePendingMessage,
    mergeMetadata,
    parseSummaryResponse,
    updatePendingMessage,
} from './stream-accumulator.js';

export interface QueuedPromptEntry extends AICoderQueuedPrompt {
    onSettled?: () => void;
}

export interface ExecutionContext {
    cwd: string;
    runtimeState: any;
    options: any;
    service: any;
    modelRegistry: any;
    skills: any[];
    promptQueue: QueuedPromptEntry[];
    steeringMessages: QueuedPromptEntry[];
    followUpMessages: QueuedPromptEntry[];
    activePromptDisplays: AICoderQueuedPrompt[];
    messages: AICoderMessage[];
    messageTree: Record<string, AICoderMessage>;
    activeRequests: number;
    createRequestId: () => string;
    generateId: () => string;
    selectedModel: () => string;
    summarizePrompt: (prompt: string) => string;
    startProgressUpdates: () => void;
    stopProgressUpdatesIfIdle: () => void;
    syncTranscriptAfterContentChange: () => void;
    notifyRender: () => void;
    log: (msg: string) => void;
    appendStreamingLog: (requestId: string, kind: 'thinking' | 'assistant', text: string) => void;
    flushPendingLogWrites: () => Promise<void>;
}

export function viewQueuedPrompts(
    activePrompts: AICoderQueuedPrompt[],
    promptQueue: QueuedPromptEntry[],
    steeringMessages: QueuedPromptEntry[],
    followUpMessages: QueuedPromptEntry[],
): AICoderQueuedPrompt[] {
    const active = activePrompts.map(prompt => ({
        id: prompt.id,
        content: prompt.content,
        attachments: [...prompt.attachments],
        status: 'active' as const,
    }));

    const queued = promptQueue.map(prompt => ({
        id: prompt.id,
        content: prompt.content,
        attachments: [...prompt.attachments],
        status: 'queued' as const,
    }));

    const steering = steeringMessages.map(prompt => ({
        id: prompt.id,
        content: `[Steering] ${prompt.content}`,
        attachments: [...prompt.attachments],
        status: 'queued' as const,
    }));

    const followUp = followUpMessages.map(prompt => ({
        id: prompt.id,
        content: `[Follow-Up] ${prompt.content}`,
        attachments: [...prompt.attachments],
        status: 'queued' as const,
    }));

    return [...active, ...queued, ...steering, ...followUp];
}

export function persistedQueuedPrompts(promptQueue: QueuedPromptEntry[]): AICoderQueuedPrompt[] {
    return promptQueue.map(prompt => ({
        id: prompt.id,
        content: prompt.content,
        attachments: [...prompt.attachments],
    }));
}

export function activeRequestIds(messages: AICoderMessage[]): Set<string> {
    return new Set(
        messages
            .filter(message => message.pending && typeof message.requestId === 'string')
            .map(message => message.requestId as string),
    );
}

export function enqueuePrompt(
    ctx: ExecutionContext,
    prompt: QueuedPromptEntry,
    isFollowUp: boolean,
): void {
    if (ctx.activeRequests > 0 && isFollowUp) {
        ctx.followUpMessages.push(prompt);
        ctx.log(`queued prompt Follow-Up: ${ctx.summarizePrompt(prompt.content)}`);
        return;
    }

    const queuePosition = ctx.promptQueue.length + 1;
    ctx.promptQueue.push(prompt);
    ctx.log(`queued prompt ${queuePosition}: ${ctx.summarizePrompt(prompt.content)}`);
}

export function dispatchQueuedPrompts(ctx: ExecutionContext): void {
    while (ctx.activeRequests < ctx.runtimeState.noOfParallelRequests && ctx.promptQueue.length > 0) {
        const nextPrompt = ctx.promptQueue.shift();
        if (!nextPrompt) {
            return;
        }

        void executeQueuedPrompt(ctx, nextPrompt);
    }
}

export async function executeQueuedPrompt(ctx: ExecutionContext, prompt: QueuedPromptEntry): Promise<void> {
    const requestId = ctx.createRequestId();
    const requestAttachments = [...prompt.attachments];
    const parentId = ctx.messages.length > 0 ? ctx.messages[ctx.messages.length - 1].id : null;
    const userMsg: AICoderMessage = { id: ctx.generateId(), parentId, role: 'user', content: prompt.content, requestId };
    const assistantMsg: AICoderMessage = {
        id: ctx.generateId(),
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

    ctx.messageTree[userMsg.id] = userMsg;
    ctx.messageTree[assistantMsg.id] = assistantMsg;

    ctx.activePromptDisplays.push({
        id: prompt.id,
        content: prompt.content,
        attachments: [...prompt.attachments],
        status: 'active',
    });
    ctx.messages.push(userMsg, assistantMsg);
    ctx.activeRequests += 1;
    ctx.startProgressUpdates();
    ctx.syncTranscriptAfterContentChange();
    ctx.notifyRender();

    ctx.log(
        `sent prompt with ${requestAttachments.length} attachments using ${ctx.selectedModel()} `
        + `(${ctx.runtimeState.useThinkingModel ? 'thinking on' : 'thinking off'}): ${ctx.summarizePrompt(prompt.content)}`,
    );

    try {
        let chatEndpoint = ctx.runtimeState.endpoint;
        let chatHeaders: Record<string, string> | undefined = undefined;

        if (ctx.modelRegistry) {
            const selected = ctx.modelRegistry.getAll().find((m: any) => m.id === ctx.selectedModel());
            if (selected) {
                if (selected.baseUrl) {
                    chatEndpoint = selected.baseUrl;
                }
                const auth = await ctx.modelRegistry.getApiKeyAndHeaders(selected);
                if (auth.ok) {
                    chatHeaders = auth.headers;
                }
            }
        }

        const stream = ctx.service.chat(ctx.cwd, buildRequestMessages(ctx.messages, requestId) as any, requestAttachments, {
            endpoint: chatEndpoint,
            model: ctx.selectedModel(),
            useThinkingModel: ctx.runtimeState.useThinkingModel,
            steeringMode: ctx.options.steeringMode || 'all',
        }, ctx.skills, chatHeaders, {
            getSteeringMessages: () => {
                const messages = [...ctx.steeringMessages];
                ctx.steeringMessages = [];
                return messages;
            }
        });

        let fullResponse = '';
        let fullThinking = '';
        let metadata: ChatResponseMetadata | undefined;
        for await (const chunk of stream) {
            updatePendingMessage(
                ctx.messages,
                ctx.messageTree,
                requestId,
                chunk,
                (rId: string, k: 'thinking' | 'assistant', txt: string) => ctx.appendStreamingLog(rId, k, txt),
                () => ctx.stopProgressUpdatesIfIdle(),
                () => ctx.syncTranscriptAfterContentChange(),
                () => ctx.notifyRender(),
            );
            if (chunk.content) {
                fullResponse += chunk.content;
            }
            if (chunk.thinking) {
                fullThinking += chunk.thinking;
            }
            metadata = mergeMetadata(metadata, chunk.metadata);
        }

        const completedThinkingText = fullThinking.trim();
        const parsedResponse = parseSummaryResponse(fullResponse.trim());
        if (parsedResponse.summary) {
            updateHistorySummary(parsedResponse.summary);
            ctx.log('received a summary update');
        }

        finalizePendingMessage(
            ctx.messages,
            ctx.messageTree,
            requestId,
            parsedResponse.body,
            completedThinkingText,
            metadata,
            () => ctx.stopProgressUpdatesIfIdle(),
            () => ctx.syncTranscriptAfterContentChange(),
        );
        await ctx.flushPendingLogWrites();

        if (parsedResponse.body) {
            updateHistoryMemory(prompt.content, parsedResponse.body);
            if (ctx.options.compaction) {
                await executeCompaction(
                    ctx.options.compaction.enabled,
                    ctx.options.compaction.reserveTokens,
                    ctx.options.compaction.keepRecentTokens,
                    ctx.options.num_ctx,
                    ctx.runtimeState.endpoint,
                    ctx.selectedModel()
                );
            }
            ctx.log(`received response from ${ctx.selectedModel()} (${parsedResponse.body.length} chars)`);
        }

        ctx.notifyRender();
    } catch (error) {
        failPendingMessage(
            ctx.messages,
            ctx.messageTree,
            requestId,
            error,
            () => ctx.generateId(),
            () => ctx.stopProgressUpdatesIfIdle(),
            () => ctx.syncTranscriptAfterContentChange(),
        );
        await ctx.flushPendingLogWrites();
        ctx.log(`request failed: ${String(error)}`);
        ctx.notifyRender();
    } finally {
        ctx.activeRequests = Math.max(0, ctx.activeRequests - 1);
        ctx.stopProgressUpdatesIfIdle();
        ctx.activePromptDisplays = ctx.activePromptDisplays.filter(activePrompt => activePrompt.id !== prompt.id);
        prompt.onSettled?.();

        if (ctx.activeRequests === 0 && ctx.followUpMessages.length > 0) {
            const followUps = [...ctx.followUpMessages];
            ctx.followUpMessages = [];
            ctx.promptQueue.push(...followUps);
        }

        ctx.notifyRender();
        dispatchQueuedPrompts(ctx);
    }
}
