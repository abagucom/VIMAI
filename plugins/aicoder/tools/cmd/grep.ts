import { createGrepToolDefinition } from '../../../../src/core/plugins/tools/find-grep/part1/grep.js';
import { executeLegacyTool, toLegacyToolDefinition } from '../adapter/core-tool-adapter.js';

export const GREP_TOOL_NAME = 'grep';

export const grepToolDefinition = toLegacyToolDefinition(createGrepToolDefinition(process.cwd()));

export async function executeGrep(
    cwd: string,
    pattern: string,
    searchPath?: string,
    glob?: string,
    ignoreCase?: boolean,
    literal?: boolean,
    context?: number,
    limit?: number
): Promise<string> {
    return executeLegacyTool(createGrepToolDefinition(cwd), {
        pattern,
        ...(searchPath === undefined ? {} : { path: searchPath }),
        ...(glob === undefined ? {} : { glob }),
        ...(ignoreCase === undefined ? {} : { ignoreCase }),
        ...(literal === undefined ? {} : { literal }),
        ...(context === undefined ? {} : { context }),
        ...(limit === undefined ? {} : { limit }),
    });
}
