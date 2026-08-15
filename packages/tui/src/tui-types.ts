import type { Terminal } from "./terminal.js";

export const KITTY_SEQUENCE_PREFIX = "\x1b_G";

export function extractKittyImageIds(line: string): number[] {
	if (!line.includes(KITTY_SEQUENCE_PREFIX)) return [];

	const ids: number[] = [];
	let i = 0;

	while (i < line.length) {
		const start = line.indexOf(KITTY_SEQUENCE_PREFIX, i);
		if (start === -1) break;

		const end = line.indexOf("\x1b\\", start);
		if (end === -1) break;

		const seq = line.slice(start, end);
		const idMatch = seq.match(/i=(\d+)/);
		if (idMatch) {
			const id = Number.parseInt(idMatch[1], 10);
			if (!Number.isNaN(id)) {
				ids.push(id);
			}
		}

		i = end + 2;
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

	margin?: OverlayMargin;

	visible?: () => boolean;

	border?: boolean;

	focusOrder?: number;
}

export interface OverlayHandle {
	hide(): void;
	isFocused(): boolean;
}
