import fs from 'fs-extra';
import path from 'path';
import { Config } from '../../src/app/app-entry/config.js';
import { Rect } from '../../src/system-layout/layout.js';
import {
    BuiltinPluginContext,
    OutputPanePlugin,
    SidebarCommand,
    SidebarCommandType,
    getSidebarWorkerStats,
} from '../../src/plugins-tool-read/plugins.js';
import { InputDispatcher } from '../../src/app/events/input-dispatch.js';
import { BUFFER_LOG_PANE_ID } from '../../src/system-panes/pane.js';
import { CircularNavigation } from '../../src/utils/navigation.js';

const OUTPUT_PLUGIN_ID = 'output';
const DEFAULT_OUTPUT_LOG_LINE_LIMIT = 100;
const OUTPUT_NAVIGATION_ROW_OFFSET = 2;
const OUTPUT_TITLE = 'Output';
const OUTPUT_SELECT_PLUGIN_LABEL = 'Select plugin:';

export const pluginId = OUTPUT_PLUGIN_ID;
export const pluginOrder = 70;

export function createBuiltinPlugin(context: BuiltinPluginContext): OutputPlugin {
    return new OutputPlugin(context.outputDefault, context.config.output.logs_pane_line_count);
}

export class OutputPlugin implements OutputPanePlugin {
    id = pluginId;
    label = pluginId;
    private viewIds: string[] = [];
    private selected = 0;
    private scrollOffset = 0;
    private defaultTarget: string;
    private logLineLimit: number;

    constructor(defaultTarget: string = '', logLineLimit: number = DEFAULT_OUTPUT_LOG_LINE_LIMIT) {
        this.defaultTarget = defaultTarget;
        this.logLineLimit = Math.max(1, Math.floor(logLineLimit));
    }

    commandLabel(): string {
        return 'output logs';
    }

    selectedIndex(): number | null {
        return this.viewIds.length === 0 ? null : OUTPUT_NAVIGATION_ROW_OFFSET + this.selected;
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
        const lines = [OUTPUT_TITLE, OUTPUT_SELECT_PLUGIN_LABEL];
        lines.push(...this.navigationLines());
        return lines;
    }

    navigationLines(): string[] {
        return this.viewIds.map((viewId, index) => `${index === this.selected ? '>' : ' '} ${viewId}`);
    }

    handleKey(ch: string, key: any, _config: Config): SidebarCommand[] {
        this.applyNavigationKey(key, _config, this.viewIds.length);
        if (
            this.getSelectedId()
            && (
                InputDispatcher.matchesShortcutBindings(key, _config.shortcuts.output_open)
                || InputDispatcher.matchesShortcutBindings(key, _config.shortcuts.nav_open)
                || key.name === 'enter'
            )
        ) {
            return [{ type: SidebarCommandType.ActivateView, payload: this.getSelectedId()! }];
        }
        return [];
    }

    handlePaneKey(ch: string, key: any, config: Config, pageSize: number): SidebarCommand[] | null {
        const handledNavigation = this.applyNavigationKey(key, config, pageSize);
        if (handledNavigation) {
            return [];
        }

        if (
            this.getSelectedId()
            && (
                InputDispatcher.matchesShortcutBindings(key, config.shortcuts.output_open)
                || InputDispatcher.matchesShortcutBindings(key, config.shortcuts.nav_open)
                || InputDispatcher.matchesShortcutBindings(key, config.shortcuts.nav_right)
                || key.name === 'enter'
                || key.name === 'right'
                || ch === 'l'
            )
        ) {
            return [{ type: SidebarCommandType.FocusTarget, payload: BUFFER_LOG_PANE_ID }];
        }

        return null;
    }

    handlePaneClick(row: number): void {
        this.selectIndex(row);
    }

    handleClick(_area: Rect, _col: number, row: number): SidebarCommand[] {
        const index = row - OUTPUT_NAVIGATION_ROW_OFFSET;
        if (!this.selectIndex(index)) {
            return [];
        }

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

    selectedLogLines(limit: number = this.logLineLimit): string[] {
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

    detailLines(limit: number = this.logLineLimit): string[] {
        return [
            ...this.selectedSummaryLines(),
            '',
            ...this.selectedLogLines(limit),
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

    private applyNavigationKey(key: any, config: Config, pageSize: number): boolean {
        if (InputDispatcher.matchesShortcutBindings(key, config.shortcuts.nav_up)) {
            this.moveSelection(-1);
            return true;
        }

        if (InputDispatcher.matchesShortcutBindings(key, config.shortcuts.nav_down)) {
            this.moveSelection(1);
            return true;
        }

        if (InputDispatcher.matchesShortcutBindings(key, config.shortcuts.nav_page_up)) {
            this.moveSelection(-Math.max(1, pageSize));
            return true;
        }

        if (InputDispatcher.matchesShortcutBindings(key, config.shortcuts.nav_page_down)) {
            this.moveSelection(Math.max(1, pageSize));
            return true;
        }

        return false;
    }

    private moveSelection(delta: number): void {
        if (this.viewIds.length === 0) {
            this.selected = 0;
            this.setScroll(0);
            return;
        }

        this.selected = CircularNavigation.move(this.selected, delta, this.viewIds.length);
        this.setScroll(0);
    }

    private selectIndex(index: number): boolean {
        if (index < 0 || index >= this.viewIds.length) {
            return false;
        }

        this.selected = index;
        this.setScroll(0);
        return true;
    }
}