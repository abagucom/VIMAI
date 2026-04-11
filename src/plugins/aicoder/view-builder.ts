import * as path from 'path';
import * as constants from './aicoder.constants.js';
import { Attachment } from './aicoder.types.js';
import { TextUtils } from './text_utils.js';

export class AICoderViewBuilder {
    static renderLines(
        messages: any[],
        attachments: Attachment[],
        draft: string,
        streamingText: string,
        streamingThinkingText: string,
        innerWidth: number,
        scrollIdx: number,
        cursorCol: number,
        uiState: {
            model: string;
            options: any;
            modelOpen: boolean;
            optionsOpen: boolean;
            selectedOptionIdx: number;
            providerOpen: boolean;
            availableModels: string[];
            markdownParsed: boolean;
        }
    ): string[] {
        const lines: string[] = [];
        const width = Math.max(innerWidth, 10);
        const appendStreamingLines = (label: string, color: string, text: string): string[] => {
            if (!text) {
                return [];
            }

            const prefix = `{${color}-fg}${label}:{/${color}-fg} `;
            const wrapped = TextUtils.wrapText(text, width - (label.length + 2));
            if (wrapped.length === 0) {
                return [];
            }

            const block = [`${prefix}${wrapped[0]}`];
            for (let index = 1; index < wrapped.length; index += 1) {
                block.push(' '.repeat(label.length + 2) + wrapped[index]);
            }

            return block;
        };

        // Header with Interactive Menus
        let headerLine = `{blue-fg}${constants.AICODER_HEADER}{/blue-fg} | `;
        headerLine += `Provider: {yellow-fg}Ollama{/yellow-fg} | `;
        headerLine += `Model: {yellow-fg}${uiState.model}{/yellow-fg} | `;
        headerLine += `View: {yellow-fg}${uiState.markdownParsed ? 'Parsed' : 'Raw'}{/yellow-fg}`;
        lines.push(headerLine);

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
                const rawValue = opts[option.key];
                const value = typeof rawValue === 'number' && !Number.isInteger(rawValue)
                    ? rawValue.toFixed(1)
                    : String(rawValue);
                lines.push(`${marker} {gray-fg}${option.label.padEnd(14)}: ${value}{/gray-fg}`);
            });
        }

        lines.push('{gray-fg}' + '─'.repeat(width) + '{/gray-fg}');

        // Attachments
        if (attachments.length > 0) {
            lines.push(constants.AICODER_ATTACHMENTS_LABEL);
            attachments.forEach(a => {
                const wrapped = TextUtils.wrapText(`  - ${path.basename(a.path)}`, width);
                lines.push(...wrapped);
            });
            lines.push('');
        }

        // Transcript
        lines.push(constants.AICODER_TRANSCRIPT_HEADER);
        const transcriptLines: string[] = [];
        messages.forEach(m => {
            if (m.role === 'assistant' && typeof m.thinking === 'string' && m.thinking.trim()) {
                transcriptLines.push(...appendStreamingLines('THINKING', constants.AICODER_HIGHLIGHT_COLOR, m.thinking));
            }

            const roleColor = m.role === 'user' ? constants.AICODER_USER_COLOR : (m.role === 'assistant' ? constants.AICODER_ASSISTANT_COLOR : constants.AICODER_SYSTEM_COLOR);
            const prefix = `{${roleColor}-fg}${m.role.toUpperCase()}:{/${roleColor}-fg} `;
            const wrapped = TextUtils.wrapText(m.content, width - (m.role.length + 2));

            if (wrapped.length > 0) {
                transcriptLines.push(`${prefix}${wrapped[0]}`);
                for (let i = 1; i < wrapped.length; i++) {
                    transcriptLines.push(' '.repeat(m.role.length + 2) + wrapped[i]);
                }
            }
        });

        // Streaming
        transcriptLines.push(...appendStreamingLines('THINKING', constants.AICODER_HIGHLIGHT_COLOR, streamingThinkingText));
        if (streamingText) {
            transcriptLines.push(...appendStreamingLines('ASSISTANT', constants.AICODER_ASSISTANT_COLOR, streamingText));
        }

        if ((streamingThinkingText || streamingText) && transcriptLines.length > 0) {
            transcriptLines[transcriptLines.length - 1] += ' {blink}█{/blink}';
        }

        // Apply scroll logic to transcript
        const visibleTranscript = transcriptLines.slice(scrollIdx);
        lines.push(...visibleTranscript);

        lines.push('');

        // Draft with Virtual Cursor
        const promptPrefix = constants.AICODER_DRAFT_PREFIX;
        const draftLines = TextUtils.wrapText(promptPrefix + draft, width);
        const { line: vLine, col: vCol } = TextUtils.getWrappedCursor(draft, cursorCol, width, promptPrefix);

        draftLines.forEach((l, i) => {
            if (i === vLine) {
                const before = l.substring(0, vCol);
                const after = l.substring(vCol);
                lines.push(`${before}┃${after}`);
            } else {
                lines.push(l);
            }
        });

        return lines;
    }
}
