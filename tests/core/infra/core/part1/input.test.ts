import { describe, it, expect } from 'vitest';
import { InputDispatcher, ShortcutSequenceTracker } from '../../../../../src/app/events/part1/input-dispatch.js';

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

    it('matches alt+shift shortcuts when meta keys arrive as escape-prefixed uppercase sequences', () => {
        expect(InputDispatcher.matchesKeyCombo({ sequence: '\u001bL', meta: true, name: 'l', full: 'M-L' } as any, 'alt+shift+l')).toBe(true);
        expect(InputDispatcher.matchesKeyCombo({ sequence: '\u001bK', meta: true, name: 'k', full: 'M-K' } as any, 'alt+shift+k')).toBe(true);
    });

    it('does not infer ctrl or alt from plain uppercase letters', () => {
        const upperC = InputDispatcher.keyEventToCombo({ sequence: 'C', name: 'c', full: 'C' } as any);
        const upperM = InputDispatcher.keyEventToCombo({ sequence: 'M', name: 'm', full: 'M' } as any);

        expect(upperC).toEqual({
            key: 'c',
            modifiers: { ctrl: false, alt: false, shift: true },
        });
        expect(upperM).toEqual({
            key: 'm',
            modifiers: { ctrl: false, alt: false, shift: true },
        });
        expect(InputDispatcher.matchesKeyCombo({ sequence: 'C', name: 'c', full: 'C' } as any, 'ctrl+shift+c')).toBe(false);
        expect(InputDispatcher.matchesKeyCombo({ sequence: 'M', name: 'm', full: 'M' } as any, 'alt+shift+m')).toBe(false);
    });

    it('matches named keys before raw control sequences', () => {
        expect(InputDispatcher.matchesKeyCombo({ sequence: '\r', name: 'enter' } as any, 'enter')).toBe(true);
        expect(InputDispatcher.matchesKeyCombo({ sequence: '\t', name: 'tab' } as any, 'tab')).toBe(true);
    });

    it('matchesShortcutBindings checks all candidate bindings', () => {
        const key = { sequence: 'x', ctrl: true, name: 'x' } as any;
        expect(InputDispatcher.matchesShortcutBindings(key, ['ctrl+x', 'g'])).toBe(true);
        const plain = { sequence: 'g', name: 'g' } as any;
        expect(InputDispatcher.matchesShortcutBindings(plain, ['ctrl+x', 'g'])).toBe(true);
    });

    it('parseShortcutSequence expands chord-style bindings', () => {
        const parsed = InputDispatcher.parseShortcutSequence('gg d G');
        expect(parsed.map(combo => combo.key)).toEqual(['g', 'g', 'd', 'g']);
        expect(parsed[3].modifiers.shift).toBe(true);
    });

    it('matchesShortcutSequence and prefixes support multi-step bindings', () => {
        const sequence = InputDispatcher.parseShortcutSequence('ctrl+k ctrl+right');
        expect(InputDispatcher.matchesShortcutSequence(sequence, ['ctrl+k ctrl+right'])).toBe(true);
        expect(InputDispatcher.shortcutBindingsHavePrefix(sequence.slice(0, 1), ['ctrl+k ctrl+right'])).toBe(true);
    });

    it('isPlainTextInput allows shift only', () => {
        expect(InputDispatcher.isPlainTextInput({})).toBe(true);
        expect(InputDispatcher.isPlainTextInput({ shift: true })).toBe(true);
        expect(InputDispatcher.isPlainTextInput({ ctrl: true })).toBe(false);
    });

    it('setupGlobalKeys honors configured bindings', () => {
        let keypressHandler: ((ch: string | undefined, key: any) => void) | undefined;
        const screen = {
            on: (_event: string, handler: (ch: string | undefined, key: any) => void) => {
                keypressHandler = handler;
            },
        } as any;

        let quitCount = 0;
        let nextCount = 0;
        let previousCount = 0;

        InputDispatcher.setupGlobalKeys(
            screen,
            { quit: ['ctrl+q'], focusNext: ['tab'], focusPrevious: ['shift+tab'] },
            {
                onQuit: () => { quitCount += 1; },
                onFocusNext: () => { nextCount += 1; },
                onFocusPrevious: () => { previousCount += 1; },
            }
        );

        keypressHandler?.('', { sequence: 'q', ctrl: true, name: 'q' });
        keypressHandler?.('', { name: 'tab' });
        keypressHandler?.('', { name: 'tab', shift: true });

        expect(quitCount).toBe(1);
        expect(nextCount).toBe(1);
        expect(previousCount).toBe(1);
    });

    it('tracks pending shortcut sequences until they match or reset', () => {
        const tracker = new ShortcutSequenceTracker({ top: ['g g'], bottom: ['shift+g'] });

        expect(tracker.handleKey({ sequence: 'g', name: 'g' } as any)).toEqual({ matchedAction: null, pending: true });
        expect(tracker.handleKey({ sequence: 'g', name: 'g' } as any)).toEqual({ matchedAction: 'top', pending: false });

        expect(tracker.handleKey({ sequence: 'x', name: 'x' } as any)).toEqual({ matchedAction: null, pending: false });
        expect(tracker.handleKey({ sequence: 'G', name: 'g', shift: true } as any)).toEqual({ matchedAction: 'bottom', pending: false });
    });
});
