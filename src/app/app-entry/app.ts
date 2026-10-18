import blessed from 'blessed';
import path from 'path';
import { Config } from './config.ts';
import { BuiltinPluginLoader } from '../../plugins-loader/builtin-plugin-loader.js';
import { PluginManager } from '../../plugins-manager/plugin.manager.js';
import { PersistedState, StateManager } from '../../system-telemetry/state.js';
import { PtyManager } from '../../session-pty/pty.manager.js';
import { SidebarCommand, SidebarHost } from '../../plugins-tool-read/plugins.js';
import { PRIMARY_PANE_ID, Pane, PaneId, PaneManager, PaneStartupCommands } from '../../system-panes/pane.js';
import { AppRenderer } from '../events/rendering.js';
import { SIDEBAR_NAV_HEADER_OFFSET } from '../events/event-types.js';

import {
    COMMAND_PALETTE_PLUGIN_ID, DEFAULT_BUILTIN_PLUGIN_IDS, FocusTarget, MIN_SIDEBAR_WIDTH,
    PaneBoxElement, PtySession, SIDEBAR_FOCUS_TARGET, SIDEBAR_NAV_ICONS, SIDEBAR_WIDTH_RATIO, STATUS_BAR_SEGMENT_SEPARATOR,
    SidebarListElement, buildFocusTargets, buildSidebarNavigationLines, buildSidebarPanelLabel,
    layoutHeight, normalizeFocusedPaneId, normalizePaneCommandState, resolveInitialSidebarView,
    resolveOpenTargetPaneId, resolveRelativeFocusTarget, resolveSidebarNavIcon, resolveStartupCommands,
} from '../../app-layout/navigation-utils.js';
import { buildShortcutHelpLines, buildStatusBarContent } from '../../app-layout/shortcut-help.js';
import { buildPaneLabel, computeAppContentArea, toNumber } from '../../app-layout/pane-layout.js';
import { PaneBoxManager } from '../../app-layout/pane-box-manager.js';
import { PaneSessionManager } from '../../app-session/pane-session-manager.js';
import { WorkspaceHandler } from '../../app-actions/workspace-handler.js';
import { executeSidebarCommands } from '../../app-actions/command-executor.js';
import { bootAppRuntime, createAppServices } from '../../app-session/app-services.js';

export { SIDEBAR_NAV_ICONS };

export class VimaiApp {
    screen: blessed.Widgets.Screen;
    sidebarNav: blessed.Widgets.ListElement;
    sidebar: blessed.Widgets.ListElement;
    statusBar: blessed.Widgets.BoxElement;
    helpBox: blessed.Widgets.BoxElement;
    ptyManager = new PtyManager();
    pluginManager = new PluginManager();
    sidebarHost = new SidebarHost();
    paneManager = new PaneManager();
    paneBoxes: Map<PaneId, PaneBoxElement> = new Map();
    panePtys: Map<PaneId, PtySession> = new Map();
    config: Config | null = null;
    cwd: string;
    launchCwd: string;
    defaultWorkspaceRoot: string;
    startupCommands: PaneStartupCommands = { primary: '', secondary: '' };
    shouldPersistState = false;
    helpVisible = false;
    focusTargetBeforeHelp: 'pane' | 'sidebar' | 'sidebarNav' = 'pane';
    initialState: PersistedState = StateManager.defaultState();
    builtinPluginLoadErrors: string[] = [];
    syncingSidebarNav = false;
    shellFallbackPaneIds: Set<PaneId> = new Set();
    pendingWorkspaceShortcutState: PersistedState | null = null;
    workspaceShortcutPath: string | null = null;
    statusBarNotice = '';
    sidebarWidthRatio = SIDEBAR_WIDTH_RATIO;
    navClockTimer: NodeJS.Timeout | null = null;
    lastNavViewId = '';
    private activeViewSequence = 0;
    boxManager: PaneBoxManager;
    sessionManager: PaneSessionManager;
    workspaceHandler: WorkspaceHandler;

    constructor(cwd: string) {
        this.cwd = cwd;
        this.launchCwd = cwd;
        this.defaultWorkspaceRoot = cwd;
        this.screen = AppRenderer.createScreen();
        this.sidebarNav = AppRenderer.createSidebarNav(this.screen);
        this.sidebar = AppRenderer.createSidebar(this.screen);
        this.statusBar = AppRenderer.createStatusBar(this.screen);
        this.helpBox = AppRenderer.createHelpBox(this.screen);

        const services = createAppServices({
            screen: this.screen, sidebarNav: this.sidebarNav, sidebar: this.sidebar, statusBar: this.statusBar,
            helpBox: this.helpBox, ptyManager: this.ptyManager, paneManager: this.paneManager, sidebarHost: this.sidebarHost,
            paneBoxes: this.paneBoxes, panePtys: this.panePtys, shellFallbackPaneIds: this.shellFallbackPaneIds,
            isHelpVisible: () => this.helpVisible, getSidebarWidthRatio: () => this.sidebarWidthRatio,
            setSidebarWidthRatio: (r) => { this.sidebarWidthRatio = r; },
            computeContentArea: () => this.contentArea(), refreshSidebar: () => this.refreshSidebar(),
            getLaunchCwd: () => this.launchCwd, setLaunchCwd: (l) => { this.launchCwd = l; },
            getCwd: () => this.cwd, setCwd: (c) => { this.cwd = c; },
            setDefaultWorkspaceRoot: (r) => { this.defaultWorkspaceRoot = r; },
            getConfig: () => this.config, getStartupCommands: () => this.startupCommands,
            getWorkspaceShortcutPath: () => this.workspaceShortcutPath,
            setWorkspaceShortcutPath: (p) => { this.workspaceShortcutPath = p; },
            getPendingWorkspaceShortcutState: () => this.pendingWorkspaceShortcutState,
            setPendingWorkspaceShortcutState: (s) => { this.pendingWorkspaceShortcutState = s; },
            setInitialState: (s) => { this.initialState = s; }, buildPersistedState: () => this.buildPersistedState(),
            setStatusNotice: (msg, err) => this.setStatusNotice(msg, err),
            applySidebarCommands: async (cmds) => this.applySidebarCommands(cmds),
            initializePaneRuntime: (state) => this.initializePaneRuntime(state),
        });
        this.boxManager = services.boxManager;
        this.sessionManager = services.sessionManager;
        this.workspaceHandler = services.workspaceHandler;

        this.sidebarNav.on('select item', (_item, index) => { if (!this.syncingSidebarNav) void this.activateSidebarViewAt(index); });
        this.sidebarNav.on('click', () => { this.sidebarNav.focus(); this.refreshFocusStyles(); });
        this.sidebar.on('click', () => { this.sidebar.focus(); this.refreshFocusStyles(); this.screen.render(); });
        this.helpBox.on('keypress', (_ch, key) => { if (key.name === 'enter' || key.name === 'escape') this.toggleHelp(false); });
        this.helpBox.on('click', () => { this.toggleHelp(false); });
        this.sidebar.focus();
    }

    static async builtinPluginIds(exts: string[] = []): Promise<string[]> {
        const ids = await BuiltinPluginLoader.discoverPluginIds(undefined, exts);
        return ids.length > 0 ? ids : DEFAULT_BUILTIN_PLUGIN_IDS;
    }
    static resolveStartupCommands = resolveStartupCommands;
    static normalizePaneCommandState = normalizePaneCommandState;
    static normalizeFocusedPaneId = normalizeFocusedPaneId;
    static resolveOpenTargetPaneId = resolveOpenTargetPaneId;
    static resolveSidebarNavIcon = resolveSidebarNavIcon;
    static buildSidebarNavigationLines = buildSidebarNavigationLines;
    static buildSidebarPanelLabel = buildSidebarPanelLabel;
    static buildFocusTargets = buildFocusTargets;
    static resolveRelativeFocusTarget = resolveRelativeFocusTarget;
    static resolveInitialSidebarView = resolveInitialSidebarView;
    static buildShortcutHelpLines = buildShortcutHelpLines;
    static buildStatusBarContent = buildStatusBarContent;
    static layoutHeight = layoutHeight;

    buildPaneLabel(pane: Pane, isFocused = false) { return buildPaneLabel(pane, isFocused); }
    buildFocusTargets() { return this.boxManager.buildFocusTargetsList(); }
    focusTarget(t: FocusTarget) { this.boxManager.focusTarget(t); }
    focusNav() { this.boxManager.focusTarget(SIDEBAR_FOCUS_TARGET); }
    focusNextPane() { this.boxManager.focusNextPane(); }
    focusPreviousPane() { this.boxManager.focusPreviousPane(); }
    isEditorFocused() { return this.boxManager.isEditorFocused(); }
    isEditorAtStartOfLine() { return this.boxManager.isEditorAtStartOfLine(); }
    refreshFocusStyles() { this.boxManager.refreshFocusStyles(); }
    syncPaneLayout(focus = false) { this.boxManager.syncPaneLayout(focus); }
    splitFocusedPane(direction: any) { this.boxManager.splitFocusedPane(direction); }
    addTabToFocusedPane() { this.boxManager.addTabToFocusedPane(); }
    closeFocusedPane() { this.boxManager.closeFocusedPane(); }
    resizeFocusedPaneWidth(step: number) { this.boxManager.resizeFocusedPaneWidth(step); }
    resizeFocusedPaneHeight(step: number) { this.boxManager.resizeFocusedPaneHeight(step); }
    contentArea() { return computeAppContentArea(this.screen, this.sidebarNav, this.sidebar, this.statusBar, this.sidebarWidthRatio); }

    refreshSidebar() {
        this.contentArea();
        const viewIds = this.sidebarHost.getAllPluginIds();
        const activeViewId = this.sidebarHost.getActiveViewId();
        const navWidth = Math.max(1, toNumber(this.sidebarNav.width, MIN_SIDEBAR_WIDTH) - 2);
        if (this.lastNavViewId !== activeViewId) {
            this.lastNavViewId = activeViewId;
            this.syncingSidebarNav = true;
            const navLines = buildSidebarNavigationLines(viewIds, activeViewId, navWidth);
            this.sidebarNav.setItems(navLines.map(line => navWidth > line.length ? line.padEnd(navWidth, ' ') : line));
            this.sidebarNav.select(SIDEBAR_NAV_HEADER_OFFSET + Math.max(0, viewIds.indexOf(activeViewId)));
            this.syncingSidebarNav = false;
        }

        const plugin = this.sidebarHost.getActiveView();
        if (plugin) {
            const sidebar = this.sidebar as SidebarListElement;
            sidebar.vimaiSyncingSelection = true;
            this.sidebar.setItems(this.sidebarHost.renderActiveLines(Math.max(1, toNumber(this.sidebar.width, MIN_SIDEBAR_WIDTH) - 2), Math.max(1, toNumber(this.sidebar.height, 4) - 2)));
            this.sidebar.select(plugin.selectedIndex?.() ?? 0);
            sidebar.vimaiSyncingSelection = false;
        }
        this.refreshStatusBar();
        this.refreshFocusStyles();
        if (this.helpVisible) this.helpBox.setFront();
        this.screen.render();
    }

    async activateSidebarViewAt(index: number): Promise<void> {
        const seq = ++this.activeViewSequence;
        const viewIds = this.sidebarHost.getAllPluginIds();
        const viewId = viewIds[Math.max(0, index - SIDEBAR_NAV_HEADER_OFFSET)];
        if (!viewId) return;
        const sourceViewId = this.sidebarHost.getActiveViewId();
        const activationCommands = this.sidebarHost.activateView(viewId);
        if (viewId === COMMAND_PALETTE_PLUGIN_ID) (this.sidebarHost.getPlugin(COMMAND_PALETTE_PLUGIN_ID) as any)?.setReturnViewId?.(sourceViewId);
        this.refreshSidebar();
        await this.sidebarHost.waitForView(viewId);
        if (seq !== this.activeViewSequence) return;
        if (activationCommands.length > 0) {
            await this.applySidebarCommands(activationCommands);
            if (seq !== this.activeViewSequence) return;
            this.refreshSidebar();
        }
    }

    initializePaneRuntime(state: PersistedState): void {
        const panes = this.paneManager.restore(
            { layout: state.layout, focused: normalizeFocusedPaneId(state.focused, state.layout), nextPaneId: state.next_pane_id, paneCommands: normalizePaneCommandState(state.pane_commands, state.layout) },
            this.startupCommands,
        );
        this.boxManager.syncPaneLayout(false);
        for (const pane of panes) this.sessionManager.startPaneSession(pane);
        this.boxManager.syncPaneLayout(false);
    }

    async run() {
        await bootAppRuntime(this, VimaiApp.builtinPluginIds);
    }

    async applySidebarCommands(commands: SidebarCommand[]): Promise<void> {
        return executeSidebarCommands(commands, {
            sidebarHost: this.sidebarHost,
            boxManager: this.boxManager,
            sessionManager: this.sessionManager,
            workspaceHandler: this.workspaceHandler,
            getConfig: () => this.config,
            getBaseDir: () => this.cwd || this.launchCwd,
            setCwd: (c) => { this.cwd = c; },
            setLaunchCwd: (l) => { this.launchCwd = l; },
            writeFocusedPty: (data) => { (this.panePtys.get(this.paneManager.getActivePaneId()) ?? null)?.write(data); },
            appendSystemMessage: (msg, err) => this.appendSystemMessage(msg, err),
            resetPaneRuntime: async () => this.resetPaneRuntime(),
            applySidebarCommands: async (cmds) => this.applySidebarCommands(cmds),
        });
    }

    async resetPaneRuntime(): Promise<void> {
        const root = path.resolve(this.defaultWorkspaceRoot || this.launchCwd || this.cwd || process.cwd());
        this.sessionManager.disposeAllPaneSessions();
        this.boxManager.resetSidebarLayoutState();
        this.cwd = root;
        this.launchCwd = root;
        this.sidebarHost.setWorkspaceRoots([root]);
        await this.sidebarHost.waitForView(this.sidebarHost.getActiveViewId());
        const panes = this.paneManager.reset(this.startupCommands);
        for (const pane of panes) this.sessionManager.startPaneSession(pane);
        this.refreshSidebar();
        this.boxManager.syncPaneLayout(true);
    }

    toggleHelp(force?: boolean): void {
        const next = force ?? !this.helpVisible;
        if (next === this.helpVisible || !this.config) return;
        if (next) {
            this.focusTargetBeforeHelp = this.screen.focused === this.sidebarNav ? 'sidebarNav' : this.screen.focused === this.sidebar ? 'sidebar' : 'pane';
            this.helpBox.setContent(buildShortcutHelpLines(this.config).join('\n'));
            this.helpVisible = true;
            this.helpBox.show();
            this.helpBox.setFront();
            this.helpBox.focus();
        } else {
            this.helpVisible = false;
            this.helpBox.hide();
            if (this.focusTargetBeforeHelp === 'sidebarNav') this.sidebarNav.focus();
            else if (this.focusTargetBeforeHelp === 'sidebar') this.sidebar.focus();
            else this.boxManager.focusActivePaneBox();
        }
        this.refreshFocusStyles();
        this.screen.render();
    }

    setStatusNotice(msg: string, isError = false): void {
        this.statusBarNotice = isError ? `Error: ${msg}` : msg;
        this.refreshStatusBar();
        this.screen.render();
    }

    appendSystemMessage(msg: string, isError = false): void {
        this.setStatusNotice(msg, isError);
        const pane = this.paneManager.getActivePane() ?? this.paneManager.getPane(PRIMARY_PANE_ID) ?? this.paneManager.getAllPanes()[0];
        if (!pane) { this.screen.render(); return; }
        pane.addData(msg);
        const box = this.boxManager.ensurePaneBox(pane);
        if (typeof box.write === 'function') box.write(`${msg}\r\n`);
        else box.log?.(isError ? `{red-fg}${msg}{/red-fg}` : msg);
        this.screen.render();
    }

    refreshStatusBar(): void {
        if (!this.config) return;
        const base = buildStatusBarContent(this.config);
        this.statusBar.setContent(this.statusBarNotice ? `${base}${STATUS_BAR_SEGMENT_SEPARATOR}${this.statusBarNotice}` : base);
    }

    buildPersistedState(): PersistedState {
        return {
            ...this.initialState,
            next_pane_id: this.paneManager.getNextPaneId(),
            focused: this.paneManager.getActivePaneId(),
            layout: this.paneManager.getLayout(),
            pane_commands: { ...this.initialState.pane_commands, ...this.paneManager.getPaneCommandState() },
            sidebar_active_view: this.sidebarHost.getActiveViewId(),
            sidebar_plugin_state: this.sidebarHost.persistedPluginState(),
        };
    }

    startNavClockTimer(): void {}
    stopNavClockTimer(): void {
        if (this.navClockTimer) { clearInterval(this.navClockTimer); this.navClockTimer = null; }
    }
    disposeAllPaneSessions(): void { this.sessionManager.disposeAllPaneSessions(); }

    destroy(): void {
        this.stopNavClockTimer();
        this.sessionManager.disposeAllPaneSessions();
        this.pluginManager.stopAll();
        if (this.screen && !(this.screen as any).destroyed) {
            this.screen.destroy();
        }
    }

    async shutdown(): Promise<void> {
        if (this.shouldPersistState) await StateManager.save(this.cwd, this.buildPersistedState());
        this.destroy();
    }
}
