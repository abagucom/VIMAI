import * as path from 'path';
import * as constants from './aicoder.constants.js';
import { AICoderHeaderSection, AICoderMessage, AICoderOptions, Attachment } from './aicoder.types.js';
import { TextUtils } from './text_utils.js';

export class AICoderViewBuilder {
    static renderLines(
        messages: AICoderMessage[],
        attachments: Attachment[],
        draft: string,
        streamingText: string,
        streamingThinkingText: string,
        innerWidth: number,
        scrollIdx: number,
        cursorCol: number,
        uiState: {
            provider: string;
            availableProviders: string[];
            model: string;
            options: AICoderOptions;
            modelOpen: boolean;
            optionsOpen: boolean;
            selectedOptionIdx: number;
            providerOpen: boolean;
            availableModels: string[];
            markdownParsed: boolean;
            selectedHeaderSection: AICoderHeaderSection;
            selectedRow: number;
        }
    ): string[] {
        const lines: string[] = [];
        const contentWidth = Math.max(innerWidth - constants.AICODER_ROW_MARKER_WIDTH, 8);
        const isHeaderSelected = uiState.selectedRow === 0;
        const appendMessageLines = (label: string, color: string, text: string, pending: boolean = false): string[] => {
            if (!text) {
                return pending ? [`{${color}-fg}${label}:{/${color}-fg} {blink}█{/blink}`] : [];
            }

            const prefix = `{${color}-fg}${label}:{/${color}-fg} `;
            const wrapped = TextUtils.wrapText(text, contentWidth - (label.length + 2));
            if (wrapped.length === 0) {
                return pending ? [`${prefix}{blink}█{/blink}`] : [];
            }

            const block = [`${prefix}${wrapped[0]}`];
            for (let index = 1; index < wrapped.length; index += 1) {
                block.push(' '.repeat(label.length + 2) + wrapped[index]);
            }

            if (pending) {
                block[block.length - 1] += ' {blink}█{/blink}';
            }

            return block;
        };
        const withRowMarker = (line: string, row: number): string => {
            const marker = row === uiState.selectedRow
                ? '{yellow-fg}> {/yellow-fg}'
                : '  ';

            return `${marker}${line}`;
        };
        const renderHeaderSection = (section: AICoderHeaderSection, text: string): string => {
            if (!isHeaderSelected || uiState.selectedHeaderSection !== section) {
                return text;
            }

            return `{black-fg}{yellow-bg}${text}{/yellow-bg}{/black-fg}`;
        };

        // Header with Interactive Menus
        let headerLine = `{blue-fg}${constants.AICODER_HEADER}{/blue-fg} | `;
        headerLine += `${renderHeaderSection('provider', `Provider: ${uiState.provider}`)} | `;
        headerLine += `${renderHeaderSection('model', `Model: ${uiState.model}`)} | `;
        headerLine += `${renderHeaderSection('view', `View: ${uiState.markdownParsed ? 'Parsed' : 'Raw'}`)}`;
        lines.push(headerLine);

        if (uiState.providerOpen) {
            lines.push(`{blue-fg}┌── Select Provider ─────────────┐{/blue-fg}`);
            uiState.availableProviders.forEach(provider => {
                const isSelected = provider === uiState.provider;
                const prefix = isSelected ? '{green-fg}> ' : '  ';
                const suffix = isSelected ? '{/green-fg}' : '';
                lines.push(`{blue-fg}│{/blue-fg}${prefix}${provider.padEnd(28)}${suffix}{blue-fg}│{/blue-fg}`);
            });
            lines.push(`{blue-fg}└───────────────────────────────┘{/blue-fg}`);
        }

        // Model selection dropdown
        if (uiState.modelOpen) {
            lines.push(`{blue-fg}┌── Select Model ────────────────┐{/blue-fg}`);
            uiState.availableModels.forEach(m => {
                const isSelected = m === uiState.model;
                const prefix = isSelected ? '{green-fg}> ' : '  ';
                const suffix = isSelected ? '{/green-fg}' : '';
                lines.push(`{blue-fg}│{/blue-fg}${prefix}${m.padEnd(30)}${suffix}{blue-fg}│{/blue-fg}`);
            });
            lines.push(`{blue-fg}└────────────────────────────────┘{/blue-fg}`);
        }

        // Options details
        lines.push(`Options: {yellow-fg}${uiState.optionsOpen ? '[-]' : '[+]'}{/yellow-fg}`);
        if (uiState.optionsOpen) {
            const opts = uiState.options;
            constants.AICODER_OPTION_DEFINITIONS.forEach((option, index) => {
                const marker = index === uiState.selectedOptionIdx ? '{yellow-fg}>{/yellow-fg}' : ' ';
                if (option.key === 'reset') {
                    lines.push(`${marker} {gray-fg}${option.label}{/gray-fg}`);
                    return;
                }

                const rawValue = opts[option.key];
                const value = typeof rawValue === 'number' && !Number.isInteger(rawValue)
                    ? rawValue.toFixed(1)
                    : String(rawValue);
                lines.push(`${marker} {gray-fg}${option.label.padEnd(14)}: ${value}{/gray-fg}`);
            });
        }

        lines.push('{gray-fg}' + '─'.repeat(contentWidth) + '{/gray-fg}');

        // Attachments
        if (attachments.length > 0) {
            lines.push(constants.AICODER_ATTACHMENTS_LABEL);
            attachments.forEach(a => {
                const wrapped = TextUtils.wrapText(`  - ${path.basename(a.path)}`, contentWidth);
                lines.push(...wrapped);
            });
            lines.push('');
        }

        // Transcript
        lines.push(constants.AICODER_TRANSCRIPT_HEADER);
        const transcriptLines: string[] = [];
        messages.forEach(m => {
            if (m.role === 'assistant' && typeof m.thinking === 'string' && m.thinking.trim()) {
                transcriptLines.push(...appendMessageLines('THINKING', constants.AICODER_HIGHLIGHT_COLOR, m.thinking, !!m.pending && !m.content.trim()));
            }

            const roleColor = m.role === 'user' ? constants.AICODER_USER_COLOR : (m.role === 'assistant' ? constants.AICODER_ASSISTANT_COLOR : constants.AICODER_SYSTEM_COLOR);
            const messageLines = appendMessageLines(m.role.toUpperCase(), roleColor, m.content, !!m.pending);
            if (messageLines.length > 0) {
                transcriptLines.push(...messageLines);
            }
        });

        // Streaming
        transcriptLines.push(...appendMessageLines('THINKING', constants.AICODER_HIGHLIGHT_COLOR, streamingThinkingText));
        if (streamingText) {
            transcriptLines.push(...appendMessageLines('ASSISTANT', constants.AICODER_ASSISTANT_COLOR, streamingText, true));
        }

        // Apply scroll logic to transcript
        const visibleTranscript = transcriptLines.slice(scrollIdx);
        lines.push(...visibleTranscript);

        lines.push('');

        // Draft with Virtual Cursor
        const promptPrefix = constants.AICODER_DRAFT_PREFIX;
        const draftLines = TextUtils.wrapText(promptPrefix + draft, contentWidth);
        const { line: vLine, col: vCol } = TextUtils.getWrappedCursor(draft, cursorCol, contentWidth, promptPrefix);

        draftLines.forEach((l, i) => {
            if (i === vLine) {
                const before = l.substring(0, vCol);
                const after = l.substring(vCol);
                lines.push(`${before}┃${after}`);
            } else {
                lines.push(l);
            }
        });

        return lines.map((line, row) => withRowMarker(line, row));
    }
}
