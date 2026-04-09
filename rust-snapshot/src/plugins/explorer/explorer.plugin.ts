import * as fs from 'fs-extra';
import * as path from 'path';
import { SidebarPlugin, SidebarCommand, SidebarCommandType } from '../../core/plugins.js';
import { Config } from '../../core/config.js';
import { Rect } from '../../core/layout.js';

export class ExplorerPlugin implements SidebarPlugin {
    id = 'explorer';
    label = 'Explorer';
    private cwd: string;
    private expanded: Set<string> = new Set();
    private items: Array<{ path: string, isDir: boolean, depth: number }> = [];

    constructor(cwd: string) {
        this.cwd = cwd;
        this.refresh();
    }

    commandLabel() { return 'Explorer'; }

    async refresh() {
        this.items = [];
        await this.scanDir(this.cwd, 0);
    }

    private async scanDir(dir: string, depth: number) {
        const files = await fs.readdir(dir);
        for (const file of files) {
            const fullPath = path.join(dir, file);
            let isDir = false;
            try {
                const stat = await fs.stat(fullPath);
                isDir = stat.isDirectory();
            } catch (e) {}

            this.items.push({ path: fullPath, isDir, depth });
            if (isDir && this.expanded.has(fullPath)) {
                await this.scanDir(fullPath, depth + 1);
            }
        }
    }

    renderLines(innerWidth: number): string[] {
        return this.items.map(item => {
            const indent = '  '.repeat(item.depth);
            const prefix = item.isDir ? (this.expanded.has(item.path) ? '▼ ' : '▶ ') : '  ';
            const name = path.basename(item.path);
            return `${indent}${prefix}${name}`;
        });
    }

    handleKey(ch: string, key: any, config: Config): SidebarCommand[] {
        // Simple mock navigation for now - in reality, would track selected index
        return [];
    }

    async handleSelect(index: number): Promise<SidebarCommand[]> {
        const item = this.items[index];
        if (!item) return [];

        if (item.isDir) {
            if (this.expanded.has(item.path)) {
                this.expanded.delete(item.path);
            } else {
                this.expanded.add(item.path);
            }
            await this.refresh();
            return [];
        } else {
            return [{
                type: SidebarCommandType.OpenFile,
                payload: { path: item.path }
            }];
        }
    }

    handleClick(area: Rect, col: number, row: number): SidebarCommand[] {
        return [];
    }

    restoreState(cwd: string, state: any): void {
        if (state && state.expanded) {
            this.expanded = new Set(state.expanded);
            this.refresh();
        }
    }

    persistState(): any {
        return { expanded: Array.from(this.expanded) };
    }
}
