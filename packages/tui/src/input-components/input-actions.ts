import { CURSOR_MARKER } from "../tui-engine/tui.js";
import { getSegmenter, isPunctuationChar, isWhitespaceChar, sliceByColumn, visibleWidth } from "../text-utils/utils.js";

const segmenter = getSegmenter();

export function moveWordBackwards(value: string, cursor: number): number {
	if (cursor === 0) {
		return 0;
	}

	let newCursor = cursor;
	const textBeforeCursor = value.slice(0, cursor);
	const graphemes = [...segmenter.segment(textBeforeCursor)];

	while (graphemes.length > 0 && isWhitespaceChar(graphemes[graphemes.length - 1]?.segment || "")) {
		newCursor -= graphemes.pop()?.segment.length || 0;
	}

	if (graphemes.length > 0) {
		const lastGrapheme = graphemes[graphemes.length - 1]?.segment || "";
		if (isPunctuationChar(lastGrapheme)) {
			while (graphemes.length > 0 && isPunctuationChar(graphemes[graphemes.length - 1]?.segment || "")) {
				newCursor -= graphemes.pop()?.segment.length || 0;
			}
		} else {
			while (
				graphemes.length > 0 &&
				!isWhitespaceChar(graphemes[graphemes.length - 1]?.segment || "") &&
				!isPunctuationChar(graphemes[graphemes.length - 1]?.segment || "")
			) {
				newCursor -= graphemes.pop()?.segment.length || 0;
			}
		}
	}

	return newCursor;
}

export function moveWordForwards(value: string, cursor: number): number {
	if (cursor >= value.length) {
		return value.length;
	}

	let newCursor = cursor;
	const textAfterCursor = value.slice(cursor);
	const segments = segmenter.segment(textAfterCursor);
	const iterator = segments[Symbol.iterator]();
	let next = iterator.next();

	while (!next.done && isWhitespaceChar(next.value.segment)) {
		newCursor += next.value.segment.length;
		next = iterator.next();
	}

	if (!next.done) {
		const firstGrapheme = next.value.segment;
		if (isPunctuationChar(firstGrapheme)) {
			while (!next.done && isPunctuationChar(next.value.segment)) {
				newCursor += next.value.segment.length;
				next = iterator.next();
			}
		} else {
			while (!next.done && !isWhitespaceChar(next.value.segment) && !isPunctuationChar(next.value.segment)) {
				newCursor += next.value.segment.length;
				next = iterator.next();
			}
		}
	}

	return newCursor;
}

export function cleanPastedText(pastedText: string): string {
	return pastedText.replace(/\r\n/g, "").replace(/\r/g, "").replace(/\n/g, "").replace(/\t/g, "    ");
}

export function renderInput(value: string, cursor: number, focused: boolean, width: number): string[] {
	const prompt = "> ";
	const availableWidth = width - prompt.length;

	if (availableWidth <= 0) {
		return [prompt];
	}

	let visibleText = "";
	let cursorDisplay = cursor;
	const totalWidth = visibleWidth(value);

	if (totalWidth < availableWidth) {
		visibleText = value;
	} else {
		const scrollWidth = cursor === value.length ? availableWidth - 1 : availableWidth;
		const cursorCol = visibleWidth(value.slice(0, cursor));

		if (scrollWidth > 0) {
			const halfWidth = Math.floor(scrollWidth / 2);
			let startCol = 0;

			if (cursorCol < halfWidth) {
				startCol = 0;
			} else if (cursorCol > totalWidth - halfWidth) {
				startCol = Math.max(0, totalWidth - scrollWidth);
			} else {
				startCol = Math.max(0, cursorCol - halfWidth);
			}

			visibleText = sliceByColumn(value, startCol, scrollWidth, true);
			const beforeCursor = sliceByColumn(value, startCol, Math.max(0, cursorCol - startCol), true);
			cursorDisplay = beforeCursor.length;
		} else {
			visibleText = "";
			cursorDisplay = 0;
		}
	}

	const graphemes = [...segmenter.segment(visibleText.slice(cursorDisplay))];
	const cursorGrapheme = graphemes[0];

	const beforeCursorText = visibleText.slice(0, cursorDisplay);
	const atCursor = cursorGrapheme?.segment ?? " ";
	const afterCursorText = visibleText.slice(cursorDisplay + atCursor.length);

	const marker = focused ? CURSOR_MARKER : "";
	const cursorChar = `\x1b[7m${atCursor}\x1b[27m`;
	const textWithCursor = beforeCursorText + marker + cursorChar + afterCursorText;

	const visualLength = visibleWidth(textWithCursor);
	const padding = " ".repeat(Math.max(0, availableWidth - visualLength));
	const line = prompt + textWithCursor + padding;

	return [line];
}

export function moveCursorLeft(value: string, cursor: number): number {
	if (cursor <= 0) return 0;
	const beforeCursor = value.slice(0, cursor);
	const graphemes = [...segmenter.segment(beforeCursor)];
	const lastGrapheme = graphemes[graphemes.length - 1];
	return cursor - (lastGrapheme ? lastGrapheme.segment.length : 1);
}

export function moveCursorRight(value: string, cursor: number): number {
	if (cursor >= value.length) return value.length;
	const afterCursor = value.slice(cursor);
	const graphemes = [...segmenter.segment(afterCursor)];
	const firstGrapheme = graphemes[0];
	return cursor + (firstGrapheme ? firstGrapheme.segment.length : 1);
}
