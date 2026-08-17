import { createReadToolDefinition } from '../../../../src/core/plugins/tools/read/read.js';
import { executeLegacyTool, toLegacyToolDefinition } from '../adapter/core-tool-adapter.js';

export const READ_TOOL_NAME = 'read';

export const readToolDefinition = toLegacyToolDefinition(createReadToolDefinition(process.cwd()));

export async function executeRead(cwd: string, targetPath: string, offset?: number, limit?: number): Promise<string> {
    return executeLegacyTool(createReadToolDefinition(cwd), {
        path: targetPath,
        ...(offset === undefined ? {} : { offset }),
        ...(limit === undefined ? {} : { limit }),
    });
}
