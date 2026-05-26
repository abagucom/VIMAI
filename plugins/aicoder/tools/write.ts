import { mkdir, writeFile } from 'fs/promises';
import * as path from 'path';
import { withFileMutationQueue } from './file-mutation-queue.js';

export const WRITE_TOOL_NAME = 'write';

export const writeToolDefinition = {
    type: 'function',
    function: {
        name: WRITE_TOOL_NAME,
        description: "Write content to a file. Creates the file if it doesn't exist, overwrites if it does. Automatically creates parent directories.",
        parameters: {
            type: 'object',
            properties: {
                path: {
                    type: 'string',
                    description: 'Path to the file to write (relative or absolute)'
                },
                content: {
                    type: 'string',
                    description: 'Content to write to the file'
                }
            },
            required: ['path', 'content']
        }
    }
};

export async function executeWrite(cwd: string, targetPath: string, content: string): Promise<string> {
    try {
        const absolutePath = path.resolve(cwd, targetPath);
        const dir = path.dirname(absolutePath);
        
        // Wrap fs modifications in mutation queue
        return withFileMutationQueue(absolutePath, async () => {
            // Ensure parent directories exist
            await mkdir(dir, { recursive: true });
            
            // Write the content
            await writeFile(absolutePath, content, "utf-8");
            
            return JSON.stringify({
                content: `Successfully wrote ${Buffer.byteLength(content, 'utf-8')} bytes to ${targetPath}`
            });
        });
    } catch (error: any) {
        return JSON.stringify({ error: error.message || String(error) });
    }
}
