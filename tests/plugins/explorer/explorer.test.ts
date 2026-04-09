import { describe, it, expect, beforeEach, afterEach } from 'vitest';
import * as fs from 'fs-extra';
import * as path from 'path';
import * as os from 'os';
import { ExplorerPlugin } from '../../../src/plugins/explorer/explorer.plugin';

describe('ExplorerPlugin', () => {
    let testDir: string;

    beforeEach(async () => {
        testDir = path.join(os.tmpdir(), `vimai-explorer-test-${Date.now()}`);
        await fs.ensureDir(testDir);
    });

    afterEach(async () => {
        await fs.remove(testDir);
    });

    it('scans directory and lists items', async () => {
        await fs.writeFile(path.join(testDir, 'file1.txt'), 'hello');
        await fs.ensureDir(path.join(testDir, 'subdir'));
        await fs.writeFile(path.join(testDir, 'subdir', 'file2.txt'), 'world');

        const plugin = new ExplorerPlugin(testDir);
        await plugin.refresh();

        const lines = plugin.renderLines(20);
        expect(lines.some(l => l.includes('file1.txt'))).toBe(true);
        expect(lines.some(l => l.includes('subdir'))).toBe(true);
    });

    it('expands and collapses directories', async () => {
        const subdir = path.join(testDir, 'subdir');
        await fs.ensureDir(subdir);
        await fs.writeFile(path.join(subdir, 'file2.txt'), 'world');

        const plugin = new ExplorerPlugin(testDir);
        await plugin.refresh();

        // Initially not expanded
        let lines = plugin.renderLines(20);
        expect(lines.some(l => l.includes('file2.test'))).toBe(false);

        // Find index of subdir
        const items = (plugin as any).items;
        const subdirIdx = items.findIndex((i: any) => i.path === subdir);
        
        await plugin.handleSelect(subdirIdx);
        lines = plugin.renderLines(20);
        expect(lines.some(l => l.includes('file2.txt'))).toBe(true);

        await plugin.handleSelect(subdirIdx);
        lines = plugin.renderLines(20);
        expect(lines.some(l => l.includes('file2.txt'))).toBe(false);
    });
});
