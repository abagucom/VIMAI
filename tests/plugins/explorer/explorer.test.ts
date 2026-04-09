import { describe, it, expect, beforeEach, vi } from 'vitest';
import { ExplorerPlugin } from '../../../src/plugins/explorer/explorer.plugin';
import * as fs from 'fs-extra';
import * as path from 'path';

vi.mock('fs-extra');

describe('ExplorerPlugin', () => {
    const root = '/workspace';
    let plugin: ExplorerPlugin;

    beforeEach(async () => {
        vi.clearAllMocks();
        vi.mocked(fs.readdir).mockResolvedValue(['file1.ts', 'subdir'] as any);
        vi.mocked(fs.stat).mockImplementation(async (p: any) => ({
            isDirectory: () => p.endsWith('subdir')
        } as any));
        
        plugin = new ExplorerPlugin(root);
        // refresh is called in constructor, but it's async so we wait a bit
        await new Promise(r => setTimeout(r, 10));
    });

    it('initial load scans directory', () => {
        expect((plugin as any).items.length).toBe(2);
        expect((plugin as any).items[0].path).toContain('file1.ts');
        expect((plugin as any).items[1].path).toContain('subdir');
    });

    it('handleKey j/k updates selection', () => {
        expect((plugin as any).selected).toBe(0);
        plugin.handleKey('', { name: 'j' }, {} as any);
        expect((plugin as any).selected).toBe(1);
        plugin.handleKey('', { name: 'k' }, {} as any);
        expect((plugin as any).selected).toBe(0);
    });

    it('handleKey l on directory expands it', async () => {
        (plugin as any).selected = 1; // subdir
        plugin.handleKey('', { name: 'right' }, {} as any);
        
        expect((plugin as any).expanded.has((plugin as any).items[1].path)).toBe(true);
        // Wait for refresh
        await new Promise(r => setTimeout(r, 20));
        expect(fs.readdir).toHaveBeenCalledTimes(2); // init(1) + refresh(1) - scanning subdir now
    });

    it('handleKey h on expanded directory collapses it', () => {
        const subdir = (plugin as any).items[1].path;
        (plugin as any).expanded.add(subdir);
        (plugin as any).selected = 1;

        plugin.handleKey('', { name: 'left' }, {} as any);
        expect((plugin as any).expanded.has(subdir)).toBe(false);
    });

    it('handleKey Enter on directory sets new root', async () => {
        const subdir = (plugin as any).items[1].path;
        (plugin as any).selected = 1;
        
        const commands = plugin.handleKey('', { name: 'enter' }, {} as any);
        expect(commands).toEqual([{ type: 'SetWorkspacePath', payload: subdir }]);
        expect((plugin as any).roots).toEqual([subdir]);
        expect((plugin as any).selected).toBe(0);
    });

    it('persistState and restoreState round trip', () => {
        const state = {
            expanded: ['/a/b'],
            roots: ['/a'],
            selected: 5
        };
        
        plugin.restoreState(root, state);
        const persisted = plugin.persistState();
        
        expect(persisted.expanded).toEqual(['/a/b']);
        expect(persisted.roots).toEqual(['/a']);
        expect(persisted.selected).toBe(5);
    });
});
