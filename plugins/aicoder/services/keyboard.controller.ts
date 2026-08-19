import { SidebarCommand, SidebarCommandType } from '../../../src/plugins-tool-read/plugins.js';
import { InputDispatcher } from '../../../src/app/events/input-dispatch.js';

export class KeyboardController {
    private static selectedRange(selectionAnchorCol: number | null, cursorCol: number): { start: number; end: number } | null {
        if (selectionAnchorCol === null || selectionAnchorCol === cursorCol) {
            return null;
        }

        return {
            start: Math.min(selectionAnchorCol, cursorCol),
            end: Math.max(selectionAnchorCol, cursorCol),
        };
    }

    private static replaceSelection(
        draft: string,
        cursorCol: number,
        selectionAnchorCol: number | null,
        replacement: string,
    ): { draft: string; cursorCol: number; selectionAnchorCol: number | null } {
        const selection = this.selectedRange(selectionAnchorCol, cursorCol);
        if (!selection) {
            const nextDraft = draft.slice(0, cursorCol) + replacement + draft.slice(cursorCol);
            return {
                draft: nextDraft,
                cursorCol: cursorCol + replacement.length,
                selectionAnchorCol: null,
            };
        }

        return {
            draft: draft.slice(0, selection.start) + replacement + draft.slice(selection.end),
            cursorCol: selection.start + replacement.length,
            selectionAnchorCol: null,
        };
    }

    private static moveCursor(
        cursorCol: number,
        nextCursorCol: number,
        selectionAnchorCol: number | null,
        extendSelection: boolean,
    ): { cursorCol: number; selectionAnchorCol: number | null } {
        if (!extendSelection) {
            return { cursorCol: nextCursorCol, selectionAnchorCol: null };
        }

        const nextAnchor = selectionAnchorCol ?? cursorCol;
        return {
            cursorCol: nextCursorCol,
            selectionAnchorCol: nextAnchor === nextCursorCol ? null : nextAnchor,
        };
    }

    static handle(
        ch: string,
        key: any,
        state: { draft: string; cursorCol: number; selectionAnchorCol: number | null },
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
            pasteClipboard?: () => Promise<void>;
        }
    ): { draft: string; cursorCol: number; selectionAnchorCol: number | null; commands: SidebarCommand[] } {
        let { draft, cursorCol, selectionAnchorCol } = state;
        const commands: SidebarCommand[] = [];

        const keyName = key?.name || '';

        if (context.sendEnabled && InputDispatcher.matchesShortcutBindings(key, shortcuts.send)) {
            actions.sendMessage();
            draft = '';
            cursorCol = 0;
            selectionAnchorCol = null;
        } else if (InputDispatcher.matchesShortcutBindings(key, shortcuts.clear)) {
            actions.clearMessages();
        } else if (key.ctrl && keyName === 'v' && actions.pasteClipboard) {
            // we do not block here since we can't easily make KeyboardController.handle async without refactoring.
            // pasteClipboard is expected to be async and update the plugin state when done.
            actions.pasteClipboard();
        } else if (!context.editingEnabled) {
            return { draft, cursorCol, selectionAnchorCol, commands };
        } else if (keyName === 'escape') {
            draft = '';
            cursorCol = 0;
            selectionAnchorCol = null;
            commands.push({ type: SidebarCommandType.ClearError as any });
        } else if (keyName === 'home') {
            ({ cursorCol, selectionAnchorCol } = this.moveCursor(cursorCol, 0, selectionAnchorCol, !!key?.shift));
        } else if (keyName === 'end') {
            ({ cursorCol, selectionAnchorCol } = this.moveCursor(cursorCol, draft.length, selectionAnchorCol, !!key?.shift));
        } else if (keyName === 'left') {
            const selection = this.selectedRange(selectionAnchorCol, cursorCol);
            ({ cursorCol, selectionAnchorCol } = this.moveCursor(
                cursorCol,
                !key?.shift && selection ? selection.start : Math.max(0, cursorCol - 1),
                selectionAnchorCol,
                !!key?.shift,
            ));
        } else if (keyName === 'right') {
            const selection = this.selectedRange(selectionAnchorCol, cursorCol);
            ({ cursorCol, selectionAnchorCol } = this.moveCursor(
                cursorCol,
                !key?.shift && selection ? selection.end : Math.min(draft.length, cursorCol + 1),
                selectionAnchorCol,
                !!key?.shift,
            ));
        } else if (keyName === 'backspace') {
            const selection = this.selectedRange(selectionAnchorCol, cursorCol);
            if (selection) {
                ({ draft, cursorCol, selectionAnchorCol } = this.replaceSelection(draft, cursorCol, selectionAnchorCol, ''));
            } else if (cursorCol > 0) {
                draft = draft.slice(0, cursorCol - 1) + draft.slice(cursorCol);
                cursorCol--;
                selectionAnchorCol = null;
            }
        } else if (keyName === 'delete') {
            const selection = this.selectedRange(selectionAnchorCol, cursorCol);
            if (selection) {
                ({ draft, cursorCol, selectionAnchorCol } = this.replaceSelection(draft, cursorCol, selectionAnchorCol, ''));
            } else if (cursorCol < draft.length) {
                draft = draft.slice(0, cursorCol) + draft.slice(cursorCol + 1);
                selectionAnchorCol = null;
            }
        } else if (ch && ch.length === 1 && ch.charCodeAt(0) >= 32) {
            ({ draft, cursorCol, selectionAnchorCol } = this.replaceSelection(draft, cursorCol, selectionAnchorCol, ch));
        }


        return { draft, cursorCol, selectionAnchorCol, commands };
    }
}

export { GitKeyboardController } from '../../git/view/keyboard.controller.js';
