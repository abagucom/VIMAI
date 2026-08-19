import type { Tokens } from "marked";
import { visibleWidth, wrapTextWithAnsi } from "../text-utils/utils.ts";
import type { InlineStyleContext, MarkdownTheme } from "./markdown-theme.js";

function getLongestWordWidth(text: string, maxWidth?: number): number {
	const words = text.split(/\s+/).filter((word) => word.length > 0);
	let longest = 0;
	for (const word of words) longest = Math.max(longest, visibleWidth(word));
	return maxWidth === undefined ? longest : Math.min(longest, maxWidth);
}

export function renderTable(
	token: Tokens.Table,
	availableWidth: number,
	theme: MarkdownTheme,
	styleContext: InlineStyleContext,
	renderInlineTokensFn: (tokens: any[], theme: MarkdownTheme, styleContext: InlineStyleContext) => string,
	nextTokenType?: string,
): string[] {
	const lines: string[] = [];
	const numCols = token.header.length;
	if (numCols === 0) return lines;

	const borderOverhead = 3 * numCols + 1;
	const availableForCells = availableWidth - borderOverhead;
	if (availableForCells < numCols) {
		const fallbackLines = token.raw ? wrapTextWithAnsi(token.raw, availableWidth) : [];
		if (nextTokenType && nextTokenType !== "space") fallbackLines.push("");
		return fallbackLines;
	}

	const maxUnbrokenWordWidth = 30;
	const naturalWidths: number[] = [];
	const minWordWidths: number[] = [];
	for (let i = 0; i < numCols; i++) {
		const headerText = renderInlineTokensFn(token.header[i].tokens || [], theme, styleContext);
		naturalWidths[i] = visibleWidth(headerText);
		minWordWidths[i] = Math.max(1, getLongestWordWidth(headerText, maxUnbrokenWordWidth));
	}
	for (const row of token.rows) {
		for (let i = 0; i < row.length; i++) {
			const cellText = renderInlineTokensFn(row[i].tokens || [], theme, styleContext);
			naturalWidths[i] = Math.max(naturalWidths[i] || 0, visibleWidth(cellText));
			minWordWidths[i] = Math.max(minWordWidths[i] || 1, getLongestWordWidth(cellText, maxUnbrokenWordWidth));
		}
	}

	let minColumnWidths = minWordWidths;
	let minCellsWidth = minColumnWidths.reduce((a, b) => a + b, 0);

	if (minCellsWidth > availableForCells) {
		minColumnWidths = new Array(numCols).fill(1);
		const remaining = availableForCells - numCols;
		if (remaining > 0) {
			const totalWeight = minWordWidths.reduce((total, width) => total + Math.max(0, width - 1), 0);
			const growth = minWordWidths.map((width) => {
				const weight = Math.max(0, width - 1);
				return totalWeight > 0 ? Math.floor((weight / totalWeight) * remaining) : 0;
			});
			for (let i = 0; i < numCols; i++) minColumnWidths[i] += growth[i] ?? 0;
			const allocated = growth.reduce((total, width) => total + width, 0);
			let leftover = remaining - allocated;
			for (let i = 0; leftover > 0 && i < numCols; i++) { minColumnWidths[i]++; leftover--; }
		}
		minCellsWidth = minColumnWidths.reduce((a, b) => a + b, 0);
	}

	const totalNaturalWidth = naturalWidths.reduce((a, b) => a + b, 0) + borderOverhead;
	let columnWidths: number[];

	if (totalNaturalWidth <= availableWidth) {
		columnWidths = naturalWidths.map((width, index) => Math.max(width, minColumnWidths[index]));
	} else {
		const totalGrowPotential = naturalWidths.reduce((total, width, index) => total + Math.max(0, width - minColumnWidths[index]), 0);
		const extraWidth = Math.max(0, availableForCells - minCellsWidth);
		columnWidths = minColumnWidths.map((minWidth, index) => {
			const naturalWidth = naturalWidths[index];
			const minWidthDelta = Math.max(0, naturalWidth - minWidth);
			const grow = totalGrowPotential > 0 ? Math.floor((minWidthDelta / totalGrowPotential) * extraWidth) : 0;
			return minWidth + grow;
		});

		const allocated = columnWidths.reduce((a, b) => a + b, 0);
		let remaining = availableForCells - allocated;
		while (remaining > 0) {
			let grew = false;
			for (let i = 0; i < numCols && remaining > 0; i++) {
				if (columnWidths[i] < naturalWidths[i]) { columnWidths[i]++; remaining--; grew = true; }
			}
			if (!grew) break;
		}
	}

	const topBorderCells = columnWidths.map((w) => "─".repeat(w));
	lines.push(`┌─${topBorderCells.join("─┬─")}─┐`);

	const headerCellLines: string[][] = token.header.map((cell, i) =>
		wrapTextWithAnsi(renderInlineTokensFn(cell.tokens || [], theme, styleContext), columnWidths[i]),
	);
	const headerLineCount = Math.max(...headerCellLines.map((c) => c.length));

	for (let lineIdx = 0; lineIdx < headerLineCount; lineIdx++) {
		const rowParts = headerCellLines.map((cellLines, colIdx) => {
			const text = cellLines[lineIdx] || "";
			const padded = text + " ".repeat(Math.max(0, columnWidths[colIdx] - visibleWidth(text)));
			return theme.bold(padded);
		});
		lines.push(`│ ${rowParts.join(" │ ")} │`);
	}

	const separatorCells = columnWidths.map((w) => "─".repeat(w));
	const separatorLine = `├─${separatorCells.join("─┼─")}─┤`;
	lines.push(separatorLine);

	for (let rowIndex = 0; rowIndex < token.rows.length; rowIndex++) {
		const row = token.rows[rowIndex];
		const rowCellLines: string[][] = row.map((cell, i) =>
			wrapTextWithAnsi(renderInlineTokensFn(cell.tokens || [], theme, styleContext), columnWidths[i]),
		);
		const rowLineCount = Math.max(...rowCellLines.map((c) => c.length));

		for (let lineIdx = 0; lineIdx < rowLineCount; lineIdx++) {
			const rowParts = rowCellLines.map((cellLines, colIdx) => {
				const text = cellLines[lineIdx] || "";
				return text + " ".repeat(Math.max(0, columnWidths[colIdx] - visibleWidth(text)));
			});
			lines.push(`│ ${rowParts.join(" │ ")} │`);
		}
		if (rowIndex < token.rows.length - 1) lines.push(separatorLine);
	}

	const bottomBorderCells = columnWidths.map((w) => "─".repeat(w));
	lines.push(`└─${bottomBorderCells.join("─┴─")}─┘`);
	if (nextTokenType && nextTokenType !== "space") lines.push("");
	return lines;
}
