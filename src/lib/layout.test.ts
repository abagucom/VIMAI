import { describe, expect, it } from 'vitest'
import { closePane, collectVisiblePanes, LayoutNode, setPaneHidden, splitPane, updateSplitRatio, cloneLayout } from './layout'

describe('layout utilities', () => {
    it('splits the target pane and keeps both panes visible', () => {
        const layout: LayoutNode = { type: 'pane', paneId: 'pane-left', hidden: false }

        const result = splitPane(layout, 'pane-left', 'vertical', 'pane-right')

        expect(result.type).toBe('split')
        if (result.type !== 'split') {
            return
        }

        expect(result.direction).toBe('vertical')
        expect(result.first).toEqual({ type: 'pane', paneId: 'pane-left', hidden: false })
        expect(result.second).toEqual({ type: 'pane', paneId: 'pane-right', hidden: false })
    })

    it('hides and restores pane visibility correctly', () => {
        const layout: LayoutNode = {
            type: 'split',
            direction: 'horizontal',
            ratio: 0.5,
            first: { type: 'pane', paneId: 'pane-a', hidden: false },
            second: { type: 'pane', paneId: 'pane-b', hidden: false }
        }

        const hidden = setPaneHidden(layout, 'pane-b', true)
        expect(collectVisiblePanes(hidden)).toEqual(['pane-a'])

        const restored = setPaneHidden(hidden, 'pane-b', false)
        expect(collectVisiblePanes(restored)).toEqual(['pane-a', 'pane-b'])
    })

    it('updates split ratio at target path only', () => {
        const layout: LayoutNode = {
            type: 'split',
            direction: 'vertical',
            ratio: 0.4,
            first: {
                type: 'split',
                direction: 'horizontal',
                ratio: 0.5,
                first: { type: 'pane', paneId: 'pane-1', hidden: false },
                second: { type: 'pane', paneId: 'pane-2', hidden: false }
            },
            second: { type: 'pane', paneId: 'pane-3', hidden: false }
        }

        const updated = updateSplitRatio(layout, [0], 0.75)

        expect(updated.type).toBe('split')
        if (updated.type !== 'split' || updated.first.type !== 'split') {
            return
        }

        expect(updated.ratio).toBe(0.4)
        expect(updated.first.ratio).toBe(0.75)
    })

    it('closes target pane and collapses split tree', () => {
        const layout: LayoutNode = {
            type: 'split',
            direction: 'vertical',
            ratio: 0.4,
            first: { type: 'pane', paneId: 'pane-left', hidden: false },
            second: {
                type: 'split',
                direction: 'horizontal',
                ratio: 0.5,
                first: { type: 'pane', paneId: 'pane-top', hidden: false },
                second: { type: 'pane', paneId: 'pane-bottom', hidden: false }
            }
        }

        const result = closePane(layout, 'pane-left')

        expect(result).not.toBeNull()
        if (!result || result.type !== 'split') {
            return
        }

        expect(result.direction).toBe('horizontal')
        expect(collectVisiblePanes(result)).toEqual(['pane-top', 'pane-bottom'])
    })

    it('returns null when closing the only pane', () => {
        const layout: LayoutNode = { type: 'pane', paneId: 'pane-only', hidden: false }

        expect(closePane(layout, 'pane-only')).toBeNull()
    })

    it('clones a layout tree deeply', () => {
        const layout: LayoutNode = {
            type: 'split',
            direction: 'vertical',
            ratio: 0.5,
            first: { type: 'pane', paneId: 'pane-1', hidden: false },
            second: {
                type: 'split',
                direction: 'horizontal',
                ratio: 0.5,
                first: { type: 'pane', paneId: 'pane-2', hidden: true },
                second: { type: 'pane', paneId: 'pane-3', hidden: false }
            }
        }

        const cloned = cloneLayout(layout)
        expect(cloned).toEqual(layout)
        expect(cloned).not.toBe(layout)

        if (cloned.type === 'split' && layout.type === 'split') {
            expect(cloned.first).not.toBe(layout.first)
            expect(cloned.second).not.toBe(layout.second)

            if (cloned.second.type === 'split' && layout.second.type === 'split') {
                expect(cloned.second.first).not.toBe(layout.second.first)
                expect(cloned.second.second).not.toBe(layout.second.second)
            }
        }
    })
})
