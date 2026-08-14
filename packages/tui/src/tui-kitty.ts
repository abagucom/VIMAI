import { extractKittyImageIds, KITTY_SEQUENCE_PREFIX } from "./tui-types.js";

export function collectKittyImageIds(lines: string[]): Set<number> {
	const ids = new Set<number>();
	for (const line of lines) {
		for (const id of extractKittyImageIds(line)) {
			ids.add(id);
		}
	}
	return ids;
}

export function deleteKittyImages(ids: Iterable<number>): string {
	let ansi = "";
	for (const id of ids) {
		ansi += `\x1b_Ga=d,d=I,i=${id}\x1b\\`;
	}
	return ansi;
}

export function expandLastChangedForKittyImages(
	lines: string[],
	firstChanged: number,
	lastChanged: number,
): number {
	let expandedLastChanged = lastChanged;
	for (let row = firstChanged; row <= lastChanged && row < lines.length; row++) {
		if (lines[row].includes(KITTY_SEQUENCE_PREFIX)) {
			expandedLastChanged = lines.length - 1;
			break;
		}
	}
	return expandedLastChanged;
}

export function deleteChangedKittyImages(
	previousLines: string[],
	firstChanged: number,
	lastChanged: number,
): string {
	const changedKittyIds = new Set<number>();
	for (let row = firstChanged; row <= lastChanged && row < previousLines.length; row++) {
		for (const id of extractKittyImageIds(previousLines[row])) {
			changedKittyIds.add(id);
		}
	}
	return deleteKittyImages(changedKittyIds);
}
