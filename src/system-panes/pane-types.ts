import { LayoutNode, SplitDirection } from '../system-layout/layout.js';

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

export function shouldResetToDefaultLayout(ids: number[]): boolean {
    const idSet = new Set(ids);
    const requiredPaneIds = [PRIMARY_PANE_ID, SECONDARY_PANE_ID, OUTPUT_PANE_ID, BUFFER_LOG_PANE_ID];

    return idSet.has(NAV_PANE_ID)
        || idSet.has(SIDEBAR_PANE_ID)
        || requiredPaneIds.some(paneId => !idSet.has(paneId));
}

export function isLayoutNode(value: unknown): value is LayoutNode {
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
        && isLayoutNode(candidate.first)
        && isLayoutNode(candidate.second);
}
