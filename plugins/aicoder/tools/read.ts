import { constants } from 'fs';
import { access, readFile } from 'fs/promises';
import * as path from 'path';
import { DEFAULT_MAX_BYTES, DEFAULT_MAX_LINES, formatSize, truncateHead } from '../truncate.js';

export const READ_TOOL_NAME = 'read';

export const readToolDefinition = {
    type: 'function',
    function: {
        name: READ_TOOL_NAME,
        description: `Read the contents of a file. For text files, output is truncated to ${DEFAULT_MAX_LINES} lines or ${DEFAULT_MAX_BYTES / 1024}KB (whichever is hit first). Use offset/limit for large files. When you need the full file, continue with offset until complete.`,
        parameters: {
            type: 'object',
            properties: {
                path: {
                    type: 'string',
                    description: 'Path to the file to read (relative or absolute)'
                },
                offset: {
                    type: 'number',
                    description: 'Line number to start reading from (1-indexed)'
                },
                limit: {
                    type: 'number',
                    description: 'Maximum number of lines to read'
                }
            },
            required: ['path']
        }
    }
};

export async function executeRead(cwd: string, targetPath: string, offset?: number, limit?: number): Promise<string> {
    try {
        const absolutePath = path.resolve(cwd, targetPath);
        await access(absolutePath, constants.R_OK);

        const buffer = await readFile(absolutePath);
        const textContent = buffer.toString("utf-8");
        const allLines = textContent.split("\n");
        const totalFileLines = allLines.length;

        const startLine = offset ? Math.max(0, offset - 1) : 0;
        const startLineDisplay = startLine + 1;

        if (startLine >= allLines.length) {
            return JSON.stringify({ error: `Offset ${offset} is beyond end of file (${allLines.length} lines total)` });
        }

        let selectedContent: string;
        let userLimitedLines: number | undefined;

        if (limit !== undefined) {
            const endLine = Math.min(startLine + limit, allLines.length);
            selectedContent = allLines.slice(startLine, endLine).join("\n");
            userLimitedLines = endLine - startLine;
        } else {
            selectedContent = allLines.slice(startLine).join("\n");
        }

        const truncation = truncateHead(selectedContent);
        let outputText: string;

        if (truncation.firstLineExceedsLimit) {
            const firstLineSize = formatSize(Buffer.byteLength(allLines[startLine] || "", "utf-8"));
            outputText = `[Line ${startLineDisplay} is ${firstLineSize}, exceeds ${formatSize(DEFAULT_MAX_BYTES)} limit.]`;
        } else if (truncation.truncated) {
            const endLineDisplay = startLineDisplay + truncation.outputLines - 1;
            const nextOffset = endLineDisplay + 1;
            outputText = truncation.content;
            if (truncation.truncatedBy === "lines") {
                outputText += `\n\n[Showing lines ${startLineDisplay}-${endLineDisplay} of ${totalFileLines}. Use offset=${nextOffset} to continue.]`;
            } else {
                outputText += `\n\n[Showing lines ${startLineDisplay}-${endLineDisplay} of ${totalFileLines} (${formatSize(DEFAULT_MAX_BYTES)} limit). Use offset=${nextOffset} to continue.]`;
            }
        } else if (userLimitedLines !== undefined && startLine + userLimitedLines < allLines.length) {
            const remaining = allLines.length - (startLine + userLimitedLines);
            const nextOffset = startLine + userLimitedLines + 1;
            outputText = `${truncation.content}\n\n[${remaining} more lines in file. Use offset=${nextOffset} to continue.]`;
        } else {
            outputText = truncation.content;
        }

        return JSON.stringify({
            content: outputText
        });
    } catch (error: any) {
        return JSON.stringify({ error: error.message || String(error) });
    }
}
