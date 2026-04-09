import { OllamaService, Message } from '../../core/ollama.service.js';
import { SidebarPlugin, SidebarCommand, SidebarCommandType } from '../../core/plugins.js';
import { Config } from '../../core/config.js';
import { Rect } from '../../core/layout.js';
import { exec } from 'child_process';
import { promisify } from 'util';

const execAsync = promisify(exec);

export class AICoderPlugin implements SidebarPlugin {
    id = 'aicoder';
    label = 'Aicoder';
    private ollama: OllamaService;
    private messages: Message[] = [];
    private draft: string = '';
    private streamingText: string = '';

    constructor() {
        this.ollama = new OllamaService();
    }

    commandLabel() { return 'Aicoder'; }

    renderLines(innerWidth: number): string[] {
        const lines: string[] = [];
        lines.push('{blue-fg}Aicoder - AI coding assistant{/blue-fg}');
        lines.push('--- Transcript ---');
        
        this.messages.forEach(m => {
            const roleColor = m.role === 'user' ? 'green' : 'cyan';
            lines.push(`{${roleColor}-fg}${m.role.toUpperCase()}:{/${roleColor}-fg} ${m.content}`);
        });

        if (this.streamingText) {
            lines.push(`{cyan-fg}ASSISTANT:{/cyan-fg} ${this.streamingText}_`);
        }

        lines.push('');
        lines.push(`Draft: ${this.draft}_`);
        lines.push('{gray-fg}(Enter to send, Ctrl+L to clear){/gray-fg}');

        return lines;
    }

    async sendMessage() {
        if (!this.draft.trim()) return;

        const userMsg: Message = { role: 'user', content: this.draft };
        this.messages.push(userMsg);
        this.draft = '';
        this.streamingText = '';

        try {
            const stream = this.ollama.chatStream('model', this.messages);
            let fullResponse = '';
            for await (const chunk of stream) {
                this.streamingText += chunk;
                fullResponse += chunk;
                // In a real app, we would trigger a re-render here
            }
            this.messages.push({ role: 'assistant', content: fullResponse });
            this.streamingText = '';
        } catch (e) {
            this.messages.push({ role: 'system', content: `Error: ${e}` });
        }
    }

    handleKey(ch: string, key: any, config: Config): SidebarCommand[] {
        if (key.name === 'enter') {
            this.sendMessage();
        } else if (key.full === 'C-l') {
            this.messages = [];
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
        }
    }

    persistState(): any {
        return { draft: this.draft, messages: this.messages };
    }
}
