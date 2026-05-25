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
    
    // Pi's findCutPoint
    let accumulatedTokens = 0;
    let cutIndex = 0; // Default: keep from the beginning
    
    // Walk backwards from newest, accumulating estimated message sizes
    for (let i = globalHistoryStore.items.length - 1; i >= 0; i--) {
        const itemTokens = estimateTokens(globalHistoryStore.items[i].request) + estimateTokens(globalHistoryStore.items[i].response);
        
        // Check if we've exceeded the budget
        if (accumulatedTokens + itemTokens > keepRecentTokens) {
            cutIndex = i + 1;
            break;
        }
        accumulatedTokens += itemTokens;
    }

    if (cutIndex === 0) {
        return;
    }

    // Messages to summarize
    const itemsToSummarize = globalHistoryStore.items.slice(0, cutIndex);
    
    // Pi's serializeConversation formatting
    let conversationText = '';
    for (const item of itemsToSummarize) {
        if (item.request) {
            conversationText += `[User]: ${item.request}\n\n`;
        }
        if (item.response) {
            conversationText += `[Assistant]: ${item.response}\n\n`;
        }
    }
    conversationText = conversationText.trim();

    // Pi's prompt building
    let promptText = `<conversation>\n${conversationText}\n</conversation>\n\n`;
    if (globalHistoryStore.summary && globalHistoryStore.summary !== SUMMARY_EMPTY) {
        promptText += `<previous-summary>\n${globalHistoryStore.summary}\n</previous-summary>\n\n`;
        promptText += UPDATE_SUMMARIZATION_PROMPT;
    } else {
        promptText += SUMMARIZATION_PROMPT;
    }

    pluginLog('history_memory', `generating LLM summary for ${itemsToSummarize.length} old turns`);

    try {
        const ollama = new OllamaService(endpoint);
        
        // Pi sends SUMMARIZATION_SYSTEM_PROMPT as a system message
        const messages: { role: 'system' | 'user'; content: string }[] = [
            { role: 'system', content: SUMMARIZATION_SYSTEM_PROMPT },
            { role: 'user', content: promptText }
        ];
        
        const stream = ollama.chatStream(model, messages, false);
        
        let fullResponse = '';
        for await (const chunk of stream) {
             if (chunk.content) {
                 fullResponse += chunk.content;
             }
        }

        if (fullResponse.trim()) {
            globalHistoryStore.summary = fullResponse.trim();
            // Retain unsummarized history
            globalHistoryStore.items = globalHistoryStore.items.slice(cutIndex);
            
            // Log compaction to session graph
            try {
                const runtime = getRuntime();
                const leafId = runtime.sessionManager.getLeafId() || "root";
                runtime.sessionManager.appendCompaction(globalHistoryStore.summary, leafId, accumulatedTokens);
            } catch (err) {
                pluginLog('history_memory', `Failed to append compaction to session graph: ${err}`);
            }
            
            pluginLog('history_memory', `recomputed LLM summary, remaining turns: ${globalHistoryStore.items.length}`);
        }
    } catch (err) {
        pluginLog('history_memory', `failed to generate summary: ${err}`);
    }
}