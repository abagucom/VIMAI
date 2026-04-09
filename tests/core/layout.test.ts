import { describe, it, expect } from 'vitest';
import { LayoutManager, SplitDirection, LayoutNode, Rect } from '../../src/core/layout';

describe('LayoutManager', () => {
    it('clampRatio bounds', () => {
        const { clampRatio } = require('../../src/core/layout');
        expect(clampRatio(0.01)).toBe(0.1);
        expect(clampRatio(0.99)).toBe(0.85);
    });

    it('splitLeaf creates split node', () => {
        let root: LayoutNode = {
            type: 'TabGroup',
            active: 0,
            panes: [1],
        };
        const next = LayoutManager.splitLeaf(root, 1, 2, SplitDirection.Vertical);
        expect(next?.type).toBe('Split');
        if (next?.type === 'Split') {
            expect(next.first.type).toBe('TabGroup');
            expect(next.second.type).toBe('TabGroup');
        }
    });

    it('computeLayoutRects returns active leaves', () => {
        const root: LayoutNode = {
            type: 'Split',
            direction: SplitDirection.Vertical,
            ratio: 0.5,
            first: {
                type: 'TabGroup',
                active: 0,
                panes: [1],
            },
            second: {
                type: 'TabGroup',
                active: 0,
                panes: [2],
            },
        };
        const rects: Array<[number, Rect]> = [];
        LayoutManager.computeLayoutRects(root, { x: 0, y: 0, width: 100, height: 20 }, rects);
        expect(rects.length).toBe(2);
        expect(rects[0][0]).toBe(1);
        expect(rects[1][0]).toBe(2);
    });

    it('removeLeaf collapses parent split', () => {
        const root: LayoutNode = {
            type: 'Split',
            direction: SplitDirection.Vertical,
            ratio: 0.5,
            first: {
                type: 'TabGroup',
                active: 0,
                panes: [1],
            },
            second: {
                type: 'TabGroup',
                active: 0,
                panes: [2],
            },
        };
        const next = LayoutManager.removeLeaf(root, 2);
        expect(next).not.toBeNull();
        if (next && next !== 'empty') {
            expect(next.type).toBe('TabGroup');
            if (next.type === 'TabGroup') {
                expect(next.panes).toEqual([1]);
            }
        }
    });
});
