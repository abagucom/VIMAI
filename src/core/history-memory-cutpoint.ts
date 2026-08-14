export interface HistoryItem {
	request: string;
	response: string;
	timestamp?: number;
}

export interface CutPointResult {
	firstKeptEntryIndex: number;
	turnStartIndex: number;
	isSplitTurn: boolean;
}

export function estimateTokens(text: string): number {
	return Math.ceil(text.length / 4);
}

export function findCutPoint(
	items: HistoryItem[],
	keepRecentTokens: number,
): CutPointResult {
	if (items.length === 0) {
		return { firstKeptEntryIndex: 0, turnStartIndex: -1, isSplitTurn: false };
	}

	let accumulatedTokens = 0;
	let cutIndex = items.length;

	for (let i = items.length - 1; i >= 0; i--) {
		const requestTokens = estimateTokens(items[i].request);
		const responseTokens = estimateTokens(items[i].response);
		const itemTokens = requestTokens + responseTokens;

		if (accumulatedTokens + itemTokens > keepRecentTokens) {
			if (accumulatedTokens + responseTokens <= keepRecentTokens) {
				return {
					firstKeptEntryIndex: i,
					turnStartIndex: i,
					isSplitTurn: true,
				};
			}
			return {
				firstKeptEntryIndex: i + 1,
				turnStartIndex: -1,
				isSplitTurn: false,
			};
		}

		accumulatedTokens += itemTokens;
		cutIndex = i;
	}

	return {
		firstKeptEntryIndex: cutIndex,
		turnStartIndex: -1,
		isSplitTurn: false,
	};
}

export interface CompactionPreparation {
	firstKeptEntryIndex: number;
	itemsToSummarize: HistoryItem[];
	turnPrefixRequest: string | null;
	isSplitTurn: boolean;
}

export function prepareCompaction(
	items: HistoryItem[],
	keepRecentTokens: number,
): CompactionPreparation | undefined {
	const cutPoint = findCutPoint(items, keepRecentTokens);

	if (cutPoint.firstKeptEntryIndex === 0 && !cutPoint.isSplitTurn) {
		return undefined;
	}

	const historyEnd = cutPoint.isSplitTurn ? cutPoint.turnStartIndex : cutPoint.firstKeptEntryIndex;
	const itemsToSummarize = items.slice(0, historyEnd);
	const turnPrefixRequest = cutPoint.isSplitTurn ? items[cutPoint.turnStartIndex].request : null;

	return {
		firstKeptEntryIndex: cutPoint.firstKeptEntryIndex,
		itemsToSummarize,
		turnPrefixRequest,
		isSplitTurn: cutPoint.isSplitTurn,
	};
}
