import fs from 'fs-extra';
import path from 'path';
import { Config } from '../../core/config.js';
import { Rect } from '../../core/layout.js';
import { SidebarCommand, SidebarCommandType, SidebarPlugin, getSidebarWorkerStats } from '../../core/plugins.js';

const OUTPUT_PLUGIN_ID = 'output';
const OUTPUT_LOG_LIMIT = 20;

export class OutputPlugin implements SidebarPlugin {
    id = OUTPUT_PLUGIN_ID;
    label = OUTPUT_PLUGIN_ID;
    private viewIds: string[] = [];
    private selected = 0;
    private scrollOffset = 0;
    private defaultTarget: string;

    constructor(defaultTarget: string = '') {
        this.defaultTarget = defaultTarget;
    }

    commandLabel(): string {
        return 'output logs';
    }

    selectedIndex(): number {
        return this.selected;
    }

    scroll(): number {
        return this.scrollOffset;
    }

    setScroll(value: number): void {
        this.scrollOffset = Math.max(0, value);
    }

    viewCount(): number {
        return this.viewIds.length;
    }

    getSelectedId(): string | null {
        return this.viewIds[this.selected] ?? null;
    }

    setSelectedById(id: string): void {
        const index = this.viewIds.indexOf(id);
        if (index !== -1) {
            this.selected = index;
        }
    }

    onViewOrderChanged(viewIds: string[]): void {
        const currentSelection = this.getSelectedId() || this.defaultTarget;
        this.viewIds = viewIds.filter(viewId => viewId !== this.id);
        if (currentSelection) {
            this.setSelectedById(currentSelection);
        }
        if (this.selected >= this.viewIds.length) {
            this.selected = 0;
        }
    }

    renderLines(_innerWidth: number): string[] {
        const lines = this.listLines();
        const selectedId = this.getSelectedId();
        if (!selectedId) {
            return lines;
        }

        lines.push('');
        lines.push(...this.selectedLogLines());
        lines.push(...this.selectedSummaryLines());
        return lines;
    }

    listLines(): string[] {
        const lines = ['Output', 'Select plugin:'];
        for (let index = 0; index < this.viewIds.length; index += 1) {
            const marker = index === this.selected ? '>' : ' ';
            lines.push(`${marker} ${this.viewIds[index]}`);
        }
        return lines;
    }

    handleKey(ch: string, key: any, _config: Config): SidebarCommand[] {
        const keyName = key?.name || ch;
        if (keyName === 'up' || ch === 'k') {
            this.selected = Math.max(0, this.selected - 1);
            return [];
        }
        if (keyName === 'down' || ch === 'j') {
            this.selected = Math.min(Math.max(0, this.viewIds.length - 1), this.selected + 1);
            return [];
        }
        if ((keyName === 'enter' || keyName === 'right') && this.getSelectedId()) {
            return [{ type: SidebarCommandType.ActivateView, payload: this.getSelectedId() }];
        }
        return [];
    }

    handleClick(_area: Rect, _col: number, row: number): SidebarCommand[] {
        const index = row - 2;
        if (index < 0 || index >= this.viewIds.length) {
            return [];
        }

        this.selected = index;
        const selectedId = this.getSelectedId();
        return selectedId
            ? [
                { type: SidebarCommandType.ClearError },
                { type: SidebarCommandType.SetStatus, payload: `selected: ${selectedId}` },
                { type: SidebarCommandType.ActivateView, payload: selectedId },
            ]
            : [];
    }

    restoreState(_cwd: string, state: any): void {
        if (Array.isArray(state)) {
            this.viewIds = state.filter((value): value is string => typeof value === 'string');
            this.selected = 0;
        }
    }

    persistState(): any {
        return [...this.viewIds];
    }

    selectedSummaryLines(): string[] {
        const selectedId = this.getSelectedId();
        if (!selectedId) {
            return ['Runtime: unavailable'];
        }

        return [`Selected: ${selectedId}`, ...this.runtimeLinesFor(selectedId)];
    }

    selectedLogLines(limit: number = OUTPUT_LOG_LIMIT): string[] {
        const selectedId = this.getSelectedId();
        if (!selectedId) {
            return ['Logs unavailable'];
        }

        const logLines = this.readLogsFor(selectedId);
        return [
            `Logs for: ${selectedId}`,
            ...logLines.slice(Math.max(0, logLines.length - limit)),
        ];
    }

    private readLogsFor(id: string): string[] {
        const logPath = path.join(process.cwd(), 'temp', `${id}.log`);
        if (!fs.existsSync(logPath)) {
            return [];
        }

        return fs.readFileSync(logPath, 'utf-8').split('\n').filter(Boolean);
    }

    private runtimeLinesFor(id: string): string[] {
        const stats = getSidebarWorkerStats(id);
        if (!stats) {
            return ['Runtime: unavailable'];
        }

        const averageRequestTimeMs = stats.requestsHandled === 0
            ? 0
            : Math.round(stats.totalBusyTimeMs / stats.requestsHandled);

        return [
            'Runtime: built-in runtime',
            `Worker: ${stats.label}`,
            `State: ${stats.busy ? 'busy' : 'idle'}`,
            `Queue depth: ${stats.queueDepth} (peak ${stats.peakQueueDepth})`,
            `Requests handled: ${stats.requestsHandled}`,
            `Last op: ${stats.lastRequest} (${stats.lastRequestTimeMs} ms)`,
            `Avg op: ${averageRequestTimeMs} ms`,
            `Max op: ${stats.maxRequestTimeMs} ms`,
            `Busy total: ${stats.totalBusyTimeMs} ms`,
        ];
    }
}