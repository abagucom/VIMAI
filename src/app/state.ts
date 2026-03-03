import { LayoutNode } from '../lib/layout'

export type PaneRole = 'explorer' | 'editor' | 'console'

export type TerminalMeta = {
    id: string
    label: string
    cwd?: string
    defaultCommand?: string
    lastCommand: string
    showCommand: boolean
}

export type PaneModel = {
    id: string
    title: string
    role: PaneRole
    tabIds: string[]
    activeTabId: string
    commandInput: string
}

export type ExplorerEntry = {
    name: string
    path: string
    isDirectory: boolean
    isExpanded?: boolean
    children?: ExplorerEntry[]
}

export type PersistedState = {
    layout: LayoutNode
    panes: Record<string, PaneModel>
    terminals: Record<string, TerminalMeta>
    selectedDirectory: string
}

export const STORAGE_KEY = 'vimai.layout.v1'
export const DEFAULT_TREE_COMMAND = 'while true; do clear; tree; sleep 1; done'
export const DEFAULT_VIM_COMMAND = 'nvim || vim'
const MULTI_SHELL_WINDOW_THRESHOLD = 1

export function randomId(prefix: string) {
    return `${prefix}-${Math.random().toString(36).slice(2, 10)}`
}

export function hasMultipleShellsInWindow(shellCount: number): boolean {
    return shellCount > MULTI_SHELL_WINDOW_THRESHOLD
}

export function buildDefaultState(selectedDirectory = ''): PersistedState {
    const leftTabId = randomId('tab')
    const vimTabId = randomId('tab')
    const bottomTabId = randomId('tab')

    return {
        layout: {
            type: 'split',
            direction: 'vertical',
            ratio: 0.333,
            first: { type: 'pane', paneId: 'pane-left', hidden: false },
            second: {
                type: 'split',
                direction: 'horizontal',
                ratio: 0.666,
                first: { type: 'pane', paneId: 'pane-vim', hidden: false },
                second: { type: 'pane', paneId: 'pane-bottom', hidden: false }
            }
        },
        panes: {
            'pane-left': {
                id: 'pane-left',
                title: 'Sidebar',
                role: 'explorer',
                tabIds: [leftTabId],
                activeTabId: leftTabId,
                commandInput: DEFAULT_TREE_COMMAND
            },
            'pane-vim': {
                id: 'pane-vim',
                title: 'Vim',
                role: 'editor',
                tabIds: [vimTabId],
                activeTabId: vimTabId,
                commandInput: DEFAULT_VIM_COMMAND
            },
            'pane-bottom': {
                id: 'pane-bottom',
                title: 'Bottom Terminal',
                role: 'console',
                tabIds: [bottomTabId],
                activeTabId: bottomTabId,
                commandInput: ''
            }
        },
        terminals: {
            [leftTabId]: {
                id: leftTabId,
                label: 'tree',
                defaultCommand: DEFAULT_TREE_COMMAND,
                lastCommand: DEFAULT_TREE_COMMAND,
                showCommand: true
            },
            [vimTabId]: {
                id: vimTabId,
                label: 'vim',
                defaultCommand: DEFAULT_VIM_COMMAND,
                lastCommand: DEFAULT_VIM_COMMAND,
                showCommand: true
            },
            [bottomTabId]: {
                id: bottomTabId,
                label: 'shell',
                defaultCommand: '',
                lastCommand: '',
                showCommand: true
            }
        },
        selectedDirectory
    }
}

export function loadInitialState(): PersistedState {
    const saved = localStorage.getItem(STORAGE_KEY)
    if (saved) {
        try {
            return JSON.parse(saved) as PersistedState
        } catch {
            localStorage.removeItem(STORAGE_KEY)
        }
    }

    return buildDefaultState()
}
