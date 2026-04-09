import { simpleGit, SimpleGit } from 'simple-git';
import { SidebarPlugin, SidebarCommand, SidebarCommandType } from '../../core/plugins.js';
import { Config } from '../../core/config.js';
import { Rect } from '../../core/layout.js';

export class GitPlugin implements SidebarPlugin {
    id = 'git';
    label = 'Git';
    private git: SimpleGit;
    private status: any = null;
    private branches: string[] = [];
    private currentBranch: string = '';

    constructor(cwd: string) {
        this.git = simpleGit(cwd);
        this.refresh();
    }

    commandLabel() { return 'Git'; }

    async refresh() {
        try {
            this.status = await this.git.status();
            const branchInfo = await this.git.branch();
            this.branches = branchInfo.all;
            this.currentBranch = branchInfo.current;
        } catch (e) {
            this.status = null;
        }
    }

    renderLines(innerWidth: number): string[] {
        if (!this.status) return ['No git repository detected'];

        const lines: string[] = [];
        lines.push(`Branch: ${this.currentBranch}`);
        lines.push('');
        
        lines.push('--- Staged ---');
        this.status.staged.forEach((f: string) => lines.push(`[A] ${f}`));
        if (this.status.staged.length === 0) lines.push('  (none)');
        
        lines.push('');
        lines.push('--- Unstaged ---');
        this.status.modified.forEach((f: string) => lines.push(`[*] ${f}`));
        this.status.not_added.forEach((f: string) => lines.push(`[U] ${f}`));
        if (this.status.modified.length === 0 && this.status.not_added.length === 0) lines.push('  (clean)');

        return lines;
    }

    handleKey(ch: string, key: any, config: Config): SidebarCommand[] {
        if (ch === 'r') {
            this.refresh();
        }
        return [];
    }

    handleClick(area: Rect, col: number, row: number): SidebarCommand[] {
        return [];
    }

    restoreState(cwd: string, state: any): void {}
    persistState(): any { return {}; }
}
