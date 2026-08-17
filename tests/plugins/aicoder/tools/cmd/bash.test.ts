import { describe, it, expect } from 'vitest';
import { executeBash, bashToolDefinition, BASH_TOOL_NAME } from '../../../../../plugins/aicoder/tools/cmd/bash.js';

describe('bash tool', () => {
    it('should be defined', () => {
        expect(executeBash).toBeDefined();
        expect(bashToolDefinition.function.name).toBe(BASH_TOOL_NAME);
    });
});
