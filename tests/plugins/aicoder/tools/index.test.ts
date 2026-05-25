import { describe, it, expect } from 'vitest';
import { ToolExecutor, TOOL_DEFINITIONS } from '../../../../plugins/aicoder/tools/index.js';

describe('tools index', () => {
    it('should be defined', () => {
        expect(ToolExecutor).toBeDefined();
        expect(TOOL_DEFINITIONS.length).toBeGreaterThan(0);
    });
});
