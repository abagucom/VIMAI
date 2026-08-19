import { type Static, Type } from "@earendil-works/vimai-ai";
import path from "path";
import { keyHint } from "../modes/interactive-ui/renderers/keybinding-hints.js";
import { theme } from "../interactive-theme-color/theme.js";
import type { ToolRenderResultOptions } from "../plugins-tool-view/index.js";
import { pathExists } from "../plugins-manager/path-utils.js";
import { getTextOutput, invalidArgText, shortenPath, str } from "../plugins-resource-context/render-utils.js";
import { DEFAULT_MAX_BYTES, formatSize, type TruncationResult } from "../../plugins/aicoder/tools/view/truncate.js";

export function toPosixPath(value: string): string {
	return value.split(path.sep).join("/");
}

export const findSchema = Type.Object({
	pattern: Type.String({
		description: "Glob pattern to match files, e.g. '*.ts', '**/*.json', or 'src/**/*.spec.ts'",
	}),
	path: Type.Optional(Type.String({ description: "Directory to search in (default: current directory)" })),
	limit: Type.Optional(Type.Number({ description: "Maximum number of results (default: 1000)" })),
});

export type FindToolInput = Static<typeof findSchema>;

export const DEFAULT_LIMIT = 1000;

export interface FindToolDetails {
	truncation?: TruncationResult;
	resultLimitReached?: number;
}

export interface FindOperations {
	/** Check if path exists */
	exists: (absolutePath: string) => Promise<boolean> | boolean;
	/** Find files matching glob pattern. Returns relative or absolute paths. */
	glob: (pattern: string, cwd: string, options: { ignore: string[]; limit: number }) => Promise<string[]> | string[];
}

export const defaultFindOperations: FindOperations = {
	exists: pathExists,
	glob: () => [],
};

export interface FindToolOptions {
	/** Custom operations for find. Default: local filesystem plus fd */
	operations?: FindOperations;
}

export function formatFindCall(
	args: { pattern: string; path?: string; limit?: number } | undefined,
	themeCtx: typeof theme,
): string {
	const pattern = str(args?.pattern);
	const rawPath = str(args?.path);
	const pathStr = rawPath !== null ? shortenPath(rawPath || ".") : null;
	const limit = args?.limit;
	const invalidArg = invalidArgText(themeCtx);
	let text =
		themeCtx.fg("toolTitle", themeCtx.bold("find")) +
		" " +
		(pattern === null ? invalidArg : themeCtx.fg("accent", pattern || "")) +
		themeCtx.fg("toolOutput", ` in ${pathStr === null ? invalidArg : pathStr}`);
	if (limit !== undefined) {
		text += themeCtx.fg("toolOutput", ` (limit ${limit})`);
	}
	return text;
}

export function formatFindResult(
	result: {
		content: Array<{ type: string; text?: string; data?: string; mimeType?: string }>;
		details?: FindToolDetails;
	},
	options: ToolRenderResultOptions,
	themeCtx: typeof theme,
	showImages: boolean,
): string {
	const output = getTextOutput(result, showImages).trim();
	let text = "";
	if (output) {
		const lines = output.split("\n");
		const maxLines = options.expanded ? lines.length : 20;
		const displayLines = lines.slice(0, maxLines);
		const remaining = lines.length - maxLines;
		text += `\n${displayLines.map((line) => themeCtx.fg("toolOutput", line)).join("\n")}`;
		if (remaining > 0) {
			text += `${themeCtx.fg("muted", `\n... (${remaining} more lines,`)} ${keyHint("app.tools.expand", "to expand")})`;
		}
	}

	const resultLimit = result.details?.resultLimitReached;
	const truncation = result.details?.truncation;
	if (resultLimit || truncation?.truncated) {
		const warnings: string[] = [];
		if (resultLimit) warnings.push(`${resultLimit} results limit`);
		if (truncation?.truncated) warnings.push(`${formatSize(truncation.maxBytes ?? DEFAULT_MAX_BYTES)} limit`);
		text += `\n${themeCtx.fg("warning", `[Truncated: ${warnings.join(", ")}]`)}`;
	}
	return text;
}
