import { pluginLog, SidebarPlugin, SidebarCommand, SidebarCommandType } from '../../core/plugins.js';
import { Config } from '../../core/config.js';
import { Rect } from '../../core/layout.js';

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
const MAX_RESPONSE_PREVIEW_LINES = 5;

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

export function recomputeHistorySummary(
    maxContextTokens: number,
    summaryTriggerPercent: number,
    outputBufferPercent: number,
    summaryPercent: number,
): void {
    const effectiveTokenLimit = Math.max(1, Math.floor(maxContextTokens * Math.max(0, 1 - outputBufferPercent)));
    const triggerThreshold = Math.max(1, Math.floor(effectiveTokenLimit * summaryTriggerPercent));
    const totalTokens = globalHistoryStore.items.reduce((sum, item) => {
        return sum + estimateTokens(item.request) + estimateTokens(item.response);
    }, 0);

    if (totalTokens < triggerThreshold || globalHistoryStore.items.length === 0) {
        return;
    }

    const summaryBudget = Math.max(MIN_SUMMARY_CHARACTERS, Math.floor(maxContextTokens * summaryPercent * TOKEN_DIVISOR));
    const summaryLines = globalHistoryStore.items.map((item, index) => {
        const request = item.request.replace(/\s+/g, ' ').trim();
        const response = item.response.replace(/\s+/g, ' ').trim();
        return `Turn ${index + 1}: User=${request} Assistant=${response}`;
    });
    const summary = summaryLines.join('\n');
    globalHistoryStore.summary = summary.length > summaryBudget
        ? `${summary.slice(0, Math.max(0, summaryBudget - 3)).trimEnd()}...`
        : summary;
    pluginLog('history_memory', `recomputed summary from ${globalHistoryStore.items.length} turns`);
}

export class HistoryMemoryPlugin implements SidebarPlugin {
    id = 'history_memory';
    label = 'history';
    private scroll: number = 0;

    constructor() { }

    commandLabel() { return 'history'; }

    renderLines(innerWidth: number): string[] {
        const snapshot = getHistorySnapshot();
        const lines: string[] = [];
        lines.push('{blue-fg}Conversation Summary Memory{/blue-fg}');
        lines.push('');

        if (snapshot.summary) {
            lines.push(`Summary: ${snapshot.summary}`);
        } else {
            lines.push('{gray-fg}No summary yet{/gray-fg}');
        }

        lines.push('');
        lines.push('--- Recent History ---');

        if (snapshot.items.length === 0) {
            lines.push('History is empty');
        } else {
            snapshot.items.forEach(item => {
                lines.push(`Q: ${item.request.substring(0, innerWidth - 4)}`);
                lines.push(`A: ${item.response.substring(0, innerWidth - 4)}`);
                lines.push('');
            });
        }

        return lines.slice(this.scroll);
    }

    handleKey(ch: string, key: any, config: Config): SidebarCommand[] {
        if (key.name === 'up') {
            this.scroll = Math.max(0, this.scroll - 1);
        } else if (key.name === 'down') {
            this.scroll++;
        }
        return [];
    }

    handleClick(area: Rect, col: number, row: number): SidebarCommand[] {
        return [];
    }

    restoreState(cwd: string, state: any): void {
        restoreHistorySnapshot(state);
    }

    persistState(): any {
        return getHistorySnapshot();
    }

    updateHistory(request: string, response: string) {
        updateHistoryMemory(request, response);
    }

    updateSummary(summary: string) {
        updateHistorySummary(summary);
    }
}
