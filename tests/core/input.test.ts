import { describe, it, expect } from 'vitest';
import { InputDispatcher } from '../../src/app/input-dispatch.js';

describe('Input Parsing Logic', () => {
    it('parseKeyCombo supports common keys and modifiers', () => {
        const parsed = InputDispatcher.parseKeyCombo('ctrl+shift+pageup');
        expect(parsed.key).toBe('pageup');
        expect(parsed.modifiers.ctrl).toBe(true);
        expect(parsed.modifiers.shift).toBe(true);
    });

    it('matchesKeyCombo normalizes shifted characters', () => {
        expect(InputDispatcher.matchesKeyCombo({ sequence: '?', shift: true, name: '/' } as any, 'shift+?')).toBe(true);
        expect(InputDispatcher.matchesKeyCombo({ sequence: 'X', name: 'x' } as any, 'shift+x')).toBe(true);
        expect(InputDispatcher.matchesKeyCombo({ sequence: 'x', alt: true, meta: true, name: 'x' } as any, 'ctrl+x')).toBe(false);
    });

    it('matchesShortcutBindings checks all candidate bindings', () => {
        const key = { sequence: 'x', ctrl: true, name: 'x' } as any;
        expect(InputDispatcher.matchesShortcutBindings(key, ['ctrl+x', 'g'])).toBe(true);
        const plain = { sequence: 'g', name: 'g' } as any;
        expect(InputDispatcher.matchesShortcutBindings(plain, ['ctrl+x', 'g'])).toBe(true);
    });

    it('isPlainTextInput allows shift only', () => {
        expect(InputDispatcher.isPlainTextInput({})).toBe(true);
        expect(InputDispatcher.isPlainTextInput({ shift: true })).toBe(true);
        expect(InputDispatcher.isPlainTextInput({ ctrl: true })).toBe(false);
    });
});
