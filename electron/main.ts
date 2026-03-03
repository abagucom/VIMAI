import { Menu, app, BrowserWindow, dialog, ipcMain } from 'electron'
import path from 'node:path'
import fs from 'node:fs/promises'
import os from 'node:os'
import { spawn, type ChildProcessWithoutNullStreams } from 'node:child_process'
import treeKill from 'tree-kill'

const terminals = new Map<string, ChildProcessWithoutNullStreams>()

const RESET_LAYOUT_MENU_LABEL = 'Reset Layout'

function createAppMenu() {
    const menu = Menu.buildFromTemplate([
        { role: 'fileMenu' },
        { role: 'editMenu' },
        {
            role: 'viewMenu',
            submenu: [
                { role: 'reload' },
                { role: 'forceReload' },
                { role: 'toggleDevTools' },
                { type: 'separator' },
                { role: 'resetZoom' },
                { role: 'zoomIn' },
                { role: 'zoomOut' },
                { type: 'separator' },
                {
                    label: RESET_LAYOUT_MENU_LABEL,
                    click: () => {
                        BrowserWindow.getFocusedWindow()?.webContents.send('app:reset-layout')
                    }
                },
                { type: 'separator' },
                { role: 'togglefullscreen' }
            ]
        },
        { role: 'windowMenu' },
        { role: 'help' }
    ])

    Menu.setApplicationMenu(menu)
}

function getDefaultShell() {
    return process.env.SHELL || (process.platform === 'win32' ? 'powershell.exe' : '/bin/bash')
}

function createWindow() {
    const devServerUrl = process.env.VITE_DEV_SERVER_URL
    if (devServerUrl) {
        process.env.ELECTRON_DISABLE_SECURITY_WARNINGS = 'true'
    }

    const mainWindow = new BrowserWindow({
        width: 1600,
        height: 950,
        minWidth: 1100,
        minHeight: 700,
        webPreferences: {
            preload: path.join(__dirname, 'preload.cjs'),
            contextIsolation: true,
            nodeIntegration: false
        }
    })

    if (devServerUrl) {
        mainWindow.loadURL(devServerUrl)
        mainWindow.webContents.openDevTools({ mode: 'detach' })
    } else {
        mainWindow.loadFile(path.join(__dirname, '../dist/index.html'))
    }

    mainWindow.webContents.on('console-message', (event, level, message, line, sourceId) => {
        if (sourceId.startsWith('devtools://') && message.includes('Autofill.')) {
            return
        }

        const levels = ['VERBOSE', 'INFO', 'WARNING', 'ERROR']
        const levelName = levels[level] || 'UNKNOWN'
        console.log(`[Browser ${levelName}] ${message} (${sourceId}:${line})`)
    })
}

app.whenReady().then(() => {
    createAppMenu()
    createWindow()

    app.on('activate', () => {
        if (BrowserWindow.getAllWindows().length === 0) {
            createWindow()
        }
    })
})

app.on('window-all-closed', () => {
    terminals.forEach((terminal) => terminal.kill())
    terminals.clear()
    if (process.platform !== 'darwin') {
        app.quit()
    }
})

ipcMain.handle('terminal:create', async (event, payload: { id: string; cwd?: string; command?: string }) => {
    const shell = getDefaultShell()
    const cwd = payload.cwd && payload.cwd.length > 0 ? payload.cwd : os.homedir()

    const child = spawn(shell, [], {
        cwd,
        env: process.env,
        stdio: 'pipe'
    })

    terminals.set(payload.id, child)

    child.stdout.on('data', (chunk: Buffer) => {
        event.sender.send('terminal:data', { id: payload.id, data: chunk.toString() })
    })

    child.stderr.on('data', (chunk: Buffer) => {
        event.sender.send('terminal:data', { id: payload.id, data: chunk.toString() })
    })

    child.on('exit', (exitCode) => {
        event.sender.send('terminal:exit', { id: payload.id, exitCode: exitCode ?? 0 })
        terminals.delete(payload.id)
    })

    if (payload.command && payload.command.trim().length > 0) {
        setTimeout(() => {
            child.stdin.write(`${payload.command}\n`)
        }, 70)
    }

    return { ok: true }
})

ipcMain.handle('terminal:write', (_event, payload: { id: string; data: string }) => {
    const child = terminals.get(payload.id)
    if (!child) {
        return { ok: false }
    }
    child.stdin.write(payload.data)
    return { ok: true }
})

ipcMain.handle('terminal:resize', (_event, payload: { id: string; cols: number; rows: number }) => {
    const child = terminals.get(payload.id)
    if (!child) {
        return { ok: false }
    }
    return { ok: true }
})

ipcMain.handle('terminal:kill', (_event, payload: { id: string }) => {
    const child = terminals.get(payload.id)
    if (!child) {
        return { ok: false }
    }
    if (child.pid) {
        treeKill(child.pid, 'SIGKILL', (err) => {
            if (err) console.error('Failed to treeKill SIGKILL:', err)
        })
    } else {
        child.kill('SIGKILL')
    }
    terminals.delete(payload.id)
    return { ok: true }
})

ipcMain.handle('terminal:interrupt', (_event, payload: { id: string }) => {
    const child = terminals.get(payload.id)
    if (!child) {
        return { ok: false }
    }
    if (child.pid) {
        treeKill(child.pid, 'SIGINT', (err) => {
            if (err) console.error('Failed to treeKill SIGINT:', err)
        })
    } else {
        child.kill('SIGINT')
    }
    return { ok: true }
})

ipcMain.handle('dialog:pick-directory', async () => {
    const result = await dialog.showOpenDialog({
        properties: ['openDirectory']
    })

    if (result.canceled || result.filePaths.length === 0) {
        return { canceled: true }
    }

    return { canceled: false, path: result.filePaths[0] }
})

ipcMain.handle('fs:create-file', async (_event, payload: { parentDir: string; name: string }) => {
    const targetPath = path.resolve(payload.parentDir, payload.name)
    await fs.writeFile(targetPath, '', { flag: 'wx' })
    return { ok: true, path: targetPath }
})

ipcMain.handle('fs:create-folder', async (_event, payload: { parentDir: string; name: string }) => {
    const targetPath = path.resolve(payload.parentDir, payload.name)
    await fs.mkdir(targetPath, { recursive: false })
    return { ok: true, path: targetPath }
})

ipcMain.handle('fs:list', async (_event, payload: { root: string }) => {
    const entries = await fs.readdir(payload.root, { withFileTypes: true })
    return entries
        .map((entry) => ({
            name: entry.name,
            path: path.join(payload.root, entry.name),
            isDirectory: entry.isDirectory()
        }))
        .sort((a, b) => {
            if (a.isDirectory !== b.isDirectory) {
                return a.isDirectory ? -1 : 1
            }
            return a.name.localeCompare(b.name)
        })
})
