import { describe, expect, it } from 'vitest';
import { CircularNavigation, wrapIndex } from '../../../src/utils/navigation.js';

describe('CircularNavigation', () => {
    it('wraps index correctly when moving next', () => {
        expect(CircularNavigation.next(0, 5)).toBe(1);
        expect(CircularNavigation.next(3, 5)).toBe(4);
        expect(CircularNavigation.next(4, 5)).toBe(0);
    });

    it('wraps index correctly when moving previous', () => {
        expect(CircularNavigation.previous(2, 5)).toBe(1);
        expect(CircularNavigation.previous(0, 5)).toBe(4);
    });

    it('handles custom step sizes and deltas', () => {
        expect(CircularNavigation.move(0, 2, 5)).toBe(2);
        expect(CircularNavigation.move(1, -3, 5)).toBe(3);
    });

    it('handles edge cases gracefully', () => {
        expect(wrapIndex(0, 1, 0)).toBe(0);
        expect(wrapIndex(-1, 1, 5)).toBe(1);
        expect(wrapIndex(0, 10, 5)).toBe(0);
    });
});
