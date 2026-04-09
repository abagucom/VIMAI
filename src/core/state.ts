import * as fs from 'fs-extra';
import * as path from 'path';

export type PaneId = number;

export interface PersistedState {
    next_pane_id: PaneId;
    focused: PaneId;
    layout: any | null; // Will refine once layout is migrated
    pane_commands: Record<PaneId, string>;
    sidebar_active_view: string;
    sidebar_plugin_state: Record<string, any>;
}

export const STATE_FILE_NAME = '.vimai-state.json';

export class StateManager {
    static defaultState(): PersistedState {
        return {
            next_pane_id: 5,
            focused: 2,
            layout: null,
            pane_commands: {},
            sidebar_active_view: '',
            sidebar_plugin_state: {},
        };
    }

    static async load(cwd: string): Promise<PersistedState> {
        const statePath = path.join(cwd, STATE_FILE_NAME);
        if (await fs.pathExists(statePath)) {
            try {
                const content = await fs.readJson(statePath);
                return { ...this.defaultState(), ...content };
            } catch (e) {
                console.error('Failed to load state, using defaults');
            }
        }
        return this.defaultState();
    }

    static async save(cwd: string, state: PersistedState): Promise<void> {
        const statePath = path.join(cwd, STATE_FILE_NAME);
        await fs.writeJson(statePath, state, { spaces: 2 });
    }
}
