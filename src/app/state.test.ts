import { describe, expect, it } from 'vitest'
import { DEFAULT_TREE_COMMAND, DEFAULT_VIM_COMMAND, buildDefaultState, hasMultipleShellsInWindow } from './state'

describe('state defaults', () => {
    it('builds the default layout with three visible panes', () => {
        const state = buildDefaultState()

        expect(state.layout.type).toBe('split')
        expect(Object.keys(state.panes)).toEqual(['pane-left', 'pane-vim', 'pane-bottom'])
        expect(state.selectedDirectory).toBe('')
    })

    it('preserves selected directory when building defaults', () => {
        const selectedDirectory = '/workspace/project'
        const state = buildDefaultState(selectedDirectory)

        expect(state.selectedDirectory).toBe(selectedDirectory)
    })

    it('assigns expected default terminal commands', () => {
        const state = buildDefaultState()
        const [leftTabId] = state.panes['pane-left'].tabIds
        const [vimTabId] = state.panes['pane-vim'].tabIds
        const [bottomTabId] = state.panes['pane-bottom'].tabIds

        expect(state.terminals[leftTabId].defaultCommand).toBe(DEFAULT_TREE_COMMAND)
        expect(state.terminals[vimTabId].defaultCommand).toBe(DEFAULT_VIM_COMMAND)
        expect(state.terminals[bottomTabId].defaultCommand).toBe('')
    })

    it('detects when confirmation is required for multiple shells in a window', () => {
        expect(hasMultipleShellsInWindow(1)).toBe(false)
        expect(hasMultipleShellsInWindow(2)).toBe(true)
    })
})
