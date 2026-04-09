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
        };
        vi.mocked(GitService).mockImplementation(function() {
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
});
