import { describe, expect, it, vi } from 'vitest';
import { EventManager } from '../../../src/app/events-extra/event.manager.js';
import { ConfigManager } from '../../../src/app/app-entry/config.js';
import { SidebarCommandType } from '../../../src/plugins-tool-read/plugins.js';

function createTargets() {
    const screenHandlers = new Map<string, Array<(...args: any[]) => void>>();
    const sidebarNavHandlers = new Map<string, Array<(...args: any[]) => void>>();
    const sidebarHandlers = new Map<string, Array<(...args: any[]) => void>>();

    const screen: any = {
        focused: null,
        render: vi.fn(),
        on: vi.fn((event: string, handler: (...args: any[]) => void) => {
            screenHandlers.set(event, [...(screenHandlers.get(event) || []), handler]);
        }),
    };

    const sidebarNav: any = {
        selected: 0,
        items: [{ id: 'explorer' }, { id: 'git' }, { id: 'search' }],
        height: 6,
        on: vi.fn((event: string, handler: (...args: any[]) => void) => {
            sidebarNavHandlers.set(event, [...(sidebarNavHandlers.get(event) || []), handler]);
        }),
        removeAllListeners: vi.fn((event?: string) => {
            if (!event) {
                sidebarNavHandlers.clear();
                return sidebarNav;
            }

            sidebarNavHandlers.delete(event);
            return sidebarNav;
        }),
        focus: vi.fn(() => {
            screen.focused = sidebarNav;
        }),
        select: vi.fn((index: number) => {
            sidebarNav.selected = index;
        }),
    };

    const sidebar: any = {
        lpos: { xi: 10, yi: 4, xl: 50, yl: 24 },
        on: vi.fn((event: string, handler: (...args: any[]) => void) => {
            sidebarHandlers.set(event, [...(sidebarHandlers.get(event) || []), handler]);
        }),
        removeAllListeners: vi.fn((event?: string) => {
            if (!event) {
                sidebarHandlers.clear();
                return sidebar;
            }

            sidebarHandlers.delete(event);
            return sidebar;
        }),
        focus: vi.fn(() => {
            screen.focused = sidebar;
        }),
        vimaiSyncingSelection: false,
    };

    return {
        screen,
        sidebarNav,
        sidebar,
        emitScreen(event: string, ...args: any[]) {
            for (const handler of screenHandlers.get(event) || []) {
                handler(...args);
            }
        },
        emitSidebarNav(event: string, ...args: any[]) {
            for (const handler of sidebarNavHandlers.get(event) || []) {
                handler(...args);
            }
        },
        emitSidebar(event: string, ...args: any[]) {
            for (const handler of sidebarHandlers.get(event) || []) {
                handler(...args);
            }
        },
    };
}

function createConfig() {
    const config = ConfigManager.defaults();
    config.shortcuts.file_search_popup = ['ctrl+e'];
    config.shortcuts.search = ['ctrl+shift+f'];
    config.shortcuts.explorer = ['ctrl+shift+e'];
    config.shortcuts.open_file = ['ctrl+o'];
    config.shortcuts.new_file = ['ctrl+n'];
    config.shortcuts.help = ['ctrl+m'];
    config.shortcuts.quit = ['ctrl+q'];
    return config;
}

function createActions() {
    return {
        onQuit: vi.fn(async () => undefined),
        onToggleHelp: vi.fn(),
        onSaveWorkspace: vi.fn(async () => undefined),
        onSplitVertical: vi.fn(),
        onSplitHorizontal: vi.fn(),
        onNewTab: vi.fn(),
        onFocusNext: vi.fn(),
        onFocusPrevious: vi.fn(),
        onClosePane: vi.fn(),
        onResetLayout: vi.fn(),
        onResizeWidthIncrease: vi.fn(),
        onResizeWidthDecrease: vi.fn(),
        onResizeHeightIncrease: vi.fn(),
        onResizeHeightDecrease: vi.fn(),
        onOpenFile: vi.fn(async () => undefined),
        onNewFile: vi.fn(async () => undefined),
    };
}

async function flushAsyncWork(): Promise<void> {
    await new Promise(resolve => setImmediate(resolve));
}

describe('EventManager', () => {
    it('activates file search and focuses the sidebar for the configured shortcut', async () => {
        const { screen, sidebarNav, sidebar, emitScreen } = createTargets();
        const executeCommands = vi.fn().mockResolvedValue(undefined);
        const refreshSidebar = vi.fn();
        const sidebarHost = {
            getActiveView: vi.fn().mockReturnValue({ id: 'search' }),
            handleActiveKey: vi.fn(),
        } as any;

        EventManager.setup(
            screen,
            sidebarNav,
            sidebar,
            sidebarHost,
            createConfig(),
            () => null,
            () => true,
            executeCommands,
            refreshSidebar,
            createActions(),
        );

        emitScreen('keypress', '', { sequence: 'e', ctrl: true, name: 'e' });
        await flushAsyncWork();

        expect(executeCommands).toHaveBeenCalledWith([
            { type: SidebarCommandType.ActivateView, payload: 'file_search' },
        ]);
        expect(sidebar.focus).toHaveBeenCalled();
        expect(refreshSidebar).toHaveBeenCalled();
    });

    it('activates search and focuses the sidebar for the configured shortcut', async () => {
        const { screen, sidebarNav, sidebar, emitScreen } = createTargets();
        const executeCommands = vi.fn().mockResolvedValue(undefined);
        const refreshSidebar = vi.fn();
        const sidebarHost = {
            getActiveView: vi.fn().mockReturnValue({ id: 'file_search' }),
            handleActiveKey: vi.fn(),
        } as any;

        EventManager.setup(
            screen,
            sidebarNav,
            sidebar,
            sidebarHost,
            createConfig(),
            () => null,
            () => true,
            executeCommands,
            refreshSidebar,
            createActions(),
        );

        emitScreen('keypress', '', { sequence: 'f', ctrl: true, shift: true, name: 'f' });
        await flushAsyncWork();

        expect(executeCommands).toHaveBeenCalledWith([
            { type: SidebarCommandType.ActivateView, payload: 'search' },
        ]);
        expect(sidebar.focus).toHaveBeenCalled();
        expect(refreshSidebar).toHaveBeenCalled();
    });

    it('activates explorer and focuses the sidebar for ctrl+shift+e', async () => {
        const { screen, sidebarNav, sidebar, emitScreen } = createTargets();
        const executeCommands = vi.fn().mockResolvedValue(undefined);
        const refreshSidebar = vi.fn();
        const sidebarHost = {
            getActiveView: vi.fn().mockReturnValue({ id: 'search' }),
            handleActiveKey: vi.fn(),
        } as any;

        EventManager.setup(
            screen,
            sidebarNav,
            sidebar,
            sidebarHost,
            createConfig(),
            () => null,
            () => true,
            executeCommands,
            refreshSidebar,
            createActions(),
        );

        emitScreen('keypress', '', { sequence: 'e', ctrl: true, shift: true, name: 'e' });
        await flushAsyncWork();

        expect(executeCommands).toHaveBeenCalledWith([
            { type: SidebarCommandType.ActivateView, payload: 'explorer' },
        ]);
        expect(sidebar.focus).toHaveBeenCalled();
        expect(refreshSidebar).toHaveBeenCalled();
    });

    it('activates command palette and focuses the sidebar for ctrl+shift+p', async () => {
        const { screen, sidebarNav, sidebar, emitScreen } = createTargets();
        const executeCommands = vi.fn().mockResolvedValue(undefined);
        const refreshSidebar = vi.fn();
        const sidebarHost = {
            getActiveView: vi.fn().mockReturnValue({ id: 'explorer' }),
            handleActiveKey: vi.fn(),
        } as any;

        EventManager.setup(
            screen,
            sidebarNav,
            sidebar,
            sidebarHost,
            createConfig(),
            () => null,
            () => true,
            executeCommands,
            refreshSidebar,
            createActions(),
        );

        emitScreen('keypress', '', { sequence: 'p', ctrl: true, shift: true, name: 'p' });
        await flushAsyncWork();

        expect(executeCommands).toHaveBeenCalledWith([
            { type: SidebarCommandType.ActivateView, payload: 'command_palette' },
        ]);
        expect(sidebar.focus).toHaveBeenCalled();
        expect(refreshSidebar).toHaveBeenCalled();
    });

    it('triggers onOpenFile for ctrl+o shortcut', async () => {
        const { screen, sidebarNav, sidebar, emitScreen } = createTargets();
        const actions = createActions();

        EventManager.setup(
            screen,
            sidebarNav,
            sidebar,
            { getActiveView: vi.fn().mockReturnValue(null), handleActiveKey: vi.fn() } as any,
            createConfig(),
            () => null,
            () => true,
            vi.fn().mockResolvedValue(undefined),
            vi.fn(),
            actions,
        );

        emitScreen('keypress', '', { sequence: 'o', ctrl: true, name: 'o' });
        await flushAsyncWork();

        expect(actions.onOpenFile).toHaveBeenCalled();
    });

    it('triggers onNewFile for ctrl+n shortcut', async () => {
        const { screen, sidebarNav, sidebar, emitScreen } = createTargets();
        const actions = createActions();

        EventManager.setup(
            screen,
            sidebarNav,
            sidebar,
            { getActiveView: vi.fn().mockReturnValue(null), handleActiveKey: vi.fn() } as any,
            createConfig(),
            () => null,
            () => true,
            vi.fn().mockResolvedValue(undefined),
            vi.fn(),
            actions,
        );

        emitScreen('keypress', '', { sequence: 'n', ctrl: true, name: 'n' });
        await flushAsyncWork();

        expect(actions.onNewFile).toHaveBeenCalled();
    });

    it('routes plain text input to the focused pane PTY', async () => {
        const { screen, sidebarNav, sidebar, emitScreen } = createTargets();
        const write = vi.fn();
        const onTerminalInputRouted = vi.fn();

        EventManager.setup(
            screen,
            sidebarNav,
            sidebar,
            { getActiveView: vi.fn().mockReturnValue(null), handleActiveKey: vi.fn() } as any,
            createConfig(),
            () => ({ write }),
            () => true,
            vi.fn().mockResolvedValue(undefined),
            vi.fn(),
            createActions(),
            onTerminalInputRouted,
        );

        screen.focused = { id: 'pane' };
        emitScreen('keypress', 'x', { sequence: 'x', name: 'x' });
        await flushAsyncWork();

        expect(write).toHaveBeenCalledWith('x');
        expect(onTerminalInputRouted).toHaveBeenCalledTimes(1);
    });

    it('runs pane resize actions for configured alt+shift shortcuts while a pane is focused', async () => {
        const { screen, sidebarNav, sidebar, emitScreen } = createTargets();
        const actions = createActions();

        EventManager.setup(
            screen,
            sidebarNav,
            sidebar,
            { getActiveView: vi.fn().mockReturnValue(null), handleActiveKey: vi.fn() } as any,
            createConfig(),
            () => null,
            () => true,
            vi.fn().mockResolvedValue(undefined),
            vi.fn(),
            actions,
        );

        screen.focused = { id: 'pane' };
        emitScreen('keypress', '', { sequence: '\u001bL', meta: true, name: 'l', full: 'M-L' });
        emitScreen('keypress', '', { sequence: '\u001bK', meta: true, name: 'k', full: 'M-K' });
        await flushAsyncWork();

        expect(actions.onResizeWidthIncrease).toHaveBeenCalledTimes(1);
        expect(actions.onResizeHeightIncrease).toHaveBeenCalledTimes(1);
    });

    it('runs global resize shortcuts before explorer key handling while the sidebar is focused', async () => {
        const { screen, sidebarNav, sidebar, emitScreen } = createTargets();
        const actions = createActions();
        const handleActiveKey = vi.fn().mockResolvedValue([]);

        EventManager.setup(
            screen,
            sidebarNav,
            sidebar,
            { getActiveView: vi.fn().mockReturnValue({ id: 'explorer' }), handleActiveKey } as any,
            createConfig(),
            () => null,
            () => true,
            vi.fn().mockResolvedValue(undefined),
            vi.fn(),
            actions,
        );

        screen.focused = sidebar;
        emitScreen('keypress', '', { sequence: '\u001bL', meta: true, name: 'l', full: 'M-L' });
        emitScreen('keypress', '', { sequence: '\u001bJ', meta: true, name: 'j', full: 'M-J' });
        await flushAsyncWork();

        expect(actions.onResizeWidthIncrease).toHaveBeenCalledTimes(1);
        expect(actions.onResizeHeightDecrease).toHaveBeenCalledTimes(1);
        expect(handleActiveKey).not.toHaveBeenCalled();
    });

    it('does not attach direct widget keypress handlers to sidebar lists', async () => {
        const { screen, sidebarNav, sidebar } = createTargets();
        const executeCommands = vi.fn().mockResolvedValue(undefined);
        const refreshSidebar = vi.fn();
        const handleActiveKey = vi.fn().mockResolvedValue([
            { type: SidebarCommandType.SetStatus, payload: 'ok' },
        ]);
        const sidebarHost = {
            getActiveView: vi.fn().mockReturnValue({ id: 'git' }),
            handleActiveKey,
        } as any;

        EventManager.setup(
            screen,
            sidebarNav,
            sidebar,
            sidebarHost,
            createConfig(),
            () => null,
            () => true,
            executeCommands,
            refreshSidebar,
            createActions(),
        );

        expect(sidebar.on).not.toHaveBeenCalledWith('keypress', expect.any(Function));
        expect(sidebarNav.on).not.toHaveBeenCalledWith('keypress', expect.any(Function));
    });

    it('routes screen keypresses to the active sidebar plugin when the sidebar itself has focus', async () => {
        const { screen, sidebarNav, sidebar, emitScreen } = createTargets();
        const executeCommands = vi.fn().mockResolvedValue(undefined);
        const refreshSidebar = vi.fn();
        const handleActiveKey = vi.fn().mockResolvedValue([
            { type: SidebarCommandType.SetStatus, payload: 'focused sidebar' },
        ]);
        const sidebarHost = {
            getActiveView: vi.fn().mockReturnValue({ id: 'explorer' }),
            handleActiveKey,
        } as any;

        EventManager.setup(
            screen,
            sidebarNav,
            sidebar,
            sidebarHost,
            createConfig(),
            () => null,
            () => true,
            executeCommands,
            refreshSidebar,
            createActions(),
        );

        screen.focused = sidebar;
        emitScreen('keypress', 'j', { sequence: 'j', name: 'j' });
        await flushAsyncWork();

        expect(handleActiveKey).toHaveBeenCalledWith('j', { sequence: 'j', name: 'j' }, expect.any(Object));
        expect(executeCommands).toHaveBeenCalledWith([
            { type: SidebarCommandType.SetStatus, payload: 'focused sidebar' },
        ]);
        expect(refreshSidebar).toHaveBeenCalled();
    });

    it('delegates keypresses to the active sidebar plugin when a sidebar child keeps focus after rerender', async () => {
        const { screen, sidebarNav, sidebar, emitScreen } = createTargets();
        const executeCommands = vi.fn().mockResolvedValue(undefined);
        const refreshSidebar = vi.fn();
        const handleActiveKey = vi.fn().mockResolvedValue([
            { type: SidebarCommandType.SetStatus, payload: 'typed' },
        ]);
        const sidebarHost = {
            getActiveView: vi.fn().mockReturnValue({ id: 'search' }),
            handleActiveKey,
        } as any;

        EventManager.setup(
            screen,
            sidebarNav,
            sidebar,
            sidebarHost,
            createConfig(),
            () => ({ write: vi.fn() }),
            () => true,
            executeCommands,
            refreshSidebar,
            createActions(),
        );

        screen.focused = { parent: sidebar } as any;
        emitScreen('keypress', 'n', { sequence: 'n', name: 'n' });
        await flushAsyncWork();

        expect(handleActiveKey).toHaveBeenCalledWith('n', expect.objectContaining({ name: 'n' }), expect.any(Object));
        expect(executeCommands).toHaveBeenCalledWith([
            { type: SidebarCommandType.SetStatus, payload: 'typed' },
        ]);
        expect(refreshSidebar).toHaveBeenCalled();
    });

    it('does not treat a plain uppercase M as the global help shortcut inside the sidebar', async () => {
        const { screen, sidebarNav, sidebar, emitScreen } = createTargets();
        const executeCommands = vi.fn().mockResolvedValue(undefined);
        const refreshSidebar = vi.fn();
        const actions = createActions();
        const handleActiveKey = vi.fn().mockResolvedValue([]);
        const sidebarHost = {
            getActiveView: vi.fn().mockReturnValue({ id: 'search' }),
            handleActiveKey,
        } as any;
        const config = createConfig();
        config.shortcuts.help = ['alt+shift+m'];

        EventManager.setup(
            screen,
            sidebarNav,
            sidebar,
            sidebarHost,
            config,
            () => ({ write: vi.fn() }),
            () => true,
            executeCommands,
            refreshSidebar,
            actions,
        );

        screen.focused = { parent: sidebar } as any;
        emitScreen('keypress', 'M', { sequence: 'M', name: 'm', full: 'M', ctrl: false, meta: false, shift: true });
        await flushAsyncWork();

        expect(actions.onToggleHelp).not.toHaveBeenCalled();
        expect(handleActiveKey).toHaveBeenCalledWith('M', expect.objectContaining({ name: 'm', full: 'M' }), expect.any(Object));
    });

    it('executes explorer preview actions through the sidebar host workflow', async () => {
        const { screen, sidebarNav, sidebar, emitSidebar } = createTargets();
        const executeCommands = vi.fn().mockResolvedValue(undefined);
        const refreshSidebar = vi.fn();
        const handleSelect = vi.fn().mockResolvedValue([
            {
                type: SidebarCommandType.OpenFile,
                payload: { path: '/workspace/file.ts', focus: false, add_to_open_editors: false },
            },
        ]);
        const sidebarHost = {
            getActiveView: vi.fn().mockReturnValue({ id: 'explorer', handleSelect }),
            handleActiveKey: vi.fn(),
        } as any;

        EventManager.setup(
            screen,
            sidebarNav,
            sidebar,
            sidebarHost,
            createConfig(),
            () => null,
            () => true,
            executeCommands,
            refreshSidebar,
            createActions(),
        );

        emitSidebar('select item', null, 2);
        await flushAsyncWork();

        expect(handleSelect).toHaveBeenCalledWith(2);
        expect(executeCommands).toHaveBeenCalledWith([
            {
                type: SidebarCommandType.OpenFile,
                payload: { path: '/workspace/file.ts', focus: false, add_to_open_editors: false },
            },
        ]);
        expect(refreshSidebar).toHaveBeenCalled();
    });

    it('falls back to handleClick when a sidebar plugin does not implement handleSelect', async () => {
        const { screen, sidebarNav, sidebar, emitSidebar } = createTargets();
        const executeCommands = vi.fn().mockResolvedValue(undefined);
        const refreshSidebar = vi.fn();
        const handleClick = vi.fn().mockReturnValue([
            {
                type: SidebarCommandType.SetStatus,
                payload: 'clicked row',
            },
        ]);
        const sidebarHost = {
            getActiveView: vi.fn().mockReturnValue({ id: 'history', handleClick }),
            handleActiveKey: vi.fn(),
        } as any;

        EventManager.setup(
            screen,
            sidebarNav,
            sidebar,
            sidebarHost,
            createConfig(),
            () => null,
            () => true,
            executeCommands,
            refreshSidebar,
            createActions(),
        );

        emitSidebar('select item', null, 3);
        await flushAsyncWork();

        expect(handleClick).toHaveBeenCalledWith(expect.anything(), 0, 3);
        expect(executeCommands).toHaveBeenCalledWith([
            {
                type: SidebarCommandType.SetStatus,
                payload: 'clicked row',
            },
        ]);
        expect(refreshSidebar).toHaveBeenCalled();
    });

    it('routes plugin mouse events through plugin mouse handlers with relative coordinates', async () => {
        const { screen, sidebarNav, sidebar, emitSidebar } = createTargets();
        const executeCommands = vi.fn().mockResolvedValue(undefined);
        const refreshSidebar = vi.fn();
        const handleMouseDown = vi.fn().mockReturnValue([]);
        const handleMouseDrag = vi.fn().mockReturnValue([]);
        const handleMouseUp = vi.fn().mockReturnValue([
            { type: SidebarCommandType.SetStatus, payload: 'options toggled' },
        ]);
        const sidebarHost = {
            getActiveView: vi.fn().mockReturnValue({ id: 'search', handleMouseDown, handleMouseDrag, handleMouseUp }),
            handleActiveKey: vi.fn(),
        } as any;

        EventManager.setup(
            screen,
            sidebarNav,
            sidebar,
            sidebarHost,
            createConfig(),
            () => null,
            () => true,
            executeCommands,
            refreshSidebar,
            createActions(),
        );

        emitSidebar('mousedown', { x: 15, y: 8 });
        emitSidebar('mousemove', { x: 18, y: 10 });
        emitSidebar('mouseup', { x: 19, y: 11 });
        await flushAsyncWork();

        expect(handleMouseDown).toHaveBeenCalledWith(expect.anything(), 4, 3);
        expect(handleMouseDrag).toHaveBeenCalledWith(expect.anything(), 7, 5);
        expect(handleMouseUp).toHaveBeenCalledWith(expect.anything(), 8, 6);
        expect(executeCommands).toHaveBeenCalledWith([
            { type: SidebarCommandType.SetStatus, payload: 'options toggled' },
        ]);
        expect(refreshSidebar).toHaveBeenCalled();
    });

    it('ignores programmatic sidebar selection sync while refreshing explorer content', async () => {
        const { screen, sidebarNav, sidebar, emitSidebar } = createTargets();
        const executeCommands = vi.fn().mockResolvedValue(undefined);
        const refreshSidebar = vi.fn();
        const handleSelect = vi.fn().mockResolvedValue([]);
        const sidebarHost = {
            getActiveView: vi.fn().mockReturnValue({ id: 'explorer', handleSelect }),
            handleActiveKey: vi.fn(),
        } as any;

        EventManager.setup(
            screen,
            sidebarNav,
            sidebar,
            sidebarHost,
            createConfig(),
            () => null,
            () => true,
            executeCommands,
            refreshSidebar,
            createActions(),
        );

        sidebar.vimaiSyncingSelection = true;
        emitSidebar('select item', null, 1);
        await flushAsyncWork();

        expect(handleSelect).not.toHaveBeenCalled();
        expect(executeCommands).not.toHaveBeenCalled();
        expect(refreshSidebar).not.toHaveBeenCalled();
    });

    it('navigates NAV and activates the selected sidebar view', async () => {
        const { screen, sidebarNav, sidebar, emitScreen } = createTargets();
        const executeCommands = vi.fn().mockResolvedValue(undefined);
        const refreshSidebar = vi.fn();
        const sidebarHost = {
            getActiveView: vi.fn().mockReturnValue({ id: 'explorer' }),
            getAllPluginIds: vi.fn().mockReturnValue(['explorer', 'git', 'search']),
            handleActiveKey: vi.fn(),
        } as any;

        EventManager.setup(
            screen,
            sidebarNav,
            sidebar,
            sidebarHost,
            createConfig(),
            () => null,
            () => true,
            executeCommands,
            refreshSidebar,
            createActions(),
        );

        screen.focused = sidebarNav;

        emitScreen('keypress', 'j', { sequence: 'j', name: 'j' });
        await flushAsyncWork();

        expect(sidebarNav.select).toHaveBeenCalledWith(1);
        expect(screen.render).toHaveBeenCalled();

        emitScreen('keypress', '', { sequence: '\r', name: 'enter' });
        await flushAsyncWork();

        expect(executeCommands).toHaveBeenCalledWith([
            { type: SidebarCommandType.ActivateView, payload: 'git' },
        ]);
        expect(sidebar.focus).toHaveBeenCalled();
        expect(refreshSidebar).toHaveBeenCalled();
    });

    it('routes screen keypresses to nav handling when nav itself has focus', async () => {
        const { screen, sidebarNav, sidebar, emitScreen } = createTargets();
        const executeCommands = vi.fn().mockResolvedValue(undefined);
        const refreshSidebar = vi.fn();
        const sidebarHost = {
            getActiveView: vi.fn().mockReturnValue({ id: 'explorer' }),
            getAllPluginIds: vi.fn().mockReturnValue(['explorer', 'git', 'search']),
            handleActiveKey: vi.fn(),
        } as any;

        EventManager.setup(
            screen,
            sidebarNav,
            sidebar,
            sidebarHost,
            createConfig(),
            () => null,
            () => true,
            executeCommands,
            refreshSidebar,
            createActions(),
        );

        screen.focused = sidebarNav;
        emitScreen('keypress', '', { sequence: 'j', name: 'j' });
        emitScreen('keypress', '', { sequence: '\r', name: 'enter' });
        await flushAsyncWork();

        expect(sidebarNav.select).toHaveBeenCalledWith(1);
        expect(executeCommands).toHaveBeenCalledWith([
            { type: SidebarCommandType.ActivateView, payload: 'git' },
        ]);
        expect(sidebar.focus).toHaveBeenCalled();
        expect(refreshSidebar).toHaveBeenCalled();
    });

    it('handles plain arrow movement in NAV without relying on Blessed defaults', async () => {
        const { screen, sidebarNav, sidebar, emitScreen } = createTargets();
        const executeCommands = vi.fn().mockResolvedValue(undefined);
        const refreshSidebar = vi.fn();
        const sidebarHost = {
            getActiveView: vi.fn().mockReturnValue({ id: 'explorer' }),
            getAllPluginIds: vi.fn().mockReturnValue(['explorer', 'git', 'search']),
            handleActiveKey: vi.fn(),
        } as any;

        EventManager.setup(
            screen,
            sidebarNav,
            sidebar,
            sidebarHost,
            createConfig(),
            () => null,
            () => true,
            executeCommands,
            refreshSidebar,
            createActions(),
        );

        screen.focused = sidebarNav;
        sidebarNav.select.mockClear();
        screen.render.mockClear();

        emitScreen('keypress', '', { sequence: '\u001b[B', name: 'down' });
        await flushAsyncWork();

        expect(sidebarNav.select).toHaveBeenCalledWith(1);
        expect(screen.render).toHaveBeenCalled();
        expect(executeCommands).not.toHaveBeenCalled();
        expect(refreshSidebar).not.toHaveBeenCalled();
    });

    it('runs global focus shortcuts while NAV is focused', async () => {
        const { screen, sidebarNav, sidebar, emitScreen } = createTargets();
        const actions = createActions();

        EventManager.setup(
            screen,
            sidebarNav,
            sidebar,
            {
                getActiveView: vi.fn().mockReturnValue({ id: 'explorer' }),
                getAllPluginIds: vi.fn().mockReturnValue(['explorer', 'git', 'search']),
                handleActiveKey: vi.fn(),
            } as any,
            createConfig(),
            () => null,
            () => true,
            vi.fn().mockResolvedValue(undefined),
            vi.fn(),
            actions,
        );

        screen.focused = sidebarNav;
        emitScreen('keypress', 'N', { sequence: 'N', name: 'n', meta: true, shift: true });
        await flushAsyncWork();

        expect(actions.onFocusNext).toHaveBeenCalledTimes(1);
    });

    it('does not route NAV-focused input into the terminal PTY', async () => {
        const { screen, sidebarNav, sidebar, emitScreen } = createTargets();
        const write = vi.fn();

        EventManager.setup(
            screen,
            sidebarNav,
            sidebar,
            {
                getActiveView: vi.fn().mockReturnValue({ id: 'explorer' }),
                getAllPluginIds: vi.fn().mockReturnValue(['explorer', 'git', 'search']),
                handleActiveKey: vi.fn(),
            } as any,
            createConfig(),
            () => ({ write }),
            () => true,
            vi.fn().mockResolvedValue(undefined),
            vi.fn(),
            createActions(),
        );

        screen.focused = sidebarNav;
        emitScreen('keypress', 'x', { sequence: 'x', name: 'x' });
        await flushAsyncWork();

        expect(write).not.toHaveBeenCalled();
    });

    it('navigates focus on tab and shift-tab in sidebarNav', async () => {
        const { screen, sidebarNav, sidebar, emitScreen } = createTargets();
        const actions = createActions();

        EventManager.setup(
            screen,
            sidebarNav,
            sidebar,
            {
                getActiveView: vi.fn().mockReturnValue({ id: 'explorer' }),
                getAllPluginIds: vi.fn().mockReturnValue(['explorer', 'git', 'search']),
                handleActiveKey: vi.fn(),
            } as any,
            createConfig(),
            () => null,
            () => true,
            vi.fn().mockResolvedValue(undefined),
            vi.fn(),
            actions,
        );

        screen.focused = sidebarNav;
        emitScreen('keypress', '\t', { sequence: '\t', name: 'tab' });
        await flushAsyncWork();
        expect(actions.onFocusNext).toHaveBeenCalledTimes(1);

        emitScreen('keypress', '', { sequence: '', name: 'tab', shift: true });
        await flushAsyncWork();
        expect(actions.onFocusPrevious).toHaveBeenCalledTimes(1);
    });

    it('navigates focus on tab and shift-tab in sidebar when active plugin does not consume tab', async () => {
        const { screen, sidebarNav, sidebar, emitScreen } = createTargets();
        const actions = createActions();

        EventManager.setup(
            screen,
            sidebarNav,
            sidebar,
            {
                getActiveView: vi.fn().mockReturnValue({ id: 'explorer' }),
                getAllPluginIds: vi.fn().mockReturnValue(['explorer', 'git', 'search']),
                handleActiveKey: vi.fn().mockResolvedValue([]),
            } as any,
            createConfig(),
            () => null,
            () => true,
            vi.fn().mockResolvedValue(undefined),
            vi.fn(),
            actions,
        );

        screen.focused = sidebar;
        emitScreen('keypress', '\t', { sequence: '\t', name: 'tab' });
        await flushAsyncWork();
        expect(actions.onFocusNext).toHaveBeenCalledTimes(1);

        emitScreen('keypress', '', { sequence: '', name: 'tab', shift: true });
        await flushAsyncWork();
        expect(actions.onFocusPrevious).toHaveBeenCalledTimes(1);
    });

    it('navigates focus on left and right arrow keys in sidebar when active plugin is not text input', async () => {
        const { screen, sidebarNav, sidebar, emitScreen } = createTargets();
        const actions = createActions();
        const handleActiveKey = vi.fn().mockResolvedValue([]);

        EventManager.setup(
            screen,
            sidebarNav,
            sidebar,
            {
                getActiveView: vi.fn().mockReturnValue({ id: 'explorer' }),
                getAllPluginIds: vi.fn().mockReturnValue(['explorer', 'git', 'search']),
                handleActiveKey,
            } as any,
            createConfig(),
            () => null,
            () => true,
            vi.fn().mockResolvedValue(undefined),
            vi.fn(),
            actions,
        );

        screen.focused = sidebar;
        emitScreen('keypress', '', { sequence: '\u001b[D', name: 'left' });
        await flushAsyncWork();
        expect(actions.onFocusPrevious).toHaveBeenCalledTimes(1);
        expect(handleActiveKey).not.toHaveBeenCalled();

        emitScreen('keypress', '', { sequence: '\u001b[C', name: 'right' });
        await flushAsyncWork();
        expect(actions.onFocusNext).toHaveBeenCalledTimes(1);
        expect(handleActiveKey).not.toHaveBeenCalled();
    });

    it('does not navigate away on left and right arrow keys when text input plugin is active', async () => {
        const { screen, sidebarNav, sidebar, emitScreen } = createTargets();
        const actions = createActions();
        const handleActiveKey = vi.fn().mockResolvedValue([]);

        EventManager.setup(
            screen,
            sidebarNav,
            sidebar,
            {
                getActiveView: vi.fn().mockReturnValue({ id: 'search' }),
                getAllPluginIds: vi.fn().mockReturnValue(['explorer', 'git', 'search']),
                handleActiveKey,
            } as any,
            createConfig(),
            () => null,
            () => true,
            vi.fn().mockResolvedValue(undefined),
            vi.fn(),
            actions,
        );

        screen.focused = sidebar;
        emitScreen('keypress', '', { sequence: '\u001b[D', name: 'left' });
        await flushAsyncWork();
        expect(actions.onFocusPrevious).not.toHaveBeenCalled();
        expect(handleActiveKey).toHaveBeenCalledTimes(1);
    });

    it('moves to nav pane when left arrow is pressed in editor and already on start of line', async () => {
        const { screen, sidebarNav, sidebar, emitScreen } = createTargets();
        const actions = {
            ...createActions(),
            onFocusNav: vi.fn(),
            isEditorFocused: vi.fn().mockReturnValue(true),
            isEditorAtStartOfLine: vi.fn().mockReturnValue(true),
        };
        const ptyWrite = vi.fn();

        EventManager.setup(
            screen,
            sidebarNav,
            sidebar,
            {
                getActiveView: vi.fn().mockReturnValue({ id: 'explorer' }),
                getAllPluginIds: vi.fn().mockReturnValue(['explorer']),
                handleActiveKey: vi.fn(),
            } as any,
            createConfig(),
            () => ({ write: ptyWrite }),
            () => true,
            vi.fn().mockResolvedValue(undefined),
            vi.fn(),
            actions,
        );

        emitScreen('keypress', '', { sequence: '\u001b[D', name: 'left' });
        await flushAsyncWork();

        expect(actions.onFocusNav).toHaveBeenCalledTimes(1);
        expect(ptyWrite).not.toHaveBeenCalled();
    });

    it('falls back to onFocusPrevious when onFocusNav is not provided and editor is on start of line', async () => {
        const { screen, sidebarNav, sidebar, emitScreen } = createTargets();
        const actions = {
            ...createActions(),
            isEditorFocused: vi.fn().mockReturnValue(true),
            isEditorAtStartOfLine: vi.fn().mockReturnValue(true),
        };
        const ptyWrite = vi.fn();

        EventManager.setup(
            screen,
            sidebarNav,
            sidebar,
            {
                getActiveView: vi.fn().mockReturnValue({ id: 'explorer' }),
                getAllPluginIds: vi.fn().mockReturnValue(['explorer']),
                handleActiveKey: vi.fn(),
            } as any,
            createConfig(),
            () => ({ write: ptyWrite }),
            () => true,
            vi.fn().mockResolvedValue(undefined),
            vi.fn(),
            actions,
        );

        emitScreen('keypress', '', { sequence: '\u001b[D', name: 'left' });
        await flushAsyncWork();

        expect(actions.onFocusPrevious).toHaveBeenCalledTimes(1);
        expect(ptyWrite).not.toHaveBeenCalled();
    });

    it('routes input to pty when left arrow is pressed in editor but not on start of line', async () => {
        const { screen, sidebarNav, sidebar, emitScreen } = createTargets();
        const actions = {
            ...createActions(),
            onFocusNav: vi.fn(),
            isEditorFocused: vi.fn().mockReturnValue(true),
            isEditorAtStartOfLine: vi.fn().mockReturnValue(false),
        };
        const ptyWrite = vi.fn();

        EventManager.setup(
            screen,
            sidebarNav,
            sidebar,
            {
                getActiveView: vi.fn().mockReturnValue({ id: 'explorer' }),
                getAllPluginIds: vi.fn().mockReturnValue(['explorer']),
                handleActiveKey: vi.fn(),
            } as any,
            createConfig(),
            () => ({ write: ptyWrite }),
            () => true,
            vi.fn().mockResolvedValue(undefined),
            vi.fn(),
            actions,
        );

        emitScreen('keypress', '', { sequence: '\u001b[D', name: 'left' });
        await flushAsyncWork();

        expect(actions.onFocusNav).not.toHaveBeenCalled();
        expect(actions.onFocusPrevious).not.toHaveBeenCalled();
        expect(ptyWrite).toHaveBeenCalledWith('\u001b[D');
    });

    it('routes input to pty when left arrow is pressed in non-editor pane', async () => {
        const { screen, sidebarNav, sidebar, emitScreen } = createTargets();
        const actions = {
            ...createActions(),
            onFocusNav: vi.fn(),
            isEditorFocused: vi.fn().mockReturnValue(false),
            isEditorAtStartOfLine: vi.fn().mockReturnValue(true),
        };
        const ptyWrite = vi.fn();

        EventManager.setup(
            screen,
            sidebarNav,
            sidebar,
            {
                getActiveView: vi.fn().mockReturnValue({ id: 'explorer' }),
                getAllPluginIds: vi.fn().mockReturnValue(['explorer']),
                handleActiveKey: vi.fn(),
            } as any,
            createConfig(),
            () => ({ write: ptyWrite }),
            () => true,
            vi.fn().mockResolvedValue(undefined),
            vi.fn(),
            actions,
        );

        emitScreen('keypress', '', { sequence: '\u001b[D', name: 'left' });
        await flushAsyncWork();

        expect(actions.onFocusNav).not.toHaveBeenCalled();
        expect(actions.onFocusPrevious).not.toHaveBeenCalled();
        expect(ptyWrite).toHaveBeenCalledWith('\u001b[D');
    });
});