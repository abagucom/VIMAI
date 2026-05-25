import { describe, it, expect, vi } from 'vitest';
import { OutputAccumulator } from '../../../plugins/aicoder/output-accumulator.js';
import * as fs from 'fs';

describe('OutputAccumulator', () => {
    it('appends and snapshots output', async () => {
        const acc = new OutputAccumulator({ maxLines: 5, maxBytes: 100 });
        acc.append(Buffer.from('hello\n'));
        acc.append(Buffer.from('world\n'));
        
        const snapshot = acc.snapshot();
        expect(snapshot.content).toBe('hello\nworld\n');
        expect(snapshot.truncation.truncated).toBe(false);
    });

    it('truncates tail if exceeding limits', () => {
        const acc = new OutputAccumulator({ maxLines: 2, maxBytes: 100 });
        acc.append(Buffer.from('1\n2\n3\n4\n'));
        
        const snapshot = acc.snapshot();
        expect(snapshot.content).toBe('3\n4');
        expect(snapshot.truncation.truncated).toBe(true);
        expect(snapshot.truncation.truncatedBy).toBe('lines');
    });

    it('finishes and closes cleanly', async () => {
        const acc = new OutputAccumulator();
        acc.append(Buffer.from('test'));
        acc.finish();
        const snapshot = acc.snapshot();
        expect(snapshot.content).toBe('test');
        await acc.closeTempFile();
    });
});
