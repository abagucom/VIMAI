export const ESC = "\x1b";
export const BRACKETED_PASTE_START = "\x1b[200~";
export const BRACKETED_PASTE_END = "\x1b[201~";

export function isCompleteSequence(data: string): "complete" | "incomplete" | "not-escape" {
	if (!data.startsWith(ESC)) return "not-escape";
	if (data.length === 1) return "incomplete";

	const second = data[1];

	if (second === "[") return isCompleteCsiSequence(data);
	if (second === "]") return isCompleteOscSequence(data);
	if (second === "P") return isCompleteDcsSequence(data);
	if (second === "_") return isCompleteApcSequence(data);
	if (second === "O") return data.length >= 3 ? "complete" : "incomplete";
	if (second === "^") return isCompleteOscSequence(data);

	if (second >= " " && second <= "/") return data.length >= 3 ? "complete" : "incomplete";

	return "complete";
}

export function isCompleteCsiSequence(data: string): "complete" | "incomplete" {
	if (data.startsWith("\x1b[M")) {
		return data.length >= 6 ? "complete" : "incomplete";
	}
	for (let i = 2; i < data.length; i++) {
		const char = data[i];
		if (char >= "@" && char <= "~") return "complete";
	}
	return "incomplete";
}

export function isCompleteOscSequence(data: string): "complete" | "incomplete" {
	if (data.endsWith("\x07") || data.endsWith("\x1b\\")) return "complete";
	return "incomplete";
}

export function isCompleteDcsSequence(data: string): "complete" | "incomplete" {
	if (data.endsWith("\x1b\\")) return "complete";
	return "incomplete";
}

export function isCompleteApcSequence(data: string): "complete" | "incomplete" {
	if (data.endsWith("\x1b\\")) return "complete";
	return "incomplete";
}

export function parseUnmodifiedKittyPrintableCodepoint(sequence: string): number | undefined {
	if (!sequence.startsWith("\x1b[") || !sequence.endsWith("u")) return undefined;

	const body = sequence.slice(2, -1);
	const match = body.match(/^(\d+)(?::\d+)?(?:;(\d+))?$/);
	if (!match) return undefined;

	const codepoint = Number.parseInt(match[1], 10);
	const modifierParam = match[2] ? Number.parseInt(match[2], 10) : 1;

	if (Number.isNaN(codepoint) || Number.isNaN(modifierParam) || modifierParam !== 1) {
		return undefined;
	}

	return codepoint;
}

export function extractCompleteSequences(buffer: string): { sequences: string[]; remainder: string } {
	const sequences: string[] = [];
	let i = 0;

	while (i < buffer.length) {
		if (buffer[i] === ESC) {
			const sub = buffer.slice(i);
			const state = isCompleteSequence(sub);

			if (state === "incomplete") {
				break;
			}

			if (state === "complete") {
				let endIdx = 1;
				if (sub[1] === "[") {
					if (sub.startsWith("\x1b[M")) {
						endIdx = 6;
					} else {
						for (let j = 2; j < sub.length; j++) {
							const char = sub[j];
							if (char >= "@" && char <= "~") {
								endIdx = j + 1;
								break;
							}
						}
					}
				} else if (sub[1] === "]") {
					const belIdx = sub.indexOf("\x07");
					const stIdx = sub.indexOf("\x1b\\");
					if (belIdx !== -1 && (stIdx === -1 || belIdx < stIdx)) {
						endIdx = belIdx + 1;
					} else if (stIdx !== -1) {
						endIdx = stIdx + 2;
					}
				} else if (sub[1] === "P" || sub[1] === "_") {
					const stIdx = sub.indexOf("\x1b\\");
					if (stIdx !== -1) {
						endIdx = stIdx + 2;
					}
				} else if (sub[1] === "O") {
					endIdx = 3;
				} else if (sub[1] === ESC) {
					if (sub.length >= 3 && (sub[2] === "[" || sub[2] === "]" || sub[2] === "O" || sub[2] === "P" || sub[2] === "_" || sub[2] === ESC)) {
						endIdx = 1;
					} else {
						endIdx = 2;
					}
				} else {
					endIdx = 2;
				}

				sequences.push(sub.slice(0, endIdx));
				i += endIdx;
				continue;
			}
		}

		// Emit each Unicode codepoint as its own sequence
		const nextEsc = buffer.indexOf(ESC, i + 1);
		if (nextEsc === -1) {
			// No more ESC sequences — emit remaining chars one codepoint at a time
			while (i < buffer.length) {
				const c = buffer.codePointAt(i);
				if (c === undefined) break;
				const s = String.fromCodePoint(c);
				sequences.push(s);
				i += s.length;
			}
		} else {
			// Emit chars up to the next ESC, one codepoint at a time
			while (i < nextEsc) {
				const c = buffer.codePointAt(i);
				if (c === undefined) break;
				const s = String.fromCodePoint(c);
				sequences.push(s);
				i += s.length;
			}
		}
	}

	return { sequences, remainder: buffer.slice(i) };
}
