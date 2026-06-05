import * as path from 'path';
import * as constants from './aicoder.constants.js';
import { AICoderHeaderSection, AICoderMessage, AICoderQueuedPrompt, AICoderViewLayout, AICoderViewRow, AICoderViewState, Attachment } from './aicoder.types.js';
import { TextUtils } from './text_utils.js';

export class AICoderViewBuilder {
    private static plainText(line: string): string {
        return line.replace(/\{[^}]+\}/g, '');
    }

    private static attachMessageIndex(rows: AICoderViewRow[], messageIndex: number): AICoderViewRow[] {
        return rows.map(row => ({ ...row, messageIndex }));
    }

    private static promptSelectionRange(uiState: AICoderViewState): { start: number; end: number } | null {
        if (
            typeof uiState.promptSelectionStart !== 'number'
            || typeof uiState.promptSelectionEnd !== 'number'
            || uiState.promptSelectionStart === uiState.promptSelectionEnd
        ) {
            return null;
        }

        return {
            start: Math.min(uiState.promptSelectionStart, uiState.promptSelectionEnd),
            end: Math.max(uiState.promptSelectionStart, uiState.promptSelectionEnd),
        };
    }

    private static transcriptSelectionRange(uiState: AICoderViewState): { start: number; end: number } | null {
        if (
            typeof uiState.transcriptSelectionStartRow !== 'number'
            || typeof uiState.transcriptSelectionEndRow !== 'number'
        ) {
            return null;
        }

        return {
            start: Math.min(uiState.transcriptSelectionStartRow, uiState.transcriptSelectionEndRow),
            end: Math.max(uiState.transcriptSelectionStartRow, uiState.transcriptSelectionEndRow),
        };
    }

    private static decorateSelection(text: string): string {
        return `{${constants.AICODER_SELECTION_FOREGROUND_COLOR}-fg}{${constants.AICODER_SELECTION_BACKGROUND_COLOR}-bg}${text}{/${constants.AICODER_SELECTION_BACKGROUND_COLOR}-bg}{/${constants.AICODER_SELECTION_FOREGROUND_COLOR}-fg}`;
    }

    private static decorateComposerLine(
        text: string,
        composerWidth: number,
        cursorColumn: number | null,
        selectionStart: number | null,
        selectionEnd: number | null,
    ): string {
        if (typeof selectionStart === 'number' && typeof selectionEnd === 'number' && selectionEnd > selectionStart) {
            const before = text.slice(0, selectionStart);
            const selected = text.slice(selectionStart, selectionEnd);
            const after = text.slice(selectionEnd);
            return `${before}{${constants.AICODER_SELECTION_FOREGROUND_COLOR}-fg}{${constants.AICODER_SELECTION_BACKGROUND_COLOR}-bg}${selected}{/${constants.AICODER_SELECTION_BACKGROUND_COLOR}-bg}{/${constants.AICODER_SELECTION_FOREGROUND_COLOR}-fg}${after}${' '.repeat(Math.max(0, composerWidth - text.length))}`;
        }

        if (typeof cursorColumn === 'number') {
            return `${text.slice(0, cursorColumn)}┃${text.slice(cursorColumn)}`.padEnd(composerWidth);
        }

        return text.padEnd(composerWidth);
    }

    private static renderPromptBoxRows(
        text: string,
        label: string,
        kind: 'prompt' | 'queued-prompt',
        contentWidth: number,
        cursorCol: number | null,
        selectionStart: number | null,
        selectionEnd: number | null,
    ): AICoderViewRow[] {
        const composerWidth = Math.max(contentWidth - 4, 1);
        const headerLabelBase = ` ${label} `;
        const wrappedText = TextUtils.wrapTextWithOffsets(text, composerWidth);
        const cursor = cursorCol === null
            ? { line: 0, col: 0 }
            : TextUtils.getWrappedCursor(text, cursorCol, composerWidth);
        const visibleLineCount = Math.max(1, Math.min(constants.AICODER_COMPOSER_MAX_VISIBLE_LINES, wrappedText.length));
        const maxStartLine = Math.max(0, wrappedText.length - visibleLineCount);
        const visibleStartLine = cursorCol === null
            ? 0
            : Math.max(0, Math.min(maxStartLine, cursor.line - visibleLineCount + 1));
        const visibleEndLine = Math.min(wrappedText.length, visibleStartLine + visibleLineCount);
        const scrollLabel = wrappedText.length > visibleLineCount
            ? ` ${visibleStartLine + 1}-${visibleEndLine}/${wrappedText.length} `
            : '';
        const headerLabel = `${headerLabelBase}${scrollLabel}`;
        const topBorderFill = '─'.repeat(Math.max(0, composerWidth + 2 - headerLabel.length));
        const rows: AICoderViewRow[] = [
            {
                line: `{${constants.AICODER_SYSTEM_COLOR}-fg}┌${headerLabel}${topBorderFill}┐{/${constants.AICODER_SYSTEM_COLOR}-fg}`,
                kind,
                plainText: `┌${headerLabel}${topBorderFill}┐`,
            },
        ];

        wrappedText.slice(visibleStartLine, visibleEndLine).forEach((segment, visibleIndex) => {
            const absoluteLineIndex = visibleStartLine + visibleIndex;
            const localSelectionStart = selectionStart === null
                ? null
                : Math.max(0, Math.min(segment.text.length, selectionStart - segment.start));
            const localSelectionEnd = selectionEnd === null
                ? null
                : Math.max(0, Math.min(segment.text.length, selectionEnd - segment.start));
            const hasSelection = typeof localSelectionStart === 'number'
                && typeof localSelectionEnd === 'number'
                && localSelectionEnd > localSelectionStart;
            const content = kind === 'prompt'
                ? AICoderViewBuilder.decorateComposerLine(
                    segment.text,
                    composerWidth,
                    selectionStart === null && selectionEnd === null && absoluteLineIndex === cursor.line ? cursor.col : null,
                    hasSelection ? localSelectionStart : null,
                    hasSelection ? localSelectionEnd : null,
                )
                : segment.text.padEnd(composerWidth);
            rows.push({
                line: `{${constants.AICODER_SYSTEM_COLOR}-fg}│{/${constants.AICODER_SYSTEM_COLOR}-fg} ${content} {${constants.AICODER_SYSTEM_COLOR}-fg}│{/${constants.AICODER_SYSTEM_COLOR}-fg}`,
                kind,
                plainText: `│ ${segment.text.padEnd(composerWidth)} │`,
                textStart: segment.start,
                textEnd: segment.end,
            });
        });

        return rows;
    }

    private static renderComposerRows(
        draft: string,
        cursorCol: number,
        contentWidth: number,
        uiState: AICoderViewState,
    ): AICoderViewRow[] {
        const selectionRange = AICoderViewBuilder.promptSelectionRange(uiState);
        return AICoderViewBuilder.renderPromptBoxRows(
            draft,
            constants.AICODER_COMPOSER_LABEL,
            'prompt',
            contentWidth,
            cursorCol,
            selectionRange?.start ?? null,
            selectionRange?.end ?? null,
        );
    }

    private static renderQueuedPromptRows(prompt: AICoderQueuedPrompt, position: number, contentWidth: number): AICoderViewRow[] {
        return AICoderViewBuilder.renderPromptBoxRows(
            prompt.content,
            constants.queuedPromptHeaderText(position, prompt.attachments.length, prompt.status ?? 'queued'),
            'queued-prompt',
            contentWidth,
            null,
            null,
            null,
        );
    }

    private static renderRawMetadata(metadata: NonNullable<AICoderMessage['metadata']>, contentWidth: number): AICoderViewRow[] {
        const raw = JSON.stringify(metadata, null, 2);
        if (!raw) {
            return [];
        }

        return raw
            .split('\n')
            .flatMap(line => TextUtils.wrapText(line, contentWidth).map(segment => ({
                line: `{gray-fg}${segment}{/gray-fg}`,
                kind: 'content' as const,
                plainText: segment,
            })));
    }

    private static pendingProgressLine(message: AICoderMessage): AICoderViewRow[] {
        const startedAt = typeof message.requestStartedAt === 'number' ? message.requestStartedAt : Date.now();
        const elapsedSeconds = Math.max(0, (Date.now() - startedAt) / 1000).toFixed(1);
        const frameIndex = typeof message.pendingStatusFrame === 'number'
            ? message.pendingStatusFrame % constants.AICODER_PROGRESS_FRAMES.length
            : 0;
        const frame = constants.AICODER_PROGRESS_FRAMES[frameIndex] ?? constants.AICODER_PROGRESS_FRAMES[0];

        return [{
            line: `{${constants.AICODER_HIGHLIGHT_COLOR}-fg}STATUS:{/${constants.AICODER_HIGHLIGHT_COLOR}-fg} ${constants.AICODER_REQUEST_PROGRESS_LABEL} ${elapsedSeconds}s ${frame}`,
            kind: 'content',
            plainText: `STATUS: ${constants.AICODER_REQUEST_PROGRESS_LABEL} ${elapsedSeconds}s ${frame}`,
        }];
    }

    private static appendMessageRows(label: string, color: string, text: string, contentWidth: number, pending: boolean = false): AICoderViewRow[] {
        if (!text) {
            return pending
                ? [{ line: `{${color}-fg}${label}:{/${color}-fg} {blink}█{/blink}`, kind: 'content', plainText: `${label}: █` }]
                : [];
        }

        const prefix = `{${color}-fg}${label}:{/${color}-fg} `;
        const wrapped = TextUtils.wrapText(text, contentWidth - (label.length + 2));
        if (wrapped.length === 0) {
            return pending ? [{ line: `${prefix}{blink}█{/blink}`, kind: 'content' }] : [];
        }

        const rows: AICoderViewRow[] = [{ line: `${prefix}${wrapped[0]}`, kind: 'content', plainText: `${label}: ${wrapped[0]}` }];
        for (let index = 1; index < wrapped.length; index += 1) {
            rows.push({ line: ' '.repeat(label.length + 2) + wrapped[index], kind: 'content', plainText: ' '.repeat(label.length + 2) + wrapped[index] });
        }

        if (pending) {
            rows[rows.length - 1].line += ' {blink}█{/blink}';
            rows[rows.length - 1].plainText = `${rows[rows.length - 1].plainText ?? ''} █`;
        }

        return rows;
    }

    private static formatMetadataValue(
        key: (typeof constants.AICODER_METADATA_FIELDS)[number]['key'],
        metadata: NonNullable<AICoderMessage['metadata']>,
    ): string | null {
        const rawValue = metadata[key];
        if (rawValue === undefined) {
            return null;
        }

        switch (key) {
            case 'total_duration':
            case 'load_duration':
            case 'prompt_eval_duration':
            case 'eval_duration':
                return `${(Number(rawValue) / constants.AICODER_NANOSECONDS_PER_MILLISECOND).toFixed(2)} ms`;
            case 'done':
                return rawValue ? 'true' : 'false';
            default:
                return String(rawValue);
        }
    }

    private static renderMetadataTable(metadata: NonNullable<AICoderMessage['metadata']>, contentWidth: number): AICoderViewRow[] {
        const entries = constants.AICODER_METADATA_FIELDS.reduce<Array<{ label: string; value: string }>>((result, field) => {
            const value = AICoderViewBuilder.formatMetadataValue(field.key, metadata);
            if (typeof value === 'string' && value.length > 0) {
                result.push({ label: field.label, value });
            }

            return result;
        }, []);

        if (entries.length === 0) {
            return [];
        }

        const labelWidth = Math.max(
            constants.AICODER_METADATA_FIELD_LABEL.length,
            ...entries.map(entry => entry.label.length),
        );
        const valueWidth = Math.max(constants.AICODER_METADATA_VALUE_LABEL.length, contentWidth - labelWidth - 7);
        const horizontalLabel = '─'.repeat(labelWidth + 2);
        const horizontalValue = '─'.repeat(valueWidth + 2);
        const rows: AICoderViewRow[] = [
            { line: `{gray-fg}┌${horizontalLabel}┬${horizontalValue}┐{/gray-fg}`, kind: 'content', plainText: `┌${horizontalLabel}┬${horizontalValue}┐` },
            {
                line: `{gray-fg}│{/gray-fg} ${constants.AICODER_METADATA_FIELD_LABEL.padEnd(labelWidth)} {gray-fg}│{/gray-fg} ${constants.AICODER_METADATA_VALUE_LABEL.padEnd(valueWidth)} {gray-fg}│{/gray-fg}`,
                kind: 'content',
                plainText: `│ ${constants.AICODER_METADATA_FIELD_LABEL.padEnd(labelWidth)} │ ${constants.AICODER_METADATA_VALUE_LABEL.padEnd(valueWidth)} │`,
            },
            { line: `{gray-fg}├${horizontalLabel}┼${horizontalValue}┤{/gray-fg}`, kind: 'content', plainText: `├${horizontalLabel}┼${horizontalValue}┤` },
        ];

        entries.forEach(entry => {
            const wrappedValue = TextUtils.wrapText(entry.value, valueWidth);
            rows.push({
                line: `{gray-fg}│{/gray-fg} ${entry.label.padEnd(labelWidth)} {gray-fg}│{/gray-fg} ${(wrappedValue[0] || '').padEnd(valueWidth)} {gray-fg}│{/gray-fg}`,
                kind: 'content',
                plainText: `│ ${entry.label.padEnd(labelWidth)} │ ${(wrappedValue[0] || '').padEnd(valueWidth)} │`,
            });

            for (let index = 1; index < wrappedValue.length; index += 1) {
                rows.push({
                    line: `{gray-fg}│{/gray-fg} ${' '.repeat(labelWidth)} {gray-fg}│{/gray-fg} ${wrappedValue[index].padEnd(valueWidth)} {gray-fg}│{/gray-fg}`,
                    kind: 'content',
                    plainText: `│ ${' '.repeat(labelWidth)} │ ${wrappedValue[index].padEnd(valueWidth)} │`,
                });
            }
        });

        rows.push({ line: `{gray-fg}└${horizontalLabel}┴${horizontalValue}┘{/gray-fg}`, kind: 'content', plainText: `└${horizontalLabel}┴${horizontalValue}┘` });
        return rows;
    }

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
    ): AICoderViewRow[] {
        return AICoderViewBuilder.buildLayout(
            messages,
            attachments,
            draft,
            streamingText,
            streamingThinkingText,
            innerWidth,
            scrollIdx,
            cursorCol,
            uiState,
            viewportHeight,
        ).rows;
    }

    static renderLines(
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
    ): string[] {
        const rows = AICoderViewBuilder.buildRows(
            messages,
            attachments,
            draft,
            streamingText,
            streamingThinkingText,
            innerWidth,
            scrollIdx,
            cursorCol,
            uiState,
            viewportHeight,
        );

        return rows.map((row, index) => {
            const marker = index === uiState.selectedRow && row.kind !== 'spacer'
                ? '{yellow-fg}> {/yellow-fg}'
                : '  ';

            return `${marker}${row.line}`;
        });
    }
}
