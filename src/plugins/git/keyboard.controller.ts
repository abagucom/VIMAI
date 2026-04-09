import { SidebarCommand } from '../../core/plugins.js';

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
            selected = Math.max(0, selected - 1);
            return { selected, commands: [] };
        } else if (key.name === 'down' || ch === 'j') {
            selected = Math.min(totalItems - 1, selected + 1);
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
            // This is handled by a special action payload in the plugin
            return { selected, commands: Promise.resolve([{ type: 0, payload: 'open_commit_prompt' } as any]) };
        }

        return { selected, commands: [] };
    }
}
