import type { AssistantMessage, UserMessage } from '@earendil-works/vimai-ai';
import { pluginLog } from '../plugins-tool-read/plugins.ts';
import { AgentSessionRuntime } from '../session-core/agent-session-runtime.js';
import { CompactionEntry, SessionManager } from '../session-storage-io/session-manager.js';

import {
	estimateTokens,
	findCutPoint,
	prepareCompaction,
	type CompactionPreparation,
	type CutPointResult,
	type HistoryItem,
} from "../ai-core/history-memory-cutpoint.js";

export {
	type CompactionPreparation,
	type CutPointResult,
	estimateTokens,
	findCutPoint,
	type HistoryItem,
	prepareCompaction,
};

export interface HistoryStore {
    summary: string | null;
    items: HistoryItem[];
}

export const SUMMARY_EMPTY = null;
export const HISTORY_ASSISTANT_USAGE = {
    input: 0,
    output: 0,
    cacheRead: 0,
    cacheWrite: 0,
    totalTokens: 0,
    cost: {
        input: 0,
        output: 0,
        cacheRead: 0,
        cacheWrite: 0,
        total: 0,
    },
} as const;

export function extractMessageText(content: string | Array<{ type: string; text?: string }>): string {
    if (typeof content === 'string') {
        return content;
    }

    return content
        .filter((part): part is { type: 'text'; text: string } => part.type === 'text' && typeof part.text === 'string')
        .map((part) => part.text)
        .join('');
}

export function appendHistoryItem(sessionManager: SessionManager, item: HistoryItem): void {
    const timestamp = Date.now();
    const userMessage: UserMessage = {
        role: 'user',
        content: item.request,
        timestamp,
    };
    const assistantMessage: AssistantMessage = {
        role: 'assistant',
        content: item.response ? [{ type: 'text', text: item.response }] : [],
        api: 'openai-responses',
        provider: 'openai',
        model: 'history',
        usage: HISTORY_ASSISTANT_USAGE,
        stopReason: 'stop',
        timestamp: timestamp + 1,
    };

    sessionManager.appendMessage(userMessage);
    sessionManager.appendMessage(assistantMessage);
}

let globalRuntime: AgentSessionRuntime | null = null;

export function getRuntime(cwd: string = process.cwd()): AgentSessionRuntime {
    if (!globalRuntime) {
        globalRuntime = AgentSessionRuntime.create(cwd);
    }
    return globalRuntime;
}

export function clearHistoryStoreForTest(): void {
    const inMemoryManager = SessionManager.inMemory(process.cwd());
    globalRuntime = AgentSessionRuntime.createLegacy(inMemoryManager);
}

export function getHistorySnapshot(): HistoryStore {
    const runtime = getRuntime();
    const branch = runtime.sessionManager.getBranch();
    
    let summary: string | null = null;
    for (let i = branch.length - 1; i >= 0; i--) {
        const entry = branch[i];
        if (entry.type === 'compaction') {
            summary = (entry as CompactionEntry).summary;
            break;
        }
    }
    
    const items: HistoryItem[] = [];
    let pendingRequest: string | null = null;
    for (const entry of branch) {
        if (entry.type === 'message') {
            if (entry.message.role === 'user') {
                const request = extractMessageText(entry.message.content);
                pendingRequest = request || null;
                continue;
            }

            if (entry.message.role === 'assistant' && pendingRequest !== null) {
                items.push({
                    request: pendingRequest,
                    response: extractMessageText(entry.message.content),
                });
                pendingRequest = null;
            }
        }
    }
    
    return { summary, items };
}

export function restoreHistorySnapshot(state: Partial<HistoryStore> | null | undefined): void {
    if (!state) return;
    
    if (globalRuntime) {
        const inMemoryManager = SessionManager.inMemory(process.cwd());
        globalRuntime = AgentSessionRuntime.createLegacy(inMemoryManager);
    }
    const runtime = globalRuntime ?? getRuntime();
    
    if (state.summary && typeof state.summary === 'string') {
        runtime.sessionManager.appendCompaction(state.summary, "root", 0);
    }
    
    if (Array.isArray(state.items)) {
        for (const item of state.items) {
            if (typeof item?.request === 'string' && typeof item?.response === 'string') {
                appendHistoryItem(runtime.sessionManager, item);
            }
        }
    }
}

export function updateHistoryMemory(request: string, response: string): void {
    const runtime = getRuntime();
    appendHistoryItem(runtime.sessionManager, { request, response });
    pluginLog('aicoder', `saved turn 1 to memory`);
}

export function updateHistorySummary(summary: string): void {
    const runtime = getRuntime();
    const leafId = runtime.sessionManager.getLeafId() || "root";
    runtime.sessionManager.appendCompaction(summary, leafId, 0);
    pluginLog('aicoder', 'updated conversation summary');
}

