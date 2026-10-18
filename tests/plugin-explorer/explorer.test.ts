import fs from 'fs-extra';
import { describe, it, expect, beforeEach, vi } from 'vitest';
import { ExplorerPlugin } from '../../plugins/plugin-explorer/explorer.plugin.js';

const EXPLORER_DIVIDER_80 = '─'.repeat(80);
const mockCommitStaged = vi.fn().mockResolvedValue('feat: commit staged explorer changes');
const mockGetStagedFiles = vi.fn().mockResolvedValue([]);
const mockRevertAllUnstaged = vi.fn().mockResolvedValue(undefined);
const mockStageAll = vi.fn().mockResolvedValue(undefined);
const mockStageAllAndCommit = vi.fn().mockResolvedValue('feat: stage and commit explorer changes');
const mockStageAllTrackedAndCommit = vi.fn().mockResolvedValue('feat: stage tracked and commit explorer changes');
const mockUnstageAll = vi.fn().mockResolvedValue(undefined);
const mockUnstageFiles = vi.fn().mockResolvedValue(undefined);

const explorerConfig = {
    explorer: {
        ai_commit: {
            endpoint: 'http://127.0.0.1:11434/api/generate',
            model: 'gemma-3-270m-q4_k_m',
            use_thinking_model: false,
            timeout_secs: 30,
        },
        shortcuts: {
            tree_up: ['k', 'up'],
            tree_down: ['j', 'down'],
            tree_open: ['l', 'right'],
            tree_select: ['enter'],
            tree_toggle: ['space'],
            tree_parent: ['h', 'esc', 'left', 'backspace'],
            tree_cancel: ['esc'],
            tree_open_prefix: ['o'],
            tree_open_file: ['f'],
            tree_open_dir: ['d'],
            tree_open_workspace: ['w'],
            tree_remove_external: ['x'],
            tree_create_dir_prefix: ['n'],
            tree_create_dir: ['d'],
            tree_create_file: ['f'],
            tree_delete_prefix: ['d'],
            tree_delete_file: ['f'],
            tree_delete_dir: ['d'],
            tree_restore_prefix: ['r'],
            tree_restore_file: ['f'],
            tree_restore_dir: ['d'],
        },
    },
} as any;

vi.mock('../../plugins/plugin-explorer-git/explorer.git-actions.js', () => ({
    EXPLORER_GIT_ACTIONS: [
        { id: 'stage-all', label: 'Stage All' },
        { id: 'stage-all-tracked', label: 'Stage All Tracked' },
        { id: 'stage-all-and-commit', label: 'Stage All and Commit' },
        { id: 'stage-all-tracked-and-commit', label: 'Stage All Tracked and Commit' },
        { id: 'commit-staged', label: 'Commit Staged' },
        { id: 'unstage-all', label: 'Unstage All' },
        { id: 'revert-all-unstaged', label: 'Revert All Unstaged' },
        { id: 'staged-files', label: 'Staged Files' },
    ],
    ExplorerGitActionRunner: vi.fn().mockImplementation(function () {
        return {
            getStagedFiles: mockGetStagedFiles,
            stageAll: mockStageAll,
            stageAllAndCommit: mockStageAllAndCommit,
            stageAllTrackedAndCommit: mockStageAllTrackedAndCommit,
            commitStaged: mockCommitStaged,
            unstageAll: mockUnstageAll,
            revertAllUnstaged: mockRevertAllUnstaged,
            unstageFiles: mockUnstageFiles,
        };
    }),
}));

vi.mock('../../plugins/plugin-explorer/explorer.service.js', () => {
    const scanEntries = (roots: string[]) => {
        if (roots[0] === '/') {
            return [
                { path: '/workspace', isDir: true, depth: 0, rootIndex: 0 },
                { path: '/tmp', isDir: true, depth: 0, rootIndex: 0 },
            ];
        }

        if (roots[0] === '/picker') {
            return [
                { path: '/picker/projects', isDir: true, depth: 0, rootIndex: 0 },
                { path: '/picker/example.workspace', isDir: false, depth: 0, rootIndex: 0 },
                { path: '/picker/readme.md', isDir: false, depth: 0, rootIndex: 0 },
            ];
        }

        if (roots[0] === '/picker/projects') {
            return [
                { path: '/picker/projects/demo.workspace', isDir: false, depth: 0, rootIndex: 0 },
            ];
        }

        if (roots[0] === '/workspace/subdir') {
            return [
                { path: '/workspace/subdir/nested.ts', isDir: false, depth: 0, rootIndex: 0 },
            ];
        }

        return [
            { path: '/workspace/file1.ts', isDir: false, depth: 0, rootIndex: 0 },
            { path: '/workspace/subdir', isDir: true, depth: 0, rootIndex: 0 },
        ];
    };

    const mockService = {
        scanRoots: vi.fn().mockImplementation((roots: string[]) => Promise.resolve(scanEntries(roots))),
        scanDirectoryContents: vi.fn().mockImplementation((dir: string, depth: number, rootIndex: number) => Promise.resolve(
            scanEntries([dir]).map(item => ({
                ...item,
                depth: item.depth + depth,
                rootIndex,
            }))
        )),
        createEntry: vi.fn().mockResolvedValue(undefined),
        deleteEntry: vi.fn().mockResolvedValue('/tmp/.vimai_trash/12345_file.ts'),
        restoreEntry: vi.fn().mockResolvedValue(undefined),
        decorateGitStatuses: vi.fn().mockImplementation((items: any[]) => Promise.resolve(items)),
        resolveGitRepoRoot: vi.fn().mockResolvedValue('/workspace'),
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
        mockGetStagedFiles.mockResolvedValue([]);
        plugin = new ExplorerPlugin(root);
        mockService = (plugin as any).service;
        await plugin.refresh();
    });

    it('initial load scans directory', () => {
        expect((plugin as any).items.length).toBe(2);
        expect((plugin as any).items[0].path).toContain('file1.ts');
        expect((plugin as any).items[1].path).toContain('subdir');
    });

    it('renders the absolute root path and divider above explorer items', () => {
        const lines = plugin.renderLines(12);

        expect(lines[0]).toBe('/workspace');
        expect(lines[1]).toBe('────────────');
        expect(lines[2]).toContain('file1.ts');
    });

    it('renders explorer git actions below the tree after a divider', () => {
        const lines = plugin.renderLines(80);

        expect(lines[4]).toBe(EXPLORER_DIVIDER_80);
        expect(lines[5]).toBe('  Stage All');
        expect(lines[6]).toBe('  Stage All Tracked');
        expect(lines[7]).toBe('  Stage All and Commit');
        expect(lines[8]).toBe('  Stage All Tracked and Commit');
        expect(lines[9]).toBe('  Commit Staged');
        expect(lines[10]).toBe('  Unstage All');
        expect(lines[11]).toBe('  Revert All Unstaged');
        expect(lines[12]).toBe('  ▸ Staged Files');
    });

    it('renders git badges for modified and staged explorer entries', async () => {
        mockService.scanRoots.mockResolvedValueOnce([
            { path: '/workspace/file1.ts', isDir: false, depth: 0, rootIndex: 0 },
            { path: '/workspace/subdir', isDir: true, depth: 0, rootIndex: 0 },
            { path: '/workspace/untracked.ts', isDir: false, depth: 0, rootIndex: 0 },
        ]);
        mockService.decorateGitStatuses.mockResolvedValueOnce([
            { path: '/workspace/file1.ts', isDir: false, depth: 0, rootIndex: 0, gitStatus: 'modified' },
            { path: '/workspace/subdir', isDir: true, depth: 0, rootIndex: 0, gitStatus: 'staged-updated' },
            { path: '/workspace/untracked.ts', isDir: false, depth: 0, rootIndex: 0, gitStatus: 'untracked' },
        ]);

        await plugin.refresh();

        const lines = plugin.renderLines(80);

        expect(lines[2]).toContain('{green-fg}*{/green-fg}');
        expect(lines[2]).toContain('file1.ts');
        expect(lines[3]).toContain('{green-fg}*{/green-fg}');
        expect(lines[3]).toContain('subdir');
        expect(lines[4]).toContain('{green-fg}U{/green-fg}');
        expect(lines[4]).toContain('untracked.ts');
    });

    it('offsets the selected row index to account for explorer header lines', () => {
        expect(plugin.selectedIndex()).toBe(2);
    });

    it('renders a divider between the workspace save location and the folder list', async () => {
        await plugin.beginWorkspaceShortcutSave('/picker', 'demo');

        const lines = plugin.renderLines(24);

        expect(lines[0]).toBe('save workspace> demo_');
        expect(lines[1]).toBe('location> /picker');
        expect(lines[2]).toBe('────────────────────────');
        expect(lines[3]).toContain('projects');
    });

    it('handleKey j/k updates selection', () => {
        expect((plugin as any).selected).toBe(0);
        void plugin.handleKey('', { name: 'j', sequence: 'j' }, explorerConfig);
        expect((plugin as any).selected).toBe(1);
    });

    it('previews the selected file when navigating with j/k', async () => {
        const commands = await plugin.handleKey('', { name: 'j', sequence: 'j' }, explorerConfig);

        expect(commands).toEqual([]);

        const previousCommands = await plugin.handleKey('', { name: 'k', sequence: 'k' }, explorerConfig);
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
        plugin.handleKey('n', { name: 'n', sequence: 'n' }, explorerConfig);
        plugin.handleKey('f', { name: 'f', sequence: 'f' }, explorerConfig);
        plugin.handleKey('t', { name: '', sequence: 't' }, explorerConfig);

        await plugin.handleKey('', { name: 'enter', sequence: '\r' }, explorerConfig);
        expect(mockService.createEntry).toHaveBeenCalled();
    });

    it('creates a directory using the directory creation shortcut', async () => {
        await plugin.handleKey('n', { name: 'n', sequence: 'n' }, explorerConfig);
        await plugin.handleKey('d', { name: 'd', sequence: 'd' }, explorerConfig);
        await plugin.handleKey('s', { name: 's', sequence: 's' }, explorerConfig);
        await plugin.handleKey('r', { name: 'r', sequence: 'r' }, explorerConfig);
        await plugin.handleKey('c', { name: 'c', sequence: 'c' }, explorerConfig);
        await plugin.handleKey('', { name: 'enter', sequence: '\r' }, explorerConfig);

        expect(mockService.createEntry).toHaveBeenCalledWith('/workspace', 'src', true);
    });

    it('deletes a file using the file delete shortcut', async () => {
        await plugin.handleKey('d', { name: 'd', sequence: 'd' }, explorerConfig);

        let lines = plugin.renderLines(80);
        expect(lines).toContain('delete> f:file | d:directory | Esc:cancel');

        await plugin.handleKey('f', { name: 'f', sequence: 'f' }, explorerConfig);

        expect(mockService.deleteEntry).toHaveBeenCalledWith('/workspace/file1.ts');

        lines = plugin.renderLines(80);
        expect(lines[0]).toBe('deleted> file1.ts');
    });

    it('deletes a directory using the directory delete shortcut', async () => {
        (plugin as any).selected = 1;
        await plugin.handleKey('d', { name: 'd', sequence: 'd' }, explorerConfig);
        await plugin.handleKey('d', { name: 'd', sequence: 'd' }, explorerConfig);

        expect(mockService.deleteEntry).toHaveBeenCalledWith('/workspace/subdir');

        const lines = plugin.renderLines(80);
        expect(lines[0]).toBe('deleted> subdir');
    });

    it('restores a deleted item using the restore shortcut', async () => {
        // First delete a file to populate the deletedStack
        await plugin.handleKey('d', { name: 'd', sequence: 'd' }, explorerConfig);
        await plugin.handleKey('f', { name: 'f', sequence: 'f' }, explorerConfig);

        // Then restore it
        await plugin.handleKey('r', { name: 'r', sequence: 'r' }, explorerConfig);

        let lines = plugin.renderLines(80);
        expect(lines).toContain('restore> f:file | d:directory | Esc:cancel');

        await plugin.handleKey('f', { name: 'f', sequence: 'f' }, explorerConfig);

        expect(mockService.restoreEntry).toHaveBeenCalledWith('/tmp/.vimai_trash/12345_file.ts', '/workspace/file1.ts');

        lines = plugin.renderLines(80);
        expect(lines[0]).toBe('restored> file1.ts');
    });

    it('cancels file deletion when pressing escape', async () => {
        await plugin.handleKey('o', { name: 'o', sequence: 'o' }, explorerConfig);

        const lines = plugin.renderLines(80);

        expect(lines[0]).toBe('open> f:file | d:dir | w:workspace | Esc:cancel');
        expect(plugin.selectedIndex()).toBe(1);
    });

    it('wraps selection from top to bottom when navigating backward with k', () => {
        expect((plugin as any).selected).toBe(0);

        void plugin.handleKey('', { name: 'k', sequence: 'k' }, explorerConfig);

        const lastIndex = plugin.currentSelectableCount() - 1;
        expect((plugin as any).selected).toBe(lastIndex);
    });

    it('wraps selection from bottom to top when navigating forward with j', () => {
        const lastIndex = plugin.currentSelectableCount() - 1;
        (plugin as any).selected = lastIndex;

        void plugin.handleKey('', { name: 'j', sequence: 'j' }, explorerConfig);

        expect((plugin as any).selected).toBe(0);
    });

    it('wraps selection at the edges for arrow-key navigation', async () => {
        const lastIndex = plugin.currentSelectableCount() - 1;
        let commands = await plugin.handleKey('', { name: 'up', sequence: '\u001b[A' }, explorerConfig);

        expect((plugin as any).selected).toBe(lastIndex);
        expect(commands).toEqual([]);

        commands = await plugin.handleKey('', { name: 'down', sequence: '\u001b[B' }, explorerConfig);

        expect((plugin as any).selected).toBe(0);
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

    it('reaches the last explorer item with repeated arrow navigation without skipping it', async () => {
        (plugin as any).items = [
            { path: '/workspace/file1.ts', isDir: false, depth: 0, rootIndex: 0 },
            { path: '/workspace/file2.ts', isDir: false, depth: 0, rootIndex: 0 },
            { path: '/workspace/subdir', isDir: true, depth: 0, rootIndex: 0 },
        ];
        (plugin as any).selected = 0;

        let commands = await plugin.handleKey('', { name: 'down', sequence: '\u001b[B' }, explorerConfig);
        expect((plugin as any).selected).toBe(1);
        expect(commands).toEqual([
            {
                type: 'OpenFile',
                payload: {
                    path: '/workspace/file2.ts',
                    focus: false,
                    add_to_open_editors: false,
                },
            },
        ]);

        commands = await plugin.handleKey('', { name: 'down', sequence: '\u001b[B' }, explorerConfig);
        expect((plugin as any).selected).toBe(2);
        expect(commands).toEqual([]);
    });

    it('moves from the last explorer item into the first git action when navigating down', async () => {
        (plugin as any).items = [
            { path: '/workspace/file1.ts', isDir: false, depth: 0, rootIndex: 0 },
            { path: '/workspace/file2.ts', isDir: false, depth: 0, rootIndex: 0 },
            { path: '/workspace/subdir', isDir: true, depth: 0, rootIndex: 0 },
        ];
        (plugin as any).workspaceItemCount = 3;
        (plugin as any).selected = 2;

        const commands = await plugin.handleKey('', { name: 'down', sequence: '\u001b[B' }, explorerConfig);

        expect((plugin as any).selected).toBe(3);
        expect(commands).toEqual([]);
        expect(plugin.selectedIndex()).toBe(6);
    });

    it('opens files in the background when navigating right on a file', async () => {
        const commands = await plugin.handleKey('', { name: 'right', sequence: '\u001b[C' }, explorerConfig);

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

    it('executes stage all from the explorer git action list', async () => {
        (plugin as any).selected = 2;

        const commands = await plugin.handleKey('', { name: 'enter', sequence: '\r' }, explorerConfig);

        expect(mockStageAll).toHaveBeenCalledWith('/workspace');
        expect(commands).toEqual([]);

        const lines = plugin.renderLines(80);
        expect(lines[5]).toBe('> Stage All');
        expect(lines[6]).toBe('    msg> Staged all changes.');
    });

    it('executes stage all and commit from the explorer git action list', async () => {
        (plugin as any).selected = 4;

        const commands = await plugin.handleKey('', { name: 'enter', sequence: '\r' }, explorerConfig);

        expect(mockStageAllAndCommit).toHaveBeenCalledWith('/workspace', explorerConfig);
        expect(commands).toEqual([]);

        const lines = plugin.renderLines(80);
        expect(lines[7]).toBe('> Stage All and Commit');
        expect(lines[8]).toBe('    msg> feat: stage and commit explorer changes');
    });

    it('executes stage all tracked and commit from the explorer git action list', async () => {
        (plugin as any).selected = 5;

        const commands = await plugin.handleKey('', { name: 'enter', sequence: '\r' }, explorerConfig);

        expect(mockStageAllTrackedAndCommit).toHaveBeenCalledWith('/workspace', explorerConfig);
        expect(commands).toEqual([]);

        const lines = plugin.renderLines(80);
        expect(lines[8]).toBe('> Stage All Tracked and Commit');
        expect(lines[9]).toBe('    msg> feat: stage tracked and commit explorer changes');
    });

    it('executes commit staged from the explorer git action list', async () => {
        (plugin as any).selected = 6;

        const commands = await plugin.handleKey('', { name: 'right', sequence: '\u001b[C' }, explorerConfig);

        expect(mockCommitStaged).toHaveBeenCalledWith('/workspace', explorerConfig);
        expect(commands).toEqual([]);

        const lines = plugin.renderLines(80);
        expect(lines[9]).toBe('> Commit Staged');
        expect(lines[10]).toBe('    msg> feat: commit staged explorer changes');
    });

    it('executes unstage all from the explorer git action list', async () => {
        (plugin as any).selected = 7;

        const commands = await plugin.handleKey('', { name: 'enter', sequence: '\r' }, explorerConfig);

        expect(mockUnstageAll).toHaveBeenCalledWith('/workspace');
        expect(commands).toEqual([]);

        const lines = plugin.renderLines(80);
        expect(lines[10]).toBe('> Unstage All');
        expect(lines[11]).toBe('    msg> Unstaged all changes.');
    });

    it('executes revert all unstaged from the explorer git action list', async () => {
        (plugin as any).selected = 8;

        const commands = await plugin.handleKey('', { name: 'enter', sequence: '\r' }, explorerConfig);

        expect(mockRevertAllUnstaged).toHaveBeenCalledWith('/workspace');
        expect(commands).toEqual([]);

        const lines = plugin.renderLines(80);
        expect(lines[11]).toBe('> Revert All Unstaged');
        expect(lines[12]).toBe('    msg> Reverted all unstaged changes.');
    });

    it('expands staged files and unstages the selected staged files', async () => {
        mockGetStagedFiles.mockResolvedValue(['src/app.ts', 'README.md']);
        await plugin.refresh();
        (plugin as any).selected = 9;

        await plugin.handleKey('', { name: 'enter', sequence: '\r' }, explorerConfig);

        let lines = plugin.renderLines(80);
        expect(lines[12]).toBe('> ▾ Staged Files');
        expect(lines[13]).toBe('    {red-fg}-{/red-fg} [ ] src/app.ts');
        expect(lines[14]).toBe('    {red-fg}-{/red-fg} [ ] README.md');

        await plugin.handleSelect(13);
        await plugin.handleKey(' ', { name: 'space', sequence: ' ' }, explorerConfig);
        await plugin.handleSelect(14);
        await plugin.handleKey(' ', { name: 'space', sequence: ' ' }, explorerConfig);

        lines = plugin.renderLines(80);
        expect(lines[13]).toBe('    {red-fg}-{/red-fg} [x] src/app.ts');
        expect(lines[14]).toBe('>   {red-fg}-{/red-fg} [x] README.md');

        const commands = await plugin.handleKey('', { name: 'enter', sequence: '\r' }, explorerConfig);

        expect(mockUnstageFiles).toHaveBeenCalledWith('/workspace', ['src/app.ts', 'README.md']);
        expect(commands).toEqual([]);

        lines = plugin.renderLines(80);
        expect(lines[12]).toBe('> ▾ Staged Files');
        expect(lines[15]).toBe('    msg> Unstaged selected staged files.');
    });

    it('expands directories without rebasing the root when navigating right', async () => {
        (plugin as any).selected = 1;

        const commands = await plugin.handleKey('', { name: 'right', sequence: '\u001b[C' }, explorerConfig);

        expect(commands).toEqual([]);
        expect(plugin.persistState().roots).toEqual(['/workspace']);
        expect(plugin.persistState().expanded).toContain('/workspace/subdir');
    });

    it.each(['left', 'escape'])('collapses an expanded folder before going to the parent when navigating with %s', async keyName => {
        (plugin as any).selected = 1;
        await plugin.handleKey('', { name: 'right', sequence: '\u001b[C' }, explorerConfig);

        const commands = await plugin.handleKey('', { name: keyName, sequence: keyName === 'escape' ? '\u001b' : '\u001b[D' }, explorerConfig);

        expect(commands).toEqual([]);
        expect(plugin.persistState().roots).toEqual(['/workspace']);
        expect(plugin.persistState().expanded).not.toContain('/workspace/subdir');
        expect((plugin as any).selected).toBe(1);
    });

    it('rebases the workspace root when opening a directory with enter', async () => {
        (plugin as any).selected = 1;

        const commands = await plugin.handleKey('', { name: 'enter', sequence: '\r' }, explorerConfig);

        expect(commands).toEqual([{ type: 'SetWorkspacePath', payload: '/workspace/subdir' }]);
        expect(plugin.persistState().roots).toEqual(['/workspace/subdir']);
    });

    it('ignores a duplicate enter while rebasing into a selected dir', async () => {
        (plugin as any).items = [
            { path: '/workspace/alpha', isDir: true, depth: 0, rootIndex: 0 },
            { path: '/workspace/subdir', isDir: true, depth: 0, rootIndex: 0 },
        ];
        (plugin as any).workspaceItemCount = 2;
        (plugin as any).selected = 1;

        let releaseRefresh: (() => void) | undefined;
        mockService.scanRoots.mockImplementationOnce(() => new Promise(resolve => {
            releaseRefresh = () => resolve([
                { path: '/workspace/subdir/nested.ts', isDir: false, depth: 0, rootIndex: 0 },
            ]);
        }));

        const firstEnter = plugin.handleKey('', { name: 'enter', sequence: '\r' }, explorerConfig);
        const secondEnter = plugin.handleKey('', { name: 'enter', sequence: '\r' }, explorerConfig);

        releaseRefresh?.();

        await expect(firstEnter).resolves.toEqual([{ type: 'SetWorkspacePath', payload: '/workspace/subdir' }]);
        await expect(secondEnter).resolves.toEqual([]);
        expect(plugin.persistState().roots).toEqual(['/workspace/subdir']);
    });

    it('ignores the first list selection event immediately after rebasing into a directory with enter', async () => {
        (plugin as any).selected = 1;

        await plugin.handleKey('', { name: 'enter', sequence: '\r' }, explorerConfig);
        const commands = await plugin.handleSelect(2);

        expect(commands).toEqual([]);
        expect(plugin.persistState().roots).toEqual(['/workspace/subdir']);
        expect(plugin.selectedIndex()).toBe(2);
    });

    it.each(['left', 'escape'])('shows the parent folder when a selected folder is already collapsed and navigating with %s', async keyName => {
        (plugin as any).selected = 1;

        const commands = await plugin.handleKey('', { name: keyName, sequence: keyName === 'escape' ? '\u001b' : '\u001b[D' }, explorerConfig);

        expect(commands).toEqual([{ type: 'SetWorkspacePath', payload: '/' }]);
        expect(plugin.persistState().roots).toEqual(['/']);
        expect((plugin as any).items).toEqual([
            { path: '/workspace', isDir: true, depth: 0, rootIndex: 0 },
            { path: '/tmp', isDir: true, depth: 0, rootIndex: 0 },
        ]);
    });

    it.each(['left', 'h', 'escape', 'backspace'])('shows the parent folder when navigating from a file with %s', async keyName => {
        const sequence = keyName === 'escape'
            ? '\u001b'
            : keyName === 'backspace'
                ? '\u007f'
                : keyName;
        const commands = await plugin.handleKey('', { name: keyName, sequence }, explorerConfig);

        expect(commands).toEqual([{ type: 'SetWorkspacePath', payload: '/' }]);
        expect(plugin.persistState().roots).toEqual(['/']);
        expect((plugin as any).items).toEqual([
            { path: '/workspace', isDir: true, depth: 0, rootIndex: 0 },
            { path: '/tmp', isDir: true, depth: 0, rootIndex: 0 },
        ]);
    });

    it('honors the first manual folder selection after going back to the parent folder', async () => {
        const commandsToParent = await plugin.handleKey('', { name: 'backspace', sequence: '\u007f' }, explorerConfig);

        expect(commandsToParent).toEqual([{ type: 'SetWorkspacePath', payload: '/' }]);
        expect(plugin.persistState().roots).toEqual(['/']);

        const lines = plugin.renderLines(80);
        const secondFolderRow = lines.findIndex(line => line.includes('tmp'));

        const selectCommands = await plugin.handleSelect(secondFolderRow);

        expect(selectCommands).toEqual([]);

        const openCommands = await plugin.handleKey('', { name: 'enter', sequence: '\r' }, explorerConfig);

        expect(openCommands).toEqual([{ type: 'SetWorkspacePath', payload: '/tmp' }]);
        expect(plugin.persistState().roots).toEqual(['/tmp']);
    });

    it('previews file selection changes without rebasing or focusing the editor pane', async () => {
        const commands = await plugin.handleSelect(2);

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

    it('logs when a selected dir becomes selectable', async () => {
        const appendFileSyncSpy = vi.spyOn(fs, 'appendFileSync').mockImplementation(() => undefined);
        const commands = await plugin.handleKey('', { name: 'j', sequence: 'j' }, explorerConfig);

        expect(commands).toEqual([]);
        expect(appendFileSyncSpy).toHaveBeenCalledWith(
            expect.stringContaining('explorer.log'),
            expect.stringContaining('subdir is selectable'),
        );

        appendFileSyncSpy.mockRestore();
    });

    it('starts the external file picker from the explorer open prompt', async () => {
        await plugin.handleKey('o', { name: 'o', sequence: 'o' }, explorerConfig);

        const commands = await plugin.handleKey('f', { name: 'f', sequence: 'f' }, explorerConfig);

        expect(commands).toEqual([{ type: 'OpenExternalFilePicker' }]);
    });

    it('starts the external folder picker from the explorer open prompt', async () => {
        await plugin.handleKey('o', { name: 'o', sequence: 'o' }, explorerConfig);

        const commands = await plugin.handleKey('d', { name: 'd', sequence: 'd' }, explorerConfig);

        expect(commands).toEqual([{ type: 'OpenExternalFolderPicker' }]);
    });

    it('opens the workspace picker from the explorer open prompt', async () => {
        await plugin.handleKey('o', { name: 'o', sequence: 'o' }, explorerConfig);

        const commands = await plugin.handleKey('w', { name: 'w', sequence: 'w' }, explorerConfig);

        expect(commands).toEqual([{ type: 'OpenWorkspacePicker' }]);
    });

    it('browses from the external file picker and adds the selected file under External', async () => {
        await plugin.beginExternalFilePicker('/picker');

        let lines = plugin.renderLines(80);

        expect(lines[0]).toBe('open file> select a file and press Enter');
        expect(lines[1]).toBe('location> /picker');

        await plugin.handleSelect(4);
        let commands = await plugin.handleKey('', { name: 'enter', sequence: '\r' }, explorerConfig);

        expect(commands).toEqual([
            {
                type: 'OpenFile',
                payload: {
                    path: '/picker/example.workspace',
                    focus: true,
                    add_to_open_editors: true,
                },
            },
        ]);
        expect(plugin.persistState().roots).toEqual(['/workspace']);

        lines = plugin.renderLines(80);
        expect(lines).toContain('External');
        expect(lines.some(line => line.includes('example.workspace'))).toBe(true);
    });

    it('keeps the current workspace dir as the base when adding an external file from the picker', async () => {
        plugin.onRootsChanged?.(['/workspace/subdir']);
        await plugin.refresh();

        await plugin.beginExternalFilePicker('/picker');
        await plugin.handleSelect(4);

        const commands = await plugin.handleKey('', { name: 'enter', sequence: '\r' }, explorerConfig);

        expect(commands).toEqual([
            {
                type: 'OpenFile',
                payload: {
                    path: '/picker/example.workspace',
                    focus: true,
                    add_to_open_editors: true,
                },
            },
        ]);
        expect(plugin.persistState().roots).toEqual(['/workspace/subdir']);

        const lines = plugin.renderLines(80);
        expect(lines[0]).toBe('/workspace/subdir');
        expect(lines).toContain('External');
        expect(lines.some(line => line.includes('example.workspace'))).toBe(true);
    });

    it('renders dir wording in the external dir picker prompt', async () => {
        await plugin.beginExternalFolderPicker('/picker');

        const lines = plugin.renderLines(80);

        expect(lines[0]).toBe('open dir> select a dir and press Enter');
    });

    it('adds the selected folder under External and lets it expand and collapse', async () => {
        await plugin.beginExternalFolderPicker('/picker');

        const commands = await plugin.handleKey('', { name: 'enter', sequence: '\r' }, explorerConfig);

        expect(commands).toEqual([]);
        expect(plugin.persistState().roots).toEqual(['/workspace']);

        let lines = plugin.renderLines(80);
        expect(lines).toContain('External');
        expect(lines.some(line => line.includes('▾ projects'))).toBe(true);
        expect(lines.some(line => line.includes('demo.workspace'))).toBe(true);

        const externalDirRow = lines.findIndex(line => line.includes('projects'));

        await plugin.handleSelect(externalDirRow);
        await plugin.handleSelect(externalDirRow);
        await plugin.handleKey('', { name: 'enter', sequence: '\r' }, explorerConfig);
        lines = plugin.renderLines(80);
        expect(lines.some(line => line.includes('▸ projects'))).toBe(true);

        await plugin.handleSelect(externalDirRow);
        await plugin.handleKey(' ', { name: 'space', sequence: ' ' }, explorerConfig);
        lines = plugin.renderLines(80);
        expect(lines.some(line => line.includes('▾ projects'))).toBe(true);
    });

    it('keeps the current workspace dir as the base when adding the first external dir from the picker', async () => {
        plugin.onRootsChanged?.(['/workspace/subdir']);
        await plugin.refresh();

        await plugin.beginExternalFolderPicker('/');

        const commands = await plugin.handleKey('', { name: 'enter', sequence: '\r' }, explorerConfig);

        expect(commands).toEqual([]);
        expect(plugin.persistState().roots).toEqual(['/workspace/subdir']);

        const lines = plugin.renderLines(80);
        expect(lines[0]).toBe('/workspace/subdir');
        expect(lines).toContain('External');
        expect(lines.some(line => line.includes('workspace'))).toBe(true);
    });

    it('removes the selected external file or dir with the remove shortcut', async () => {
        await plugin.beginExternalFilePicker('/picker');
        await plugin.handleSelect(4);
        await plugin.handleKey('', { name: 'enter', sequence: '\r' }, explorerConfig);

        await plugin.beginExternalFolderPicker('/picker');
        await plugin.handleKey('', { name: 'enter', sequence: '\r' }, explorerConfig);

        let lines = plugin.renderLines(80);
        expect(lines).toContain('External');
        expect(lines.some(line => line.includes('example.workspace'))).toBe(true);
        expect(lines.some(line => line.includes('projects'))).toBe(true);

        const externalFileRow = lines.findIndex(line => line.includes('example.workspace'));

        await plugin.handleSelect(externalFileRow);
        await plugin.handleSelect(externalFileRow);
        let commands = await plugin.handleKey('x', { name: 'x', sequence: 'x' }, explorerConfig);

        expect(commands).toEqual([]);
        lines = plugin.renderLines(80);
        
        expect(lines[0]).toBe('removed> Removed external file /picker/example.workspace');
        expect(lines.slice(1).some(line => line.includes('example.workspace'))).toBe(false);
        expect(lines.slice(1).some(line => line.includes('projects'))).toBe(true);

        const externalDirRow = lines.findIndex(line => line.includes('projects'));

        await plugin.handleSelect(externalDirRow);
        commands = await plugin.handleKey('x', { name: 'x', sequence: 'x' }, explorerConfig);

        expect(commands).toEqual([]);
        lines = plugin.renderLines(80);
        expect(lines[0]).toBe('removed> Removed external dir /picker/projects');
        expect(lines.slice(1)).not.toContain('External');
    });

    it('does not open directories when selection changes', async () => {
        const commands = await plugin.handleSelect(3);

        expect(commands).toEqual([]);
        expect(plugin.persistState().roots).toEqual(['/workspace']);
    });

    it('waits for refresh completion before resolving directory navigation', async () => {
        let releaseRefresh: () => void = () => undefined;
        mockService.scanRoots.mockImplementationOnce(() => new Promise(resolve => {
            releaseRefresh = () => resolve([
                { path: '/workspace/file1.ts', isDir: false, depth: 0, rootIndex: 0 },
                { path: '/workspace/subdir', isDir: true, depth: 0, rootIndex: 0 },
            ]);
        }));
        (plugin as any).selected = 1;

        let resolved = false;
        const pending = plugin.handleKey('', { name: 'right', sequence: '\u001b[C' }, explorerConfig).then(result => {
            resolved = true;
            return result;
        });

        await Promise.resolve();
        expect(resolved).toBe(false);

        releaseRefresh();
        await pending;

        expect(resolved).toBe(true);
    });

    it('rejects invalid file names with slashes', async () => {
        await plugin.handleKey('n', { name: 'n', sequence: 'n' }, explorerConfig);
        await plugin.handleKey('f', { name: 'f', sequence: 'f' }, explorerConfig);
        await plugin.handleKey('a', { name: '', sequence: 'a' }, explorerConfig);
        await plugin.handleKey('/', { name: '', sequence: '/' }, explorerConfig);
        await plugin.handleKey('b', { name: '', sequence: 'b' }, explorerConfig);

        const commands = await plugin.handleKey('', { name: 'enter', sequence: '\r' }, explorerConfig);
        expect(commands.some((c: any) => c.type === 'SetError')).toBe(true);
        expect(mockService.createEntry).not.toHaveBeenCalled();
    });

    it('toggles folder expansion with the configured tree_toggle binding', async () => {
        (plugin as any).selected = 1;

        let commands = await plugin.handleKey(' ', { name: 'space', sequence: ' ' }, explorerConfig);

        expect(commands).toEqual([]);
        expect(plugin.persistState().expanded).toContain('/workspace/subdir');

        commands = await plugin.handleKey(' ', { name: 'space', sequence: ' ' }, explorerConfig);

        expect(commands).toEqual([]);
        expect(plugin.persistState().expanded).not.toContain('/workspace/subdir');
    });

    it('updates roots when the host workspace changes', async () => {
        plugin.onRootsChanged?.(['/alternate']);
        await plugin.refresh();

        expect(mockService.scanRoots).toHaveBeenLastCalledWith(['/alternate'], expect.any(Set));
    });

    it('opens workspace files from the dedicated workspace picker mode', async () => {
        await plugin.beginWorkspaceShortcutOpen('/picker');
        (plugin as any).selected = 1;

        const commands = await plugin.handleSelect(2).then(async () => plugin.handleKey('', { name: 'enter', sequence: '\r' }, explorerConfig));

        expect(commands).toEqual([
            {
                type: 'OpenWorkspaceFile',
                payload: {
                    path: '/picker/example.workspace',
                },
            },
        ]);
    });

    it('rebases locally inside workspace picker mode without emitting a live workspace root change', async () => {
        await plugin.beginWorkspaceShortcutOpen('/picker');

        const commands = await plugin.handleKey('', { name: 'enter', sequence: '\r' }, explorerConfig);

        expect(commands).toEqual([]);
        expect(plugin.persistState().roots).toEqual(['/picker/projects']);
    });

    it('saves workspace files inside the current workspace browser root in save mode', async () => {
        await plugin.beginWorkspaceShortcutSave('/picker', 'demo');

        const commands = await plugin.handleKey('', { name: 'enter', sequence: '\r' }, explorerConfig);

        expect(commands).toEqual([
            {
                type: 'SaveWorkspaceFile',
                payload: {
                    path: '/picker/demo.workspace',
                },
            },
        ]);
    });

    it('starts workspace save mode with no child entry selected so Enter saves in the current root', async () => {
        await plugin.beginWorkspaceShortcutSave('/picker', 'demo');

        expect(plugin.selectedIndex()).toBeNull();
    });

    it('enters the selected directory before saving when navigating right in workspace save mode', async () => {
        await plugin.beginWorkspaceShortcutSave('/picker', 'demo');

        let commands = await plugin.handleSelect(3);

        expect(commands).toEqual([]);
        expect(plugin.selectedIndex()).toBe(3);

        commands = await plugin.handleKey('', { name: 'right', sequence: '\u001b[C' }, explorerConfig);

        expect(commands).toEqual([]);
        expect(plugin.persistState().roots).toEqual(['/picker/projects']);

        commands = await plugin.handleKey('', { name: 'enter', sequence: '\r' }, explorerConfig);

        expect(commands).toEqual([
            {
                type: 'SaveWorkspaceFile',
                payload: {
                    path: '/picker/projects/demo.workspace',
                },
            },
        ]);
    });

    it('restores the live explorer root and shows a saved notice after workspace save completes', async () => {
        await plugin.beginWorkspaceShortcutSave('/picker', 'demo');

        await plugin.handleKey('', { name: 'enter', sequence: '\r' }, explorerConfig);
        await plugin.completeWorkspaceShortcutSave('/picker/demo.workspace');

        expect(plugin.persistState().roots).toEqual(['/workspace']);

        const lines = plugin.renderLines(80);

        expect(lines[0]).toBe('saved> Workspace saved to /picker/demo.workspace.');
        expect(lines[1]).toBe('/workspace');
    });

    it('wraps long explorer notices without breaking selection offsets', async () => {
        await plugin.beginWorkspaceShortcutSave('/picker', 'demo');

        await plugin.handleKey('', { name: 'enter', sequence: '\r' }, explorerConfig);
        await plugin.completeWorkspaceShortcutSave('/picker/projects/demo.workspace');

        const lines = plugin.renderLines(12);
        const selectedLineIndex = lines.findIndex(line => line.includes('file1.ts'));

        expect(lines[0].startsWith('saved>')).toBe(true);
        expect(lines.slice(0, selectedLineIndex).every(line => line.length <= 12)).toBe(true);
        expect(selectedLineIndex).toBeGreaterThan(2);
        expect(plugin.selectedIndex()).toBe(selectedLineIndex);
    });

    it('shows workspace save failures inline without leaving save mode', async () => {
        await plugin.beginWorkspaceShortcutSave('/picker', 'demo');
        await plugin.failWorkspaceShortcutSave('Workspace save failed: disk full');

        const lines = plugin.renderLines(80);

        expect(lines[0]).toBe('error> Workspace save failed: disk full');
        expect(lines[1]).toBe('save workspace> demo_');
        expect(lines[2]).toBe('location> /picker');
    });

    it('ignores the first list selection event immediately after saving a workspace', async () => {
        await plugin.beginWorkspaceShortcutSave('/picker', 'demo');

        await plugin.handleKey('', { name: 'enter', sequence: '\r' }, explorerConfig);
        const commands = await plugin.handleSelect(2);

        expect(commands).toEqual([]);
        expect(plugin.selectedIndex()).toBeNull();
    });

    it('ignores the first list selection event after restoring explorer state on save success', async () => {
        await plugin.beginWorkspaceShortcutSave('/picker', 'demo');

        await plugin.handleKey('', { name: 'enter', sequence: '\r' }, explorerConfig);
        await plugin.completeWorkspaceShortcutSave('/picker/demo.workspace');
        const commands = await plugin.handleSelect(3);

        expect(commands).toEqual([]);
        expect(plugin.persistState().roots).toEqual(['/workspace']);
        expect(plugin.selectedIndex()).toBe(3);
    });

    it('renders file action buttons below git actions', () => {
        const lines = plugin.renderLines(80);
        expect(lines).toContain('  + New File');
        expect(lines).toContain('  + New Folder');
        expect(lines).toContain('  🗑 Delete');
        expect(lines).toContain('  ↺ Restore Deleted');
        expect(lines).toContain('  📁 Open Folder');
        expect(lines).toContain('  ＋ Add Folder to Workspace');
        expect(lines).toContain('  − Remove External Folder');
    });

    it('executes create-file when + New File button is selected', async () => {
        const actionIndex = plugin.currentSelectableEntries().findIndex(e => e.kind === 'file-action' && e.actionId === 'create-file');
        expect(actionIndex).toBeGreaterThan(-1);

        const rows = plugin.currentContentRows();
        const visualRowIndex = rows.findIndex(r => r.selectableIndex === actionIndex);
        const listIndex = plugin.nonItemPrefixLineCount() + visualRowIndex;

        await plugin.handleSelect(listIndex);
        expect(plugin.createMode).toBe('file');
    });

    it('executes create-dir when + New Folder button is selected', async () => {
        const actionIndex = plugin.currentSelectableEntries().findIndex(e => e.kind === 'file-action' && e.actionId === 'create-dir');
        expect(actionIndex).toBeGreaterThan(-1);

        const rows = plugin.currentContentRows();
        const visualRowIndex = rows.findIndex(r => r.selectableIndex === actionIndex);
        const listIndex = plugin.nonItemPrefixLineCount() + visualRowIndex;

        await plugin.handleSelect(listIndex);
        expect(plugin.createMode).toBe('dir');
    });

    it('executes delete and restore actions via file action buttons', async () => {
        // Select file1.ts (index 0)
        plugin.selected = 0;
        expect(plugin.selectedItem()?.path).toBe('/workspace/file1.ts');

        await plugin.executeFileAction('delete-item');
        expect(plugin.deletedStack.length).toBe(1);
        expect(plugin.deletedStack[0].originalPath).toBe('/workspace/file1.ts');

        await plugin.executeFileAction('restore-item');
        expect(plugin.deletedStack.length).toBe(0);
    });

    it('returns workspace and folder picker commands from file action buttons', async () => {
        const openWsCommands = await plugin.executeFileAction('open-workspace');
        expect(openWsCommands).toEqual([{ type: 'OpenWorkspacePicker' }]);

        const addFolderCommands = await plugin.executeFileAction('add-external-folder');
        expect(addFolderCommands).toEqual([{ type: 'OpenExternalFolderPicker' }]);
    });
});
