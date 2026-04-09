import { simpleGit, SimpleGit } from 'simple-git';
import { SidebarPlugin, SidebarCommand, SidebarCommandType } from '../../core/plugins.js';
import { Config } from '../../core/config.js';
import { Rect } from '../../core/layout.js';

export enum GitItemType {
    Action,
    File,
    Header
}

interface GitItem {
    type: GitItemType;
    label: string;
    payload?: any;
}

export class GitPlugin implements SidebarPlugin {
    id = 'git';
    label = 'git';
    private git: SimpleGit;
    private status: any = null;
    private items: GitItem[] = [];
    private selected: number = 0;
    private currentBranch: string = '';

    constructor(cwd: string) {
        this.git = simpleGit(cwd);
        this.refresh();
    }

    commandLabel() { return 'git'; }

    async refresh() {
        try {
            this.status = await this.git.status();
            const branchInfo = await this.git.branch();
            this.currentBranch = branchInfo.current;
            this.rebuildItems();
        } catch (e) {
            this.status = null;
            this.items = [{ type: GitItemType.Header, label: 'No git repository detected' }];
        }
    }

    private rebuildItems() {
        this.items = [];
        this.items.push({ type: GitItemType.Header, label: `Branch: ${this.currentBranch}` });
        this.items.push({ type: GitItemType.Action, label: 'Refresh', payload: 'refresh' });
        this.items.push({ type: GitItemType.Action, label: 'Commit', payload: 'commit' });
        this.items.push({ type: GitItemType.Action, label: 'Push', payload: 'push' });
        this.items.push({ type: GitItemType.Action, label: 'Pull', payload: 'pull' });

        this.items.push({ type: GitItemType.Header, label: '--- Staged ---' });
        if (this.status.staged.length > 0) {
            this.status.staged.forEach((f: string) => this.items.push({ type: GitItemType.File, label: f, payload: { staged: true } }));
        } else {
            this.items.push({ type: GitItemType.Header, label: '  (none)' });
        }

        this.items.push({ type: GitItemType.Header, label: '--- Unstaged ---' });
        this.status.modified.forEach((f: string) => this.items.push({ type: GitItemType.File, label: f, payload: { staged: false } }));
        this.status.not_added.forEach((f: string) => this.items.push({ type: GitItemType.File, label: f, payload: { staged: false } }));
        if (this.items.filter(i => i.type === GitItemType.File && !i.payload.staged).length === 0) {
            this.items.push({ type: GitItemType.Header, label: '  (clean)' });
        }
    }

    renderLines(innerWidth: number): string[] {
        return this.items.map((item, i) => {
            const marker = i === this.selected ? '> ' : '  ';
            return `${marker}${item.label}`;
        });
    }

    handleKey(ch: string, key: any, config: Config): SidebarCommand[] {
        if (key.name === 'up' || ch === 'k') {
            this.selected = Math.max(0, this.selected - 1);
        } else if (key.name === 'down' || ch === 'j') {
            this.selected = Math.min(this.items.length - 1, this.selected + 1);
        } else if (key.name === 'enter') {
            const item = this.items[this.selected];
            if (item.type === GitItemType.Action) {
                if (item.payload === 'refresh') this.refresh();
                // Other actions would be triggered here
                return [{ type: SidebarCommandType.SetStatus, payload: `Running ${item.label}...` }];
            }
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

