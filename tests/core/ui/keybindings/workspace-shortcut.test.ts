import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import fs from 'fs-extra';
import path from 'path';
import { StateManager } from '../../../../src/core/system/services/state.js';
import { WorkspaceShortcutManager } from '../../../../src/core/system/ui-infra/keybindings/workspace-shortcut.js';

describe('WorkspaceShortcutManager', () => {
    let testDir: string;

    beforeEach(async () => {
        await fs.ensureDir(path.join(process.cwd(), 'temp'));
        testDir = await fs.mkdtemp(path.join(process.cwd(), 'temp', 'workspace-shortcut-'));
    });

    afterEach(async () => {
        await fs.remove(testDir);
    });

    it('saves and reloads workspace shortcut files with persisted vimai state', async () => {
        const workspaceRoot = path.join(testDir, 'project');
        const shortcutPath = path.join(testDir, 'shortcuts', 'demo');
        const state = {
            ...StateManager.defaultState(),
            focused: 42,
            sidebar_active_view: 'git',
        };

        await fs.ensureDir(workspaceRoot);

        const savedPath = await WorkspaceShortcutManager.save(shortcutPath, workspaceRoot, state);
        const document = await fs.readJson(savedPath);
        const loaded = await WorkspaceShortcutManager.load(savedPath);

        expect(savedPath).toBe(path.join(testDir, 'shortcuts', 'demo.workspace'));
        expect(document.folders).toEqual([{ path: '../project' }]);
        expect(loaded.workspaceRoot).toBe(workspaceRoot);
        expect(loaded.state.focused).toBe(42);
        expect(loaded.state.sidebar_active_view).toBe('git');
    });

    it('loads vscode-style workspace files without vimai state using default vimai state', async () => {
        const workspaceRoot = path.join(testDir, 'project');
        const shortcutPath = path.join(testDir, 'vscode-style.workspace');

        await fs.ensureDir(workspaceRoot);
        await fs.writeJson(shortcutPath, {
            folders: [{ path: './project' }],
            settings: {},
        }, { spaces: 2 });

        const loaded = await WorkspaceShortcutManager.load(shortcutPath);

        expect(loaded.workspaceRoot).toBe(workspaceRoot);
        expect(loaded.state).toEqual(StateManager.defaultState());
    });
});