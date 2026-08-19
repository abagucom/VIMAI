import * as fs from "node:fs";
import * as os from "node:os";
import * as path from "node:path";
import type { Terminal } from "../terminal-engine/terminal.js";
import { collectKittyImageIds, deleteChangedKittyImages, deleteKittyImages, expandLastChangedForKittyImages } from "../terminal-engine/tui-kitty.js";
import { compositeOverlays, type OverlayEntry } from "../tui-engine/tui-overlay.js";
import { applyLineResets, extractCursorPosition } from "./tui-render-utils.js";
import { isTermuxSession } from "../tui-engine/tui-types.js";
import { visibleWidth } from "../text-utils/utils.js";

export interface RenderState {
	terminal: Terminal;
	previousLines: string[];
	previousKittyImageIds: Set<number>;
	previousWidth: number;
	previousHeight: number;
	previousViewportTop: number;
	cursorRow: number;
	hardwareCursorRow: number;
	showHardwareCursor: boolean;
	clearOnShrink: boolean;
	maxLinesRendered: number;
	fullRedrawCount: number;
	overlayStack: OverlayEntry[];
	stopped: boolean;
	forceRedraw?: boolean;
	render: (width: number) => string[];
	isOverlayVisible: (entry: OverlayEntry) => boolean;
	positionHardwareCursor: (cursorPos: { row: number; col: number } | null, totalLines: number) => void;
	stop: () => void;
}

export function executeRender(state: RenderState): void {
	if (state.stopped) return;
	const width = state.terminal.columns;
	const height = state.terminal.rows;
	const widthChanged = state.previousWidth !== 0 && state.previousWidth !== width;
	const heightChanged = state.previousHeight !== 0 && state.previousHeight !== height;
	const previousBufferLength = state.previousHeight > 0 ? state.previousViewportTop + state.previousHeight : height;
	let prevViewportTop = heightChanged ? Math.max(0, previousBufferLength - height) : state.previousViewportTop;
	let viewportTop = prevViewportTop;
	let hardwareCursorRow = state.hardwareCursorRow;
	const computeLineDiff = (targetRow: number): number => {
		const currentScreenRow = hardwareCursorRow - prevViewportTop;
		const targetScreenRow = targetRow - viewportTop;
		return targetScreenRow - currentScreenRow;
	};

	let newLines = state.render(width);
	if (state.overlayStack.length > 0) {
		newLines = compositeOverlays(newLines, state.overlayStack, (e) => state.isOverlayVisible(e), width, height);
	}

	const cursorPos = extractCursorPosition(newLines, height);
	newLines = applyLineResets(newLines);

	const fullRender = (clear: boolean): void => {
		state.fullRedrawCount += 1;
		let buffer = "\x1b[?2026h";
		if (clear) {
			buffer += deleteKittyImages(state.previousKittyImageIds);
			buffer += "\x1b[2J\x1b[H\x1b[3J";
		}
		for (let i = 0; i < newLines.length; i++) {
			if (i > 0) buffer += "\r\n";
			buffer += newLines[i];
		}
		buffer += "\x1b[?2026l";
		state.terminal.write(buffer);
		state.cursorRow = Math.max(0, newLines.length - 1);
		state.hardwareCursorRow = state.cursorRow;
		if (clear) state.maxLinesRendered = newLines.length;
		else state.maxLinesRendered = Math.max(state.maxLinesRendered, newLines.length);

		const bufferLength = Math.max(height, newLines.length);
		state.previousViewportTop = Math.max(0, bufferLength - height);
		state.positionHardwareCursor(cursorPos, newLines.length);
		state.previousLines = newLines;
		state.previousKittyImageIds = collectKittyImageIds(newLines);
		state.previousWidth = width;
		state.previousHeight = height;
	};

	const debugRedraw = process.env.PI_DEBUG_REDRAW === "1";
	const logRedraw = (reason: string): void => {
		if (!debugRedraw) return;
		const logPath = path.join(os.homedir(), ".vimai", "agent", "vimai-debug.log");
		const msg = `[${new Date().toISOString()}] fullRender: ${reason} (prev=${state.previousLines.length}, new=${newLines.length}, height=${height})\n`;
		fs.appendFileSync(logPath, msg);
	};

	if (state.forceRedraw) {
		logRedraw("forced full render");
		fullRender(true);
		return;
	}

	if (state.previousLines.length === 0 && !widthChanged && !heightChanged) {
		logRedraw("first render");
		fullRender(false);
		return;
	}
	if (widthChanged) {
		logRedraw(`terminal width changed (${state.previousWidth} -> ${width})`);
		fullRender(true);
		return;
	}
	if (heightChanged && !isTermuxSession()) {
		logRedraw(`terminal height changed (${state.previousHeight} -> ${height})`);
		fullRender(true);
		return;
	}
	if (newLines.length < state.previousLines.length) {
		const targetRow = Math.max(0, newLines.length - 1);
		if (
			newLines.length === 0 ||
			targetRow < prevViewportTop ||
			state.previousLines.length > height ||
			newLines.length < state.maxLinesRendered ||
			state.clearOnShrink
		) {
			logRedraw(`shrink triggered full render (prev=${state.previousLines.length}, new=${newLines.length})`);
			fullRender(true);
			return;
		}
	}

	let firstChanged = -1;
	let lastChanged = -1;
	const maxLines = Math.max(newLines.length, state.previousLines.length);
	for (let i = 0; i < maxLines; i++) {
		const oldLine = i < state.previousLines.length ? state.previousLines[i] : "";
		const newLine = i < newLines.length ? newLines[i] : "";
		if (oldLine !== newLine) {
			if (firstChanged === -1) firstChanged = i;
			lastChanged = i;
		}
	}
	const appendedLines = newLines.length > state.previousLines.length;
	if (appendedLines) {
		if (firstChanged === -1) firstChanged = state.previousLines.length;
		lastChanged = newLines.length - 1;
	}
	if (firstChanged !== -1) {
		lastChanged = expandLastChangedForKittyImages(state.previousLines, firstChanged, lastChanged);
	}
	const appendStart = appendedLines && firstChanged === state.previousLines.length && firstChanged > 0;

	if (firstChanged === -1) {
		state.positionHardwareCursor(cursorPos, newLines.length);
		state.previousViewportTop = prevViewportTop;
		state.previousHeight = height;
		return;
	}

	if (firstChanged >= newLines.length) {
		if (state.previousLines.length > newLines.length) {
			let buffer = "\x1b[?2026h";
			buffer += deleteChangedKittyImages(state.previousLines, firstChanged, lastChanged);
			const targetRow = Math.max(0, newLines.length - 1);
			if (targetRow < prevViewportTop) {
				logRedraw(`deleted lines moved viewport up (${targetRow} < ${prevViewportTop})`);
				fullRender(true);
				return;
			}
			const lineDiff = computeLineDiff(targetRow);
			if (lineDiff > 0) buffer += `\x1b[${lineDiff}B`;
			else if (lineDiff < 0) buffer += `\x1b[${-lineDiff}A`;
			buffer += "\r";
			const extraLines = state.previousLines.length - newLines.length;
			if (extraLines > height) {
				logRedraw(`extraLines > height (${extraLines} > ${height})`);
				fullRender(true);
				return;
			}
			if (extraLines > 0) buffer += "\x1b[1B";
			for (let i = 0; i < extraLines; i++) {
				buffer += "\r\x1b[2K";
				if (i < extraLines - 1) buffer += "\x1b[1B";
			}
			if (extraLines > 0) buffer += `\x1b[${extraLines}A`;
			buffer += "\x1b[?2026l";
			state.terminal.write(buffer);
			state.cursorRow = targetRow;
			state.hardwareCursorRow = targetRow;
		}
		state.positionHardwareCursor(cursorPos, newLines.length);
		state.previousLines = newLines;
		state.previousKittyImageIds = collectKittyImageIds(newLines);
		state.previousWidth = width;
		state.previousHeight = height;
		state.previousViewportTop = prevViewportTop;
		return;
	}

	if (firstChanged < prevViewportTop) {
		logRedraw(`firstChanged < viewportTop (${firstChanged} < ${prevViewportTop})`);
		fullRender(true);
		return;
	}

	let buffer = "\x1b[?2026h";
	buffer += deleteChangedKittyImages(state.previousLines, firstChanged, lastChanged);
	const prevViewportBottom = prevViewportTop + height - 1;
	const moveTargetRow = appendStart ? firstChanged - 1 : firstChanged;
	if (moveTargetRow > prevViewportBottom) {
		const currentScreenRow = Math.max(0, Math.min(height - 1, hardwareCursorRow - prevViewportTop));
		const moveToBottom = height - 1 - currentScreenRow;
		if (moveToBottom > 0) buffer += `\x1b[${moveToBottom}B`;
		const scroll = moveTargetRow - prevViewportBottom;
		buffer += "\r\n".repeat(scroll);
		prevViewportTop += scroll;
		viewportTop += scroll;
		hardwareCursorRow = moveTargetRow;
	}

	const lineDiff = computeLineDiff(moveTargetRow);
	if (lineDiff > 0) buffer += `\x1b[${lineDiff}B`;
	else if (lineDiff < 0) buffer += `\x1b[${-lineDiff}A`;

	buffer += appendStart ? "\r\n" : "\r";

	const renderEnd = Math.min(lastChanged, newLines.length - 1);
	for (let i = firstChanged; i <= renderEnd; i++) {
		if (i > firstChanged) buffer += "\r\n";
		buffer += "\x1b[2K";
		const line = newLines[i];
		if (visibleWidth(line) > width) {
			const crashLogPath = path.join(os.homedir(), ".vimai", "agent", "vimai-crash.log");
			const crashData = [
				`Crash at ${new Date().toISOString()}`,
				`Terminal width: ${width}`,
				`Line ${i} visible width: ${visibleWidth(line)}`,
				"",
				"=== All rendered lines ===",
				...newLines.map((l, idx) => `[${idx}] (w=${visibleWidth(l)}) ${l}`),
				"",
			].join("\n");
			fs.mkdirSync(path.dirname(crashLogPath), { recursive: true });
			fs.writeFileSync(crashLogPath, crashData);

			state.stop();

			const errorMsg = [
				`Rendered line ${i} exceeds terminal width (${visibleWidth(line)} > ${width}).`,
				"",
				"This is likely caused by a custom TUI component not truncating its output.",
				"Use visibleWidth() to measure and truncateToWidth() to truncate lines.",
				"",
				`Debug log written to: ${crashLogPath}`,
			].join("\n");
			throw new Error(errorMsg);
		}
		buffer += line;
	}

	let finalCursorRow = renderEnd;
	if (renderEnd < newLines.length - 1) {
		const moveDown = newLines.length - 1 - renderEnd;
		buffer += `\x1b[${moveDown}B`;
		finalCursorRow = newLines.length - 1;
	}

	if (state.previousLines.length > newLines.length) {
		const extraLines = state.previousLines.length - newLines.length;
		for (let i = newLines.length; i < state.previousLines.length; i++) {
			buffer += "\r\n\x1b[2K";
		}
		buffer += `\x1b[${extraLines}A`;
	}

	buffer += "\x1b[?2026l";

	state.terminal.write(buffer);

	state.cursorRow = Math.max(0, newLines.length - 1);
	state.hardwareCursorRow = finalCursorRow;
	state.maxLinesRendered = Math.max(state.maxLinesRendered, newLines.length);
	state.previousViewportTop = Math.max(prevViewportTop, finalCursorRow - height + 1);

	state.positionHardwareCursor(cursorPos, newLines.length);

	state.previousLines = newLines;
	state.previousKittyImageIds = collectKittyImageIds(newLines);
	state.previousWidth = width;
	state.previousHeight = height;
}
