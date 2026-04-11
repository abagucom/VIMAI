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

vi.mock('../../src/app/rendering.js', () => ({
    AppRenderer: {
        createScreen: () => screen,
        createSidebarNav: () => sidebarNav,
        createSidebar: () => sidebar,
        createStatusBar: () => statusBar,
        createHelpBox: () => helpBox,
        createPaneBox: vi.fn(),
        createManagedPaneBox: vi.fn(),
        applyRect: vi.fn(),
    },
}));

import { VimaiApp } from '../../src/app/app.js';
import { PRIMARY_PANE_ID } from '../../src/core/pane.js';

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
    });

    it('activates the highlighted sidebar view when NAV selection changes', async () => {
        const app = new VimaiApp('/workspace');
        const applySidebarCommands = vi.fn().mockResolvedValue(undefined);
        const refreshSidebar = vi.fn();
        const activateView = vi.fn().mockReturnValue([]);

        sidebar.focus.mockClear();

        (app as any).applySidebarCommands = applySidebarCommands;
        (app as any).refreshSidebar = refreshSidebar;
        (app as any).sidebarHost = {
            getAllPluginIds: vi.fn().mockReturnValue(['explorer', 'search', 'git']),
            activateView,
        };

        const handlers = sidebarNavHandlers.get('select item') || [];
        expect(handlers.length).toBeGreaterThan(0);

        handlers[0](null, 1);
        await flushAsyncWork();

        expect(activateView).toHaveBeenCalledWith('search');
        expect(applySidebarCommands).toHaveBeenCalledWith([]);
        expect(refreshSidebar).toHaveBeenCalledTimes(1);
        expect(sidebar.focus).not.toHaveBeenCalled();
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

    it('updates the status bar from configured shortcuts', () => {
        const app = new VimaiApp('/workspace');

        (app as any).config = {
            shortcuts: {
                split_vertical: ['alt+shift+v'],
                split_horizontal: ['alt+shift+s'],
                focus_next: ['alt+shift+n'],
                focus_previous: ['alt+shift+p'],
                file_search_popup: ['alt+shift+e'],
                help: ['alt+shift+m'],
                quit: ['alt+shift+q'],
            },
        };

        statusBar.setContent.mockClear();

        (app as any).refreshStatusBar();

        expect(statusBar.setContent).toHaveBeenCalledWith(
            'Search alt+shift+e  |  Split alt+shift+v/alt+shift+s  |  Focus alt+shift+n/alt+shift+p  |  Help alt+shift+m  |  Quit alt+shift+q'
        );
    });
});
