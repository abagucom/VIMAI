import { createEditToolDefinition } from '../../../src/core/tools/edit/edit.js';
import { executeLegacyTool, toLegacyToolDefinition } from './core-tool-adapter.js';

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
