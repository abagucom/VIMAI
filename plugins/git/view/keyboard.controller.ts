import { SidebarCommand, SidebarCommandType } from '../../../src/plugins-tool-read/plugins.js';
import { CircularNavigation } from '../../../src/utils/navigation.js';

export class GitKeyboardController {
    static handle(
        ch: string,
        key: any,
        state: { selected: number; totalItems: number },
        actions: {
            handleSelect: () => Promise<SidebarCommand[]>;
            refresh: () => Promise<void>;
        }
    ): { selected: number; commands: SidebarCommand[] | Promise<SidebarCommand[]> } {
        let { selected, totalItems } = state;

        if (key.name === 'up' || ch === 'k') {
            selected = CircularNavigation.previous(selected, totalItems);
            return { selected, commands: [] };
        } else if (key.name === 'down' || ch === 'j') {
            selected = CircularNavigation.next(selected, totalItems);
            return { selected, commands: [] };
        } else if (key.name === 'enter') {
            return { selected, commands: actions.handleSelect() };
        } else if (ch === 'r') {
            return { selected, commands: (async () => { await actions.refresh(); return []; })() };
        } else if (ch === 's') {
            // Stage current file if it's a file
            return { selected, commands: actions.handleSelect() };
        } else if (ch === 'u') {
            // Unstage current file if it's a file
            return { selected, commands: actions.handleSelect() };
        } else if (ch === 'c') {
            return {
                selected,
                commands: Promise.resolve([{ type: SidebarCommandType.FocusTarget, payload: 'open_commit_prompt' }]),
            };
        }

        return { selected, commands: [] };
    }
}
