export enum SplitDirection {
	Horizontal = "Horizontal",
	Vertical = "Vertical",
}

export interface Rect {
	x: number;
	y: number;
	width: number;
	height: number;
}

export interface SplitBoundary {
	index: number;
	direction: SplitDirection;
	area: Rect;
	container: Rect;
}

export type LayoutNode =
	| { type: "TabGroup"; active: number; panes: number[] }
	| { type: "Split"; direction: SplitDirection; ratio: number; first: LayoutNode; second: LayoutNode };

export const DEFAULT_SPLIT_RATIO = 0.5;
export const MIN_RATIO = 0.1;
export const MAX_RATIO = 0.85;

export function clampRatio(value: number): number {
	return Math.max(MIN_RATIO, Math.min(MAX_RATIO, value));
}
