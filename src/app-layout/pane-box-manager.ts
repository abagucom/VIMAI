import blessed from 'blessed';
import { AppRenderer } from '../app/events/rendering.js';
import { LayoutManager, Rect, SplitDirection } from '../system-layout/layout.js';
import { Pane, PaneId, PaneManager, PRIMARY_PANE_ID } from '../system-panes/pane.js';
import { SidebarHost } from '../plugins-tool-read/plugins.js';
import {
    FocusTarget,
    MIN_CONTENT_HEIGHT,
    MIN_CONTENT_WIDTH,
    MIN_SIDEBAR_WIDTH,
    PaneBoxElement,
    PtySession,
    SIDEBAR_FOCUS_TARGET,
    SIDEBAR_NAV_FOCUS_TARGET,
    SIDEBAR_WIDTH_RATIO,
    buildFocusTargets,
    buildSidebarPanelLabel,
    resolveRelativeFocusTarget,
} from './navigation-utils.js';
import { buildPaneLabel, isElementFocusedWithin, toNumber } from './pane-layout.js';

export interface PaneBoxLayoutContext {
    screen: blessed.Widgets.Screen;
    paneManager: PaneManager;
    sidebarHost: SidebarHost;
    sidebarNav: blessed.Widgets.ListElement;
    sidebar: blessed.Widgets.ListElement;
    helpBox: blessed.Widgets.BoxElement;
    paneBoxes: Map<PaneId, PaneBoxElement>;
    panePtys: Map<PaneId, PtySession>;
    isHelpVisible: () => boolean;
    getSidebarWidthRatio: () => number;
    setSidebarWidthRatio: (ratio: number) => void;
    computeContentArea: () => Rect;
    startPaneSession: (pane: Pane) => void;
    disposePaneSession: (paneId: PaneId) => void;
    refreshSidebar: () => void;
}

export class PaneBoxManager {
    constructor(private ctx: PaneBoxLayoutContext) {}

    ensurePaneBox(pane: Pane): PaneBoxElement {
        const existing = this.ctx.paneBoxes.get(pane.id);
        if (existing) {
            this.updatePaneBox(existing, pane);
            return existing;
        }

        const box = AppRenderer.createPaneBox(this.ctx.screen, buildPaneLabel(pane));
        if ((box as any).term) {
            (box as any).term.refresh = () => {};
        }
        for (const entry of pane.buffer) {
            this.appendPaneOutput(box, entry);
        }

        box.on('click', () => {
            this.ctx.paneManager.setActivePane(pane.id);
            this.syncPaneLayout(true);
        });

        box.on('focus', () => {
            this.ctx.paneManager.setActivePane(pane.id);
            this.syncPaneLayout(false);
        });

        this.ctx.paneBoxes.set(pane.id, box);
        this.updatePaneBox(box, pane);
        return box;
    }

    updatePaneBox(box: PaneBoxElement, pane: Pane): void {
        const focused = this.ctx.screen.focused === box;
        const newLabel = buildPaneLabel(pane, focused);
        if ((box as any)._prevLabel !== newLabel) {
            (box as any)._prevLabel = newLabel;
            box.setLabel(newLabel);
        }
    }

    appendPaneOutput(box: PaneBoxElement, data: string): void {
        if (typeof box.write === 'function') {
            {
                box.write(data);
            }
            return;
        }

        box.log?.(data);
    }

    refreshPaneFocusStyles(): void {
        for (const [paneId, box] of this.ctx.paneBoxes.entries()) {
            const pane = this.ctx.paneManager.getPane(paneId);
            if (!pane) {
                continue;
            }

            this.updatePaneBox(box, pane);
        }
    }

    refreshSidebarFocusStyles(): void {
        const navFocused = this.ctx.screen.focused === this.ctx.sidebarNav;
        const navLabel = buildSidebarPanelLabel('ICONS', navFocused);
        if ((this.ctx.sidebarNav as any)._prevLabel !== navLabel) {
            (this.ctx.sidebarNav as any)._prevLabel = navLabel;
            this.ctx.sidebarNav.setLabel(navLabel);
            if ((this.ctx.sidebarNav as any)._label) {
                (this.ctx.sidebarNav as any)._label.wrap = false;
                (this.ctx.sidebarNav as any)._label.height = 1;
            }
            this.ctx.sidebarNav.style.label = { bold: true };
        }

        const sidebarFocused = this.ctx.screen.focused === this.ctx.sidebar;
        const activePlugin = this.ctx.sidebarHost.getActiveView();
        const sidebarLabel = activePlugin?.id === 'explorer' ? 'Nav' : (activePlugin?.label ?? 'Nav');
        const expectedLabel = buildSidebarPanelLabel(sidebarLabel, sidebarFocused);
        if ((this.ctx.sidebar as any)._prevLabel !== expectedLabel) {
            (this.ctx.sidebar as any)._prevLabel = expectedLabel;
            this.ctx.sidebar.setLabel(expectedLabel);
            this.ctx.sidebar.style.label = { bold: true };
        }
    }

    refreshFocusStyles(): void {
        this.refreshPaneFocusStyles();
        this.refreshSidebarFocusStyles();
    }

    syncPaneLayout(focusActivePane: boolean): void {
        const contentArea = this.ctx.computeContentArea();
        const rects: Array<[PaneId, Rect]> = [];
        LayoutManager.computeLayoutRects(this.ctx.paneManager.getLayout(), contentArea, rects);
        const visiblePaneIds = new Set(rects.map(([paneId]) => paneId));

        for (const pane of this.ctx.paneManager.getAllPanes()) {
            this.ensurePaneBox(pane);
        }

        for (const [paneId, rect] of rects) {
            const pane = this.ctx.paneManager.getPane(paneId);
            if (!pane) {
                continue;
            }

            const box = this.ensurePaneBox(pane);
            AppRenderer.applyRect(box, {
                x: rect.x,
                y: rect.y,
                width: Math.max(MIN_CONTENT_WIDTH, rect.width),
                height: Math.max(MIN_CONTENT_HEIGHT, rect.height),
            });
            box.show();
            this.updatePaneBox(box, pane);

            const pty = this.ctx.panePtys.get(paneId);
            if (pty?.resize) {
                pty.resize(
                    Math.max(1, toNumber(box.width, rect.width) - 2),
                    Math.max(1, toNumber(box.height, rect.height) - 2),
                );
            }
        }

        for (const [paneId, box] of this.ctx.paneBoxes.entries()) {
            if (!visiblePaneIds.has(paneId)) {
                box.hide();
            }
        }

        if (focusActivePane && !this.ctx.isHelpVisible()) {
            this.focusActivePaneBox();
        }

        this.refreshFocusStyles();

        if (this.ctx.isHelpVisible()) {
            this.ctx.helpBox.setFront();
        }

        this.ctx.screen.render();
    }

    focusActivePaneBox(): void {
        const box = this.ctx.paneBoxes.get(this.ctx.paneManager.getActivePaneId());
        if (box) {
            box.focus();
            box.setFront();
        }
    }

    focusNextPane(): void {
        this.focusRelativeTarget(1);
    }

    focusPreviousPane(): void {
        this.focusRelativeTarget(-1);
    }

    focusRelativeTarget(step: 1 | -1): void {
        const nextTarget = resolveRelativeFocusTarget(
            this.buildFocusTargetsList(),
            this.currentFocusTarget(),
            step,
        );
        if (nextTarget === null) {
            return;
        }

        this.focusTarget(nextTarget);
    }

    buildFocusTargetsList(): FocusTarget[] {
        const paneIds: PaneId[] = [];
        LayoutManager.collectLeafIds(this.ctx.paneManager.getLayout(), paneIds);
        return buildFocusTargets(paneIds);
    }

    currentFocusTarget(): FocusTarget {
        if (this.ctx.screen.focused === this.ctx.sidebarNav || isElementFocusedWithin(this.ctx.screen, this.ctx.sidebarNav)) {
            return SIDEBAR_NAV_FOCUS_TARGET;
        }

        if (this.ctx.screen.focused === this.ctx.sidebar || isElementFocusedWithin(this.ctx.screen, this.ctx.sidebar)) {
            return SIDEBAR_FOCUS_TARGET;
        }

        return this.ctx.paneManager.getActivePaneId();
    }

    focusTarget(target: FocusTarget): void {
        if (target === SIDEBAR_NAV_FOCUS_TARGET) {
            this.ctx.sidebarNav.focus();
            this.refreshFocusStyles();
            this.ctx.screen.render();
            return;
        }

        if (target === SIDEBAR_FOCUS_TARGET) {
            this.ctx.sidebar.focus();
            this.refreshFocusStyles();
            this.ctx.screen.render();
            return;
        }

        this.ctx.paneManager.setActivePane(target);
        this.syncPaneLayout(true);
    }

    isEditorFocused(): boolean {
        const activePaneId = this.ctx.paneManager.getActivePaneId();
        if (activePaneId !== PRIMARY_PANE_ID) {
            return false;
        }

        const editorBox = this.ctx.paneBoxes.get(PRIMARY_PANE_ID);
        if (!editorBox) {
            return false;
        }

        if (this.ctx.screen.focused === editorBox || isElementFocusedWithin(this.ctx.screen, editorBox)) {
            return true;
        }

        return this.ctx.screen.focused !== this.ctx.sidebar && this.ctx.screen.focused !== this.ctx.sidebarNav;
    }

    isEditorAtStartOfLine(): boolean {
        const editorBox = this.ctx.paneBoxes.get(PRIMARY_PANE_ID);
        if (!editorBox) {
            return true;
        }

        const term = (editorBox as any).term;
        if (term && typeof term.x === 'number') {
            return term.x === 0;
        }

        if (typeof (editorBox as any).cursorX === 'number') {
            return (editorBox as any).cursorX === 0;
        }

        return true;
    }

    splitFocusedPane(direction: SplitDirection): void {
        const pane = this.ctx.paneManager.splitFocused(direction);
        if (!pane) return;
        this.ctx.startPaneSession(pane);
        this.syncPaneLayout(true);
    }

    addTabToFocusedPane(): void {
        const pane = this.ctx.paneManager.addTabFocused();
        if (!pane) return;
        this.ctx.startPaneSession(pane);
        this.syncPaneLayout(true);
    }

    closeFocusedPane(): void {
        const pane = this.ctx.paneManager.closeFocusedPane();
        if (!pane) return;
        this.ctx.disposePaneSession(pane.id);
        this.syncPaneLayout(true);
    }

    resizeFocusedPaneWidth(step: number, forcePane = false): void {
        if (!forcePane && (isElementFocusedWithin(this.ctx.screen, this.ctx.sidebar) || isElementFocusedWithin(this.ctx.screen, this.ctx.sidebarNav))) {
            this.resizeSidebarWidth(step);
            return;
        }
        if (this.ctx.paneManager.resizeFocusedWidth(step)) this.syncPaneLayout(true);
    }

    resizeFocusedPaneHeight(step: number, forcePane = false): void {
        if (!forcePane && (isElementFocusedWithin(this.ctx.screen, this.ctx.sidebarNav) || isElementFocusedWithin(this.ctx.screen, this.ctx.sidebar))) {
            return;
        }
        if (this.ctx.paneManager.resizeFocusedHeight(step)) this.syncPaneLayout(true);
    }

    resizeSidebarWidth(step: number): void {
        const screenWidth = Math.max(1, toNumber(this.ctx.screen.width, 120));
        const minRatio = Math.min(1, MIN_SIDEBAR_WIDTH / screenWidth);
        const maxRatio = Math.max(minRatio, (screenWidth - MIN_CONTENT_WIDTH) / screenWidth);
        const currentRatio = this.ctx.getSidebarWidthRatio();
        this.ctx.setSidebarWidthRatio(Math.min(maxRatio, Math.max(minRatio, currentRatio + step)));
        this.ctx.refreshSidebar();
        this.syncPaneLayout(false);
    }

    resetSidebarLayoutState(): void {
        this.ctx.setSidebarWidthRatio(SIDEBAR_WIDTH_RATIO);
    }
}
