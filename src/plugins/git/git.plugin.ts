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
            this.items = [{ type: 0, label: constants.GIT_NO_REPOSITORY_LINE }]; // GitItemType.Header = 0
        }
    }

    private rebuildItems() {
        this.items = GitViewBuilder.buildItems(this.status, this.branches, this.currentBranch);
    }

    renderLines(innerWidth: number): string[] {
        return GitViewBuilder.renderLines(this.items, this.selected);
    }

    async handleKey(ch: string, key: any, config: Config): Promise<SidebarCommand[]> {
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

        this.selected = result.selected;
        return await result.commands;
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
