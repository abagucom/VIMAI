import * as constants from '../core/search.constants.js';
import type { SearchMatch } from '../core/search.constants.js';

export function renderSearchLines(
	state: {
		query: string;
		replacement: string;
		wholeWord: boolean;
		caseSensitive: boolean;
		preserveCase: boolean;
		focus: number;
		results: SearchMatch[];
		selected: number;
		searched: boolean;
	},
	innerWidth: number,
): string[] {
	const lines: string[] = [];
	lines.push(`Query: ${state.query}${state.focus === 0 ? "_" : ""}`);
	lines.push(`Replace: ${state.replacement}${state.focus === 1 ? "_" : ""}`);
	lines.push(`[${state.wholeWord ? "X" : " "}] Whole Word${state.focus === 2 ? " <" : ""}`);
	lines.push(`[${state.caseSensitive ? "X" : " "}] Case Sensitive${state.focus === 3 ? " <" : ""}`);
	lines.push(`[${state.preserveCase ? "X" : " "}] Preserve Case${state.focus === 4 ? " <" : ""}`);
	lines.push("Enter on Replace runs selected replacement; Ctrl+Enter runs all");
	lines.push("");

	if (state.results.length === 0) {
		lines.push(state.searched ? constants.SEARCH_NO_RESULTS : constants.SEARCH_TYPE_TO_SEARCH);
		return lines;
	}

	lines.push(`${state.results.length} results`);
	state.results.forEach((m, i) => {
		const marker = i === state.selected && state.focus === 5 ? "> " : "  ";
		lines.push(`${marker}${m.relative_path}:${m.line_number}:${m.column || 1}`);
		lines.push(`    ${m.preview.substring(0, innerWidth - 4)}`);
	});

	return lines;
}
