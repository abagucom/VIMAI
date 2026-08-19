import { createBashToolDefinition } from './bash.js';
import { executeLegacyTool, toLegacyToolDefinition } from '../adapter/core-tool-adapter.js';

export const BASH_TOOL_NAME = 'bash';

export const bashToolDefinition = toLegacyToolDefinition(createBashToolDefinition(process.cwd()));

export async function executeBash(cwd: string, command: string, timeout?: number): Promise<string> {
    return executeLegacyTool(createBashToolDefinition(cwd), {
        command,
        ...(timeout === undefined ? {} : { timeout }),
    });
}
