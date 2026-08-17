import { describe, it, expect } from 'vitest';
import { LayoutManager, SplitDirection, LayoutNode, Rect, clampRatio } from '../../../../src/core/system/ui-infra/layout/layout.js';

describe('LayoutManager', () => {
    it('clampRatio bounds', () => {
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

    it('collectLeafIds includes all tabs across the layout tree', () => {
        const root: LayoutNode = {
            type: 'Split',
            direction: SplitDirection.Vertical,
            ratio: 0.5,
            first: {
                type: 'TabGroup',
                active: 0,
                panes: [1, 2],
            },
            second: {
                type: 'TabGroup',
                active: 0,
                panes: [3],
            },
        };

        const ids: number[] = [];
        LayoutManager.collectLeafIds(root, ids);
        expect(ids).toEqual([1, 2, 3]);
    });

    it('addTab and activateTab update the target group', () => {
        const root: LayoutNode = {
            type: 'TabGroup',
            active: 0,
            panes: [1],
        };

        const added = LayoutManager.addTab(root, 1, 3);
        expect(added).not.toBeNull();
        expect(added?.type).toBe('TabGroup');
        if (added?.type === 'TabGroup') {
            expect(added.panes).toEqual([1, 3]);
            expect(added.active).toBe(1);
        }

        const activated = LayoutManager.activateTab(added!, 1);
        expect(activated?.type).toBe('TabGroup');
        if (activated?.type === 'TabGroup') {
            expect(activated.active).toBe(0);
        }
    });

    it('getTabGroup finds panes recursively', () => {
        const root: LayoutNode = {
            type: 'Split',
            direction: SplitDirection.Vertical,
            ratio: 0.5,
            first: {
                type: 'TabGroup',
                active: 0,
                panes: [1, 2],
            },
            second: {
                type: 'TabGroup',
                active: 0,
                panes: [3],
            },
        };

        expect(LayoutManager.getTabGroup(root, 1)).toEqual([1, 2]);
        expect(LayoutManager.getTabGroup(root, 3)).toEqual([3]);
        expect(LayoutManager.getTabGroup(root, 4)).toBeNull();
    });

    it('collectSplitBoundaries and setSplitRatioByIndex track split geometry', () => {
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

        const boundaries = LayoutManager.collectSplitBoundaries(root, { x: 0, y: 0, width: 100, height: 20 });
        expect(boundaries).toHaveLength(1);
        expect(boundaries[0].index).toBe(0);
        expect(boundaries[0].direction).toBe(SplitDirection.Vertical);

        const updated = LayoutManager.setSplitRatioByIndex(root, 0, 0.3);
        expect(updated?.type).toBe('Split');
        if (updated?.type === 'Split') {
            expect(updated.ratio).toBeCloseTo(0.3);
        }
    });

    it('resizeFocusedWidthInLayout adjusts vertical splits for both sides', () => {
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

        const grownFirst = LayoutManager.resizeFocusedWidthInLayout(root, 1, 0.05);
        expect(grownFirst?.type).toBe('Split');
        if (grownFirst?.type === 'Split') {
            expect(grownFirst.ratio).toBeGreaterThan(0.5);
        }

        const grownSecond = LayoutManager.resizeFocusedWidthInLayout(root, 2, 0.05);
        expect(grownSecond?.type).toBe('Split');
        if (grownSecond?.type === 'Split') {
            expect(grownSecond.ratio).toBeLessThan(0.5);
        }
    });

    it('resizeFocusedHeightInLayout adjusts horizontal splits for both sides', () => {
        const root: LayoutNode = {
            type: 'Split',
            direction: SplitDirection.Horizontal,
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

        const grownFirst = LayoutManager.resizeFocusedHeightInLayout(root, 1, 0.05);
        expect(grownFirst?.type).toBe('Split');
        if (grownFirst?.type === 'Split') {
            expect(grownFirst.ratio).toBeGreaterThan(0.5);
        }

        const grownSecond = LayoutManager.resizeFocusedHeightInLayout(root, 2, 0.05);
        expect(grownSecond?.type).toBe('Split');
        if (grownSecond?.type === 'Split') {
            expect(grownSecond.ratio).toBeLessThan(0.5);
        }
    });
});
