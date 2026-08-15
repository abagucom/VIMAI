import type { Terminal } from "./terminal.js";

export const KITTY_SEQUENCE_PREFIX = "\x1b_G";

export function extractKittyImageIds(line: string): number[] {
	if (!line.includes(KITTY_SEQUENCE_PREFIX)) return [];

	const ids: number[] = [];
	const regex = /\x1b_G.*?i=(\d+).*?\x1b\\/g;
	let match: RegExpExecArray | null;
	while ((match = regex.exec(line)) !== null) {
		const id = Number.parseInt(match[1], 10);
		if (!Number.isNaN(id)) {
			ids.push(id);
		}
	}

	return ids;
}

export interface Component {
	render(width: number): string[];
	handleInput?(keyData: string): void;
	invalidate(): void;
}

export type InputListenerResult = { consume?: boolean; data?: string } | undefined;
export type InputListener = (data: string) => InputListenerResult;

export interface Focusable {
	focused: boolean;
}

export function isFocusable(component: Component | null): component is Component & Focusable {
	return (
		component !== null &&
		typeof component === "object" &&
		"focused" in component &&
		typeof (component as Focusable).focused === "boolean"
	);
}

export const CURSOR_MARKER = "\x1b_pi:c\x07";

export type OverlayAnchor =
	| "top-left"
	| "top-center"
	| "top-right"
	| "center-left"
	| "center"
	| "center-right"
	| "bottom-left"
	| "bottom-center"
	| "bottom-right";

export interface OverlayMargin {
	top?: SizeValue;
	right?: SizeValue;
	bottom?: SizeValue;
	left?: SizeValue;
}

export type SizeValue = number | `${number}%`;

export function parseSizeValue(value: SizeValue | undefined, referenceSize: number): number {
	if (value === undefined) return 0;
	if (typeof value === "number") return value;
	const pct = Number.parseFloat(value.slice(0, -1));
	if (Number.isNaN(pct)) return 0;
	return Math.round((pct / 100) * referenceSize);
}

export function isTermuxSession(): boolean {
	return Boolean(process.env.TERMUX_VERSION || process.env.PREFIX?.includes("com.termux"));
}

export interface OverlayOptions {
	anchor?: OverlayAnchor;

	width?: SizeValue;
	minWidth?: SizeValue;
	maxWidth?: SizeValue;

	height?: SizeValue;
	minHeight?: SizeValue;
	maxHeight?: SizeValue;

	margin?: OverlayMargin | number;

	row?: number;
	col?: number;
	rowPercent?: number;
	colPercent?: number;

	offsetX?: number;
	offsetY?: number;

	visible?: () => boolean;

	border?: boolean;

	focusOrder?: number;
	nonCapturing?: boolean;
}

export interface OverlayHandle {
	hide(): void;
	show(): void;
	setHidden(hidden: boolean): void;
	focus(): void;
	unfocus(): void;
	isFocused(): boolean;
	updateOptions(options: Partial<OverlayOptions>): void;
}

export interface CellDimensions {
	widthPx: number;
	heightPx: number;
}

let currentCellDimensions: CellDimensions | undefined;

export function getCellDimensions(): CellDimensions | undefined {
	return currentCellDimensions;
}

export function setCellDimensions(dims: CellDimensions | undefined): void {
	currentCellDimensions = dims;
}

export function resetCapabilitiesCache(): void {
	currentCellDimensions = undefined;
}
