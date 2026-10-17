import { BuiltinPluginContext, formatLogPath, pluginLog, SidebarPlugin, SidebarCommand, SidebarCommandType } from '../../../src/plugins-tool-read/plugins.js';
import { Config } from '../../../src/app/app-entry/config.js';
import { Rect } from '../../../src/system-layout/layout.js';
import * as path from 'path';
import { executeShellPipeline } from '../../../src/system-telemetry/shell.pipeline.js';
import { CircularNavigation } from '../../../src/utils/navigation.js';

const DEFAULT_FILE_SEARCH_COMMANDS = ['find . -maxdepth 6 -not -path \"*/.*\" -ipath \"*$QUERY*\"'];
const FILE_SEARCH_RESULT_LIMIT = 15;
const FILE_SEARCH_EMPTY_STATE = 'Type to find files...';
const FILE_SEARCH_RESULT_LABEL = 'files';
const FILE_SEARCH_RESULT_ROW_OFFSET = 2;

export const pluginId = 'file_search';
export const pluginOrder = 30;

export function createBuiltinPlugin(context: BuiltinPluginContext): FileSearchPlugin {
    return new FileSearchPlugin(context.workspaceRoot);
}

export class FileSearchPlugin implements SidebarPlugin {
    id = pluginId;
    label = pluginId;
    private cwd: string;
    private roots: string[];
    private query: string = '';
    private results: string[] = [];
    private selected: number = 0;
    private lastConfig: Config | null = null;

    constructor(cwd: string) {
        this.cwd = cwd;
        this.roots = [cwd];
    }

    commandLabel() { return 'file search'; }

    private log(message: string): void {
        pluginLog(this.id, message);
    }

    private describePath(targetPath: string): string {
        return formatLogPath(this.cwd || process.cwd(), targetPath);
    }

    async search(query: string, config?: Config) {
        this.query = query;
        if (config) {
            this.lastConfig = config;
        }

        if (!query.trim()) {
            this.results = [];
            this.selected = 0;
            this.log('cleared file search query');
            return;
        }

        try {
            const rawCommands = this.lastConfig?.file_search?.commands?.list || DEFAULT_FILE_SEARCH_COMMANDS;
            const listCommands = rawCommands.map((cmd: string) => cmd.replace(/\$QUERY/g, query));
            const searchRoots = this.roots.length > 0 ? this.roots : [this.cwd];
            const allResults: string[] = [];
            const seen = new Set<string>();

            for (const root of searchRoots) {
                const res = await executeShellPipeline(listCommands, root, { QUERY: query });
                const lines = (res.stdout || '').split('\n')
                    .filter((line: string) => line.trim() && !line.includes('node_modules'))
                    .map((line: string) => line.replace('./', ''));
                for (const line of lines) {
                    const fullPath = path.isAbsolute(line) ? line : path.resolve(root, line);
                    if (!seen.has(fullPath)) {
                        seen.add(fullPath);
                        const rel = path.relative(this.cwd, fullPath);
                        allResults.push(rel || line);
                    }
                }
            }
            this.results = allResults;
            this.selected = Math.min(this.selected, Math.max(0, this.results.length - 1));
            this.log(`found ${this.results.length} ${FILE_SEARCH_RESULT_LABEL} for "${query}"`);
        } catch (e) {
            this.results = [];
            this.selected = 0;
            this.log(`file search failed for "${query}"`);
        }
    }

    renderLines(innerWidth: number, viewportHeight?: number): string[] {
        const lines: string[] = [];
        lines.push(`Open File: ${this.query}_`);
        lines.push('');

        if (this.results.length === 0) {
            lines.push(FILE_SEARCH_EMPTY_STATE);
        } else {
            this.results.slice(0, FILE_SEARCH_RESULT_LIMIT).forEach((res, i) => {
                const marker = i === this.selected ? '> ' : '  ';
                lines.push(`${marker}${res}`);
            });
        }

        const formattedLines = lines.map(line => {
            if (innerWidth > 0 && line.length > innerWidth) {
                return line.slice(0, innerWidth);
            }
            return line;
        });

        if (typeof viewportHeight === 'number' && viewportHeight > formattedLines.length) {
            while (formattedLines.length < viewportHeight) {
                formattedLines.push('');
            }
        }

        return formattedLines;
    }

    selectedIndex(): number | null {
        return this.results.length === 0 ? null : FILE_SEARCH_RESULT_ROW_OFFSET + this.selected;
    }

    private openSelectedResult(): SidebarCommand[] {
        const res = this.results[this.selected];
        if (!res) {
            return [];
        }

        const targetPath = path.isAbsolute(res) ? res : path.resolve(this.cwd, res);
        return [{
            type: SidebarCommandType.OpenFile,
            payload: { path: targetPath, focus: true, add_to_open_editors: true }
        }];
    }

    handleSelect(index: number): SidebarCommand[] {
        const resultIndex = index - FILE_SEARCH_RESULT_ROW_OFFSET;
        const visibleResultCount = Math.min(FILE_SEARCH_RESULT_LIMIT, this.results.length);
        if (resultIndex < 0 || resultIndex >= visibleResultCount) {
            return [];
        }

        this.selected = resultIndex;
        return this.openSelectedResult();
    }

    handleKey(ch: string, key: any, config: Config): SidebarCommand[] {
        this.lastConfig = config;
        if (key.name === 'up') {
            this.selected = CircularNavigation.previous(this.selected, this.results.length);
        } else if (key.name === 'down') {
            this.selected = CircularNavigation.next(this.selected, this.results.length);
        } else if (key.name === 'enter') {
            return this.openSelectedResult();
        } else if (key.name === 'backspace') {
            this.query = this.query.slice(0, -1);
            void this.search(this.query, config);
        } else if (ch && ch.length === 1) {
            this.query += ch;
            void this.search(this.query, config);
        } else if (key.name === 'escape') {
            return [{ type: SidebarCommandType.ActivateView, payload: 'explorer' }];
        }
        return [];
    }

    handleClick(area: Rect, col: number, row: number): SidebarCommand[] {
        return this.handleSelect(row);
    }

    restoreState(cwd: string, state: any): void {
        this.cwd = cwd;
        this.roots = [cwd];
        if (state) {
            this.query = state.query || '';
            this.results = state.results || [];
        }
    }

    onRootsChanged(roots: string[]): void {
        if (roots.length > 0) {
            this.roots = [...roots];
            this.cwd = roots[0];
            this.log(`changed search root to ${this.describePath(roots[0])}`);
            if (this.query.trim()) {
                void this.search(this.query, this.lastConfig || undefined);
            }
        }
    }

    persistState(): any {
        return { query: this.query, results: this.results };
    }
}
