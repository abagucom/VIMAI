import { readdir, stat } from 'fs/promises';
import * as path from 'path';
import { DEFAULT_MAX_BYTES, formatSize, truncateHead } from '../truncate.js';

export const LS_TOOL_NAME = 'ls';
const DEFAULT_LIMIT = 500;

export const lsToolDefinition = {
    type: 'function',
    function: {
        name: LS_TOOL_NAME,
        description: `List directory contents. Returns entries sorted alphabetically, with '/' suffix for directories. Includes dotfiles. Output is truncated to ${DEFAULT_LIMIT} entries or ${DEFAULT_MAX_BYTES / 1024}KB (whichever is hit first).`,
        parameters: {
            type: 'object',
            properties: {
                path: {
                    type: 'string',
                    description: 'Directory to list (default: current directory)'
                },
                limit: {
                    type: 'number',
                    description: `Maximum number of entries to return (default: ${DEFAULT_LIMIT})`
                }
            }
        }
    }
};

export async function executeLs(cwd: string, targetPath?: string, limit?: number): Promise<string> {
    try {
        const dirPath = path.resolve(cwd, targetPath || ".");
        const effectiveLimit = limit ?? DEFAULT_LIMIT;

        let dirStat;
        try {
            dirStat = await stat(dirPath);
        } catch {
            return JSON.stringify({ error: `Path not found: ${dirPath}` });
        }

        if (!dirStat.isDirectory()) {
            return JSON.stringify({ error: `Not a directory: ${dirPath}` });
        }

        const entries = await readdir(dirPath);
        entries.sort((a, b) => a.toLowerCase().localeCompare(b.toLowerCase()));

        const results: string[] = [];
        let entryLimitReached = false;
        
        for (const entry of entries) {
            if (results.length >= effectiveLimit) {
                entryLimitReached = true;
                break;
            }

            const fullPath = path.join(dirPath, entry);
            let suffix = "";
            try {
                const entryStat = await stat(fullPath);
                if (entryStat.isDirectory()) suffix = "/";
            } catch {
                // Skip unreadable files
                continue;
            }
            results.push(entry + suffix);
        }

        if (results.length === 0) {
            return JSON.stringify({ content: "(empty directory)" });
        }

        const rawOutput = results.join("\n");
        const truncation = truncateHead(rawOutput, { maxLines: Number.MAX_SAFE_INTEGER });
        let output = truncation.content;
        
        const notices: string[] = [];
        if (entryLimitReached) {
            notices.push(`${effectiveLimit} entries limit reached. Use limit=${effectiveLimit * 2} for more`);
        }
        if (truncation.truncated) {
            notices.push(`${formatSize(DEFAULT_MAX_BYTES)} limit reached`);
        }
        if (notices.length > 0) {
            output += `\n\n[${notices.join(". ")}]`;
        }

        return JSON.stringify({ content: output });
    } catch (error: any) {
        return JSON.stringify({ error: error.message || String(error) });
    }
}
