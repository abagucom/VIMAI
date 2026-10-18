import { AICoderHeaderSection, AICoderViewLayout } from '../aicoder/core/aicoder.types.js';
import * as constants from '../aicoder/core/aicoder.constants.js';

export type AICoderSelection =
    | { row: number; kind: 'header'; section: AICoderHeaderSection }
    | { row: number; kind: 'provider-item'; index: number }
    | { row: number; kind: 'model-item'; index: number }
    | { row: number; kind: 'options-toggle' }
    | { row: number; kind: 'option-item'; index: number }
    | { row: number; kind: 'metadata-toggle'; messageIndex: number }
    | { row: number; kind: 'metadata-view-toggle'; messageIndex: number }
    | { row: number; kind: 'prompt' }
    | { row: number; kind: 'slash-command'; index: number }
    | { row: number; kind: 'tree-item'; index: number }
    | { row: number; kind: 'content' };

export type AICoderClipboardScope = 'prompt' | 'transcript';
export type AICoderMouseScope = 'generic' | 'prompt' | 'transcript';

export interface AICoderMouseInteraction {
    scope: AICoderMouseScope;
    moved: boolean;
    anchorPromptOffset?: number;
    anchorTranscriptIndex?: number;
}

export function promptSelectionRange(
    anchorCol: number | null,
    cursorCol: number,
): { start: number; end: number } | null {
    if (anchorCol === null || anchorCol === cursorCol) {
        return null;
    }

    return {
        start: Math.min(anchorCol, cursorCol),
        end: Math.max(anchorCol, cursorCol),
    };
}

export function transcriptSelectionRange(
    startRow: number | null,
    endRow: number | null,
): { start: number; end: number } | null {
    if (startRow === null || endRow === null) {
        return null;
    }

    return {
        start: Math.min(startRow, endRow),
        end: Math.max(startRow, endRow),
    };
}

export function selectedPromptText(
    draft: string,
    anchorCol: number | null,
    cursorCol: number,
): string | null {
    const range = promptSelectionRange(anchorCol, cursorCol);
    if (!range) {
        return null;
    }

    return draft.slice(range.start, range.end);
}

export function selectedTranscriptText(
    layout: AICoderViewLayout,
    startRow: number | null,
    endRow: number | null,
): string | null {
    const range = transcriptSelectionRange(startRow, endRow);
    if (!range) {
        return null;
    }

    const selectedRows = layout.transcriptRows.slice(range.start, range.end + 1);
    if (selectedRows.length === 0) {
        return null;
    }

    return selectedRows.map(row => row.plainText ?? '').join('\n');
}

export function replacePromptSelection(
    draft: string,
    anchorCol: number | null,
    cursorCol: number,
    replacement: string,
): { draft: string; nextCursorCol: number } {
    const range = promptSelectionRange(anchorCol, cursorCol);
    if (!range) {
        const nextDraft = draft.slice(0, cursorCol) + replacement + draft.slice(cursorCol);
        return { draft: nextDraft, nextCursorCol: cursorCol + replacement.length };
    }

    const nextDraft = draft.slice(0, range.start) + replacement + draft.slice(range.end);
    return { draft: nextDraft, nextCursorCol: range.start + replacement.length };
}

export function promptRowsRange(layout: AICoderViewLayout): { start: number; end: number } | null {
    const promptRows = layout.rows.reduce<number[]>((indexes, row, index) => {
        if (row.kind === 'prompt') {
            indexes.push(index);
        }
        return indexes;
    }, []);

    if (promptRows.length <= 1) {
        return null;
    }

    return {
        start: promptRows[1] ?? promptRows[0],
        end: promptRows[promptRows.length - 1] ?? promptRows[0],
    };
}

export function transcriptRowsRange(layout: AICoderViewLayout): { start: number; end: number } | null {
    const visibleCount = Math.min(
        layout.transcriptViewportHeight,
        Math.max(0, layout.transcriptRows.length - layout.transcriptScroll),
    );

    if (visibleCount === 0) {
        return null;
    }

    return {
        start: layout.fixedRows.length,
        end: layout.fixedRows.length + visibleCount - 1,
    };
}

export function promptPointerTarget(
    layout: AICoderViewLayout,
    row: number,
    col: number,
    clampToComposer: boolean,
): { row: number; offset: number } | null {
    const range = promptRowsRange(layout);
    if (!range) {
        return null;
    }

    if (!clampToComposer && (row < range.start || row > range.end)) {
        return null;
    }

    const targetRow = Math.max(range.start, Math.min(range.end, row));
    const targetViewRow = layout.rows[targetRow];
    if (!targetViewRow || targetViewRow.kind !== 'prompt' || typeof targetViewRow.textStart !== 'number' || typeof targetViewRow.textEnd !== 'number') {
        return null;
    }

    const contentCol = Math.max(0, col - constants.AICODER_ROW_MARKER_WIDTH - 2);
    const textOffset = Math.max(
        targetViewRow.textStart,
        Math.min(targetViewRow.textEnd, targetViewRow.textStart + contentCol),
    );

    return { row: targetRow, offset: textOffset };
}

export function transcriptPointerTarget(
    layout: AICoderViewLayout,
    row: number,
    clampToTranscript: boolean,
): { row: number; transcriptIndex: number } | null {
    const range = transcriptRowsRange(layout);
    if (!range) {
        return null;
    }

    if (!clampToTranscript && (row < range.start || row > range.end)) {
        return null;
    }

    const targetRow = Math.max(range.start, Math.min(range.end, row));
    const targetViewRow = layout.rows[targetRow];
    if (!targetViewRow || typeof targetViewRow.transcriptIndex !== 'number') {
        return null;
    }

    return { row: targetRow, transcriptIndex: targetViewRow.transcriptIndex };
}

