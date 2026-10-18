import blessed from 'blessed';
import { Config } from '../app/app-entry/config.js';
import { PersistedState } from '../system-telemetry/state.js';
import {
    isWorkspaceShortcutPickerPlugin,
    SidebarCommand,
    SidebarHost,
    WorkspaceShortcutPickerPlugin,
} from '../plugins-tool-read/plugins.js';
import { WorkspaceShortcutManager } from '../system-shortcuts/workspace-shortcut.js';
import {
    EXPLORER_PLUGIN_ID,
    EXTERNAL_PICKER_UNAVAILABLE_MESSAGE,
    EXTERNAL_REMOVE_UNAVAILABLE_MESSAGE,
    resolveInitialSidebarView,
    WORKSPACE_OPEN_FAILED_PREFIX,
    WORKSPACE_OPENED_PREFIX,
    WORKSPACE_PICKER_UNAVAILABLE_MESSAGE,
    WORKSPACE_SAVE_FAILED_PREFIX,
    WORKSPACE_SAVED_PREFIX,
} from '../app-layout/navigation-utils.js';
import { formatWorkspaceCommandError, resolveWorkspaceBrowserRoot } from './command-executor.js';

export interface WorkspaceHandlerContext {
    sidebarHost: SidebarHost;
    sidebar: blessed.Widgets.ListElement;
    getConfig: () => Config | null;
    getCwd: () => string;
    setCwd: (cwd: string) => void;
    getLaunchCwd: () => string;
    setLaunchCwd: (cwd: string) => void;
    setDefaultWorkspaceRoot: (root: string) => void;
    getWorkspaceShortcutPath: () => string | null;
    setWorkspaceShortcutPath: (path: string | null) => void;
    getPendingWorkspaceShortcutState: () => PersistedState | null;
    setPendingWorkspaceShortcutState: (state: PersistedState | null) => void;
    setInitialState: (state: PersistedState) => void;
    buildPersistedState: () => PersistedState;
    setStatusNotice: (msg: string, isError?: boolean) => void;
    applySidebarCommands: (commands: SidebarCommand[]) => Promise<void>;
    refreshSidebar: () => void;
    disposeAllPaneSessions: () => void;
    resetSidebarLayoutState: () => void;
    initializePaneRuntime: (state: PersistedState) => void;
}

export class WorkspaceHandler {
    constructor(private ctx: WorkspaceHandlerContext) {}

    getWorkspaceShortcutPicker(): WorkspaceShortcutPickerPlugin | null {
        const picker = this.ctx.sidebarHost.getPlugin(EXPLORER_PLUGIN_ID);
        return isWorkspaceShortcutPickerPlugin(picker) ? picker : null;
    }

    async activateWorkspacePicker(): Promise<WorkspaceShortcutPickerPlugin | null> {
        const picker = this.getWorkspaceShortcutPicker();
        if (!picker) {
            return null;
        }

        const activationCommands = this.ctx.sidebarHost.activateView(EXPLORER_PLUGIN_ID);
        await this.ctx.sidebarHost.waitForView(EXPLORER_PLUGIN_ID);
        await this.ctx.applySidebarCommands(activationCommands);
        return picker;
    }

    async saveWorkspace(): Promise<void> {
        if (!this.ctx.getConfig()) {
            return;
        }

        this.ctx.setPendingWorkspaceShortcutState(this.ctx.buildPersistedState());
        const picker = await this.activateWorkspacePicker();
        if (!picker) {
            this.ctx.setPendingWorkspaceShortcutState(null);
            this.ctx.setStatusNotice(WORKSPACE_PICKER_UNAVAILABLE_MESSAGE, true);
            return;
        }

        const config = this.ctx.getConfig();
        const browserRoot = await resolveWorkspaceBrowserRoot(this.ctx.getLaunchCwd() || this.ctx.getCwd(), config?.workspace.base_path);
        await picker.beginWorkspaceShortcutSave(
            browserRoot,
            WorkspaceShortcutManager.defaultFileName(this.ctx.getLaunchCwd() || this.ctx.getCwd(), this.ctx.getWorkspaceShortcutPath()),
        );

        this.ctx.sidebar.focus();
        this.ctx.refreshSidebar();
    }

    async openWorkspacePicker(): Promise<void> {
        const picker = await this.activateWorkspacePicker();
        if (!picker) {
            this.ctx.setStatusNotice(WORKSPACE_PICKER_UNAVAILABLE_MESSAGE, true);
            return;
        }

        const config = this.ctx.getConfig();
        const browserRoot = await resolveWorkspaceBrowserRoot(this.ctx.getLaunchCwd() || this.ctx.getCwd(), config?.workspace.base_path);
        await picker.beginWorkspaceShortcutOpen(browserRoot);
        this.ctx.sidebar.focus();
        this.ctx.refreshSidebar();
    }

    async openExternalFilePicker(): Promise<void> {
        const picker = await this.activateWorkspacePicker();
        if (!picker?.beginExternalFilePicker) {
            this.ctx.setStatusNotice(EXTERNAL_PICKER_UNAVAILABLE_MESSAGE, true);
            return;
        }

        const config = this.ctx.getConfig();
        const browserRoot = await resolveWorkspaceBrowserRoot(this.ctx.getLaunchCwd() || this.ctx.getCwd(), config?.workspace.base_path);
        await picker.beginExternalFilePicker(browserRoot);
        this.ctx.sidebar.focus();
        this.ctx.refreshSidebar();
    }

    async openExternalFolderPicker(): Promise<void> {
        const picker = await this.activateWorkspacePicker();
        if (!picker?.beginExternalFolderPicker) {
            this.ctx.setStatusNotice(EXTERNAL_PICKER_UNAVAILABLE_MESSAGE, true);
            return;
        }

        const config = this.ctx.getConfig();
        const browserRoot = await resolveWorkspaceBrowserRoot(this.ctx.getLaunchCwd() || this.ctx.getCwd(), config?.workspace.base_path);
        await picker.beginExternalFolderPicker(browserRoot);
        this.ctx.sidebar.focus();
        this.ctx.refreshSidebar();
    }

    async removeExternalEntry(): Promise<void> {
        const picker = await this.activateWorkspacePicker();
        if (!picker?.removeSelectedExternalEntry) {
            this.ctx.setStatusNotice(EXTERNAL_REMOVE_UNAVAILABLE_MESSAGE, true);
            return;
        }

        await this.ctx.applySidebarCommands(await Promise.resolve(picker.removeSelectedExternalEntry()));
        this.ctx.sidebar.focus();
        this.ctx.refreshSidebar();
    }

    async startNewFileCreation(): Promise<void> {
        const activationCommands = this.ctx.sidebarHost.activateView(EXPLORER_PLUGIN_ID);
        await this.ctx.sidebarHost.waitForView(EXPLORER_PLUGIN_ID);
        await this.ctx.applySidebarCommands(activationCommands);
        const explorer = this.ctx.sidebarHost.getPlugin(EXPLORER_PLUGIN_ID) as any;
        if (typeof explorer?.beginCreateFile === 'function') {
            explorer.beginCreateFile();
        }
        this.ctx.sidebar.focus();
        this.ctx.refreshSidebar();
    }

    async saveWorkspaceFile(filePath: string): Promise<void> {
        const state = this.ctx.getPendingWorkspaceShortcutState() ?? this.ctx.buildPersistedState();
        const picker = this.getWorkspaceShortcutPicker();

        try {
            const savedPath = await WorkspaceShortcutManager.save(filePath, this.ctx.getLaunchCwd() || this.ctx.getCwd(), state);
            this.ctx.setWorkspaceShortcutPath(savedPath);
            this.ctx.setPendingWorkspaceShortcutState(null);
            await picker?.completeWorkspaceShortcutSave?.(savedPath);
            this.ctx.setStatusNotice(`${WORKSPACE_SAVED_PREFIX} ${savedPath}.`);
        } catch (error) {
            const errorMessage = formatWorkspaceCommandError(WORKSPACE_SAVE_FAILED_PREFIX, error);
            await picker?.failWorkspaceShortcutSave?.(errorMessage);
            this.ctx.setStatusNotice(errorMessage, true);
        }
    }

    async openWorkspaceFile(filePath: string): Promise<void> {
        try {
            const workspaceShortcut = await WorkspaceShortcutManager.load(filePath);
            await this.restoreWorkspace(workspaceShortcut.workspaceRoot, workspaceShortcut.state);
            this.ctx.setWorkspaceShortcutPath(workspaceShortcut.filePath);
            this.ctx.setPendingWorkspaceShortcutState(null);
            this.ctx.setStatusNotice(`${WORKSPACE_OPENED_PREFIX} ${workspaceShortcut.filePath}.`);
        } catch (error) {
            this.ctx.setStatusNotice(formatWorkspaceCommandError(WORKSPACE_OPEN_FAILED_PREFIX, error), true);
        }
    }

    async restoreWorkspace(workspaceRoot: string, state: PersistedState): Promise<void> {
        if (!this.ctx.getConfig()) {
            return;
        }

        this.ctx.disposeAllPaneSessions();
        this.ctx.resetSidebarLayoutState();
        this.ctx.sidebarHost.clearOpenFiles();
        this.ctx.setInitialState(state);
        this.ctx.setCwd(workspaceRoot);
        this.ctx.setLaunchCwd(workspaceRoot);
        this.ctx.setDefaultWorkspaceRoot(workspaceRoot);
        this.ctx.sidebarHost.setWorkspaceRoots([workspaceRoot], false);

        for (const pluginId of this.ctx.sidebarHost.getAllPluginIds()) {
            const plugin = this.ctx.sidebarHost.getPlugin(pluginId);
            plugin?.restoreState(workspaceRoot, state.sidebar_plugin_state[pluginId]);
        }

        const viewId = this.resolveRestoredSidebarViewId(state.sidebar_active_view || '');
        const activationCommands = viewId ? this.ctx.sidebarHost.activateView(viewId) : [];
        if (viewId) {
            await this.ctx.sidebarHost.waitForView(viewId);
        }

        this.ctx.initializePaneRuntime(state);
        await this.ctx.applySidebarCommands(activationCommands);
        this.ctx.refreshSidebar();
    }

    resolveRestoredSidebarViewId(persistedView: string): string {
        const config = this.ctx.getConfig();
        if (!config) {
            return this.ctx.sidebarHost.getAllPluginIds()[0] || '';
        }

        const preferredViewId = resolveInitialSidebarView(config.commands, persistedView);
        if (this.ctx.sidebarHost.getPlugin(preferredViewId)) {
            return preferredViewId;
        }

        if (this.ctx.sidebarHost.getPlugin(config.commands.pane1_left)) {
            return config.commands.pane1_left;
        }

        if (this.ctx.sidebarHost.getPlugin(config.commands.sidebar_default)) {
            return config.commands.sidebar_default;
        }

        return this.ctx.sidebarHost.getAllPluginIds()[0] || '';
    }
}
