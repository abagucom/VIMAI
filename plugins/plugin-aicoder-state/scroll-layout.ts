import { CircularNavigation } from '../../src/utils/index.js';
import { AICoderViewRow } from '../aicoder/core/aicoder.types.js';
import { AICoderSelection } from '../plugin-aicoder-selection/selection-range.js';
import { buildViewLayout, buildViewRows } from './render-layout.js';

export { buildViewLayout, buildViewRows };

export function clampTranscriptScroll(ctx: any): void {
    const layout = buildViewLayout(ctx, ctx.lastInnerWidth, ctx.nav.getCursorRow() === 0 ? 0 : 1, ctx.lastViewportHeight);
    const maxScroll = Math.max(0, layout.transcriptRows.length - layout.transcriptViewportHeight);
    ctx.transcriptScroll = Math.max(0, Math.min(ctx.transcriptScroll, maxScroll));
}

export function isTranscriptAtBottom(ctx: any): boolean {
    const layout = buildViewLayout(ctx, ctx.lastInnerWidth, ctx.nav.getCursorRow() === 0 ? 0 : 1, ctx.lastViewportHeight);
    const maxScroll = Math.max(0, layout.transcriptRows.length - layout.transcriptViewportHeight);
    return ctx.transcriptScroll >= maxScroll;
}

export function updateTranscriptFollowStateAfterNavigation(ctx: any, step: 1 | -1): void {
    if (step < 0) {
        ctx.followTranscriptOutput = false;
        return;
    }

    ctx.followTranscriptOutput = ctx.currentSelection().kind === 'prompt' && isTranscriptAtBottom(ctx);
}

export function syncTranscriptAfterContentChange(ctx: any): void {
    if (ctx.followTranscriptOutput) {
        scrollTranscriptToBottom(ctx);
        return;
    }

    clampTranscriptScroll(ctx);
}

export function scrollTranscriptToBottom(ctx: any): void {
    const layout = buildViewLayout(ctx, ctx.lastInnerWidth, ctx.nav.getCursorRow() === 0 ? 0 : 1, ctx.lastViewportHeight);
    ctx.transcriptScroll = Math.max(0, layout.transcriptRows.length - layout.transcriptViewportHeight);
}

export function rowIndexFor(
    ctx: any,
    kind: AICoderViewRow['kind'],
    index?: number,
    messageIndex?: number,
    innerWidth: number = ctx.lastInnerWidth,
    viewportHeight: number = ctx.lastViewportHeight,
): number {
    const rows = buildViewRows(ctx, innerWidth, ctx.selectedRow(), viewportHeight);
    const rowIndex = rows.findIndex((row: any) => {
        if (row.kind !== kind) {
            return false;
        }

        if (typeof index === 'number' && row.index !== index) {
            return false;
        }

        if (typeof messageIndex === 'number' && row.messageIndex !== messageIndex) {
            return false;
        }

        return true;
    });

    return rowIndex === -1 ? 0 : rowIndex;
}

export function lastPromptRowIndex(ctx: any, innerWidth: number = ctx.lastInnerWidth, viewportHeight: number = ctx.lastViewportHeight): number {
    const rows = buildViewRows(ctx, innerWidth, ctx.selectedRow(), viewportHeight);
    for (let index = rows.length - 1; index >= 0; index -= 1) {
        if (rows[index]?.kind === 'prompt') {
            return index;
        }
    }

    return Math.max(0, rows.length - 1);
}

export function normalizeSelectableRow(
    ctx: any,
    row: number,
    totalLines: number,
    innerWidth: number = ctx.lastInnerWidth,
    viewportHeight: number = ctx.lastViewportHeight,
): number {
    const clampedRow = Math.max(0, Math.min(totalLines - 1, row));
    const rows = buildViewRows(ctx, innerWidth, clampedRow, viewportHeight);
    if (rows[clampedRow]?.kind !== 'spacer') {
        return clampedRow;
    }

    for (let down = clampedRow + 1; down < rows.length; down += 1) {
        if (rows[down]?.kind !== 'spacer') {
            return down;
        }
    }

    for (let up = clampedRow - 1; up >= 0; up -= 1) {
        if (rows[up]?.kind !== 'spacer') {
            return up;
        }
    }

    return clampedRow;
}

export function viewRowAt(
    ctx: any,
    row: number,
    innerWidth: number = ctx.lastInnerWidth,
    viewportHeight: number = ctx.lastViewportHeight,
): AICoderViewRow | null {
    const rows = buildViewRows(ctx, innerWidth, ctx.selectedRow(), viewportHeight);
    if (rows.length === 0) {
        return null;
    }

    return rows[Math.max(0, Math.min(rows.length - 1, row))] ?? null;
}

export function effectiveCursorRow(
    ctx: any,
    totalLines: number = ctx.getRenderedLineCount(),
    innerWidth: number = ctx.lastInnerWidth,
    viewportHeight: number = ctx.lastViewportHeight,
): number {
    const cursorRow = ctx.nav.getCursorRow();
    if (cursorRow === -1) {
        return normalizeSelectableRow(ctx, Math.max(0, totalLines - 1), totalLines, innerWidth, viewportHeight);
    }

    return normalizeSelectableRow(ctx, cursorRow, totalLines, innerWidth, viewportHeight);
}

export function currentSelection(ctx: any, innerWidth: number = ctx.lastInnerWidth): AICoderSelection {
    const totalLines = Math.max(1, ctx.getRenderedLineCount(innerWidth, ctx.lastViewportHeight));
    const row = effectiveCursorRow(ctx, totalLines, innerWidth, ctx.lastViewportHeight);
    const viewRow = viewRowAt(ctx, row, innerWidth, ctx.lastViewportHeight);

    if (!viewRow || viewRow.kind === 'header') {
        return { row, kind: 'header', section: ctx.selectedHeaderSection };
    }

    if (viewRow.kind === 'provider-item') {
        return { row, kind: 'provider-item', index: viewRow.index ?? 0 };
    }

    if (viewRow.kind === 'model-item') {
        return { row, kind: 'model-item', index: viewRow.index ?? 0 };
    }

    if (viewRow.kind === 'options-toggle') {
        return { row, kind: 'options-toggle' };
    }

    if (viewRow.kind === 'option-item') {
        return { row, kind: 'option-item', index: viewRow.index ?? 0 };
    }

    if (viewRow.kind === 'metadata-toggle') {
        return { row, kind: 'metadata-toggle', messageIndex: viewRow.messageIndex ?? -1 };
    }

    if (viewRow.kind === 'metadata-view-toggle') {
        return { row, kind: 'metadata-view-toggle', messageIndex: viewRow.messageIndex ?? -1 };
    }

    if (viewRow.kind === 'prompt') {
        return { row, kind: 'prompt' };
    }

    if (viewRow.kind === 'slash-command') {
        return { row, kind: 'slash-command', index: viewRow.index ?? 0 };
    }

    if (viewRow.kind === 'tree-item') {
        return { row, kind: 'tree-item', index: viewRow.index ?? 0 };
    }

    return { row, kind: 'content' };
}

export function moveSelectionVertical(ctx: any, step: -1 | 1, totalLines: number): void {
    const currentRow = effectiveCursorRow(ctx, totalLines, ctx.lastInnerWidth, ctx.lastViewportHeight);
    const layout = buildViewLayout(ctx, ctx.lastInnerWidth, currentRow, ctx.lastViewportHeight);

    const visibleTranscriptCount = Math.min(
        layout.transcriptViewportHeight,
        Math.max(0, layout.transcriptRows.length - layout.transcriptScroll),
    );

    if (visibleTranscriptCount > 0) {
        const transcriptStartRow = layout.fixedRows.length;
        const transcriptEndRow = transcriptStartRow + visibleTranscriptCount - 1;
        const maxTranscriptScroll = Math.max(0, layout.transcriptRows.length - layout.transcriptViewportHeight);

        if (step < 0 && currentRow === transcriptStartRow && layout.transcriptScroll > 0) {
            ctx.transcriptScroll -= 1;
            ctx.nav.resetCursor(ctx.nav.getCursorCol(), currentRow);
            ctx.syncContextSelection();
            updateTranscriptFollowStateAfterNavigation(ctx, step);
            return;
        }

        if (step > 0 && currentRow === transcriptEndRow && layout.transcriptScroll < maxTranscriptScroll) {
            ctx.transcriptScroll += 1;
            ctx.nav.resetCursor(ctx.nav.getCursorCol(), currentRow);
            ctx.syncContextSelection();
            updateTranscriptFollowStateAfterNavigation(ctx, step);
            return;
        }
    }

    const rows = layout.rows;
    let nextRow = currentRow;

    while (true) {
        const candidate = CircularNavigation.move(nextRow, step, totalLines);
        if (candidate === nextRow) {
            break;
        }

        nextRow = candidate;
        if (rows[nextRow]?.kind !== 'spacer') {
            ctx.nav.resetCursor(ctx.nav.getCursorCol(), nextRow);
            ctx.syncContextSelection();
            updateTranscriptFollowStateAfterNavigation(ctx, step);
            return;
        }
    }
}

