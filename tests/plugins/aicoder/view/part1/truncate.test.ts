import { describe, it, expect } from 'vitest';
import { truncateHead, truncateTail, truncateLine, formatSize } from '../../../../../plugins/aicoder/tools/view/truncate.js';

describe('truncate', () => {
    it('formatSize works', () => {
        expect(formatSize(500)).toBe('500B');
        expect(formatSize(2048)).toBe('2.0KB');
        expect(formatSize(2 * 1024 * 1024)).toBe('2.0MB');
    });

    it('truncateHead works without truncation', () => {
        const result = truncateHead('hello\nworld', { maxLines: 5, maxBytes: 100 });
        expect(result.truncated).toBe(false);
        expect(result.content).toBe('hello\nworld');
    });

    it('truncateHead truncates by lines', () => {
        const result = truncateHead('1\n2\n3\n4', { maxLines: 2, maxBytes: 100 });
        expect(result.truncated).toBe(true);
        expect(result.truncatedBy).toBe('lines');
        expect(result.content).toBe('1\n2');
    });

    it('truncateHead truncates by bytes', () => {
        const result = truncateHead('hello\nworld', { maxLines: 10, maxBytes: 7 });
        expect(result.truncated).toBe(true);
        expect(result.truncatedBy).toBe('bytes');
        expect(result.content).toBe('hello');
    });

    it('truncateTail works without truncation', () => {
        const result = truncateTail('hello\nworld', { maxLines: 5, maxBytes: 100 });
        expect(result.truncated).toBe(false);
        expect(result.content).toBe('hello\nworld');
    });

    it('truncateTail truncates by lines', () => {
        const result = truncateTail('1\n2\n3\n4', { maxLines: 2, maxBytes: 100 });
        expect(result.truncated).toBe(true);
        expect(result.truncatedBy).toBe('lines');
        expect(result.content).toBe('3\n4');
    });

    it('truncateTail truncates by bytes', () => {
        const result = truncateTail('hello\nworld', { maxLines: 10, maxBytes: 7 });
        expect(result.truncated).toBe(true);
        expect(result.truncatedBy).toBe('bytes');
        expect(result.content).toBe('world');
    });

    it('truncateLine works', () => {
        const result = truncateLine('hello world', 5);
        expect(result.wasTruncated).toBe(true);
        expect(result.text).toBe('hello... [truncated]');
    });
});
