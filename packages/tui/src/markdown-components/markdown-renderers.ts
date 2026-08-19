import type { Token, Tokens } from "marked";
import { visibleWidth, wrapTextWithAnsi } from "../text-utils/utils.ts";
import type { DefaultTextStyle, InlineStyleContext, MarkdownTheme } from "./markdown-theme.js";

export function applyDefaultStyle(text: string, defaultTextStyle?: DefaultTextStyle, theme?: MarkdownTheme): string {
	if (!defaultTextStyle || !theme) return text;
	let styled = text;
	if (defaultTextStyle.color) styled = defaultTextStyle.color(styled);
	if (defaultTextStyle.bold && typeof theme.bold === "function") styled = theme.bold(styled);
	if (defaultTextStyle.italic && typeof theme.italic === "function") styled = theme.italic(styled);
	if (defaultTextStyle.strikethrough && typeof theme.strikethrough === "function") styled = theme.strikethrough(styled);
	if (defaultTextStyle.underline && typeof theme.underline === "function") styled = theme.underline(styled);
	return styled;
}

export function getStylePrefix(styleFn: (text: string) => string): string {
	const sentinel = "\u0000";
	const styled = styleFn(sentinel);
	const idx = styled.indexOf(sentinel);
	return idx >= 0 ? styled.slice(0, idx) : "";
}

export function getDefaultStylePrefix(defaultTextStyle?: DefaultTextStyle, theme?: MarkdownTheme): string {
	if (!defaultTextStyle || !theme) return "";
	return getStylePrefix((text) => applyDefaultStyle(text, defaultTextStyle, theme));
}

export function renderInlineTokens(
	tokens: Token[],
	theme: MarkdownTheme,
	styleContext: InlineStyleContext,
): string {
	let result = "";
	const { applyText, stylePrefix } = styleContext;
	const applyTextWithNewlines = (text: string) => text.split("\n").map(applyText).join("\n");

	for (const token of tokens) {
		switch (token.type) {
			case "text":
				result += token.tokens?.length ? renderInlineTokens(token.tokens, theme, styleContext) : applyTextWithNewlines(token.text);
				break;
			case "paragraph":
				result += renderInlineTokens(token.tokens || [], theme, styleContext);
				break;
			case "strong":
				result += theme.bold(renderInlineTokens(token.tokens || [], theme, styleContext)) + stylePrefix;
				break;
			case "em":
				result += theme.italic(renderInlineTokens(token.tokens || [], theme, styleContext)) + stylePrefix;
				break;
			case "codespan":
				result += theme.code(token.text) + stylePrefix;
				break;
			case "link": {
				const linkText = renderInlineTokens(token.tokens || [], theme, styleContext);
				const styledLink = theme.link(theme.underline(linkText));
				const hrefForComparison = token.href.startsWith("mailto:") ? token.href.slice(7) : token.href;
				result += token.text === token.href || token.text === hrefForComparison ? styledLink + stylePrefix : styledLink + theme.linkUrl(` (${token.href})`) + stylePrefix;
				break;
			}
			case "br":
				result += "\n";
				break;
			case "del":
				result += theme.strikethrough(renderInlineTokens(token.tokens || [], theme, styleContext)) + stylePrefix;
				break;
			case "html":
				if ("raw" in token && typeof token.raw === "string") result += applyTextWithNewlines(token.raw);
				break;
			default:
				if ("text" in token && typeof token.text === "string") result += applyTextWithNewlines(token.text);
		}
	}
	while (stylePrefix && result.endsWith(stylePrefix)) result = result.slice(0, -stylePrefix.length);
	return result;
}

export function renderToken(
	token: Token,
	width: number,
	theme: MarkdownTheme,
	styleContext: InlineStyleContext,
	nextTokenType?: string,
): string[] {
	const lines: string[] = [];

	switch (token.type) {
		case "heading": {
			const headingLevel = token.depth;
			const headingPrefix = `${"#".repeat(headingLevel)} `;
			const headingStyleFn =
				headingLevel === 1
					? (text: string) => {
						const u = typeof theme.underline === "function" ? theme.underline(text) : text;
						const b = typeof theme.bold === "function" ? theme.bold(u) : u;
						return typeof theme.heading === "function" ? theme.heading(b) : b;
				  }
				: (text: string) => {
						const b = typeof theme.bold === "function" ? theme.bold(text) : text;
						return typeof theme.heading === "function" ? theme.heading(b) : b;
				  };
			const headingContext: InlineStyleContext = { applyText: headingStyleFn, stylePrefix: getStylePrefix(headingStyleFn) };
			const headingText = renderInlineTokens(token.tokens || [], theme, headingContext);
			lines.push(headingLevel >= 3 ? headingStyleFn(headingPrefix) + headingText : headingText);
			if (nextTokenType && nextTokenType !== "space") lines.push("");
			break;
		}
		case "paragraph":
			lines.push(renderInlineTokens(token.tokens || [], theme, styleContext));
			if (nextTokenType && nextTokenType !== "list" && nextTokenType !== "space") lines.push("");
			break;
		case "text":
			lines.push(renderInlineTokens([token], theme, styleContext));
			break;
		case "code": {
			const indent = theme.codeBlockIndent ?? "  ";
			lines.push(theme.codeBlockBorder(`\`\`\`${token.lang || ""}`));
			if (theme.highlightCode) {
				for (const hlLine of theme.highlightCode(token.text, token.lang)) lines.push(`${indent}${hlLine}`);
			} else {
				for (const codeLine of token.text.split("\n")) lines.push(`${indent}${theme.codeBlock(codeLine)}`);
			}
			lines.push(theme.codeBlockBorder("```"));
			if (nextTokenType && nextTokenType !== "space") lines.push("");
			break;
		}
		case "list":
			lines.push(...renderList(token as Tokens.List, 0, width, theme, styleContext));
			break;
		case "table":
			lines.push(...renderTable(token as Tokens.Table, width, theme, styleContext, nextTokenType));
			break;
		case "blockquote": {
			const quoteStyle = (text: string) => theme.quote(theme.italic(text));
			const quoteStylePrefix = getStylePrefix(quoteStyle);
			const applyQuoteStyle = (line: string): string => {
				if (!quoteStylePrefix) return quoteStyle(line);
				return quoteStyle(line.replace(/\x1b\[0m/g, `\x1b[0m${quoteStylePrefix}`));
			};
			const quoteContentWidth = Math.max(1, width - 2);
			const quoteContext: InlineStyleContext = { applyText: (t) => t, stylePrefix: quoteStylePrefix };
			const quoteTokens = token.tokens || [];
			const quoteLines: string[] = [];
			for (let i = 0; i < quoteTokens.length; i++) {
				quoteLines.push(...renderToken(quoteTokens[i], quoteContentWidth, theme, quoteContext, quoteTokens[i + 1]?.type));
			}
			while (quoteLines.length > 0 && quoteLines[quoteLines.length - 1] === "") quoteLines.pop();
			for (const qLine of quoteLines) {
				for (const wrappedLine of wrapTextWithAnsi(applyQuoteStyle(qLine), quoteContentWidth)) {
					lines.push(theme.quoteBorder("│ ") + wrappedLine);
				}
			}
			if (nextTokenType && nextTokenType !== "space") lines.push("");
			break;
		}
		case "hr":
			lines.push(theme.hr("─".repeat(Math.min(width, 80))));
			if (nextTokenType && nextTokenType !== "space") lines.push("");
			break;
		case "html":
			if ("raw" in token && typeof token.raw === "string") lines.push(applyDefaultStyle(token.raw.trim()));
			break;
		case "space":
			lines.push("");
			break;
		default:
			if ("text" in token && typeof token.text === "string") lines.push(token.text);
	}
	return lines;
}

export function renderList(
	token: Tokens.List,
	depth: number,
	width: number,
	theme: MarkdownTheme,
	styleContext: InlineStyleContext,
): string[] {
	const lines: string[] = [];
	const indent = "    ".repeat(depth);
	const startNumber = typeof token.start === "number" ? token.start : 1;

	for (let i = 0; i < token.items.length; i++) {
		const item = token.items[i];
		const bullet = token.ordered ? `${startNumber + i}. ` : "- ";
		const taskMarker = item.task ? `[${item.checked ? "x" : " "}] ` : "";
		const marker = bullet + taskMarker;
		const firstPrefix = indent + theme.listBullet(marker);
		const continuationPrefix = indent + " ".repeat(visibleWidth(marker));
		const itemWidth = Math.max(1, width - visibleWidth(firstPrefix));
		let renderedAnyLine = false;

		for (const itemToken of item.tokens) {
			if (itemToken.type === "list") {
				lines.push(...renderList(itemToken as Tokens.List, depth + 1, width, theme, styleContext));
				renderedAnyLine = true;
				continue;
			}
			const itemLines = renderToken(itemToken, itemWidth, theme, styleContext);
			for (const line of itemLines) {
				for (const wrappedLine of wrapTextWithAnsi(line, itemWidth)) {
					lines.push((renderedAnyLine ? continuationPrefix : firstPrefix) + wrappedLine);
					renderedAnyLine = true;
				}
			}
		}
		if (!renderedAnyLine) lines.push(firstPrefix);
	}
	return lines;
}

import { renderTable as renderTableExternal } from "./markdown-table.js";

export function renderTable(
	token: Tokens.Table,
	availableWidth: number,
	theme: MarkdownTheme,
	styleContext: InlineStyleContext,
	nextTokenType?: string,
): string[] {
	return renderTableExternal(token, availableWidth, theme, styleContext, renderInlineTokens, nextTokenType);
}
