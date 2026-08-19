import type { AgentTool } from "../plugins-tool-view/index.js";
import { type TextContent } from "@earendil-works/vimai-ai";
import { Text } from "@earendil-works/vimai-tui";
import { keyHint } from "../modes/interactive-ui/renderers/keybinding-hints.js";
import { getLanguageFromPath, highlightCode, type Theme } from "../interactive-theme-color/theme.js";
import type { ToolDefinition, ToolRenderResultOptions } from "../plugins-tool-view/index.js";
import { resolveReadPathAsync } from "../plugins-manager/path-utils.js";
import { getTextOutput, replaceTabs, str } from "../plugins-resource-context/render-utils.js";
import { wrapToolDefinition } from "../plugins-runner-core/tool-definition-wrapper.js";
import { DEFAULT_MAX_BYTES, DEFAULT_MAX_LINES, formatSize, truncateHead } from "../../plugins/aicoder/tools/view/truncate.js";

import {
	defaultReadOperations,
	formatCompactReadCall,
	formatReadCall,
	getCompactReadClassification,
	ReadRenderArgs,
	readSchema,
	ReadToolDetails,
	ReadToolOptions,
	trimTrailingEmptyLines,
} from "./read-types.js";

export * from "./read-types.js";

function formatReadResult(
	args: ReadRenderArgs | undefined,
	result: { content: TextContent[]; details?: ReadToolDetails },
	options: ToolRenderResultOptions,
	theme: Theme,
	showImages: boolean,
	_cwd: string,
	isError: boolean,
): string {
	if (!options.expanded && !isError) {
		return "";
	}

	const rawPath = str(args?.file_path ?? args?.path);
	const output = getTextOutput(result, showImages);
	const lang = rawPath ? getLanguageFromPath(rawPath) : undefined;
	const renderedLines = lang ? highlightCode(replaceTabs(output), lang) : output.split("\n");
	const lines = trimTrailingEmptyLines(renderedLines);
	const maxLines = options.expanded ? lines.length : 10;
	const displayLines = lines.slice(0, maxLines);
	const remaining = lines.length - maxLines;
	let text = `\n${displayLines.map((line: string) => (lang ? replaceTabs(line) : theme.fg("toolOutput", replaceTabs(line)))).join("\n")}`;
	if (remaining > 0) {
		text += `${theme.fg("muted", `\n... (${remaining} more lines,`)} ${keyHint("app.tools.expand", "to expand")})`;
	}

	const truncation = result.details?.truncation;
	if (truncation?.truncated) {
		if (truncation.firstLineExceedsLimit) {
			text += `\n${theme.fg("warning", `[First line exceeds ${formatSize(truncation.maxBytes ?? DEFAULT_MAX_BYTES)} limit]`)}`;
		} else if (truncation.truncatedBy === "lines") {
			text += `\n${theme.fg("warning", `[Truncated: showing ${truncation.outputLines} of ${truncation.totalLines} lines (${truncation.maxLines ?? DEFAULT_MAX_LINES} line limit)]`)}`;
		} else {
			text += `\n${theme.fg("warning", `[Truncated: ${truncation.outputLines} lines shown (${formatSize(truncation.maxBytes ?? DEFAULT_MAX_BYTES)} limit)]`)}`;
		}
	}
	return text;
}

export function createReadToolDefinition(
	cwd: string,
	options?: ReadToolOptions,
): ToolDefinition<typeof readSchema, ReadToolDetails | undefined> {
	const ops = options?.operations ?? defaultReadOperations;
	return {
		name: "read",
		label: "read",
		description: `Read the contents of a file. For text files, output is truncated to ${DEFAULT_MAX_LINES} lines or ${DEFAULT_MAX_BYTES / 1024}KB (whichever is hit first). Use offset/limit for large files. When you need the full file, continue with offset until complete.`,
		promptSnippet: "Read file contents",
		promptGuidelines: ["Use read to examine files instead of cat or sed."],
		parameters: readSchema,
		async execute(
			_toolCallId,
			{ path, offset, limit }: { path: string; offset?: number; limit?: number },
			signal?: AbortSignal,
			_onUpdate?,
			ctx?,
		) {
			return new Promise<{ content: TextContent[]; details: ReadToolDetails | undefined }>(
				(resolve, reject) => {
					if (signal?.aborted) {
						reject(new Error("Operation aborted"));
						return;
					}
					let aborted = false;
					const onAbort = () => {
						aborted = true;
						reject(new Error("Operation aborted"));
					};
					signal?.addEventListener("abort", onAbort, { once: true });

					(async () => {
						try {
							const absolutePath = await resolveReadPathAsync(path, cwd);
							if (aborted) return;
							// Check if file exists and is readable.
							await ops.access(absolutePath);
							if (aborted) return;
							let content: TextContent[];
							let details: ReadToolDetails | undefined;

							// Read text content.
							const buffer = await ops.readFile(absolutePath);
							const textContent = buffer.toString("utf-8");
							const allLines = textContent.split("\n");
							const totalFileLines = allLines.length;
							// Apply offset if specified. Convert from 1-indexed input to 0-indexed array access.
							const startLine = offset ? Math.max(0, offset - 1) : 0;
							const startLineDisplay = startLine + 1;
							// Check if offset is out of bounds.
							if (startLine >= allLines.length) {
								throw new Error(`Offset ${offset} is beyond end of file (${allLines.length} lines total)`);
							}
							let selectedContent: string;
							let userLimitedLines: number | undefined;
							// If limit is specified by the user, honor it first. Otherwise truncateHead decides.
							if (limit !== undefined) {
								const endLine = Math.min(startLine + limit, allLines.length);
								selectedContent = allLines.slice(startLine, endLine).join("\n");
								userLimitedLines = endLine - startLine;
							} else {
								selectedContent = allLines.slice(startLine).join("\n");
							}
							// Apply truncation, respecting both line and byte limits.
							const truncation = truncateHead(selectedContent);
							let outputText: string;
							if (truncation.firstLineExceedsLimit) {
								// First line alone exceeds the byte limit. Point the model at a bash fallback.
								const firstLineSize = formatSize(Buffer.byteLength(allLines[startLine], "utf-8"));
								outputText = `[Line ${startLineDisplay} is ${firstLineSize}, exceeds ${formatSize(DEFAULT_MAX_BYTES)} limit. Use bash: sed -n '${startLineDisplay}p' ${path} | head -c ${DEFAULT_MAX_BYTES}]`;
								details = { truncation };
							} else if (truncation.truncated) {
								// Truncation occurred. Build an actionable continuation notice.
								const endLineDisplay = startLineDisplay + truncation.outputLines - 1;
								const nextOffset = endLineDisplay + 1;
								outputText = truncation.content;
								if (truncation.truncatedBy === "lines") {
									outputText += `\n\n[Showing lines ${startLineDisplay}-${endLineDisplay} of ${totalFileLines}. Use offset=${nextOffset} to continue.]`;
								} else {
									outputText += `\n\n[Showing lines ${startLineDisplay}-${endLineDisplay} of ${totalFileLines} (${formatSize(DEFAULT_MAX_BYTES)} limit). Use offset=${nextOffset} to continue.]`;
								}
								details = { truncation };
							} else if (userLimitedLines !== undefined && startLine + userLimitedLines < allLines.length) {
								// User-specified limit stopped early, but the file still has more content.
								const remaining = allLines.length - (startLine + userLimitedLines);
								const nextOffset = startLine + userLimitedLines + 1;
								outputText = `${truncation.content}\n\n[${remaining} more lines in file. Use offset=${nextOffset} to continue.]`;
							} else {
								// No truncation and no remaining user-limited content.
								outputText = truncation.content;
							}
							content = [{ type: "text", text: outputText }];

							if (aborted) return;
							signal?.removeEventListener("abort", onAbort);
							resolve({ content, details });
						} catch (error: any) {
							signal?.removeEventListener("abort", onAbort);
							if (!aborted) reject(error);
						}
					})();
				},
			);
		},
		renderCall(args, theme, context) {
			const text = (context.lastComponent as Text | undefined) ?? new Text("", 0, 0);
			const classification = !context.expanded ? getCompactReadClassification(args, context.cwd) : undefined;
			text.setText(
				classification ? formatCompactReadCall(classification, args, theme) : formatReadCall(args, theme),
			);
			return text;
		},
		renderResult(result, options, theme, context) {
			const text = (context.lastComponent as Text | undefined) ?? new Text("", 0, 0);
			text.setText(
				formatReadResult(context.args, result as any, options, theme, context.showImages, context.cwd, context.isError),
			);
			return text;
		},
	};
}

export function createReadTool(cwd: string, options?: ReadToolOptions): AgentTool<typeof readSchema> {
	return wrapToolDefinition(createReadToolDefinition(cwd, options));
}
