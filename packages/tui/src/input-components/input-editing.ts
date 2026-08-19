import type { KillRing } from "../keyboard-input/kill-ring.ts";
import { getSegmenter } from "../text-utils/utils.js";
import { moveWordBackwards, moveWordForwards } from "./input-actions.js";

const segmenter = getSegmenter();

export interface InputEditingState {
	value: string;
	cursor: number;
	lastAction: "kill" | "yank" | "type-word" | null;
}

export function handleBackspace(
	state: InputEditingState,
	pushUndo: () => void,
): void {
	state.lastAction = null;
	if (state.cursor > 0) {
		pushUndo();
		const beforeCursor = state.value.slice(0, state.cursor);
		const graphemes = [...segmenter.segment(beforeCursor)];
		const lastGrapheme = graphemes[graphemes.length - 1];
		const graphemeLength = lastGrapheme ? lastGrapheme.segment.length : 1;
		state.value = state.value.slice(0, state.cursor - graphemeLength) + state.value.slice(state.cursor);
		state.cursor -= graphemeLength;
	}
}

export function handleForwardDelete(
	state: InputEditingState,
	pushUndo: () => void,
): void {
	state.lastAction = null;
	if (state.cursor < state.value.length) {
		pushUndo();
		const afterCursor = state.value.slice(state.cursor);
		const graphemes = [...segmenter.segment(afterCursor)];
		const firstGrapheme = graphemes[0];
		const graphemeLength = firstGrapheme ? firstGrapheme.segment.length : 1;
		state.value = state.value.slice(0, state.cursor) + state.value.slice(state.cursor + graphemeLength);
	}
}

export function deleteToLineStart(
	state: InputEditingState,
	killRing: KillRing,
	pushUndo: () => void,
): void {
	if (state.cursor === 0) return;
	pushUndo();
	const deletedText = state.value.slice(0, state.cursor);
	killRing.push(deletedText, { prepend: true, accumulate: state.lastAction === "kill" });
	state.lastAction = "kill";
	state.value = state.value.slice(state.cursor);
	state.cursor = 0;
}

export function deleteToLineEnd(
	state: InputEditingState,
	killRing: KillRing,
	pushUndo: () => void,
): void {
	if (state.cursor >= state.value.length) return;
	pushUndo();
	const deletedText = state.value.slice(state.cursor);
	killRing.push(deletedText, { prepend: false, accumulate: state.lastAction === "kill" });
	state.lastAction = "kill";
	state.value = state.value.slice(0, state.cursor);
}

export function deleteWordBackwards(
	state: InputEditingState,
	killRing: KillRing,
	pushUndo: () => void,
): void {
	if (state.cursor === 0) return;
	const wasKill = state.lastAction === "kill";
	pushUndo();

	const oldCursor = state.cursor;
	const deleteFrom = moveWordBackwards(state.value, state.cursor);

	const deletedText = state.value.slice(deleteFrom, oldCursor);
	killRing.push(deletedText, { prepend: true, accumulate: wasKill });
	state.lastAction = "kill";

	state.value = state.value.slice(0, deleteFrom) + state.value.slice(oldCursor);
	state.cursor = deleteFrom;
}

export function deleteWordForward(
	state: InputEditingState,
	killRing: KillRing,
	pushUndo: () => void,
): void {
	if (state.cursor >= state.value.length) return;
	const wasKill = state.lastAction === "kill";
	pushUndo();

	const oldCursor = state.cursor;
	const deleteTo = moveWordForwards(state.value, state.cursor);

	const deletedText = state.value.slice(oldCursor, deleteTo);
	killRing.push(deletedText, { prepend: false, accumulate: wasKill });
	state.lastAction = "kill";

	state.value = state.value.slice(0, oldCursor) + state.value.slice(deleteTo);
}

export function yank(
	state: InputEditingState,
	killRing: KillRing,
	pushUndo: () => void,
): void {
	const text = killRing.peek();
	if (!text) return;
	pushUndo();

	state.value = state.value.slice(0, state.cursor) + text + state.value.slice(state.cursor);
	state.cursor += text.length;
	state.lastAction = "yank";
}

export function yankPop(
	state: InputEditingState,
	killRing: KillRing,
	pushUndo: () => void,
): void {
	if (state.lastAction !== "yank" || killRing.length <= 1) return;
	pushUndo();

	const prevText = killRing.peek() || "";
	state.value = state.value.slice(0, state.cursor - prevText.length) + state.value.slice(state.cursor);
	state.cursor -= prevText.length;

	killRing.rotate();
	const text = killRing.peek() || "";
	state.value = state.value.slice(0, state.cursor) + text + state.value.slice(state.cursor);
	state.cursor += text.length;
	state.lastAction = "yank";
}
