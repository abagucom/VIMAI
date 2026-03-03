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
export const DEFAULT_NEOVIM_COMMAND = 'nvim'
const MULTI_SHELL_WINDOW_THRESHOLD = 1

export function randomId(prefix: string) {
    return `${prefix}-${Math.random().toString(36).slice(2, 10)}`
}

export function hasMultipleShellsInWindow(shellCount: number): boolean {
    return shellCount > MULTI_SHELL_WINDOW_THRESHOLD
}

export function buildDefaultState(selectedDirectory = ''): PersistedState {
    const nvimTabId = randomId('tab')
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
                first: { type: 'pane', paneId: 'pane-nvim', hidden: false },
                second: { type: 'pane', paneId: 'pane-bottom', hidden: false }
            }
        },
        panes: {
            'pane-left': {
                id: 'pane-left',
                title: 'Sidebar',
                role: 'explorer',
                tabIds: [],
                activeTabId: '',
                commandInput: ''
            },
            'pane-nvim': {
                id: 'pane-nvim',
                title: 'Neovim',
                role: 'editor',
                tabIds: [nvimTabId],
                activeTabId: nvimTabId,
                commandInput: DEFAULT_NEOVIM_COMMAND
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
            [nvimTabId]: {
                id: nvimTabId,
                label: 'nvim',
                defaultCommand: DEFAULT_NEOVIM_COMMAND,
                lastCommand: DEFAULT_NEOVIM_COMMAND,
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
        return JSON.parse(saved) as PersistedState
    }

    return buildDefaultState()
}
