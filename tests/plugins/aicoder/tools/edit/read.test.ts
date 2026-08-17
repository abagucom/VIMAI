import { describe, it, expect } from 'vitest';
import { executeRead, readToolDefinition, READ_TOOL_NAME } from '../../../../../plugins/aicoder/tools/edit/read.js';

describe('read tool', () => {
    it('should be defined', () => {
        expect(executeRead).toBeDefined();
        expect(readToolDefinition.function.name).toBe(READ_TOOL_NAME);
    });
});
