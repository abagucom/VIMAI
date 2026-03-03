/// <reference types="vite/client" />

type FsEntry = {
    name: string
    path: string
    isDirectory: boolean
}

declare global {
    interface Window {
        vimai: {
            createTerminal: (payload: { id: string; cwd?: string; command?: string }) => Promise<{ ok: boolean }>
            writeTerminal: (payload: { id: string; data: string }) => Promise<{ ok: boolean }>
            resizeTerminal: (payload: { id: string; cols: number; rows: number }) => Promise<{ ok: boolean }>
            killTerminal: (payload: { id: string }) => Promise<{ ok: boolean }>
            interruptTerminal: (payload: { id: string }) => Promise<{ ok: boolean }>
            onTerminalData: (handler: (event: { id: string; data: string }) => void) => () => void
            onTerminalExit: (handler: (event: { id: string; exitCode: number }) => void) => () => void
            onResetLayout: (handler: () => void) => () => void
            pickDirectory: () => Promise<{ canceled: boolean; path?: string }>
            createFile: (payload: { parentDir: string; name: string }) => Promise<{ ok: boolean; path: string }>
            createFolder: (payload: { parentDir: string; name: string }) => Promise<{ ok: boolean; path: string }>
            listDir: (payload: { root: string }) => Promise<FsEntry[]>
        }
    }
}

export { }
