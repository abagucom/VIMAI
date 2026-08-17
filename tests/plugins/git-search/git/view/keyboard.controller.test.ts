import { beforeEach, describe, expect, it, vi } from 'vitest';
import { GitKeyboardController } from '../../../../../plugins/git/view/keyboard.controller.js';

describe('GitKeyboardController', () => {
    const handleSelect = vi.fn();
    const refresh = vi.fn();

    beforeEach(() => {
        vi.clearAllMocks();
        handleSelect.mockResolvedValue([{ type: 'OpenFile' }]);
        refresh.mockResolvedValue(undefined);
    });

    it('moves the selection with vim and arrow bindings', () => {
        expect(GitKeyboardController.handle('k', { name: 'k' }, { selected: 2, totalItems: 5 }, { handleSelect, refresh })).toEqual({
            selected: 1,
            commands: [],
        });
        expect(GitKeyboardController.handle('', { name: 'down' }, { selected: 2, totalItems: 5 }, { handleSelect, refresh })).toEqual({
            selected: 3,
            commands: [],
        });
    });

    it('clamps movement at the list bounds', () => {
        expect(GitKeyboardController.handle('', { name: 'up' }, { selected: 0, totalItems: 5 }, { handleSelect, refresh }).selected).toBe(0);
        expect(GitKeyboardController.handle('j', { name: 'j' }, { selected: 4, totalItems: 5 }, { handleSelect, refresh }).selected).toBe(4);
    });

    it('delegates select-like actions to handleSelect', async () => {
        const enterResult = GitKeyboardController.handle('', { name: 'enter' }, { selected: 1, totalItems: 3 }, { handleSelect, refresh });
        const stageResult = GitKeyboardController.handle('s', { name: 's' }, { selected: 1, totalItems: 3 }, { handleSelect, refresh });
        const unstageResult = GitKeyboardController.handle('u', { name: 'u' }, { selected: 1, totalItems: 3 }, { handleSelect, refresh });

        await expect(enterResult.commands).resolves.toEqual([{ type: 'OpenFile' }]);
        await expect(stageResult.commands).resolves.toEqual([{ type: 'OpenFile' }]);
        await expect(unstageResult.commands).resolves.toEqual([{ type: 'OpenFile' }]);
        expect(handleSelect).toHaveBeenCalledTimes(3);
    });

    it('refreshes on r and focuses the commit prompt on c', async () => {
        const refreshResult = GitKeyboardController.handle('r', { name: 'r' }, { selected: 1, totalItems: 3 }, { handleSelect, refresh });
        const commitResult = GitKeyboardController.handle('c', { name: 'c' }, { selected: 1, totalItems: 3 }, { handleSelect, refresh });

        await expect(refreshResult.commands).resolves.toEqual([]);
        expect(refresh).toHaveBeenCalledTimes(1);
        await expect(commitResult.commands).resolves.toEqual([
            { type: 'FocusTarget', payload: 'open_commit_prompt' },
        ]);
    });

    it('returns no commands for unsupported keys', () => {
        expect(GitKeyboardController.handle('x', { name: 'x' }, { selected: 1, totalItems: 3 }, { handleSelect, refresh })).toEqual({
            selected: 1,
            commands: [],
        });
    });
});