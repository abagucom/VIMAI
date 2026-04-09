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
    private availableModels: string[] = ['llama3', 'qwen2.5', 'codegemma'];
    private selectedModelIdx: number = 0;
    private options: Record<string, any> = { temperature: 0.7, top_p: 0.9 };
    private providerOpen: boolean = false;
    private modelOpen: boolean = false;
    private optionsOpen: boolean = false;
    private cwd: string = '';
    private messages: any[] = [];
    private attachments: any[] = [];
    private draft: string = '';
    private streamingText: string = '';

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
            this.nav.getCursorCol(),
            {
                model: this.availableModels[this.selectedModelIdx],
                options: this.options,
                modelOpen: this.modelOpen,
                optionsOpen: this.optionsOpen,
                providerOpen: this.providerOpen
            }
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
        const userMsg = { role: 'user' as const, content: originalDraft };
        this.messages.push(userMsg);
        
        this.draft = '';
        this.nav.resetCursor(0);
        this.streamingText = '';

        try {
            const stream = this.service.chat(this.cwd, this.messages, this.attachments);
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
        // Logic to toggle menus based on click coordinates
        // For now, simple toggles if clicked in header/footer area
        if (row < 2) {
            this.providerOpen = !this.providerOpen;
            if (this.providerOpen) {
                this.modelOpen = false;
                this.optionsOpen = false;
            }
        }
        return [];
    }

    restoreState(cwd: string, state: any): void {
        this.cwd = cwd;
        if (state) {
            this.draft = state.draft || '';
            this.messages = state.messages || [];
            this.attachments = state.attachments || [];
            this.selectedModelIdx = state.selectedModelIdx || 0;
            this.options = state.options || this.options;
            this.nav.resetCursor(this.draft.length);
        }
    }

    persistState(): any {
        return { 
            draft: this.draft, 
            messages: this.messages, 
            attachments: this.attachments,
            selectedModelIdx: this.selectedModelIdx,
            options: this.options
        };
    }
}
