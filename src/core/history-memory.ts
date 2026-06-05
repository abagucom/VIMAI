import type { AssistantMessage, UserMessage } from '@earendil-works/vimai-ai';
import { pluginLog } from './plugins.js';
import { AIService } from './ai.service.js';
import { AgentSessionRuntime } from './agent-session-runtime.js';
import { CompactionEntry, SessionManager } from './session-manager.js';

const SUMMARIZATION_SYSTEM_PROMPT = `You are a context summarization assistant. Your task is to read a conversation between a user and an AI coding assistant, then produce a structured summary following the exact format specified.

Do NOT continue the conversation. Do NOT respond to any questions in the conversation. ONLY output the structured summary.`;

const SUMMARIZATION_PROMPT = `The messages above are a conversation to summarize. Create a structured context checkpoint summary that another LLM will use to continue the work.

Use this EXACT format:

## Goal
[What is the user trying to accomplish? Can be multiple items if the session covers different tasks.]

## Constraints & Preferences
- [Any constraints, preferences, or requirements mentioned by user]
- [Or "(none)" if none were mentioned]

## Progress
### Done
- [x] [Completed tasks/changes]

### In Progress
- [ ] [Current work]

### Blocked
- [Issues preventing progress, if any]

## Key Decisions
- **[Decision]**: [Brief rationale]

## Next Steps
1. [Ordered list of what should happen next]

## Critical Context
- [Any data, examples, or references needed to continue]
- [Or "(none)" if not applicable]

Keep each section concise. Preserve exact file paths, function names, and error messages.`;

const UPDATE_SUMMARIZATION_PROMPT = `The messages above are NEW conversation messages to incorporate into the existing summary provided in <previous-summary> tags.

Update the existing structured summary with new information. RULES:
- PRESERVE all existing information from the previous summary
- ADD new progress, decisions, and context from the new messages
- UPDATE the Progress section: move items from "In Progress" to "Done" when completed
- UPDATE "Next Steps" based on what was accomplished
- PRESERVE exact file paths, function names, and error messages
- If something is no longer relevant, you may remove it

Use this EXACT format:

## Goal
[Preserve existing goals, add new ones if the task expanded]

## Constraints & Preferences
- [Preserve existing, add new ones discovered]

## Progress
### Done
- [x] [Include previously done items AND newly completed items]

### In Progress
- [ ] [Current work - update based on progress]

### Blocked
- [Current blockers - remove if resolved]

## Key Decisions
- **[Decision]**: [Brief rationale] (preserve all previous, add new)

## Next Steps
1. [Update based on current state]

## Critical Context
- [Preserve important context, add new if needed]

Keep each section concise. Preserve exact file paths, function names, and error messages.`;

interface HistoryItem {
    request: string;
    response: string;
}

interface HistoryStore {
    summary: string | null;
    items: HistoryItem[];
}

const TOKEN_DIVISOR = 4;
const MIN_SUMMARY_CHARACTERS = 64;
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

function createEmptyStore(): HistoryStore {
    return {
        summary: SUMMARY_EMPTY,
        items: [],
    };
}

function cloneItem(item: HistoryItem): HistoryItem {
    return {
        request: item.request,
        response: item.response,
    };
}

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

export function estimateTokens(text: string): number {
    return Math.ceil(text.length / 4);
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

const TURN_PREFIX_SUMMARIZATION_PROMPT = `This is the PREFIX of a turn that was too large to keep. The SUFFIX (recent work) is retained.

Summarize the prefix to provide context for the retained suffix:

## Original Request
[What did the user ask for in this turn?]

## Early Progress
- [Key decisions and work done in the prefix]

## Context for Suffix
- [Information needed to understand the retained recent work]

Be concise. Focus on what's needed to understand the kept suffix.`;

export interface CutPointResult {
    firstKeptEntryIndex: number;
    turnStartIndex: number;
    isSplitTurn: boolean;
}

export function findCutPoint(
    items: HistoryItem[],
    keepRecentTokens: number
): CutPointResult {
    if (items.length === 0) {
        return { firstKeptEntryIndex: 0, turnStartIndex: -1, isSplitTurn: false };
    }

    let accumulatedTokens = 0;
    let cutIndex = items.length;

    for (let i = items.length - 1; i >= 0; i--) {
        const requestTokens = estimateTokens(items[i].request);
        const responseTokens = estimateTokens(items[i].response);
        const itemTokens = requestTokens + responseTokens;
        
        if (accumulatedTokens + itemTokens > keepRecentTokens) {
            // Check if we can split this turn by keeping only the response
            if (accumulatedTokens + responseTokens <= keepRecentTokens) {
                return {
                    firstKeptEntryIndex: i,
                    turnStartIndex: i,
                    isSplitTurn: true
                };
            }
            // Cannot even fit the response, cut entirely before this item
            return {
                firstKeptEntryIndex: i + 1,
                turnStartIndex: -1,
                isSplitTurn: false
            };
        }
        
        accumulatedTokens += itemTokens;
        cutIndex = i;
    }

    return {
        firstKeptEntryIndex: cutIndex,
        turnStartIndex: -1,
        isSplitTurn: false
    };
}

export interface CompactionPreparation {
    firstKeptEntryIndex: number;
    itemsToSummarize: HistoryItem[];
    turnPrefixRequest: string | null;
    isSplitTurn: boolean;
}

export function prepareCompaction(
    items: HistoryItem[],
    keepRecentTokens: number
): CompactionPreparation | undefined {
    const cutPoint = findCutPoint(items, keepRecentTokens);
    
    if (cutPoint.firstKeptEntryIndex === 0 && !cutPoint.isSplitTurn) {
        return undefined;
    }

    const historyEnd = cutPoint.isSplitTurn ? cutPoint.turnStartIndex : cutPoint.firstKeptEntryIndex;
    const itemsToSummarize = items.slice(0, historyEnd);
    const turnPrefixRequest = cutPoint.isSplitTurn ? items[cutPoint.turnStartIndex].request : null;

    return {
        firstKeptEntryIndex: cutPoint.firstKeptEntryIndex,
        itemsToSummarize,
        turnPrefixRequest,
        isSplitTurn: cutPoint.isSplitTurn
    };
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
    
    let conversationText = '';
    for (const item of preparation.itemsToSummarize) {
        if (item.request) {
            conversationText += `[User]: ${item.request}\n\n`;
        }
        if (item.response) {
            conversationText += `[Assistant]: ${item.response}\n\n`;
        }
    }
    conversationText = conversationText.trim();

    let historyPromptText = `<conversation>\n${conversationText}\n</conversation>\n\n`;
    if (snapshot.summary && snapshot.summary !== SUMMARY_EMPTY) {
        historyPromptText += `<previous-summary>\n${snapshot.summary}\n</previous-summary>\n\n`;
        historyPromptText += UPDATE_SUMMARIZATION_PROMPT;
    } else {
        historyPromptText += SUMMARIZATION_PROMPT;
    }

    pluginLog('history_memory', `generating LLM summary for ${preparation.itemsToSummarize.length} old turns`);

    try {
        const ollama = new AIService(endpoint);
        
        let fullHistorySummary = '';
        if (preparation.itemsToSummarize.length > 0 || snapshot.summary) {
            const historyMessages: { role: 'system' | 'user'; content: string }[] = [
                { role: 'system', content: SUMMARIZATION_SYSTEM_PROMPT },
                { role: 'user', content: historyPromptText }
            ];
            const historyStream = ollama.chatStream(model, historyMessages, false);
            for await (const chunk of historyStream) {
                 if (chunk.content) {
                     fullHistorySummary += chunk.content;
                 }
            }
        } else {
            fullHistorySummary = snapshot.summary || '';
        }

        let fullTurnPrefixSummary = '';
        if (preparation.isSplitTurn && preparation.turnPrefixRequest) {
            pluginLog('history_memory', `generating LLM turn prefix summary for split turn`);
            const turnPrefixPromptText = `<turn-prefix>\n[User]: ${preparation.turnPrefixRequest}\n</turn-prefix>\n\n${TURN_PREFIX_SUMMARIZATION_PROMPT}`;
            const turnPrefixMessages: { role: 'system' | 'user'; content: string }[] = [
                { role: 'system', content: SUMMARIZATION_SYSTEM_PROMPT },
                { role: 'user', content: turnPrefixPromptText }
            ];
            const turnPrefixStream = ollama.chatStream(model, turnPrefixMessages, false);
            for await (const chunk of turnPrefixStream) {
                 if (chunk.content) {
                     fullTurnPrefixSummary += chunk.content;
                 }
            }
        }

        const trimmedHistorySummary = fullHistorySummary.trim();
        const trimmedTurnPrefixSummary = fullTurnPrefixSummary.trim();

        if (trimmedHistorySummary || trimmedTurnPrefixSummary) {
            let finalSummary = trimmedHistorySummary;
            if (trimmedTurnPrefixSummary) {
                finalSummary = `${trimmedHistorySummary}\n\n---\n\n**Turn Context (split turn):**\n\n${trimmedTurnPrefixSummary}`;
            }

            // Log compaction to session graph
            try {
                const runtime = getRuntime();
                
                // Determine the first kept entry ID from the branch
                const branch = runtime.sessionManager.getBranch();
                const messageEntries = branch.filter(e => e.type === 'message');
                // The first kept entry index conceptually maps to the filtered message entries
                let firstKeptEntryId = "root";
                if (preparation.firstKeptEntryIndex < messageEntries.length) {
                    firstKeptEntryId = messageEntries[preparation.firstKeptEntryIndex].id;
                }

                const leafId = runtime.sessionManager.getLeafId() || "root";
                runtime.sessionManager.appendCompaction(finalSummary, firstKeptEntryId, totalTokens);
                pluginLog('history_memory', `recomputed LLM summary, remaining turns mapped.`);
            } catch (err) {
                pluginLog('history_memory', `Failed to append compaction to session graph: ${err}`);
            }
        }
    } catch (err) {
        pluginLog('history_memory', `failed to generate summary: ${err}`);
    }
}