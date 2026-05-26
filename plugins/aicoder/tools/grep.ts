import { spawn } from 'child_process';
import { stat, readFile } from 'fs/promises';
import * as path from 'path';
import { createInterface } from 'readline';
import { DEFAULT_MAX_BYTES, formatSize, truncateHead, truncateLine } from '../truncate.js';
import { ensureTool } from '../../../src/utils/tools-manager.js';

export const GREP_TOOL_NAME = 'grep';
const DEFAULT_LIMIT = 100;

export const grepToolDefinition = {
    type: 'function',
    function: {
        name: GREP_TOOL_NAME,
        description: `Search file contents for a pattern. Returns matching lines with file paths and line numbers. Respects .gitignore. Output is truncated to ${DEFAULT_LIMIT} matches or ${DEFAULT_MAX_BYTES / 1024}KB (whichever is hit first).`,
        parameters: {
            type: 'object',
            properties: {
                pattern: {
                    type: 'string',
                    description: 'Search pattern (regex or literal string)'
                },
                path: {
                    type: 'string',
                    description: 'Directory or file to search (default: current directory)'
                },
                glob: {
                    type: 'string',
                    description: 'Filter files by glob pattern, e.g. \'*.ts\' or \'**/*.spec.ts\''
                },
                ignoreCase: {
                    type: 'boolean',
                    description: 'Case-insensitive search (default: false)'
                },
                literal: {
                    type: 'boolean',
                    description: 'Treat pattern as literal string instead of regex (default: false)'
                },
                context: {
                    type: 'number',
                    description: 'Number of lines to show before and after each match (default: 0)'
                },
                limit: {
                    type: 'number',
                    description: 'Maximum number of matches to return (default: 100)'
                }
            },
            required: ['pattern']
        }
    }
};

export async function executeGrep(
    cwd: string,
    pattern: string,
    searchPath?: string,
    glob?: string,
    ignoreCase?: boolean,
    literal?: boolean,
    context?: number,
    limit?: number
): Promise<string> {
    return new Promise((resolve) => {
        (async () => {
            try {
                const targetPath = path.resolve(cwd, searchPath || '.');
                let isDirectory = false;
                try {
                    isDirectory = (await stat(targetPath)).isDirectory();
                } catch {
                    resolve(JSON.stringify({ error: `Path not found: ${targetPath}` }));
                    return;
                }

                const contextValue = context && context > 0 ? context : 0;
                const effectiveLimit = Math.max(1, limit ?? DEFAULT_LIMIT);

                const formatPath = (filePath: string): string => {
                    if (isDirectory) {
                        const relativePath = path.relative(targetPath, filePath);
                        if (relativePath && !relativePath.startsWith("..")) {
                            return relativePath.replace(/\\/g, "/");
                        }
                    }
                    return path.basename(filePath);
                };

                const fileCache = new Map<string, string[]>();
                const getFileLines = async (filePath: string): Promise<string[]> => {
                    let lines = fileCache.get(filePath);
                    if (!lines) {
                        try {
                            const content = await readFile(filePath, 'utf-8');
                            lines = content.replace(/\r\n/g, "\n").replace(/\r/g, "\n").split("\n");
                        } catch {
                            lines = [];
                        }
                        fileCache.set(filePath, lines);
                    }
                    return lines;
                };

                const args: string[] = ["--json", "--line-number", "--color=never", "--hidden"];
                if (ignoreCase) args.push("--ignore-case");
                if (literal) args.push("--fixed-strings");
                if (glob) args.push("--glob", glob);
                args.push("--", pattern, targetPath);

                const rgPath = await ensureTool("rg", true);
                if (!rgPath) {
                    resolve(JSON.stringify({ error: "ripgrep (rg) is not installed or available in PATH." }));
                    return;
                }

                const child = spawn(rgPath, args, { stdio: ["ignore", "pipe", "pipe"] });
                const rl = createInterface({ input: child.stdout });
                let stderr = "";
                let matchCount = 0;
                let matchLimitReached = false;
                let linesTruncated = false;
                let killedDueToLimit = false;
                const outputLines: string[] = [];

                const stopChild = (dueToLimit = false) => {
                    if (!child.killed) {
                        killedDueToLimit = dueToLimit;
                        child.kill();
                    }
                };

                child.stderr?.on("data", (chunk) => {
                    stderr += chunk.toString();
                });

                const formatBlock = async (filePath: string, lineNumber: number): Promise<string[]> => {
                    const relativePath = formatPath(filePath);
                    const lines = await getFileLines(filePath);
                    if (!lines.length) return [`${relativePath}:${lineNumber}: (unable to read file)`];
                    const block: string[] = [];
                    const start = contextValue > 0 ? Math.max(1, lineNumber - contextValue) : lineNumber;
                    const end = contextValue > 0 ? Math.min(lines.length, lineNumber + contextValue) : lineNumber;
                    for (let current = start; current <= end; current++) {
                        const lineText = lines[current - 1] ?? "";
                        const sanitized = lineText.replace(/\r/g, "");
                        const isMatchLine = current === lineNumber;
                        const { text: truncatedText, wasTruncated } = truncateLine(sanitized);
                        if (wasTruncated) linesTruncated = true;
                        if (isMatchLine) block.push(`${relativePath}:${current}: ${truncatedText}`);
                        else block.push(`${relativePath}-${current}- ${truncatedText}`);
                    }
                    return block;
                };

                const matches: Array<{ filePath: string; lineNumber: number; lineText?: string }> = [];
                rl.on("line", (line) => {
                    if (!line.trim() || matchCount >= effectiveLimit) return;
                    let event: any;
                    try {
                        event = JSON.parse(line);
                    } catch {
                        return;
                    }
                    if (event.type === "match") {
                        matchCount++;
                        const filePath = event.data?.path?.text;
                        const lineNumber = event.data?.line_number;
                        const lineText = event.data?.lines?.text;
                        if (filePath && typeof lineNumber === "number")
                            matches.push({ filePath, lineNumber, lineText });
                        if (matchCount >= effectiveLimit) {
                            matchLimitReached = true;
                            stopChild(true);
                        }
                    }
                });

                child.on("error", (error: any) => {
                    if (error.code === 'ENOENT') {
                        resolve(JSON.stringify({ error: "ripgrep (rg) is not installed or available in PATH." }));
                    } else {
                        resolve(JSON.stringify({ error: `Failed to run ripgrep: ${error.message}` }));
                    }
                });

                child.on("close", async (code) => {
                    rl.close();
                    if (!killedDueToLimit && code !== 0 && code !== 1) {
                        const errorMsg = stderr.trim() || `ripgrep exited with code ${code}`;
                        resolve(JSON.stringify({ error: errorMsg }));
                        return;
                    }
                    if (matchCount === 0) {
                        resolve(JSON.stringify({ content: "No matches found" }));
                        return;
                    }

                    for (const match of matches) {
                        if (contextValue === 0 && match.lineText !== undefined) {
                            const relativePath = formatPath(match.filePath);
                            const sanitized = match.lineText
                                .replace(/\r\n/g, "\n")
                                .replace(/\r/g, "")
                                .replace(/\n$/, "");
                            const { text: truncatedText, wasTruncated } = truncateLine(sanitized);
                            if (wasTruncated) linesTruncated = true;
                            outputLines.push(`${relativePath}:${match.lineNumber}: ${truncatedText}`);
                        } else {
                            const block = await formatBlock(match.filePath, match.lineNumber);
                            outputLines.push(...block);
                        }
                    }

                    const rawOutput = outputLines.join("\n");
                    const truncation = truncateHead(rawOutput, { maxLines: Number.MAX_SAFE_INTEGER });
                    let output = truncation.content;
                    const notices: string[] = [];
                    if (matchLimitReached) {
                        notices.push(`${effectiveLimit} matches limit reached. Use limit=${effectiveLimit * 2} for more, or refine pattern`);
                    }
                    if (truncation.truncated) {
                        notices.push(`${formatSize(DEFAULT_MAX_BYTES)} limit reached`);
                    }
                    if (linesTruncated) {
                        notices.push(`Some lines truncated. Use read tool to see full lines`);
                    }
                    if (notices.length > 0) output += `\n\n[${notices.join(". ")}]`;

                    resolve(JSON.stringify({ content: output }));
                });
            } catch (err: any) {
                resolve(JSON.stringify({ error: err.message || String(err) }));
            }
        })();
    });
}
