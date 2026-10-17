import { afterEach, beforeEach, describe, it, expect, vi } from 'vitest';
import fs from 'fs-extra';
import os from 'os';
import path from 'path';
import { DEFAULT_NEXT_PANE_ID, PRIMARY_PANE_ID } from '../../../src/system-panes/pane.js';
import { STATE_FILE_NAME, StateManager } from '../../../src/system-telemetry/state.js';

describe('StateManager', () => {
    let testDir: string;

    beforeEach(async () => {
        testDir = await fs.mkdtemp(path.join(os.tmpdir(), 'vimai-state-'));
    });

    afterEach(async () => {
        await fs.remove(testDir);
    });

    it('default state has seed values', () => {
        const state = StateManager.defaultState();
        expect(state.focused).toBe(PRIMARY_PANE_ID);
        expect(state.next_pane_id).toBe(DEFAULT_NEXT_PANE_ID);
    });

    it('saves and reloads persisted state from disk', async () => {
        const state = StateManager.defaultState();
        state.focused = 42;
        state.sidebar_active_view = 'search';

        await StateManager.save(testDir, state);
        const reloaded = await StateManager.load(testDir);

        expect(await fs.pathExists(path.join(testDir, STATE_FILE_NAME))).toBe(true);
        expect(reloaded.focused).toBe(42);
        expect(reloaded.sidebar_active_view).toBe('search');
    });

    it('falls back to defaults when the state file contains invalid json', async () => {
        const errorSpy = vi.spyOn(console, 'error').mockImplementation(() => {});
        await fs.writeFile(path.join(testDir, STATE_FILE_NAME), '{invalid json');

        const reloaded = await StateManager.load(testDir);

        expect(reloaded).toEqual(StateManager.defaultState());
        expect(errorSpy).toHaveBeenCalled();
        errorSpy.mockRestore();
    });
});
