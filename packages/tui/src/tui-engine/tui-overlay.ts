import { extractSegments, sliceByColumn, sliceWithWidth, visibleWidth } from "../text-utils/utils.js";
import { parseSizeValue } from "./tui-types.js";
import type { Component, OverlayAnchor, OverlayOptions } from "./tui-types.js";

export function resolveAnchorRow(
	anchor: OverlayAnchor,
	height: number,
	availHeight: number,
	marginTop: number,
): number {
	switch (anchor) {
		case "top-left":
		case "top-center":
		case "top-right":
			return marginTop;
		case "bottom-left":
		case "bottom-center":
		case "bottom-right":
			return marginTop + availHeight - height;
		case "center-left":
		case "center":
		case "center-right":
		default:
			return marginTop + Math.floor((availHeight - height) / 2);
	}
}

export function resolveAnchorCol(
	anchor: OverlayAnchor,
	width: number,
	availWidth: number,
	marginLeft: number,
): number {
	switch (anchor) {
		case "top-left":
		case "center-left":
		case "bottom-left":
			return marginLeft;
		case "top-right":
		case "center-right":
		case "bottom-right":
			return marginLeft + availWidth - width;
		case "top-center":
		case "center":
		case "bottom-center":
		default:
			return marginLeft + Math.floor((availWidth - width) / 2);
	}
}

export function resolveOverlayLayout(
	options: OverlayOptions | undefined,
	overlayHeight: number,
	termWidth: number,
	termHeight: number,
): { width: number; row: number; col: number; maxHeight: number | undefined } {
	const opt = options ?? {};

	const margin =
		typeof opt.margin === "number"
			? { top: opt.margin, right: opt.margin, bottom: opt.margin, left: opt.margin }
			: (opt.margin ?? {});
	const marginTop = Math.max(0, parseSizeValue(margin.top, termHeight));
	const marginRight = Math.max(0, parseSizeValue(margin.right, termWidth));
	const marginBottom = Math.max(0, parseSizeValue(margin.bottom, termHeight));
	const marginLeft = Math.max(0, parseSizeValue(margin.left, termWidth));

	const availWidth = Math.max(1, termWidth - marginLeft - marginRight);
	const availHeight = Math.max(1, termHeight - marginTop - marginBottom);

	let width = parseSizeValue(opt.width, termWidth) || Math.min(80, availWidth);
	if (opt.minWidth !== undefined) {
		width = Math.max(width, parseSizeValue(opt.minWidth, termWidth));
	}
	if (opt.maxWidth !== undefined) {
		width = Math.min(width, parseSizeValue(opt.maxWidth, termWidth));
	}
	width = Math.max(1, Math.min(width, availWidth));

	let maxHeight = parseSizeValue(opt.maxHeight, termHeight);
	if (maxHeight !== undefined) {
		maxHeight = Math.max(1, Math.min(maxHeight, availHeight));
	}

	const effectiveHeight = maxHeight !== undefined ? Math.min(overlayHeight, maxHeight) : overlayHeight;

	const availRowSpace = Math.max(0, availHeight - effectiveHeight);
	const availColSpace = Math.max(0, availWidth - width);

	let row: number;
	let col: number;

	if (opt.row !== undefined) {
		if (typeof opt.row === "string" && opt.row.endsWith("%")) {
			const pct = Number.parseFloat(opt.row.slice(0, -1));
			row = marginTop + Math.round((pct / 100) * availRowSpace) + (opt.offsetY ?? 0);
		} else {
			row = parseSizeValue(opt.row, termHeight) + (opt.offsetY ?? 0);
		}
	} else if (opt.rowPercent !== undefined) {
		row = marginTop + Math.round((opt.rowPercent / 100) * availRowSpace) + (opt.offsetY ?? 0);
	} else {
		const anchor = opt.anchor ?? "center";
		row = resolveAnchorRow(anchor, effectiveHeight, availHeight, marginTop) + (opt.offsetY ?? 0);
	}

	if (opt.col !== undefined) {
		if (typeof opt.col === "string" && opt.col.endsWith("%")) {
			const pct = Number.parseFloat(opt.col.slice(0, -1));
			col = marginLeft + Math.round((pct / 100) * availColSpace) + (opt.offsetX ?? 0);
		} else {
			col = parseSizeValue(opt.col, termWidth) + (opt.offsetX ?? 0);
		}
	} else if (opt.colPercent !== undefined) {
		col = marginLeft + Math.round((opt.colPercent / 100) * availColSpace) + (opt.offsetX ?? 0);
	} else {
		const anchor = opt.anchor ?? "center";
		col = resolveAnchorCol(anchor, width, availWidth, marginLeft) + (opt.offsetX ?? 0);
	}

	row = Math.max(marginTop, Math.min(row, termHeight - marginBottom - effectiveHeight));
	col = Math.max(marginLeft, Math.min(col, termWidth - marginRight - width));

	return { width, row, col, maxHeight };
}

const SEGMENT_RESET = "\x1b[0m\x1b]8;;\x07";

export function compositeLineAt(
	baseLine: string,
	overlayLine: string,
	startCol: number,
	overlayWidth: number,
	totalWidth: number,
): string {
	const afterStart = startCol + overlayWidth;
	const base = extractSegments(baseLine, startCol, afterStart, totalWidth - afterStart, true);

	const overlay = sliceWithWidth(overlayLine, 0, overlayWidth, true);

	const beforePad = Math.max(0, startCol - base.beforeWidth);
	const overlayPad = Math.max(0, overlayWidth - overlay.width);
	const actualBeforeWidth = Math.max(startCol, base.beforeWidth);
	const actualOverlayWidth = Math.max(overlayWidth, overlay.width);
	const afterTarget = Math.max(0, totalWidth - actualBeforeWidth - actualOverlayWidth);
	const afterPad = Math.max(0, afterTarget - base.afterWidth);

	const r = SEGMENT_RESET;
	const result =
		base.before +
		" ".repeat(beforePad) +
		r +
		overlay.text +
		" ".repeat(overlayPad) +
		r +
		base.after +
		" ".repeat(afterPad);

	const resultWidth = visibleWidth(result);
	if (resultWidth <= totalWidth) {
		return result;
	}
	return sliceByColumn(result, 0, totalWidth, true);
}

export interface OverlayEntry {
	component: Component;
	options?: OverlayOptions;
	focusOrder: number;
}

export function compositeOverlays(
	lines: string[],
	overlayStack: OverlayEntry[],
	isOverlayVisible: (entry: OverlayEntry) => boolean,
	termWidth: number,
	termHeight: number,
): string[] {
	if (overlayStack.length === 0) return lines;
	const result = [...lines];

	const rendered: { overlayLines: string[]; row: number; col: number; w: number }[] = [];
	let minLinesNeeded = result.length;

	const visibleEntries = overlayStack.filter((e) => isOverlayVisible(e));
	visibleEntries.sort((a, b) => a.focusOrder - b.focusOrder);
	for (const entry of visibleEntries) {
		const { component, options } = entry;
		const { width, maxHeight } = resolveOverlayLayout(options, 0, termWidth, termHeight);

		let overlayLines = component.render(width);
		if (maxHeight !== undefined && overlayLines.length > maxHeight) {
			overlayLines = overlayLines.slice(0, maxHeight);
		}

		const { row, col } = resolveOverlayLayout(options, overlayLines.length, termWidth, termHeight);

		rendered.push({ overlayLines, row, col, w: width });
		minLinesNeeded = Math.max(minLinesNeeded, row + overlayLines.length);
	}

	const workingHeight = Math.max(result.length, termHeight, minLinesNeeded);
	while (result.length < workingHeight) {
		result.push("");
	}

	const viewportStart = Math.max(0, workingHeight - termHeight);

	for (const { overlayLines, row, col, w } of rendered) {
		for (let i = 0; i < overlayLines.length; i++) {
			const idx = viewportStart + row + i;
			if (idx >= 0 && idx < result.length) {
				const truncatedOverlayLine =
					visibleWidth(overlayLines[i]) > w ? sliceByColumn(overlayLines[i], 0, w, true) : overlayLines[i];
				result[idx] = compositeLineAt(result[idx], truncatedOverlayLine, col, w, termWidth);
			}
		}
	}

	return result;
}
