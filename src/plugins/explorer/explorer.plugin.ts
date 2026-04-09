import * as fs from 'fs-extra';
import * as path from 'path';
import { SidebarPlugin, SidebarCommand, SidebarCommandType } from '../../core/plugins.js';
import { Config } from '../../core/config.js';
import { Rect } from '../../core/layout.js';

export interface ExplorerEntry {
    path: string;
    isDir: boolean;
    depth: number;
    rootIndex: number;
}

export class ExplorerPlugin implements SidebarPlugin {
    id = 'explorer';
    label = 'explorer';
    private roots: string[];
    private expanded: Set<string> = new Set();
    private items: ExplorerEntry[] = [];
    private selected: number = 0;
    private openFiles: string[] = [];
    private expandedGitActions: Set<number> = new Set();

    constructor(cwd: string) {
        this.roots = [cwd];
        this.refresh();
    }

    commandLabel() { return 'explorer'; }

    async refresh() {
        this.items = [];
        for (let i = 0; i < this.roots.length; i++) {
            await this.scanDir(this.roots[i], 0, i);
        }
        if (this.selected >= this.items.length) {
            this.selected = Math.max(0, this.items.length - 1);
        }
    }

    private async scanDir(dir: string, depth: number, rootIndex: number) {
        try {
            const files = await fs.readdir(dir);
            for (const file of files) {
                const fullPath = path.join(dir, file);
                let isDir = false;
                try {
                    const stat = await fs.stat(fullPath);
                    isDir = stat.isDirectory();
                } catch (e) {}

                this.items.push({ path: fullPath, isDir, depth, rootIndex });
                if (isDir && this.expanded.has(fullPath)) {
                    await this.scanDir(fullPath, depth + 1, rootIndex);
                }
            }
        } catch (e) {}
    }

    renderLines(innerWidth: number): string[] {
        return this.items.map((item, i) => {
            const indent = '  '.repeat(item.depth);
            const marker = i === this.selected ? '> ' : '  ';
            const prefix = item.isDir ? (this.expanded.has(item.path) ? '▼ ' : '▶ ') : '  ';
            const name = path.basename(item.path);
            return `${marker}${indent}${prefix}${name}`;
        });
    }

    handleKey(ch: string, key: any, config: Config): SidebarCommand[] {
        switch (key.name) {
            case 'j':
            case 'down':
                this.selected = Math.min(this.items.length - 1, this.selected + 1);
                break;
            case 'k':
            case 'up':
                this.selected = Math.max(0, this.selected - 1);
                break;
            case 'h':
            case 'left':
                this.handleLeft();
                break;
            case 'l':
            case 'right':
                return this.handleRight();
            case 'enter':
                return this.handleSelectSync();
            case 'space':
                // Toggle expansion or something else?
                break;
        }
        return [];
    }

    private handleLeft() {
        const item = this.items[this.selected];
        if (item && item.isDir && this.expanded.has(item.path)) {
            this.expanded.delete(item.path);
            this.refresh();
        }
    }

    private handleRight(): SidebarCommand[] {
        const item = this.items[this.selected];
        if (!item) return [];
        if (item.isDir) {
            if (!this.expanded.has(item.path)) {
                this.expanded.add(item.path);
                this.refresh();
            }
        } else {
            return [{
                type: SidebarCommandType.OpenFile,
                payload: { path: item.path, focus: false, add_to_open_editors: true }
            }];
        }
        return [];
    }

    private handleSelectSync(): SidebarCommand[] {
        const item = this.items[this.selected];
        if (!item) return [];
        if (item.isDir) {
            this.roots = [item.path];
            this.expanded.clear();
            this.selected = 0;
            this.refresh();
            return [{ type: SidebarCommandType.SetWorkspacePath, payload: item.path }];
        } else {
            return [{
                type: SidebarCommandType.OpenFile,
                payload: { path: item.path, focus: true, add_to_open_editors: true }
            }];
        }
    }

    // Keep async version for compatibility if needed, but redirects to sync logic
    async handleSelect(index: number): Promise<SidebarCommand[]> {
        this.selected = index;
        return this.handleSelectSync();
    }

    handleClick(area: Rect, col: number, row: number): SidebarCommand[] {
        return [];
    }

    restoreState(cwd: string, state: any): void {
        if (state) {
            this.expanded = new Set(state.expanded || []);
            this.roots = state.roots || [cwd];
            this.selected = state.selected || 0;
            this.refresh();
        }
    }

    persistState(): any {
        return { 
            expanded: Array.from(this.expanded),
            roots: this.roots,
            selected: this.selected
        };
    }
}

