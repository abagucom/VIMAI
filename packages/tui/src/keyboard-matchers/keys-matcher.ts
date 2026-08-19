import {
	isKittyProtocolActive,
	type KeyId,
} from "../keyboard-keys/keys-types.js";
import {
	MODIFIERS,
	SYMBOL_KEYS,
} from "../keyboard-keys/keys-sequences.js";
import {
	matchesKittySequence,
	matchesModifyOtherKeys,
	parseKeyId,
	rawCtrlChar,
} from "../keyboard-keys/keys-parser.js";
import { matchSpecialKey } from "./keys-matcher-special.js";

function matchPrintableKey(key: string, data: string, modifier: number): boolean {
	const _kittyProtocolActive = isKittyProtocolActive();
	const isDigit = key >= "0" && key <= "9";

	if (key.length === 1 && ((key >= "a" && key <= "z") || isDigit || SYMBOL_KEYS.has(key))) {
		const codepoint = key.charCodeAt(0);
		const rawCtrl = rawCtrlChar(key);
		const isLetter = key >= "a" && key <= "z";

		if (modifier === MODIFIERS.ctrl + MODIFIERS.alt && !_kittyProtocolActive && rawCtrl) {
			if (data === `\x1b${rawCtrl}`) return true;
		}

		if (modifier === MODIFIERS.alt && !_kittyProtocolActive && (isLetter || isDigit)) {
			if (data === `\x1b${key}`) return true;
		}

		if (modifier === MODIFIERS.ctrl) {
			if (rawCtrl && data === rawCtrl) return true;
			return (
				matchesKittySequence(data, codepoint, MODIFIERS.ctrl) ||
				matchesModifyOtherKeys(data, codepoint, MODIFIERS.ctrl)
			);
		}

		if (modifier === MODIFIERS.shift + MODIFIERS.ctrl) {
			return (
				matchesKittySequence(data, codepoint, MODIFIERS.shift + MODIFIERS.ctrl) ||
				matchesModifyOtherKeys(data, codepoint, MODIFIERS.shift + MODIFIERS.ctrl)
			);
		}

		if (modifier === MODIFIERS.shift) {
			if (isLetter && data === key.toUpperCase()) return true;
			return (
				matchesKittySequence(data, codepoint, MODIFIERS.shift) ||
				matchesModifyOtherKeys(data, codepoint, MODIFIERS.shift)
			);
		}

		if (modifier !== 0) {
			return (
				matchesKittySequence(data, codepoint, modifier) ||
				matchesModifyOtherKeys(data, codepoint, modifier)
			);
		}

		return data === key || matchesKittySequence(data, codepoint, 0);
	}

	return false;
}

export function matchesKey(data: string, keyId: KeyId): boolean {
	const parsed = parseKeyId(keyId);
	if (!parsed) return false;

	const { key, ctrl, shift, alt, super: superModifier } = parsed;
	let modifier = 0;
	if (shift) modifier |= MODIFIERS.shift;
	if (alt) modifier |= MODIFIERS.alt;
	if (ctrl) modifier |= MODIFIERS.ctrl;
	if (superModifier) modifier |= MODIFIERS.super;

	if (matchSpecialKey(key, data, modifier)) return true;
	return matchPrintableKey(key, data, modifier);
}
