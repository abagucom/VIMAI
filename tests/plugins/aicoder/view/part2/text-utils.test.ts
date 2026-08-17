import { describe, it, expect } from 'vitest';
import { TextUtils } from '../../../../../plugins/aicoder/tools/view/text-utils.js';

describe('TextUtils', () => {
    it('wrapText splits words across lines', () => {
        expect(TextUtils.wrapText('hello world', 5)).toEqual(['hello', 'world']);
    });

    it('wrapText preserves trailing whitespace chunks when wrapping', () => {
        expect(TextUtils.wrapText('hello  world', 7)).toEqual(['hello  ', 'world']);
    });

    it('getWrappedCursor accounts for prefixes and wrapped lines', () => {
        expect(TextUtils.getWrappedCursor('hello world', 8, 8, '> ')).toEqual({ line: 1, col: 2 });
    });
});