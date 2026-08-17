import { mkdir, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { describe, it, expect } from 'vitest';
import { ToolExecutor, TOOL_DEFINITIONS } from '../../../../../plugins/aicoder/tools/index.js';

describe('tools index', () => {
    it('should be defined', () => {
        expect(ToolExecutor).toBeDefined();
        expect(TOOL_DEFINITIONS.length).toBeGreaterThan(0);
    });

    it('serializes structured core tool results for legacy callers', async () => {
        const tempDir = join(process.cwd(), 'temp', 'legacy-tool-adapter');
        const filePath = join(tempDir, 'adapter.txt');
        await mkdir(tempDir, { recursive: true });
        await writeFile(filePath, 'before\n', 'utf-8');

        const resultText = await ToolExecutor.execute(process.cwd(), {
            name: 'edit',
            arguments: {
                path: filePath,
                edits: [{ oldText: 'before', newText: 'after' }],
            },
        });
        const result = JSON.parse(resultText) as {
            content: string;
            details?: { diff?: string; patch?: string; firstChangedLine?: number };
        };

        expect(result.content).toContain('Successfully replaced 1 block(s)');
        expect(result.details?.diff).toContain('before');
        expect(result.details?.patch).toContain('@@');
        expect(result.details?.firstChangedLine).toBe(1);
    });
});
