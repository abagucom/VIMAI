import { spawn } from 'child_process';
import * as path from 'path';
import { createInterface } from 'readline';
import { DEFAULT_MAX_BYTES, formatSize, truncateHead } from '../truncate.js';
import { ensureTool } from '../../../src/utils/tools-manager.js';

export const FIND_TOOL_NAME = 'find';
const DEFAULT_LIMIT = 1000;

export const findToolDefinition = {
    type: 'function',
    function: {
        name: FIND_TOOL_NAME,
        description: `Search for files by glob pattern. Returns matching file paths relative to the search directory. Ignores .git and node_modules by default. Output is truncated to ${DEFAULT_LIMIT} results or ${DEFAULT_MAX_BYTES / 1024}KB (whichever is hit first).`,
        parameters: {
            type: 'object',
            properties: {
                pattern: {
                    type: 'string',
                    description: 'Glob pattern to match files, e.g. "*.ts", "**/*.json"'
                },
                path: {
                    type: 'string',
                    description: 'Directory to search in (default: current directory)'
                },
                limit: {
                    type: 'number',
                    description: `Maximum number of results (default: ${DEFAULT_LIMIT})`
                }
            },
            required: ['pattern']
        }
    }
};

export async function executeFind(cwd: string, pattern: string, targetPath?: string, limit?: number): Promise<string> {
    return new Promise((resolve) => {
        (async () => {
            try {
                const searchPath = path.resolve(cwd, targetPath || ".");
                const effectiveLimit = limit ?? DEFAULT_LIMIT;
                
                const fdPath = await ensureTool("fd", true);
                if (!fdPath) {
                    resolve(JSON.stringify({ error: "fd is not available and could not be downloaded." }));
                    return;
                }
                
                const args: string[] = [
                    "--glob",
                    "--color=never",
                    "--hidden",
                    "--no-require-git",
                    "--max-results",
                    String(effectiveLimit)
                ];

                let effectivePattern = pattern;
                if (pattern.includes("/")) {
                    args.push("--full-path");
                    if (!pattern.startsWith("/") && !pattern.startsWith("**/") && pattern !== "**") {
                        effectivePattern = `**/${pattern}`;
                    }
                }
                args.push("--", effectivePattern, searchPath);

                const child = spawn(fdPath, args, { stdio: ["ignore", "pipe", "pipe"] });
                const rl = createInterface({ input: child.stdout });
                let stderr = "";
                const lines: string[] = [];
                let resultLimitReached = false;

                child.stderr?.on("data", (chunk) => {
                    stderr += chunk.toString();
                });

                rl.on("line", (line) => {
                    if (lines.length < effectiveLimit) {
                        lines.push(line);
                    } else if (!resultLimitReached) {
                        resultLimitReached = true;
                        child.kill(); 
                    }
                });

                child.on("error", (error) => {
                    rl.close();
                    resolve(JSON.stringify({ error: `Failed to run fd: ${error.message}` }));
                });

                child.on("close", (code) => {
                    rl.close();
                    
                    if (code !== 0 && !resultLimitReached) {
                        const errorMsg = stderr.trim() || `fd exited with code ${code}`;
                        if (lines.length === 0) {
                            return resolve(JSON.stringify({ error: errorMsg }));
                        }
                    }

                    if (lines.length === 0) {
                        return resolve(JSON.stringify({ content: "No files found matching pattern" }));
                    }

                    const relativized = lines.map(rawLine => {
                        const line = rawLine.replace(/\r$/, "").trim();
                        if (!line) return "";
                        const hadTrailingSlash = line.endsWith("/") || line.endsWith("\\");
                        let relativePath = line;
                        if (line.startsWith(searchPath)) {
                            relativePath = line.slice(searchPath.length + 1);
                        } else {
                            relativePath = path.relative(searchPath, line);
                        }
                        if (hadTrailingSlash && !relativePath.endsWith("/")) relativePath += "/";
                        return relativePath.split(path.sep).join("/");
                    }).filter(Boolean);

                    const rawOutput = relativized.join("\n");
                    const truncation = truncateHead(rawOutput, { maxLines: Number.MAX_SAFE_INTEGER });
                    let output = truncation.content;
                    
                    const notices: string[] = [];
                    if (resultLimitReached) {
                        notices.push(`${effectiveLimit} results limit reached. Use limit=${effectiveLimit * 2} for more, or refine pattern`);
                    }
                    if (truncation.truncated) {
                        notices.push(`${formatSize(DEFAULT_MAX_BYTES)} limit reached`);
                    }
                    if (notices.length > 0) {
                        output += `\n\n[${notices.join(". ")}]`;
                    }

                    resolve(JSON.stringify({ content: output }));
                });
            } catch (e: any) {
                resolve(JSON.stringify({ error: e.message || String(e) }));
            }
        })();
    });
}
