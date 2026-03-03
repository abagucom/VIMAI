import { contextBridge, ipcRenderer } from 'electron'

type FsEntry = {
    name: string
    path: string
    isDirectory: boolean
}

type TerminalDataEvent = { id: string; data: string }
type TerminalExitEvent = { id: string; exitCode: number }

const terminalDataSubscribers = new Set<(event: TerminalDataEvent) => void>()
const terminalExitSubscribers = new Set<(event: TerminalExitEvent) => void>()
const resetLayoutSubscribers = new Set<() => void>()

ipcRenderer.on('terminal:data', (_event: unknown, value: TerminalDataEvent) => {
    terminalDataSubscribers.forEach((subscriber) => {
        subscriber(value)
    })
})

ipcRenderer.on('terminal:exit', (_event: unknown, value: TerminalExitEvent) => {
    terminalExitSubscribers.forEach((subscriber) => {
        subscriber(value)
    })
})

ipcRenderer.on('app:reset-layout', () => {
    resetLayoutSubscribers.forEach((subscriber) => {
        subscriber()
    })
})

const api = {
    createTerminal: (payload: { id: string; cwd?: string; command?: string }) =>
        ipcRenderer.invoke('terminal:create', payload),
    writeTerminal: (payload: { id: string; data: string }) => ipcRenderer.invoke('terminal:write', payload),
    resizeTerminal: (payload: { id: string; cols: number; rows: number }) =>
        ipcRenderer.invoke('terminal:resize', payload),
    killTerminal: (payload: { id: string }) => ipcRenderer.invoke('terminal:kill', payload),
    interruptTerminal: (payload: { id: string }) => ipcRenderer.invoke('terminal:interrupt', payload),
    onTerminalData: (handler: (event: TerminalDataEvent) => void) => {
        terminalDataSubscribers.add(handler)
        return () => {
            terminalDataSubscribers.delete(handler)
        }
    },
    onTerminalExit: (handler: (event: TerminalExitEvent) => void) => {
        terminalExitSubscribers.add(handler)
        return () => {
            terminalExitSubscribers.delete(handler)
        }
    },
    onResetLayout: (handler: () => void) => {
        resetLayoutSubscribers.add(handler)
        return () => {
            resetLayoutSubscribers.delete(handler)
        }
    },
    pickDirectory: () => ipcRenderer.invoke('dialog:pick-directory') as Promise<{ canceled: boolean; path?: string }>,
    createFile: (payload: { parentDir: string; name: string }) => ipcRenderer.invoke('fs:create-file', payload),
    createFolder: (payload: { parentDir: string; name: string }) => ipcRenderer.invoke('fs:create-folder', payload),
    listDir: (payload: { root: string }) => ipcRenderer.invoke('fs:list', payload) as Promise<FsEntry[]>
}

contextBridge.exposeInMainWorld('vimai', api)

declare global {
    interface Window {
        vimai: typeof api
    }
}
