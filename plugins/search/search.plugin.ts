import * as path from 'path';
import { BuiltinPluginContext, formatLogPath, pluginLog, SidebarPlugin, SidebarCommand, SidebarCommandType } from '../../src/core/plugins.js';
import { Config } from '../../src/core/config.js';
import { Rect } from '../../src/core/layout.js';
import { SearchService } from './search.service.js';
import * as constants from './search.constants.js';

export interface SearchMatch {
    path: string;
    relative_path: string;
    line_number: number;
    column: number;
    preview: string;
}

export const pluginId = 'search';
export const pluginOrder = 30;

const SEARCH_QUERY_ROW = 0;
const SEARCH_REPLACE_ROW = 1;
const SEARCH_WHOLE_WORD_ROW = 2;
const SEARCH_CASE_SENSITIVE_ROW = 3;
const SEARCH_PRESERVE_CASE_ROW = 4;
const SEARCH_RESULT_SUMMARY_ROW = 7;
const SEARCH_RESULT_START_ROW = 8;
const SEARCH_RESULT_ROW_HEIGHT = 2;

export function createBuiltinPlugin(context: BuiltinPluginContext): SearchPlugin {
    return new SearchPlugin(context.workspaceRoot);
}

export class SearchPlugin implements SidebarPlugin {
    id = pluginId;
    label = 'Search';
    private cwd: string;
    private service: SearchService;
    private query: string = '';
    private results: SearchMatch[] = [];
    private selected: number = 0;
    private searched: boolean = false;

    // Migrated state from Rust
    private replacement: string = '';
    private wholeWord: boolean = false;
    private caseSensitive: boolean = false;
    private preserveCase: boolean = false;
    private focus: number = 0; // 0: query, 1: replacement, 2: whole word, 3: case, 4: preserve case, 5: results

    constructor(cwd: string) {
        this.cwd = cwd;
        this.service = new SearchService();
    }

    private log(message: string): void {
        pluginLog(this.id, message);
    }

    private describePath(targetPath: string): string {
        return formatLogPath(this.cwd || process.cwd(), targetPath);
    }

    commandLabel() {
        const query = this.query.trim();
        return query ? `search ${query}` : 'search';
    }

    async search(query: string) {
        this.query = query;
        if (!query.trim()) {
            this.clearResults();
            return;
        }
        this.searched = true;

        this.results = await this.service.executeSearch(this.cwd, query, this.caseSensitive, this.wholeWord);
        this.selected = Math.min(this.selected, Math.max(0, this.results.length - 1));
        const searchFlags = this.buildSearchFlags();
        this.log(`found ${this.results.length} matches for "${query}"${searchFlags ? ` (${searchFlags})` : ''}`);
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
        this.log('cleared search query');
    }

    async replaceSelected(all: boolean): Promise<SidebarCommand[]> {
        const query = this.query.trim();
        if (!query) {
            return [{ type: SidebarCommandType.ClearStatus }];
        }

        const targetFiles = all
            ? Array.from(new Set(this.results.map(result => result.path)))
            : (this.results[this.selected] ? [this.results[this.selected].path] : []);

        if (targetFiles.length === 0) {
            return [{ type: SidebarCommandType.SetError, payload: 'No result selected' }];
        }

        const replacedCount = await this.service.executeReplace(
            this.cwd,
            query,
            this.replacement,
            this.caseSensitive,
            this.wholeWord,
            this.preserveCase,
            targetFiles
        );
        await this.search(query);
        return [{ type: SidebarCommandType.SetStatus, payload: `Replaced ${replacedCount} matches in ${targetFiles.length} file${targetFiles.length === 1 ? '' : 's'}` }];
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

    private selectedResultRow(): number {
        return SEARCH_RESULT_START_ROW + (this.selected * SEARCH_RESULT_ROW_HEIGHT);
    }

    private openSelectedResult(): SidebarCommand[] {
        const match = this.results[this.selected];
        if (!match) {
            return [];
        }

        return [{
            type: SidebarCommandType.OpenFile,
            payload: { path: match.path, line_number: match.line_number, focus: true, add_to_open_editors: true }
        }];
    }

    private setSelectedResult(row: number): SidebarCommand[] {
        const resultIndex = Math.floor((row - SEARCH_RESULT_START_ROW) / SEARCH_RESULT_ROW_HEIGHT);
        if (resultIndex < 0 || resultIndex >= this.results.length) {
            return [];
        }

        this.focus = 5;
        this.selected = resultIndex;
        return this.openSelectedResult();
    }

    renderLines(innerWidth: number): string[] {
        const lines: string[] = [];
        lines.push(`Query: ${this.query}${this.focus === 0 ? '_' : ''}`);
        lines.push(`Replace: ${this.replacement}${this.focus === 1 ? '_' : ''}`);
        lines.push(`[${this.wholeWord ? 'X' : ' '}] Whole Word${this.focus === 2 ? ' <' : ''}`);
        lines.push(`[${this.caseSensitive ? 'X' : ' '}] Case Sensitive${this.focus === 3 ? ' <' : ''}`);
        lines.push(`[${this.preserveCase ? 'X' : ' '}] Preserve Case${this.focus === 4 ? ' <' : ''}`);
        lines.push('Enter on Replace runs selected replacement; Ctrl+Enter runs all');
        lines.push('');

        if (this.results.length === 0) {
            lines.push(this.searched ? constants.SEARCH_NO_RESULTS : constants.SEARCH_TYPE_TO_SEARCH);
            return lines;
        }

        lines.push(`${this.results.length} results`);
        this.results.forEach((m, i) => {
            const marker = i === this.selected && this.focus === 5 ? '> ' : '  ';
            lines.push(`${marker}${m.relative_path}:${m.line_number}:${m.column || 1}`);
            lines.push(`    ${m.preview.substring(0, innerWidth - 4)}`);
        });

        return lines;
    }

    selectedIndex(): number | null {
        switch (this.focus) {
            case 0:
                return SEARCH_QUERY_ROW;
            case 1:
                return SEARCH_REPLACE_ROW;
            case 2:
                return SEARCH_WHOLE_WORD_ROW;
            case 3:
                return SEARCH_CASE_SENSITIVE_ROW;
            case 4:
                return SEARCH_PRESERVE_CASE_ROW;
            case 5:
                return this.results.length > 0 ? this.selectedResultRow() : SEARCH_RESULT_SUMMARY_ROW;
            default:
                return null;
        }
    }

    async handleKey(ch: string, key: any, config: Config): Promise<SidebarCommand[]> {
        if (key.name === 'tab') {
            this.focus = (this.focus + 1) % 6;
            return [];
        }

        if (key.name === 'up' || ch === 'k') {
            if (this.focus === 5) {
                this.selected = Math.max(0, this.selected - 1);
            } else {
                this.focus = Math.max(0, this.focus - 1);
            }
            return [];
        }

        if (key.name === 'down' || ch === 'j') {
            if (this.focus === 5) {
                this.selected = Math.min(this.results.length - 1, this.selected + 1);
            } else {
                this.focus = Math.min(5, this.focus + 1);
            }
            return [];
        }

        if (this.focus === 0) {
            if (key.name === 'backspace') {
                this.query = this.query.slice(0, -1);
            } else if (ch && ch.length === 1) {
                this.query += ch;
            }
            if (key.name === 'enter' || ch || key.name === 'backspace') {
                await this.search(this.query);
            }
        } else if (this.focus === 1) {
            if (key.name === 'backspace') {
                this.replacement = this.replacement.slice(0, -1);
            } else if (ch && ch.length === 1) {
                this.replacement += ch;
            } else if (key.name === 'enter') {
                return this.replaceSelected(!!key.ctrl);
            }
        } else if (this.focus === 2) {
            if (key.name === 'space' || key.name === 'enter') {
                this.wholeWord = !this.wholeWord;
                this.log(`whole-word search ${this.wholeWord ? 'enabled' : 'disabled'}`);
                await this.search(this.query);
            }
        } else if (this.focus === 3) {
            if (key.name === 'space' || key.name === 'enter') {
                this.caseSensitive = !this.caseSensitive;
                this.log(`case-sensitive search ${this.caseSensitive ? 'enabled' : 'disabled'}`);
                await this.search(this.query);
            }
        } else if (this.focus === 4) {
            if (key.name === 'space' || key.name === 'enter') {
                this.preserveCase = !this.preserveCase;
                this.log(`preserve-case replace ${this.preserveCase ? 'enabled' : 'disabled'}`);
            }
        } else if (this.focus === 5) {
            if (key.name === 'enter') {
                return this.openSelectedResult();
            }
        }

        if (key.name === 'escape') {
            if (!this.query.trim() && !this.replacement.trim()) {
                return [{ type: SidebarCommandType.ActivateView, payload: 'explorer' }];
            }
            if (this.replacement) {
                this.replacement = '';
                return [];
            }
            if (this.query || this.results.length > 0) {
                this.clearResults();
                this.query = '';
                return [{ type: SidebarCommandType.ClearStatus }];
            }
        }

        return [];
    }

    async handleSelect(index: number): Promise<SidebarCommand[]> {
        if (index === SEARCH_QUERY_ROW) {
            this.focus = 0;
            return [];
        }

        if (index === SEARCH_REPLACE_ROW) {
            this.focus = 1;
            return [];
        }

        if (index === SEARCH_WHOLE_WORD_ROW) {
            this.focus = 2;
            this.wholeWord = !this.wholeWord;
            this.log(`whole-word search ${this.wholeWord ? 'enabled' : 'disabled'}`);
            await this.search(this.query);
            return [];
        }

        if (index === SEARCH_CASE_SENSITIVE_ROW) {
            this.focus = 3;
            this.caseSensitive = !this.caseSensitive;
            this.log(`case-sensitive search ${this.caseSensitive ? 'enabled' : 'disabled'}`);
            await this.search(this.query);
            return [];
        }

        if (index === SEARCH_PRESERVE_CASE_ROW) {
            this.focus = 4;
            this.preserveCase = !this.preserveCase;
            this.log(`preserve-case replace ${this.preserveCase ? 'enabled' : 'disabled'}`);
            return [];
        }

        if (index >= SEARCH_RESULT_SUMMARY_ROW && this.results.length > 0) {
            if (index === SEARCH_RESULT_SUMMARY_ROW) {
                this.focus = 5;
                return [];
            }

            return this.setSelectedResult(index);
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
            this.replacement = state.replacement || '';
            this.wholeWord = !!state.wholeWord;
            this.caseSensitive = !!state.caseSensitive;
            this.preserveCase = !!state.preserveCase;
            this.searched = this.results.length > 0 || this.query.trim().length > 0;
            if (this.query.trim()) {
                void this.search(this.query);
            }
        }
    }

    onRootsChanged(roots: string[]): void {
        if (roots.length === 0) {
            return;
        }

        this.cwd = roots[0];
        this.log(`changed search root to ${this.describePath(roots[0])}`);
        if (this.query.trim()) {
            void this.search(this.query);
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

