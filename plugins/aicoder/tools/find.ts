import { spawn } from 'child_process';
import * as path from 'path';
import { createInterface } from 'readline';
import { DEFAULT_MAX_BYTES, formatSize, truncateHead } from '../truncate.js';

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
        try {
            const searchPath = path.resolve(cwd, targetPath || ".");
            const effectiveLimit = limit ?? DEFAULT_LIMIT;
            
            // Transform common glob patterns to native find name patterns.
            // If pattern is '**/*.json', standard find treats it as '*.json' for -name.
            let findPattern = pattern;
            if (findPattern.startsWith('**/')) {
                findPattern = findPattern.slice(3);
            }
            
            // Basic fallback implementation using Linux `find` natively available in containers
            const args = [
                searchPath,
                '-not', '-path', '*/node_modules/*',
                '-not', '-path', '*/.git/*',
                '-name', findPattern,
                '-type', 'f'
            ];

            const child = spawn('find', args, { stdio: ["ignore", "pipe", "pipe"] });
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
                    child.kill(); // Stop process early to save resources
                }
            });

            child.on("error", (error) => {
                rl.close();
                resolve(JSON.stringify({ error: `Failed to run find: ${error.message}` }));
            });

            child.on("close", (code) => {
                rl.close();
                
                // Allow exit code 143 (SIGTERM) when we purposefully killed the process due to limit
                if (code !== 0 && !resultLimitReached) {
                    const errorMsg = stderr.trim() || `find exited with code ${code}`;
                    if (lines.length === 0) {
                        return resolve(JSON.stringify({ error: errorMsg }));
                    }
                }

                if (lines.length === 0) {
                    return resolve(JSON.stringify({ content: "No files found matching pattern" }));
                }

                const relativized = lines.map(line => {
                    const cleanLine = line.trim();
                    let relativePath = cleanLine;
                    if (cleanLine.startsWith(searchPath)) {
                        relativePath = cleanLine.slice(searchPath.length + 1);
                    } else {
                        relativePath = path.relative(searchPath, cleanLine);
                    }
                    return relativePath.split(path.sep).join("/");
                });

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
    });
}
