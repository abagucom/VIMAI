import { Rect } from '../../src/system-layout/layout.js';
import { SidebarCommand } from '../../src/plugins-tool-read/plugins.js';
import * as constants from '../aicoder/core/aicoder.constants.js';

export function handleClick(ctx: any, area: Rect, col: number, row: number): SidebarCommand[] {
    ctx.clearMouseInteraction();
    const totalLines = Math.max(1, ctx.getRenderedLineCount());
    const clickedRow = ctx.viewRowAt(row)?.kind === 'spacer'
        ? ctx.lastPromptRowIndex()
        : row;

    const clickedViewRow = ctx.viewRowAt(clickedRow);
    if (clickedViewRow?.kind !== 'prompt') {
        ctx.clearPromptSelection();
    }

    if (typeof clickedViewRow?.transcriptIndex !== 'number') {
        ctx.clearTranscriptSelection();
    }

    ctx.setCursorRow(clickedRow, totalLines);

    if (clickedRow === 0) {
        ctx.selectedHeaderSection = ctx.headerSectionForColumn(col);
    }

    const selection = ctx.currentSelection();
    const commands = ctx.handleActionKey(selection);
    if (commands !== null) {
        return commands;
    }

    if (selection.kind === 'option-item') {
        const option = constants.AICODER_OPTION_DEFINITIONS[selection.index];
        if (option?.key !== 'reset') {
            ctx.adjustSelectedOption(1);
        }
    }

    return [];
}

export function handleMouseDown(ctx: any, area: Rect, col: number, row: number): SidebarCommand[] {
    const totalLines = Math.max(1, ctx.getRenderedLineCount());
    const promptTarget = ctx.promptPointerTarget(row, col, false);
    if (promptTarget) {
        ctx.clearTranscriptSelection();
        ctx.promptSelectionAnchorCol = promptTarget.offset;
        ctx.nav.resetCursor(promptTarget.offset, promptTarget.row);
        ctx.mouseInteraction = {
            scope: 'prompt',
            moved: false,
            anchorPromptOffset: promptTarget.offset,
        };
        return [];
    }

    const transcriptTarget = ctx.transcriptPointerTarget(row, false);
    if (transcriptTarget) {
        ctx.setTranscriptSelection(transcriptTarget.transcriptIndex, transcriptTarget.transcriptIndex);
        ctx.setCursorRow(transcriptTarget.row, totalLines);
        ctx.mouseInteraction = {
            scope: 'transcript',
            moved: false,
            anchorTranscriptIndex: transcriptTarget.transcriptIndex,
        };
        return [];
    }

    ctx.mouseInteraction = {
        scope: 'generic',
        moved: false,
    };
    return [];
}

export function handleMouseDrag(ctx: any, area: Rect, col: number, row: number): SidebarCommand[] {
    if (!ctx.mouseInteraction) {
        return [];
    }

    const totalLines = Math.max(1, ctx.getRenderedLineCount());
    ctx.mouseInteraction.moved = true;

    if (ctx.mouseInteraction.scope === 'prompt') {
        const promptTarget = ctx.promptPointerTarget(row, col, true);
        if (!promptTarget) {
            return [];
        }

        ctx.clearTranscriptSelection();
        ctx.promptSelectionAnchorCol = ctx.mouseInteraction.anchorPromptOffset ?? promptTarget.offset;
        ctx.nav.resetCursor(promptTarget.offset, promptTarget.row);
        return [];
    }

    if (ctx.mouseInteraction.scope === 'transcript') {
        const transcriptTarget = ctx.transcriptPointerTarget(row, true);
        if (!transcriptTarget) {
            return [];
        }

        ctx.setTranscriptSelection(ctx.mouseInteraction.anchorTranscriptIndex ?? transcriptTarget.transcriptIndex, transcriptTarget.transcriptIndex);
        ctx.setCursorRow(transcriptTarget.row, totalLines);
        return [];
    }

    return [];
}

export function handleMouseUp(ctx: any, area: Rect, col: number, row: number): SidebarCommand[] {
    const interaction = ctx.mouseInteraction;
    ctx.mouseInteraction = null;

    if (!interaction) {
        return handleClick(ctx, area, col, row);
    }

    if (interaction.scope === 'prompt') {
        const promptTarget = ctx.promptPointerTarget(row, col, true);
        if (!promptTarget) {
            ctx.clearPromptSelection();
            return [];
        }

        ctx.clearTranscriptSelection();
        ctx.promptSelectionAnchorCol = interaction.anchorPromptOffset ?? promptTarget.offset;
        ctx.nav.resetCursor(promptTarget.offset, promptTarget.row);

        if (ctx.promptSelectionRange()) {
            ctx.logPromptSelectionIfPresent();
            return [];
        }

        ctx.clearPromptSelection();
        return [];
    }

    if (interaction.scope === 'transcript') {
        const transcriptTarget = ctx.transcriptPointerTarget(row, true);
        if (!transcriptTarget) {
            return [];
        }

        ctx.setTranscriptSelection(
            interaction.anchorTranscriptIndex ?? transcriptTarget.transcriptIndex,
            transcriptTarget.transcriptIndex,
            true,
        );
        ctx.setCursorRow(transcriptTarget.row, Math.max(1, ctx.getRenderedLineCount()));
        return [];
    }

    return handleClick(ctx, area, col, row);
}

export function handleWheelUp(ctx: any, area: Rect, col: number, row: number): SidebarCommand[] {
    ctx.followTranscriptOutput = false;
    const totalLines = Math.max(1, ctx.getRenderedLineCount());

    ctx.transcriptScroll = Math.max(0, ctx.transcriptScroll - 3);
    const transcriptStartRow = ctx.buildViewLayout(ctx.lastInnerWidth, ctx.selectedRow(), ctx.lastViewportHeight).fixedRows.length;
    ctx.setCursorRow(Math.max(0, transcriptStartRow), totalLines);
    ctx.clampTranscriptScroll();
    return [];
}

export function handleWheelDown(ctx: any, area: Rect, col: number, row: number): SidebarCommand[] {
    const totalLines = Math.max(1, ctx.getRenderedLineCount());
    const layout = ctx.buildViewLayout(ctx.lastInnerWidth, ctx.selectedRow(), ctx.lastViewportHeight);
    const maxScroll = Math.max(0, layout.transcriptRows.length - layout.transcriptViewportHeight);

    ctx.transcriptScroll = Math.min(maxScroll, ctx.transcriptScroll + 3);
    const transcriptStartRow = layout.fixedRows.length;
    ctx.setCursorRow(Math.max(0, transcriptStartRow), totalLines);

    if (ctx.transcriptScroll >= maxScroll) {
        ctx.followTranscriptOutput = true;
    } else {
        ctx.followTranscriptOutput = false;
    }

    ctx.clampTranscriptScroll();
    return [];
}

