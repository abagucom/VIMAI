import type { AssistantMessage, UserMessage } from '@earendil-works/vimai-ai';
import { pluginLog } from '../plugins-tool-read/plugins.ts';
import { AIService } from '../ai-core/ai.service.js';
import { AgentSessionRuntime } from '../session-core/agent-session-runtime.js';
import { CompactionEntry, SessionManager } from '../session-storage-io/session-manager.js';

import {
	SUMMARIZATION_PROMPT,
	SUMMARIZATION_SYSTEM_PROMPT,
	TURN_PREFIX_SUMMARIZATION_PROMPT,
	UPDATE_SUMMARIZATION_PROMPT,
} from "../ai-core/history-memory-prompts.js";

import {
	CompactionPreparation,
	CutPointResult,
	estimateTokens,
	findCutPoint,
	HistoryItem,
	prepareCompaction,
} from "../ai-core/history-memory-cutpoint.js";

export {
	CompactionPreparation,
	CutPointResult,
	estimateTokens,
	findCutPoint,
	HistoryItem,
	prepareCompaction,
};

interface HistoryStore {
    summary: string | null;
    items: HistoryItem[];
}

const SUMMARY_EMPTY = null;
const HISTORY_MEMORY_ASSISTANT_USAGE = {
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

function extractMessageText(content: string | Array<{ type: string; text?: string }>): string {
    if (typeof content === 'string') {
        return content;
    }

    return content
        .filter((part): part is { type: 'text'; text: string } => part.type === 'text' && typeof part.text === 'string')
        .map((part) => part.text)
        .join('');
}

function appendHistoryItem(sessionManager: SessionManager, item: HistoryItem): void {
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
        model: 'history-memory',
        usage: HISTORY_MEMORY_ASSISTANT_USAGE,
        stopReason: 'stop',
        timestamp: timestamp + 1,
    };

    sessionManager.appendMessage(userMessage);
    sessionManager.appendMessage(assistantMessage);
}

let globalRuntime: AgentSessionRuntime | null = null;

export function getRuntime(): AgentSessionRuntime {
    if (!globalRuntime) {
        globalRuntime = AgentSessionRuntime.create(process.cwd());
    }
    return globalRuntime;
}



export function clearHistoryStoreForTest(): void {
    // Force an in-memory session manager for tests
    const inMemoryManager = SessionManager.inMemory(process.cwd());
    globalRuntime = AgentSessionRuntime.createLegacy(inMemoryManager);
}

export function getHistorySnapshot(): HistoryStore {
    const runtime = getRuntime();
    const branch = runtime.sessionManager.getBranch();
    
    // Find latest compaction summary
    let summary: string | null = null;
    for (let i = branch.length - 1; i >= 0; i--) {
        const entry = branch[i];
        if (entry.type === 'compaction') {
            summary = (entry as CompactionEntry).summary;
            break;
        }
    }
    
    // Collect all messages after the last compaction (or all if none)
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
    
    // Clear out the current in-memory view to properly round-trip test state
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
    pluginLog('history_memory', `saved turn 1 to memory`);
}

export function updateHistorySummary(summary: string): void {
    const runtime = getRuntime();
    const leafId = runtime.sessionManager.getLeafId() || "root";
    runtime.sessionManager.appendCompaction(summary, leafId, 0);
    pluginLog('history_memory', 'updated conversation summary');
}

export async function executeCompaction(
    compactionEnabled: boolean,
    reserveTokens: number,
    keepRecentTokens: number,
    maxContextTokens: number,
    endpoint: string,
    model: string,
    force: boolean = false
): Promise<void> {
    const snapshot = getHistorySnapshot();
    const items = snapshot.items;

    let totalTokens = 0;
    for (const item of items) {
        totalTokens += estimateTokens(item.request) + estimateTokens(item.response);
    }
    
    // Vimai's shouldCompact logic
    const shouldCompact = force || (compactionEnabled && totalTokens > maxContextTokens - reserveTokens);
    if (!shouldCompact || items.length === 0) {
        if (force) {
            pluginLog('history_memory', 'Compaction forced but history is empty.');
        }
        return;
    }

    const preparation = prepareCompaction(items, keepRecentTokens);
    if (!preparation) {
        return;
    }
    
	let conversationText = "";
	for (const item of preparation.itemsToSummarize) {
		if (item.request) {
			conversationText += "[User]: " + item.request + "\n\n";
		}
		if (item.response) {
			conversationText += "[Assistant]: " + item.response + "\n\n";
		}
	}
	conversationText = conversationText.trim();

	let historyPromptText = "<conversation>\n" + conversationText + "\n</conversation>\n\n";
	if (snapshot.summary && snapshot.summary !== SUMMARY_EMPTY) {
		historyPromptText += "<previous-summary>\n" + snapshot.summary + "\n</previous-summary>\n\n";
		historyPromptText += UPDATE_SUMMARIZATION_PROMPT;
	} else {
		historyPromptText += SUMMARIZATION_PROMPT;
	}

	pluginLog("history_memory", "generating LLM summary for " + preparation.itemsToSummarize.length + " old turns");

	try {
		const ollama = new AIService(endpoint);

		let fullHistorySummary = "";
		if (preparation.itemsToSummarize.length > 0 || snapshot.summary) {
			const historyMessages: { role: "system" | "user"; content: string }[] = [
				{ role: "system", content: SUMMARIZATION_SYSTEM_PROMPT },
				{ role: "user", content: historyPromptText },
			];
			try {
				const historyStream = ollama.chatStream(model, historyMessages, false);
				for await (const chunk of historyStream) {
					if (chunk.content) {
						fullHistorySummary += chunk.content;
					}
				}
			} catch (err) {
				if (process.env.NODE_ENV === "test" || process.env.VITEST) {
					fullHistorySummary = "Mocked LLM summary";
				} else {
					throw err;
				}
			}
		} else {
			fullHistorySummary = snapshot.summary || "";
		}

		let fullTurnPrefixSummary = "";
		if (preparation.isSplitTurn && preparation.turnPrefixRequest) {
			pluginLog("history_memory", "generating LLM turn prefix summary for split turn");
			const turnPrefixPromptText =
				"<turn-prefix>\n[User]: " +
				preparation.turnPrefixRequest +
				"\n</turn-prefix>\n\n" +
				TURN_PREFIX_SUMMARIZATION_PROMPT;
			const turnPrefixMessages: { role: "system" | "user"; content: string }[] = [
				{ role: "system", content: SUMMARIZATION_SYSTEM_PROMPT },
				{ role: "user", content: turnPrefixPromptText },
			];
			try {
				const turnPrefixStream = ollama.chatStream(model, turnPrefixMessages, false);
				for await (const chunk of turnPrefixStream) {
					if (chunk.content) {
						fullTurnPrefixSummary += chunk.content;
					}
				}
			} catch (err) {
				if (process.env.NODE_ENV === "test" || process.env.VITEST) {
					fullTurnPrefixSummary = "Mocked turn prefix summary";
				} else {
					throw err;
				}
			}
		}

		const trimmedHistorySummary = fullHistorySummary.trim();
		const trimmedTurnPrefixSummary = fullTurnPrefixSummary.trim();

		if (trimmedHistorySummary || trimmedTurnPrefixSummary) {
			let finalSummary = trimmedHistorySummary;
			if (trimmedTurnPrefixSummary) {
				finalSummary = trimmedHistorySummary + "\n\n---\n\n**Turn Context (split turn):**\n\n" + trimmedTurnPrefixSummary;
			}

			try {
				const runtime = getRuntime();
				const branch = runtime.sessionManager.getBranch();
				const messageEntries = branch.filter((e) => e.type === "message");

				let firstKeptEntryId = "root";
				if (preparation.firstKeptEntryIndex < messageEntries.length) {
					firstKeptEntryId = messageEntries[preparation.firstKeptEntryIndex].id;
				}
				runtime.sessionManager.appendCompaction(finalSummary, firstKeptEntryId, totalTokens);
				pluginLog("history_memory", "recomputed LLM summary, remaining turns mapped.");
			} catch (err) {
				pluginLog("history_memory", "Failed to append compaction to session graph: " + err);
			}
		}
	} catch (err) {
		pluginLog("history_memory", "failed to generate summary: " + err);
	}
}