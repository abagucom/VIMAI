import { bashToolDefinition, executeBash, BASH_TOOL_NAME } from './bash.js';
import { editToolDefinition, executeEdit, EDIT_TOOL_NAME } from './edit.js';
import { readToolDefinition, executeRead, READ_TOOL_NAME } from './read.js';
import { grepToolDefinition, executeGrep, GREP_TOOL_NAME } from './grep.js';

export const TOOL_DEFINITIONS = [
    bashToolDefinition,
    editToolDefinition,
    readToolDefinition,
    grepToolDefinition
];

export class ToolExecutor {
    static async execute(cwd: string, toolCall: { name: string; arguments: any }): Promise<string> {
        const { name, arguments: args } = toolCall;

        switch (name) {
            case BASH_TOOL_NAME:
                return executeBash(cwd, args.command, args.timeout);
            case EDIT_TOOL_NAME:
                return executeEdit(cwd, args.path, args.edits);
            case READ_TOOL_NAME:
                return executeRead(cwd, args.path, args.offset, args.limit);
            case GREP_TOOL_NAME:
                return executeGrep(
                    cwd,
                    args.pattern,
                    args.path,
                    args.glob,
                    args.ignoreCase,
                    args.literal,
                    args.context,
                    args.limit
                );
            default:
                return JSON.stringify({ error: `Unsupported tool: ${name}` });
        }
    }
}
