import { SidebarPlugin, SidebarCommand } from '../../core/plugins.js';
import { Config } from '../../core/config.js';
import { Rect } from '../../core/layout.js';
import { GitService } from './git.service.js';
import { GitViewBuilder } from './view-builder.js';
import { GitItem } from './git.types.js';
import { GitKeyboardController } from './keyboard.controller.js';
import { GitActions } from './git.actions.js';
import * as constants from './git.constants.js';

export class GitPlugin implements SidebarPlugin {
    id = constants.GIT_SIDEBAR_PLUGIN_ID;
    label = constants.GIT_TITLE;
    private service: GitService;
    private items: GitItem[] = [];
    private selected: number = 0;
    private bStatus: any = null; // using bStatus to avoid conflicting with existing property if any
    private currentBranch: string = '';
    private commitMode: boolean = false;
    private commitMessage: string = '';
    private diffPreview: string[] = [];
    private branchSearchQuery: string = '';
    private branchSearchMode: boolean = false;

    constructor(cwd: string) {
        this.service = new GitService(cwd);
        this.refresh();
    }

    commandLabel() { return 'git'; }

    async refresh() {
        try {
            const branches = await this.service.getBranches();
            this.bStatus = await this.service.getStatus();
            this.currentBranch = branches.current;
            await this.rebuildItems();
        } catch (e) {
            this.bStatus = null;
            this.items = [{ type: 0, label: constants.GIT_NO_REPOSITORY_LINE }];
        }
    }

    private async updateDiffPreview() {
        const item = this.items[this.selected];
        if (item && (item as any).type === 2) { // File
            try {
                const diff = await this.service.getDiff(item.label);
                this.diffPreview = diff.split('\n').filter(l => l.trim()).slice(0, 30);
            } catch {
                this.diffPreview = [];
            }
        } else {
            this.diffPreview = [];
        }
    }

    private async rebuildItems() {
        const branches = await this.service.getBranches();
        const remoteSummary = GitService.formatRemoteSummary(this.bStatus?.ahead || 0, this.bStatus?.behind || 0);
        this.items = GitViewBuilder.buildItems(this.bStatus, branches, this.currentBranch, this.branchSearchQuery, remoteSummary);
    }

    renderLines(innerWidth: number): string[] {
        let lines = GitViewBuilder.renderLines(this.items, this.selected, this.diffPreview);
        if (this.commitMode) {
            lines.unshift(`{blue-fg}commit message>{/blue-fg} ${this.commitMessage}_`);
        } else if (this.branchSearchMode) {
            lines.unshift(`{blue-fg}branch search>{/blue-fg} ${this.branchSearchQuery}_`);
        }
        return lines;
    }

    async handleKey(ch: string, key: any, config: Config): Promise<SidebarCommand[]> {
        if (this.commitMode) {
            if (key.name === 'escape') {
                this.commitMode = false;
                this.commitMessage = '';
            } else if (key.name === 'enter') {
                await this.service.commit(this.commitMessage);
                this.commitMode = false;
                this.commitMessage = '';
                await this.refresh();
            } else if (key.name === 'backspace') {
                this.commitMessage = this.commitMessage.slice(0, -1);
            } else if (ch && ch.length === 1) {
                this.commitMessage += ch;
            }
            return [];
        }

        if (this.branchSearchMode) {
            if (key.name === 'escape' || key.name === 'enter') {
                this.branchSearchMode = false;
                if (key.name === 'escape') this.branchSearchQuery = '';
                this.rebuildItems();
            } else if (key.name === 'backspace') {
                this.branchSearchQuery = this.branchSearchQuery.slice(0, -1);
                this.rebuildItems();
            } else if (ch && ch.length === 1) {
                this.branchSearchQuery += ch;
                this.rebuildItems();
            }
            return [];
        }

        const prevSelected = this.selected;
        const result = GitKeyboardController.handle(
            ch,
            key,
            { selected: this.selected, totalItems: this.items.length },
            {
                handleSelect: () => GitActions.handleItemSelect(
                    this.items[this.selected],
                    this.service,
                    () => this.refresh(),
                    (action) => GitActions.execute(action, this.service, () => this.refresh())
                ),
                refresh: () => this.refresh()
            }
        );

        if (ch === '/') {
            this.branchSearchMode = true;
            this.branchSearchQuery = '';
            return [];
        }

        this.selected = result.selected;
        if (this.selected !== prevSelected) {
            this.updateDiffPreview();
        }

        const commands = await result.commands;
        if (commands.some(c => c.payload === 'open_commit_prompt')) {
            this.commitMode = true;
            return [];
        }
        return commands;
    }

    handleClick(area: Rect, col: number, row: number): SidebarCommand[] {
        return [];
    }

    restoreState(cwd: string, state: any): void {
        this.service = new GitService(cwd);
        if (state && state.selected !== undefined) {
            this.selected = state.selected;
        }
        void this.refresh();
    }

    onRootsChanged(roots: string[]): void {
        if (roots.length === 0) {
            return;
        }

        this.service = new GitService(roots[0]);
        void this.refresh();
    }

    persistState(): any { return { selected: this.selected }; }
}
