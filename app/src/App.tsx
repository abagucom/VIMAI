import { useEffect, useMemo, useRef, useState } from 'react'
import { Terminal } from '@xterm/xterm'
import { FitAddon } from '@xterm/addon-fit'
import {
    LayoutNode,
    SplitNode,
    collectVisiblePanes,
    setPaneHidden,
    splitPane,
    updateSplitRatio
} from './lib/layout'
import '@xterm/xterm/css/xterm.css'

type TerminalMeta = {
    id: string
    label: string
    cwd?: string
    defaultCommand?: string
    lastCommand: string
    showCommand: boolean
}

type PaneModel = {
    id: string
    title: string
    role: 'explorer' | 'editor' | 'console'
    tabIds: string[]
    activeTabId: string
    commandInput: string
}

type ExplorerEntry = {
    name: string
    path: string
    isDirectory: boolean
}

type PersistedState = {
    layout: LayoutNode
    panes: Record<string, PaneModel>
    terminals: Record<string, TerminalMeta>
    selectedDirectory: string
}

const STORAGE_KEY = 'vimai.layout.v1'
const DEFAULT_TREE_COMMAND = 'while true; do clear; tree; sleep 1; done'
const DEFAULT_VIM_COMMAND = 'nvim || vim'

function randomId(prefix: string) {
    return `${prefix}-${Math.random().toString(36).slice(2, 10)}`
}

function loadInitialState(): PersistedState {
    const saved = localStorage.getItem(STORAGE_KEY)
    if (saved) {
        try {
            return JSON.parse(saved) as PersistedState
        } catch {
            localStorage.removeItem(STORAGE_KEY)
        }
    }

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
        selectedDirectory: ''
    }
}

function collectHiddenPanes(node: LayoutNode, hidden: string[] = []): string[] {
    if (node.type === 'pane') {
        if (node.hidden) {
            hidden.push(node.paneId)
        }
        return hidden
    }

    collectHiddenPanes(node.first, hidden)
    collectHiddenPanes(node.second, hidden)
    return hidden
}

function isNodeVisible(node: LayoutNode): boolean {
    if (node.type === 'pane') {
        return !node.hidden
    }
    return isNodeVisible(node.first) || isNodeVisible(node.second)
}

function App() {
    const initial = useMemo(() => loadInitialState(), [])
    const [layout, setLayout] = useState<LayoutNode>(initial.layout)
    const [panes, setPanes] = useState<Record<string, PaneModel>>(initial.panes)
    const [terminals, setTerminals] = useState<Record<string, TerminalMeta>>(initial.terminals)
    const [selectedDirectory, setSelectedDirectory] = useState<string>(initial.selectedDirectory)
    const [targetDirectory, setTargetDirectory] = useState<string>(initial.selectedDirectory)
    const [entries, setEntries] = useState<ExplorerEntry[]>([])
    const [status, setStatus] = useState('Ready')
    const [menu, setMenu] = useState<{ x: number; y: number; paneId: string } | null>(null)

    useEffect(() => {
        localStorage.setItem(
            STORAGE_KEY,
            JSON.stringify({
                layout,
                panes,
                terminals,
                selectedDirectory
            } satisfies PersistedState)
        )
    }, [layout, panes, terminals, selectedDirectory])

    useEffect(() => {
        if (!selectedDirectory) {
            setEntries([])
            return
        }

        window.vimai
            .listDir({ root: selectedDirectory })
            .then((value) => {
                setEntries(value)
            })
            .catch((error) => {
                setStatus(`Failed to list directory: ${String(error)}`)
            })
    }, [selectedDirectory])

    useEffect(() => {
        const onClose = () => setMenu(null)
        window.addEventListener('click', onClose)
        return () => window.removeEventListener('click', onClose)
    }, [])

    const hiddenPaneIds = useMemo(() => collectHiddenPanes(layout), [layout])

    async function pickDirectory() {
        const result = await window.vimai.pickDirectory()
        if (result.canceled || !result.path) {
            return
        }

        setSelectedDirectory(result.path)
        setTargetDirectory(result.path)

        const leftPane = panes['pane-left']
        if (!leftPane) {
            return
        }

        const tab = terminals[leftPane.activeTabId]
        if (tab) {
            setTerminals((prev) => ({
                ...prev,
                [tab.id]: {
                    ...tab,
                    cwd: result.path,
                    lastCommand: DEFAULT_TREE_COMMAND
                }
            }))
            await window.vimai.interruptTerminal({ id: tab.id })
            await window.vimai.writeTerminal({ id: tab.id, data: `cd \"${result.path}\"\r` })
            await window.vimai.writeTerminal({ id: tab.id, data: `${DEFAULT_TREE_COMMAND}\r` })
            setStatus(`Directory set to ${result.path}`)
        }
    }

    async function createNode(kind: 'file' | 'folder') {
        const name = window.prompt(`Enter ${kind} name`)
        if (!name || name.trim().length === 0) {
            return
        }

        const parentDir = targetDirectory || selectedDirectory
        if (!parentDir) {
            setStatus('Pick a directory first')
            return
        }

        try {
            if (kind === 'file') {
                await window.vimai.createFile({ parentDir, name: name.trim() })
            } else {
                await window.vimai.createFolder({ parentDir, name: name.trim() })
            }

            const latest = await window.vimai.listDir({ root: selectedDirectory || parentDir })
            setEntries(latest)
            setStatus(`Created ${kind}: ${name.trim()} in ${parentDir}`)
        } catch (error) {
            setStatus(`Failed to create ${kind}: ${String(error)}`)
        }
    }

    function runPaneCommand(paneId: string) {
        const pane = panes[paneId]
        if (!pane) {
            return
        }

        const command = pane.commandInput
        const tabId = pane.activeTabId
        if (!tabId) {
            return
        }

        window.vimai.writeTerminal({ id: tabId, data: `${command}\r` })
        setTerminals((prev) => ({
            ...prev,
            [tabId]: {
                ...prev[tabId],
                lastCommand: command
            }
        }))
        setStatus(`Ran command in ${pane.title}`)
    }

    function splitCurrentPane(paneId: string, direction: 'vertical' | 'horizontal') {
        const sourcePane = panes[paneId]
        if (!sourcePane) {
            return
        }

        const activeTab = terminals[sourcePane.activeTabId]
        if (!activeTab) {
            return
        }

        const newTabId = randomId('tab')
        const newPaneId = randomId('pane')

        setTerminals((prev) => ({
            ...prev,
            [newTabId]: {
                ...activeTab,
                id: newTabId,
                label: `${activeTab.label}-copy`,
                showCommand: true
            }
        }))

        setPanes((prev) => ({
            ...prev,
            [newPaneId]: {
                id: newPaneId,
                title: `${sourcePane.title} Copy`,
                role: sourcePane.role,
                tabIds: [newTabId],
                activeTabId: newTabId,
                commandInput: activeTab.lastCommand || activeTab.defaultCommand || ''
            }
        }))

        setLayout((prev) => splitPane(prev, paneId, direction, newPaneId))
        setStatus(`Split ${sourcePane.title}`)
    }

    function addTab(paneId: string) {
        const pane = panes[paneId]
        if (!pane) {
            return
        }

        const newTabId = randomId('tab')
        setTerminals((prev) => ({
            ...prev,
            [newTabId]: {
                id: newTabId,
                label: `shell-${pane.tabIds.length + 1}`,
                cwd: selectedDirectory,
                lastCommand: '',
                defaultCommand: '',
                showCommand: true
            }
        }))

        setPanes((prev) => ({
            ...prev,
            [paneId]: {
                ...pane,
                tabIds: [...pane.tabIds, newTabId],
                activeTabId: newTabId,
                commandInput: ''
            }
        }))

        setStatus(`Added tab in ${pane.title}`)
    }

    const visiblePaneCount = collectVisiblePanes(layout).length

    return (
        <div className="app-shell">
            <div className="workspace">
                <LayoutRenderer
                    node={layout}
                    path={[]}
                    panes={panes}
                    terminals={terminals}
                    selectedDirectory={selectedDirectory}
                    targetDirectory={targetDirectory}
                    entries={entries}
                    onTargetDirectoryChange={setTargetDirectory}
                    onPickDirectory={pickDirectory}
                    onCreateFile={() => createNode('file')}
                    onCreateFolder={() => createNode('folder')}
                    onRatioChange={(path, ratio) => setLayout((prev) => updateSplitRatio(prev, path, ratio))}
                    onContextMenu={(paneId, x, y) => setMenu({ paneId, x, y })}
                    onPaneCommandInputChange={(paneId, value) =>
                        setPanes((prev) => ({ ...prev, [paneId]: { ...prev[paneId], commandInput: value } }))
                    }
                    onRunCommand={runPaneCommand}
                    onStopCommand={(paneId) => {
                        const pane = panes[paneId]
                        if (!pane) return
                        window.vimai.interruptTerminal({ id: pane.activeTabId })
                        setStatus(`Sent stop signal in ${pane.title}`)
                    }}
                    onToggleCommand={(paneId) => {
                        const pane = panes[paneId]
                        if (!pane) return
                        const tabId = pane.activeTabId
                        setTerminals((prev) => ({
                            ...prev,
                            [tabId]: {
                                ...prev[tabId],
                                showCommand: !prev[tabId].showCommand
                            }
                        }))
                    }}
                    onAddTab={addTab}
                    onActivateTab={(paneId, tabId) =>
                        setPanes((prev) => ({ ...prev, [paneId]: { ...prev[paneId], activeTabId: tabId } }))
                    }
                />
            </div>

            {menu && (
                <div className="context-menu" style={{ left: menu.x, top: menu.y }} onClick={(e) => e.stopPropagation()}>
                    <button onClick={() => splitCurrentPane(menu.paneId, 'vertical')}>Split vertical</button>
                    <button onClick={() => splitCurrentPane(menu.paneId, 'horizontal')}>Split horizontal</button>
                    <button
                        onClick={() => {
                            setLayout((prev) => setPaneHidden(prev, menu.paneId, true))
                            setStatus(`Pane hidden: ${panes[menu.paneId]?.title ?? menu.paneId}`)
                            setMenu(null)
                        }}
                    >
                        Hide pane
                    </button>
                </div>
            )}

            <div className="statusbar">
                <span>{status}</span>
                <span>Visible panes: {visiblePaneCount}</span>
                {hiddenPaneIds.length > 0 && (
                    <div className="hidden-list">
                        {hiddenPaneIds.map((paneId) => (
                            <button key={paneId} onClick={() => setLayout((prev) => setPaneHidden(prev, paneId, false))}>
                                Show {panes[paneId]?.title ?? paneId}
                            </button>
                        ))}
                    </div>
                )}
            </div>
        </div>
    )
}

type LayoutRendererProps = {
    node: LayoutNode
    path: number[]
    panes: Record<string, PaneModel>
    terminals: Record<string, TerminalMeta>
    selectedDirectory: string
    targetDirectory: string
    entries: ExplorerEntry[]
    onTargetDirectoryChange: (value: string) => void
    onPickDirectory: () => void
    onCreateFile: () => void
    onCreateFolder: () => void
    onRatioChange: (path: number[], ratio: number) => void
    onContextMenu: (paneId: string, x: number, y: number) => void
    onPaneCommandInputChange: (paneId: string, value: string) => void
    onRunCommand: (paneId: string) => void
    onStopCommand: (paneId: string) => void
    onToggleCommand: (paneId: string) => void
    onAddTab: (paneId: string) => void
    onActivateTab: (paneId: string, tabId: string) => void
}

function LayoutRenderer(props: LayoutRendererProps) {
    if (props.node.type === 'pane') {
        const pane = props.panes[props.node.paneId]
        if (!pane) {
            return null
        }

        return (
            <div className="pane" style={{ display: props.node.hidden ? 'none' : 'flex' }}>
                <PaneView
                    pane={pane}
                    terminalMap={props.terminals}
                    selectedDirectory={props.selectedDirectory}
                    targetDirectory={props.targetDirectory}
                    entries={props.entries}
                    onTargetDirectoryChange={props.onTargetDirectoryChange}
                    onPickDirectory={props.onPickDirectory}
                    onCreateFile={props.onCreateFile}
                    onCreateFolder={props.onCreateFolder}
                    onContextMenu={props.onContextMenu}
                    onPaneCommandInputChange={props.onPaneCommandInputChange}
                    onRunCommand={props.onRunCommand}
                    onStopCommand={props.onStopCommand}
                    onToggleCommand={props.onToggleCommand}
                    onAddTab={props.onAddTab}
                    onActivateTab={props.onActivateTab}
                />
            </div>
        )
    }

    const { node, ...splitProps } = props
    return <SplitView split={node} {...splitProps} />
}

type SplitViewProps = Omit<LayoutRendererProps, 'node'> & {
    split: SplitNode
}

function SplitView({ split, path, onRatioChange, ...rest }: SplitViewProps) {
    const containerRef = useRef<HTMLDivElement | null>(null)
    const [dragging, setDragging] = useState(false)

    useEffect(() => {
        if (!dragging) {
            return
        }

        const onMove = (event: MouseEvent) => {
            const rect = containerRef.current?.getBoundingClientRect()
            if (!rect) {
                return
            }

            let ratio = split.ratio
            if (split.direction === 'vertical') {
                ratio = (event.clientX - rect.left) / rect.width
            } else {
                ratio = (event.clientY - rect.top) / rect.height
            }

            onRatioChange(path, Math.min(0.9, Math.max(0.1, ratio)))
        }

        const onUp = () => setDragging(false)
        window.addEventListener('mousemove', onMove)
        window.addEventListener('mouseup', onUp)
        return () => {
            window.removeEventListener('mousemove', onMove)
            window.removeEventListener('mouseup', onUp)
        }
    }, [dragging, onRatioChange, path, split.direction, split.ratio])

    const firstVisible = isNodeVisible(split.first)
    const secondVisible = isNodeVisible(split.second)

    return (
        <div className={`split ${split.direction}`} ref={containerRef}>
            <div
                className="split-child"
                style={{
                    flex: firstVisible && secondVisible ? split.ratio : firstVisible ? 1 : 0,
                    display: firstVisible ? 'flex' : 'none'
                }}
            >
                <LayoutRenderer
                    {...rest}
                    node={split.first}
                    path={[...path, 0]}
                    onRatioChange={onRatioChange}
                />
            </div>

            {firstVisible && secondVisible && (
                <div className={`splitter ${split.direction}`} onMouseDown={() => setDragging(true)} />
            )}

            <div
                className="split-child"
                style={{
                    flex: firstVisible && secondVisible ? 1 - split.ratio : secondVisible ? 1 : 0,
                    display: secondVisible ? 'flex' : 'none'
                }}
            >
                <LayoutRenderer
                    {...rest}
                    node={split.second}
                    path={[...path, 1]}
                    onRatioChange={onRatioChange}
                />
            </div>
        </div>
    )
}

type PaneViewProps = {
    pane: PaneModel
    terminalMap: Record<string, TerminalMeta>
    selectedDirectory: string
    targetDirectory: string
    entries: ExplorerEntry[]
    onTargetDirectoryChange: (value: string) => void
    onPickDirectory: () => void
    onCreateFile: () => void
    onCreateFolder: () => void
    onContextMenu: (paneId: string, x: number, y: number) => void
    onPaneCommandInputChange: (paneId: string, value: string) => void
    onRunCommand: (paneId: string) => void
    onStopCommand: (paneId: string) => void
    onToggleCommand: (paneId: string) => void
    onAddTab: (paneId: string) => void
    onActivateTab: (paneId: string, tabId: string) => void
}

function PaneView({
    pane,
    terminalMap,
    selectedDirectory,
    targetDirectory,
    entries,
    onTargetDirectoryChange,
    onPickDirectory,
    onCreateFile,
    onCreateFolder,
    onContextMenu,
    onPaneCommandInputChange,
    onRunCommand,
    onStopCommand,
    onToggleCommand,
    onAddTab,
    onActivateTab
}: PaneViewProps) {
    const active = terminalMap[pane.activeTabId]

    return (
        <div className="pane-frame">
            <div className="pane-header" onContextMenu={(event) => onContextMenu(pane.id, event.clientX, event.clientY)}>
                <div className="pane-title">{pane.title}</div>
                <div className="tabs">
                    {pane.tabIds.map((tabId) => (
                        <button
                            key={tabId}
                            className={tabId === pane.activeTabId ? 'tab active' : 'tab'}
                            onClick={() => onActivateTab(pane.id, tabId)}
                        >
                            {terminalMap[tabId]?.label ?? tabId}
                        </button>
                    ))}
                    <button className="tab" onClick={() => onAddTab(pane.id)}>
                        +
                    </button>
                </div>
            </div>

            {pane.role === 'explorer' && (
                <div className="explorer-tools">
                    <button onClick={onPickDirectory}>Choose directory</button>
                    <button onClick={onCreateFolder}>New folder</button>
                    <button onClick={onCreateFile}>New file</button>
                    <input
                        value={targetDirectory}
                        onChange={(event) => onTargetDirectoryChange(event.target.value)}
                        placeholder={selectedDirectory || 'Target directory'}
                    />
                    <div className="entry-list">
                        {entries.map((entry) => (
                            <div key={entry.path} className="entry-item">
                                {entry.isDirectory ? '📁' : '📄'} {entry.name}
                            </div>
                        ))}
                    </div>
                </div>
            )}

            <div className="command-bar">
                <input
                    value={pane.commandInput}
                    onChange={(event) => onPaneCommandInputChange(pane.id, event.target.value)}
                    placeholder="Enter command"
                />
                <button onClick={() => onRunCommand(pane.id)}>Run</button>
                <button onClick={() => onStopCommand(pane.id)}>Stop</button>
                <button onClick={() => onToggleCommand(pane.id)}>{active?.showCommand ? 'Hide cmd' : 'Show cmd'}</button>
            </div>

            {active?.showCommand && <div className="running-command">Running/last command: {active.lastCommand || '(none)'}</div>}

            <div className="terminal-stack">
                {pane.tabIds.map((tabId) => {
                    const terminal = terminalMap[tabId]
                    if (!terminal) {
                        return null
                    }

                    return (
                        <TerminalTab
                            key={tabId}
                            tab={terminal}
                            visible={tabId === pane.activeTabId}
                            cwd={terminal.cwd || selectedDirectory || undefined}
                        />
                    )
                })}
            </div>
        </div>
    )
}

type TerminalTabProps = {
    tab: TerminalMeta
    visible: boolean
    cwd?: string
}

function TerminalTab({ tab, visible, cwd }: TerminalTabProps) {
    const containerRef = useRef<HTMLDivElement | null>(null)
    const terminalRef = useRef<Terminal | null>(null)
    const fitRef = useRef<FitAddon | null>(null)

    useEffect(() => {
        if (!containerRef.current || terminalRef.current) {
            return
        }

        const term = new Terminal({
            cursorBlink: true,
            theme: {
                background: '#11151b'
            },
            fontSize: 13
        })

        const fit = new FitAddon()
        term.loadAddon(fit)
        term.open(containerRef.current)
        fit.fit()

        terminalRef.current = term
        fitRef.current = fit

        window.vimai.createTerminal({ id: tab.id, cwd, command: tab.defaultCommand })

        const offData = window.vimai.onTerminalData((event) => {
            if (event.id === tab.id) {
                term.write(event.data)
            }
        })

        const offExit = window.vimai.onTerminalExit((event) => {
            if (event.id === tab.id) {
                term.writeln(`\r\n[process exited with code ${event.exitCode}]`)
            }
        })

        term.onData((data) => {
            window.vimai.writeTerminal({ id: tab.id, data })
        })

        const observer = new ResizeObserver(() => {
            fit.fit()
            window.vimai.resizeTerminal({ id: tab.id, cols: term.cols, rows: term.rows })
        })
        observer.observe(containerRef.current)

        return () => {
            observer.disconnect()
            offData()
            offExit()
            term.dispose()
            terminalRef.current = null
            fitRef.current = null
        }
    }, [cwd, tab.defaultCommand, tab.id])

    useEffect(() => {
        if (visible) {
            fitRef.current?.fit()
            if (terminalRef.current) {
                window.vimai.resizeTerminal({
                    id: tab.id,
                    cols: terminalRef.current.cols,
                    rows: terminalRef.current.rows
                })
            }
        }
    }, [tab.id, visible])

    return <div className="terminal-surface" ref={containerRef} style={{ display: visible ? 'block' : 'none' }} />
}

export default App
