import { SidebarPlugin, SidebarCommand, SidebarCommandType } from '../../core/plugins.js';
import { Config } from '../../core/config.js';
import { Rect } from '../../core/layout.js';
import { GitService } from './git.service.js';
import { GitViewBuilder } from './view-builder.js';
import { GitItem, GitItemType } from './git.types.js';
import * as constants from './git.constants.js';

export class GitPlugin implements SidebarPlugin {
    id = constants.GIT_SIDEBAR_PLUGIN_ID;
    label = constants.GIT_TITLE;
    private service: GitService;
    private items: GitItem[] = [];
    private selected: number = 0;
    private status: any = null;
    private branches: any = { all: [] };
    private currentBranch: string = '';

    constructor(cwd: string) {
        this.service = new GitService(cwd);
        this.refresh();
    }

    commandLabel() { return 'git'; }

    async refresh() {
        try {
            this.status = await this.service.getStatus();
            this.branches = await this.service.getBranches();
            this.currentBranch = this.branches.current;
            this.rebuildItems();
        } catch (e) {
            this.status = null;
            this.items = [{ type: GitItemType.Header, label: constants.GIT_NO_REPOSITORY_LINE }];
        }
    }

    private rebuildItems() {
        this.items = GitViewBuilder.buildItems(this.status, this.branches, this.currentBranch);
    }

    renderLines(innerWidth: number): string[] {
        return GitViewBuilder.renderLines(this.items, this.selected);
    }

    async handleKey(ch: string, key: any, config: Config): Promise<SidebarCommand[]> {
        if (key.name === 'up' || ch === 'k') {
            this.selected = Math.max(0, this.selected - 1);
        } else if (key.name === 'down' || ch === 'j') {
            this.selected = Math.min(this.items.length - 1, this.selected + 1);
        } else if (key.name === 'enter') {
            return await this.handleSelect();
        }
        return [];
    }

    private async handleSelect(): Promise<SidebarCommand[]> {
        const item = this.items[this.selected];
        if (!item) return [];

        switch (item.type) {
            case GitItemType.Action:
                return await this.executeAction(item.payload);
            case GitItemType.File:
                if (item.staged) {
                    await this.service.unstageFile(item.label);
                } else {
                    await this.service.stageFile(item.label);
                }
                await this.refresh();
                break;
            case GitItemType.Branch:
                await this.service.checkout(item.label);
                await this.refresh();
                break;
        }
        return [];
    }

    private async executeAction(action: string): Promise<SidebarCommand[]> {
        switch (action) {
            case 'refresh':
                await this.refresh();
                break;
            case 'stage_all':
                await this.service.stageAll();
                await this.refresh();
                break;
            case 'commit':
                return [{ type: SidebarCommandType.SetStatus, payload: 'Commit logic not yet granularly ported' }];
            case 'push':
                await this.service.push();
                return [{ type: SidebarCommandType.SetStatus, payload: 'Pushed changes' }];
            case 'pull':
                await this.service.pull();
                return [{ type: SidebarCommandType.SetStatus, payload: 'Pulled changes' }];
        }
        return [];
    }

    handleClick(area: Rect, col: number, row: number): SidebarCommand[] {
        return [];
    }

    restoreState(cwd: string, state: any): void {
        if (state && state.selected !== undefined) {
            this.selected = state.selected;
        }
    }
    persistState(): any { return { selected: this.selected }; }
}
