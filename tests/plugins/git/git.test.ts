import { describe, it, expect, beforeEach, vi } from 'vitest';
import { GitPlugin, GitItemType } from '../../../src/plugins/git/git.plugin';
import { simpleGit } from 'simple-git';

vi.mock('simple-git');

describe('GitPlugin', () => {
    const root = '/workspace';
    let plugin: GitPlugin;
    let mockGit: any;

    beforeEach(async () => {
        vi.clearAllMocks();
        mockGit = {
            status: vi.fn().mockResolvedValue({
                staged: ['staged.txt'],
                modified: ['modified.txt'],
                not_added: ['new.txt']
            }),
            branch: vi.fn().mockResolvedValue({ current: 'main', all: ['main', 'dev'] })
        };
        vi.mocked(simpleGit).mockReturnValue(mockGit);
        
        plugin = new GitPlugin(root);
        await new Promise(r => setTimeout(r, 10)); // Wait for refresh
    });

    it('initial load builds items', () => {
        const items = (plugin as any).items;
        expect(items.some((i: any) => i.label === 'Branch: main')).toBe(true);
        expect(items.some((i: any) => i.label === 'staged.txt')).toBe(true);
        expect(items.some((i: any) => i.label === 'modified.txt')).toBe(true);
        expect(items.some((i: any) => i.label === 'new.txt')).toBe(true);
    });

    it('handleKey j/k updates selection', () => {
        expect((plugin as any).selected).toBe(0);
        plugin.handleKey('', { name: 'down' }, {} as any);
        expect((plugin as any).selected).toBe(1);
        plugin.handleKey('', { name: 'up' }, {} as any);
        expect((plugin as any).selected).toBe(0);
    });

    it('handleKey Enter on Refresh action triggers refresh', async () => {
        (plugin as any).selected = 1; // Refresh action index
        mockGit.status.mockClear();
        
        plugin.handleKey('', { name: 'enter' }, {} as any);
        expect(mockGit.status).toHaveBeenCalled();
    });

    it('persistState and restoreState round trip', () => {
        plugin.restoreState(root, { selected: 10 });
        const persisted = plugin.persistState();
        expect(persisted.selected).toBe(10);
    });
});
