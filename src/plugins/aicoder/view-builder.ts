import * as path from 'path';
import * as constants from './aicoder.constants.js';
import { Attachment } from './aicoder.types.js';

export class AICoderViewBuilder {
    static renderLines(
        messages: any[], 
        attachments: Attachment[], 
        draft: string, 
        streamingText: string,
        innerWidth: number
    ): string[] {
        const lines: string[] = [];
        lines.push(`{blue-fg}${constants.AICODER_HEADER}{/blue-fg}`);
        
        if (attachments.length > 0) {
            lines.push(constants.AICODER_ATTACHMENTS_LABEL);
            attachments.forEach(a => lines.push(`  - ${path.basename(a.path)}`));
            lines.push('');
        }

        lines.push(constants.AICODER_TRANSCRIPT_HEADER);
        messages.forEach(m => {
            const roleColor = m.role === 'user' ? constants.AICODER_USER_COLOR : (m.role === 'assistant' ? constants.AICODER_ASSISTANT_COLOR : constants.AICODER_SYSTEM_COLOR);
            lines.push(`{${roleColor}-fg}${m.role.toUpperCase()}:{/${roleColor}-fg} ${m.content}`);
        });

        if (streamingText) {
            lines.push(`{${constants.AICODER_ASSISTANT_COLOR}-fg}ASSISTANT:{/${constants.AICODER_ASSISTANT_COLOR}-fg} ${streamingText}_`);
        }

        lines.push('');
        lines.push(`${constants.AICODER_DRAFT_PREFIX}${draft}_`);
        lines.push(`{${constants.AICODER_SYSTEM_COLOR}-fg}${constants.AICODER_HINT}{/${constants.AICODER_SYSTEM_COLOR}-fg}`);

        return lines;
    }
}
