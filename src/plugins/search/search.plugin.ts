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
    
    // Migrated state from Rust
    private replacement: string = '';
    private wholeWord: boolean = false;
    private caseSensitive: boolean = false;
    private preserveCase: boolean = false;
    private focus: number = 0; // 0: query, 1: replacement, 2: flags, 3: results

    constructor(cwd: string) {
        this.cwd = cwd;
    }

    commandLabel() { return `search ${this.query}`; }

    async search(query: string) {
        this.query = query;
        if (!query.trim()) {
            this.clearResults();
            return;
        }
        this.searched = true;
        
        try {
            const flags = this.buildSearchFlags();
            // In a real migration, we'd use rip-grep or similar with these flags
            const { stdout } = await execAsync(`grep -r -n ${flags} "${query}" .`, { cwd: this.cwd });
            this.results = stdout.split('\n')
                .filter(line => line.trim())
                .map(line => this.parseGrepLine(line))
                .filter((m): m is SearchMatch => m !== null);
        } catch (e) {
            this.results = [];
        }
    }

    private buildSearchFlags(): string {
        let flags = '';
        if (!this.caseSensitive) flags += '-i ';
        if (this.wholeWord) flags += '-w ';
        return flags.trim();
    }

    clearResults() {
        this.results = [];
        this.selected = 0;
        this.searched = false;
    }

    parseGrepLine(line: string): SearchMatch | null {
        const parts = line.split(':');
        if (parts.length < 3) return null;
        
        const relativePath = parts[0];
        const lineNumber = parseInt(parts[1]);
        const preview = parts.slice(2).join(':').trim();
        
        return {
            path: path.isAbsolute(relativePath) ? relativePath : path.join(this.cwd, relativePath),
            relative_path: relativePath,
            line_number: lineNumber,
            column: 0,
            preview: preview
        };
    }

    renderLines(innerWidth: number): string[] {
        const lines: string[] = [];
        lines.push(`Query: ${this.query}${this.focus === 0 ? '_' : ''}`);
        lines.push(`Replace: ${this.replacement}${this.focus === 1 ? '_' : ''}`);
        lines.push(`[${this.wholeWord ? 'X' : ' '}] Whole Word  [${this.caseSensitive ? 'X' : ' '}] Case Sensitive`);
        lines.push('');
        
        if (this.results.length === 0) {
            lines.push(this.searched ? 'No results' : 'Type to search...');
            return lines;
        }

        lines.push(`${this.results.length} results`);
        this.results.forEach((m, i) => {
            const marker = i === this.selected && this.focus === 3 ? '> ' : '  ';
            lines.push(`${marker}${m.relative_path}:${m.line_number}`);
            lines.push(`    ${m.preview.substring(0, innerWidth - 4)}`);
        });

        return lines;
    }

    handleKey(ch: string, key: any, config: Config): SidebarCommand[] {
        if (key.name === 'tab') {
            this.focus = (this.focus + 1) % 4;
            return [];
        }

        if (this.focus === 0) {
            if (key.name === 'backspace') {
                this.query = this.query.slice(0, -1);
            } else if (ch && ch.length === 1) {
                this.query += ch;
            }
            if (key.name === 'enter') this.search(this.query);
        } else if (this.focus === 1) {
            if (key.name === 'backspace') {
                this.replacement = this.replacement.slice(0, -1);
            } else if (ch && ch.length === 1) {
                this.replacement += ch;
            }
        } else if (this.focus === 2) {
             if (key.name === 'space') {
                 // Toggle flags (simplified for now)
                 this.wholeWord = !this.wholeWord;
             }
        } else if (this.focus === 3) {
            if (key.name === 'up') {
                this.selected = Math.max(0, this.selected - 1);
            } else if (key.name === 'down') {
                this.selected = Math.min(this.results.length - 1, this.selected + 1);
            } else if (key.name === 'enter') {
                return this.handleSelect(this.selected);
            }
        }

        if (key.name === 'escape') {
            if (this.query || this.results.length > 0) {
                this.clearResults();
                this.query = '';
                return [{ type: SidebarCommandType.ClearStatus }];
            } else {
                return [{ type: SidebarCommandType.ActivateView, payload: 'explorer' }];
            }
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
            this.replacement = state.replacement || '';
            this.wholeWord = !!state.wholeWord;
            this.caseSensitive = !!state.caseSensitive;
            this.preserveCase = !!state.preserveCase;
        }
    }

    persistState(): any {
        return { 
            query: this.query, 
            results: this.results,
            replacement: this.replacement,
            wholeWord: this.wholeWord,
            caseSensitive: this.caseSensitive,
            preserveCase: this.preserveCase
        };
    }
}

