import { describe, expect, it, vi, afterEach } from 'vitest'
import { DEFAULT_NEOVIM_COMMAND, buildDefaultState, hasMultipleShellsInWindow, randomId, loadInitialState, STORAGE_KEY } from './state'

describe('state defaults', () => {
    it('builds the default layout with three visible panes', () => {
        const state = buildDefaultState()

        expect(state.layout.type).toBe('split')
        expect(Object.keys(state.panes)).toEqual(['pane-left', 'pane-nvim', 'pane-bottom'])
        expect(state.selectedDirectory).toBe('')
    })

    it('preserves selected directory when building defaults', () => {
        const selectedDirectory = '/workspace/project'
        const state = buildDefaultState(selectedDirectory)

        expect(state.selectedDirectory).toBe(selectedDirectory)
    })

    it('assigns expected default terminal commands', () => {
        const state = buildDefaultState()
        const [nvimTabId] = state.panes['pane-nvim'].tabIds
        const [bottomTabId] = state.panes['pane-bottom'].tabIds

        expect(state.terminals[nvimTabId].defaultCommand).toBe(DEFAULT_NEOVIM_COMMAND)
        expect(state.terminals[bottomTabId].defaultCommand).toBe('')
        expect(state.panes['pane-left'].tabIds).toEqual([])
    })

    it('detects when confirmation is required for multiple shells in a window', () => {
        expect(hasMultipleShellsInWindow(1)).toBe(false)
        expect(hasMultipleShellsInWindow(2)).toBe(true)
    })

    it('generates a random id with prefix', () => {
        const id = randomId('test')
        expect(id.startsWith('test-')).toBe(true)
        expect(id.length).toBeGreaterThan(5)
    })

    describe('loadInitialState', () => {
        let store: Record<string, string> = {}
        const mockLocalStorage = {
            getItem: (key: string) => store[key] || null,
            setItem: (key: string, value: string) => {
                store[key] = value.toString()
            },
            clear: () => {
                store = {}
            }
        }

        vi.stubGlobal('localStorage', mockLocalStorage)

        afterEach(() => {
            mockLocalStorage.clear()
            vi.restoreAllMocks()
        })

        it('loads state from localStorage if available', () => {
            const mockState = buildDefaultState('/mock/dir')
            localStorage.setItem(STORAGE_KEY, JSON.stringify(mockState))

            const loaded = loadInitialState()
            expect(loaded).toEqual(mockState)
        })

        it('builds default state if localStorage is empty', () => {
            const loaded = loadInitialState()
            expect(loaded.selectedDirectory).toBe('')
            expect(loaded.layout.type).toBe('split')
        })
    })
})
