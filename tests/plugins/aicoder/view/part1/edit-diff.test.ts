import { describe, it, expect } from 'vitest';
import {
    detectLineEnding,
    normalizeToLF,
    restoreLineEndings,
    normalizeForFuzzyMatch,
    fuzzyFindText,
    applyEditsToNormalizedContent,
    stripBom
} from '../../../../../plugins/aicoder/diff/edit-diff.js';

describe('edit-diff', () => {
    it('detectLineEnding should detect LF and CRLF', () => {
        expect(detectLineEnding("hello\nworld")).toBe("\n");
        expect(detectLineEnding("hello\r\nworld")).toBe("\r\n");
    });

    it('normalizeToLF should replace CRLF with LF', () => {
        expect(normalizeToLF("hello\r\nworld")).toBe("hello\nworld");
    });

    it('restoreLineEndings should restore line endings', () => {
        expect(restoreLineEndings("hello\nworld", "\r\n")).toBe("hello\r\nworld");
    });

    it('normalizeForFuzzyMatch should normalize text', () => {
        expect(normalizeForFuzzyMatch("hello \n world ")).toBe("hello\n world");
    });

    it('fuzzyFindText should find text exactly or fuzzily', () => {
        const result = fuzzyFindText("hello world", "world");
        expect(result.found).toBe(true);
        expect(result.index).toBe(6);
    });

    it('stripBom should strip BOM', () => {
        const result = stripBom("\uFEFFhello");
        expect(result.text).toBe("hello");
        expect(result.bom).toBe("\uFEFF");
    });

    it('applyEditsToNormalizedContent should apply edits', () => {
        const result = applyEditsToNormalizedContent("hello world", [{ oldText: "world", newText: "VIMAI" }], "test.txt");
        expect(result.newContent).toBe("hello VIMAI");
    });
});
