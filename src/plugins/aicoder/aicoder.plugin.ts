import { SidebarPlugin, SidebarCommand, SidebarCommandType } from '../../core/plugins.js';
import { Config } from '../../core/config.js';
import { Rect } from '../../core/layout.js';
import { AICoderService } from './aicoder.service.js';
import { AICoderViewBuilder } from './view-builder.js';
import { Attachment } from './aicoder.types.js';
import * as constants from './aicoder.constants.js';

export class AICoderPlugin implements SidebarPlugin {
    id = constants.AICODER_SIDEBAR_PLUGIN_ID;
    label = 'aicoder';
    private service: AICoderService;
    private messages: any[] = [];
    private draft: string = '';
    private streamingText: string = '';
    private attachments: Attachment[] = [];

    constructor() {
        this.service = new AICoderService();
    }

    commandLabel() { return 'aicoder'; }

    renderLines(innerWidth: number): string[] {
        return AICoderViewBuilder.renderLines(
            this.messages, 
            this.attachments, 
            this.draft, 
            this.streamingText, 
            innerWidth
        );
    }

    async handleKey(ch: string, key: any, config: Config): Promise<SidebarCommand[]> {
        if (key.name === 'enter') {
            await this.sendMessage();
        } else if (key.full === 'C-l') {
            this.messages = [];
        } else if (key.full === 'C-a') {
            this.attachments.push({ path: 'mock_file.ts', type: 'file' });
        } else if (ch && ch.length === 1) {
            this.draft += ch;
        } else if (key.name === 'backspace') {
            this.draft = this.draft.slice(0, -1);
        }
        return [];
    }

    private async sendMessage() {
        if (!this.draft.trim()) return;

        const originalDraft = this.draft;
        const userMsg = { role: 'user', content: originalDraft };
        this.messages.push(userMsg);
        
        this.draft = '';
        this.streamingText = '';

        try {
            const stream = this.service.chat(this.messages, this.attachments);
            let fullResponse = '';
            for await (const chunk of stream) {
                this.streamingText += chunk;
                fullResponse += chunk;
            }
            this.messages.push({ role: 'assistant', content: fullResponse });
            this.streamingText = '';
            this.attachments = [];
        } catch (e) {
            this.messages.push({ role: 'system', content: `Error: ${e}` });
        }
    }

    handleClick(area: Rect, col: number, row: number): SidebarCommand[] {
        return [];
    }

    restoreState(cwd: string, state: any): void {
        if (state) {
            this.draft = state.draft || '';
            this.messages = state.messages || [];
            this.attachments = state.attachments || [];
        }
    }

    persistState(): any {
        return { draft: this.draft, messages: this.messages, attachments: this.attachments };
    }
}
