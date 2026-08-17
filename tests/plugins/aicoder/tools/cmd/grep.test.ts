import { describe, it, expect } from 'vitest';
import { executeGrep, grepToolDefinition, GREP_TOOL_NAME } from '../../../../../plugins/aicoder/tools/cmd/grep.js';

describe('grep tool', () => {
    it('should be defined', () => {
        expect(executeGrep).toBeDefined();
        expect(grepToolDefinition.function.name).toBe(GREP_TOOL_NAME);
    });
});
