import { bashToolDefinition, executeBash, BASH_TOOL_NAME } from './cmd/bash.js';
import { editToolDefinition, executeEdit, EDIT_TOOL_NAME, type LegacyEditOperation } from './edit/edit.js';
import { readToolDefinition, executeRead, READ_TOOL_NAME } from './edit/read.js';
import { grepToolDefinition, executeGrep, GREP_TOOL_NAME } from './cmd/grep.js';
import { writeToolDefinition, executeWrite, WRITE_TOOL_NAME } from './edit/write.js';
import { lsToolDefinition, executeLs, LS_TOOL_NAME } from './cmd/ls.js';
import { findToolDefinition, executeFind, FIND_TOOL_NAME } from './cmd/find.js';
import type { LegacyToolCallArguments, LegacyJsonValue } from './adapter/core-tool-adapter.js';

export const TOOL_DEFINITIONS = [
    bashToolDefinition,
    editToolDefinition,
    readToolDefinition,
    grepToolDefinition,
    writeToolDefinition,
    lsToolDefinition,
    findToolDefinition
];

function getString(value: LegacyJsonValue | undefined): string {
    return typeof value === 'string' ? value : '';
}

function getNumber(value: LegacyJsonValue | undefined): number | undefined {
    return typeof value === 'number' ? value : undefined;
}

function getBoolean(value: LegacyJsonValue | undefined): boolean | undefined {
    return typeof value === 'boolean' ? value : undefined;
}

function getEditOperations(value: LegacyJsonValue | undefined): LegacyEditOperation[] {
    if (!Array.isArray(value)) {
        return [];
    }

    return value.flatMap((entry) => {
        if (
            typeof entry === 'object' &&
            entry !== null &&
            !Array.isArray(entry) &&
            typeof entry.oldText === 'string' &&
            typeof entry.newText === 'string'
        ) {
            return [{ oldText: entry.oldText, newText: entry.newText }];
        }

        return [];
    });
}

export class ToolExecutor {
    static async execute(cwd: string, toolCall: { name: string; arguments: LegacyToolCallArguments }): Promise<string> {
        const { name, arguments: args } = toolCall;

        switch (name) {
            case BASH_TOOL_NAME:
                return executeBash(cwd, getString(args.command), getNumber(args.timeout));
            case EDIT_TOOL_NAME:
                return executeEdit(cwd, getString(args.path), getEditOperations(args.edits));
            case READ_TOOL_NAME:
                return executeRead(cwd, getString(args.path), getNumber(args.offset), getNumber(args.limit));
            case GREP_TOOL_NAME:
                return executeGrep(
                    cwd,
                    getString(args.pattern),
                    typeof args.path === 'string' ? args.path : undefined,
                    typeof args.glob === 'string' ? args.glob : undefined,
                    getBoolean(args.ignoreCase),
                    getBoolean(args.literal),
                    getNumber(args.context),
                    getNumber(args.limit)
                );
            case WRITE_TOOL_NAME:
                return executeWrite(cwd, getString(args.path), getString(args.content));
            case LS_TOOL_NAME:
                return executeLs(cwd, typeof args.path === 'string' ? args.path : undefined, getNumber(args.limit));
            case FIND_TOOL_NAME:
                return executeFind(cwd, getString(args.pattern), typeof args.path === 'string' ? args.path : undefined, getNumber(args.limit));
            default:
                return JSON.stringify({ error: `Unsupported tool: ${name}` });
        }
    }
}
