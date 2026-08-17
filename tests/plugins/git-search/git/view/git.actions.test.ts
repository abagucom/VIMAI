import { beforeEach, describe, expect, it, vi } from 'vitest';
import { GitActions } from '../../../../../plugins/git/view/git.actions.js';
import { GitItemType } from '../../../../../plugins/git/core/git.types.js';

describe('GitActions', () => {
    let service: {
        stageFile: ReturnType<typeof vi.fn>;
        unstageFile: ReturnType<typeof vi.fn>;
        checkout: ReturnType<typeof vi.fn>;
        fetch: ReturnType<typeof vi.fn>;
        stageAll: ReturnType<typeof vi.fn>;
        unstageAll: ReturnType<typeof vi.fn>;
        push: ReturnType<typeof vi.fn>;
        pull: ReturnType<typeof vi.fn>;
        undoLastCommit: ReturnType<typeof vi.fn>;
        discardUncommittedChanges: ReturnType<typeof vi.fn>;
        fetchAndMergeMainOrMaster: ReturnType<typeof vi.fn>;
    };
    let refresh: ReturnType<typeof vi.fn<() => Promise<void>>>;

    beforeEach(() => {
        service = {
            stageFile: vi.fn().mockResolvedValue(undefined),
            unstageFile: vi.fn().mockResolvedValue(undefined),
            checkout: vi.fn().mockResolvedValue(undefined),
            fetch: vi.fn().mockResolvedValue(undefined),
            stageAll: vi.fn().mockResolvedValue(undefined),
            unstageAll: vi.fn().mockResolvedValue(undefined),
            push: vi.fn().mockResolvedValue(undefined),
            pull: vi.fn().mockResolvedValue(undefined),
            undoLastCommit: vi.fn().mockResolvedValue(undefined),
            discardUncommittedChanges: vi.fn().mockResolvedValue(undefined),
            fetchAndMergeMainOrMaster: vi.fn().mockResolvedValue(undefined),
        };
        refresh = vi.fn(async (): Promise<void> => undefined);
    });

    it('stages, unstages, and switches branches from selected items', async () => {
        await GitActions.handleItemSelect(
            { type: GitItemType.File, label: 'file.ts', staged: false },
            service as any,
            refresh,
            vi.fn()
        );
        expect(service.stageFile).toHaveBeenCalledWith('file.ts');

        await GitActions.handleItemSelect(
            { type: GitItemType.File, label: 'file.ts', staged: true },
            service as any,
            refresh,
            vi.fn()
        );
        expect(service.unstageFile).toHaveBeenCalledWith('file.ts');

        await GitActions.handleItemSelect(
            { type: GitItemType.Branch, label: 'feature', staged: false },
            service as any,
            refresh,
            vi.fn()
        );
        expect(service.checkout).toHaveBeenCalledWith('feature');
        expect(refresh).toHaveBeenCalledTimes(3);
    });

    it('executes sidebar actions and returns status commands', async () => {
        await expect(GitActions.execute('fetch', service as any, refresh)).resolves.toEqual([
            { type: 'SetStatus', payload: 'Fetched changes' },
        ]);
        expect(service.fetch).toHaveBeenCalled();

        await expect(GitActions.execute('stage_all', service as any, refresh)).resolves.toEqual([]);
        expect(service.stageAll).toHaveBeenCalled();

        await expect(GitActions.execute('unstage_all', service as any, refresh)).resolves.toEqual([
            { type: 'SetStatus', payload: 'Unstaged all changes' },
        ]);
        expect(service.unstageAll).toHaveBeenCalled();

        await expect(GitActions.execute('push', service as any, refresh)).resolves.toEqual([
            { type: 'SetStatus', payload: 'Pushed changes' },
        ]);
        expect(service.push).toHaveBeenCalled();

        await expect(GitActions.execute('pull', service as any, refresh)).resolves.toEqual([
            { type: 'SetStatus', payload: 'Pulled changes' },
        ]);
        expect(service.pull).toHaveBeenCalled();

        await expect(GitActions.execute('commit', service as any, refresh)).resolves.toEqual([
            { type: 'FocusTarget', payload: 'open_commit_prompt' },
        ]);

        await expect(GitActions.execute('new_branch', service as any, refresh)).resolves.toEqual([
            { type: 'FocusTarget', payload: 'open_branch_prompt' },
        ]);

        await expect(GitActions.execute('clone_recursive', service as any, refresh)).resolves.toEqual([
            { type: 'FocusTarget', payload: 'open_clone_recursive_prompt' },
        ]);
    });
});
