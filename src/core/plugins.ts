import fs from 'fs-extra';
import path from 'path';
import { Config } from './config.js';
import { Rect } from './layout.js';
import { Skill } from './skills.js';
import { PromptTemplate } from './prompt-templates.js';

const TEMP_DIRECTORY = 'temp';
const LOG_FILE_EXTENSION = '.log';

export interface SidebarWorkerStatsSnapshot {
    label: string;
    busy: boolean;
    queueDepth: number;
    peakQueueDepth: number;
    requestsHandled: number;
    totalBusyTimeMs: number;
    maxRequestTimeMs: number;
    lastRequest: string;
    lastRequestTimeMs: number;
}

const SIDEBAR_WORKER_REGISTRY = new Map<string, SidebarWorkerStatsSnapshot>();

function createSidebarWorkerStats(label: string): SidebarWorkerStatsSnapshot {
    return {
        label,
        busy: false,
        queueDepth: 0,
        peakQueueDepth: 0,
        requestsHandled: 0,
        totalBusyTimeMs: 0,
        maxRequestTimeMs: 0,
        lastRequest: 'idle',
        lastRequestTimeMs: 0,
    };
}

function ensureSidebarWorkerStats(id: string, label: string): SidebarWorkerStatsSnapshot {
    const existing = SIDEBAR_WORKER_REGISTRY.get(id);
    if (existing) {
        if (label) {
            existing.label = label;
        }
        return existing;
    }

    const created = createSidebarWorkerStats(label);
    SIDEBAR_WORKER_REGISTRY.set(id, created);
    return created;
}

function beginSidebarRequest(id: string, label: string): number {
    const stats = ensureSidebarWorkerStats(id, label);
    stats.queueDepth += 1;
    stats.peakQueueDepth = Math.max(stats.peakQueueDepth, stats.queueDepth);
    stats.busy = true;
    stats.lastRequest = label;
    return Date.now();
}

function endSidebarRequest(id: string, startedAt: number): void {
    const stats = SIDEBAR_WORKER_REGISTRY.get(id);
    if (!stats) {
        return;
    }

    const elapsed = Math.max(0, Date.now() - startedAt);
    stats.queueDepth = Math.max(0, stats.queueDepth - 1);
    stats.busy = stats.queueDepth > 0;
    stats.requestsHandled += 1;
    stats.totalBusyTimeMs += elapsed;
    stats.maxRequestTimeMs = Math.max(stats.maxRequestTimeMs, elapsed);
    stats.lastRequestTimeMs = elapsed;
}

function recordSidebarRequest<T>(id: string, label: string, callback: () => T): T {
    const startedAt = beginSidebarRequest(id, label);
    try {
        return callback();
    } finally {
        endSidebarRequest(id, startedAt);
    }
}

async function recordSidebarRequestAsync<T>(id: string, label: string, callback: () => Promise<T>): Promise<T> {
    const startedAt = beginSidebarRequest(id, label);
    try {
        return await callback();
    } finally {
        endSidebarRequest(id, startedAt);
    }
}

export function getSidebarWorkerStats(id: string): SidebarWorkerStatsSnapshot | undefined {
    const stats = SIDEBAR_WORKER_REGISTRY.get(id);
    return stats ? { ...stats } : undefined;
}

export function clearSidebarWorkerStatsForTest(): void {
    SIDEBAR_WORKER_REGISTRY.clear();
}

export function pluginLogPath(id: string): string {
    return path.join(process.cwd(), TEMP_DIRECTORY, `${id}${LOG_FILE_EXTENSION}`);
}

export function clearPluginLog(id: string): void {
    fs.removeSync(pluginLogPath(id));
}

export function formatLogPath(basePath: string, targetPath: string): string {
    const relativePath = path.relative(basePath, targetPath);
    if (!relativePath) {
        return path.basename(targetPath) || targetPath;
    }

    if (!relativePath.startsWith('..') && !path.isAbsolute(relativePath)) {
        return relativePath;
    }

    return targetPath;
}

export function pluginLog(id: string, message: string): void {
    const logDirectory = path.join(process.cwd(), TEMP_DIRECTORY);
    const logPath = pluginLogPath(id);
    fs.ensureDirSync(logDirectory);
    fs.appendFileSync(logPath, `${new Date().toISOString()} ${message}\n`);
}

export enum SidebarCommandType {
    ActivateView = 'ActivateView',
    OpenFile = 'OpenFile',
    OpenExternalFilePicker = 'OpenExternalFilePicker',
    OpenExternalFolderPicker = 'OpenExternalFolderPicker',
    RemoveExternal = 'RemoveExternal',
    OpenWorkspacePicker = 'OpenWorkspacePicker',
    OpenWorkspaceFile = 'OpenWorkspaceFile',
    RunCommand = 'RunCommand',
    SetStatus = 'SetStatus',
    ClearStatus = 'ClearStatus',
    SetError = 'SetError',
    ClearError = 'ClearError',
    FocusTarget = 'FocusTarget',
    SetWorkspacePath = 'SetWorkspacePath',
    SaveWorkspace = 'SaveWorkspace',
    SaveWorkspaceFile = 'SaveWorkspaceFile',
    ResetLayout = 'ResetLayout',
    SplitVertical = 'SplitVertical',
    SplitHorizontal = 'SplitHorizontal',
    FocusNext = 'FocusNext',
    FocusPrevious = 'FocusPrevious',
    ClosePane = 'ClosePane',
    NewTab = 'NewTab',
    ExecutePaletteItem = 'ExecutePaletteItem',
}

/**
 * Set of SidebarCommandTypes that are user-facing actions eligible
 * to appear in the command palette.
 *
 * Adding a new actionable shortcut requires:
 *   1. A matching entry in SidebarCommandType (PascalCase of the vimai.toml key)
 *   2. Adding that value here
 *   3. A handler in app.ts → applySidebarCommands
 *   4. The shortcut key in vimai.toml
 *
 * No shortcut key names need to be hardcoded anywhere else.
 */
export const PALETTE_COMMAND_TYPES = new Set<SidebarCommandType>([
    SidebarCommandType.SaveWorkspace,
    SidebarCommandType.ResetLayout,
    SidebarCommandType.SplitVertical,
    SidebarCommandType.SplitHorizontal,
    SidebarCommandType.FocusNext,
    SidebarCommandType.FocusPrevious,
    SidebarCommandType.ClosePane,
    SidebarCommandType.NewTab,
]);

export interface SidebarCommand {
    type: SidebarCommandType;
    payload?: any;
}

export interface RunCommandPayload {
    command: string;
    cwd?: string;
    focus?: boolean;
    paneId?: number;
}

export interface BuiltinPluginContext {
    workspaceRoot: string;
    outputDefault: string;
    config: Config;
    skills: Skill[];
    promptTemplates: PromptTemplate[];
    requestRender: () => void;
}

export interface BuiltinPluginModule {
    pluginId: string;
    pluginOrder?: number;
    createBuiltinPlugin(context: BuiltinPluginContext): SidebarPlugin;
}

export interface SidebarPlugin {
    id: string;
    label: string;
    commandLabel(): string;
    renderLines(innerWidth: number, viewportHeight?: number): string[];
    selectedIndex?(): number | null;
    waitUntilReady?(): Promise<void>;
    handleKey(ch: string, key: any, config: Config): SidebarCommand[] | Promise<SidebarCommand[]>;
    handleClick(area: Rect, col: number, row: number): SidebarCommand[];
    handleSelect?(index: number): SidebarCommand[] | Promise<SidebarCommand[]>;
    navigationLines?(): string[];
    detailLines?(limit?: number): string[];
    scroll?(): number;
    setScroll?(value: number): void;
    handlePaneKey?(ch: string, key: any, config: Config, pageSize: number): SidebarCommand[] | null;
    executeByIndex?(index: number, config: Config): SidebarCommand[];
    handleMouseDown?(area: Rect, col: number, row: number): SidebarCommand[];
    handleMouseDrag?(area: Rect, col: number, row: number): SidebarCommand[];
    handleMouseUp?(area: Rect, col: number, row: number): SidebarCommand[];
    handleWheelUp?(area: Rect, col: number, row: number): SidebarCommand[];
    handleWheelDown?(area: Rect, col: number, row: number): SidebarCommand[];
    restoreState(cwd: string, state: any): void;
    persistState(): any;
    onActivated?(): SidebarCommand[];
    onOpenFilesChanged?(files: string[]): void;
    onRootsChanged?(roots: string[]): void;
    onViewOrderChanged?(viewIds: string[]): void;
}

export interface OutputPanePlugin extends SidebarPlugin {
    navigationLines(): string[];
    detailLines(limit?: number): string[];
    scroll(): number;
    setScroll(value: number): void;
    handlePaneKey(ch: string, key: any, config: Config, pageSize: number): SidebarCommand[] | null;
    handlePaneClick?(row: number): void;
}

export interface PaletteExecutionPlugin extends SidebarPlugin {
    executeByIndex(index: number, config: Config): SidebarCommand[];
}

export interface WorkspaceShortcutPickerPlugin extends SidebarPlugin {
    beginWorkspaceShortcutSave(browserRoot: string, defaultFileName: string): Promise<void> | void;
    beginWorkspaceShortcutOpen(browserRoot: string): Promise<void> | void;
    beginExternalFilePicker?(browserRoot: string): Promise<void> | void;
    beginExternalFolderPicker?(browserRoot: string): Promise<void> | void;
    removeSelectedExternalEntry?(): Promise<SidebarCommand[]> | SidebarCommand[];
    completeWorkspaceShortcutSave?(savedPath: string): Promise<void> | void;
    failWorkspaceShortcutSave?(message: string): Promise<void> | void;
}

export function isOutputPanePlugin(plugin: SidebarPlugin | null): plugin is OutputPanePlugin {
    return Boolean(
        plugin
        && typeof plugin.navigationLines === 'function'
        && typeof plugin.detailLines === 'function'
        && typeof plugin.scroll === 'function'
        && typeof plugin.setScroll === 'function'
        && typeof plugin.handlePaneKey === 'function'
    );
}

export function isPaletteExecutionPlugin(plugin: SidebarPlugin | null): plugin is PaletteExecutionPlugin {
    return Boolean(plugin && typeof plugin.executeByIndex === 'function');
}

export function isWorkspaceShortcutPickerPlugin(plugin: SidebarPlugin | null): plugin is WorkspaceShortcutPickerPlugin {
    return Boolean(
        plugin
        && typeof (plugin as WorkspaceShortcutPickerPlugin).beginWorkspaceShortcutSave === 'function'
        && typeof (plugin as WorkspaceShortcutPickerPlugin).beginWorkspaceShortcutOpen === 'function'
    );
}

export class SidebarHost {
    private views: Map<string, SidebarPlugin> = new Map();
    private activeViewId: string = '';
    private openFiles: Set<string> = new Set();
    private workspaceRoots: string[] = [];

    registerPlugin(plugin: SidebarPlugin) {
        this.views.set(plugin.id, plugin);
        if (!this.activeViewId) this.activeViewId = plugin.id;
        ensureSidebarWorkerStats(plugin.id, plugin.label);
        plugin.onOpenFilesChanged?.(this.openFilePaths());
        plugin.onRootsChanged?.([...this.workspaceRoots]);
        this.notifyViewOrderChanged();
    }

    getActiveView(): SidebarPlugin | null {
        return this.views.get(this.activeViewId) || null;
    }

    getActiveViewId(): string {
        return this.activeViewId;
    }

    getPlugin(id: string): SidebarPlugin | null {
        return this.views.get(id) || null;
    }

    activateView(id: string) {
        if (this.views.has(id)) {
            this.activeViewId = id;
            const view = this.getActiveView();
            return view ? recordSidebarRequest(view.id, 'on_activated', () => view.onActivated?.() || []) : [];
        }
        return [];
    }

    getAllPluginIds(): string[] {
        return Array.from(this.views.keys());
    }

    async waitForView(id: string): Promise<void> {
        await this.views.get(id)?.waitUntilReady?.();
    }

    renderActiveLines(innerWidth: number, viewportHeight?: number): string[] {
        const view = this.getActiveView();
        return view ? recordSidebarRequest(view.id, 'render_lines', () => view.renderLines(innerWidth, viewportHeight)) : [];
    }

    async handleActiveKey(ch: string, key: any, config: Config): Promise<SidebarCommand[]> {
        const view = this.getActiveView();
        return view
            ? recordSidebarRequestAsync(view.id, 'handle_key', async () => await Promise.resolve(view.handleKey(ch, key, config)))
            : [];
    }

    persistedPluginState(): Record<string, unknown> {
        return Array.from(this.views.entries()).reduce<Record<string, unknown>>((state, [id, plugin]) => {
            state[id] = plugin.persistState();
            return state;
        }, {});
    }

    trackOpenFile(filePath: string, addToOpenEditors: boolean): void {
        if (!addToOpenEditors) {
            return;
        }

        this.openFiles.add(filePath);
        const files = this.openFilePaths();
        for (const plugin of this.views.values()) {
            plugin.onOpenFilesChanged?.(files);
        }
    }

    hasOpenFile(filePath: string): boolean {
        return this.openFiles.has(filePath);
    }

    openFilePaths(): string[] {
        return Array.from(this.openFiles);
    }

    clearOpenFiles(): void {
        this.openFiles.clear();
        const files = this.openFilePaths();
        for (const plugin of this.views.values()) {
            plugin.onOpenFilesChanged?.(files);
        }
    }

    setWorkspaceRoots(roots: string[], notifyPlugins: boolean = true): void {
        this.workspaceRoots = [...roots];
        if (!notifyPlugins) {
            return;
        }

        for (const plugin of this.views.values()) {
            plugin.onRootsChanged?.([...this.workspaceRoots]);
        }
    }

    getWorkspaceRoots(): string[] {
        return [...this.workspaceRoots];
    }

    reset(cwd: string): void {
        for (const plugin of this.views.values()) {
            plugin.restoreState(cwd, undefined);
        }
        this.activeViewId = this.getAllPluginIds()[0] || '';
        this.openFiles.clear();
        this.setWorkspaceRoots([cwd]);
    }

    private notifyViewOrderChanged(): void {
        const viewIds = this.getAllPluginIds();
        for (const plugin of this.views.values()) {
            plugin.onViewOrderChanged?.(viewIds);
        }
    }
}
