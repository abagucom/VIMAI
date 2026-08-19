import { createLsToolDefinition } from '../../../../src/plugins-tool-view/ls.js';
import { executeLegacyTool, toLegacyToolDefinition } from '../adapter/core-tool-adapter.js';

export const LS_TOOL_NAME = 'ls';

export const lsToolDefinition = toLegacyToolDefinition(createLsToolDefinition(process.cwd()));

export async function executeLs(cwd: string, targetPath?: string, limit?: number): Promise<string> {
    return executeLegacyTool(createLsToolDefinition(cwd), {
        ...(targetPath === undefined ? {} : { path: targetPath }),
        ...(limit === undefined ? {} : { limit }),
    });
}
