import { contextBridge, ipcRenderer } from 'electron'

type FsEntry = {
    name: string
    path: string
    isDirectory: boolean
}

const api = {
    createTerminal: (payload: { id: string; cwd?: string; command?: string }) =>
        ipcRenderer.invoke('terminal:create', payload),
    writeTerminal: (payload: { id: string; data: string }) => ipcRenderer.invoke('terminal:write', payload),
    resizeTerminal: (payload: { id: string; cols: number; rows: number }) =>
        ipcRenderer.invoke('terminal:resize', payload),
    killTerminal: (payload: { id: string }) => ipcRenderer.invoke('terminal:kill', payload),
    interruptTerminal: (payload: { id: string }) => ipcRenderer.invoke('terminal:interrupt', payload),
    onTerminalData: (handler: (event: { id: string; data: string }) => void) => {
        const listener = (_event: unknown, value: { id: string; data: string }) => handler(value)
        ipcRenderer.on('terminal:data', listener)
        return () => ipcRenderer.removeListener('terminal:data', listener)
    },
    onTerminalExit: (handler: (event: { id: string; exitCode: number }) => void) => {
        const listener = (_event: unknown, value: { id: string; exitCode: number }) => handler(value)
        ipcRenderer.on('terminal:exit', listener)
        return () => ipcRenderer.removeListener('terminal:exit', listener)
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
