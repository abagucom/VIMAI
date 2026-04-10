import * as blessed from 'blessed';

export interface InputModifiers {
    ctrl: boolean;
    alt: boolean;
    shift: boolean;
}

export interface ParsedKeyCombo {
    key: string;
    modifiers: InputModifiers;
}

const SPECIAL_SHIFT_CHARACTERS = new Set(['?', '{', '}', '+', '|']);
const SHIFT_NORMALIZATION_MAP: Record<string, string> = {
    '?': '/',
    '{': '[',
    '}': ']',
};

function emptyModifiers(): InputModifiers {
    return { ctrl: false, alt: false, shift: false };
}

export class InputDispatcher {
    static parseKeyCombo(combo: string): ParsedKeyCombo {
        const parsed: ParsedKeyCombo = { key: '', modifiers: emptyModifiers() };

        for (const segment of combo.split('+')) {
            const part = segment.trim().toLowerCase();
            switch (part) {
                case 'ctrl':
                    parsed.modifiers.ctrl = true;
                    break;
                case 'alt':
                    parsed.modifiers.alt = true;
                    break;
                case 'shift':
                    parsed.modifiers.shift = true;
                    break;
                case 'esc':
                case 'escape':
                    parsed.key = 'escape';
                    break;
                default:
                    parsed.key = part.length === 1 ? part : part;
                    break;
            }
        }

        return parsed;
    }

    static isPlainTextInput(modifiers: Partial<InputModifiers>): boolean {
        return !modifiers.ctrl && !modifiers.alt;
    }

    static matchesShortcutBindings(key: blessed.Widgets.Events.IKeyEventArg, bindings: string[]): boolean {
        return bindings.some(binding => this.matchesKeyCombo(key, binding));
    }

    static matchesKeyCombo(key: blessed.Widgets.Events.IKeyEventArg, combo: string): boolean {
        const target = this.parseKeyCombo(combo);
        const actualModifiers = this.extractModifiers(key);
        let actualKey = this.normalizeActualKey(key);
        let targetKey = target.key;

        if (actualKey === '/' && actualModifiers.shift && targetKey === '?') {
            actualKey = '?';
        }
        if (actualKey === '{' && actualModifiers.shift && targetKey === '[') {
            actualKey = '[';
        }
        if (actualKey === '}' && actualModifiers.shift && targetKey === ']') {
            actualKey = ']';
        }

        if (targetKey.length === 1) {
            targetKey = targetKey.toLowerCase();
        }

        return actualKey === targetKey
            && actualModifiers.ctrl === target.modifiers.ctrl
            && actualModifiers.alt === target.modifiers.alt
            && actualModifiers.shift === target.modifiers.shift;
    }

    static setupGlobalKeys(
        screen: blessed.Widgets.Screen,
        bindings: { quit: string[]; focusNext: string[]; focusPrevious: string[] },
        actions: { onQuit: () => void; onFocusNext: () => void; onFocusPrevious: () => void }
    ) {
        screen.on('keypress', (_ch, key) => {
            if (key.full === 'C-c' || this.matchesShortcutBindings(key, bindings.quit)) {
                actions.onQuit();
                return;
            }

            if (this.matchesShortcutBindings(key, bindings.focusNext)) {
                actions.onFocusNext();
                return;
            }

            if (this.matchesShortcutBindings(key, bindings.focusPrevious)) {
                actions.onFocusPrevious();
            }
        });
    }

    static setupTerminalInput(screen: blessed.Widgets.Screen, ptyOrGetter: any, sidebar: blessed.Widgets.ListElement) {
        screen.on('keypress', (ch, key) => {
            const pty = typeof ptyOrGetter === 'function' ? ptyOrGetter() : ptyOrGetter;
            const input = ch ?? key.sequence;
            if (pty && screen.focused !== sidebar && input) {
                pty.write(input);
            }
        });
    }

    private static extractModifiers(key: blessed.Widgets.Events.IKeyEventArg): InputModifiers {
        const modifiers: InputModifiers = {
            ctrl: !!key.ctrl,
            alt: !!key.meta,
            shift: !!key.shift,
        };

        const sequence = typeof key.sequence === 'string' ? key.sequence : '';
        if (sequence.length === 1) {
            const character = sequence;
            if (/[A-Z]/.test(character) || SPECIAL_SHIFT_CHARACTERS.has(character)) {
                modifiers.shift = true;
            }
        }

        return modifiers;
    }

    private static normalizeActualKey(key: blessed.Widgets.Events.IKeyEventArg): string {
        const sequence = typeof key.sequence === 'string' ? key.sequence : '';
        if (sequence.length === 1) {
            return sequence.length === 1 ? sequence.toLowerCase() : sequence;
        }

        const name = typeof key.name === 'string' ? key.name.toLowerCase() : '';
        return SHIFT_NORMALIZATION_MAP[name] || name;
    }
}
