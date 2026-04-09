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
        innerWidth: number,
        scrollIdx: number,
        cursorCol: number,
        uiState?: {
            model: string;
            options: any;
            modelOpen: boolean;
            optionsOpen: boolean;
            providerOpen: boolean;
        }
    ): string[] {
        const lines: string[] = [];
        const width = Math.max(innerWidth, 10);

        // Header with Menu
        if (uiState) {
            let headerMenu = `{blue-fg}${constants.AICODER_HEADER}{/blue-fg} | `;
            headerMenu += `Model: {yellow-fg}${uiState.model}{/yellow-fg} | `;
            headerMenu += `Options: {yellow-fg}${uiState.optionsOpen ? '[-]' : '[+]'}{/yellow-fg}`;
            lines.push(headerMenu);

            if (uiState.optionsOpen) {
                lines.push(`  {gray-fg}temp: ${uiState.options.temperature}{/gray-fg}`);
                lines.push(`  {gray-fg}top_p: ${uiState.options.top_p}{/gray-fg}`);
            }
        } else {
            lines.push(`{blue-fg}${constants.AICODER_HEADER}{/blue-fg}`);
        }
        
        lines.push('');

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
        messages.forEach(m => {
            const roleColor = m.role === 'user' ? constants.AICODER_USER_COLOR : (m.role === 'assistant' ? constants.AICODER_ASSISTANT_COLOR : constants.AICODER_SYSTEM_COLOR);
            const prefix = `{${roleColor}-fg}${m.role.toUpperCase()}:{/${roleColor}-fg} `;
            const wrapped = TextUtils.wrapText(m.content, width - (m.role.length + 2));
            
            if (wrapped.length > 0) {
                lines.push(`${prefix}${wrapped[0]}`);
                for (let i = 1; i < wrapped.length; i++) {
                    lines.push(' '.repeat(m.role.length + 2) + wrapped[i]);
                }
            }
        });

        // Streaming
        if (streamingText) {
            const prefix = `{${constants.AICODER_ASSISTANT_COLOR}-fg}ASSISTANT:{/${constants.AICODER_ASSISTANT_COLOR}-fg} `;
            const wrapped = TextUtils.wrapText(streamingText, width - 11);
            if (wrapped.length > 0) {
                lines.push(`${prefix}${wrapped[0]}`);
                for (let i = 1; i < wrapped.length; i++) {
                    lines.push('           ' + wrapped[i]);
                }
            }
            lines[lines.length - 1] += ' {blink}█{/blink}';
        }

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

        lines.push(`{${constants.AICODER_SYSTEM_COLOR}-fg}${constants.AICODER_HINT}{/${constants.AICODER_SYSTEM_COLOR}-fg}`);

        return lines;
    }
}
