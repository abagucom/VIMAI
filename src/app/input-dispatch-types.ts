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

export const SPECIAL_SHIFT_CHARACTERS = new Set(['?', '{', '}', '+', '|', ':', '%']);
export const NAMED_SEQUENCE_KEYS = new Set([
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

export const KEY_NAME_ALIASES: Record<string, string> = {
	return: 'enter',
	esc: 'escape',
};

export const SHIFT_NORMALIZATION_MAP: Record<string, string> = {
	'?': '/',
	'{': '[',
	'}': ']',
};

export function emptyModifiers(): InputModifiers {
	return { ctrl: false, alt: false, shift: false };
}

export function parseKeyCombo(combo: string): ParsedKeyCombo {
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
			default:
				if (rawPart.length === 1 && rawPart >= 'A' && rawPart <= 'Z') {
					parsed.key = rawPart.toLowerCase();
					parsed.modifiers.shift = true;
				} else {
					parsed.key = KEY_NAME_ALIASES[part] || rawPart;
				}
				break;
		}
	}

	return parsed;
}
