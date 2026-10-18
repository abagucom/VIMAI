import blessed from 'blessed';
import { Rect } from '../system-layout/layout.js';
import { Pane, PRIMARY_PANE_ID, SECONDARY_PANE_ID } from '../system-panes/pane.js';
import {
    DEFAULT_SCREEN_HEIGHT,
    DEFAULT_SCREEN_WIDTH,
    ICONS_BAR_WIDTH,
    MAX_PANE_LABEL_COMMAND_LENGTH,
    MIN_CONTENT_WIDTH,
    MIN_SIDEBAR_WIDTH,
    STATUS_BAR_HEIGHT,
    EDITOR_PANE_LABEL,
    TERMINAL_PANE_LABEL,
    layoutHeight,
} from './navigation-utils.js';

export function buildPaneLabel(pane: Pane, isFocused: boolean = false): string {
    if (pane.id === PRIMARY_PANE_ID) {
        return buildNamedPaneLabel(EDITOR_PANE_LABEL, isFocused);
    }
    if (pane.id === SECONDARY_PANE_ID) {
        return buildNamedPaneLabel(TERMINAL_PANE_LABEL, isFocused);
    }

    const prefix = isFocused ? '*' : ' ';
    const command = pane.lastCommand.trim();
    const displayCommand = command.length > MAX_PANE_LABEL_COMMAND_LENGTH
        ? `${command.slice(0, MAX_PANE_LABEL_COMMAND_LENGTH - 1)}…`
        : command;
    return displayCommand
        ? ` ${prefix} PANE ${pane.id} ${displayCommand} `
        : ` ${prefix} PANE ${pane.id} `;
}

export function buildNamedPaneLabel(label: string, isFocused: boolean): string {
    const prefix = isFocused ? '*' : ' ';
    return ` ${prefix} ${label} `;
}

export function toNumber(value: number | string | undefined, fallback: number): number {
    if (typeof value === 'number') {
        return value;
    }

    if (typeof value === 'string') {
        const parsed = Number.parseInt(value, 10);
        if (Number.isFinite(parsed)) {
            return parsed;
        }
    }

    return fallback;
}

export function isElementFocusedWithin(screen: blessed.Widgets.Screen, target: blessed.Widgets.BlessedElement): boolean {
    let current: blessed.Widgets.BlessedElement | null = screen.focused as blessed.Widgets.BlessedElement | null;

    while (current) {
        if (current === target) {
            return true;
        }

        current = (current.parent as blessed.Widgets.BlessedElement | undefined) ?? null;
    }

    return false;
}

export function computeAppContentArea(
    screen: blessed.Widgets.Screen,
    sidebarNav: blessed.Widgets.ListElement,
    sidebar: blessed.Widgets.ListElement,
    statusBar: blessed.Widgets.BoxElement,
    sidebarWidthRatio: number,
): Rect {
    const rawWidth = toNumber(screen.width, DEFAULT_SCREEN_WIDTH);
    const rawHeight = toNumber(screen.height, DEFAULT_SCREEN_HEIGHT);
    const screenWidth = rawWidth > 1 ? rawWidth : DEFAULT_SCREEN_WIDTH;
    const screenHeight = rawHeight > 1 ? rawHeight : DEFAULT_SCREEN_HEIGHT;
    const lHeight = layoutHeight(screenHeight);
    const minSidebarWidth = Math.min(screenWidth, MIN_SIDEBAR_WIDTH);
    const maxSidebarWidth = Math.max(minSidebarWidth, screenWidth - MIN_CONTENT_WIDTH);
    const sidebarWidth = Math.min(maxSidebarWidth, Math.max(minSidebarWidth, Math.floor(screenWidth * sidebarWidthRatio)));
    const iconsWidth = Math.min(sidebarWidth, ICONS_BAR_WIDTH);
    const navWidth = Math.max(1, sidebarWidth - iconsWidth);

    if (sidebarNav.top !== 0) sidebarNav.top = 0;
    if (sidebarNav.left !== 0) sidebarNav.left = 0;
    if (sidebarNav.width !== iconsWidth) sidebarNav.width = iconsWidth;
    if (sidebarNav.height !== lHeight) sidebarNav.height = lHeight;

    if (sidebar.top !== 0) sidebar.top = 0;
    if (sidebar.left !== iconsWidth) sidebar.left = iconsWidth;
    if (sidebar.width !== navWidth) sidebar.width = navWidth;
    if (sidebar.height !== lHeight) sidebar.height = lHeight;

    if (statusBar.top !== lHeight) statusBar.top = lHeight;
    if (statusBar.left !== 0) statusBar.left = 0;
    if (statusBar.width !== screenWidth) statusBar.width = screenWidth;
    if (statusBar.height !== STATUS_BAR_HEIGHT) statusBar.height = STATUS_BAR_HEIGHT;

    return {
        x: sidebarWidth,
        y: 0,
        width: Math.max(1, screenWidth - sidebarWidth),
        height: lHeight,
    };
}
