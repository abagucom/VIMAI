import { createWriteToolDefinition } from '../../../src/core/tools/write.js';
import { executeLegacyTool, toLegacyToolDefinition } from './core-tool-adapter.js';

export const WRITE_TOOL_NAME = 'write';

export const writeToolDefinition = toLegacyToolDefinition(createWriteToolDefinition(process.cwd()));

export async function executeWrite(cwd: string, targetPath: string, content: string): Promise<string> {
    return executeLegacyTool(createWriteToolDefinition(cwd), {
        path: targetPath,
        content,
    });
}
