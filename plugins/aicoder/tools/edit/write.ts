import { createWriteToolDefinition } from '../../../../src/plugins-tool-write/write.js';
import { executeLegacyTool, toLegacyToolDefinition } from '../adapter/core-tool-adapter.js';

export const WRITE_TOOL_NAME = 'write';

export const writeToolDefinition = toLegacyToolDefinition(createWriteToolDefinition(process.cwd()));

export async function executeWrite(cwd: string, targetPath: string, content: string): Promise<string> {
    return executeLegacyTool(createWriteToolDefinition(cwd), {
        path: targetPath,
        content,
    });
}
