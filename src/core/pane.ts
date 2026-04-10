import { EventEmitter } from 'events';
import { LayoutManager, LayoutNode, SplitDirection } from './layout.js';

export type PaneId = number;

export const NAV_PANE_ID = 1;
export const SIDEBAR_PANE_ID = 2;
export const PRIMARY_PANE_ID = 3;
export const SECONDARY_PANE_ID = 4;
export const OUTPUT_PANE_ID = 5;
export const BUFFER_LOG_PANE_ID = 6;
export const DEFAULT_NEXT_PANE_ID = 7;
export const DEFAULT_SECONDARY_SPLIT_RATIO = 2 / 3;
export const DEFAULT_OUTPUT_SPLIT_RATIO = 0.25;
export const PANE_WIDTH_RESIZE_STEP = 0.05;
export const PANE_HEIGHT_RESIZE_STEP = 0.05;

export interface PaneStartupCommands {
    primary: string;
    secondary: string;
}

export enum PaneType {
    Terminal = 'Terminal',
    Editor = 'Editor',
}

export class Pane extends EventEmitter {
    public id: PaneId;
    public type: PaneType;
    public lastCommand: string = '';
    public buffer: string[] = [];

    constructor(id: PaneId, type: PaneType = PaneType.Terminal) {
        super();
        this.id = id;
        this.type = type;
    }

    addData(data: string) {
        this.buffer.push(data);
        if (this.buffer.length > 1000) this.buffer.shift();
        this.emit('data', data);
    }

    clear() {
        this.buffer = [];
    }

    setBuffer(entries: string[]) {
        this.buffer = entries.slice(-1000);
    }
}

export class PaneManager {
    private panes: Map<PaneId, Pane> = new Map();
    private activePaneId: PaneId = PRIMARY_PANE_ID;
    private nextPaneId: PaneId = DEFAULT_NEXT_PANE_ID;
    private layout: LayoutNode = this.defaultLayout();

    createPane(type: PaneType = PaneType.Terminal, id: PaneId = this.allocatePaneId()): Pane {
        const pane = new Pane(id, type);
        this.panes.set(id, pane);

        if (this.panes.size === 1 || !this.panes.has(this.activePaneId)) {
            this.activePaneId = id;
            this.layout = { type: 'TabGroup', active: 0, panes: [id] };
        }

        this.nextPaneId = Math.max(this.nextPaneId, id + 1);
        return pane;
    }

    getActivePane(): Pane | undefined {
        return this.panes.get(this.activePaneId);
    }

    getActivePaneId(): PaneId {
        return this.activePaneId;
    }

    getPane(id: PaneId): Pane | undefined {
        return this.panes.get(id);
    }

    setActivePane(id: PaneId) {
        if (this.panes.has(id)) {
            this.activePaneId = id;
            this.layout = LayoutManager.activateTab(this.layout, id) ?? this.layout;
        }
    }

    getAllPanes(): Pane[] {
        return Array.from(this.panes.values());
    }

    getLayout(): LayoutNode {
        return this.layout;
    }

    getNextPaneId(): PaneId {
        return this.nextPaneId;
    }

    getPaneCommandState(): Record<number, string> {
        return this.getAllPanes().reduce<Record<number, string>>((state, pane) => {
            state[pane.id] = pane.lastCommand;
            return state;
        }, {});
    }

    restore(
        state: { layout: LayoutNode | null; focused: PaneId; nextPaneId: PaneId; paneCommands: Record<number, string> },
        startupCommands: PaneStartupCommands
    ): Pane[] {
        const nextLayout = this.resolveInitialLayout(state.layout, startupCommands);
        const ids: number[] = [];
        LayoutManager.collectLeafIds(nextLayout, ids);
        const uniqueIds = Array.from(new Set(ids));

        this.panes.clear();
        for (const id of uniqueIds) {
            const pane = this.createPane(PaneType.Terminal, id);
            pane.lastCommand = state.paneCommands[id] ?? this.defaultCommandForPane(id, startupCommands);
        }

        this.layout = LayoutManager.activateTab(nextLayout, state.focused) ?? nextLayout;
        this.activePaneId = this.panes.has(state.focused) ? state.focused : uniqueIds[0] ?? PRIMARY_PANE_ID;
        this.nextPaneId = Math.max(state.nextPaneId, ...uniqueIds.map(id => id + 1), DEFAULT_NEXT_PANE_ID);
        this.layout = LayoutManager.activateTab(this.layout, this.activePaneId) ?? this.layout;
        return this.getAllPanes();
    }

    reset(startupCommands: PaneStartupCommands): Pane[] {
        return this.restore(
            { layout: null, focused: PRIMARY_PANE_ID, nextPaneId: DEFAULT_NEXT_PANE_ID, paneCommands: {} },
            startupCommands,
        );
    }

    splitFocused(direction: SplitDirection): Pane | null {
        if (!this.panes.has(this.activePaneId)) {
            return null;
        }

        const id = this.allocatePaneId();
        const nextLayout = LayoutManager.splitLeaf(this.layout, this.activePaneId, id, direction);
        if (!nextLayout) {
            return null;
        }

        this.layout = nextLayout;
        const pane = this.createPane(PaneType.Terminal, id);
        this.setActivePane(id);
        return pane;
    }

    addTabFocused(): Pane | null {
        if (!this.panes.has(this.activePaneId)) {
            return null;
        }

        const id = this.allocatePaneId();
        const nextLayout = LayoutManager.addTab(this.layout, this.activePaneId, id);
        if (!nextLayout) {
            return null;
        }

        this.layout = nextLayout;
        const pane = this.createPane(PaneType.Terminal, id);
        this.setActivePane(id);
        return pane;
    }

    closeFocusedPane(): Pane | null {
        return this.closePaneById(this.activePaneId);
    }

    closePaneById(target: PaneId): Pane | null {
        const ids: number[] = [];
        LayoutManager.collectLeafIds(this.layout, ids);
        if (ids.length <= 1 || !this.panes.has(target)) {
            return null;
        }

        let nextFocus: PaneId | undefined;
        if (this.activePaneId === target) {
            const tabGroup = LayoutManager.getTabGroup(this.layout, target);
            if (tabGroup) {
                const position = tabGroup.indexOf(target);
                if (tabGroup.length > 1) {
                    nextFocus = position > 0 ? tabGroup[position - 1] : tabGroup[position + 1];
                }
            }
        }

        const nextLayout = LayoutManager.removeLeaf(this.layout, target);
        if (!nextLayout || nextLayout === 'empty') {
            return null;
        }

        this.layout = nextLayout;
        const pane = this.panes.get(target)!;
        this.panes.delete(target);

        if (this.activePaneId === target) {
            const remaining: number[] = [];
            LayoutManager.collectLeafIds(this.layout, remaining);
            this.activePaneId = nextFocus ?? remaining[0] ?? PRIMARY_PANE_ID;
        }

        this.layout = LayoutManager.activateTab(this.layout, this.activePaneId) ?? this.layout;
        return pane;
    }

    cycleFocus(): PaneId | null {
        const ids: number[] = [];
        LayoutManager.collectLeafIds(this.layout, ids);
        if (ids.length === 0) {
            return null;
        }

        const currentIndex = Math.max(0, ids.indexOf(this.activePaneId));
        const nextId = ids[(currentIndex + 1) % ids.length];
        this.setActivePane(nextId);
        return nextId;
    }

    cycleFocusPrevious(): PaneId | null {
        const ids: number[] = [];
        LayoutManager.collectLeafIds(this.layout, ids);
        if (ids.length === 0) {
            return null;
        }

        const currentIndex = Math.max(0, ids.indexOf(this.activePaneId));
        const nextId = ids[(currentIndex + ids.length - 1) % ids.length];
        this.setActivePane(nextId);
        return nextId;
    }

    resizeFocusedWidth(step: number): boolean {
        const nextLayout = LayoutManager.resizeFocusedWidthInLayout(this.layout, this.activePaneId, step);
        if (!nextLayout) {
            return false;
        }

        this.layout = nextLayout;
        return true;
    }

    resizeFocusedHeight(step: number): boolean {
        const nextLayout = LayoutManager.resizeFocusedHeightInLayout(this.layout, this.activePaneId, step);
        if (!nextLayout) {
            return false;
        }

        this.layout = nextLayout;
        return true;
    }

    private allocatePaneId(): PaneId {
        const paneId = this.nextPaneId;
        this.nextPaneId += 1;
        return paneId;
    }

    private resolveInitialLayout(layout: LayoutNode | null, startupCommands: PaneStartupCommands): LayoutNode {
        if (layout && this.isLayoutNode(layout)) {
            const ids: number[] = [];
            LayoutManager.collectLeafIds(layout, ids);
            if (ids.length > 0 && !this.shouldResetToDefaultLayout(ids)) {
                return layout;
            }
        }

        return this.defaultLayout();
    }

    private defaultCommandForPane(id: PaneId, startupCommands: PaneStartupCommands): string {
        switch (id) {
            case PRIMARY_PANE_ID:
                return startupCommands.primary;
            case SECONDARY_PANE_ID:
                return startupCommands.secondary;
            default:
                return '';
        }
    }

    private defaultLayout(): LayoutNode {
        return {
            type: 'Split',
            direction: SplitDirection.Horizontal,
            ratio: DEFAULT_SECONDARY_SPLIT_RATIO,
            first: {
                type: 'Split',
                direction: SplitDirection.Vertical,
                ratio: DEFAULT_SECONDARY_SPLIT_RATIO,
                first: { type: 'TabGroup', active: 0, panes: [PRIMARY_PANE_ID] },
                second: { type: 'TabGroup', active: 0, panes: [SECONDARY_PANE_ID] },
            },
            second: {
                type: 'Split',
                direction: SplitDirection.Vertical,
                ratio: DEFAULT_OUTPUT_SPLIT_RATIO,
                first: { type: 'TabGroup', active: 0, panes: [OUTPUT_PANE_ID] },
                second: { type: 'TabGroup', active: 0, panes: [BUFFER_LOG_PANE_ID] },
            },
        };
    }

    private shouldResetToDefaultLayout(ids: number[]): boolean {
        const idSet = new Set(ids);
        const requiredPaneIds = [PRIMARY_PANE_ID, SECONDARY_PANE_ID, OUTPUT_PANE_ID, BUFFER_LOG_PANE_ID];

        return idSet.has(NAV_PANE_ID)
            || idSet.has(SIDEBAR_PANE_ID)
            || requiredPaneIds.some(paneId => !idSet.has(paneId));
    }

    private isLayoutNode(value: unknown): value is LayoutNode {
        if (!value || typeof value !== 'object') {
            return false;
        }

        const candidate = value as LayoutNode;
        if (candidate.type === 'TabGroup') {
            return Array.isArray(candidate.panes) && typeof candidate.active === 'number';
        }

        return candidate.type === 'Split'
            && (candidate.direction === SplitDirection.Horizontal || candidate.direction === SplitDirection.Vertical)
            && typeof candidate.ratio === 'number'
            && this.isLayoutNode(candidate.first)
            && this.isLayoutNode(candidate.second);
    }
}
