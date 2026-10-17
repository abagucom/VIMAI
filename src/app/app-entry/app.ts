import blessed from 'blessed';
import * as path from 'path';
import fs from 'fs-extra';
import { Config, ConfigManager } from './config.ts';
import { BuiltinPluginLoader } from '../../plugins-loader/builtin-plugin-loader.js';
import { LayoutManager, LayoutNode, Rect, SplitDirection } from '../../system-layout/layout.js';
import { PluginManager } from '../../plugins-manager/plugin.manager.js';
import { PersistedState, StateManager } from '../../system-telemetry/state.js';
import { PtyManager } from '../../session-pty/pty.manager.js';
import {
    clearPluginLog,
    formatLogPath,
    isOutputPanePlugin,
    isPaletteExecutionPlugin,
    isWorkspaceShortcutPickerPlugin,
    pluginLog,
    OutputPanePlugin,
    RunCommandPayload,
    SidebarCommand,
    SidebarCommandType,
    SidebarHost,
    SidebarPlugin,
    WorkspaceShortcutPickerPlugin,
} from '../../plugins-tool-read/plugins.js';
import {
    BUFFER_LOG_PANE_ID,
    OUTPUT_PANE_ID,
    PANE_HEIGHT_RESIZE_STEP,
    PANE_WIDTH_RESIZE_STEP,
    PRIMARY_PANE_ID,
    SECONDARY_PANE_ID,
    Pane,
    PaneId,
    PaneManager,
    PaneStartupCommands,
} from '../../system-panes/pane.js';
import { AppRenderer } from '../events/rendering.js';
import { EventManager } from '../events-extra/event.manager.js';
import { InputDispatcher } from '../events/input-dispatch.js';
import { SIDEBAR_NAV_HEADER_OFFSET } from '../events/event-types.js';
import { NeovimService } from '../../session-jobs/neovim.service.js';
import { processSwapFiles } from '../../utils/fs/swap-file.js';
import { WorkspaceShortcutManager } from '../../system-shortcuts/workspace-shortcut.js';
import * as os from 'node:os';
import { PackageManager } from "../../plugins-manager/package-manager.js";
type PackageSource = any; type SettingsManager = any; type Settings = any;
import { type Skill, loadSkills } from '../../plugins-tool-view/index.js';
import { type PromptTemplate, loadPromptTemplates } from '../../plugins-tool-view/index.js';

class VimaiSettingsAdapter implements SettingsManager {
    constructor(private config: Config) { }

    getGlobalSettings(): Settings {
        return {
            packages: this.config.packages as PackageSource[],
            extensions: [],
            skills: [],
            prompts: [],
            themes: []
        };
    }

    getProjectSettings(): Settings {
        return {
            packages: [],
            extensions: [],
            skills: [],
            prompts: [],
            themes: []
        };
    }

    setPackages(packages: PackageSource[]): void { }
    setProjectPackages(packages: PackageSource[]): void { }
    getNpmCommand(): string | undefined { return "npm"; }
}

const HELP_FOOTER = 'Press Enter or Esc to close. Reference: docs/neovim-shortcuts-reference.md';
const DEFAULT_SCREEN_HEIGHT = 40;
const DEFAULT_SCREEN_WIDTH = 120;
const MAX_PANE_LABEL_COMMAND_LENGTH = 28;
const MIN_CONTENT_HEIGHT = 4;
const MIN_CONTENT_WIDTH = 8;
const MIN_SIDEBAR_CONTENT_HEIGHT = 1;
const MIN_SIDEBAR_WIDTH = 24;
const MIN_SIDEBAR_NAV_HEIGHT = 4;
const MANAGED_PANE_BORDER_OFFSET = 1;
const SIDEBAR_WIDTH_RATIO = 0.25;
const SIDEBAR_NAV_HEIGHT_RATIO = 0.3;
const STATUS_BAR_HEIGHT = 1;
const STATUS_BAR_COMPACT_BINDING_SEPARATOR = ',';
const STATUS_BAR_BINDING_SEPARATOR = ' | ';
const STATUS_BAR_SEGMENT_SEPARATOR = '  |  ';
const STATUS_BAR_BASE_LABEL = 'Base';
const STATUS_BAR_BASE_ALIAS = 'base';
const EDITOR_PANE_LABEL = 'EDITOR';
const OUTPUT_PANE_LABEL = 'OUTPUT';
const BUFFER_LOG_PANE_LABEL = 'LOGS';
const LEGACY_PRIMARY_PANE_ID = 2;
const LEGACY_SECONDARY_PANE_ID = 3;
const SIDEBAR_NAV_FOCUS_TARGET = 'sidebarNav';
const SIDEBAR_FOCUS_TARGET = 'sidebar';
const DEFAULT_BUILTIN_PLUGIN_IDS = ['explorer', 'file_search', 'search', 'git', 'history_memory', 'aicoder', 'output', 'command_palette'];
const COMMAND_PALETTE_PLUGIN_ID = 'command_palette';
const EXPLORER_PLUGIN_ID = 'explorer';
const DEFAULT_WORKSPACE_BROWSER_PATH = '..';
const WORKSPACE_PICKER_UNAVAILABLE_MESSAGE = 'Explorer workspace picker is unavailable.';
const EXTERNAL_PICKER_UNAVAILABLE_MESSAGE = 'Explorer external picker is unavailable.';
const EXTERNAL_REMOVE_UNAVAILABLE_MESSAGE = 'Explorer external removal is unavailable.';
const WORKSPACE_OPEN_FAILED_PREFIX = 'Failed to open workspace';
const WORKSPACE_OPENED_PREFIX = 'Workspace opened from';
const WORKSPACE_SAVE_FAILED_PREFIX = 'Failed to save workspace';
const WORKSPACE_SAVED_PREFIX = 'Workspace saved to';
const EXPLORER_SHORTCUTS_HEADER = 'Explorer only:';
const EXPLORER_OPEN_PROMPT_HELP = 'show explorer external open prompt';
const EXPLORER_OPEN_FILE_HELP = 'browse and open external file from explorer';
const EXPLORER_OPEN_DIR_HELP = 'browse and add external dir from explorer';
const EXPLORER_OPEN_WORKSPACE_HELP = 'open workspace picker from explorer';
const EXPLORER_CREATE_FILE_HELP = 'create file from explorer';
const EXPLORER_CREATE_DIR_HELP = 'create dir from explorer';
const EXPLORER_REMOVE_EXTERNAL_HELP = 'remove selected external file or dir';
const EXPLORER_EDITOR_REFRESH_DEBOUNCE_MS = 75;

type PtySession = ReturnType<PtyManager['spawn']>;
type FocusTarget = PaneId | typeof SIDEBAR_NAV_FOCUS_TARGET | typeof SIDEBAR_FOCUS_TARGET;
type SidebarListElement = blessed.Widgets.ListElement & { vimaiSyncingSelection?: boolean };
type RefreshableSidebarPlugin = SidebarPlugin & { refresh?: () => Promise<void> | void };
type PaneBoxElement = blessed.Widgets.BoxElement & {
    write?(data: string): void;
    log?(data: string): void;
    scroll?(offset: number, always?: boolean): void;
    setScroll?(offset: number): void;
    getScroll?(): number;
    lpos?: { xi: number; yi: number; xl: number; yl: number };
};

const SHELL_FALLBACK_PATTERNS = [
    /bash:\s(?:syntax error|command not found|exec:)/i,
    /(?:^|\r?\n)[^\r\n]*[@:][^\r\n]*[$#]\s*$/m,
];

export class VimaiApp {
    private screen: blessed.Widgets.Screen;
    private sidebarNav: blessed.Widgets.ListElement;
    private sidebar: blessed.Widgets.ListElement;
    private statusBar: blessed.Widgets.BoxElement;
    private helpBox: blessed.Widgets.BoxElement;
    private ptyManager: PtyManager;
    private pluginManager: PluginManager;
    private sidebarHost: SidebarHost;
    private paneManager: PaneManager;
    private paneBoxes: Map<PaneId, PaneBoxElement> = new Map();
    private panePtys: Map<PaneId, PtySession> = new Map();
    private config: Config | null = null;
    private cwd: string;
    private launchCwd: string;
    private defaultWorkspaceRoot: string;
    private startupCommands: PaneStartupCommands = { primary: '', secondary: '' };
    private shouldPersistState: boolean = false;
    private helpVisible: boolean = false;
    private focusTargetBeforeHelp: 'pane' | 'sidebar' | 'sidebarNav' = 'pane';
    private initialState: PersistedState = StateManager.defaultState();
    private outputPlugin: OutputPanePlugin | null = null;
    private builtinPluginLoadErrors: string[] = [];
    private syncingSidebarNav: boolean = false;
    private shellFallbackPaneIds: Set<PaneId> = new Set();
    private pendingWorkspaceShortcutState: PersistedState | null = null;
    private workspaceShortcutPath: string | null = null;
    private statusBarNotice: string = '';
    private sidebarWidthRatio: number = SIDEBAR_WIDTH_RATIO;
    private sidebarNavHeightRatio: number = SIDEBAR_NAV_HEIGHT_RATIO;
    private pendingExplorerRefreshTimeout: NodeJS.Timeout | null = null;
    private navClockTimer: NodeJS.Timeout | null = null;

    constructor(cwd: string) {
        this.cwd = cwd;
        this.launchCwd = cwd;
        this.defaultWorkspaceRoot = cwd;
        this.ptyManager = new PtyManager();
        this.pluginManager = new PluginManager();
        this.sidebarHost = new SidebarHost();
        this.paneManager = new PaneManager();

        this.screen = AppRenderer.createScreen();
        this.sidebarNav = AppRenderer.createSidebarNav(this.screen);
        this.sidebar = AppRenderer.createSidebar(this.screen);
        this.statusBar = AppRenderer.createStatusBar(this.screen);
        this.helpBox = AppRenderer.createHelpBox(this.screen);
        this.sidebarNav.on('select item', (_item, index) => {
            if (this.syncingSidebarNav) {
                return;
            }

            void this.activateSidebarViewAt(index);
        });
        this.sidebarNav.on('click', () => {
            this.sidebarNav.focus();
            this.refreshFocusStyles();
            this.screen.render();
        });
        this.sidebar.on('click', () => {
            this.sidebar.focus();
            this.refreshFocusStyles();
            this.screen.render();
        });
        this.helpBox.on('keypress', (_ch, key) => {
            if (key.name === 'enter' || key.name === 'escape') {
                this.toggleHelp(false);
            }
        });
        this.helpBox.on('click', () => {
            this.toggleHelp(false);
        });
        this.sidebar.focus();
    }

    static async builtinPluginIds(extensionPaths: string[] = []): Promise<string[]> {
        const discoveredPluginIds = await BuiltinPluginLoader.discoverPluginIds(undefined, extensionPaths);
        return discoveredPluginIds.length > 0 ? discoveredPluginIds : DEFAULT_BUILTIN_PLUGIN_IDS;
    }

    static resolveStartupCommands(
        defaults: { pane2_right_top: string; pane3_right_bottom: string },
        persistedCommands: Record<number, string>,
        layout: LayoutNode | null = null,
    ): { primary: string; secondary: string } {
        const normalizedCommands = this.normalizePaneCommandState(persistedCommands, layout);
        return {
            primary: normalizedCommands[PRIMARY_PANE_ID] || defaults.pane2_right_top,
            secondary: normalizedCommands[PRIMARY_PANE_ID + 1] || defaults.pane3_right_bottom,
        };
    }

    static normalizePaneCommandState(
        persistedCommands: Record<number, string>,
        layout: LayoutNode | null,
    ): Record<number, string> {
        const normalizedCommands = { ...persistedCommands };
        if (!this.usesLegacyPaneLayout(layout) && normalizedCommands[LEGACY_PRIMARY_PANE_ID] === undefined) {
            return normalizedCommands;
        }

        if (persistedCommands[LEGACY_PRIMARY_PANE_ID]) {
            normalizedCommands[PRIMARY_PANE_ID] = persistedCommands[LEGACY_PRIMARY_PANE_ID];
        }

        if (persistedCommands[LEGACY_SECONDARY_PANE_ID]) {
            normalizedCommands[PRIMARY_PANE_ID + 1] = persistedCommands[LEGACY_SECONDARY_PANE_ID];
        }

        delete normalizedCommands[LEGACY_PRIMARY_PANE_ID];
        return normalizedCommands;
    }

    static normalizeFocusedPaneId(focusedPaneId: PaneId, layout: LayoutNode | null): PaneId {
        if (!this.usesLegacyPaneLayout(layout)) {
            return focusedPaneId;
        }

        if (focusedPaneId === LEGACY_PRIMARY_PANE_ID) {
            return PRIMARY_PANE_ID;
        }

        if (focusedPaneId === LEGACY_SECONDARY_PANE_ID) {
            return PRIMARY_PANE_ID + 1;
        }

        return focusedPaneId;
    }

    static resolveOpenTargetPaneId(availablePaneIds: PaneId[], activePaneId: PaneId): PaneId | null {
        if (availablePaneIds.includes(PRIMARY_PANE_ID)) {
            return PRIMARY_PANE_ID;
        }

        if (availablePaneIds.includes(activePaneId)) {
            return activePaneId;
        }

        return availablePaneIds[0] ?? null;
    }

    static buildSidebarNavigationLines(viewIds: string[], activeViewId: string, innerWidth: number = 24, now: Date = new Date()): string[] {
        const hours = String(now.getHours()).padStart(2, '0');
        const minutes = String(now.getMinutes()).padStart(2, '0');
        const seconds = String(now.getSeconds()).padStart(2, '0');
        const ms = String(now.getMilliseconds()).padStart(3, '0');
        const timeStr = `${hours}:${minutes}:${seconds}.${ms}`;
        const lineStr = '─'.repeat(Math.max(1, innerWidth - 2));
        return [
            `  ${timeStr}`,
            `  ${lineStr}`,
            ...viewIds.map(viewId => `${viewId === activeViewId ? '>' : ' '} ${viewId}`),
        ];
    }

    static buildSidebarPanelLabel(label: string, isActive: boolean): string {
        return ` ${isActive ? '*' : ' '} ${label.toUpperCase()} `;
    }

    static buildFocusTargets(paneIds: PaneId[]): FocusTarget[] {
        return [SIDEBAR_NAV_FOCUS_TARGET, SIDEBAR_FOCUS_TARGET, ...paneIds];
    }

    static resolveRelativeFocusTarget(
        focusTargets: FocusTarget[],
        currentTarget: FocusTarget,
        step: 1 | -1,
    ): FocusTarget | null {
        if (focusTargets.length === 0) {
            return null;
        }

        const currentIndex = focusTargets.findIndex(target => target === currentTarget);
        if (currentIndex < 0) {
            return focusTargets[0] ?? null;
        }

        const nextIndex = (currentIndex + step + focusTargets.length) % focusTargets.length;
        return focusTargets[nextIndex] ?? null;
    }

    private static usesLegacyPaneLayout(layout: LayoutNode | null): boolean {
        if (!layout) {
            return false;
        }

        const paneIds: number[] = [];
        LayoutManager.collectLeafIds(layout, paneIds);
        return paneIds.includes(LEGACY_PRIMARY_PANE_ID);
    }

    static resolveInitialSidebarView(
        defaults: { pane1_left: string; sidebar_default: string },
        persistedView: string,
    ): string {
        return persistedView || defaults.pane1_left || defaults.sidebar_default;
    }

    static buildShortcutHelpLines(config: Config): string[] {
        return [
            'Focus cue: the active panel label starts with *.',
            'Selection cue: the active row uses > plus a high-contrast highlight.',
            `${config.shortcuts.command_palette.join(' | ')} : open command palette`,
            `${config.shortcuts.file_search_popup.join(' | ')} : open file search`,
            `${config.shortcuts.search.join(' | ')} : open search`,
            `${config.shortcuts.split_vertical.join(' | ')} : split vertically`,
            `${config.shortcuts.split_horizontal.join(' | ')} : split horizontally`,
            `${config.shortcuts.new_tab.join(' | ')} : open new tab in focused pane`,
            `${config.shortcuts.focus_next.join(' | ')} : focus next panel`,
            `${config.shortcuts.focus_previous.join(' | ')} : focus previous panel`,
            `${config.shortcuts.close_pane.join(' | ')} : close focused pane`,
            `${config.shortcuts.reset_layout.join(' | ')} : reset pane layout`,
            `${config.shortcuts.resize_width_increase.join(' | ')} : increase pane width`,
            `${config.shortcuts.resize_width_decrease.join(' | ')} : decrease pane width`,
            `${config.shortcuts.resize_height_increase.join(' | ')} : increase pane height`,
            `${config.shortcuts.resize_height_decrease.join(' | ')} : decrease pane height`,
            `${config.shortcuts.save_workspace.join(' | ')} : save workspace`,
            `${config.shortcuts.help.join(' | ')} : toggle shortcuts help`,
            `${config.shortcuts.quit.join(' | ')} : quit app`,
            EXPLORER_SHORTCUTS_HEADER,
            `${this.formatHelpChord(config.explorer.shortcuts.tree_open_prefix)} : ${EXPLORER_OPEN_PROMPT_HELP}`,
            `${this.formatHelpChord(config.explorer.shortcuts.tree_open_prefix, config.explorer.shortcuts.tree_open_file)} : ${EXPLORER_OPEN_FILE_HELP}`,
            `${this.formatHelpChord(config.explorer.shortcuts.tree_open_prefix, config.explorer.shortcuts.tree_open_dir)} : ${EXPLORER_OPEN_DIR_HELP}`,
            `${this.formatHelpChord(config.explorer.shortcuts.tree_open_prefix, config.explorer.shortcuts.tree_open_workspace)} : ${EXPLORER_OPEN_WORKSPACE_HELP}`,
            `${this.formatHelpChord(config.explorer.shortcuts.tree_create_dir_prefix, config.explorer.shortcuts.tree_create_file)} : ${EXPLORER_CREATE_FILE_HELP}`,
            `${this.formatHelpChord(config.explorer.shortcuts.tree_create_dir_prefix, config.explorer.shortcuts.tree_create_dir)} : ${EXPLORER_CREATE_DIR_HELP}`,
            `${config.explorer.shortcuts.tree_remove_external.join(' | ')} : ${EXPLORER_REMOVE_EXTERNAL_HELP}`,
            HELP_FOOTER,
        ];
    }

    private static formatHelpChord(prefixBindings: string[], actionBindings: string[] = []): string {
        if (actionBindings.length === 0) {
            return prefixBindings.join(' | ');
        }

        return prefixBindings.flatMap(prefixBinding => actionBindings.map(actionBinding => `${prefixBinding} then ${actionBinding}`)).join(' | ');
    }

    static buildStatusBarContent(config: Config): string {
        const baseShortcut = config.shortcuts.base_shortcut || '';
        const formatBindings = (bindings: string[]) => this.formatStatusBarBindings(bindings, baseShortcut);
        const split = formatBindings([...config.shortcuts.split_vertical, ...config.shortcuts.split_horizontal]);
        const resize = formatBindings([
            ...config.shortcuts.resize_width_decrease,
            ...config.shortcuts.resize_height_decrease,
            ...config.shortcuts.resize_height_increase,
            ...config.shortcuts.resize_width_increase,
        ]);
        const focus = formatBindings([...config.shortcuts.focus_next, ...config.shortcuts.focus_previous]);
        const fileSearch = formatBindings(config.shortcuts.file_search_popup);
        const search = formatBindings(config.shortcuts.search);
        const palette = formatBindings(config.shortcuts.command_palette);
        const help = formatBindings(config.shortcuts.help);
        const quit = formatBindings(config.shortcuts.quit);
        const reset = formatBindings(config.shortcuts.reset_layout);
        const saveWS = formatBindings(config.shortcuts.save_workspace);

        return [
            `${STATUS_BAR_BASE_LABEL} ${baseShortcut}`,
            `File Search ${fileSearch}`,
            `Search ${search}`,
            `Palette ${palette}`,
            `Split ${split}`,
            `Resize ${resize}`,
            `Focus ${focus}`,
            `Reset ${reset}`,
            `Save WS ${saveWS}`,
            `Help ${help}`,
            `Quit ${quit}`,
        ].join(STATUS_BAR_SEGMENT_SEPARATOR);
    }

    private static formatStatusBarBindings(bindings: string[], baseShortcut: string): string {
        const baseAliasPrefix = `${STATUS_BAR_BASE_ALIAS}+`;
        const compactedBindings: string[] = [];

        for (const binding of bindings.map(item => this.formatStatusBarBinding(item, baseShortcut))) {
            const lastBinding = compactedBindings.at(-1);
            if (binding.startsWith(baseAliasPrefix) && lastBinding?.startsWith(baseAliasPrefix)) {
                compactedBindings[compactedBindings.length - 1] = `${lastBinding}${STATUS_BAR_COMPACT_BINDING_SEPARATOR}${binding.slice(baseAliasPrefix.length)}`;
                continue;
            }
            compactedBindings.push(binding);
        }

        return compactedBindings.join(STATUS_BAR_BINDING_SEPARATOR);
    }

    private static formatStatusBarBinding(binding: string, baseShortcut: string): string {
        const basePrefix = baseShortcut ? `${baseShortcut}+` : '';
        if (basePrefix && binding.startsWith(basePrefix)) {
            return `${STATUS_BAR_BASE_ALIAS}+${binding.slice(basePrefix.length)}`;
        }
        return binding === baseShortcut ? STATUS_BAR_BASE_ALIAS : binding;
    }

    static layoutHeight(screenHeight: number): number {
        return Math.max(1, screenHeight - STATUS_BAR_HEIGHT);
    }

    private async createBuiltinPlugins(outputDefault: string, config: Config, workspaceRoot: string, extensionPaths: string[], skills: Skill[] = [], promptTemplates: PromptTemplate[] = []): Promise<SidebarPlugin[]> {
        this.outputPlugin = null;
        const { plugins, errors } = await BuiltinPluginLoader.loadPlugins({
            workspaceRoot,
            outputDefault,
            config,
            skills,
            promptTemplates,
            requestRender: () => this.refreshSidebar(),
        }, undefined, extensionPaths);

        this.builtinPluginLoadErrors = errors.map(error => `Builtin plugin failed: ${error}`);

        for (const plugin of plugins) {
            if (isOutputPanePlugin(plugin)) {
                this.outputPlugin = plugin;
            }
        }

        return plugins;
    }

    private async setupPlugins(state: PersistedState, outputDefault: string, config: Config, workspaceRoot: string = this.cwd, extensionPaths: string[] = [], skills: Skill[] = [], promptTemplates: PromptTemplate[] = []): Promise<string[]> {
        for (const pluginId of await VimaiApp.builtinPluginIds(extensionPaths)) {
            clearPluginLog(pluginId);
        }

        for (const plugin of await this.createBuiltinPlugins(outputDefault, config, workspaceRoot, extensionPaths, skills, promptTemplates)) {
            plugin.restoreState(workspaceRoot, state.sidebar_plugin_state[plugin.id]);
            if (isOutputPanePlugin(plugin)) {
                this.outputPlugin = plugin;
                continue;
            }
            this.sidebarHost.registerPlugin(plugin);
        }

        this.syncOutputPluginViewOrder();

        return [...this.builtinPluginLoadErrors];
    }

    private syncOutputPluginViewOrder(): void {
        this.outputPlugin?.onViewOrderChanged?.(this.sidebarHost.getAllPluginIds());
    }

    private refreshSidebar() {
        this.contentArea();

        const viewIds = this.sidebarHost.getAllPluginIds();
        const activeViewId = this.sidebarHost.getActiveViewId();
        const navWidth = Math.max(1, this.toNumber(this.sidebarNav.width, MIN_SIDEBAR_WIDTH) - 2);
        this.syncingSidebarNav = true;
        if (typeof (this.sidebarNav as any).clearItems === 'function') {
            (this.sidebarNav as any).clearItems();
        }
        this.sidebarNav.setItems(VimaiApp.buildSidebarNavigationLines(viewIds, activeViewId, navWidth));
        const activeIndex = Math.max(0, viewIds.indexOf(activeViewId));
        this.sidebarNav.select(SIDEBAR_NAV_HEADER_OFFSET + activeIndex);
        this.syncingSidebarNav = false;

        const plugin = this.sidebarHost.getActiveView();
        if (plugin) {
            const sidebar = this.sidebar as SidebarListElement;
            sidebar.vimaiSyncingSelection = true;

            try {
                if (typeof (this.sidebar as any).clearItems === 'function') {
                    (this.sidebar as any).clearItems();
                }
                this.sidebar.setItems(this.sidebarHost.renderActiveLines(
                    Math.max(1, this.toNumber(this.sidebar.width, MIN_SIDEBAR_WIDTH) - 2),
                    Math.max(1, this.toNumber(this.sidebar.height, MIN_CONTENT_HEIGHT) - 2),
                ));

                const selectedIndex = plugin.selectedIndex?.();
                if (typeof selectedIndex === 'number') {
                    this.sidebar.select(selectedIndex);
                } else {
                    this.sidebar.select(0);
                }
            } finally {
                sidebar.vimaiSyncingSelection = false;
            }
        }

        this.refreshStatusBar();
        this.refreshFocusStyles();

        this.refreshManagedPanes();

        if (this.helpVisible) {
            this.helpBox.setFront();
        }
        this.screen.render();
    }

    private setCommandPaletteReturnView(viewId: string): void {
        if (!viewId || viewId === COMMAND_PALETTE_PLUGIN_ID) {
            return;
        }

        const palettePlugin = this.sidebarHost.getPlugin(COMMAND_PALETTE_PLUGIN_ID) as ({ setReturnViewId?: (nextViewId: string) => void } & SidebarPlugin) | null;
        palettePlugin?.setReturnViewId?.(viewId);
    }

    private async activateSidebarViewAt(index: number): Promise<void> {
        const viewIds = this.sidebarHost.getAllPluginIds();
        const pluginIndex = Math.max(0, index - SIDEBAR_NAV_HEADER_OFFSET);
        const viewId = viewIds[pluginIndex];
        if (!viewId) {
            return;
        }

        const sourceViewId = this.sidebarHost.getActiveViewId();
        const activationCommands = this.sidebarHost.activateView(viewId);

        const navWidth = Math.max(1, this.toNumber(this.sidebarNav.width, MIN_SIDEBAR_WIDTH) - 2);
        this.syncingSidebarNav = true;
        if (typeof (this.sidebarNav as any).clearItems === 'function') {
            (this.sidebarNav as any).clearItems();
        }
        this.sidebarNav.setItems(VimaiApp.buildSidebarNavigationLines(viewIds, viewId, navWidth));
        this.sidebarNav.select(SIDEBAR_NAV_HEADER_OFFSET + pluginIndex);
        this.syncingSidebarNav = false;

        if (viewId === COMMAND_PALETTE_PLUGIN_ID) {
            this.setCommandPaletteReturnView(sourceViewId);
        }
        await this.sidebarHost.waitForView(viewId);
        await this.applySidebarCommands(activationCommands);
        this.refreshSidebar();
    }

    startNavClockTimer(): void {
        if (this.navClockTimer) return;
        this.navClockTimer = setInterval(() => {
            if (!this.screen || (this.screen as any).destroyed) return;
            const viewIds = this.sidebarHost.getAllPluginIds();
            const activeViewId = this.sidebarHost.getActiveViewId();
            const navWidth = Math.max(1, this.toNumber(this.sidebarNav.width, MIN_SIDEBAR_WIDTH) - 2);
            const currentSelection = (this.sidebarNav as any).selected;
            this.syncingSidebarNav = true;
            if (typeof (this.sidebarNav as any).clearItems === 'function') {
                (this.sidebarNav as any).clearItems();
            }
            this.sidebarNav.setItems(VimaiApp.buildSidebarNavigationLines(viewIds, activeViewId, navWidth));
            if (typeof currentSelection === 'number') {
                this.sidebarNav.select(currentSelection);
            }
            this.syncingSidebarNav = false;
            this.screen.render();
        }, 50);
    }

    stopNavClockTimer(): void {
        if (this.navClockTimer) {
            clearInterval(this.navClockTimer);
            this.navClockTimer = null;
        }
    }

    private async resolveLaunchCwd(defaultPath?: string): Promise<string> {
        if (defaultPath && defaultPath.trim()) {
            const resolvedPath = path.isAbsolute(defaultPath)
                ? defaultPath
                : path.resolve(this.cwd, defaultPath);
            if (!(await fs.pathExists(resolvedPath))) {
                throw new Error(`Configured default path does not exist: "${defaultPath}" (resolved to "${resolvedPath}")`);
            }
            return resolvedPath;
        }

        return this.cwd;
    }

    async run() {
        const config = await ConfigManager.load(path.join(this.cwd, 'vimai.toml'));
        this.config = config;
        const startupErrors: string[] = [];
        this.shouldPersistState = config.state.load_state_file;
        const persistedState = config.state.load_state_file
            ? await StateManager.load(this.cwd)
            : StateManager.defaultState();
        this.initialState = persistedState;

        const targetDefaultPath = config.workspace?.default_path || config.git.default_path;
        const launchCwd = await this.resolveLaunchCwd(targetDefaultPath);
        this.launchCwd = launchCwd;
        this.defaultWorkspaceRoot = launchCwd;
        this.sidebarHost.setWorkspaceRoots([launchCwd]);

        const swapAction = config.explorer.swap_file_action ?? 'delete';
        const swapResult = processSwapFiles('', swapAction, launchCwd);
        if (swapResult.deletedSwapFiles.length > 0) {
            for (const deletedFile of swapResult.deletedSwapFiles) {
                pluginLog('explorer', `Deleted swap file: ${deletedFile}`);
            }
        }

        await NeovimService.ensureRuntime(launchCwd, {
            ...config.neovim,
            swap_file_action: config.explorer.swap_file_action,
        });

        const pm = new PackageManager({
            cwd: this.cwd,
            agentDir: path.join(os.homedir(), '.vimai'),
            settingsManager: new VimaiSettingsAdapter(config) as any,
        });
        const resolvedPaths = await pm.resolve();
        const extensionPaths = resolvedPaths.extensions.map((e: any) => e.path);

        const loadedSkillsResult: any = await (loadSkills as any)({
            cwd: this.cwd,
            agentDir: path.join(os.homedir(), '.vimai'),
            skillPaths: resolvedPaths.skills.map((s: any) => s.path),
            includeDefaults: true,
        });

        startupErrors.push(...(loadedSkillsResult.diagnostics || []).map((d: any) => `Skill warning: ${d.message} (${d.path})`));

        const loadedPromptTemplatesResult: any = await (loadPromptTemplates as any)({
            agentDir: "", promptPaths: [], includeDefaults: true,
            cwd: this.cwd,
        });

        startupErrors.push(...await this.setupPlugins(persistedState, config.commands.output_default, config, launchCwd, extensionPaths, loadedSkillsResult.skills, loadedPromptTemplatesResult.promptTemplates));
        const startupCommands = VimaiApp.resolveStartupCommands(
            config.commands,
            persistedState.pane_commands,
            persistedState.layout,
        );
        const editorCommand = NeovimService.rewriteCommandForWorkspace(launchCwd, config.neovim, startupCommands.primary);
        const secondaryEditorCommand = startupCommands.secondary
            ? NeovimService.rewriteCommandForWorkspace(launchCwd, config.neovim, startupCommands.secondary)
            : '';
        this.startupCommands = { primary: editorCommand, secondary: secondaryEditorCommand };
        const initialViewId = this.resolveRestoredSidebarViewId(persistedState.sidebar_active_view || '');
        const activationCommands = this.sidebarHost.activateView(initialViewId);
        await this.sidebarHost.waitForView(initialViewId);
        this.refreshSidebar();
        await this.applySidebarCommands(activationCommands);
        this.startNavClockTimer();

        for (const [name, pluginCommand] of Object.entries(config.plugins)) {
            if (typeof pluginCommand !== 'string') {
                continue;
            }

            try {
                this.pluginManager.startPlugin(name, pluginCommand);
            } catch (error) {
                startupErrors.push(`Plugin failed: ${String(error)}`);
            }
        }

        this.initializePaneRuntime(persistedState);
        for (const startupError of startupErrors) {
            this.appendSystemMessage(startupError, true);
        }

        EventManager.setup(
            this.screen,
            this.sidebarNav,
            this.sidebar,
            this.sidebarHost,
            config,
            () => this.getFocusedPty(),
            () => !this.helpVisible,
            async commands => this.applySidebarCommands(commands),
            () => this.refreshSidebar(),
            {
                onQuit: async () => this.shutdown(),
                onToggleHelp: () => this.toggleHelp(),
                onSaveWorkspace: async () => this.saveWorkspace(),
                onSplitVertical: () => this.splitFocusedPane(SplitDirection.Vertical),
                onSplitHorizontal: () => this.splitFocusedPane(SplitDirection.Horizontal),
                onNewTab: () => this.addTabToFocusedPane(),
                onFocusNext: () => this.focusNextPane(),
                onFocusPrevious: () => this.focusPreviousPane(),
                onClosePane: () => this.closeFocusedPane(),
                onResetLayout: () => this.resetPaneRuntime(),
                onResizeWidthIncrease: () => this.resizeFocusedPaneWidth(PANE_WIDTH_RESIZE_STEP),
                onResizeWidthDecrease: () => this.resizeFocusedPaneWidth(-PANE_WIDTH_RESIZE_STEP),
                onResizeHeightIncrease: () => this.resizeFocusedPaneHeight(PANE_HEIGHT_RESIZE_STEP),
                onResizeHeightDecrease: () => this.resizeFocusedPaneHeight(-PANE_HEIGHT_RESIZE_STEP),
            },
            () => this.scheduleExplorerRefreshFromEditor(this.paneManager.getActivePane()),
        );

        this.screen.on('resize', () => {
            this.syncPaneLayout(false);
            this.refreshSidebar();
        });

        this.screen.render();
    }

    private async applySidebarCommands(commands: SidebarCommand[]): Promise<void> {
        for (const command of commands) {
            const sourceViewId = this.sidebarHost.getActiveViewId();
            this.logSidebarCommand(sourceViewId, command);
            switch (command.type) {
                case SidebarCommandType.ActivateView:
                    if (typeof command.payload === 'string') {
                        const activationCommands = this.sidebarHost.activateView(command.payload);
                        if (command.payload === COMMAND_PALETTE_PLUGIN_ID) {
                            this.setCommandPaletteReturnView(sourceViewId);
                        }
                        await this.sidebarHost.waitForView(command.payload);
                        await this.applySidebarCommands(activationCommands);
                    }
                    break;
                case SidebarCommandType.OpenFile:
                    if (command.payload?.path) {
                        this.sidebarHost.trackOpenFile(command.payload.path, command.payload.add_to_open_editors !== false);
                        this.openFileInTargetPane(
                            command.payload.path,
                            command.payload.focus !== false,
                            command.payload.add_to_open_editors !== false,
                        );
                    }
                    break;
                case SidebarCommandType.OpenExternalFilePicker:
                    await this.openExternalFilePicker();
                    break;
                case SidebarCommandType.OpenExternalFolderPicker:
                    await this.openExternalFolderPicker();
                    break;
                case SidebarCommandType.RemoveExternal:
                    await this.removeExternalEntry();
                    break;
                case SidebarCommandType.OpenWorkspacePicker:
                    await this.openWorkspacePicker();
                    break;
                case SidebarCommandType.OpenWorkspaceFile:
                    if (command.payload?.path) {
                        await this.openWorkspaceFile(String(command.payload.path));
                    }
                    break;
                case SidebarCommandType.RunCommand:
                    if (typeof command.payload === 'string') {
                        const pty = this.getFocusedPty();
                        if (pty) {
                            pty.write(`${command.payload}\r`);
                        }
                    } else if (command.payload && typeof command.payload.command === 'string') {
                        this.runCommandInTerminalPane(command.payload as RunCommandPayload);
                    }
                    break;
                case SidebarCommandType.SetStatus:
                    if (command.payload) {
                        this.appendSystemMessage(String(command.payload));
                    }
                    break;
                case SidebarCommandType.SetError:
                    if (command.payload) {
                        this.appendSystemMessage(String(command.payload), true);
                    }
                    break;
                case SidebarCommandType.SetWorkspacePath:
                    if (typeof command.payload === 'string') {
                        this.cwd = command.payload;
                        this.launchCwd = command.payload;
                        this.sidebarHost.setWorkspaceRoots([command.payload]);
                        await this.sidebarHost.waitForView(this.sidebarHost.getActiveViewId());
                    }
                    break;
                case SidebarCommandType.FocusTarget:
                    if (
                        typeof command.payload === 'number'
                        || command.payload === SIDEBAR_NAV_FOCUS_TARGET
                        || command.payload === SIDEBAR_FOCUS_TARGET
                    ) {
                        this.focusTarget(command.payload as FocusTarget);
                    }
                    break;
                case SidebarCommandType.SaveWorkspace:
                    await this.saveWorkspace();
                    break;
                case SidebarCommandType.SaveWorkspaceFile:
                    if (command.payload?.path) {
                        await this.saveWorkspaceFile(String(command.payload.path));
                    }
                    break;
                case SidebarCommandType.ResetLayout:
                    await this.resetPaneRuntime();
                    break;
                case SidebarCommandType.SplitVertical:
                    this.splitFocusedPane(SplitDirection.Vertical);
                    break;
                case SidebarCommandType.SplitHorizontal:
                    this.splitFocusedPane(SplitDirection.Horizontal);
                    break;
                case SidebarCommandType.FocusNext:
                    this.focusNextPane();
                    break;
                case SidebarCommandType.FocusPrevious:
                    this.focusPreviousPane();
                    break;
                case SidebarCommandType.ClosePane:
                    this.closeFocusedPane();
                    break;
                case SidebarCommandType.NewTab:
                    this.addTabToFocusedPane();
                    break;
                case SidebarCommandType.ExecutePaletteItem:
                    if (typeof command.payload === 'number' && this.config) {
                        const palettePlugin = this.sidebarHost.getPlugin(COMMAND_PALETTE_PLUGIN_ID);
                        if (isPaletteExecutionPlugin(palettePlugin)) {
                            const paletteCommands = palettePlugin.executeByIndex(command.payload, this.config);
                            await this.applySidebarCommands(paletteCommands);
                        }
                    }
                    break;
                case SidebarCommandType.ClearStatus:
                case SidebarCommandType.ClearError:
                    break;
            }
        }
    }

    private logSidebarCommand(sourceViewId: string, command: SidebarCommand): void {
        if (!sourceViewId) {
            return;
        }

        switch (command.type) {
            case SidebarCommandType.OpenFile:
                if (command.payload?.path) {
                    const filePath = this.formatLogFilePath(command.payload.path);
                    const lineSuffix = typeof command.payload.line_number === 'number' ? `:${command.payload.line_number}` : '';
                    const action = command.payload.focus === false ? 'previewed' : 'opened';
                    pluginLog(sourceViewId, `${filePath}${lineSuffix} ${action}`);
                }
                break;
            case SidebarCommandType.SetWorkspacePath:
                if (typeof command.payload === 'string') {
                    pluginLog(sourceViewId, `changed root to ${this.formatLogFilePath(command.payload)}`);
                }
                break;
            case SidebarCommandType.SetStatus:
                if (command.payload) {
                    pluginLog(sourceViewId, String(command.payload));
                }
                break;
            case SidebarCommandType.SetError:
                if (command.payload) {
                    pluginLog(sourceViewId, `Error: ${String(command.payload)}`);
                }
                break;
            case SidebarCommandType.OpenWorkspaceFile:
                if (command.payload?.path) {
                    pluginLog(sourceViewId, `opened workspace ${this.formatLogFilePath(command.payload.path)}`);
                }
                break;
            case SidebarCommandType.SaveWorkspaceFile:
                if (command.payload?.path) {
                    pluginLog(sourceViewId, `saved workspace ${this.formatLogFilePath(command.payload.path)}`);
                }
                break;
            default:
                break;
        }
    }

    private formatLogFilePath(targetPath: string): string {
        return formatLogPath(this.cwd || this.launchCwd || process.cwd(), targetPath);
    }

    private async saveWorkspace(): Promise<void> {
        if (!this.config) {
            return;
        }

        this.pendingWorkspaceShortcutState = this.buildPersistedState();
        const picker = await this.activateWorkspacePicker();
        if (!picker) {
            this.pendingWorkspaceShortcutState = null;
            this.setStatusNotice(WORKSPACE_PICKER_UNAVAILABLE_MESSAGE, true);
            return;
        }

        await picker.beginWorkspaceShortcutSave(
            await this.resolveWorkspaceBrowserRoot(),
            WorkspaceShortcutManager.defaultFileName(this.launchCwd || this.cwd, this.workspaceShortcutPath),
        );

        this.sidebar.focus();
        this.refreshSidebar();
    }

    private async openWorkspacePicker(): Promise<void> {
        const picker = await this.activateWorkspacePicker();
        if (!picker) {
            this.setStatusNotice(WORKSPACE_PICKER_UNAVAILABLE_MESSAGE, true);
            return;
        }

        await picker.beginWorkspaceShortcutOpen(await this.resolveWorkspaceBrowserRoot());
        this.sidebar.focus();
        this.refreshSidebar();
    }

    private async openExternalFilePicker(): Promise<void> {
        const picker = await this.activateWorkspacePicker();
        if (!picker?.beginExternalFilePicker) {
            this.setStatusNotice(EXTERNAL_PICKER_UNAVAILABLE_MESSAGE, true);
            return;
        }

        await picker.beginExternalFilePicker(await this.resolveWorkspaceBrowserRoot());
        this.sidebar.focus();
        this.refreshSidebar();
    }

    private async openExternalFolderPicker(): Promise<void> {
        const picker = await this.activateWorkspacePicker();
        if (!picker?.beginExternalFolderPicker) {
            this.setStatusNotice(EXTERNAL_PICKER_UNAVAILABLE_MESSAGE, true);
            return;
        }

        await picker.beginExternalFolderPicker(await this.resolveWorkspaceBrowserRoot());
        this.sidebar.focus();
        this.refreshSidebar();
    }

    private async removeExternalEntry(): Promise<void> {
        const picker = await this.activateWorkspacePicker();
        if (!picker?.removeSelectedExternalEntry) {
            this.setStatusNotice(EXTERNAL_REMOVE_UNAVAILABLE_MESSAGE, true);
            return;
        }

        await this.applySidebarCommands(await Promise.resolve(picker.removeSelectedExternalEntry()));
        this.sidebar.focus();
        this.refreshSidebar();
    }

    private getWorkspaceShortcutPicker(): WorkspaceShortcutPickerPlugin | null {
        const picker = this.sidebarHost.getPlugin(EXPLORER_PLUGIN_ID);
        return isWorkspaceShortcutPickerPlugin(picker) ? picker : null;
    }

    private async activateWorkspacePicker(): Promise<WorkspaceShortcutPickerPlugin | null> {
        const picker = this.getWorkspaceShortcutPicker();
        if (!picker) {
            return null;
        }

        const activationCommands = this.sidebarHost.activateView(EXPLORER_PLUGIN_ID);
        await this.sidebarHost.waitForView(EXPLORER_PLUGIN_ID);
        await this.applySidebarCommands(activationCommands);
        return picker;
    }

    private async resolveWorkspaceBrowserRoot(): Promise<string> {
        const baseWorkspaceRoot = path.resolve(this.launchCwd || this.cwd || process.cwd());
        const configuredBasePath = this.config?.workspace.base_path?.trim() || DEFAULT_WORKSPACE_BROWSER_PATH;
        const resolvedConfiguredPath = path.resolve(baseWorkspaceRoot, configuredBasePath);

        if (await fs.pathExists(resolvedConfiguredPath)) {
            return resolvedConfiguredPath;
        }

        const parentWorkspaceRoot = path.dirname(baseWorkspaceRoot);
        if (await fs.pathExists(parentWorkspaceRoot)) {
            return parentWorkspaceRoot;
        }

        if (await fs.pathExists(baseWorkspaceRoot)) {
            return baseWorkspaceRoot;
        }

        return process.cwd();
    }

    private async saveWorkspaceFile(filePath: string): Promise<void> {
        const state = this.pendingWorkspaceShortcutState ?? this.buildPersistedState();
        const picker = this.getWorkspaceShortcutPicker();

        try {
            const savedPath = await WorkspaceShortcutManager.save(filePath, this.launchCwd || this.cwd, state);
            this.workspaceShortcutPath = savedPath;
            this.pendingWorkspaceShortcutState = null;
            await picker?.completeWorkspaceShortcutSave?.(savedPath);
            this.setStatusNotice(`${WORKSPACE_SAVED_PREFIX} ${savedPath}.`);
        } catch (error) {
            const errorMessage = this.formatWorkspaceCommandError(WORKSPACE_SAVE_FAILED_PREFIX, error);
            await picker?.failWorkspaceShortcutSave?.(errorMessage);
            this.setStatusNotice(errorMessage, true);
        }
    }

    private async openWorkspaceFile(filePath: string): Promise<void> {
        try {
            const workspaceShortcut = await WorkspaceShortcutManager.load(filePath);
            await this.restoreWorkspace(workspaceShortcut.workspaceRoot, workspaceShortcut.state);
            this.workspaceShortcutPath = workspaceShortcut.filePath;
            this.pendingWorkspaceShortcutState = null;
            this.setStatusNotice(`${WORKSPACE_OPENED_PREFIX} ${workspaceShortcut.filePath}.`);
        } catch (error) {
            this.setStatusNotice(this.formatWorkspaceCommandError(WORKSPACE_OPEN_FAILED_PREFIX, error), true);
        }
    }

    private async restoreWorkspace(workspaceRoot: string, state: PersistedState): Promise<void> {
        if (!this.config) {
            return;
        }

        this.disposeAllPaneSessions();
        this.resetSidebarLayoutState();
        this.sidebarHost.clearOpenFiles();
        this.initialState = state;
        this.cwd = workspaceRoot;
        this.launchCwd = workspaceRoot;
        this.defaultWorkspaceRoot = workspaceRoot;
        this.sidebarHost.setWorkspaceRoots([workspaceRoot], false);

        for (const pluginId of this.sidebarHost.getAllPluginIds()) {
            const plugin = this.sidebarHost.getPlugin(pluginId);
            plugin?.restoreState(workspaceRoot, state.sidebar_plugin_state[pluginId]);
        }

        this.outputPlugin?.restoreState(workspaceRoot, state.sidebar_plugin_state[this.outputPlugin.id]);
        this.syncOutputPluginViewOrder();

        const viewId = this.resolveRestoredSidebarViewId(state.sidebar_active_view || '');
        const activationCommands = viewId ? this.sidebarHost.activateView(viewId) : [];
        if (viewId) {
            await this.sidebarHost.waitForView(viewId);
        }

        this.initializePaneRuntime(state);
        await this.applySidebarCommands(activationCommands);
        this.refreshSidebar();
    }

    private resolveRestoredSidebarViewId(persistedView: string): string {
        if (!this.config) {
            return this.sidebarHost.getAllPluginIds()[0] || '';
        }

        const preferredViewId = VimaiApp.resolveInitialSidebarView(this.config.commands, persistedView);
        if (this.sidebarHost.getPlugin(preferredViewId)) {
            return preferredViewId;
        }

        if (this.sidebarHost.getPlugin(this.config.commands.pane1_left)) {
            return this.config.commands.pane1_left;
        }

        if (this.sidebarHost.getPlugin(this.config.commands.sidebar_default)) {
            return this.config.commands.sidebar_default;
        }

        return this.sidebarHost.getAllPluginIds()[0] || '';
    }

    private formatWorkspaceCommandError(prefix: string, error: unknown): string {
        return `${prefix}: ${error instanceof Error ? error.message : String(error)}`;
    }

    private async shutdown(): Promise<void> {
        this.stopNavClockTimer();
        if (this.shouldPersistState) {
            await StateManager.save(this.cwd, this.buildPersistedState());
        }

        this.disposeAllPaneSessions();
        this.pluginManager.stopAll();
        process.exit(0);
    }

    private initializePaneRuntime(state: PersistedState): void {
        const normalizedPaneCommands = VimaiApp.normalizePaneCommandState(state.pane_commands, state.layout);
        const panes = this.paneManager.restore(
            {
                layout: state.layout,
                focused: VimaiApp.normalizeFocusedPaneId(state.focused, state.layout),
                nextPaneId: state.next_pane_id,
                paneCommands: normalizedPaneCommands,
            },
            this.startupCommands,
        );

        this.syncPaneLayout(false);

        for (const pane of panes) {
            this.startPaneSession(pane);
        }

        this.syncPaneLayout(false);
    }

    private startPaneSession(pane: Pane): void {
        if (this.isManagedPane(pane.id)) {
            this.refreshManagedPane(pane.id);
            return;
        }

        if (this.panePtys.has(pane.id)) {
            return;
        }

        this.spawnPaneSession(pane, pane.lastCommand);
    }

    private spawnPaneSession(pane: Pane, startupCommand: string): PtySession {
        const pty = this.ptyManager.spawn(this.launchCwd, startupCommand);
        this.shellFallbackPaneIds.delete(pane.id);
        this.panePtys.set(pane.id, pty);
        pty.onData((data: string) => {
            pane.addData(data);
            if (NeovimService.isLaunchCommand(pane.lastCommand) && VimaiApp.outputLooksLikeShellFallback(data)) {
                this.shellFallbackPaneIds.add(pane.id);
            }
            const box = this.ensurePaneBox(pane);
            this.appendPaneOutput(box, data);
            this.refreshManagedPanes();
            this.scheduleExplorerRefreshFromEditor(pane);
            if (this.helpVisible) {
                this.helpBox.setFront();
            }
            this.screen.render();
        });

        pty.onExit?.(() => {
            if (this.panePtys.get(pane.id) === pty) {
                this.panePtys.delete(pane.id);
            }

            this.shellFallbackPaneIds.delete(pane.id);
        });

        return pty;
    }

    private scheduleExplorerRefreshFromEditor(pane: Pane | undefined): void {
        if (!pane || !NeovimService.isLaunchCommand(pane.lastCommand)) {
            return;
        }

        if (this.pendingExplorerRefreshTimeout) {
            clearTimeout(this.pendingExplorerRefreshTimeout);
        }

        this.pendingExplorerRefreshTimeout = setTimeout(() => {
            this.pendingExplorerRefreshTimeout = null;
            void this.refreshExplorerFromEditor();
        }, EXPLORER_EDITOR_REFRESH_DEBOUNCE_MS);
    }

    private async refreshExplorerFromEditor(): Promise<void> {
        const explorerPlugin = this.sidebarHost.getPlugin(EXPLORER_PLUGIN_ID) as RefreshableSidebarPlugin | null;
        await explorerPlugin?.refresh?.();

        if (this.sidebarHost.getActiveViewId() === EXPLORER_PLUGIN_ID) {
            this.refreshSidebar();
        }
    }

    private restartPaneSession(pane: Pane, startupCommand: string, focus: boolean): void {
        pane.clear();
        this.disposePaneSession(pane.id);
        this.spawnPaneSession(pane, startupCommand);
        this.syncPaneLayout(focus);
    }

    private ensurePaneBox(pane: Pane): PaneBoxElement {
        const existing = this.paneBoxes.get(pane.id);
        if (existing) {
            this.updatePaneBox(existing, pane);
            return existing;
        }

        const box = this.isManagedPane(pane.id)
            ? AppRenderer.createManagedPaneBox(this.screen, this.buildPaneLabel(pane))
            : AppRenderer.createPaneBox(this.screen, this.buildPaneLabel(pane));
        for (const entry of pane.buffer) {
            this.appendPaneOutput(box, entry);
        }

        box.on('click', mouse => {
            this.handleManagedPaneClick(pane.id, box, mouse);
        });

        box.on('focus', () => {
            this.paneManager.setActivePane(pane.id);
            this.syncPaneLayout(false);
        });

        if (pane.id === OUTPUT_PANE_ID) {
            box.on('keypress', (ch, key) => {
                void this.handleOutputPaneKey(ch ?? '', key, this.toNumber(box.height, 1));
            });
        }

        if (pane.id === BUFFER_LOG_PANE_ID) {
            box.on('keypress', (ch, key) => {
                void this.handleLogPaneKey(ch ?? '', key, box, this.toNumber(box.height, 1));
            });
        }

        this.paneBoxes.set(pane.id, box);
        this.updatePaneBox(box, pane);
        return box;
    }

    private updatePaneBox(box: PaneBoxElement, pane: Pane): void {
        const focused = this.screen.focused === box;
        box.setLabel(this.buildPaneLabel(pane, focused));
    }

    private handleManagedPaneClick(
        paneId: PaneId,
        box: PaneBoxElement,
        mouse?: blessed.Widgets.Events.IMouseEventArg,
    ): void {
        if (paneId === OUTPUT_PANE_ID) {
            this.handleOutputPaneClick(mouse, box);
            return;
        }

        this.paneManager.setActivePane(paneId);
        this.syncPaneLayout(true);
    }

    private handleOutputPaneClick(
        mouse: blessed.Widgets.Events.IMouseEventArg | undefined,
        box: PaneBoxElement,
    ): void {
        this.paneManager.setActivePane(OUTPUT_PANE_ID);

        const row = this.managedPaneMouseRow(box, mouse);
        if (row !== null) {
            this.outputPlugin?.handlePaneClick?.(row);
        }

        this.syncPaneLayout(true);
    }

    private managedPaneMouseRow(
        box: PaneBoxElement,
        mouse: blessed.Widgets.Events.IMouseEventArg | undefined,
    ): number | null {
        const bounds = box.lpos;
        if (!bounds || typeof mouse?.y !== 'number') {
            return null;
        }

        return mouse.y - bounds.yi - MANAGED_PANE_BORDER_OFFSET;
    }

    private appendPaneOutput(box: PaneBoxElement, data: string): void {
        if (typeof box.write === 'function') {
            try {
                box.write(data);
            } catch {
                // Safeguard against malformed terminal control sequences
            }
            return;
        }

        box.log?.(data);
    }

    private refreshPaneFocusStyles(): void {
        for (const [paneId, box] of this.paneBoxes.entries()) {
            const pane = this.paneManager.getPane(paneId);
            if (!pane) {
                continue;
            }

            this.updatePaneBox(box, pane);
        }
    }

    private refreshSidebarFocusStyles(): void {
        const navFocused = this.screen.focused === this.sidebarNav;
        this.sidebarNav.setLabel(VimaiApp.buildSidebarPanelLabel('NAV', navFocused));
        this.sidebarNav.style.label = { bold: true };

        const sidebarFocused = this.screen.focused === this.sidebar;
        const sidebarLabel = this.sidebarHost.getActiveView()?.label ?? 'explorer';
        this.sidebar.setLabel(VimaiApp.buildSidebarPanelLabel(sidebarLabel, sidebarFocused));
        this.sidebar.style.label = { bold: true };
    }

    private refreshFocusStyles(): void {
        this.refreshPaneFocusStyles();
        this.refreshSidebarFocusStyles();
    }

    private buildPaneLabel(pane: Pane, isFocused: boolean = false): string {
        if (pane.id === PRIMARY_PANE_ID) {
            return this.buildNamedPaneLabel(EDITOR_PANE_LABEL, isFocused);
        }

        if (pane.id === OUTPUT_PANE_ID) {
            return this.buildNamedPaneLabel(OUTPUT_PANE_LABEL, isFocused);
        }

        if (pane.id === BUFFER_LOG_PANE_ID) {
            return this.buildNamedPaneLabel(BUFFER_LOG_PANE_LABEL, isFocused);
        }

        const prefix = isFocused ? '*' : ' ';
        const command = pane.lastCommand.trim();
        const displayCommand = command.length > MAX_PANE_LABEL_COMMAND_LENGTH
            ? `${command.slice(0, MAX_PANE_LABEL_COMMAND_LENGTH - 1)}…`
            : command;
        return displayCommand
            ? ` ${prefix} PANE ${pane.id} ${displayCommand} `
            : ` ${prefix} PANE ${pane.id} `;
    }

    private buildNamedPaneLabel(label: string, isFocused: boolean): string {
        const prefix = isFocused ? '*' : ' ';
        return ` ${prefix} ${label} `;
    }

    private syncPaneLayout(focusActivePane: boolean): void {
        const contentArea = this.contentArea();
        const rects: Array<[PaneId, Rect]> = [];
        LayoutManager.computeLayoutRects(this.paneManager.getLayout(), contentArea, rects);
        const visiblePaneIds = new Set(rects.map(([paneId]) => paneId));

        for (const pane of this.paneManager.getAllPanes()) {
            this.ensurePaneBox(pane);
        }

        for (const [paneId, rect] of rects) {
            const pane = this.paneManager.getPane(paneId);
            if (!pane) {
                continue;
            }

            const box = this.ensurePaneBox(pane);
            AppRenderer.applyRect(box, {
                x: rect.x,
                y: rect.y,
                width: Math.max(MIN_CONTENT_WIDTH, rect.width),
                height: Math.max(MIN_CONTENT_HEIGHT, rect.height),
            });
            box.show();
            this.updatePaneBox(box, pane);

            const pty = this.panePtys.get(paneId);
            if (pty?.resize) {
                pty.resize(
                    Math.max(1, this.toNumber(box.width, rect.width) - 2),
                    Math.max(1, this.toNumber(box.height, rect.height) - 2),
                );
            }
        }

        for (const [paneId, box] of this.paneBoxes.entries()) {
            if (!visiblePaneIds.has(paneId)) {
                box.hide();
            }
        }

        if (focusActivePane && !this.helpVisible) {
            this.focusActivePaneBox();
        }

        this.refreshManagedPanes();
        this.refreshFocusStyles();

        if (this.helpVisible) {
            this.helpBox.setFront();
        }

        this.screen.render();
    }

    private focusActivePaneBox(): void {
        const box = this.paneBoxes.get(this.paneManager.getActivePaneId());
        if (box) {
            box.focus();
            box.setFront();
        }
    }

    private focusNextPane(): void {
        this.focusRelativeTarget(1);
    }

    private focusPreviousPane(): void {
        this.focusRelativeTarget(-1);
    }

    private focusRelativeTarget(step: 1 | -1): void {
        const nextTarget = VimaiApp.resolveRelativeFocusTarget(
            this.buildFocusTargets(),
            this.currentFocusTarget(),
            step,
        );
        if (nextTarget === null) {
            return;
        }

        this.focusTarget(nextTarget);
    }

    private buildFocusTargets(): FocusTarget[] {
        const paneIds: PaneId[] = [];
        LayoutManager.collectLeafIds(this.paneManager.getLayout(), paneIds);
        return VimaiApp.buildFocusTargets(paneIds);
    }

    private currentFocusTarget(): FocusTarget {
        if (this.screen.focused === this.sidebarNav) {
            return SIDEBAR_NAV_FOCUS_TARGET;
        }

        if (this.screen.focused === this.sidebar) {
            return SIDEBAR_FOCUS_TARGET;
        }

        return this.paneManager.getActivePaneId();
    }

    private focusTarget(target: FocusTarget): void {
        if (target === SIDEBAR_NAV_FOCUS_TARGET) {
            this.sidebarNav.focus();
            this.refreshFocusStyles();
            this.screen.render();
            return;
        }

        if (target === SIDEBAR_FOCUS_TARGET) {
            this.sidebar.focus();
            this.refreshFocusStyles();
            this.screen.render();
            return;
        }

        this.paneManager.setActivePane(target);
        this.syncPaneLayout(true);
    }

    private splitFocusedPane(direction: SplitDirection): void {
        const pane = this.paneManager.splitFocused(direction);
        if (!pane) {
            return;
        }

        this.startPaneSession(pane);
        this.syncPaneLayout(true);
    }

    private addTabToFocusedPane(): void {
        const pane = this.paneManager.addTabFocused();
        if (!pane) {
            return;
        }

        this.startPaneSession(pane);
        this.syncPaneLayout(true);
    }

    private closeFocusedPane(): void {
        const pane = this.paneManager.closeFocusedPane();
        if (!pane) {
            return;
        }

        this.disposePaneSession(pane.id);
        this.syncPaneLayout(true);
    }

    private async resetPaneRuntime(): Promise<void> {
        const workspaceRoot = path.resolve(this.defaultWorkspaceRoot || this.launchCwd || this.cwd || process.cwd());

        this.disposeAllPaneSessions();
        this.resetSidebarLayoutState();
        this.cwd = workspaceRoot;
        this.launchCwd = workspaceRoot;
        this.sidebarHost.setWorkspaceRoots([workspaceRoot]);
        await this.sidebarHost.waitForView(this.sidebarHost.getActiveViewId());

        const panes = this.paneManager.reset(this.startupCommands);
        for (const pane of panes) {
            this.startPaneSession(pane);
        }

        this.refreshSidebar();
        this.syncPaneLayout(true);
    }

    private resizeFocusedPaneWidth(step: number): void {
        if (this.isFocusedWithin(this.sidebar) || this.isFocusedWithin(this.sidebarNav)) {
            this.resizeSidebarWidth(step);
            return;
        }

        if (this.paneManager.resizeFocusedWidth(step)) {
            this.syncPaneLayout(true);
        }
    }

    private resizeFocusedPaneHeight(step: number): void {
        if (this.isFocusedWithin(this.sidebarNav)) {
            this.resizeSidebarNavHeight(step);
            return;
        }

        if (this.isFocusedWithin(this.sidebar)) {
            this.resizeSidebarNavHeight(-step);
            return;
        }

        if (this.paneManager.resizeFocusedHeight(step)) {
            this.syncPaneLayout(true);
        }
    }

    private resetSidebarLayoutState(): void {
        this.sidebarWidthRatio = SIDEBAR_WIDTH_RATIO;
        this.sidebarNavHeightRatio = SIDEBAR_NAV_HEIGHT_RATIO;
    }

    private resizeSidebarWidth(step: number): void {
        const screenWidth = Math.max(1, this.toNumber(this.screen.width, DEFAULT_SCREEN_WIDTH));
        const minRatio = Math.min(1, MIN_SIDEBAR_WIDTH / screenWidth);
        const maxRatio = Math.max(minRatio, (screenWidth - MIN_CONTENT_WIDTH) / screenWidth);

        this.sidebarWidthRatio = Math.min(maxRatio, Math.max(minRatio, this.sidebarWidthRatio + step));
        this.refreshSidebar();
        this.syncPaneLayout(false);
    }

    private resizeSidebarNavHeight(step: number): void {
        const screenHeight = Math.max(1, this.toNumber(this.screen.height, DEFAULT_SCREEN_HEIGHT));
        const layoutHeight = Math.max(1, VimaiApp.layoutHeight(screenHeight));
        const minRatio = Math.min(1, MIN_SIDEBAR_NAV_HEIGHT / layoutHeight);
        const maxRatio = Math.max(minRatio, (layoutHeight - MIN_SIDEBAR_CONTENT_HEIGHT) / layoutHeight);

        this.sidebarNavHeightRatio = Math.min(maxRatio, Math.max(minRatio, this.sidebarNavHeightRatio + step));
        this.refreshSidebar();
        this.syncPaneLayout(false);
    }

    private openFileInTargetPane(filePath: string, focus: boolean, addToOpenEditors: boolean): void {
        const swapAction = this.config?.explorer.swap_file_action ?? 'delete';
        const swapResult = processSwapFiles(filePath, swapAction, this.launchCwd || this.cwd);
        if (swapResult.deletedSwapFiles.length > 0) {
            const activeViewId = this.sidebarHost.getActiveViewId() || 'explorer';
            for (const deletedFile of swapResult.deletedSwapFiles) {
                pluginLog(activeViewId, `Deleted swap file: ${deletedFile}`);
            }
        }

        const targetPaneId = VimaiApp.resolveOpenTargetPaneId(
            this.paneManager.getAllPanes().map(pane => pane.id),
            this.paneManager.getActivePaneId(),
        );
        const pane = targetPaneId === null ? undefined : this.paneManager.getPane(targetPaneId);
        if (!pane) {
            return;
        }

        if (NeovimService.isLaunchCommand(pane.lastCommand) && this.shouldRestartNeovimPane(pane.id, pane.buffer)) {
            const reopenCommand = NeovimService.buildOpenCommand(pane.lastCommand, filePath);
            this.restartPaneSession(pane, reopenCommand, focus);
            return;
        }

        const pty = this.panePtys.get(pane.id);
        if (!pty) {
            const reopenBaseCommand = NeovimService.isLaunchCommand(pane.lastCommand)
                ? pane.lastCommand
                : this.startupCommands.primary;
            const reopenCommand = NeovimService.buildOpenCommand(reopenBaseCommand, filePath);
            this.restartPaneSession(pane, reopenCommand, focus);
            return;
        }

        if (NeovimService.isLaunchCommand(pane.lastCommand)) {
            const paneCommand = NeovimService.buildPaneOpenCommand(filePath, addToOpenEditors);
            pty.write(`${paneCommand}\r`);
        } else {
            const openCommand = NeovimService.buildOpenCommand(this.startupCommands.primary, filePath);
            pty.write(`${openCommand}\r`);
        }

        if (focus) {
            this.paneManager.setActivePane(pane.id);
            this.syncPaneLayout(true);
        }
    }

    private runCommandInTerminalPane(payload: RunCommandPayload): void {
        const pane = this.resolveRunCommandPane(payload.paneId);
        if (!pane) {
            return;
        }

        const pty = this.ensureRunCommandPane(pane);
        if (!pty) {
            return;
        }

        const command = this.buildTerminalPaneCommand(payload.command, payload.cwd);
        if (!command) {
            return;
        }

        pty.write(`${command}\r`);
        if (payload.focus !== false) {
            this.paneManager.setActivePane(pane.id);
            this.syncPaneLayout(true);
        }
    }

    private resolveRunCommandPane(preferredPaneId?: PaneId): Pane | null {
        if (typeof preferredPaneId === 'number') {
            const preferredPane = this.paneManager.getPane(preferredPaneId);
            if (preferredPane && !this.isManagedPane(preferredPane.id)) {
                return preferredPane;
            }
        }

        const secondaryPane = this.paneManager.getPane(SECONDARY_PANE_ID);
        if (secondaryPane && !this.isManagedPane(secondaryPane.id)) {
            return secondaryPane;
        }

        const candidates = this.paneManager.getAllPanes().filter(candidate => !this.isManagedPane(candidate.id));
        return candidates.find(candidate => candidate.id !== PRIMARY_PANE_ID) ?? candidates[0] ?? null;
    }

    private ensureRunCommandPane(pane: Pane): PtySession | null {
        const hasPty = this.panePtys.has(pane.id);
        if (hasPty && !NeovimService.isLaunchCommand(pane.lastCommand)) {
            return this.panePtys.get(pane.id) ?? null;
        }

        pane.lastCommand = '';
        if (hasPty) {
            this.restartPaneSession(pane, '', false);
        } else {
            this.startPaneSession(pane);
        }

        return this.panePtys.get(pane.id) ?? null;
    }

    private buildTerminalPaneCommand(command: string, cwd?: string): string {
        const trimmedCommand = command.trim();
        if (!trimmedCommand) {
            return '';
        }

        if (!cwd) {
            return trimmedCommand;
        }

        if (process.platform === 'win32') {
            return `cd /d ${this.windowsShellQuote(cwd)} && ${trimmedCommand}`;
        }

        return `cd ${this.posixShellQuote(cwd)} && ${trimmedCommand}`;
    }

    private posixShellQuote(value: string): string {
        if (!value) {
            return "''";
        }

        return `'${value.replace(/'/g, `'\\''`)}'`;
    }

    private windowsShellQuote(value: string): string {
        return `"${value.replace(/"/g, '""')}"`;
    }

    private toggleHelp(force?: boolean): void {
        const nextVisible = force ?? !this.helpVisible;
        if (nextVisible === this.helpVisible || !this.config) {
            return;
        }

        if (nextVisible) {
            this.focusTargetBeforeHelp = this.screen.focused === this.sidebarNav
                ? 'sidebarNav'
                : this.screen.focused === this.sidebar
                    ? 'sidebar'
                    : 'pane';
            this.helpBox.setContent(VimaiApp.buildShortcutHelpLines(this.config).join('\n'));
            this.helpVisible = true;
            this.helpBox.show();
            this.helpBox.setFront();
            this.helpBox.focus();
        } else {
            this.helpVisible = false;
            this.helpBox.hide();
            if (this.focusTargetBeforeHelp === 'sidebarNav') {
                this.sidebarNav.focus();
            } else if (this.focusTargetBeforeHelp === 'sidebar') {
                this.sidebar.focus();
            } else {
                this.focusActivePaneBox();
            }
        }

        this.refreshFocusStyles();
        this.screen.render();
    }

    private setStatusNotice(message: string, isError: boolean = false): void {
        this.statusBarNotice = isError ? `Error: ${message}` : message;
        this.refreshStatusBar();
        this.screen.render();
    }

    private appendSystemMessage(message: string, isError: boolean = false): void {
        this.setStatusNotice(message, isError);

        const activePane = this.paneManager.getActivePane();
        const pane = activePane && !this.isManagedPane(activePane.id)
            ? activePane
            : this.paneManager.getPane(PRIMARY_PANE_ID) ?? this.paneManager.getAllPanes().find(candidate => !this.isManagedPane(candidate.id));
        if (!pane) {
            this.screen.render();
            return;
        }

        const formatted = isError ? `{red-fg}${message}{/red-fg}` : message;
        pane.addData(message);
        const box = this.ensurePaneBox(pane);
        if (typeof box.write === 'function') {
            box.write(`${message}\r\n`);
        } else {
            box.log?.(formatted);
        }
        this.screen.render();
    }

    private getFocusedPty(): PtySession | null {
        return this.panePtys.get(this.paneManager.getActivePaneId()) ?? null;
    }

    private disposePaneSession(paneId: PaneId): void {
        const pty = this.panePtys.get(paneId);
        pty?.kill?.();
        this.panePtys.delete(paneId);
        this.shellFallbackPaneIds.delete(paneId);

        const box = this.paneBoxes.get(paneId);
        box?.destroy();
        this.paneBoxes.delete(paneId);
    }

    private disposeAllPaneSessions(): void {
        if (this.pendingExplorerRefreshTimeout) {
            clearTimeout(this.pendingExplorerRefreshTimeout);
            this.pendingExplorerRefreshTimeout = null;
        }

        for (const paneId of Array.from(this.panePtys.keys())) {
            this.disposePaneSession(paneId);
        }
    }

    private buildPersistedState(): PersistedState {
        return {
            ...this.initialState,
            next_pane_id: this.paneManager.getNextPaneId(),
            focused: this.paneManager.getActivePaneId(),
            layout: this.paneManager.getLayout(),
            pane_commands: {
                ...this.initialState.pane_commands,
                ...this.paneManager.getPaneCommandState(),
            },
            sidebar_active_view: this.sidebarHost.getActiveViewId(),
            sidebar_plugin_state: this.sidebarHost.persistedPluginState(),
        };
    }

    private contentArea(): Rect {
        const rawWidth = this.toNumber(this.screen.width, DEFAULT_SCREEN_WIDTH);
        const rawHeight = this.toNumber(this.screen.height, DEFAULT_SCREEN_HEIGHT);
        const screenWidth = rawWidth > 1 ? rawWidth : DEFAULT_SCREEN_WIDTH;
        const screenHeight = rawHeight > 1 ? rawHeight : DEFAULT_SCREEN_HEIGHT;
        const layoutHeight = VimaiApp.layoutHeight(screenHeight);
        const minSidebarWidth = Math.min(screenWidth, MIN_SIDEBAR_WIDTH);
        const maxSidebarWidth = Math.max(minSidebarWidth, screenWidth - MIN_CONTENT_WIDTH);
        const sidebarWidth = Math.min(maxSidebarWidth, Math.max(minSidebarWidth, Math.floor(screenWidth * this.sidebarWidthRatio)));
        const minSidebarNavHeight = Math.min(layoutHeight, MIN_SIDEBAR_NAV_HEIGHT);
        const maxSidebarNavHeight = Math.max(minSidebarNavHeight, layoutHeight - MIN_SIDEBAR_CONTENT_HEIGHT);
        const sidebarNavHeight = Math.min(
            maxSidebarNavHeight,
            Math.max(minSidebarNavHeight, Math.floor(layoutHeight * this.sidebarNavHeightRatio)),
        );

        this.sidebarNav.top = 0;
        this.sidebarNav.left = 0;
        this.sidebarNav.width = sidebarWidth;
        this.sidebarNav.height = sidebarNavHeight;

        this.sidebar.top = sidebarNavHeight;
        this.sidebar.left = 0;
        this.sidebar.width = sidebarWidth;
        this.sidebar.height = Math.max(1, layoutHeight - sidebarNavHeight);

        this.statusBar.top = layoutHeight;
        this.statusBar.left = 0;
        this.statusBar.width = screenWidth;
        this.statusBar.height = STATUS_BAR_HEIGHT;

        this.refreshStatusBar();

        return {
            x: sidebarWidth,
            y: 0,
            width: Math.max(1, screenWidth - sidebarWidth),
            height: layoutHeight,
        };
    }

    private isManagedPane(paneId: PaneId): boolean {
        return paneId === OUTPUT_PANE_ID || paneId === BUFFER_LOG_PANE_ID;
    }

    private refreshManagedPanes(): void {
        this.refreshManagedPane(OUTPUT_PANE_ID);
        this.refreshManagedPane(BUFFER_LOG_PANE_ID);
    }

    private refreshManagedPane(paneId: PaneId): void {
        const pane = this.paneManager.getPane(paneId);
        if (!pane) {
            return;
        }

        const lines = paneId === OUTPUT_PANE_ID
            ? this.outputPlugin?.navigationLines() ?? ['No views available']
            : this.outputPlugin?.detailLines() ?? ['Logs unavailable'];

        pane.setBuffer(lines);
        const box = this.ensurePaneBox(pane);
        box.setContent(lines.join('\n'));
        if (paneId === BUFFER_LOG_PANE_ID) {
            box.setScroll?.(this.outputPlugin?.scroll() ?? 0);
        }
    }

    private async handleOutputPaneKey(ch: string, key: blessed.Widgets.Events.IKeyEventArg, paneHeight: number): Promise<void> {
        if (!this.config || !this.outputPlugin) {
            return;
        }

        const commands = this.outputPlugin.handlePaneKey(ch, key, this.config, Math.max(1, paneHeight - 1));
        if (commands === null) {
            return;
        }

        if (commands.length > 0) {
            await this.applySidebarCommands(commands);
            this.refreshSidebar();
            return;
        }

        this.refreshManagedPanes();
        this.screen.render();
    }

    private async handleLogPaneKey(
        _ch: string,
        key: blessed.Widgets.Events.IKeyEventArg,
        box: PaneBoxElement,
        paneHeight: number,
    ): Promise<void> {
        if (!this.config || !this.outputPlugin) {
            return;
        }

        if (InputDispatcher.matchesShortcutBindings(key, this.config.shortcuts.nav_left)) {
            this.focusTarget(OUTPUT_PANE_ID);
            return;
        }

        if (InputDispatcher.matchesShortcutBindings(key, this.config.shortcuts.nav_up)) {
            box.scroll?.(-1);
        } else if (InputDispatcher.matchesShortcutBindings(key, this.config.shortcuts.nav_down)) {
            box.scroll?.(1);
        } else if (InputDispatcher.matchesShortcutBindings(key, this.config.shortcuts.nav_page_up)) {
            box.scroll?.(-Math.max(1, paneHeight - 1));
        } else if (InputDispatcher.matchesShortcutBindings(key, this.config.shortcuts.nav_page_down)) {
            box.scroll?.(Math.max(1, paneHeight - 1));
        } else if (InputDispatcher.matchesShortcutBindings(key, this.config.shortcuts.log_top)) {
            box.setScroll?.(0);
        } else if (InputDispatcher.matchesShortcutBindings(key, this.config.shortcuts.log_bottom)) {
            box.setScroll?.(Number.MAX_SAFE_INTEGER);
        } else {
            return;
        }

        this.outputPlugin.setScroll(box.getScroll?.() ?? this.outputPlugin.scroll());
        this.screen.render();
    }

    private toNumber(value: number | string | undefined, fallback: number): number {
        if (typeof value === 'number') {
            return value;
        }

        if (typeof value === 'string') {
            const parsed = Number.parseInt(value, 10);
            if (Number.isFinite(parsed)) {
                return parsed;
            }
        }

        return fallback;
    }

    private isFocusedWithin(target: blessed.Widgets.BlessedElement): boolean {
        let current: blessed.Widgets.BlessedElement | null = this.screen.focused as blessed.Widgets.BlessedElement | null;

        while (current) {
            if (current === target) {
                return true;
            }

            current = (current.parent as blessed.Widgets.BlessedElement | undefined) ?? null;
        }

        return false;
    }

    private refreshStatusBar(): void {
        if (!this.config) {
            return;
        }

        const baseContent = VimaiApp.buildStatusBarContent(this.config);
        this.statusBar.setContent(
            this.statusBarNotice
                ? `${baseContent}${STATUS_BAR_SEGMENT_SEPARATOR}${this.statusBarNotice}`
                : baseContent,
        );
    }

    private shouldRestartNeovimPane(paneId: PaneId, buffer: string[]): boolean {
        return !this.panePtys.has(paneId)
            || this.shellFallbackPaneIds.has(paneId)
            || VimaiApp.outputLooksLikeShellFallback(buffer.slice(-10).join(''));
    }

    private static outputLooksLikeShellFallback(output: string): boolean {
        return SHELL_FALLBACK_PATTERNS.some(pattern => pattern.test(output));
    }
}
