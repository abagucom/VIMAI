import { exec } from 'child_process';
import { promisify } from 'util';
import * as path from 'path';
import { SidebarPlugin, SidebarCommand, SidebarCommandType } from '../../core/plugins.js';
import { Config } from '../../core/config.js';
import { Rect } from '../../core/layout.js';

const execAsync = promisify(exec);

export interface SearchMatch {
    path: string;
    relative_path: string;
    line_number: number;
    column: number;
    preview: string;
}

export class SearchPlugin implements SidebarPlugin {
    id = 'search';
    label = 'Search';
    private cwd: string;
    private query: string = '';
    private results: SearchMatch[] = [];
    private selected: number = 0;
    private searched: boolean = false;

    constructor(cwd: string) {
        this.cwd = cwd;
    }

    commandLabel() { return `Search: ${this.query}`; }

    async search(query: string) {
        this.query = query;
        this.searched = true;
        this.results = [];
        
        try {
            // Using grep -r -n as a base implementation
            const { stdout } = await execAsync(`grep -r -n "${query}" .`, { cwd: this.cwd });
            this.results = stdout.split('\n')
                .filter(line => line.trim())
                .map(line => this.parseGrepLine(line))
                .filter((m): m is SearchMatch => m !== null);
        } catch (e) {
            this.results = [];
        }
    }

    async replace(query: string, replacement: string, filePath: string) {
        try {
            // Using sed for replacement
            const absolutePath = path.isAbsolute(filePath) ? filePath : path.join(this.cwd, filePath);
            await execAsync(`sed -i "s/${query}/${replacement}/g" "${absolutePath}"`);
            await this.search(this.query);
        } catch (e) {
            console.error('Replace failed', e);
        }
    }

    async replaceAll(query: string, replacement: string) {
        try {
            // Replace in all files that contain the match
            const files = [...new Set(this.results.map(r => r.path))];
            for (const file of files) {
                await execAsync(`sed -i "s/${query}/${replacement}/g" "${file}"`);
            }
            await this.search(this.query);
        } catch (e) {
            console.error('Replace All failed', e);
        }
    }

    parseGrepLine(line: string): SearchMatch | null {
        const parts = line.split(':');
        if (parts.length < 3) return null;
        
        const relativePath = parts[0];
        const lineNumber = parseInt(parts[1]);
        const preview = parts.slice(2).join(':').trim();
        
        return {
            path: path.join(this.cwd, relativePath),
            relative_path: relativePath,
            line_number: lineNumber,
            column: 0,
            preview: preview
        };
    }

    renderLines(innerWidth: number): string[] {
        const lines: string[] = [];
        lines.push(`Query: ${this.query || '(none)'}`);
        lines.push('');
        
        if (this.results.length === 0) {
            lines.push(this.searched ? 'No results' : 'Type to search...');
            return lines;
        }

        this.results.forEach((m, i) => {
            const prefix = i === this.selected ? '> ' : '  ';
            lines.push(`${prefix}${m.relative_path}:${m.line_number}`);
            lines.push(`    ${m.preview.substring(0, innerWidth - 4)}`);
        });

        return lines;
    }

    handleKey(ch: string, key: any, config: Config): SidebarCommand[] {
        if (key.name === 'up') {
            this.selected = Math.max(0, this.selected - 1);
        } else if (key.name === 'down') {
            this.selected = Math.min(this.results.length - 1, this.selected + 1);
        } else if (key.name === 'enter') {
            return this.handleSelect(this.selected);
        }
        return [];
    }

    handleSelect(index: number): SidebarCommand[] {
        const match = this.results[index];
        if (!match) return [];
        return [{
            type: SidebarCommandType.OpenFile,
            payload: { path: match.path, line_number: match.line_number }
        }];
    }

    handleClick(area: Rect, col: number, row: number): SidebarCommand[] {
        return [];
    }

    restoreState(cwd: string, state: any): void {
        if (state) {
            this.query = state.query || '';
            this.results = state.results || [];
        }
    }

    persistState(): any {
        return { query: this.query, results: this.results };
    }
}
