import { SidebarPlugin, SidebarCommand } from '../../core/plugins.js';
import { Config } from '../../core/config.js';
import { Rect } from '../../core/layout.js';
import fs from 'fs-extra';
import path from 'path';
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
    private availableModels: string[] = ['llama3', 'qwen2.5', 'codegemma', 'deepseek-r1', 'mistral'];
    private selectedModelIdx: number = 0;
    private options: Record<string, any> = {
        temperature: 0.7,
        top_p: 0.9,
        top_k: 40,
        num_ctx: 2048,
        repeat_penalty: 1.1
    };
    private providerOpen: boolean = false;
    private modelOpen: boolean = false;
    private optionsOpen: boolean = false;
    private markdownParsed: boolean = true;
    private cwd: string = '';
    private messages: any[] = [];
    private attachments: any[] = [];
    private openFiles: string[] = [];
    private draft: string = '';
    private streamingText: string = '';

    constructor() {
        this.service = new AICoderService();
        this.nav = new NavigationService();
    }

    commandLabel() { return 'aicoder'; }

    private getRenderedLineCount(innerWidth: number = 80): number {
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
                providerOpen: this.providerOpen,
                availableModels: this.availableModels,
                markdownParsed: this.markdownParsed,
            }
        ).length;
    }

    private addAttachment() {
        const preferredOpenFile = this.openFiles[this.openFiles.length - 1];
        if (preferredOpenFile) {
            this.attachments.push({ path: preferredOpenFile, type: 'file' });
            return;
        }

        const workspaceRoot = this.cwd || process.cwd();
        const preferredPath = path.join(workspaceRoot, 'vimai.toml');
        const attachmentPath = fs.existsSync(preferredPath) ? preferredPath : workspaceRoot;
        this.attachments.push({ path: attachmentPath, type: 'context' });
    }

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
                providerOpen: this.providerOpen,
                availableModels: this.availableModels,
                markdownParsed: this.markdownParsed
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
                addAttachment: () => { this.addAttachment(); }
            }
        );
        this.draft = result.draft;
        this.nav.resetCursor(result.cursorCol);

        // Handle vertical movement (from NavigationService)
        const totalLines = Math.max(1, this.getRenderedLineCount());
        if (key?.name === 'up') {
            this.nav.moveCursorVertical(-1, totalLines, 20);
        } else if (key?.name === 'down') {
            this.nav.moveCursorVertical(1, totalLines, 20);
        }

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
        // Row 0 is the header: AICODER | Provider: Ollama | Model: ... | View: ...
        if (row === 0) {
            const lineText = `AICODER | Provider: Ollama | Model: ${this.availableModels[this.selectedModelIdx]} | View: ${this.markdownParsed ? 'Parsed' : 'Raw'}`;
            const parts = lineText.split('|');
            let currentPos = 0;
            for (let i = 0; i < parts.length; i++) {
                const partLen = parts[i].length;
                if (col >= currentPos && col < currentPos + partLen) {
                    if (parts[i].includes('Provider')) {
                        this.providerOpen = !this.providerOpen;
                        if (this.providerOpen) { this.modelOpen = false; this.optionsOpen = false; }
                    } else if (parts[i].includes('Model')) {
                        this.modelOpen = !this.modelOpen;
                        if (this.modelOpen) { this.providerOpen = false; this.optionsOpen = false; }
                    } else if (parts[i].includes('View')) {
                        this.markdownParsed = !this.markdownParsed;
                    }
                    return [];
                }
                currentPos += partLen + 1;
            }
        }

        // Row 1-N if Model Menu is open
        if (this.modelOpen && row >= 1 && row <= this.availableModels.length + 1) {
            const idx = row - 2; // Offset for header and border
            if (idx >= 0 && idx < this.availableModels.length) {
                this.selectedModelIdx = idx;
                this.modelOpen = false;
                return [{ type: 'SetStatus' as any, payload: `Model switched to: ${this.availableModels[idx]}` }];
            }
        }

        // Options toggling
        if (row === (this.modelOpen ? this.availableModels.length + 2 : 1)) {
            if (col < 15) { // Clicking "Options: [+]"
                this.optionsOpen = !this.optionsOpen;
                if (this.optionsOpen) { this.modelOpen = false; this.providerOpen = false; }
                return [];
            }
        }

        // Parameter adjustment in Options menu
        if (this.optionsOpen && row > 1 && row < 8) {
            const optKeys = ['temperature', 'top_p', 'top_k', 'num_ctx', 'repeat_penalty'];
            const keyIdx = row - (this.modelOpen ? this.availableModels.length + 3 : 2);
            if (keyIdx >= 0 && keyIdx < optKeys.length) {
                const key = optKeys[keyIdx];
                if (key === 'num_ctx') {
                    this.options[key] = this.options[key] >= 32768 ? 512 : this.options[key] * 2;
                } else if (key === 'top_k') {
                    this.options[key] = this.options[key] >= 100 ? 10 : this.options[key] + 10;
                } else {
                    this.options[key] = Number((this.options[key] + 0.1).toFixed(1));
                    if (this.options[key] > 2.0) this.options[key] = 0.0;
                }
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

    onOpenFilesChanged(files: string[]): void {
        this.openFiles = [...files];
    }

    onRootsChanged(roots: string[]): void {
        if (roots.length > 0) {
            this.cwd = roots[0];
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
