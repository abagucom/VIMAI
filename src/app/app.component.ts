import { CommonModule } from '@angular/common'
import { Component, HostListener, OnDestroy } from '@angular/core'
import { FormsModule } from '@angular/forms'
import { LayoutNode, SplitDirection, closePane, collectVisiblePanes, setPaneHidden, splitPane, updateSplitRatio } from '../lib/layout'
import {
    buildDefaultState,
    DEFAULT_TREE_COMMAND,
    ExplorerEntry,
    hasMultipleShellsInWindow,
    PaneModel,
    STORAGE_KEY,
    TerminalMeta,
    loadInitialState,
    randomId
} from './state'
import { TerminalTabComponent } from './terminal-tab.component'
import '@xterm/xterm/css/xterm.css'

type ContextMenuState = {
    x: number
    y: number
    type: 'pane' | 'explorer'
    paneId?: string
    entryPath?: string
    isDirectory?: boolean
}

type DragState = {
    path: number[]
    direction: SplitDirection
}

const CANNOT_CLOSE_LAST_WINDOW_STATUS = 'Cannot close the last window'
const WINDOW_CLOSE_CANCELLED_STATUS = 'Window close cancelled'
const CANNOT_CLOSE_LAST_SHELL_STATUS = 'Cannot close the last shell in a window'
const TERMINAL_STOP_TIMEOUT_MS = 700
const TERMINAL_KILL_TIMEOUT_MS = 700
const MENU_VIEWPORT_MARGIN_PX = 8
const CONTEXT_MENU_ESTIMATED_WIDTH_PX = 220
const CONTEXT_MENU_ESTIMATED_HEIGHT_PX = 260

@Component({
    selector: 'app-root',
    standalone: true,
    imports: [CommonModule, FormsModule, TerminalTabComponent],
    template: `
    <div class="app-shell">
      <div class="workspace">
        <ng-container *ngTemplateOutlet="nodeTpl; context: { $implicit: layout, path: [] }"></ng-container>
      </div>

      <div class="context-menu" *ngIf="menu" [style.left.px]="menu.x" [style.top.px]="menu.y" (click)="$event.stopPropagation()">
        <ng-container *ngIf="menu.type === 'pane'">
          <button (click)="splitCurrentPane(menu.paneId!, 'vertical')">Split vertical</button>
          <button (click)="splitCurrentPane(menu.paneId!, 'horizontal')">Split horizontal</button>
          <button (click)="closePaneShell(menu.paneId!)">Close shell</button>
          <button (click)="closePaneWindow(menu.paneId!)">Close window</button>
          <button (click)="hidePane(menu.paneId!)">Hide pane</button>
        </ng-container>
        <ng-container *ngIf="menu.type === 'explorer'">
          <button (click)="createNode('file', menu.entryPath, menu.isDirectory)">New file</button>
          <button (click)="createNode('folder', menu.entryPath, menu.isDirectory)">New folder</button>
        </ng-container>
      </div>

      
      <div class="prompt-modal" *ngIf="promptState">
        <div class="prompt-box" (click)="$event.stopPropagation()">
          <div>{{ promptState.message }}</div>
          <input #promptInput [ngModel]="promptState.value" (ngModelChange)="promptState.value = $event" (keydown.enter)="resolvePrompt()" (keydown.escape)="cancelPrompt()" />
          <div class="prompt-actions">
            <button (click)="cancelPrompt()">Cancel</button>
            <button (click)="resolvePrompt()">OK</button>
          </div>
        </div>
      </div>
      
      <div class="prompt-modal confirm-modal" *ngIf="confirmState">
        <div class="prompt-box" (click)="$event.stopPropagation()">
          <div>{{ confirmState.message }}</div>
          <div class="prompt-actions">
            <button (click)="cancelConfirm()" #cancelBtn>Cancel</button>
            <button (click)="resolveConfirm()">OK</button>
          </div>
        </div>
      </div>
      
      <div class="prompt-modal confirm-modal" *ngIf="confirmState">
        <div class="prompt-box" (click)="$event.stopPropagation()">
          <div>{{ confirmState.message }}</div>
          <div class="prompt-actions">
            <button (click)="cancelConfirm()" #cancelBtn>Cancel</button>
            <button (click)="resolveConfirm()">OK</button>
          </div>
        </div>
      </div>
      <div class="statusbar">
        <span>{{ status }}</span>
        <span>Visible panes: {{ visiblePaneCount }}</span>
        <div class="hidden-list" *ngIf="hiddenPaneIds.length > 0">
          <button *ngFor="let paneId of hiddenPaneIds; trackBy: trackByValue" (click)="showPane(paneId)">
            Show {{ panes[paneId]?.title || paneId }}
          </button>
        </div>
      </div>
    </div>

    <ng-template #nodeTpl let-node let-path="path">
      <ng-container *ngIf="isPaneNode(node); else splitTpl">
        <div class="pane" [style.display]="node.hidden ? 'none' : 'flex'">
          <ng-container *ngIf="panes[node.paneId] as pane">
            <div class="pane-frame">
              <div class="pane-header" (contextmenu)="onPaneContextMenu($event, pane.id)">
                <div class="pane-title">{{ pane.title }}</div>
                <div class="tabs">
                                    <div
                    *ngFor="let tabId of pane.tabIds; trackBy: trackByValue"
                                        [class]="tabId === pane.activeTabId ? 'tab active tab-shell' : 'tab tab-shell'"
                    (click)="activateTab(pane.id, tabId)"
                  >
                                        <span>{{ terminals[tabId]?.label || tabId }}</span>
                                        <button
                                            *ngIf="pane.tabIds.length > 1"
                                            class="tab-close"
                                            (click)="closeTabFromStrip(pane.id, tabId, $event)"
                                        >
                                            ×
                                        </button>
                                    </div>
                  <button class="tab" (click)="addTab(pane.id)">+</button>
                </div>
              </div>

              <div class="explorer-tools" *ngIf="pane.role === 'explorer'">
                <div class="explorer-toolbar">
                  <button (click)="pickDirectory()">Open Folder</button>
                  <button class="icon-btn" title="New file" (click)="createNode('file', selectedDirectory, true)">📄+</button>
                  <button class="icon-btn" title="New folder" (click)="createNode('folder', selectedDirectory, true)">📁+</button>
                </div>
                
                <div class="entry-list" (contextmenu)="onExplorerRootContextMenu($event)">
                  <ng-container *ngTemplateOutlet="explorerNodeTpl; context: { $implicit: entries }"></ng-container>
                </div>

                <ng-template #explorerNodeTpl let-nodes>
                  <div *ngFor="let entry of nodes; trackBy: trackByPath" class="explorer-tree-node">
                    <div 
                      class="entry-item" 
                      (click)="onExplorerNodeClick(entry)"
                      (contextmenu)="onExplorerContextMenu($event, entry)"
                    >
                      <span class="expander" *ngIf="entry.isDirectory" [class.expanded]="entry.isExpanded">
                        ▶
                      </span>
                      <span class="spacer" *ngIf="!entry.isDirectory"></span>
                      <span class="icon">{{ entry.isDirectory ? (entry.isExpanded ? '📂' : '📁') : '📄' }}</span>
                      <span class="name">{{ entry.name }}</span>
                    </div>
                    <div class="entry-children" *ngIf="entry.isDirectory && entry.isExpanded">
                      <ng-container *ngTemplateOutlet="explorerNodeTpl; context: { $implicit: entry.children || [] }"></ng-container>
                    </div>
                  </div>
                </ng-template>
              </div>

              <div class="command-bar">
                <input
                  [ngModel]="pane.commandInput"
                  (ngModelChange)="setPaneCommandInput(pane.id, $event)"
                  placeholder="Enter command"
                />
                <button (click)="runPaneCommand(pane.id)">Run</button>
                <button (click)="stopPaneCommand(pane.id)">Stop</button>
                <button (click)="toggleCommand(pane.id)">
                  {{ terminals[pane.activeTabId]?.showCommand ? 'Hide cmd' : 'Show cmd' }}
                </button>
              </div>

              <div class="running-command" *ngIf="terminals[pane.activeTabId]?.showCommand">
                Running/last command: {{ terminals[pane.activeTabId]?.lastCommand || '(none)' }}
              </div>

              <div class="terminal-stack">
                <ng-container *ngFor="let tabId of pane.tabIds; trackBy: trackByValue">
                  <app-terminal-tab
                    *ngIf="terminals[tabId] as tab"
                    [tab]="tab"
                    [visible]="tabId === pane.activeTabId"
                    [cwd]="tab.cwd || selectedDirectory || undefined"
                  ></app-terminal-tab>
                </ng-container>
              </div>
            </div>
          </ng-container>
        </div>
      </ng-container>

      <ng-template #splitTpl>
        <div
          class="split"
          [class.vertical]="node.direction === 'vertical'"
          [class.horizontal]="node.direction === 'horizontal'"
          [attr.data-split-key]="pathKey(path)"
        >
          <div
            class="split-child"
            [style.flex]="isNodeVisible(node.first) && isNodeVisible(node.second) ? node.ratio : isNodeVisible(node.first) ? 1 : 0"
            [style.display]="isNodeVisible(node.first) ? 'flex' : 'none'"
          >
            <ng-container *ngTemplateOutlet="nodeTpl; context: { $implicit: node.first, path: extendPath(path, 0) }"></ng-container>
          </div>

          <div
            *ngIf="isNodeVisible(node.first) && isNodeVisible(node.second)"
            class="splitter"
            [class.vertical]="node.direction === 'vertical'"
            [class.horizontal]="node.direction === 'horizontal'"
            (mousedown)="startDrag($event, path, node.direction)"
          ></div>

          <div
            class="split-child"
            [style.flex]="isNodeVisible(node.first) && isNodeVisible(node.second) ? 1 - node.ratio : isNodeVisible(node.second) ? 1 : 0"
            [style.display]="isNodeVisible(node.second) ? 'flex' : 'none'"
          >
            <ng-container *ngTemplateOutlet="nodeTpl; context: { $implicit: node.second, path: extendPath(path, 1) }"></ng-container>
          </div>
        </div>
      </ng-template>
    </ng-template>
  `
})
export class AppComponent implements OnDestroy {
    layout: LayoutNode
    panes: Record<string, PaneModel>
    terminals: Record<string, TerminalMeta>
    selectedDirectory: string
    targetDirectory: string
    entries: ExplorerEntry[] = []
    status = 'Ready'
    menu: ContextMenuState | null = null
    confirmState: { message: string; resolve: (value: boolean) => void } | null = null
    promptState: { message: string; value: string; resolve: (value: string | null) => void } | null = null
    private dragState: DragState | null = null
    private cleanupResetLayout: (() => void) | null = null
    private cleanupTerminalExit: (() => void) | null = null
    private exitedTerminalIds = new Set<string>()
    private terminalExitWaiters = new Map<string, (didExit: boolean) => void>()

    constructor() {
        const initial = loadInitialState()
        this.layout = initial.layout
        this.panes = initial.panes
        this.terminals = initial.terminals
        this.selectedDirectory = initial.selectedDirectory
        this.targetDirectory = initial.selectedDirectory

        if (this.selectedDirectory) {
            this.refreshEntries(this.selectedDirectory)
        }

        this.cleanupResetLayout = window.vimai.onResetLayout(() => {
            void this.resetLayout()
        })

        this.cleanupTerminalExit = window.vimai.onTerminalExit((event) => {
            this.exitedTerminalIds.add(event.id)
            const waiter = this.terminalExitWaiters.get(event.id)
            if (!waiter) {
                return
            }

            this.terminalExitWaiters.delete(event.id)
            waiter(true)
        })
    }


    askPrompt(message: string): Promise<string | null> {
        return new Promise((resolve) => {
            this.promptState = { message, value: '', resolve }
            // Small hack to focus input
            setTimeout(() => {
                const el = document.querySelector('.prompt-box input') as HTMLElement
                if (el) el.focus()
            }, 0)
        })
    }

    resolvePrompt() {
        if (!this.promptState) return
        const val = this.promptState.value
        const resolve = this.promptState.resolve
        this.promptState = null
        resolve(val)
    }

    cancelPrompt() {
        if (!this.promptState) return
        const resolve = this.promptState.resolve
        this.promptState = null
        resolve(null)
    }

    askConfirm(message: string): Promise<boolean> {
        return new Promise((resolve) => {
            this.confirmState = { message, resolve }
            setTimeout(() => {
                const el = document.querySelector('.confirm-modal button') as HTMLElement
                if (el) el.focus()
            }, 0)
        })
    }

    resolveConfirm() {
        if (!this.confirmState) return
        const resolve = this.confirmState.resolve
        this.confirmState = null
        resolve(true)
    }

    cancelConfirm() {
        if (!this.confirmState) return
        const resolve = this.confirmState.resolve
        this.confirmState = null
        resolve(false)
    }

    ngOnDestroy() {
        this.cleanupResetLayout?.()
        this.cleanupResetLayout = null
        this.cleanupTerminalExit?.()
        this.cleanupTerminalExit = null
    }

    get hiddenPaneIds(): string[] {
        return this.collectHiddenPanes(this.layout)
    }

    get visiblePaneCount(): number {
        return collectVisiblePanes(this.layout).length
    }

    @HostListener('window:mousemove', ['$event'])
    onWindowMouseMove(event: MouseEvent) {
        if (!this.dragState) {
            return
        }

        const selector = `[data-split-key="${this.pathKey(this.dragState.path)}"]`
        const container = document.querySelector(selector) as HTMLElement | null
        if (!container) {
            return
        }

        const rect = container.getBoundingClientRect()
        let ratio = 0.5
        if (this.dragState.direction === 'vertical') {
            ratio = (event.clientX - rect.left) / rect.width
        } else {
            ratio = (event.clientY - rect.top) / rect.height
        }

        ratio = Math.min(0.9, Math.max(0.1, ratio))
        this.layout = updateSplitRatio(this.layout, this.dragState.path, ratio)
        this.persist()
    }

    @HostListener('window:mouseup')
    onWindowMouseUp() {
        this.dragState = null
    }

    @HostListener('document:click')
    onDocumentClick() {
        this.menu = null
    }

    trackByValue(_index: number, value: string) {
        return value
    }

    trackByPath(_index: number, value: ExplorerEntry) {
        return value.path
    }

    isPaneNode(node: LayoutNode): node is Extract<LayoutNode, { type: 'pane' }> {
        return node.type === 'pane'
    }

    isNodeVisible(node: LayoutNode): boolean {
        if (node.type === 'pane') {
            return !node.hidden
        }
        return this.isNodeVisible(node.first) || this.isNodeVisible(node.second)
    }

    extendPath(path: number[], next: number): number[] {
        return [...path, next]
    }

    pathKey(path: number[]): string {
        return path.length ? path.join('-') : 'root'
    }

    startDrag(event: MouseEvent, path: number[], direction: SplitDirection) {
        event.preventDefault()
        event.stopPropagation()
        this.dragState = { path: [...path], direction }
    }

    onPaneContextMenu(event: MouseEvent, paneId: string) {
        event.preventDefault()
        this.menu = {
            type: 'pane',
            paneId,
            x: this.clampMenuCoordinate(event.clientX, window.innerWidth, CONTEXT_MENU_ESTIMATED_WIDTH_PX),
            y: this.clampMenuCoordinate(event.clientY, window.innerHeight, CONTEXT_MENU_ESTIMATED_HEIGHT_PX)
        }
    }

    async pickDirectory() {
        const result = await window.vimai.pickDirectory()
        if (result.canceled || !result.path) {
            return
        }

        this.selectedDirectory = result.path
        this.targetDirectory = result.path
        this.persist()

        await this.refreshEntries(result.path)

        const leftPane = this.panes['pane-left']
        if (!leftPane) {
            return
        }

        const tab = this.terminals[leftPane.activeTabId]
        if (!tab) {
            return
        }

        this.terminals = {
            ...this.terminals,
            [tab.id]: {
                ...tab,
                cwd: result.path,
                lastCommand: DEFAULT_TREE_COMMAND
            }
        }

        await window.vimai.interruptTerminal({ id: tab.id })
        await window.vimai.writeTerminal({ id: tab.id, data: `cd \"${result.path}\"\r` })
        await window.vimai.writeTerminal({ id: tab.id, data: `${DEFAULT_TREE_COMMAND}\r` })

        this.status = `Directory set to ${result.path}`
        this.persist()
    }

    onExplorerRootContextMenu(event: MouseEvent) {
        event.preventDefault()
        if (!this.selectedDirectory) return
        this.menu = {
            type: 'explorer',
            entryPath: this.selectedDirectory,
            isDirectory: true,
            x: this.clampMenuCoordinate(event.clientX, window.innerWidth, CONTEXT_MENU_ESTIMATED_WIDTH_PX),
            y: this.clampMenuCoordinate(event.clientY, window.innerHeight, CONTEXT_MENU_ESTIMATED_HEIGHT_PX)
        }
    }

    onExplorerContextMenu(event: MouseEvent, entry: ExplorerEntry) {
        event.preventDefault()
        event.stopPropagation()
        this.menu = {
            type: 'explorer',
            entryPath: entry.path,
            isDirectory: entry.isDirectory,
            x: this.clampMenuCoordinate(event.clientX, window.innerWidth, CONTEXT_MENU_ESTIMATED_WIDTH_PX),
            y: this.clampMenuCoordinate(event.clientY, window.innerHeight, CONTEXT_MENU_ESTIMATED_HEIGHT_PX)
        }
    }

    async onExplorerNodeClick(entry: ExplorerEntry) {
        if (entry.isDirectory) {
            entry.isExpanded = !entry.isExpanded
            if (entry.isExpanded && !entry.children) {
                try {
                    entry.children = await window.vimai.listDir({ root: entry.path })
                } catch (error) {
                    this.status = `Failed to load directory: ${String(error)}`
                }
            }
        } else {
            // Open file in vim
            const vimPane = this.panes['pane-vim']
            if (!vimPane) return

            const tabId = vimPane.activeTabId
            const tab = this.terminals[tabId]
            if (!tab) return

            // We need to send an interrupt to cancel anything running, or maybe just send vim if it's already in the shell
            // The simplest approach that matches terminal behavior: interrupt list process, write 'nvim /path/to/file'
            // Actually, we can just send the command to the bash session to open it in nvim.
            // Assuming it's waiting at prompt. If vim is open, we can't just type. But the requirements say: "clicking on any file doesn't open it in vim in the right top window"

            await window.vimai.interruptTerminal({ id: tabId })
            await window.vimai.writeTerminal({ id: tabId, data: `nvim "${entry.path}" || vim "${entry.path}"\r` })
            this.status = `Opening ${entry.name} in Vim`
        }
    }

    async createNode(kind: 'file' | 'folder', targetPath?: string, isDirectory?: boolean) {
        const name = await this.askPrompt(`Enter ${kind} name`)
        if (!name || !name.trim()) {
            this.menu = null
            return
        }

        // if targetPath is a file, use its parent dir
        let parentDir = targetPath || this.selectedDirectory
        if (!parentDir) {
            this.status = 'Pick a directory first'
            this.menu = null
            return
        }

        if (isDirectory === false) {
            // Need to get dirname. It's tricky to do path manipulation purely in frontend without 'path' module,
            // but we can just split by '/' or '\'.
            const parts = parentDir.split(/[\\/]/)
            parts.pop()
            parentDir = parts.join('/') || '/'
        }

        try {
            if (kind === 'file') {
                await window.vimai.createFile({ parentDir, name: name.trim() })
            } else {
                await window.vimai.createFolder({ parentDir, name: name.trim() })
            }

            // We do a full refresh to be safe and simple, although it loses expansion state.
            // Ideally we'd modify the node directly, but a full refresh of selectedDirectory is easiest.
            await this.refreshEntries(this.selectedDirectory)
            this.status = `Created ${kind}: ${name.trim()} in ${parentDir}`
            this.menu = null
        } catch (error) {
            this.status = `Failed to create ${kind}: ${String(error)}`
            this.menu = null
        }
    }

    setPaneCommandInput(paneId: string, commandInput: string) {
        const pane = this.panes[paneId]
        if (!pane) {
            return
        }

        this.panes = {
            ...this.panes,
            [paneId]: {
                ...pane,
                commandInput
            }
        }
        this.persist()
    }

    runPaneCommand(paneId: string) {
        const pane = this.panes[paneId]
        if (!pane) {
            return
        }

        const tabId = pane.activeTabId
        const command = pane.commandInput

        window.vimai.writeTerminal({ id: tabId, data: `${command}\r` })
        this.terminals = {
            ...this.terminals,
            [tabId]: {
                ...this.terminals[tabId],
                lastCommand: command
            }
        }

        this.status = `Ran command in ${pane.title}`
        this.persist()
    }

    async stopPaneCommand(paneId: string) {
        const pane = this.panes[paneId]
        if (!pane) {
            return
        }

        const tab = this.terminals[pane.activeTabId]
        if (!tab) {
            return
        }

        this.status = `Stopping command in ${pane.title}`
        const didExit = await this.stopThenKillTerminal(tab.id)
        if (!didExit) {
            this.status = `Failed to stop process in ${pane.title}`
            return
        }

        this.exitedTerminalIds.delete(tab.id)
        await window.vimai.createTerminal({
            id: tab.id,
            cwd: tab.cwd || this.selectedDirectory || undefined
        })

        this.status = `Stopped command in ${pane.title}`
    }

    toggleCommand(paneId: string) {
        const pane = this.panes[paneId]
        if (!pane) {
            return
        }

        const tabId = pane.activeTabId
        this.terminals = {
            ...this.terminals,
            [tabId]: {
                ...this.terminals[tabId],
                showCommand: !this.terminals[tabId].showCommand
            }
        }
        this.persist()
    }

    splitCurrentPane(paneId: string, direction: SplitDirection) {
        const sourcePane = this.panes[paneId]
        if (!sourcePane) {
            return
        }

        const activeTab = this.terminals[sourcePane.activeTabId]
        if (!activeTab) {
            return
        }

        const newTabId = randomId('tab')
        const newPaneId = randomId('pane')

        this.terminals = {
            ...this.terminals,
            [newTabId]: {
                ...activeTab,
                id: newTabId,
                label: `${activeTab.label}-copy`,
                showCommand: true
            }
        }

        this.panes = {
            ...this.panes,
            [newPaneId]: {
                id: newPaneId,
                title: `${sourcePane.title} Copy`,
                role: sourcePane.role,
                tabIds: [newTabId],
                activeTabId: newTabId,
                commandInput: activeTab.lastCommand || activeTab.defaultCommand || ''
            }
        }

        this.layout = splitPane(this.layout, paneId, direction, newPaneId)
        this.status = `Split ${sourcePane.title}`
        this.menu = null
        this.persist()
    }

    async closePaneWindow(paneId: string) {
        const pane = this.panes[paneId]
        if (!pane) {
            return
        }

        if (hasMultipleShellsInWindow(pane.tabIds.length)) {
            const confirmed = await this.askConfirm(
                `Close window "${pane.title}" and its ${pane.tabIds.length} shells?`
            )
            if (!confirmed) {
                this.status = WINDOW_CLOSE_CANCELLED_STATUS
                this.menu = null
                return
            }
        }

        const nextLayout = closePane(this.layout, paneId)
        if (!nextLayout) {
            this.status = CANNOT_CLOSE_LAST_WINDOW_STATUS
            this.menu = null
            return
        }

        await Promise.all(pane.tabIds.map((tabId) => this.stopThenKillTerminal(tabId)))

        const nextPanes: Record<string, PaneModel> = {}
        Object.entries(this.panes).forEach(([id, value]) => {
            if (id !== paneId) {
                nextPanes[id] = value
            }
        })

        const closedTabIds = new Set(pane.tabIds)
        const nextTerminals: Record<string, TerminalMeta> = {}
        Object.entries(this.terminals).forEach(([id, value]) => {
            if (!closedTabIds.has(id)) {
                nextTerminals[id] = value
            }
        })

        this.layout = nextLayout
        this.panes = nextPanes
        this.terminals = nextTerminals
        this.status = `Window closed: ${pane.title}`
        this.menu = null
        this.persist()
    }

    async closePaneShell(paneId: string) {
        const pane = this.panes[paneId]
        if (!pane) {
            return
        }

        await this.closeShellTab(paneId, pane.activeTabId)
    }

    async closeTabFromStrip(paneId: string, tabId: string, event: MouseEvent) {
        event.stopPropagation()
        await this.closeShellTab(paneId, tabId)
    }

    private async closeShellTab(paneId: string, tabId: string) {
        const pane = this.panes[paneId]
        if (!pane) {
            return
        }

        if (pane.tabIds.length <= 1) {
            this.status = CANNOT_CLOSE_LAST_SHELL_STATUS
            this.menu = null
            return
        }

        await this.stopThenKillTerminal(tabId)

        const remainingTabIds = pane.tabIds.filter((id) => id !== tabId)
        const nextActiveTabId = remainingTabIds[0]
        const nextActiveTerminal = this.terminals[nextActiveTabId]

        const nextTerminals: Record<string, TerminalMeta> = {}
        Object.entries(this.terminals).forEach(([id, value]) => {
            if (id !== tabId) {
                nextTerminals[id] = value
            }
        })

        this.terminals = nextTerminals
        this.panes = {
            ...this.panes,
            [paneId]: {
                ...pane,
                tabIds: remainingTabIds,
                activeTabId: nextActiveTabId,
                commandInput: nextActiveTerminal?.lastCommand || nextActiveTerminal?.defaultCommand || ''
            }
        }

        this.status = `Shell closed in ${pane.title}`
        this.menu = null
        this.persist()
    }

    addTab(paneId: string) {
        const pane = this.panes[paneId]
        if (!pane) {
            return
        }

        const newTabId = randomId('tab')
        this.terminals = {
            ...this.terminals,
            [newTabId]: {
                id: newTabId,
                label: `shell-${pane.tabIds.length + 1}`,
                cwd: this.selectedDirectory,
                lastCommand: '',
                defaultCommand: '',
                showCommand: true
            }
        }

        this.panes = {
            ...this.panes,
            [paneId]: {
                ...pane,
                tabIds: [...pane.tabIds, newTabId],
                activeTabId: newTabId,
                commandInput: ''
            }
        }

        this.status = `Added tab in ${pane.title}`
        this.persist()
    }

    activateTab(paneId: string, tabId: string) {
        const pane = this.panes[paneId]
        if (!pane) {
            return
        }

        this.panes = {
            ...this.panes,
            [paneId]: {
                ...pane,
                activeTabId: tabId
            }
        }
        this.persist()
    }

    hidePane(paneId: string) {
        this.layout = setPaneHidden(this.layout, paneId, true)
        this.status = `Pane hidden: ${this.panes[paneId]?.title || paneId}`
        this.menu = null
        this.persist()
    }

    showPane(paneId: string) {
        this.layout = setPaneHidden(this.layout, paneId, false)
        this.persist()
    }

    async resetLayout() {
        const terminalIds = Object.keys(this.terminals)
        await Promise.allSettled(terminalIds.map((id) => window.vimai.killTerminal({ id })))

        const nextState = buildDefaultState(this.selectedDirectory)
        this.layout = nextState.layout
        this.panes = nextState.panes
        this.terminals = nextState.terminals
        this.selectedDirectory = nextState.selectedDirectory
        this.targetDirectory = nextState.selectedDirectory
        this.menu = null

        if (this.selectedDirectory) {
            await this.refreshEntries(this.selectedDirectory)
        } else {
            this.entries = []
        }

        this.status = 'Layout reset to default'
        this.persist()
    }

    private async refreshEntries(root: string) {
        try {
            // Give expanded paths a set
            const expandedPaths = new Set<string>()
            const collectExpanded = (entries: ExplorerEntry[]) => {
                for (const entry of entries) {
                    if (entry.isExpanded) {
                        expandedPaths.add(entry.path)
                        if (entry.children) collectExpanded(entry.children)
                    }
                }
            }
            collectExpanded(this.entries)

            this.entries = await window.vimai.listDir({ root })

            const restoreExpanded = async (entries: ExplorerEntry[]) => {
                for (const entry of entries) {
                    if (expandedPaths.has(entry.path)) {
                        entry.isExpanded = true
                        try {
                            entry.children = await window.vimai.listDir({ root: entry.path })
                            await restoreExpanded(entry.children)
                        } catch {
                            // Ignore failure to load children
                        }
                    }
                }
            }
            await restoreExpanded(this.entries)
        } catch (error) {
            this.status = `Failed to list directory: ${String(error)}`
            this.entries = []
        }
    }

    private waitForTerminalExit(id: string, timeoutMs: number): Promise<boolean> {
        if (this.exitedTerminalIds.has(id)) {
            return Promise.resolve(true)
        }

        return new Promise((resolve) => {
            const timeout = window.setTimeout(() => {
                this.terminalExitWaiters.delete(id)
                resolve(false)
            }, timeoutMs)

            this.terminalExitWaiters.set(id, (didExit) => {
                window.clearTimeout(timeout)
                resolve(didExit)
            })
        })
    }

    private async stopThenKillTerminal(id: string): Promise<boolean> {
        await window.vimai.interruptTerminal({ id })
        const exitedAfterInterrupt = await this.waitForTerminalExit(id, TERMINAL_STOP_TIMEOUT_MS)
        if (exitedAfterInterrupt) {
            return true
        }

        await window.vimai.killTerminal({ id })
        return this.waitForTerminalExit(id, TERMINAL_KILL_TIMEOUT_MS)
    }

    private clampMenuCoordinate(value: number, viewportSize: number, estimatedMenuSize: number): number {
        const max = Math.max(MENU_VIEWPORT_MARGIN_PX, viewportSize - estimatedMenuSize - MENU_VIEWPORT_MARGIN_PX)
        return Math.min(max, Math.max(MENU_VIEWPORT_MARGIN_PX, value))
    }

    private collectHiddenPanes(node: LayoutNode, hidden: string[] = []): string[] {
        if (node.type === 'pane') {
            if (node.hidden) {
                hidden.push(node.paneId)
            }
            return hidden
        }

        this.collectHiddenPanes(node.first, hidden)
        this.collectHiddenPanes(node.second, hidden)
        return hidden
    }

    private persist() {
        localStorage.setItem(
            STORAGE_KEY,
            JSON.stringify({
                layout: this.layout,
                panes: this.panes,
                terminals: this.terminals,
                selectedDirectory: this.selectedDirectory
            })
        )
    }
}
