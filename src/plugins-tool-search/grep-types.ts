import { type Static, Type } from "@earendil-works/vimai-ai";
import { readFile as fsReadFile, stat as fsStat } from "fs/promises";
import { keyHint } from "../modes/interactive-ui/renderers/keybinding-hints.js";
import { theme } from "../interactive-theme-color/theme.js";
import type { ToolRenderResultOptions } from "../plugins-tool-view/index.js";
import { getTextOutput, invalidArgText, shortenPath, str } from "../plugins-resource-context/render-utils.js";
import { DEFAULT_MAX_BYTES, formatSize, type TruncationResult } from "../../plugins/aicoder/tools/view/truncate.js";

export const grepSchema = Type.Object({
	pattern: Type.String({ description: "Search pattern (regex or literal string)" }),
	path: Type.Optional(Type.String({ description: "Directory or file to search (default: current directory)" })),
	glob: Type.Optional(Type.String({ description: "Filter files by glob pattern, e.g. '*.ts' or '**/*.spec.ts'" })),
	ignoreCase: Type.Optional(Type.Boolean({ description: "Case-insensitive search (default: false)" })),
	literal: Type.Optional(
		Type.Boolean({ description: "Treat pattern as literal string instead of regex (default: false)" }),
	),
	context: Type.Optional(
		Type.Number({ description: "Number of lines to show before and after each match (default: 0)" }),
	),
	limit: Type.Optional(Type.Number({ description: "Maximum number of matches to return (default: 100)" })),
});

export type GrepToolInput = Static<typeof grepSchema>;
export const DEFAULT_LIMIT = 100;

export interface GrepToolDetails {
	truncation?: TruncationResult;
	matchLimitReached?: number;
	linesTruncated?: boolean;
}

export interface GrepOperations {
	isDirectory: (absolutePath: string) => Promise<boolean> | boolean;
	readFile: (absolutePath: string) => Promise<string> | string;
}

export const defaultGrepOperations: GrepOperations = {
	isDirectory: async (p) => (await fsStat(p)).isDirectory(),
	readFile: (p) => fsReadFile(p, "utf-8"),
};

export interface GrepToolOptions {
	operations?: GrepOperations;
}

export function formatGrepCall(
	args: { pattern: string; path?: string; glob?: string; limit?: number } | undefined,
	themeCtx: typeof theme,
): string {
	const pattern = str(args?.pattern);
	const rawPath = str(args?.path);
	const path = rawPath !== null ? shortenPath(rawPath || ".") : null;
	const glob = str(args?.glob);
	const limit = args?.limit;
	const invalidArg = invalidArgText(themeCtx);
	let text =
		themeCtx.fg("toolTitle", themeCtx.bold("grep")) +
		" " +
		(pattern === null ? invalidArg : themeCtx.fg("accent", `/${pattern || ""}/`)) +
		themeCtx.fg("toolOutput", ` in ${path === null ? invalidArg : path}`);
	if (glob) text += themeCtx.fg("toolOutput", ` (${glob})`);
	if (limit !== undefined) text += themeCtx.fg("toolOutput", ` limit ${limit}`);
	return text;
}

export function formatGrepResult(
	result: {
		content: Array<{ type: string; text?: string; data?: string; mimeType?: string }>;
		details?: GrepToolDetails;
	},
	options: ToolRenderResultOptions,
	themeCtx: typeof theme,
	showImages: boolean,
): string {
	const output = getTextOutput(result, showImages).trim();
	let text = "";
	if (output) {
		const lines = output.split("\n");
		const maxLines = options.expanded ? lines.length : 15;
		const displayLines = lines.slice(0, maxLines);
		const remaining = lines.length - maxLines;
		text += `\n${displayLines.map((line) => themeCtx.fg("toolOutput", line)).join("\n")}`;
		if (remaining > 0) {
			text += `${themeCtx.fg("muted", `\n... (${remaining} more lines,`)} ${keyHint("app.tools.expand", "to expand")})`;
		}
	}

	const matchLimit = result.details?.matchLimitReached;
	const truncation = result.details?.truncation;
	const linesTruncated = result.details?.linesTruncated;
	if (matchLimit || truncation?.truncated || linesTruncated) {
		const warnings: string[] = [];
		if (matchLimit) warnings.push(`${matchLimit} matches limit`);
		if (truncation?.truncated) warnings.push(`${formatSize(truncation.maxBytes ?? DEFAULT_MAX_BYTES)} limit`);
		if (linesTruncated) warnings.push("some lines truncated");
		text += `\n${themeCtx.fg("warning", `[Truncated: ${warnings.join(", ")}]`)}`;
	}
	return text;
}
