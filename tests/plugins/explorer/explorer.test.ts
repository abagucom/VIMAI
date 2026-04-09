import { describe, it, expect, beforeEach, vi } from 'vitest';
import { ExplorerPlugin } from '../../../src/plugins/explorer/explorer.plugin.js';
import fs from 'fs-extra';

vi.mock('fs-extra', () => ({
    default: {
        readdir: vi.fn(),
        stat: vi.fn(),
        ensureFile: vi.fn(),
        ensureDir: vi.fn(),
        pathExists: vi.fn(),
        readFile: vi.fn(),
        writeFile: vi.fn(),
    },
    readdir: vi.fn(),
    stat: vi.fn(),
    ensureFile: vi.fn(),
    ensureDir: vi.fn(),
}));

describe('ExplorerPlugin', () => {
    const root = '/workspace';
    let plugin: ExplorerPlugin;

    beforeEach(async () => {
        vi.clearAllMocks();
        // Mock both named and default for safety
        (fs.readdir as any).mockResolvedValue(['file1.ts', 'subdir']);
        (fs.stat as any).mockImplementation(async (p: any) => ({
            isDirectory: () => p.endsWith('subdir')
        }));
        
        plugin = new ExplorerPlugin(root);
        await new Promise(r => setTimeout(r, 100)); // Be generous with timeout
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
    });

    it('handles new file creation workflow', async () => {
        plugin.handleKey('n', { name: 'n' }, {} as any);
        plugin.handleKey('f', { name: '' }, {} as any);
        plugin.handleKey('t', { name: '' }, {} as any);
        
        (fs.ensureFile as any).mockResolvedValue(undefined);
        plugin.handleKey('', { name: 'enter' }, {} as any);
        
        await new Promise(r => setTimeout(r, 50));
        expect(fs.ensureFile).toHaveBeenCalled();
    });

    it('clamps selection to zero on negative move', () => {
        (plugin as any).selected = 1;
        plugin.handleKey('', { name: 'up' }, {} as any);
        expect((plugin as any).selected).toBe(0);
        plugin.handleKey('', { name: 'up' }, {} as any);
        expect((plugin as any).selected).toBe(0);
    });

    it('rejects invalid file names with slashes', async () => {
        plugin.handleKey('n', { name: 'n' }, {} as any);
        plugin.handleKey('a', { name: '' }, {} as any);
        plugin.handleKey('/', { name: '' }, {} as any);
        plugin.handleKey('b', { name: '' }, {} as any);
        
        const commands = await plugin.handleKey('', { name: 'enter' }, {} as any);
        expect(commands.some(c => (c as any).type === 'SetError')).toBe(true);
        expect(fs.ensureFile).not.toHaveBeenCalled();
    });
});
