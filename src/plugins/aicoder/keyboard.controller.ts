import { SidebarCommand, SidebarCommandType } from '../../core/plugins.js';
import { InputDispatcher } from '../../app/input-dispatch.js';

export class KeyboardController {
    static handle(
        ch: string,
        key: any,
        state: { draft: string; cursorCol: number },
        context: {
            editingEnabled: boolean;
            sendEnabled: boolean;
        },
        shortcuts: {
            send: string[];
            clear: string[];
        },
        actions: {
            sendMessage: () => Promise<void>;
            clearMessages: () => void;
        }
    ): { draft: string; cursorCol: number; commands: SidebarCommand[] } {
        let { draft, cursorCol } = state;
        const commands: SidebarCommand[] = [];

        const keyName = key?.name || '';

        if (context.sendEnabled && InputDispatcher.matchesShortcutBindings(key, shortcuts.send)) {
            actions.sendMessage();
        } else if (InputDispatcher.matchesShortcutBindings(key, shortcuts.clear)) {
            actions.clearMessages();
        } else if (!context.editingEnabled) {
            return { draft, cursorCol, commands };
        } else if (keyName === 'escape') {
            draft = '';
            cursorCol = 0;
            commands.push({ type: SidebarCommandType.ClearError as any });
        } else if (keyName === 'left') {
            cursorCol = Math.max(0, cursorCol - 1);
        } else if (keyName === 'right') {
            cursorCol = Math.min(draft.length, cursorCol + 1);
        } else if (keyName === 'backspace') {
            if (cursorCol > 0) {
                draft = draft.slice(0, cursorCol - 1) + draft.slice(cursorCol);
                cursorCol--;
            }
        } else if (keyName === 'delete') {
            if (cursorCol < draft.length) {
                draft = draft.slice(0, cursorCol) + draft.slice(cursorCol + 1);
            }
        } else if (ch && ch.length === 1) {
            draft = draft.slice(0, cursorCol) + ch + draft.slice(cursorCol);
            cursorCol++;
        }

        return { draft, cursorCol, commands };
    }
}
