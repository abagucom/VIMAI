import fs from 'fs-extra';
import path from 'path';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const screenHandlers = new Map<string, Array<(...args: any[]) => void>>();
const sidebarNavHandlers = new Map<string, Array<(...args: any[]) => void>>();
const sidebarHandlers = new Map<string, Array<(...args: any[]) => void>>();
const helpBoxHandlers = new Map<string, Array<(...args: any[]) => void>>();

const screen = {
    render: vi.fn(),
    focused: null,
    on: vi.fn((event: string, handler: (...args: any[]) => void) => {
        screenHandlers.set(event, [...(screenHandlers.get(event) || []), handler]);
    }),
} as any;

const sidebarNav = {
    on: vi.fn((event: string, handler: (...args: any[]) => void) => {
        sidebarNavHandlers.set(event, [...(sidebarNavHandlers.get(event) || []), handler]);
    }),
    focus: vi.fn(() => {
        screen.focused = sidebarNav;
    }),
    setItems: vi.fn(),
    select: vi.fn(),
    setLabel: vi.fn(),
    style: {},
} as any;

const sidebar = {
    on: vi.fn((event: string, handler: (...args: any[]) => void) => {
        sidebarHandlers.set(event, [...(sidebarHandlers.get(event) || []), handler]);
    }),
    focus: vi.fn(() => {
        screen.focused = sidebar;
    }),
    setItems: vi.fn(),
    select: vi.fn(),
    setLabel: vi.fn(),
    style: {},
} as any;

const helpBox = {
    on: vi.fn((event: string, handler: (...args: any[]) => void) => {
        helpBoxHandlers.set(event, [...(helpBoxHandlers.get(event) || []), handler]);
    }),
    hide: vi.fn(),
    show: vi.fn(),
    focus: vi.fn(),
    setFront: vi.fn(),
    setContent: vi.fn(),
} as any;

const statusBar = {
    setContent: vi.fn(),
} as any;

const spawnedPtys: Array<any> = [];
const spawnPty = vi.fn((cwd: string, startupCommand: string) => {
    const session = {
        cwd,
        startupCommand,
        write: vi.fn(),
        kill: vi.fn(),
        onData: vi.fn(),
        onExit: vi.fn((handler: () => void) => {
            session.exitHandler = handler;
        }),
        exitHandler: undefined as (() => void) | undefined,
    };
    spawnedPtys.push(session);
    return session;
});

vi.mock('../../src/app/rendering.js', () => ({
    AppRenderer: {
        createScreen: () => screen,
        createSidebarNav: () => sidebarNav,
        createSidebar: () => sidebar,
        createStatusBar: () => statusBar,
        createHelpBox: () => helpBox,
        createPaneBox: vi.fn(),
        createManagedPaneBox: vi.fn((_screenArg: any, _label: string) => ({
            on: vi.fn(),
            focus: vi.fn(),
            setFront: vi.fn(),
            setLabel: vi.fn(),
            setContent: vi.fn(),
            show: vi.fn(),
            hide: vi.fn(),
            destroy: vi.fn(),
            style: {},
            width: 20,
            height: 8,
        })),
        applyRect: vi.fn(),
    },
}));

vi.mock('../../src/core/pty.manager.js', () => ({
    PtyManager: class {
        spawn = spawnPty;
    },
}));

import { VimaiApp } from '../../src/app/app.js';
import { BUFFER_LOG_PANE_ID, OUTPUT_PANE_ID, PRIMARY_PANE_ID, SECONDARY_PANE_ID } from '../../src/core/pane/pane.js';
import { StateManager } from '../../src/core/state.js';

async function flushAsyncWork(): Promise<void> {
    await new Promise(resolve => setImmediate(resolve));
}

describe('VimaiApp NAV selection', () => {
    beforeEach(() => {
        vi.clearAllMocks();
        screenHandlers.clear();
        sidebarNavHandlers.clear();
        sidebarHandlers.clear();
        helpBoxHandlers.clear();
        screen.focused = null;
        screen.width = 120;
        screen.height = 40;
        spawnedPtys.length = 0;
        spawnPty.mockClear();
    });

    it('activates the highlighted sidebar view when NAV selection changes', async () => {
        const app = new VimaiApp('/workspace');
        const applySidebarCommands = vi.fn().mockResolvedValue(undefined);
        const refreshSidebar = vi.fn();
        const activateView = vi.fn().mockReturnValue([]);
        const waitForView = vi.fn().mockResolvedValue(undefined);

        sidebar.focus.mockClear();

        (app as any).applySidebarCommands = applySidebarCommands;
        (app as any).refreshSidebar = refreshSidebar;
        (app as any).sidebarHost = {
            getAllPluginIds: vi.fn().mockReturnValue(['explorer', 'search', 'git']),
            getActiveViewId: vi.fn().mockReturnValue('explorer'),
            activateView,
            waitForView,
        };

        const handlers = sidebarNavHandlers.get('select item') || [];
        expect(handlers.length).toBeGreaterThan(0);

        handlers[0](null, 1);
        await flushAsyncWork();

        expect(activateView).toHaveBeenCalledWith('search');
        expect(waitForView).toHaveBeenCalledWith('search');
        expect(applySidebarCommands).toHaveBeenCalledWith([]);
        expect(refreshSidebar).toHaveBeenCalledTimes(1);
        expect(sidebar.focus).not.toHaveBeenCalled();
    });

    it('waits for active view refresh after changing the workspace root', async () => {
        const app = new VimaiApp('/workspace');
        let resolveReady: (() => void) | undefined;
        const waitForView = vi.fn().mockImplementation(() => new Promise<void>(resolve => {
            resolveReady = resolve;
        }));

        (app as any).sidebarHost = {
            setWorkspaceRoots: vi.fn(),
            getActiveViewId: vi.fn().mockReturnValue('explorer'),
            waitForView,
        };

        const pending = (app as any).applySidebarCommands([{ type: 'SetWorkspacePath', payload: '/workspace/subdir' }]);
        await Promise.resolve();

        expect(waitForView).toHaveBeenCalledWith('explorer');
        expect((app as any).cwd).toBe('/workspace/subdir');
        expect((app as any).launchCwd).toBe('/workspace/subdir');

        resolveReady?.();
        await pending;
    });

    it('writes human-readable file activity logs for the active plugin', async () => {
        const app = new VimaiApp('/workspace');
        const explorerLogPath = path.join(process.cwd(), 'temp', 'explorer.log');

        await fs.remove(explorerLogPath);

        (app as any).sidebarHost = {
            getActiveViewId: vi.fn().mockReturnValue('explorer'),
            trackOpenFile: vi.fn(),
            waitForView: vi.fn().mockResolvedValue(undefined),
            setWorkspaceRoots: vi.fn(),
        };
        (app as any).openFileInTargetPane = vi.fn();

        await (app as any).applySidebarCommands([
            { type: 'OpenFile', payload: { path: '/workspace/src/app.ts', focus: false, add_to_open_editors: false } },
            { type: 'SetWorkspacePath', payload: '/workspace/src' },
            { type: 'SetStatus', payload: 'Expanded src' },
        ]);

        const content = await fs.readFile(explorerLogPath, 'utf-8');
        expect(content).toContain('src/app.ts previewed');
        expect(content).toContain('changed root to src');
        expect(content).toContain('Expanded src');
    });

    it('clears stale built-in plugin logs during setup', async () => {
        const app = new VimaiApp('/workspace');
        const pluginId = `clear-log-test-${Date.now()}`;
        const logPath = path.join(process.cwd(), 'temp', `${pluginId}.log`);
        const builtinPluginIdsSpy = vi.spyOn(VimaiApp, 'builtinPluginIds').mockResolvedValue([pluginId]);

        try {
            await fs.outputFile(logPath, 'stale log line\n');
            (app as any).createBuiltinPlugins = vi.fn().mockReturnValue([]);

            await (app as any).setupPlugins({ sidebar_plugin_state: {} }, 'explorer');

            const pluginLogExists = await fs.pathExists(logPath);
            if (pluginLogExists) {
                const content = await fs.readFile(logPath, 'utf-8');
                expect(content).not.toContain('stale log line');
                return;
            }

            expect(pluginLogExists).toBe(false);
        } finally {
            builtinPluginIdsSpy.mockRestore();
        }
    });

    it('initializes sidebar plugins with the configured workspace root before first render', async () => {
        const app = new VimaiApp('/workspace');
        const restoreState = vi.fn();
        const onRootsChanged = vi.fn();
        const builtinPluginIdsSpy = vi.spyOn(VimaiApp, 'builtinPluginIds').mockResolvedValue(['explorer']);

        try {
            (app as any).createBuiltinPlugins = vi.fn().mockReturnValue([{
                id: 'explorer',
                label: 'explorer',
                commandLabel: vi.fn().mockReturnValue('explorer'),
                renderLines: vi.fn().mockReturnValue([]),
                handleKey: vi.fn().mockReturnValue([]),
                handleClick: vi.fn().mockReturnValue([]),
                restoreState,
                persistState: vi.fn().mockReturnValue({}),
                onRootsChanged,
            }]);

            (app as any).sidebarHost.setWorkspaceRoots(['/configured']);
            await (app as any).setupPlugins({ sidebar_plugin_state: {} }, 'explorer', { output: { logs_pane_line_count: 100 } }, '/configured');

            expect((app as any).createBuiltinPlugins).toHaveBeenCalledWith('explorer', { output: { logs_pane_line_count: 100 } }, '/configured', [], [], []);
            expect(restoreState).toHaveBeenCalledWith('/configured', undefined);
            expect(onRootsChanged).toHaveBeenCalledWith(['/configured']);
        } finally {
            builtinPluginIdsSpy.mockRestore();
        }
    });

    it('labels pane 3 as editor', () => {
        const app = new VimaiApp('/workspace');

        expect((app as any).buildPaneLabel({ id: PRIMARY_PANE_ID, lastCommand: 'nvim -p' }, false)).toBe('   EDITOR ');
        expect((app as any).buildPaneLabel({ id: PRIMARY_PANE_ID, lastCommand: 'nvim -p' }, true)).toBe(' * EDITOR ');
    });

    it('syncs explorer selection into the sidebar list without leaving the sync flag set', () => {
        const app = new VimaiApp('/workspace');

        (app as any).refreshManagedPanes = vi.fn();
        (app as any).sidebarHost = {
            getAllPluginIds: vi.fn().mockReturnValue(['explorer']),
            getActiveViewId: vi.fn().mockReturnValue('explorer'),
            getActiveView: vi.fn().mockReturnValue({ id: 'explorer', label: 'explorer', selectedIndex: () => 1 }),
            renderActiveLines: vi.fn().mockReturnValue(['  file1.ts', '> subdir']),
        };

        sidebar.setItems.mockClear();
        sidebar.select.mockClear();

        (app as any).refreshSidebar();

        expect(sidebar.setItems).toHaveBeenCalledWith(['  file1.ts', '> subdir']);
        expect(sidebar.select).toHaveBeenCalledWith(1);
        expect(sidebar.vimaiSyncingSelection).toBe(false);
    });

    it('computes sidebar geometry before the first plugin render so AICoder gets the real viewport', () => {
        const app = new VimaiApp('/workspace');
        const renderActiveLines = vi.fn().mockReturnValue(['  Provider: Ollama [+] | Model: qwen3.5:9b [+]', '  ┌ Prompt ─┐']);

        sidebar.width = undefined;
        sidebar.height = undefined;
        sidebar.setItems.mockClear();

        (app as any).sidebarHost = {
            getAllPluginIds: vi.fn().mockReturnValue(['aicoder']),
            getActiveViewId: vi.fn().mockReturnValue('aicoder'),
            getActiveView: vi.fn().mockReturnValue({ id: 'aicoder', label: 'aicoder', selectedIndex: () => 1 }),
            renderActiveLines,
        };

        (app as any).refreshManagedPanes = vi.fn();
        (app as any).refreshSidebar();

        expect(renderActiveLines).toHaveBeenCalledWith(28, 26);
        expect(sidebar.setItems).toHaveBeenCalledWith([
            '  Provider: Ollama [+] | Model: qwen3.5:9b [+]',
            '  ┌ Prompt ─┐',
        ]);
    });

    it('updates the status bar from configured shortcuts', () => {
        const app = new VimaiApp('/workspace');

        (app as any).config = {
            shortcuts: {
                base_shortcut: 'alt+shift',
                split_vertical: ['alt+shift+v'],
                split_horizontal: ['alt+shift+s'],
                focus_next: ['alt+shift+n'],
                focus_previous: ['alt+shift+p'],
                resize_width_increase: ['alt+shift+l'],
                resize_width_decrease: ['alt+shift+h'],
                resize_height_increase: ['alt+shift+k'],
                resize_height_decrease: ['alt+shift+j'],
                file_search_popup: ['alt+shift+e'],
                search: ['alt+shift+f'],
                command_palette: ['alt+shift+c'],
                reset_layout: ['alt+shift+r'],
                save_workspace: ['alt+shift+w'],
                help: ['alt+shift+m'],
                quit: ['alt+shift+q'],
            },
        };

        statusBar.setContent.mockClear();

        (app as any).refreshStatusBar();

        expect(statusBar.setContent).toHaveBeenCalledWith(
            'Base alt+shift  |  File Search base+e  |  Search base+f  |  Palette base+c  |  Split base+v,s  |  Resize base+h,j,k,l  |  Focus base+n,p  |  Reset base+r  |  Save WS base+w  |  Help base+m  |  Quit base+q'
        );
    });

    it('resizes sidebar geometry without moving focus into editor panes', () => {
        const app = new VimaiApp('/workspace');
        const paneManager = (app as any).paneManager;
        const resizeFocusedWidth = vi.spyOn(paneManager, 'resizeFocusedWidth');
        const resizeFocusedHeight = vi.spyOn(paneManager, 'resizeFocusedHeight');

        (app as any).contentArea();
        const initialSidebarWidth = Number(sidebar.width);

        screen.focused = sidebar;
        (app as any).resizeFocusedPaneWidth(0.05);

        expect(Number(sidebar.width)).toBeGreaterThan(initialSidebarWidth);
        expect(screen.focused).toBe(sidebar);
        expect(resizeFocusedWidth).not.toHaveBeenCalled();

        const expandedSidebarWidth = Number(sidebar.width);
        (app as any).resizeFocusedPaneWidth(-0.05);

        expect(Number(sidebar.width)).toBeLessThan(expandedSidebarWidth);
        expect(screen.focused).toBe(sidebar);

        (app as any).contentArea();
        const initialSidebarNavHeight = Number(sidebarNav.height);

        screen.focused = sidebar;
        (app as any).resizeFocusedPaneHeight(0.05);

        expect(Number(sidebarNav.height)).toBeLessThan(initialSidebarNavHeight);
        expect(screen.focused).toBe(sidebar);

        const compressedSidebarNavHeight = Number(sidebarNav.height);
        (app as any).resizeFocusedPaneHeight(-0.05);

        expect(Number(sidebarNav.height)).toBeGreaterThan(compressedSidebarNavHeight);
        expect(screen.focused).toBe(sidebar);

        screen.focused = sidebarNav;
        (app as any).resizeFocusedPaneHeight(0.05);

        expect(Number(sidebarNav.height)).toBeGreaterThan(initialSidebarNavHeight);
        expect(screen.focused).toBe(sidebarNav);
        expect(resizeFocusedHeight).not.toHaveBeenCalled();
    });

    it('resolves the launch cwd from an existing default path and throws if non-existent', async () => {
        const app = new VimaiApp('/workspace');
        const pathExistsSpy = vi.spyOn(fs, 'pathExists')
            .mockImplementationOnce(async () => true)
            .mockImplementationOnce(async () => false);

        await expect((app as any).resolveLaunchCwd('/workspace/default')).resolves.toBe('/workspace/default');
        await expect((app as any).resolveLaunchCwd('/missing')).rejects.toThrow('Configured default path does not exist');

        pathExistsSpy.mockRestore();
    });

    it('formats log paths and workspace command errors for readable output', () => {
        const app = new VimaiApp('/workspace');

        expect((app as any).formatLogFilePath('/workspace/src/app.ts')).toBe('src/app.ts');
        expect((app as any).formatWorkspaceCommandError('Failed', new Error('boom'))).toBe('Failed: boom');
        expect((app as any).formatWorkspaceCommandError('Failed', 'bad')).toBe('Failed: bad');
    });

    it('resolves restored sidebar views through preferred, configured, and fallback ids', () => {
        const app = new VimaiApp('/workspace');

        (app as any).config = {
            commands: {
                pane1_left: 'git',
                sidebar_default: 'search',
            },
        };
        (app as any).sidebarHost = {
            getPlugin: vi.fn((id: string) => {
                if (id === 'history_memory' || id === 'git' || id === 'search') {
                    return { id };
                }

                return null;
            }),
            getAllPluginIds: vi.fn().mockReturnValue(['explorer', 'git', 'search']),
        };

        expect((app as any).resolveRestoredSidebarViewId('history_memory')).toBe('history_memory');

        (app as any).sidebarHost.getPlugin = vi.fn((id: string) => id === 'git' ? { id } : null);
        expect((app as any).resolveRestoredSidebarViewId('missing')).toBe('git');

        (app as any).config.commands.pane1_left = 'missing';
        (app as any).sidebarHost.getPlugin = vi.fn((id: string) => id === 'search' ? { id } : null);
        expect((app as any).resolveRestoredSidebarViewId('missing')).toBe('search');

        (app as any).config.commands.sidebar_default = 'missing-too';
        (app as any).sidebarHost.getPlugin = vi.fn().mockReturnValue(null);
        expect((app as any).resolveRestoredSidebarViewId('missing')).toBe('explorer');
    });

    it('parses numeric values and detects neovim shell fallback output', () => {
        const app = new VimaiApp('/workspace');

        expect((app as any).toNumber(5, 1)).toBe(5);
        expect((app as any).toNumber('12', 1)).toBe(12);
        expect((app as any).toNumber('nope', 7)).toBe(7);

        expect((VimaiApp as any).outputLooksLikeShellFallback('bash: command not found')).toBe(true);
        expect((VimaiApp as any).outputLooksLikeShellFallback('aman@fedora:~$')).toBe(true);
        expect((VimaiApp as any).outputLooksLikeShellFallback('normal editor output')).toBe(false);
    });

    it('restarts neovim panes when no pty, shell fallback state, or shell-like output is present', () => {
        const app = new VimaiApp('/workspace');

        (app as any).panePtys = new Map();
        (app as any).shellFallbackPaneIds = new Set();
        expect((app as any).shouldRestartNeovimPane(PRIMARY_PANE_ID, ['clean output'])).toBe(true);

        (app as any).panePtys = new Map([[PRIMARY_PANE_ID, {}]]);
        (app as any).shellFallbackPaneIds = new Set([PRIMARY_PANE_ID]);
        expect((app as any).shouldRestartNeovimPane(PRIMARY_PANE_ID, ['clean output'])).toBe(true);

        (app as any).shellFallbackPaneIds = new Set();
        expect((app as any).shouldRestartNeovimPane(PRIMARY_PANE_ID, ['aman@fedora:~$'])).toBe(true);
        expect((app as any).shouldRestartNeovimPane(PRIMARY_PANE_ID, ['clean output'])).toBe(false);
    });

    it('prompts explorer to save workspace shortcuts through the workspace picker', async () => {
        const app = new VimaiApp('/workspace');
        const picker = {
            beginWorkspaceShortcutSave: vi.fn().mockResolvedValue(undefined),
            beginWorkspaceShortcutOpen: vi.fn().mockResolvedValue(undefined),
            beginExternalFilePicker: vi.fn().mockResolvedValue(undefined),
            beginExternalFolderPicker: vi.fn().mockResolvedValue(undefined),
            removeSelectedExternalEntry: vi.fn().mockResolvedValue([]),
        };
        const snapshot = {
            ...StateManager.defaultState(),
            sidebar_active_view: 'git',
        };

        sidebar.focus.mockClear();

        (app as any).config = { workspace: { base_path: '/picker-root' } };
        (app as any).buildPersistedState = vi.fn().mockReturnValue(snapshot);
        (app as any).resolveWorkspaceBrowserRoot = vi.fn().mockResolvedValue('/picker-root');
        (app as any).applySidebarCommands = vi.fn().mockResolvedValue(undefined);
        (app as any).refreshSidebar = vi.fn();
        (app as any).sidebarHost = {
            getPlugin: vi.fn().mockReturnValue(picker),
            activateView: vi.fn().mockReturnValue([]),
            waitForView: vi.fn().mockResolvedValue(undefined),
        };

        await (app as any).saveWorkspace();

        expect((app as any).pendingWorkspaceShortcutState).toBe(snapshot);
        expect(picker.beginWorkspaceShortcutSave).toHaveBeenCalledWith('/picker-root', 'workspace.workspace');
        expect(sidebar.focus).toHaveBeenCalledTimes(1);
    });

    it('prompts explorer to browse external files and folders through the explorer picker', async () => {
        const app = new VimaiApp('/workspace');
        const picker = {
            beginWorkspaceShortcutSave: vi.fn().mockResolvedValue(undefined),
            beginWorkspaceShortcutOpen: vi.fn().mockResolvedValue(undefined),
            beginExternalFilePicker: vi.fn().mockResolvedValue(undefined),
            beginExternalFolderPicker: vi.fn().mockResolvedValue(undefined),
        };

        sidebar.focus.mockClear();

        (app as any).config = { workspace: { base_path: '/picker-root' } };
        (app as any).resolveWorkspaceBrowserRoot = vi.fn().mockResolvedValue('/picker-root');
        (app as any).applySidebarCommands = vi.fn().mockResolvedValue(undefined);
        (app as any).refreshSidebar = vi.fn();
        (app as any).sidebarHost = {
            getPlugin: vi.fn().mockReturnValue(picker),
            activateView: vi.fn().mockReturnValue([]),
            waitForView: vi.fn().mockResolvedValue(undefined),
        };

        await (app as any).openExternalFilePicker();
        await (app as any).openExternalFolderPicker();

        expect(picker.beginExternalFilePicker).toHaveBeenCalledWith('/picker-root');
        expect(picker.beginExternalFolderPicker).toHaveBeenCalledWith('/picker-root');
        expect(sidebar.focus).toHaveBeenCalledTimes(2);
    });

    it('routes workspace picker commands through applySidebarCommands', async () => {
        const app = new VimaiApp('/workspace');
        const openExternalFilePicker = vi.fn().mockResolvedValue(undefined);
        const openExternalFolderPicker = vi.fn().mockResolvedValue(undefined);
        const removeExternalEntry = vi.fn().mockResolvedValue(undefined);
        const openWorkspacePicker = vi.fn().mockResolvedValue(undefined);
        const openWorkspaceFile = vi.fn().mockResolvedValue(undefined);
        const saveWorkspaceFile = vi.fn().mockResolvedValue(undefined);

        (app as any).openExternalFilePicker = openExternalFilePicker;
        (app as any).openExternalFolderPicker = openExternalFolderPicker;
        (app as any).removeExternalEntry = removeExternalEntry;
        (app as any).openWorkspacePicker = openWorkspacePicker;
        (app as any).openWorkspaceFile = openWorkspaceFile;
        (app as any).saveWorkspaceFile = saveWorkspaceFile;

        await (app as any).applySidebarCommands([
            { type: 'OpenExternalFilePicker' },
            { type: 'OpenExternalFolderPicker' },
            { type: 'RemoveExternal' },
            { type: 'OpenWorkspacePicker' },
            { type: 'OpenWorkspaceFile', payload: { path: '/picker/demo.workspace' } },
            { type: 'SaveWorkspaceFile', payload: { path: '/picker/demo.workspace' } },
        ]);

        expect(openExternalFilePicker).toHaveBeenCalledTimes(1);
        expect(openExternalFolderPicker).toHaveBeenCalledTimes(1);
        expect(removeExternalEntry).toHaveBeenCalledTimes(1);
        expect(openWorkspacePicker).toHaveBeenCalledTimes(1);
        expect(openWorkspaceFile).toHaveBeenCalledWith('/picker/demo.workspace');
        expect(saveWorkspaceFile).toHaveBeenCalledWith('/picker/demo.workspace');
    });

    it('removes the selected external entry through the explorer picker', async () => {
        const app = new VimaiApp('/workspace');
        const picker = {
            beginWorkspaceShortcutSave: vi.fn().mockResolvedValue(undefined),
            beginWorkspaceShortcutOpen: vi.fn().mockResolvedValue(undefined),
            removeSelectedExternalEntry: vi.fn().mockResolvedValue([]),
        };

        sidebar.focus.mockClear();

        (app as any).applySidebarCommands = vi.fn().mockResolvedValue(undefined);
        (app as any).refreshSidebar = vi.fn();
        (app as any).sidebarHost = {
            getPlugin: vi.fn().mockReturnValue(picker),
            activateView: vi.fn().mockReturnValue([]),
            waitForView: vi.fn().mockResolvedValue(undefined),
        };

        await (app as any).removeExternalEntry();

        expect(picker.removeSelectedExternalEntry).toHaveBeenCalledTimes(1);
        expect((app as any).applySidebarCommands).toHaveBeenCalledWith([]);
        expect(sidebar.focus).toHaveBeenCalledTimes(1);
    });

    it('resets layout back to the default workspace root', async () => {
        const app = new VimaiApp('/workspace');
        const pane = { id: PRIMARY_PANE_ID } as any;
        const setWorkspaceRoots = vi.fn();
        const waitForView = vi.fn().mockResolvedValue(undefined);

        (app as any).defaultWorkspaceRoot = '/workspace';
        (app as any).cwd = '/workspace/subdir';
        (app as any).launchCwd = '/workspace/subdir';
        (app as any).disposeAllPaneSessions = vi.fn();
        (app as any).refreshSidebar = vi.fn();
        (app as any).syncPaneLayout = vi.fn();
        (app as any).startPaneSession = vi.fn();
        (app as any).paneManager = {
            reset: vi.fn().mockReturnValue([pane]),
        };
        (app as any).sidebarHost = {
            setWorkspaceRoots,
            getActiveViewId: vi.fn().mockReturnValue('explorer'),
            waitForView,
        };

        await (app as any).resetPaneRuntime();

        expect((app as any).cwd).toBe('/workspace');
        expect((app as any).launchCwd).toBe('/workspace');
        expect(setWorkspaceRoots).toHaveBeenCalledWith(['/workspace']);
        expect(waitForView).toHaveBeenCalledWith('explorer');
        expect((app as any).paneManager.reset).toHaveBeenCalledWith((app as any).startupCommands);
        expect((app as any).startPaneSession).toHaveBeenCalledWith(pane);
    });

    it('resolves the workspace picker root relative to the current workspace', async () => {
        const workspaceParent = path.join(process.cwd(), 'temp', 'workspace-browser-root');
        const workspaceRoot = path.join(workspaceParent, 'project');
        const app = new VimaiApp(workspaceRoot);

        await fs.ensureDir(workspaceRoot);

        (app as any).config = { workspace: { base_path: '..' } };
        (app as any).cwd = workspaceRoot;
        (app as any).launchCwd = workspaceRoot;

        expect(await (app as any).resolveWorkspaceBrowserRoot()).toBe(workspaceParent);

        await fs.remove(workspaceParent);
    });

    it('shows the saved workspace path in the status bar notice', async () => {
        const app = new VimaiApp('/workspace');
        const targetDir = path.join(process.cwd(), 'temp', 'workspace-save-notice');
        const targetPath = path.join(targetDir, 'demo.workspace');
        const pane = {
            id: PRIMARY_PANE_ID,
            addData: vi.fn(),
        } as any;

        await fs.ensureDir(targetDir);

        (app as any).config = {
            shortcuts: {
                base_shortcut: 'alt+shift',
                split_vertical: ['alt+shift+v'],
                split_horizontal: ['alt+shift+s'],
                focus_next: ['alt+shift+n'],
                focus_previous: ['alt+shift+p'],
                resize_width_increase: ['alt+shift+l'],
                resize_width_decrease: ['alt+shift+h'],
                resize_height_increase: ['alt+shift+k'],
                resize_height_decrease: ['alt+shift+j'],
                file_search_popup: ['alt+shift+e'],
                search: ['alt+shift+f'],
                command_palette: ['alt+shift+c'],
                reset_layout: ['alt+shift+r'],
                save_workspace: ['alt+shift+w'],
                help: ['alt+shift+m'],
                quit: ['alt+shift+q'],
            },
        };
        (app as any).launchCwd = '/workspace';
        (app as any).pendingWorkspaceShortcutState = StateManager.defaultState();
        (app as any).paneManager = {
            getActivePane: vi.fn().mockReturnValue(pane),
            getPane: vi.fn().mockReturnValue(pane),
            getAllPanes: vi.fn().mockReturnValue([pane]),
        };
        (app as any).ensurePaneBox = vi.fn();

        statusBar.setContent.mockClear();

        await (app as any).saveWorkspaceFile(targetPath);

        expect(statusBar.setContent).toHaveBeenLastCalledWith(expect.stringContaining(`Workspace saved to ${targetPath}.`));
        expect(pane.addData).not.toHaveBeenCalled();
        expect((app as any).ensurePaneBox).not.toHaveBeenCalled();

        await fs.remove(targetDir);
    });

    it('notifies explorer to show the saved workspace path inline after saving', async () => {
        const app = new VimaiApp('/workspace');
        const targetDir = path.join(process.cwd(), 'temp', 'workspace-inline-save-notice');
        const targetPath = path.join(targetDir, 'demo.workspace');
        const picker = {
            beginWorkspaceShortcutSave: vi.fn().mockResolvedValue(undefined),
            beginWorkspaceShortcutOpen: vi.fn().mockResolvedValue(undefined),
            beginExternalFilePicker: vi.fn().mockResolvedValue(undefined),
            beginExternalFolderPicker: vi.fn().mockResolvedValue(undefined),
            completeWorkspaceShortcutSave: vi.fn().mockResolvedValue(undefined),
            failWorkspaceShortcutSave: vi.fn().mockResolvedValue(undefined),
        };

        await fs.ensureDir(targetDir);

        (app as any).sidebarHost = {
            getPlugin: vi.fn().mockReturnValue(picker),
        };
        (app as any).launchCwd = '/workspace';
        (app as any).pendingWorkspaceShortcutState = StateManager.defaultState();
        (app as any).paneManager = {
            getActivePane: vi.fn().mockReturnValue(undefined),
            getPane: vi.fn().mockReturnValue(undefined),
            getAllPanes: vi.fn().mockReturnValue([]),
        };

        await (app as any).saveWorkspaceFile(targetPath);

        expect(picker.completeWorkspaceShortcutSave).toHaveBeenCalledWith(targetPath);
        expect(picker.failWorkspaceShortcutSave).not.toHaveBeenCalled();

        await fs.remove(targetDir);
    });

    it('restarts the editor pane on a file when the neovim session has already exited', () => {
        const app = new VimaiApp('/workspace');
        const pane = {
            id: PRIMARY_PANE_ID,
            lastCommand: 'NVIM_APPNAME=vimai nvim -p',
            clear: vi.fn(),
            buffer: [],
            addData: vi.fn(),
        } as any;

        (app as any).startupCommands = { primary: 'NVIM_APPNAME=vimai nvim -p', secondary: '' };
        (app as any).paneManager = {
            getAllPanes: vi.fn().mockReturnValue([pane]),
            getActivePaneId: vi.fn().mockReturnValue(PRIMARY_PANE_ID),
            getPane: vi.fn().mockReturnValue(pane),
            setActivePane: vi.fn(),
            getLayout: vi.fn().mockReturnValue({ type: 'TabGroup', active: 0, panes: [PRIMARY_PANE_ID] }),
        };
        (app as any).syncPaneLayout = vi.fn();

        (app as any).openFileInTargetPane('/workspace/example.ts', false, false);

        expect(pane.clear).toHaveBeenCalledTimes(1);
        expect(spawnPty).toHaveBeenCalledWith('/workspace', "NVIM_APPNAME=vimai nvim -p '/workspace/example.ts'");
        expect((app as any).syncPaneLayout).toHaveBeenCalledWith(false);
    });

    it('restarts the editor pane when buffered output shows a shell fallback prompt', () => {
        const app = new VimaiApp('/workspace');
        const stalePty = {
            write: vi.fn(),
            kill: vi.fn(),
        } as any;
        const pane = {
            id: PRIMARY_PANE_ID,
            lastCommand: 'NVIM_APPNAME=vimai nvim -p',
            clear: vi.fn(),
            buffer: [
                "aman@fedora:~/Desktop/test$ execute 'hide edit ' . fnameescape('/workspace/env.dev')\n",
                'bash: syntax error near unexpected token `(`\n',
            ],
            addData: vi.fn(),
        } as any;

        (app as any).startupCommands = { primary: 'NVIM_APPNAME=vimai nvim -p', secondary: '' };
        (app as any).paneManager = {
            getAllPanes: vi.fn().mockReturnValue([pane]),
            getActivePaneId: vi.fn().mockReturnValue(PRIMARY_PANE_ID),
            getPane: vi.fn().mockReturnValue(pane),
            setActivePane: vi.fn(),
            getLayout: vi.fn().mockReturnValue({ type: 'TabGroup', active: 0, panes: [PRIMARY_PANE_ID] }),
        };
        (app as any).panePtys.set(PRIMARY_PANE_ID, stalePty);
        (app as any).syncPaneLayout = vi.fn();

        (app as any).openFileInTargetPane('/workspace/README.md', false, false);

        expect(stalePty.kill).toHaveBeenCalledTimes(1);
        expect(stalePty.write).not.toHaveBeenCalled();
        expect(spawnPty).toHaveBeenCalledWith('/workspace', "NVIM_APPNAME=vimai nvim -p '/workspace/README.md'");
    });

    it('drops a finished neovim session from the pane map when the PTY exits', () => {
        const app = new VimaiApp('/workspace');
        const pane = {
            id: PRIMARY_PANE_ID,
            lastCommand: 'NVIM_APPNAME=vimai nvim -p',
            buffer: [],
            addData: vi.fn(),
        } as any;

        (app as any).startPaneSession(pane);

        expect((app as any).panePtys.get(PRIMARY_PANE_ID)).toBe(spawnedPtys[0]);

        spawnedPtys[0].exitHandler?.();

        expect((app as any).panePtys.has(PRIMARY_PANE_ID)).toBe(false);
    });

    it('debounces explorer refresh after neovim pane output', async () => {
        vi.useFakeTimers();

        try {
            const app = new VimaiApp('/workspace');
            const pane = {
                id: PRIMARY_PANE_ID,
                lastCommand: 'NVIM_APPNAME=vimai nvim -p',
                buffer: [],
                addData: vi.fn(),
            } as any;
            const refreshExplorer = vi.fn().mockResolvedValue(undefined);

            (app as any).sidebarHost = {
                getActiveViewId: vi.fn().mockReturnValue('explorer'),
                getPlugin: vi.fn().mockReturnValue({ refresh: refreshExplorer }),
            };
            (app as any).refreshSidebar = vi.fn();
            (app as any).refreshManagedPanes = vi.fn();
            (app as any).ensurePaneBox = vi.fn().mockReturnValue({ write: vi.fn() });

            (app as any).startPaneSession(pane);

            const onData = spawnedPtys[0].onData.mock.calls[0][0];
            onData('first redraw');
            onData('second redraw');

            expect((app as any).refreshSidebar).not.toHaveBeenCalled();

            await vi.runAllTimersAsync();

            expect(refreshExplorer).toHaveBeenCalledTimes(1);
            expect((app as any).refreshSidebar).toHaveBeenCalledTimes(1);
        } finally {
            vi.useRealTimers();
        }
    });

    it('refreshes explorer in the background after neovim pane output when another sidebar view is active', () => {
        vi.useFakeTimers();

        try {
            const app = new VimaiApp('/workspace');
            const pane = {
                id: PRIMARY_PANE_ID,
                lastCommand: 'NVIM_APPNAME=vimai nvim -p',
                buffer: [],
                addData: vi.fn(),
            } as any;
            const refreshExplorer = vi.fn().mockResolvedValue(undefined);

            (app as any).sidebarHost = {
                getActiveViewId: vi.fn().mockReturnValue('git'),
                getPlugin: vi.fn().mockReturnValue({ refresh: refreshExplorer }),
            };
            (app as any).refreshSidebar = vi.fn();
            (app as any).refreshManagedPanes = vi.fn();
            (app as any).ensurePaneBox = vi.fn().mockReturnValue({ write: vi.fn() });

            (app as any).startPaneSession(pane);

            const onData = spawnedPtys[0].onData.mock.calls[0][0];
            onData('editor redraw');

            vi.runAllTimers();

            expect(refreshExplorer).toHaveBeenCalledTimes(1);
            expect((app as any).refreshSidebar).not.toHaveBeenCalled();
        } finally {
            vi.useRealTimers();
        }
    });

    it('renders output pane navigation lines independently from the active NAV view', () => {
        const app = new VimaiApp('/workspace');
        const outputPane = { id: 5, setBuffer: vi.fn(), buffer: [] } as any;

        (app as any).paneManager = {
            getPane: vi.fn().mockImplementation((paneId: number) => paneId === 5 ? outputPane : undefined),
        };
        (app as any).outputPlugin = {
            navigationLines: vi.fn().mockReturnValue(['  explorer', '> git', '  search']),
            detailLines: vi.fn().mockReturnValue(['Selected: git']),
        };
        (app as any).ensurePaneBox = vi.fn().mockReturnValue({ setContent: vi.fn() });

        (app as any).refreshManagedPane(5);

        expect(outputPane.setBuffer).toHaveBeenCalledWith(['  explorer', '> git', '  search']);
        expect((app as any).outputPlugin.navigationLines).toHaveBeenCalledTimes(1);
    });

    it('updates output pane selection without changing the active NAV view', async () => {
        const app = new VimaiApp('/workspace');
        const handlePaneKey = vi.fn().mockReturnValue([]);

        (app as any).config = { shortcuts: {} };
        (app as any).outputPlugin = { handlePaneKey };
        (app as any).refreshManagedPanes = vi.fn();
        (app as any).refreshSidebar = vi.fn();
        (app as any).applySidebarCommands = vi.fn();

        await (app as any).handleOutputPaneKey('', { name: 'down', sequence: '\u001b[B' }, 8);

        expect(handlePaneKey).toHaveBeenCalledWith('', { name: 'down', sequence: '\u001b[B' }, { shortcuts: {} }, 7);
        expect((app as any).refreshManagedPanes).toHaveBeenCalledTimes(1);
        expect((app as any).refreshSidebar).not.toHaveBeenCalled();
        expect((app as any).applySidebarCommands).not.toHaveBeenCalled();
    });

    it('focuses the logs pane when output pane enter returns a focus command', async () => {
        const app = new VimaiApp('/workspace');
        const handlePaneKey = vi.fn().mockReturnValue([{ type: 'FocusTarget', payload: BUFFER_LOG_PANE_ID }]);

        (app as any).config = { shortcuts: {} };
        (app as any).outputPlugin = { handlePaneKey };
        (app as any).applySidebarCommands = vi.fn().mockResolvedValue(undefined);
        (app as any).refreshSidebar = vi.fn();

        await (app as any).handleOutputPaneKey('', { name: 'enter', sequence: '\r' }, 8);

        expect((app as any).applySidebarCommands).toHaveBeenCalledWith([{ type: 'FocusTarget', payload: BUFFER_LOG_PANE_ID }]);
        expect((app as any).refreshSidebar).toHaveBeenCalledTimes(1);
    });

    it('moves focus back to output and scrolls within logs pane using navigation shortcuts', async () => {
        const app = new VimaiApp('/workspace');
        const box = {
            scroll: vi.fn(),
            setScroll: vi.fn(),
            getScroll: vi.fn().mockReturnValue(3),
        } as any;
        const focusTarget = vi.fn();
        const render = vi.fn();
        const setScroll = vi.fn();

        (app as any).config = {
            shortcuts: {
                nav_left: ['h', 'left'],
                nav_up: ['k', 'up'],
                nav_down: ['j', 'down'],
                nav_page_up: ['ctrl+b', 'pageup'],
                nav_page_down: ['ctrl+f', 'pagedown'],
                log_top: ['g g'],
                log_bottom: ['G'],
            },
        };
        (app as any).outputPlugin = { setScroll, scroll: vi.fn().mockReturnValue(0) };
        (app as any).focusTarget = focusTarget;
        (app as any).screen = { render };

        await (app as any).handleLogPaneKey('', { name: 'up', sequence: '\u001b[A' }, box, 8);
        expect(box.scroll).toHaveBeenCalledWith(-1);
        expect(setScroll).toHaveBeenCalledWith(3);

        await (app as any).handleLogPaneKey('', { name: 'left', sequence: '\u001b[D' }, box, 8);
        expect(focusTarget).toHaveBeenCalledWith(OUTPUT_PANE_ID);
    });
});

describe('VimaiApp managed output pane clicks', () => {
    beforeEach(() => {
        vi.clearAllMocks();
        screenHandlers.clear();
        sidebarNavHandlers.clear();
        sidebarHandlers.clear();
        helpBoxHandlers.clear();
        screen.focused = null;
        screen.width = 120;
        screen.height = 40;
        spawnedPtys.length = 0;
        spawnPty.mockClear();
    });

    it('routes output pane click events through the managed pane click handler', () => {
        const app = new VimaiApp('/workspace');
        const handleManagedPaneClick = vi.fn();
        const pane = { id: OUTPUT_PANE_ID, buffer: [], lastCommand: '' } as any;

        (app as any).handleManagedPaneClick = handleManagedPaneClick;

        const box = (app as any).ensurePaneBox(pane);
        const clickHandler = box.on.mock.calls.find(([event]: [string]) => event === 'click')?.[1];
        const mouse = { x: 15, y: 8 };

        clickHandler(mouse);

        expect(handleManagedPaneClick).toHaveBeenCalledWith(OUTPUT_PANE_ID, box, mouse);
    });

    it('translates output pane click rows before refreshing layout', () => {
        const app = new VimaiApp('/workspace');
        const setActivePane = vi.fn();
        const handlePaneClick = vi.fn();
        const syncPaneLayout = vi.fn();
        const box = { lpos: { xi: 10, yi: 4, xl: 50, yl: 24 } } as any;

        (app as any).paneManager = { setActivePane };
        (app as any).outputPlugin = { handlePaneClick };
        (app as any).syncPaneLayout = syncPaneLayout;

        (app as any).handleOutputPaneClick({ x: 15, y: 8 }, box);

        expect(setActivePane).toHaveBeenCalledWith(OUTPUT_PANE_ID);
        expect(handlePaneClick).toHaveBeenCalledWith(3);
        expect(syncPaneLayout).toHaveBeenCalledWith(true);
    });
});

describe('VimaiApp output pane registration', () => {
    beforeEach(() => {
        vi.clearAllMocks();
        screenHandlers.clear();
        sidebarNavHandlers.clear();
        sidebarHandlers.clear();
        helpBoxHandlers.clear();
        screen.focused = null;
        screen.width = 120;
        screen.height = 40;
        spawnedPtys.length = 0;
        spawnPty.mockClear();
    });

    it('keeps output out of sidebar navigation while syncing managed pane targets', async () => {
        const app = new VimaiApp('/workspace');
        const builtinPluginIdsSpy = vi.spyOn(VimaiApp, 'builtinPluginIds').mockResolvedValue(['explorer', 'output']);
        const registerPlugin = vi.fn();
        const getAllPluginIds = vi.fn().mockReturnValue(['explorer']);
        const explorerPlugin = {
            id: 'explorer',
            label: 'explorer',
            commandLabel: vi.fn().mockReturnValue('explorer'),
            renderLines: vi.fn().mockReturnValue([]),
            handleKey: vi.fn().mockReturnValue([]),
            handleClick: vi.fn().mockReturnValue([]),
            restoreState: vi.fn(),
            persistState: vi.fn().mockReturnValue({}),
        };
        const outputPlugin = {
            id: 'output',
            label: 'output',
            commandLabel: vi.fn().mockReturnValue('output'),
            renderLines: vi.fn().mockReturnValue([]),
            handleKey: vi.fn().mockReturnValue([]),
            handleClick: vi.fn().mockReturnValue([]),
            navigationLines: vi.fn().mockReturnValue([]),
            detailLines: vi.fn().mockReturnValue([]),
            scroll: vi.fn().mockReturnValue(0),
            setScroll: vi.fn(),
            handlePaneKey: vi.fn().mockReturnValue([]),
            restoreState: vi.fn(),
            persistState: vi.fn().mockReturnValue({}),
            onViewOrderChanged: vi.fn(),
        };

        (app as any).sidebarHost = {
            registerPlugin,
            getAllPluginIds,
        };
        (app as any).createBuiltinPlugins = vi.fn().mockResolvedValue([explorerPlugin, outputPlugin]);

        try {
            await (app as any).setupPlugins({ sidebar_plugin_state: { output: ['explorer'] } }, 'explorer', { output: { logs_pane_line_count: 100 } }, '/workspace');
        } finally {
            builtinPluginIdsSpy.mockRestore();
        }

        expect(registerPlugin).toHaveBeenCalledTimes(1);
        expect(registerPlugin).toHaveBeenCalledWith(explorerPlugin);
        expect(outputPlugin.restoreState).toHaveBeenCalledWith('/workspace', ['explorer']);
        expect(outputPlugin.onViewOrderChanged).toHaveBeenCalledWith(['explorer']);
    });
});

describe('VimaiApp terminal run commands', () => {
    beforeEach(() => {
        vi.clearAllMocks();
        screenHandlers.clear();
        sidebarNavHandlers.clear();
        sidebarHandlers.clear();
        helpBoxHandlers.clear();
        screen.focused = null;
        screen.width = 120;
        screen.height = 40;
        spawnedPtys.length = 0;
        spawnPty.mockClear();
    });

    it('routes structured RunCommand payloads to the terminal pane and focuses it', async () => {
        const app = new VimaiApp('/workspace');
        const pty = { write: vi.fn() } as any;
        const pane = { id: SECONDARY_PANE_ID, lastCommand: '', buffer: [] } as any;
        const setActivePane = vi.fn();
        const syncPaneLayout = vi.fn();

        (app as any).paneManager = {
            getPane: vi.fn().mockImplementation((paneId: number) => paneId === SECONDARY_PANE_ID ? pane : undefined),
            getAllPanes: vi.fn().mockReturnValue([pane]),
            setActivePane,
        };
        (app as any).panePtys = new Map([[SECONDARY_PANE_ID, pty]]);
        (app as any).syncPaneLayout = syncPaneLayout;

        await (app as any).applySidebarCommands([
            { type: 'RunCommand', payload: { command: 'git fetch', cwd: '/workspace/repo', focus: true } },
        ]);

        expect(pty.write).toHaveBeenCalledWith("cd '/workspace/repo' && git fetch\r");
        expect(setActivePane).toHaveBeenCalledWith(SECONDARY_PANE_ID);
        expect(syncPaneLayout).toHaveBeenCalledWith(true);
    });
});
