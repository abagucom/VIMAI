import { describe, it, expect, vi, beforeEach } from 'vitest';
import { GitPlugin } from '../../../src/plugins/git/git.plugin';
import { GitService } from '../../../src/plugins/git/git.service';

vi.mock('../../../src/plugins/git/git.service');

describe('GitPlugin', () => {
    let plugin: GitPlugin;
    let mockService: any;

    beforeEach(async () => {
        vi.clearAllMocks();
        mockService = {
            getStatus: vi.fn().mockResolvedValue({ staged: [], modified: [], not_added: [] }),
            getBranches: vi.fn().mockResolvedValue({ current: 'main', all: ['main'] }),
            commit: vi.fn(),
            stageFile: vi.fn(),
            unstageFile: vi.fn(),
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

    it('typing c opens commit prompt and enter commits', async () => {
        await plugin.handleKey('c', { name: '' }, {} as any);
        expect((plugin as any).commitMode).toBe(true);

        await plugin.handleKey('f', { name: '' }, {} as any);
        await plugin.handleKey('i', { name: '' }, {} as any);
        await plugin.handleKey('x', { name: '' }, {} as any);
        expect((plugin as any).commitMessage).toBe('fix');

        mockService.commit.mockResolvedValue(undefined as any);
        await plugin.handleKey('', { name: 'enter' }, {} as any);

        expect(mockService.commit).toHaveBeenCalledWith('fix');
        expect((plugin as any).commitMode).toBe(false);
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
});
