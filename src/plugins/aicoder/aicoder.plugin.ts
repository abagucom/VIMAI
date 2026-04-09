import { OllamaService, Message } from '../../core/ollama.service.js';
import { SidebarPlugin, SidebarCommand, SidebarCommandType } from '../../core/plugins.js';
import { Config } from '../../core/config.js';
import { Rect } from '../../core/layout.js';
import { exec } from 'child_process';
import { promisify } from 'util';
import * as path from 'path';

const execAsync = promisify(exec);

export interface Attachment {
    path: string;
    type: 'file' | 'context';
}

export class AICoderPlugin implements SidebarPlugin {
    id = 'aicoder';
    label = 'aicoder';
    private ollama: OllamaService;
    private messages: Message[] = [];
    private draft: string = '';
    private streamingText: string = '';
    private attachments: Attachment[] = [];

    constructor() {
        this.ollama = new OllamaService();
    }

    commandLabel() { return 'aicoder'; }

    renderLines(innerWidth: number): string[] {
        const lines: string[] = [];
        lines.push('{blue-fg}AICODER{/blue-fg}');
        
        if (this.attachments.length > 0) {
            lines.push('📎 Attachments:');
            this.attachments.forEach(a => lines.push(`  - ${path.basename(a.path)}`));
            lines.push('');
        }

        lines.push('--- Transcript ---');
        this.messages.forEach(m => {
            const roleColor = m.role === 'user' ? 'green' : (m.role === 'assistant' ? 'cyan' : 'gray');
            lines.push(`{${roleColor}-fg}${m.role.toUpperCase()}:{/${roleColor}-fg} ${m.content}`);
        });

        if (this.streamingText) {
            lines.push(`{cyan-fg}ASSISTANT:{/cyan-fg} ${this.streamingText}_`);
        }

        lines.push('');
        lines.push(`Draft: ${this.draft}_`);
        lines.push('{gray-fg}(Enter: send, C-l: clear, C-a: add file){/gray-fg}');

        return lines;
    }

    async sendMessage() {
        if (!this.draft.trim()) return;

        let content = this.draft;
        if (this.attachments.length > 0) {
            const attachmentCtx = this.attachments.map(a => `[Context: ${a.path}]`).join('\n');
            content = `${attachmentCtx}\n\n${content}`;
        }

        const userMsg: Message = { role: 'user', content };
        this.messages.push({ role: 'user', content: this.draft }); // Store clean version in UI
        this.draft = '';
        this.streamingText = '';

        try {
            const stream = this.ollama.chatStream('model', this.messages);
            let fullResponse = '';
            for await (const chunk of stream) {
                this.streamingText += chunk;
                fullResponse += chunk;
            }
            this.messages.push({ role: 'assistant', content: fullResponse });
            this.streamingText = '';
            this.attachments = []; // Clear attachments after send
        } catch (e) {
            this.messages.push({ role: 'system', content: `Error: ${e}` });
        }
    }

    handleKey(ch: string, key: any, config: Config): SidebarCommand[] {
        if (key.name === 'enter') {
            this.sendMessage();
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

