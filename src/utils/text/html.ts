export interface DecodedEntity {
	char: string;
	entity: string;
}

export function decodeHtmlEntityAt(text: string, index: number): DecodedEntity | undefined {
	if (text[index] !== "&") return undefined;
	const match = text.slice(index).match(/^&(amp|lt|gt|quot|#39|#x27);/);
	if (!match) return undefined;
	const map: Record<string, string> = {
		"&amp;": "&",
		"&lt;": "<",
		"&gt;": ">",
		"&quot;": '"',
		"&#39;": "'",
		"&#x27;": "'",
	};
	const entity = match[0];
	return { char: map[entity] ?? entity, entity };
}
