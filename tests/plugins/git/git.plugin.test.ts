import { describe, it, expect, vi, beforeEach } from 'vitest';
import { GitPlugin } from '../../../plugins/git/git.plugin.js';
import { GitService } from '../../../plugins/git/git.service.js';

vi.mock('../../../plugins/git/git.service');

describe('GitPlugin', () => {
    let plugin: GitPlugin;
    let mockService: any;

    beforeEach(async () => {
        vi.clearAllMocks();
        mockService = {
            getStatus: vi.fn().mockResolvedValue({ staged: [], modified: [], not_added: [] }),
            getBranches: vi.fn().mockResolvedValue({ current: 'main', all: ['main'] }),
            commit: vi.fn(),
            commitAllModified: vi.fn(),
            commitAll: vi.fn(),
            stageFile: vi.fn(),
            unstageFile: vi.fn(),
            createBranch: vi.fn(),
            clone: vi.fn(),
            getDiff: vi.fn().mockResolvedValue(''),
        };
        vi.mocked(GitService).mockImplementation(function () {
            return mockService;
        } as any);

        plugin = new GitPlugin('/root');
        await new Promise(r => setTimeout(r, 20)); // wait for refresh
    });

    it('up/down keys update selection', async () => {
        expect((plugin as any).selected).toBe(0);
        await plugin.handleKey('', { name: 'down' }, {} as any);
        expect((plugin as any).selected).toBe(1);
        await plugin.handleKey('', { name: 'up' }, {} as any);
        expect((plugin as any).selected).toBe(0);
    });

    it('enter on refresh action calls service.getStatus', async () => {
        // Find refresh action index
        const refreshIndex = (plugin as any).items.findIndex((i: any) => i.payload === 'refresh');
        (plugin as any).selected = refreshIndex;

        await plugin.handleKey('', { name: 'enter' }, {} as any);
        expect(mockService.getStatus).toHaveBeenCalled();
    });

    it('runs the clicked git row through handleSelect', async () => {
        const refreshIndex = (plugin as any).items.findIndex((item: any) => item.payload === 'refresh');

        await plugin.handleSelect(refreshIndex);

        expect((plugin as any).selected).toBe(refreshIndex);
        expect(mockService.getStatus).toHaveBeenCalled();
    });

    it('typing c opens commit prompt and enter commits', async () => {
        await plugin.handleKey('c', { name: '' }, {} as any);
        expect((plugin as any).promptMode).toBe('commit');

        await plugin.handleKey('f', { name: '' }, {} as any);
        await plugin.handleKey('i', { name: '' }, {} as any);
        await plugin.handleKey('x', { name: '' }, {} as any);
        expect((plugin as any).promptValue).toBe('fix');

        mockService.commit.mockResolvedValue(undefined as any);
        await plugin.handleKey('', { name: 'enter' }, {} as any);

        expect(mockService.commit).toHaveBeenCalledWith('fix');
        expect((plugin as any).promptMode).toBe(null);
    });

    it('typing s on a file stages it', async () => {
        const fileItem = { type: 1, label: 'file.ts', staged: false }; // GitItemType.File = 1
        (plugin as any).items = [fileItem];
        (plugin as any).selected = 0;

        mockService.stageFile.mockResolvedValue(undefined as any);
        await plugin.handleKey('s', { name: '' }, {} as any);

        expect(mockService.stageFile).toHaveBeenCalledWith('file.ts');
    });

    it('rebuilds the git service when workspace roots change', async () => {
        plugin.onRootsChanged?.(['/alternate']);
        await new Promise(resolve => setTimeout(resolve, 0));

        expect(vi.mocked(GitService)).toHaveBeenLastCalledWith('/alternate');
    });

    it('supports branch creation and clone prompts', async () => {
        const newBranchIndex = (plugin as any).items.findIndex((item: any) => item.payload === 'new_branch');
        (plugin as any).selected = newBranchIndex;

        await plugin.handleKey('', { name: 'enter' }, {} as any);
        expect((plugin as any).promptMode).toBe('new_branch');

        await plugin.handleKey('f', { name: '' }, {} as any);
        await plugin.handleKey('e', { name: '' }, {} as any);
        await plugin.handleKey('a', { name: '' }, {} as any);
        await plugin.handleKey('t', { name: '' }, {} as any);
        await plugin.handleKey('', { name: 'enter' }, {} as any);
        expect(mockService.createBranch).toHaveBeenCalledWith('feat');

        const cloneIndex = (plugin as any).items.findIndex((item: any) => item.payload === 'clone');
        (plugin as any).selected = cloneIndex;
        await plugin.handleKey('', { name: 'enter' }, {} as any);
        await plugin.handleKey('h', { name: '' }, {} as any);
        await plugin.handleKey('t', { name: '' }, {} as any);
        await plugin.handleKey('t', { name: '' }, {} as any);
        await plugin.handleKey('p', { name: '' }, {} as any);
        await plugin.handleKey('s', { name: '' }, {} as any);
        await plugin.handleKey(':', { name: '' }, {} as any);
        await plugin.handleKey('/', { name: '' }, {} as any);
        await plugin.handleKey('/', { name: '' }, {} as any);
        await plugin.handleKey('e', { name: '' }, {} as any);
        await plugin.handleKey('x', { name: '' }, {} as any);
        await plugin.handleKey('a', { name: '' }, {} as any);
        await plugin.handleKey('m', { name: '' }, {} as any);
        await plugin.handleKey('p', { name: '' }, {} as any);
        await plugin.handleKey('l', { name: '' }, {} as any);
        await plugin.handleKey('e', { name: '' }, {} as any);
        await plugin.handleKey('.', { name: '' }, {} as any);
        await plugin.handleKey('c', { name: '' }, {} as any);
        await plugin.handleKey('o', { name: '' }, {} as any);
        await plugin.handleKey('m', { name: '' }, {} as any);
        await plugin.handleKey(' ', { name: '' }, {} as any);
        await plugin.handleKey('r', { name: '' }, {} as any);
        await plugin.handleKey('e', { name: '' }, {} as any);
        await plugin.handleKey('p', { name: '' }, {} as any);
        await plugin.handleKey('o', { name: '' }, {} as any);
        await plugin.handleKey('', { name: 'enter' }, {} as any);

        expect(mockService.clone).toHaveBeenCalledWith('https://example.com', 'repo', false);
    });

    it('opens the selected file and toggles diff preview', async () => {
        (plugin as any).items = [{ type: 1, label: 'file.ts', staged: false }];
        (plugin as any).selected = 0;
        mockService.getDiff.mockResolvedValue('+ change');

        const openCommands = await plugin.handleKey('o', { name: '' }, {} as any);
        expect(openCommands).toEqual([
            { type: 'OpenFile', payload: { path: '/root/file.ts', focus: true, add_to_open_editors: true } },
        ]);

        await plugin.handleKey('d', { name: '' }, {} as any);
        expect(mockService.getDiff).toHaveBeenCalledWith('file.ts', false);
        expect((plugin as any).diffPreview.length).toBeGreaterThan(0);
    });
});
