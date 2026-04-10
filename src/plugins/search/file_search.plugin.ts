import { SidebarPlugin, SidebarCommand, SidebarCommandType } from '../../core/plugins.js';
import { Config } from '../../core/config.js';
import { Rect } from '../../core/layout.js';
import * as path from 'path';
import { exec } from 'child_process';
import { promisify } from 'util';

const execAsync = promisify(exec);

export class FileSearchPlugin implements SidebarPlugin {
    id = 'file_search';
    label = 'file_search';
    private cwd: string;
    private query: string = '';
    private results: string[] = [];
    private selected: number = 0;
    private visible: boolean = false;

    constructor(cwd: string) {
        this.cwd = cwd;
    }

    commandLabel() { return 'file search'; }

    async search(query: string) {
        this.query = query;
        if (!query.trim()) {
            this.results = [];
            return;
        }

        try {
            // Using find as a simple implementation
            const { stdout } = await execAsync(`find . -maxdepth 3 -name "*${query}*"`, { cwd: this.cwd });
            this.results = stdout.split('\n')
                .filter(line => line.trim() && !line.includes('node_modules'))
                .map(line => line.replace('./', ''));
        } catch (e) {
            this.results = [];
        }
    }

    renderLines(innerWidth: number): string[] {
        const lines: string[] = [];
        lines.push(`Open File: ${this.query}_`);
        lines.push('');

        if (this.results.length === 0) {
            lines.push('Type to find files...');
            return lines;
        }

        this.results.slice(0, 15).forEach((res, i) => {
            const marker = i === this.selected ? '> ' : '  ';
            lines.push(`${marker}${res}`);
        });

        return lines;
    }

    handleKey(ch: string, key: any, config: Config): SidebarCommand[] {
        if (key.name === 'up') {
            this.selected = Math.max(0, this.selected - 1);
        } else if (key.name === 'down') {
            this.selected = Math.min(this.results.length - 1, this.selected + 1);
        } else if (key.name === 'enter') {
            const res = this.results[this.selected];
            if (res) {
                return [{
                    type: SidebarCommandType.OpenFile,
                    payload: { path: path.join(this.cwd, res), focus: true, add_to_open_editors: true }
                }];
            }
        } else if (key.name === 'backspace') {
            this.query = this.query.slice(0, -1);
            this.search(this.query);
        } else if (ch && ch.length === 1) {
            this.query += ch;
            this.search(this.query);
        } else if (key.name === 'escape') {
            return [{ type: SidebarCommandType.ActivateView, payload: 'explorer' }];
        }
        return [];
    }

    handleClick(area: Rect, col: number, row: number): SidebarCommand[] {
        return [];
    }

    restoreState(cwd: string, state: any): void {
        this.cwd = cwd;
        if (state) {
            this.query = state.query || '';
            this.results = state.results || [];
        }
    }

    onRootsChanged(roots: string[]): void {
        if (roots.length > 0) {
            this.cwd = roots[0];
            if (this.query.trim()) {
                void this.search(this.query);
            }
        }
    }

    persistState(): any {
        return { query: this.query, results: this.results };
    }
}
