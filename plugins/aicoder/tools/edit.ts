import * as fs from 'fs/promises';
import { constants } from 'fs';
import * as path from 'path';
import { stripBom, detectLineEnding, normalizeToLF, applyEditsToNormalizedContent, restoreLineEndings } from '../edit-diff.js';
import { withFileMutationQueue } from './file-mutation-queue.js';

export const EDIT_TOOL_NAME = 'edit';

export const editToolDefinition = {
    type: 'function',
    function: {
        name: EDIT_TOOL_NAME,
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
};

export async function executeEdit(cwd: string, targetPath: string, edits: any[]): Promise<string> {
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

        return withFileMutationQueue(absolutePath, async () => {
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
        });
    } catch (error: any) {
        return JSON.stringify({ error: error.message || String(error) });
    }
}
