import blessed from 'blessed';
import { LayoutManager, LayoutNode } from '../system-layout/layout.js';
import { PtyManager } from '../session-pty/pty.manager.js';
import { SidebarPlugin } from '../plugins-tool-read/plugins.js';
import {
    PRIMARY_PANE_ID,
    PaneId,
    PaneStartupCommands,
} from '../system-panes/pane.js';

export const HELP_FOOTER = 'Press Enter or Esc to close. Reference: docs/neovim-shortcuts-reference.md';
export const DEFAULT_SCREEN_HEIGHT = 40;
export const DEFAULT_SCREEN_WIDTH = 120;
export const MAX_PANE_LABEL_COMMAND_LENGTH = 28;
export const MIN_CONTENT_HEIGHT = 4;
export const MIN_CONTENT_WIDTH = 8;
export const ICONS_BAR_WIDTH = 6;
export const MIN_SIDEBAR_WIDTH = 24;
export const SIDEBAR_WIDTH_RATIO = 0.25;
export const STATUS_BAR_HEIGHT = 1;
export const STATUS_BAR_COMPACT_BINDING_SEPARATOR = ',';
export const STATUS_BAR_BINDING_SEPARATOR = ' | ';
export const STATUS_BAR_SEGMENT_SEPARATOR = '  |  ';
export const STATUS_BAR_BASE_LABEL = 'Base';
export const STATUS_BAR_BASE_ALIAS = 'base';
export const EDITOR_PANE_LABEL = 'EDITOR';
export const TERMINAL_PANE_LABEL = 'TERMINAL';
export const LEGACY_PRIMARY_PANE_ID = 2;
export const LEGACY_SECONDARY_PANE_ID = 3;
export const SIDEBAR_NAV_FOCUS_TARGET = 'sidebarNav';
export const SIDEBAR_FOCUS_TARGET = 'sidebar';
export const DEFAULT_BUILTIN_PLUGIN_IDS = ['explorer', 'search', 'file_search', 'git', 'layout', 'command_palette'];
export const SIDEBAR_NAV_ICONS: Record<string, string> = {
    explorer: '📁',
    search: '🔍',
    file_search: '📄',
    git: '🌿',
    layout: '🪟',
    command_palette: '⚙️',
};
export const COMMAND_PALETTE_PLUGIN_ID = 'command_palette';
export const LAYOUT_PLUGIN_ID = 'layout';
export const EXPLORER_PLUGIN_ID = 'explorer';
export const DEFAULT_WORKSPACE_BROWSER_PATH = '..';
export const WORKSPACE_PICKER_UNAVAILABLE_MESSAGE = 'Explorer workspace picker is unavailable.';
export const EXTERNAL_PICKER_UNAVAILABLE_MESSAGE = 'Explorer external picker is unavailable.';
export const EXTERNAL_REMOVE_UNAVAILABLE_MESSAGE = 'Explorer external removal is unavailable.';
export const WORKSPACE_OPEN_FAILED_PREFIX = 'Failed to open workspace';
export const WORKSPACE_OPENED_PREFIX = 'Workspace opened from';
export const WORKSPACE_SAVE_FAILED_PREFIX = 'Failed to save workspace';
export const WORKSPACE_SAVED_PREFIX = 'Workspace saved to';
export const EXPLORER_SHORTCUTS_HEADER = 'Explorer only:';
export const EXPLORER_OPEN_PROMPT_HELP = 'show explorer external open prompt';
export const EXPLORER_OPEN_FILE_HELP = 'browse and open external file from explorer';
export const EXPLORER_OPEN_DIR_HELP = 'browse and add external dir from explorer';
export const EXPLORER_OPEN_WORKSPACE_HELP = 'open workspace picker from explorer';
export const EXPLORER_CREATE_FILE_HELP = 'create file from explorer';
export const EXPLORER_CREATE_DIR_HELP = 'create dir from explorer';
export const EXPLORER_REMOVE_EXTERNAL_HELP = 'remove selected external file or dir';
export const EXPLORER_EDITOR_REFRESH_DEBOUNCE_MS = 75;

export type PtySession = ReturnType<PtyManager['spawn']>;
export type FocusTarget = PaneId | typeof SIDEBAR_NAV_FOCUS_TARGET | typeof SIDEBAR_FOCUS_TARGET;
export type SidebarListElement = blessed.Widgets.ListElement & { vimaiSyncingSelection?: boolean };
export type RefreshableSidebarPlugin = SidebarPlugin & { refresh?: () => Promise<void> | void };
export type PaneBoxElement = blessed.Widgets.BoxElement & {
    write?(data: string): void;
    log?(data: string): void;
    scroll?(offset: number, always?: boolean): void;
    setScroll?(offset: number): void;
    getScroll?(): number;
    lpos?: { xi: number; yi: number; xl: number; yl: number };
};

export function usesLegacyPaneLayout(layout: LayoutNode | null): boolean {
    if (!layout) {
        return false;
    }

    const paneIds: number[] = [];
    LayoutManager.collectLeafIds(layout, paneIds);
    return paneIds.includes(LEGACY_PRIMARY_PANE_ID);
}

export function resolveStartupCommands(
    defaults: { pane2_right_top: string; pane3_right_bottom: string },
    persistedPaneCommands: Record<string | number, string> = {},
    persistedLayout: LayoutNode | null = null,
): PaneStartupCommands {
    const normalizedCommands = normalizePaneCommandState(persistedPaneCommands, persistedLayout);
    const primary = normalizedCommands[PRIMARY_PANE_ID] || defaults.pane2_right_top;
    const secondary = normalizedCommands[PRIMARY_PANE_ID + 1] || defaults.pane3_right_bottom;
    return { primary, secondary };
}

export function normalizePaneCommandState(
    persistedPaneCommands: Record<string | number, string> = {},
    persistedLayout: LayoutNode | null = null,
): Record<number, string> {
    const normalizedCommands: Record<number, string> = { ...persistedPaneCommands };
    if (!usesLegacyPaneLayout(persistedLayout) && normalizedCommands[LEGACY_PRIMARY_PANE_ID] === undefined) {
        return normalizedCommands;
    }

    if (persistedPaneCommands[LEGACY_PRIMARY_PANE_ID]) {
        normalizedCommands[PRIMARY_PANE_ID] = persistedPaneCommands[LEGACY_PRIMARY_PANE_ID];
    }
    if (persistedPaneCommands[LEGACY_SECONDARY_PANE_ID]) {
        normalizedCommands[PRIMARY_PANE_ID + 1] = persistedPaneCommands[LEGACY_SECONDARY_PANE_ID];
    }

    delete normalizedCommands[LEGACY_PRIMARY_PANE_ID];
    return normalizedCommands;
}

export function normalizeFocusedPaneId(focusedPaneId: PaneId, layout: LayoutNode | null): PaneId {
    if (!usesLegacyPaneLayout(layout)) {
        return focusedPaneId;
    }

    if (focusedPaneId === LEGACY_PRIMARY_PANE_ID) {
        return PRIMARY_PANE_ID;
    }

    if (focusedPaneId === LEGACY_SECONDARY_PANE_ID) {
        return PRIMARY_PANE_ID + 1;
    }

    return focusedPaneId;
}

export function resolveOpenTargetPaneId(availablePaneIds: PaneId[], activePaneId: PaneId): PaneId | null {
    if (availablePaneIds.includes(PRIMARY_PANE_ID)) {
        return PRIMARY_PANE_ID;
    }

    if (availablePaneIds.includes(activePaneId)) {
        return activePaneId;
    }

    return availablePaneIds[0] ?? null;
}

export function resolveSidebarNavIcon(viewId: string): string {
    return SIDEBAR_NAV_ICONS[viewId] || '▫';
}

export function buildSidebarNavigationLines(viewIds: string[], activeViewId: string, innerWidth: number = 24, _now: Date = new Date()): string[] {
    const iconPad = Math.max(0, Math.floor((innerWidth - 2) / 2));
    return viewIds.map(viewId => {
        const marker = viewId === activeViewId ? '>' : ' ';
        const icon = resolveSidebarNavIcon(viewId);
        const prefix = marker === '>' ? `>${' '.repeat(Math.max(0, iconPad - 1))}` : ' '.repeat(iconPad);
        return `${prefix}${icon}`;
    });
}

export function buildSidebarPanelLabel(label: string, isActive: boolean): string {
    const prefix = isActive ? '*' : ' ';
    return ` ${prefix} ${label.toUpperCase()} `;
}

export function buildFocusTargets(paneIds: PaneId[]): FocusTarget[] {
    return [SIDEBAR_NAV_FOCUS_TARGET, SIDEBAR_FOCUS_TARGET, ...paneIds];
}

export function resolveRelativeFocusTarget(
    focusTargets: FocusTarget[],
    currentTarget: FocusTarget,
    step: 1 | -1,
): FocusTarget | null {
    if (focusTargets.length === 0) {
        return null;
    }

    const currentIndex = focusTargets.indexOf(currentTarget);
    if (currentIndex === -1) {
        return focusTargets[0] ?? null;
    }

    const nextIndex = (currentIndex + step + focusTargets.length) % focusTargets.length;
    return focusTargets[nextIndex] ?? null;
}

export function resolveInitialSidebarView(
    commands: { pane1_left?: string; sidebar_default?: string },
    persistedView: string = '',
): string {
    if (persistedView && persistedView.trim()) {
        return persistedView;
    }
    if (commands.pane1_left && commands.pane1_left.trim()) {
        return commands.pane1_left;
    }
    return commands.sidebar_default || 'explorer';
}

export function layoutHeight(screenHeight: number): number {
    return Math.max(1, screenHeight - STATUS_BAR_HEIGHT);
}
