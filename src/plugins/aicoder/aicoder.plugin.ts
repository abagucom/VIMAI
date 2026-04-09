import { SidebarPlugin, SidebarCommand } from '../../core/plugins.js';
import { Config } from '../../core/config.js';
import { Rect } from '../../core/layout.js';
import { AICoderService } from './aicoder.service.js';
import { AICoderViewBuilder } from './view-builder.js';
import { NavigationService } from './navigation.service.js';
import { KeyboardController } from './keyboard.controller.js';
import { Attachment } from './aicoder.types.js';
import * as constants from './aicoder.constants.js';

export class AICoderPlugin implements SidebarPlugin {
    id = constants.AICODER_SIDEBAR_PLUGIN_ID;
    label = 'aicoder';
    private service: AICoderService;
    private nav: NavigationService;
    private messages: any[] = [];
    private draft: string = '';
    private streamingText: string = '';
    private attachments: Attachment[] = [];

    constructor() {
        this.service = new AICoderService();
        this.nav = new NavigationService();
    }

    commandLabel() { return 'aicoder'; }

    renderLines(innerWidth: number): string[] {
        return AICoderViewBuilder.renderLines(
            this.messages, 
            this.attachments, 
            this.draft, 
            this.streamingText, 
            innerWidth,
            this.nav.getScroll(),
            this.nav.getCursorCol()
        );
    }

    async handleKey(ch: string, key: any, config: Config): Promise<SidebarCommand[]> {
        const result = KeyboardController.handle(
            ch, 
            key, 
            { draft: this.draft, cursorCol: this.nav.getCursorCol() },
            {
                sendMessage: () => this.sendMessage(),
                clearMessages: () => { this.messages = []; },
                addAttachment: () => { this.attachments.push({ path: 'mock_file.ts', type: 'file' }); }
            }
        );

        this.draft = result.draft;
        this.nav.resetCursor(result.cursorCol);
        
        return result.commands;
    }

    async sendMessage() {
        if (!this.draft.trim()) return;

        const originalDraft = this.draft;
        const userMsg = { role: 'user', content: originalDraft };
        this.messages.push(userMsg);
        
        this.draft = '';
        this.nav.resetCursor(0);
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
            this.nav.resetCursor(this.draft.length);
        }
    }

    persistState(): any {
        return { draft: this.draft, messages: this.messages, attachments: this.attachments };
    }
}
