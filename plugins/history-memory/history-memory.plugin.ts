import { BuiltinPluginContext, SidebarCommand, SidebarPlugin } from '../../src/core/plugins/plugin-mgr/loader/plugins.js';
import { Config } from '../../src/app/core/entry/config.js';
import { Rect } from '../../src/core/system/ui-infra/layout/layout.js';
import {
    getHistorySnapshot,
    executeCompaction,
    restoreHistorySnapshot,
    updateHistoryMemory,
    updateHistorySummary,
} from '../../src/core/session/history-memory/history-memory.js';

export {
    clearHistoryStoreForTest,
    estimateTokens,
    getHistorySnapshot,
    executeCompaction,
    restoreHistorySnapshot,
    updateHistoryMemory,
    updateHistorySummary,
} from '../../src/core/session/history-memory/history-memory.js';

export const pluginId = 'history_memory';
export const pluginOrder = 50;

export function createBuiltinPlugin(_context: BuiltinPluginContext): HistoryMemoryPlugin {
    return new HistoryMemoryPlugin();
}

export class HistoryMemoryPlugin implements SidebarPlugin {
    id = pluginId;
    label = 'history';
    private scrollOffset: number = 0;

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

        return lines.slice(this.scrollOffset);
    }

    handleKey(_ch: string, key: any, _config: Config): SidebarCommand[] {
        if (key.name === 'up') {
            this.scrollOffset = Math.max(0, this.scrollOffset - 1);
        } else if (key.name === 'down') {
            this.scrollOffset += 1;
        }
        return [];
    }

    handleClick(_area: Rect, _col: number, _row: number): SidebarCommand[] {
        return [];
    }

    restoreState(_cwd: string, state: any): void {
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

    async executeCompaction(compactionEnabled: boolean, reserveTokens: number, keepRecentTokens: number, maxContextTokens: number, endpoint: string, model: string, force: boolean = false) {
        await executeCompaction(compactionEnabled, reserveTokens, keepRecentTokens, maxContextTokens, endpoint, model, force);
    }
}
