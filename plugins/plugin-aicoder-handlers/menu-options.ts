import { SidebarCommand } from '../../src/plugins-tool-read/plugins.js';
import * as constants from '../aicoder/core/aicoder.constants.js';
import { AICoderHeaderSection, AICoderMessage, AICoderOptions } from '../aicoder/core/aicoder.types.js';

export interface MenuOptionsContext {
    options: AICoderOptions;
    messages: AICoderMessage[];
    metadataParsed: boolean;
    providerOpen: boolean;
    modelOpen: boolean;
    optionsOpen: boolean;
    selectedHeaderSection: AICoderHeaderSection;
    selectedOptionIdx: number;
    selectedModelIdx: number;
    userSelectedModel: boolean;
    availableModels: string[];
    transcriptScroll: number;
    lastInnerWidth: number;
    lastViewportHeight: number;
    defaultOptions: AICoderOptions;
    selectedProvider: () => string;
    selectedModel: () => string;
    buildViewLayout: (innerWidth?: number, selectedRow?: number, viewportHeight?: number) => any;
    clampTranscriptScroll: () => void;
    rowIndexFor: (kind: any, index?: number) => number;
    setCursorRow: (row: number) => void;
    selectedRow: () => number;
    headerSections: () => AICoderHeaderSection[];
}

export function moveHeaderSection(ctx: MenuOptionsContext, step: 1 | -1): void {
    const sections = ctx.headerSections();
    const currentIndex = sections.indexOf(ctx.selectedHeaderSection);
    const nextIndex = (currentIndex + step + sections.length) % sections.length;
    ctx.selectedHeaderSection = sections[nextIndex] || 'model';
}

export function headerSectionForColumn(ctx: MenuOptionsContext, col: number): AICoderHeaderSection {
    const adjustedCol = Math.max(0, col - constants.AICODER_ROW_MARKER_WIDTH);
    const sections: Array<{ section: AICoderHeaderSection; text: string }> = [
        {
            section: 'provider',
            text: `${ctx.selectedHeaderSection === 'provider' ? '>' : ''}${constants.providerHeaderText(ctx.selectedProvider(), ctx.providerOpen)}`,
        },
        {
            section: 'model',
            text: `${ctx.selectedHeaderSection === 'model' ? '>' : ''}${constants.modelHeaderText(ctx.selectedModel(), ctx.modelOpen)}`,
        },
    ];
    let currentCol = 0;

    for (const item of sections) {
        const visibleLength = item.text.replace(/\{[^}]+\}/g, '').length;
        if (adjustedCol >= currentCol && adjustedCol < currentCol + visibleLength) {
            return item.section;
        }

        currentCol += visibleLength + 3;
    }

    return ctx.selectedHeaderSection;
}

export function openOptionsMenu(ctx: MenuOptionsContext): void {
    ctx.optionsOpen = true;
    ctx.modelOpen = false;
    ctx.providerOpen = false;
    ctx.selectedOptionIdx = Math.max(0, Math.min(ctx.selectedOptionIdx, constants.AICODER_OPTION_DEFINITIONS.length - 1));
}

export function adjustDecimalOption(options: AICoderOptions, key: constants.AICoderOptionKey, step: 1 | -1, max: number): void {
    const currentValue = Number(options[key] ?? 0);
    let nextValue = Number((currentValue + (step * 0.1)).toFixed(1));
    if (nextValue > max) {
        nextValue = 0;
    } else if (nextValue < 0) {
        nextValue = max;
    }

    options[key] = nextValue;
}

export function adjustSelectedOption(ctx: MenuOptionsContext, step: 1 | -1): void {
    const option = constants.AICODER_OPTION_DEFINITIONS[ctx.selectedOptionIdx];
    if (!option) {
        return;
    }

    switch (option.key) {
        case 'temperature':
            adjustDecimalOption(ctx.options, option.key, step, 2.0);
            return;
        case 'top_p':
            adjustDecimalOption(ctx.options, option.key, step, 1.0);
            return;
        case 'repeat_penalty':
            adjustDecimalOption(ctx.options, option.key, step, 2.0);
            return;
        case 'top_k': {
            const currentValue = Number(ctx.options.top_k ?? 10);
            ctx.options.top_k = step > 0
                ? (currentValue >= 100 ? 10 : currentValue + 10)
                : (currentValue <= 10 ? 100 : currentValue - 10);
            return;
        }
        case 'num_ctx': {
            const currentValue = Number(ctx.options.num_ctx ?? 512);
            ctx.options.num_ctx = step > 0
                ? (currentValue >= 32768 ? 512 : currentValue * 2)
                : (currentValue <= 512 ? 32768 : Math.max(512, Math.floor(currentValue / 2)));
            return;
        }
        case 'reset':
            ctx.options = { ...ctx.defaultOptions };
            return;
    }
}

export function isMessageMetadataOpen(messages: AICoderMessage[], messageIndex: number): boolean {
    return !!messages[messageIndex]?.metadataOpen;
}

function ensureTranscriptIndexVisible(ctx: MenuOptionsContext, targetIndex: number): void {
    const layout = ctx.buildViewLayout(ctx.lastInnerWidth, ctx.selectedRow(), ctx.lastViewportHeight);
    if (layout.transcriptViewportHeight <= 0 || targetIndex < 0) {
        return;
    }

    if (targetIndex < ctx.transcriptScroll) {
        ctx.transcriptScroll = targetIndex;
    } else if (targetIndex >= ctx.transcriptScroll + layout.transcriptViewportHeight) {
        ctx.transcriptScroll = targetIndex - layout.transcriptViewportHeight + 1;
    }

    ctx.clampTranscriptScroll();
}

function firstVisibleMetadataTranscriptIndex(ctx: MenuOptionsContext, messageIndex: number): number | null {
    const layout = ctx.buildViewLayout(ctx.lastInnerWidth, ctx.selectedRow(), ctx.lastViewportHeight);
    const metadataViewIndex = layout.transcriptRows.findIndex((row: any) => row.kind === 'metadata-view-toggle' && row.messageIndex === messageIndex);
    if (metadataViewIndex === -1) {
        return null;
    }

    const initialIndexes: number[] = [];
    const metadataContentIndexes = layout.transcriptRows.reduce((indexes: number[], row: any, index: number) => {
        if (index > metadataViewIndex && row.messageIndex === messageIndex && row.kind === 'content') {
            indexes.push(index);
        }

        return indexes;
    }, initialIndexes);

    if (metadataContentIndexes.length === 0) {
        return metadataViewIndex;
    }

    return metadataContentIndexes[1] ?? metadataContentIndexes[0];
}

export function ensureMetadataVisible(ctx: MenuOptionsContext, messageIndex: number): void {
    const transcriptIndex = firstVisibleMetadataTranscriptIndex(ctx, messageIndex);
    if (transcriptIndex !== null) {
        ensureTranscriptIndexVisible(ctx, transcriptIndex);
    }
}

export function toggleMessageMetadata(ctx: MenuOptionsContext, messageIndex: number): void {
    if (messageIndex < 0 || messageIndex >= ctx.messages.length) {
        return;
    }

    const message = ctx.messages[messageIndex];
    if (!message || message.role !== 'assistant' || !message.metadata) {
        return;
    }

    const shouldOpen = !message.metadataOpen;
    ctx.messages[messageIndex] = {
        ...message,
        metadataOpen: shouldOpen,
    };

    if (shouldOpen) {
        ensureMetadataVisible(ctx, messageIndex);
        return;
    }

    ctx.clampTranscriptScroll();
}

export function toggleMetadataViewMode(ctx: MenuOptionsContext, messageIndex: number): void {
    ctx.metadataParsed = !ctx.metadataParsed;
    if (isMessageMetadataOpen(ctx.messages, messageIndex)) {
        ensureMetadataVisible(ctx, messageIndex);
    }
}

export function toggleProviderMenu(ctx: MenuOptionsContext): void {
    const shouldOpen = !ctx.providerOpen;
    ctx.providerOpen = shouldOpen;
    ctx.modelOpen = false;
    ctx.optionsOpen = false;

    if (!shouldOpen) {
        ctx.setCursorRow(0);
        return;
    }

    ctx.setCursorRow(ctx.rowIndexFor('provider-item', 0));
}

export function toggleModelMenu(ctx: MenuOptionsContext): void {
    const shouldOpen = !ctx.modelOpen;
    ctx.modelOpen = shouldOpen;
    ctx.providerOpen = false;
    ctx.optionsOpen = false;

    if (!shouldOpen) {
        ctx.setCursorRow(0);
        return;
    }

    ctx.setCursorRow(ctx.rowIndexFor('model-item', 0));
}

export function toggleOptionsMenu(ctx: MenuOptionsContext): void {
    const toggleRow = ctx.rowIndexFor('options-toggle');
    const shouldOpen = !ctx.optionsOpen;
    ctx.optionsOpen = shouldOpen;
    ctx.providerOpen = false;
    ctx.modelOpen = false;

    if (!shouldOpen) {
        ctx.setCursorRow(toggleRow);
        return;
    }

    openOptionsMenu(ctx);
    ctx.setCursorRow(ctx.rowIndexFor('options-toggle'));
}

export function selectModelByIndex(ctx: MenuOptionsContext, index: number): SidebarCommand[] {
    if (index < 0 || index >= ctx.availableModels.length) {
        return [];
    }

    ctx.selectedModelIdx = index;
    ctx.userSelectedModel = true;
    ctx.modelOpen = false;
    ctx.setCursorRow(0);
    return [{ type: 'SetStatus' as any, payload: `Model switched to: ${ctx.selectedModel()}` }];
}

export function selectProviderByIndex(ctx: MenuOptionsContext, index: number): SidebarCommand[] {
    const providers = ['Ollama'];
    if (index < 0 || index >= providers.length) {
        return [];
    }

    ctx.providerOpen = false;
    ctx.setCursorRow(0);
    return [{ type: 'SetStatus' as any, payload: `Provider switched to: ${providers[index]}` }];
}
