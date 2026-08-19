import { createFindToolDefinition } from '../../../../src/plugins-tool-search/find.js';
import { executeLegacyTool, toLegacyToolDefinition } from '../adapter/core-tool-adapter.js';

export const FIND_TOOL_NAME = 'find';

export const findToolDefinition = toLegacyToolDefinition(createFindToolDefinition(process.cwd()));

export async function executeFind(cwd: string, pattern: string, targetPath?: string, limit?: number): Promise<string> {
    return executeLegacyTool(createFindToolDefinition(cwd), {
        pattern,
        ...(targetPath === undefined ? {} : { path: targetPath }),
        ...(limit === undefined ? {} : { limit }),
    });
}
