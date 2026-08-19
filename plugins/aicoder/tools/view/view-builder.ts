import * as path from 'path';
import * as constants from '../../core/aicoder.constants.js';
import { AICoderHeaderSection, AICoderMessage, AICoderViewLayout, AICoderViewRow, AICoderViewState, Attachment } from '../../core/aicoder.types.js';
import { TextUtils } from './text-utils.js';

import {
    appendMessageRows,
    attachMessageIndex,
    decorateSelection,
    pendingProgressLine,
    plainText,
    renderComposerRows,
    renderMetadataTable,
    renderQueuedPromptRows,
    renderRawMetadata,
    transcriptSelectionRange,
} from '../../diff/view-builder-renderers.js';

export class AICoderViewBuilder {
    private static plainText = plainText;
    private static attachMessageIndex = attachMessageIndex;
    private static transcriptSelectionRange = transcriptSelectionRange;
    private static decorateSelection = decorateSelection;
    private static renderComposerRows = renderComposerRows;
    private static renderQueuedPromptRows = renderQueuedPromptRows;
    private static renderRawMetadata = renderRawMetadata;
    private static pendingProgressLine = pendingProgressLine;
    private static appendMessageRows = appendMessageRows;
    private static renderMetadataTable = renderMetadataTable;

    static buildLayout(
        messages: AICoderMessage[],
        attachments: Attachment[],
        draft: string,
        streamingText: string,
        streamingThinkingText: string,
        innerWidth: number,
        scrollIdx: number,
        cursorCol: number,
        uiState: AICoderViewState,
        viewportHeight: number = constants.AICODER_DEFAULT_VIEWPORT_HEIGHT,
    ): AICoderViewLayout {
        const fixedRows: AICoderViewRow[] = [];
        const contentWidth = Math.max(innerWidth - constants.AICODER_ROW_MARKER_WIDTH, 8);
        const isHeaderSelected = uiState.selectedRow === 0;
        const renderHeaderSection = (section: AICoderHeaderSection, text: string): string => {
            if (!isHeaderSelected || uiState.selectedHeaderSection !== section) {
                return text;
            }

            return `>${text}`;
        };

        let headerLine = `${renderHeaderSection('provider', constants.providerHeaderText(uiState.provider, uiState.providerOpen))} | `;
        headerLine += `${renderHeaderSection('model', constants.modelHeaderText(uiState.model, uiState.modelOpen))}`;
        fixedRows.push({ line: headerLine, kind: 'header' });

        if (uiState.providerOpen) {
            fixedRows.push({ line: `{blue-fg}┌── Select Provider ─────────────┐{/blue-fg}`, kind: 'content' });
            uiState.availableProviders.forEach((provider, index) => {
                const isSelected = provider === uiState.provider;
                const prefix = isSelected ? '{green-fg}> ' : '  ';
                const suffix = isSelected ? '{/green-fg}' : '';
                fixedRows.push({
                    line: `{blue-fg}│{/blue-fg}${prefix}${provider.padEnd(28)}${suffix}{blue-fg}│{/blue-fg}`,
                    kind: 'provider-item',
                    index,
                });
            });
            fixedRows.push({ line: `{blue-fg}└───────────────────────────────┘{/blue-fg}`, kind: 'content' });
        }

        if (uiState.modelOpen) {
            fixedRows.push({ line: `{blue-fg}┌── Select Model ────────────────┐{/blue-fg}`, kind: 'content' });
            uiState.availableModels.forEach((m, index) => {
                const isSelected = m === uiState.model;
                const prefix = isSelected ? '{green-fg}> ' : '  ';
                const suffix = isSelected ? '{/green-fg}' : '';
                fixedRows.push({
                    line: `{blue-fg}│{/blue-fg}${prefix}${m.padEnd(30)}${suffix}{blue-fg}│{/blue-fg}`,
                    kind: 'model-item',
                    index,
                });
            });
            fixedRows.push({ line: `{blue-fg}└────────────────────────────────┘{/blue-fg}`, kind: 'content' });
        }

        if (uiState.treeOpen && uiState.treeNodes && uiState.treeNodes.length > 0) {
            fixedRows.push({ line: `{blue-fg}┌── Session Tree ────────────────┐{/blue-fg}`, kind: 'content' });
            uiState.treeNodes.forEach((node, index) => {
                const isSelected = index === uiState.selectedTreeIdx;
                const activeMarker = isSelected ? '{yellow-fg}› {/yellow-fg}' : '  ';
                
                let line = `${activeMarker}{gray-fg}${node.prefix}{/gray-fg}${node.label}`;
                if (isSelected) {
                    line = `{gray-bg}${line}{/gray-bg}`;
                }
                fixedRows.push({
                    line,
                    kind: 'tree-item',
                    index,
                });
            });
            fixedRows.push({ line: `{blue-fg}└────────────────────────────────┘{/blue-fg}`, kind: 'content' });
        }

        fixedRows.push({ line: constants.labeledToggleText('Options', uiState.optionsOpen), kind: 'options-toggle' });
        if (uiState.optionsOpen) {
            const opts = uiState.options;
            constants.AICODER_OPTION_DEFINITIONS.forEach((option, index) => {
                const marker = index === uiState.selectedOptionIdx ? '{yellow-fg}>{/yellow-fg}' : ' ';
                if (option.key === 'reset') {
                    fixedRows.push({ line: `${marker} {gray-fg}${option.label}{/gray-fg}`, kind: 'option-item', index });
                    return;
                }

                const rawValue = opts[option.key];
                const value = typeof rawValue === 'number' && !Number.isInteger(rawValue)
                    ? rawValue.toFixed(1)
                    : String(rawValue);
                fixedRows.push({ line: `${marker} {gray-fg}${option.label.padEnd(14)}: ${value}{/gray-fg}`, kind: 'option-item', index });
            });
        }

        fixedRows.push({ line: '{gray-fg}' + '─'.repeat(contentWidth) + '{/gray-fg}', kind: 'content' });

        if (attachments.length > 0) {
            fixedRows.push({ line: constants.AICODER_ATTACHMENTS_LABEL, kind: 'content' });
            attachments.forEach(a => {
                const wrapped = TextUtils.wrapText(`  - ${path.basename(a.path)}`, contentWidth);
                wrapped.forEach(line => fixedRows.push({ line, kind: 'content' }));
            });
            fixedRows.push({ line: '', kind: 'content' });
        }

        const transcriptRows: AICoderViewRow[] = [];
        messages.forEach((m, messageIndex) => {
            if (m.role === 'assistant' && m.pending && m.awaitingResponse && !m.content.trim() && !(m.thinking ?? '').trim()) {
                transcriptRows.push(...AICoderViewBuilder.pendingProgressLine(m));
            }

            if (m.role === 'assistant' && typeof m.thinking === 'string' && m.thinking.trim()) {
                transcriptRows.push(...AICoderViewBuilder.appendMessageRows('THINKING', constants.AICODER_HIGHLIGHT_COLOR, m.thinking, contentWidth, !!m.pending && !m.content.trim()));
            }

            const roleColor = m.role === 'user' ? constants.AICODER_USER_COLOR : (m.role === 'assistant' ? constants.AICODER_ASSISTANT_COLOR : constants.AICODER_SYSTEM_COLOR);
            const messageRows = AICoderViewBuilder.appendMessageRows(
                m.role.toUpperCase(),
                roleColor,
                m.content,
                contentWidth,
                !!m.pending && !m.awaitingResponse && !!m.content.trim(),
            );
            if (messageRows.length > 0) {
                transcriptRows.push(...messageRows);
            }

            if (m.role === 'assistant' && m.metadata) {
                const metadataToggleLine = constants.metadataToggleText(!!m.metadataOpen);
                transcriptRows.push({
                    line: metadataToggleLine,
                    kind: 'metadata-toggle',
                    messageIndex,
                    plainText: AICoderViewBuilder.plainText(metadataToggleLine),
                });
                if (m.metadataOpen) {
                    const metadataViewLine = constants.metadataViewText(uiState.metadataParsed);
                    transcriptRows.push({
                        line: metadataViewLine,
                        kind: 'metadata-view-toggle',
                        messageIndex,
                        plainText: AICoderViewBuilder.plainText(metadataViewLine),
                    });
                    transcriptRows.push(...(
                        uiState.metadataParsed
                            ? AICoderViewBuilder.attachMessageIndex(AICoderViewBuilder.renderMetadataTable(m.metadata, contentWidth), messageIndex)
                            : AICoderViewBuilder.attachMessageIndex(AICoderViewBuilder.renderRawMetadata(m.metadata, contentWidth), messageIndex)
                    ));
                }
            }
        });

        transcriptRows.push(...AICoderViewBuilder.appendMessageRows('THINKING', constants.AICODER_HIGHLIGHT_COLOR, streamingThinkingText, contentWidth));
        if (streamingText) {
            transcriptRows.push(...AICoderViewBuilder.appendMessageRows('ASSISTANT', constants.AICODER_ASSISTANT_COLOR, streamingText, contentWidth, true));
        }

        const indexedTranscriptRows = transcriptRows.map((row, transcriptIndex) => ({
            ...row,
            transcriptIndex,
            plainText: row.plainText ?? AICoderViewBuilder.plainText(row.line),
        }));

        let activePromptPosition = 0;
        let queuedPromptPosition = 0;
        const queuedPromptRows = (uiState.queuedPrompts ?? []).flatMap(prompt => {
            if (prompt.status === 'active') {
                activePromptPosition += 1;
                return AICoderViewBuilder.renderQueuedPromptRows(prompt, activePromptPosition, contentWidth);
            }

            queuedPromptPosition += 1;
            return AICoderViewBuilder.renderQueuedPromptRows(prompt, queuedPromptPosition, contentWidth);
        });
        const slashCommandRows: AICoderViewRow[] = [];
        if (uiState.availableSlashCommands && uiState.availableSlashCommands.length > 0) {
            slashCommandRows.push({ line: `{blue-fg}┌── Commands ────────────────────┐{/blue-fg}`, kind: 'content' });
            uiState.availableSlashCommands.forEach((cmd, index) => {
                const isSelected = index === uiState.selectedSlashCommandIdx;
                const prefix = isSelected ? '{green-fg}> ' : '  ';
                const suffix = isSelected ? '{/green-fg}' : '';
                slashCommandRows.push({
                    line: `{blue-fg}│{/blue-fg}${prefix}${cmd.name.padEnd(10)} - ${(cmd.description.substring(0, 17)).padEnd(17)}${suffix}{blue-fg}│{/blue-fg}`,
                    kind: 'slash-command',
                    index,
                });
            });
            slashCommandRows.push({ line: `{blue-fg}└────────────────────────────────┘{/blue-fg}`, kind: 'content' });
        }

        const composerRows = [...queuedPromptRows, ...slashCommandRows, ...AICoderViewBuilder.renderComposerRows(draft, cursorCol, contentWidth, uiState)];
        const transcriptViewportHeight = Math.max(0, viewportHeight - fixedRows.length - composerRows.length);
        const maxTranscriptScroll = Math.max(0, indexedTranscriptRows.length - transcriptViewportHeight);
        const transcriptScroll = Math.max(0, Math.min(scrollIdx, maxTranscriptScroll));
        const transcriptSelection = AICoderViewBuilder.transcriptSelectionRange(uiState);
        const visibleTranscriptRows = indexedTranscriptRows
            .slice(transcriptScroll, transcriptScroll + transcriptViewportHeight)
            .map(row => {
                if (
                    !transcriptSelection
                    || typeof row.transcriptIndex !== 'number'
                    || row.transcriptIndex < transcriptSelection.start
                    || row.transcriptIndex > transcriptSelection.end
                ) {
                    return row;
                }

                return {
                    ...row,
                    line: AICoderViewBuilder.decorateSelection(row.plainText ?? ''),
                };
            });
        const spacerCount = Math.max(0, transcriptViewportHeight - visibleTranscriptRows.length);
        const rows = [
            ...fixedRows,
            ...visibleTranscriptRows,
            ...Array.from({ length: spacerCount }, () => ({ line: '', kind: 'spacer' as const })),
            ...composerRows,
        ];

        return {
            rows,
            fixedRows,
            transcriptRows: indexedTranscriptRows,
            composerRows,
            transcriptViewportHeight,
            transcriptScroll,
        };
    }

    static buildRows(
        messages: AICoderMessage[], attachments: Attachment[], draft: string, streamingText: string,
        streamingThinkingText: string, innerWidth: number, scrollIdx: number, cursorCol: number,
        uiState: AICoderViewState, viewportHeight: number = constants.AICODER_DEFAULT_VIEWPORT_HEIGHT,
    ): AICoderViewRow[] {
        return AICoderViewBuilder.buildLayout(
            messages, attachments, draft, streamingText, streamingThinkingText,
            innerWidth, scrollIdx, cursorCol, uiState, viewportHeight,
        ).rows;
    }

    static renderLines(
        messages: AICoderMessage[], attachments: Attachment[], draft: string, streamingText: string,
        streamingThinkingText: string, innerWidth: number, scrollIdx: number, cursorCol: number,
        uiState: AICoderViewState, viewportHeight: number = constants.AICODER_DEFAULT_VIEWPORT_HEIGHT,
    ): string[] {
        const rows = AICoderViewBuilder.buildRows(
            messages, attachments, draft, streamingText, streamingThinkingText,
            innerWidth, scrollIdx, cursorCol, uiState, viewportHeight,
        );

        return rows.map((row, index) => {
            const marker = index === uiState.selectedRow && row.kind !== 'spacer' ? '{yellow-fg}> {/yellow-fg}' : '  ';
            return `${marker}${row.line}`;
        });
    }
}

export { ExplorerViewBuilder } from '../../../plugin-explorer-view-builder/view-builder.js';
export { GitViewBuilder } from '../../../git/view/view-builder.js';
