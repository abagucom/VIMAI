import { AICoderViewBuilder } from '../aicoder/tools/view/view-builder.js';
import { AICoderViewLayout, AICoderViewRow } from '../aicoder/core/aicoder.types.js';

export function buildViewLayout(
    ctx: any,
    innerWidth: number = ctx.lastInnerWidth,
    selectedRow: number = ctx.selectedRow(),
    viewportHeight: number = ctx.lastViewportHeight,
): AICoderViewLayout {
    const promptSelection = ctx.promptSelectionRange();
    const layout = AICoderViewBuilder.buildLayout(
        ctx.messages,
        ctx.attachments,
        ctx.draft,
        '',
        '',
        innerWidth,
        ctx.transcriptScroll,
        ctx.nav.getCursorCol(),
        {
            provider: ctx.selectedProvider(),
            availableProviders: ['Ollama'],
            model: ctx.selectedModel(),
            options: ctx.options,
            modelOpen: ctx.modelOpen,
            optionsOpen: ctx.optionsOpen,
            treeOpen: ctx.treeOpen,
            treeNodes: ctx.treeNodes,
            selectedTreeIdx: ctx.selectedTreeIdx,
            selectedOptionIdx: ctx.selectedOptionIdx,
            providerOpen: ctx.providerOpen,
            availableModels: ctx.availableModels,
            metadataParsed: ctx.metadataParsed,
            queuedPrompts: ctx.viewQueuedPrompts(),
            selectedHeaderSection: ctx.selectedHeaderSection,
            selectedRow,
            promptSelectionStart: promptSelection?.start,
            promptSelectionEnd: promptSelection?.end,
            transcriptSelectionStartRow: ctx.transcriptSelectionStartRow ?? undefined,
            transcriptSelectionEndRow: ctx.transcriptSelectionEndRow ?? undefined,
            availableSlashCommands: ctx.getAvailableSlashCommands(),
            selectedSlashCommandIdx: ctx.selectedSlashCommandIdx,
        },
        viewportHeight,
    );
    ctx.transcriptScroll = layout.transcriptScroll;
    return layout;
}

export function buildViewRows(
    ctx: any,
    innerWidth: number = ctx.lastInnerWidth,
    selectedRow: number = ctx.selectedRow(),
    viewportHeight: number = ctx.lastViewportHeight,
): AICoderViewRow[] {
    return buildViewLayout(ctx, innerWidth, selectedRow, viewportHeight).rows;
}

export function renderLines(
    ctx: any,
    innerWidth: number,
    viewportHeight: number = ctx.lastViewportHeight,
): string[] {
    ctx.lastInnerWidth = innerWidth;
    ctx.lastViewportHeight = viewportHeight;
    const promptSelection = ctx.promptSelectionRange();
    ctx.clampTranscriptScroll();
    if (process.env.DEBUG_RENDER) {
        ctx.log(`[render] draft=${JSON.stringify(ctx.draft)} msgs=${ctx.messages.length} userMsgs=${JSON.stringify(ctx.messages.filter((m: any) => m.role === 'user').map((m: any) => m.content.slice(0, 20)))}`);
    }
    return AICoderViewBuilder.renderLines(
        ctx.messages,
        ctx.attachments,
        ctx.draft,
        '',
        '',
        innerWidth,
        ctx.transcriptScroll,
        ctx.nav.getCursorCol(),
        {
            provider: ctx.selectedProvider(),
            availableProviders: ['Ollama'],
            model: ctx.selectedModel(),
            options: ctx.options,
            modelOpen: ctx.modelOpen,
            optionsOpen: ctx.optionsOpen,
            treeOpen: ctx.treeOpen,
            treeNodes: ctx.treeNodes,
            selectedTreeIdx: ctx.selectedTreeIdx,
            selectedOptionIdx: ctx.selectedOptionIdx,
            providerOpen: ctx.providerOpen,
            availableModels: ctx.availableModels,
            metadataParsed: ctx.metadataParsed,
            queuedPrompts: ctx.viewQueuedPrompts(),
            selectedHeaderSection: ctx.selectedHeaderSection,
            selectedRow: ctx.selectedRow(),
            promptSelectionStart: promptSelection?.start,
            promptSelectionEnd: promptSelection?.end,
            transcriptSelectionStartRow: ctx.transcriptSelectionStartRow ?? undefined,
            transcriptSelectionEndRow: ctx.transcriptSelectionEndRow ?? undefined,
            availableSlashCommands: ctx.getAvailableSlashCommands(),
            selectedSlashCommandIdx: ctx.selectedSlashCommandIdx,
        },
        viewportHeight,
    );
}

