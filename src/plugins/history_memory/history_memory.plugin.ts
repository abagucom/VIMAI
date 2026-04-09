import { SidebarPlugin, SidebarCommand, SidebarCommandType } from '../../core/plugins.js';
import { Config } from '../../core/config.js';
import { Rect } from '../../core/layout.js';

interface HistoryItem {
    request: string;
    response: string;
}

export class HistoryMemoryPlugin implements SidebarPlugin {
    id = 'history_memory';
    label = 'history';
    private summary: string | null = null;
    private items: HistoryItem[] = [];
    private scroll: number = 0;

    constructor() {}

    commandLabel() { return 'history'; }

    renderLines(innerWidth: number): string[] {
        const lines: string[] = [];
        lines.push('{blue-fg}Conversation Summary Memory{/blue-fg}');
        lines.push('');
        
        if (this.summary) {
            lines.push(`Summary: ${this.summary}`);
        } else {
            lines.push('{gray-fg}No summary yet{/gray-fg}');
        }
        
        lines.push('');
        lines.push('--- Recent History ---');
        
        if (this.items.length === 0) {
            lines.push('History is empty');
        } else {
            this.items.forEach(item => {
                lines.push(`Q: ${item.request.substring(0, innerWidth - 4)}`);
                lines.push(`A: ${item.response.substring(0, innerWidth - 4)}`);
                lines.push('');
            });
        }

        return lines;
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
        if (state) {
            this.summary = state.summary || null;
            this.items = state.items || [];
        }
    }

    persistState(): any {
        return { summary: this.summary, items: this.items };
    }

    updateHistory(request: string, response: string) {
        this.items.push({ request, response });
    }

    updateSummary(summary: string) {
        this.summary = summary;
    }
}
