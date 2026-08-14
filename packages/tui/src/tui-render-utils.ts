import { isImageLine } from "./terminal-image.js";
import { CURSOR_MARKER } from "./tui-types.js";
import { normalizeTerminalOutput, visibleWidth } from "./utils.js";

const SEGMENT_RESET = "\x1b[0m\x1b]8;;\x07";

export function applyLineResets(lines: string[]): string[] {
	const reset = SEGMENT_RESET;
	for (let i = 0; i < lines.length; i++) {
		const line = lines[i];
		if (!isImageLine(line)) {
			lines[i] = normalizeTerminalOutput(line) + reset;
		}
	}
	return lines;
}

export function extractCursorPosition(lines: string[], height: number): { row: number; col: number } | null {
	const viewportTop = Math.max(0, lines.length - height);
	for (let row = lines.length - 1; row >= viewportTop; row--) {
		const line = lines[row];
		const markerIndex = line.indexOf(CURSOR_MARKER);
		if (markerIndex !== -1) {
			const beforeMarker = line.slice(0, markerIndex);
			const col = visibleWidth(beforeMarker);
			lines[row] = line.slice(0, markerIndex) + line.slice(markerIndex + CURSOR_MARKER.length);
			return { row, col };
		}
	}
	return null;
}
