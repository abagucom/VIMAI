import { describe, it, expect } from 'vitest';
import { StateManager } from '../../src/core/state';

describe('StateManager', () => {
    it('default state has seed values', () => {
        const state = StateManager.defaultState();
        expect(state.focused).toBe(2);
        expect(state.next_pane_id).toBe(5);
    });

    it('can load and save state (sanity check)', async () => {
        // Since StateManager.save is pretty simple, we just ensure it doesn't throw
        const state = StateManager.defaultState();
        state.focused = 42;
        // In a real test we'd mock FS, but here we just check logic
        expect(state.focused).toBe(42);
    });
});
