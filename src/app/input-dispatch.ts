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

export interface ShortcutSequenceResult {
    matchedAction: string | null;
    pending: boolean;
}

const SPECIAL_SHIFT_CHARACTERS = new Set(['?', '{', '}', '+', '|', ':', '%']);
const NAMED_SEQUENCE_KEYS = new Set([
    'backspace',
    'delete',
    'down',
    'end',
    'enter',
    'esc',
    'escape',
    'home',
    'insert',
    'left',
    'pagedown',
    'pageup',
    'return',
    'right',
    'space',
    'tab',
    'up',
]);
// Blessed sends key.name='return' for CR (\r) and 'enter' for LF (\n).
// We canonicalize both to 'enter' so shortcut bindings work uniformly.
const KEY_NAME_ALIASES: Record<string, string> = {
    return: 'enter',
};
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
            const rawPart = segment.trim();
            const part = rawPart.toLowerCase();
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
                    if (rawPart.length === 1 && /^[A-Z]$/.test(rawPart)) {
                        parsed.modifiers.shift = true;
                        parsed.key = rawPart.toLowerCase();
                        break;
                    }

                    if (rawPart.length === 1 && SPECIAL_SHIFT_CHARACTERS.has(rawPart)) {
                        parsed.modifiers.shift = true;
                        parsed.key = rawPart;
                        break;
                    }

                    parsed.key = part;
                    break;
            }
        }

        return parsed;
    }

    static isPlainTextInput(modifiers: Partial<InputModifiers>): boolean {
        return !modifiers.ctrl && !modifiers.alt;
    }

    static keyEventToCombo(key: blessed.Widgets.Events.IKeyEventArg): ParsedKeyCombo {
        return {
            key: this.normalizeActualKey(key),
            modifiers: this.extractModifiers(key),
        };
    }

    static parseShortcutSequence(binding: string): ParsedKeyCombo[] {
        return this.tokenizeShortcutSequence(binding).map(token => this.parseKeyCombo(token));
    }

    static matchesShortcutBindings(key: blessed.Widgets.Events.IKeyEventArg, bindings: string[]): boolean {
        return bindings.some(binding => this.matchesKeyCombo(key, binding));
    }

    static matchesShortcutSequence(sequence: ParsedKeyCombo[], bindings: string[]): boolean {
        return bindings.some(binding => {
            const target = this.parseShortcutSequence(binding);
            return sequence.length === target.length && sequence.every((combo, index) => this.matchesParsedCombo(combo, target[index]));
        });
    }

    static shortcutBindingsHavePrefix(sequence: ParsedKeyCombo[], bindings: string[]): boolean {
        return bindings.some(binding => {
            const target = this.parseShortcutSequence(binding);
            return sequence.length < target.length && sequence.every((combo, index) => this.matchesParsedCombo(combo, target[index]));
        });
    }

    static matchesKeyCombo(key: blessed.Widgets.Events.IKeyEventArg, combo: string): boolean {
        const target = this.parseKeyCombo(combo);
        const actual = this.keyEventToCombo(key);
        let actualKey = actual.key;
        let targetKey = target.key;

        if (actualKey === '/' && actual.modifiers.shift && targetKey === '?') {
            actualKey = '?';
        }
        if (actualKey === '{' && actual.modifiers.shift && targetKey === '[') {
            actualKey = '[';
        }
        if (actualKey === '}' && actual.modifiers.shift && targetKey === ']') {
            actualKey = ']';
        }

        if (targetKey.length === 1) {
            targetKey = targetKey.toLowerCase();
        }

        return actualKey === targetKey
            && actual.modifiers.ctrl === target.modifiers.ctrl
            && actual.modifiers.alt === target.modifiers.alt
            && actual.modifiers.shift === target.modifiers.shift;
    }

    static setupGlobalKeys(
        screen: blessed.Widgets.Screen,
        bindings: { quit: string[]; focusNext: string[]; focusPrevious: string[] },
        actions: { onQuit: () => void; onFocusNext: () => void; onFocusPrevious: () => void }
    ) {
        const tracker = new ShortcutSequenceTracker({
            quit: bindings.quit,
            focusNext: bindings.focusNext,
            focusPrevious: bindings.focusPrevious,
        });

        screen.on('keypress', (_ch, key) => {
            if (key.full === 'C-c') {
                tracker.reset();
                actions.onQuit();
                return;
            }

            const result = tracker.handleKey(key);
            if (result.pending) {
                return;
            }

            switch (result.matchedAction) {
                case 'quit':
                    actions.onQuit();
                    return;
                case 'focusNext':
                    actions.onFocusNext();
                    return;
                case 'focusPrevious':
                    actions.onFocusPrevious();
                    return;
                default:
                    return;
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

        const full = typeof key.full === 'string' ? key.full : '';
        const fullTokens = this.fullKeyTokens(full);
        const modifierTokens = this.fullModifierTokens(fullTokens);

        if (!modifiers.ctrl && modifierTokens.includes('c')) {
            modifiers.ctrl = true;
        }

        if (!modifiers.alt && modifierTokens.includes('m')) {
            modifiers.alt = true;
        }

        if (!modifiers.shift && (modifierTokens.includes('s') || this.fullKeyIndicatesShift(fullTokens))) {
            modifiers.shift = true;
        }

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
        const name = typeof key.name === 'string' ? key.name.toLowerCase() : '';
        // Check named keys FIRST — before sequence length, because Enter has name='enter'
        // but sequence='\r' (length 1), which would otherwise return '\r' instead of 'enter'.
        // Blessed sends 'return' (CR) or 'enter' (LF) for the Enter key; canonicalize both.
        if (NAMED_SEQUENCE_KEYS.has(name)) {
            const canonical = KEY_NAME_ALIASES[name] || name;
            return SHIFT_NORMALIZATION_MAP[canonical] || canonical;
        }

        const sequence = typeof key.sequence === 'string' ? key.sequence : '';
        if (sequence.length === 1) {
            return sequence.length === 1 ? sequence.toLowerCase() : sequence;
        }

        const fullKeyToken = this.fullKeyTokens(typeof key.full === 'string' ? key.full : '').at(-1);
        if (fullKeyToken) {
            const normalizedFullKey = fullKeyToken.toLowerCase();
            return SHIFT_NORMALIZATION_MAP[normalizedFullKey] || normalizedFullKey;
        }

        return SHIFT_NORMALIZATION_MAP[name] || name;
    }


    private static fullKeyTokens(full: string): string[] {
        return full.split('-').map(token => token.trim()).filter(Boolean);
    }

    private static fullModifierTokens(tokens: string[]): string[] {
        return tokens.slice(0, -1).map(token => token.toLowerCase());
    }

    private static fullKeyIndicatesShift(tokens: string[]): boolean {
        const lastToken = tokens[tokens.length - 1] || '';
        return (lastToken.length === 1 && /[A-Z]/.test(lastToken)) || SPECIAL_SHIFT_CHARACTERS.has(lastToken);
    }

    private static matchesParsedCombo(actual: ParsedKeyCombo, target: ParsedKeyCombo): boolean {
        return actual.key === target.key
            && actual.modifiers.ctrl === target.modifiers.ctrl
            && actual.modifiers.alt === target.modifiers.alt
            && actual.modifiers.shift === target.modifiers.shift;
    }

    private static tokenizeShortcutSequence(binding: string): string[] {
        return binding
            .trim()
            .split(/\s+/)
            .filter(Boolean)
            .flatMap(token => this.expandSequenceToken(token));
    }

    private static expandSequenceToken(token: string): string[] {
        const normalized = token.toLowerCase();
        if (token.includes('+') || token.length === 1 || NAMED_SEQUENCE_KEYS.has(normalized) || /^f\d+$/i.test(token)) {
            return [token];
        }

        return token.split('');
    }
}

export class ShortcutSequenceTracker {
    private pending: ParsedKeyCombo[] = [];
    private bindings: Record<string, string[]>;
    private actionOrder: string[];

    constructor(bindings: Record<string, string[]>) {
        this.bindings = bindings;
        this.actionOrder = Object.keys(bindings);
    }

    reset(): void {
        this.pending = [];
    }

    handleKey(key: blessed.Widgets.Events.IKeyEventArg): ShortcutSequenceResult {
        const combo = InputDispatcher.keyEventToCombo(key);

        if (this.pending.length > 0) {
            const candidate = [...this.pending, combo];
            const matchedAction = this.findExactMatch(candidate);
            if (matchedAction) {
                this.pending = [];
                return { matchedAction, pending: false };
            }

            if (this.hasPrefix(candidate)) {
                this.pending = candidate;
                return { matchedAction: null, pending: true };
            }

            this.pending = [];
        }

        const sequence = [combo];
        const matchedAction = this.findExactMatch(sequence);
        if (matchedAction) {
            return { matchedAction, pending: false };
        }

        if (this.hasPrefix(sequence)) {
            this.pending = sequence;
            return { matchedAction: null, pending: true };
        }

        return { matchedAction: null, pending: false };
    }

    private findExactMatch(sequence: ParsedKeyCombo[]): string | null {
        for (const action of this.actionOrder) {
            if (InputDispatcher.matchesShortcutSequence(sequence, this.bindings[action])) {
                return action;
            }
        }

        return null;
    }

    private hasPrefix(sequence: ParsedKeyCombo[]): boolean {
        return this.actionOrder.some(action => InputDispatcher.shortcutBindingsHavePrefix(sequence, this.bindings[action]));
    }
}
