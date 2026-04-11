import { describe, it, expect, beforeEach, vi } from 'vitest';
import { ExplorerPlugin } from '../../../src/plugins/explorer/explorer.plugin.js';
import { ExplorerService } from '../../../src/plugins/explorer/explorer.service.js';

vi.mock('../../../src/plugins/explorer/explorer.service', () => {
    const mockService = {
        scanRoots: vi.fn().mockResolvedValue([
            { path: '/workspace/file1.ts', isDir: false, depth: 0, rootIndex: 0 },
            { path: '/workspace/subdir', isDir: true, depth: 0, rootIndex: 0 }
        ]),
        createEntry: vi.fn().mockResolvedValue(undefined)
    };
    return {
        ExplorerService: vi.fn().mockImplementation(function () {
            return mockService;
        })
    };
});

describe('ExplorerPlugin', () => {
    const root = '/workspace';
    let plugin: ExplorerPlugin;
    let mockService: any;

    beforeEach(async () => {
        vi.clearAllMocks();
        plugin = new ExplorerPlugin(root);
        mockService = (plugin as any).service;
        await plugin.refresh();
    });

    it('initial load scans directory', () => {
        expect((plugin as any).items.length).toBe(2);
        expect((plugin as any).items[0].path).toContain('file1.ts');
        expect((plugin as any).items[1].path).toContain('subdir');
    });

    it('handleKey j/k updates selection', () => {
        expect((plugin as any).selected).toBe(0);
        void plugin.handleKey('', { name: 'j' }, {} as any);
        expect((plugin as any).selected).toBe(1);
    });

    it('previews the selected file when navigating with j/k', async () => {
        const commands = await plugin.handleKey('', { name: 'j' }, {} as any);

        expect(commands).toEqual([]);

        const previousCommands = await plugin.handleKey('', { name: 'k' }, {} as any);
        expect(previousCommands).toEqual([
            {
                type: 'OpenFile',
                payload: {
                    path: '/workspace/file1.ts',
                    focus: false,
                    add_to_open_editors: false,
                },
            },
        ]);
    });

    it('handles new file creation workflow', async () => {
        plugin.handleKey('n', { name: 'n' }, {} as any);
        plugin.handleKey('f', { name: '' }, {} as any);
        plugin.handleKey('t', { name: '' }, {} as any);

        await plugin.handleKey('', { name: 'enter' }, {} as any);
        expect(mockService.createEntry).toHaveBeenCalled();
    });

    it('clamps selection to zero on negative move', () => {
        (plugin as any).selected = 1;
        void plugin.handleKey('', { name: 'k' }, {} as any);
        expect((plugin as any).selected).toBe(0);
        void plugin.handleKey('', { name: 'k' }, {} as any);
        expect((plugin as any).selected).toBe(0);
    });

    it('opens files in the background when navigating right on a file', async () => {
        const commands = await plugin.handleKey('', { name: 'right' }, {} as any);

        expect(commands).toEqual([
            {
                type: 'OpenFile',
                payload: {
                    path: '/workspace/file1.ts',
                    focus: false,
                    add_to_open_editors: true,
                },
            },
        ]);
    });

    it('expands directories without rebasing the root when navigating right', async () => {
        (plugin as any).selected = 1;

        const commands = await plugin.handleKey('', { name: 'right' }, {} as any);

        expect(commands).toEqual([]);
        expect(plugin.persistState().roots).toEqual(['/workspace']);
        expect(plugin.persistState().expanded).toContain('/workspace/subdir');
    });

    it('rebases the workspace root when opening a directory with enter', async () => {
        (plugin as any).selected = 1;

        const commands = await plugin.handleKey('', { name: 'enter' }, {} as any);

        expect(commands).toEqual([{ type: 'SetWorkspacePath', payload: '/workspace/subdir' }]);
        expect(plugin.persistState().roots).toEqual(['/workspace/subdir']);
    });

    it('previews file selection changes without rebasing or focusing the editor pane', async () => {
        const commands = await plugin.handleSelect(0);

        expect(commands).toEqual([
            {
                type: 'OpenFile',
                payload: {
                    path: '/workspace/file1.ts',
                    focus: false,
                    add_to_open_editors: false,
                },
            },
        ]);
    });

    it('does not open directories when selection changes', async () => {
        const commands = await plugin.handleSelect(1);

        expect(commands).toEqual([]);
        expect(plugin.persistState().roots).toEqual(['/workspace']);
    });

    it('waits for refresh completion before resolving directory navigation', async () => {
        let releaseRefresh: (() => void) | null = null;
        mockService.scanRoots.mockImplementationOnce(() => new Promise(resolve => {
            releaseRefresh = () => resolve([
                { path: '/workspace/file1.ts', isDir: false, depth: 0, rootIndex: 0 },
                { path: '/workspace/subdir', isDir: true, depth: 0, rootIndex: 0 },
            ]);
        }));
        (plugin as any).selected = 1;

        let resolved = false;
        const pending = plugin.handleKey('', { name: 'right' }, {} as any).then(result => {
            resolved = true;
            return result;
        });

        await Promise.resolve();
        expect(resolved).toBe(false);

        releaseRefresh?.();
        await pending;

        expect(resolved).toBe(true);
    });

    it('rejects invalid file names with slashes', async () => {
        await plugin.handleKey('n', { name: 'n' }, {} as any);
        await plugin.handleKey('f', { name: 'f' }, {} as any);
        await plugin.handleKey('a', { name: '' }, {} as any);
        await plugin.handleKey('/', { name: '' }, {} as any);
        await plugin.handleKey('b', { name: '' }, {} as any);

        const commands = await plugin.handleKey('', { name: 'enter' }, {} as any);
        expect(commands.some((c: any) => c.type === 'SetError')).toBe(true);
        expect(mockService.createEntry).not.toHaveBeenCalled();
    });

    it('updates roots when the host workspace changes', async () => {
        plugin.onRootsChanged?.(['/alternate']);
        await plugin.refresh();

        expect(mockService.scanRoots).toHaveBeenLastCalledWith(['/alternate'], expect.any(Set));
    });
});
