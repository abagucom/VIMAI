import { describe, it, expect } from 'vitest';
import { executeEdit, editToolDefinition, EDIT_TOOL_NAME } from '../../../../../plugins/aicoder/tools/edit/edit.js';

describe('edit tool', () => {
    it('should be defined', () => {
        expect(executeEdit).toBeDefined();
        expect(editToolDefinition.function.name).toBe(EDIT_TOOL_NAME);
    });
});
