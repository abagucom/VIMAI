import blessed from 'blessed';
import * as path from 'path';
import * as os from 'node:os';
import fs from 'fs-extra';
import { Config, ConfigManager } from '../app/app-entry/config.js';
import { Pane, PaneId, PaneManager, PANE_HEIGHT_RESIZE_STEP, PANE_WIDTH_RESIZE_STEP } from '../system-panes/pane.js';
import { PtyManager } from '../session-pty/pty.manager.js';
import { clearPluginLog, SidebarCommand, SidebarHost } from '../plugins-tool-read/plugins.js';
import { PersistedState, StateManager } from '../system-telemetry/state.js';
import { PaneBoxElement, PtySession, resolveStartupCommands } from '../app-layout/navigation-utils.js';
import { PaneBoxManager } from '../app-layout/pane-box-manager.js';
import { PaneSessionManager } from './pane-session-manager.js';
import { WorkspaceHandler } from '../app-actions/workspace-handler.js';
import { Rect, SplitDirection } from '../system-layout/layout.js';
import { PackageManager } from '../plugins-manager/package-manager.js';
import { loadSkills, loadPromptTemplates } from '../plugins-tool-view/index.js';
import { processSwapFiles } from '../utils/fs/swap-file.js';
import { NeovimService } from '../session-jobs/neovim.service.js';
import { BuiltinPluginLoader } from '../plugins-loader/builtin-plugin-loader.js';
import { EventManager } from '../app/events-extra/event.manager.js';

export class VimaiSettingsAdapter {
    constructor(private config: Config) {}
    getGlobalSettings() { return { packages: this.config.packages as any[], extensions: [], skills: [], prompts: [], themes: [] }; }
    getProjectSettings() { return { packages: [], extensions: [], skills: [], prompts: [], themes: [] }; }
    setPackages(_packages: any[]) {}
    setProjectPackages(_packages: any[]) {}
    getNpmCommand() { return "npm"; }
}

export interface AppServicesHost {
    screen: blessed.Widgets.Screen;
    sidebarNav: blessed.Widgets.ListElement;
    sidebar: blessed.Widgets.ListElement;
    statusBar: blessed.Widgets.BoxElement;
    helpBox: blessed.Widgets.BoxElement;
    ptyManager: PtyManager;
    paneManager: PaneManager;
    sidebarHost: SidebarHost;
    paneBoxes: Map<PaneId, PaneBoxElement>;
    panePtys: Map<PaneId, PtySession>;
    shellFallbackPaneIds: Set<PaneId>;
    isHelpVisible: () => boolean;
    getSidebarWidthRatio: () => number;
    setSidebarWidthRatio: (r: number) => void;
    computeContentArea: () => Rect;
    refreshSidebar: () => void;
    getLaunchCwd: () => string;
    setLaunchCwd: (cwd: string) => void;
    getCwd: () => string;
    setCwd: (cwd: string) => void;
    setDefaultWorkspaceRoot: (root: string) => void;
    getConfig: () => Config | null;
    getStartupCommands: () => { primary: string; secondary: string };
    getWorkspaceShortcutPath: () => string | null;
    setWorkspaceShortcutPath: (path: string | null) => void;
    getPendingWorkspaceShortcutState: () => PersistedState | null;
    setPendingWorkspaceShortcutState: (state: PersistedState | null) => void;
    setInitialState: (state: PersistedState) => void;
    buildPersistedState: () => PersistedState;
    setStatusNotice: (msg: string, isError?: boolean) => void;
    applySidebarCommands: (cmds: SidebarCommand[]) => Promise<void>;
    initializePaneRuntime: (state: PersistedState) => void;
}

export function createAppServices(host: AppServicesHost) {
    let sessionManagerRef: PaneSessionManager;
    let boxManagerRef: PaneBoxManager;

    boxManagerRef = new PaneBoxManager({
        screen: host.screen,
        paneManager: host.paneManager,
        sidebarHost: host.sidebarHost,
        sidebarNav: host.sidebarNav,
        sidebar: host.sidebar,
        helpBox: host.helpBox,
        paneBoxes: host.paneBoxes,
        panePtys: host.panePtys,
        isHelpVisible: host.isHelpVisible,
        getSidebarWidthRatio: host.getSidebarWidthRatio,
        setSidebarWidthRatio: host.setSidebarWidthRatio,
        computeContentArea: host.computeContentArea,
        startPaneSession: (p: Pane) => sessionManagerRef.startPaneSession(p),
        disposePaneSession: (id: PaneId) => sessionManagerRef.disposePaneSession(id),
        refreshSidebar: host.refreshSidebar,
    });

    sessionManagerRef = new PaneSessionManager({
        ptyManager: host.ptyManager,
        paneManager: host.paneManager,
        sidebarHost: host.sidebarHost,
        screen: host.screen,
        helpBox: host.helpBox,
        paneBoxes: host.paneBoxes,
        panePtys: host.panePtys,
        shellFallbackPaneIds: host.shellFallbackPaneIds,
        getLaunchCwd: host.getLaunchCwd,
        getConfig: host.getConfig,
        getStartupCommands: host.getStartupCommands,
        isHelpVisible: host.isHelpVisible,
        ensurePaneBox: (p: Pane) => boxManagerRef.ensurePaneBox(p),
        appendPaneOutput: (b: PaneBoxElement, d: string) => boxManagerRef.appendPaneOutput(b, d),
        syncPaneLayout: (f: boolean) => boxManagerRef.syncPaneLayout(f),
        refreshSidebar: host.refreshSidebar,
    });

    const workspaceHandler = new WorkspaceHandler({
        sidebarHost: host.sidebarHost,
        sidebar: host.sidebar,
        getConfig: host.getConfig,
        getCwd: host.getCwd,
        setCwd: host.setCwd,
        getLaunchCwd: host.getLaunchCwd,
        setLaunchCwd: host.setLaunchCwd,
        setDefaultWorkspaceRoot: host.setDefaultWorkspaceRoot,
        getWorkspaceShortcutPath: host.getWorkspaceShortcutPath,
        setWorkspaceShortcutPath: host.setWorkspaceShortcutPath,
        getPendingWorkspaceShortcutState: host.getPendingWorkspaceShortcutState,
        setPendingWorkspaceShortcutState: host.setPendingWorkspaceShortcutState,
        setInitialState: host.setInitialState,
        buildPersistedState: host.buildPersistedState,
        setStatusNotice: host.setStatusNotice,
        applySidebarCommands: host.applySidebarCommands,
        refreshSidebar: host.refreshSidebar,
        disposeAllPaneSessions: () => sessionManagerRef.disposeAllPaneSessions(),
        resetSidebarLayoutState: () => boxManagerRef.resetSidebarLayoutState(),
        initializePaneRuntime: host.initializePaneRuntime,
    });

    return {
        boxManager: boxManagerRef,
        sessionManager: sessionManagerRef,
        workspaceHandler,
    };
}

export async function bootAppRuntime(app: any, builtinPluginIds: (exts?: string[]) => Promise<string[]>): Promise<void> {
    const config = await ConfigManager.load(path.join(app.cwd, 'vimai.toml'));
    app.config = config;
    app.shouldPersistState = config.state.load_state_file;
    const persistedState = config.state.load_state_file ? await StateManager.load(app.cwd) : StateManager.defaultState();
    app.initialState = persistedState;

    const targetDefaultPath = config.workspace?.default_path || config.git.default_path;
    const launchCwd = (targetDefaultPath && (await fs.pathExists(path.resolve(app.cwd, targetDefaultPath)))) ? path.resolve(app.cwd, targetDefaultPath) : app.cwd;
    app.launchCwd = launchCwd;
    app.defaultWorkspaceRoot = launchCwd;
    app.sidebarHost.setWorkspaceRoots([launchCwd]);

    processSwapFiles('', config.explorer.swap_file_action ?? 'delete', launchCwd);
    await NeovimService.ensureRuntime(launchCwd, { ...config.neovim, swap_file_action: config.explorer.swap_file_action });

    const pm = new PackageManager({ cwd: app.cwd, agentDir: path.join(os.homedir(), '.vimai'), settingsManager: new VimaiSettingsAdapter(config) as any });
    const resolvedPaths = await pm.resolve();
    const loadedSkills: any = await (loadSkills as any)({ cwd: app.cwd, agentDir: path.join(os.homedir(), '.vimai'), skillPaths: resolvedPaths.skills.map((s: any) => s.path), includeDefaults: true });
    const loadedPrompts: any = await (loadPromptTemplates as any)({ agentDir: "", promptPaths: [], includeDefaults: true, cwd: app.cwd });

    const extPaths = resolvedPaths.extensions.map((e: any) => e.path);
    for (const id of await builtinPluginIds(extPaths)) clearPluginLog(id);
    const { plugins, errors } = await BuiltinPluginLoader.loadPlugins({ workspaceRoot: launchCwd, config, skills: loadedSkills.skills, promptTemplates: loadedPrompts.promptTemplates, requestRender: () => app.refreshSidebar() }, undefined, extPaths);
    app.builtinPluginLoadErrors = errors.map((error: any) => `Builtin plugin failed: ${error}`);
    for (const plugin of plugins) {
        plugin.restoreState(launchCwd, persistedState.sidebar_plugin_state[plugin.id]);
        app.sidebarHost.registerPlugin(plugin);
    }

    const startupCommands = resolveStartupCommands(config.commands, persistedState.pane_commands, persistedState.layout);
    app.startupCommands = {
        primary: NeovimService.rewriteCommandForWorkspace(launchCwd, config.neovim, startupCommands.primary),
        secondary: startupCommands.secondary ? NeovimService.rewriteCommandForWorkspace(launchCwd, config.neovim, startupCommands.secondary) : '',
    };

    const initialViewId = app.workspaceHandler.resolveRestoredSidebarViewId(persistedState.sidebar_active_view || '');
    const activationCommands = app.sidebarHost.activateView(initialViewId);
    await app.sidebarHost.waitForView(initialViewId);
    app.refreshSidebar();
    await app.applySidebarCommands(activationCommands);

    for (const [name, pluginCommand] of Object.entries(config.plugins)) {
        if (typeof pluginCommand === 'string') {
            try { app.pluginManager.startPlugin(name, pluginCommand); } catch {}
        }
    }

    app.initializePaneRuntime(persistedState);

    EventManager.setup(
        app.screen, app.sidebarNav, app.sidebar, app.sidebarHost, config,
        () => app.panePtys.get(app.paneManager.getActivePaneId()) ?? null,
        () => !app.helpVisible,
        async (commands: any) => app.applySidebarCommands(commands),
        () => app.refreshSidebar(),
        {
            onQuit: async () => app.shutdown(),
            onToggleHelp: () => app.toggleHelp(),
            onSaveWorkspace: async () => app.workspaceHandler.saveWorkspace(),
            onSplitVertical: () => app.boxManager.splitFocusedPane(SplitDirection.Vertical),
            onSplitHorizontal: () => app.boxManager.splitFocusedPane(SplitDirection.Horizontal),
            onNewTab: () => app.boxManager.addTabToFocusedPane(),
            onFocusNext: () => app.boxManager.focusNextPane(),
            onFocusPrevious: () => app.boxManager.focusPreviousPane(),
            onClosePane: () => app.boxManager.closeFocusedPane(),
            onResetLayout: () => app.resetPaneRuntime(),
            onResizeWidthIncrease: () => app.boxManager.resizeFocusedPaneWidth(PANE_WIDTH_RESIZE_STEP),
            onResizeWidthDecrease: () => app.boxManager.resizeFocusedPaneWidth(-PANE_WIDTH_RESIZE_STEP),
            onResizeHeightIncrease: () => app.boxManager.resizeFocusedPaneHeight(PANE_HEIGHT_RESIZE_STEP),
            onResizeHeightDecrease: () => app.boxManager.resizeFocusedPaneHeight(-PANE_HEIGHT_RESIZE_STEP),
            onOpenFile: async () => app.workspaceHandler.openExternalFilePicker(),
            onNewFile: async () => app.workspaceHandler.startNewFileCreation(),
        },
        () => app.sessionManager.scheduleExplorerRefreshFromEditor(app.paneManager.getActivePane()),
    );

    app.screen.on('resize', () => { app.boxManager.syncPaneLayout(false); app.refreshSidebar(); });
    app.screen.render();
}
