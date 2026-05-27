import { createLsToolDefinition } from '../../../src/core/tools/ls.js';
import { executeLegacyTool, toLegacyToolDefinition } from './core-tool-adapter.js';

export const LS_TOOL_NAME = 'ls';

export const lsToolDefinition = toLegacyToolDefinition(createLsToolDefinition(process.cwd()));

export async function executeLs(cwd: string, targetPath?: string, limit?: number): Promise<string> {
    return executeLegacyTool(createLsToolDefinition(cwd), {
        ...(targetPath === undefined ? {} : { path: targetPath }),
        ...(limit === undefined ? {} : { limit }),
    });
}
