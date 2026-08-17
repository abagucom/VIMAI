import * as constants from '../core/aicoder.constants.js';
import { AICoderMessage, AICoderQueuedPrompt, AICoderViewRow, AICoderViewState } from '../core/aicoder.types.js';
import { TextUtils } from '../tools/view/text-utils.js';

export function plainText(line: string): string {
    return line.replace(/\{[^}]+\}/g, '');
}

export function attachMessageIndex(rows: AICoderViewRow[], messageIndex: number): AICoderViewRow[] {
    return rows.map(row => ({ ...row, messageIndex }));
}

export function promptSelectionRange(uiState: AICoderViewState): { start: number; end: number } | null {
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

export function transcriptSelectionRange(uiState: AICoderViewState): { start: number; end: number } | null {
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

export function decorateSelection(text: string): string {
    return `{${constants.AICODER_SELECTION_FOREGROUND_COLOR}-fg}{${constants.AICODER_SELECTION_BACKGROUND_COLOR}-bg}${text}{/${constants.AICODER_SELECTION_BACKGROUND_COLOR}-bg}{/${constants.AICODER_SELECTION_FOREGROUND_COLOR}-fg}`;
}

export function decorateComposerLine(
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

export function renderPromptBoxRows(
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
            ? decorateComposerLine(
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

export function renderComposerRows(
    draft: string,
    cursorCol: number,
    contentWidth: number,
    uiState: AICoderViewState,
): AICoderViewRow[] {
    const selectionRange = promptSelectionRange(uiState);
    return renderPromptBoxRows(
        draft,
        constants.AICODER_COMPOSER_LABEL,
        'prompt',
        contentWidth,
        cursorCol,
        selectionRange?.start ?? null,
        selectionRange?.end ?? null,
    );
}

export function renderQueuedPromptRows(prompt: AICoderQueuedPrompt, position: number, contentWidth: number): AICoderViewRow[] {
    return renderPromptBoxRows(
        prompt.content,
        constants.queuedPromptHeaderText(position, prompt.attachments.length, prompt.status ?? 'queued'),
        'queued-prompt',
        contentWidth,
        null,
        null,
        null,
    );
}

export function renderRawMetadata(metadata: NonNullable<AICoderMessage['metadata']>, contentWidth: number): AICoderViewRow[] {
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

export function pendingProgressLine(message: AICoderMessage): AICoderViewRow[] {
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

export function appendMessageRows(label: string, color: string, text: string, contentWidth: number, pending: boolean = false): AICoderViewRow[] {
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

export function formatMetadataValue(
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

export function renderMetadataTable(metadata: NonNullable<AICoderMessage['metadata']>, contentWidth: number): AICoderViewRow[] {
    const entries = constants.AICODER_METADATA_FIELDS.reduce<Array<{ label: string; value: string }>>((result, field) => {
        const value = formatMetadataValue(field.key, metadata);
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
