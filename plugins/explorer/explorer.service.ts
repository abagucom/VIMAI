import fs from 'fs-extra';
import * as path from 'path';
import { ExplorerEntry } from './explorer.types.js';

export class ExplorerService {
    async scanRoots(roots: string[], expanded: Set<string>): Promise<ExplorerEntry[]> {
        const items: ExplorerEntry[] = [];
        for (let i = 0; i < roots.length; i++) {
            await this.scanDir(roots[i], 0, i, expanded, items);
        }
        return items;
    }

    async scanDirectoryContents(dir: string, depth: number, rootIndex: number, expanded: Set<string>): Promise<ExplorerEntry[]> {
        const items: ExplorerEntry[] = [];
        await this.scanDir(dir, depth, rootIndex, expanded, items);
        return items;
    }

    private async scanDir(dir: string, depth: number, rootIndex: number, expanded: Set<string>, items: ExplorerEntry[]) {
        try {
            const files = await fs.readdir(dir);
            for (const file of files) {
                const fullPath = path.join(dir, file);
                let isDir = false;
                try {
                    const stat = await fs.stat(fullPath);
                    isDir = stat.isDirectory();
                } catch (e) { }

                items.push({ path: fullPath, isDir, depth, rootIndex });
                if (isDir && expanded.has(fullPath)) {
                    await this.scanDir(fullPath, depth + 1, rootIndex, expanded, items);
                }
            }
        } catch (e) { }
    }

    async createEntry(dir: string, name: string, isDir: boolean): Promise<void> {
        const fullPath = path.join(dir, name);
        if (isDir) {
            await fs.ensureDir(fullPath);
        } else {
            await fs.ensureFile(fullPath);
        }
    }
}
