import { beforeEach, describe, expect, it, vi } from 'vitest';
import { KeyboardController } from '../../../../plugins/aicoder/services/keyboard.controller.js';

describe('KeyboardController', () => {
    const sendMessage = vi.fn().mockResolvedValue(undefined);
    const clearMessages = vi.fn();

    const context = {
        editingEnabled: true,
        sendEnabled: true,
    };

    const shortcuts = {
        send: ['enter'],
        clear: ['ctrl+l'],
    };

    beforeEach(() => {
        vi.clearAllMocks();
    });

    it('computes selected ranges and replacement behavior for private helpers', () => {
        expect((KeyboardController as any).selectedRange(null, 2)).toBeNull();
        expect((KeyboardController as any).selectedRange(2, 2)).toBeNull();
        expect((KeyboardController as any).selectedRange(5, 2)).toEqual({ start: 2, end: 5 });

        expect((KeyboardController as any).replaceSelection('hello', 2, null, 'X')).toEqual({
            draft: 'heXllo',
            cursorCol: 3,
            selectionAnchorCol: null,
        });
        expect((KeyboardController as any).replaceSelection('hello', 5, 2, '')).toEqual({
            draft: 'he',
            cursorCol: 2,
            selectionAnchorCol: null,
        });
    });

    it('moves the cursor with and without extending selection', () => {
        expect((KeyboardController as any).moveCursor(3, 1, 5, false)).toEqual({
            cursorCol: 1,
            selectionAnchorCol: null,
        });
        expect((KeyboardController as any).moveCursor(3, 1, null, true)).toEqual({
            cursorCol: 1,
            selectionAnchorCol: 3,
        });
        expect((KeyboardController as any).moveCursor(3, 3, null, true)).toEqual({
            cursorCol: 3,
            selectionAnchorCol: null,
        });
    });

    it('sends or clears using configured shortcuts', () => {
        const sendResult = KeyboardController.handle('', { name: 'enter' }, {
            draft: 'hello',
            cursorCol: 5,
            selectionAnchorCol: 1,
        }, context, shortcuts, { sendMessage, clearMessages });

        expect(sendMessage).toHaveBeenCalledTimes(1);
        expect(sendResult).toEqual({
            draft: '',
            cursorCol: 0,
            selectionAnchorCol: null,
            commands: [],
        });

        KeyboardController.handle('', { name: 'l', ctrl: true }, {
            draft: 'hello',
            cursorCol: 5,
            selectionAnchorCol: null,
        }, context, shortcuts, { sendMessage, clearMessages });

        expect(clearMessages).toHaveBeenCalledTimes(1);
    });

    it('returns early when editing is disabled', () => {
        const result = KeyboardController.handle('x', { name: 'x' }, {
            draft: 'hello',
            cursorCol: 1,
            selectionAnchorCol: null,
        }, { editingEnabled: false, sendEnabled: false }, shortcuts, { sendMessage, clearMessages });

        expect(result).toEqual({
            draft: 'hello',
            cursorCol: 1,
            selectionAnchorCol: null,
            commands: [],
        });
    });

    it('clears draft and reports clear-error on escape', () => {
        const result = KeyboardController.handle('', { name: 'escape' }, {
            draft: 'hello',
            cursorCol: 4,
            selectionAnchorCol: 1,
        }, context, shortcuts, { sendMessage, clearMessages });

        expect(result).toEqual({
            draft: '',
            cursorCol: 0,
            selectionAnchorCol: null,
            commands: [{ type: 'ClearError' }],
        });
    });

    it('supports navigation keys and text editing branches', () => {
        expect(KeyboardController.handle('', { name: 'home', shift: true }, {
            draft: 'hello',
            cursorCol: 5,
            selectionAnchorCol: null,
        }, context, shortcuts, { sendMessage, clearMessages })).toEqual({
            draft: 'hello',
            cursorCol: 0,
            selectionAnchorCol: 5,
            commands: [],
        });

        expect(KeyboardController.handle('', { name: 'end', shift: false }, {
            draft: 'hello',
            cursorCol: 1,
            selectionAnchorCol: 3,
        }, context, shortcuts, { sendMessage, clearMessages })).toEqual({
            draft: 'hello',
            cursorCol: 5,
            selectionAnchorCol: null,
            commands: [],
        });

        expect(KeyboardController.handle('', { name: 'left', shift: false }, {
            draft: 'hello',
            cursorCol: 5,
            selectionAnchorCol: 2,
        }, context, shortcuts, { sendMessage, clearMessages })).toEqual({
            draft: 'hello',
            cursorCol: 2,
            selectionAnchorCol: null,
            commands: [],
        });

        expect(KeyboardController.handle('', { name: 'right', shift: false }, {
            draft: 'hello',
            cursorCol: 1,
            selectionAnchorCol: 4,
        }, context, shortcuts, { sendMessage, clearMessages })).toEqual({
            draft: 'hello',
            cursorCol: 4,
            selectionAnchorCol: null,
            commands: [],
        });

        expect(KeyboardController.handle('', { name: 'backspace' }, {
            draft: 'hello',
            cursorCol: 5,
            selectionAnchorCol: 2,
        }, context, shortcuts, { sendMessage, clearMessages })).toEqual({
            draft: 'he',
            cursorCol: 2,
            selectionAnchorCol: null,
            commands: [],
        });

        expect(KeyboardController.handle('', { name: 'delete' }, {
            draft: 'hello',
            cursorCol: 1,
            selectionAnchorCol: null,
        }, context, shortcuts, { sendMessage, clearMessages })).toEqual({
            draft: 'hllo',
            cursorCol: 1,
            selectionAnchorCol: null,
            commands: [],
        });

        expect(KeyboardController.handle('X', { name: 'x' }, {
            draft: 'hello',
            cursorCol: 1,
            selectionAnchorCol: null,
        }, context, shortcuts, { sendMessage, clearMessages })).toEqual({
            draft: 'hXello',
            cursorCol: 2,
            selectionAnchorCol: null,
            commands: [],
        });
    });
});