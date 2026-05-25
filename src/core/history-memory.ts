import { pluginLog } from './plugins.js';
import { OllamaService } from './ollama.service.js';
import { AgentSessionRuntime } from './agent-session-runtime.js';
import { SessionMessageEntry, CompactionEntry } from './session-manager.js';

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

let globalHistoryStore: HistoryStore = createEmptyStore();
let globalRuntime: AgentSessionRuntime | null = null;

export function getRuntime(): AgentSessionRuntime {
    if (!globalRuntime) {
        globalRuntime = AgentSessionRuntime.create(process.cwd());
    }
    return globalRuntime;
}

export function estimateTokens(text: string): number {
    return Math.ceil(text.length / TOKEN_DIVISOR);
}

export function clearHistoryStoreForTest(): void {
    globalHistoryStore = createEmptyStore();
}

export function getHistorySnapshot(): HistoryStore {
    return {
        summary: globalHistoryStore.summary,
        items: globalHistoryStore.items.map(cloneItem),
    };
}

export function restoreHistorySnapshot(state: Partial<HistoryStore> | null | undefined): void {
    globalHistoryStore = {
        summary: typeof state?.summary === 'string' && state.summary.trim() ? state.summary : SUMMARY_EMPTY,
        items: Array.isArray(state?.items)
            ? state.items
                .filter(item => typeof item?.request === 'string' && typeof item?.response === 'string')
                .map(item => ({ request: item.request, response: item.response }))
            : [],
    };
}

export function updateHistoryMemory(request: string, response: string): void {
    globalHistoryStore.items.push({ request, response });
    
    // Also persist to advanced session graph
    try {
        const runtime = getRuntime();
        runtime.sessionManager.appendMessage({ request, response });
    } catch (err) {
        pluginLog('history_memory', `Failed to append message to session graph: ${err}`);
    }
    
    pluginLog('history_memory', `saved turn ${globalHistoryStore.items.length} to memory`);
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
    globalHistoryStore.summary = summary.trim() || SUMMARY_EMPTY;
    if (globalHistoryStore.summary) {
        pluginLog('history_memory', 'updated conversation summary');
    }
}

export async function recomputeHistorySummary(
    maxContextTokens: number,
    summaryTriggerPercent: number,
    outputBufferPercent: number,
    summaryPercent: number,
    endpoint: string,
    model: string,
): Promise<void> {
    // Map VIMAI percentages to Pi CompactionSettings concepts
    const reserveTokens = Math.floor(maxContextTokens * outputBufferPercent);
    const effectiveTokenLimit = Math.max(1, maxContextTokens - reserveTokens);
    
    // threshold to trigger compaction
    const triggerThreshold = Math.max(1, Math.floor(effectiveTokenLimit * summaryTriggerPercent));
    
    let totalTokens = 0;
    for (const item of globalHistoryStore.items) {
        totalTokens += estimateTokens(item.request) + estimateTokens(item.response);
    }
    
    // Pi's shouldCompact logic
    if (totalTokens < triggerThreshold || globalHistoryStore.items.length === 0) {
        return;
    }

    // Pi's keepRecentTokens logic
    const summaryBudget = Math.max(MIN_SUMMARY_CHARACTERS, Math.floor(maxContextTokens * summaryPercent * TOKEN_DIVISOR));
    const keepRecentTokens = Math.max(0, triggerThreshold - Math.floor(summaryBudget / TOKEN_DIVISOR));
    
    const preparation = prepareCompaction(globalHistoryStore.items, keepRecentTokens);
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
    if (globalHistoryStore.summary && globalHistoryStore.summary !== SUMMARY_EMPTY) {
        historyPromptText += `<previous-summary>\n${globalHistoryStore.summary}\n</previous-summary>\n\n`;
        historyPromptText += UPDATE_SUMMARIZATION_PROMPT;
    } else {
        historyPromptText += SUMMARIZATION_PROMPT;
    }

    pluginLog('history_memory', `generating LLM summary for ${preparation.itemsToSummarize.length} old turns`);

    try {
        const ollama = new OllamaService(endpoint);
        
        let fullHistorySummary = '';
        if (preparation.itemsToSummarize.length > 0 || globalHistoryStore.summary) {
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
            fullHistorySummary = globalHistoryStore.summary || '';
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
            if (trimmedTurnPrefixSummary) {
                globalHistoryStore.summary = `${trimmedHistorySummary}\n\n---\n\n**Turn Context (split turn):**\n\n${trimmedTurnPrefixSummary}`;
            } else {
                globalHistoryStore.summary = trimmedHistorySummary;
            }

            globalHistoryStore.items = globalHistoryStore.items.slice(preparation.firstKeptEntryIndex);

            // Log compaction to session graph
            try {
                const runtime = getRuntime();
                const leafId = runtime.sessionManager.getLeafId() || "root";
                runtime.sessionManager.appendCompaction(globalHistoryStore.summary, leafId, totalTokens);
            } catch (err) {
                pluginLog('history_memory', `Failed to append compaction to session graph: ${err}`);
            }
            
            pluginLog('history_memory', `recomputed LLM summary, remaining turns: ${globalHistoryStore.items.length}`);
        }
    } catch (err) {
        pluginLog('history_memory', `failed to generate summary: ${err}`);
    }
}