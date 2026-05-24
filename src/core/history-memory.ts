import { pluginLog } from './plugins.js';
import { OllamaService } from './ollama.service.js';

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
    const effectiveTokenLimit = Math.max(1, Math.floor(maxContextTokens * Math.max(0, 1 - outputBufferPercent)));
    const triggerThreshold = Math.max(1, Math.floor(effectiveTokenLimit * summaryTriggerPercent));
    const totalTokens = globalHistoryStore.items.reduce((sum, item) => {
        return sum + estimateTokens(item.request) + estimateTokens(item.response);
    }, 0);

    if (totalTokens < triggerThreshold || globalHistoryStore.items.length === 0) {
        return;
    }

    const summaryBudget = Math.max(MIN_SUMMARY_CHARACTERS, Math.floor(maxContextTokens * summaryPercent * TOKEN_DIVISOR));
    const keepTokensBudget = Math.max(0, triggerThreshold - Math.floor(summaryBudget / TOKEN_DIVISOR));
    
    let accumulatedTokens = 0;
    let cutIndex = globalHistoryStore.items.length;
    for (let i = globalHistoryStore.items.length - 1; i >= 0; i--) {
        const itemTokens = estimateTokens(globalHistoryStore.items[i].request) + estimateTokens(globalHistoryStore.items[i].response);
        if (accumulatedTokens + itemTokens > keepTokensBudget) {
            break;
        }
        accumulatedTokens += itemTokens;
        cutIndex = i;
    }

    if (cutIndex === 0) {
        return;
    }

    const itemsToSummarize = globalHistoryStore.items.slice(0, cutIndex);
    let conversationText = '';
    itemsToSummarize.forEach((item, index) => {
        conversationText += `Turn ${index + 1}:\nUser: ${item.request}\nAssistant: ${item.response}\n\n`;
    });

    let promptText = `<conversation>\n${conversationText}</conversation>\n\n`;
    if (globalHistoryStore.summary && globalHistoryStore.summary !== SUMMARY_EMPTY) {
        promptText += `<previous-summary>\n${globalHistoryStore.summary}\n</previous-summary>\n\n`;
        promptText += UPDATE_SUMMARIZATION_PROMPT;
    } else {
        promptText += SUMMARIZATION_PROMPT;
    }

    pluginLog('history_memory', `generating LLM summary for ${itemsToSummarize.length} old turns`);

    try {
        const ollama = new OllamaService(endpoint);
        const stream = ollama.chatStream(model, [{ role: 'user', content: promptText }], false);
        
        let fullResponse = '';
        for await (const chunk of stream) {
             if (chunk.content) {
                 fullResponse += chunk.content;
             }
        }

        if (fullResponse.trim()) {
            globalHistoryStore.summary = fullResponse.trim();
            globalHistoryStore.items = globalHistoryStore.items.slice(cutIndex);
            pluginLog('history_memory', `recomputed LLM summary, remaining turns: ${globalHistoryStore.items.length}`);
        }
    } catch (err) {
        pluginLog('history_memory', `failed to generate summary: ${err}`);
    }
}