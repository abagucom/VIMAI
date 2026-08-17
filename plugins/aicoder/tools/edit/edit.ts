import { createEditToolDefinition } from '../../../../src/core/plugins/tools/edit/part1/group1/edit.js';
import { executeLegacyTool, toLegacyToolDefinition } from '../adapter/core-tool-adapter.js';

export const EDIT_TOOL_NAME = 'edit';

export const editToolDefinition = toLegacyToolDefinition(createEditToolDefinition(process.cwd()));

export interface LegacyEditOperation {
    oldText: string;
    newText: string;
}

export async function executeEdit(cwd: string, targetPath: string, edits: LegacyEditOperation[]): Promise<string> {
    return executeLegacyTool(createEditToolDefinition(cwd), {
        path: targetPath,
        edits,
    });
}
