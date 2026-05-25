import * as fs from 'fs/promises';
import { constants } from 'fs';
import * as path from 'path';
import { stripBom, detectLineEnding, normalizeToLF, applyEditsToNormalizedContent, restoreLineEndings } from './edit-diff.js';

export const TOOL_RUN_LINUX = 'run_linux';
export const TOOL_FETCH_WEBPAGE = 'fetch_webpage';
export const TOOL_EDIT_FILE = 'edit_file';

export const TOOL_DEFINITIONS = [
    {
        type: 'function',
        function: {
            name: TOOL_RUN_LINUX,
            description: 'Run a Linux shell command in the workspace directory.',
            parameters: {
                type: 'object',
                properties: {
                    command: {
                        type: 'string',
                        description: 'The full shell command to execute.'
                    }
                },
                required: ['command']
            }
        }
    },
    {
        type: 'function',
        function: {
            name: TOOL_FETCH_WEBPAGE,
            description: 'Fetch the content of a web page.',
            parameters: {
                type: 'object',
                properties: {
                    url: {
                        type: 'string',
                        description: 'The URL to fetch.'
                    }
                },
                required: ['url']
            }
        }
    },
    {
        type: 'function',
        function: {
            name: TOOL_EDIT_FILE,
            description: 'Edit a single file using exact text replacement. Uses fuzzy-matching fallback for whitespace/indentation. Every edits[].oldText must match a unique, non-overlapping region of the original file. If two changes affect the same block or nearby lines, merge them into one edit instead of emitting overlapping edits.',
            parameters: {
                type: 'object',
                properties: {
                    path: {
                        type: 'string',
                        description: 'Path to the file to edit (relative to workspace or absolute)'
                    },
                    edits: {
                        type: 'array',
                        description: 'One or more targeted replacements. Do not include overlapping or nested edits.',
                        items: {
                            type: 'object',
                            properties: {
                                oldText: {
                                    type: 'string',
                                    description: 'Exact text for one targeted replacement. It must be unique in the original file and must not overlap with any other edits[].oldText in the same call.'
                                },
                                newText: {
                                    type: 'string',
                                    description: 'Replacement text for this targeted edit.'
                                }
                            },
                            required: ['oldText', 'newText']
                        }
                    }
                },
                required: ['path', 'edits']
            }
        }
    }
];

export class ToolExecutor {
    static async execute(cwd: string, toolCall: { name: string; arguments: any }): Promise<string> {
        const { name, arguments: args } = toolCall;

        switch (name) {
            case TOOL_RUN_LINUX:
                return this.runCommand(cwd, args.command);
            case TOOL_FETCH_WEBPAGE:
                return this.fetchWebpage(args.url);
            case TOOL_EDIT_FILE:
                return this.editFile(cwd, args.path, args.edits);
            default:
                return JSON.stringify({ error: `Unsupported tool: ${name}` });
        }
    }

    private static async runCommand(cwd: string, command: string): Promise<string> {
        const { spawn } = await import('child_process');
        const { OutputAccumulator } = await import('./output-accumulator.js');
        const { DEFAULT_MAX_BYTES, formatSize } = await import('./truncate.js');

        const output = new OutputAccumulator({ tempFilePrefix: "vimai-bash" });
        
        return new Promise((resolve) => {
            const child = spawn(command, {
                cwd,
                shell: true,
                stdio: ["ignore", "pipe", "pipe"]
            });

            child.stdout?.on('data', (data: Buffer) => output.append(data));
            child.stderr?.on('data', (data: Buffer) => output.append(data));

            child.on('close', async (exitCode) => {
                output.finish();
                const snapshot = output.snapshot({ persistIfTruncated: true });
                await output.closeTempFile();

                const truncation = snapshot.truncation;
                let text = snapshot.content || "";
                
                if (truncation.truncated) {
                    const startLine = truncation.totalLines - truncation.outputLines + 1;
                    const endLine = truncation.totalLines;
                    if (truncation.lastLinePartial) {
                        const lastLineSize = formatSize(output.getLastLineBytes());
                        text += `\n\n[Showing last ${formatSize(truncation.outputBytes)} of line ${endLine} (line is ${lastLineSize}). Full output: ${snapshot.fullOutputPath}]`;
                    } else if (truncation.truncatedBy === "lines") {
                        text += `\n\n[Showing lines ${startLine}-${endLine} of ${truncation.totalLines}. Full output: ${snapshot.fullOutputPath}]`;
                    } else {
                        text += `\n\n[Showing lines ${startLine}-${endLine} of ${truncation.totalLines} (${formatSize(DEFAULT_MAX_BYTES)} limit). Full output: ${snapshot.fullOutputPath}]`;
                    }
                }

                resolve(JSON.stringify({
                    command,
                    output: text,
                    exit_code: exitCode ?? 1
                }));
            });

            child.on('error', async (error: any) => {
                output.finish();
                const snapshot = output.snapshot({ persistIfTruncated: true });
                await output.closeTempFile();

                resolve(JSON.stringify({
                    command,
                    output: snapshot.content + `\n\nError: ${error.message}`,
                    exit_code: error.code || 1
                }));
            });
        });
    }

    private static async fetchWebpage(url: string): Promise<string> {
        try {
            const response = await fetch(url);
            const data = await response.text();
            return JSON.stringify({
                url,
                content: data
            });
        } catch (error: any) {
            return JSON.stringify({
                error: `Failed to fetch URL: ${error.message}`
            });
        }
    }

    private static async editFile(cwd: string, targetPath: string, edits: any[]): Promise<string> {
        try {
            if (!Array.isArray(edits) || edits.length === 0) {
                return JSON.stringify({ error: 'edits must contain at least one replacement.' });
            }
            const absolutePath = path.resolve(cwd, targetPath);
            
            try {
                await fs.access(absolutePath, constants.R_OK | constants.W_OK);
            } catch (error: any) {
                return JSON.stringify({ error: `Could not edit file: ${targetPath}. ${error.code}` });
            }

            const rawContent = await fs.readFile(absolutePath, "utf-8");
            const { bom, text: content } = stripBom(rawContent);
            const originalEnding = detectLineEnding(content);
            const normalizedContent = normalizeToLF(content);
            
            const { newContent } = applyEditsToNormalizedContent(normalizedContent, edits, targetPath);
            const finalContent = bom + restoreLineEndings(newContent, originalEnding);
            
            await fs.writeFile(absolutePath, finalContent, "utf-8");

            return JSON.stringify({
                success: true,
                message: `Successfully replaced ${edits.length} block(s) in ${targetPath}.`
            });
        } catch (error: any) {
            return JSON.stringify({ error: error.message || String(error) });
        }
    }
}
