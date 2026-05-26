import { beforeEach, describe, expect, it, vi } from 'vitest';

const { boxMock, listMock, logMock, screenMock, terminalMock } = vi.hoisted(() => ({
    boxMock: vi.fn(),
    listMock: vi.fn(),
    logMock: vi.fn(),
    screenMock: vi.fn(),
    terminalMock: vi.fn(),
}));

vi.mock('blessed', () => ({
    __esModule: true,
    box: boxMock,
    list: listMock,
    log: logMock,
    screen: screenMock,
    terminal: terminalMock,
}));

import { AppRenderer } from '../../src/app/rendering.js';

describe('AppRenderer', () => {
    beforeEach(() => {
        boxMock.mockReset();
        listMock.mockReset();
        logMock.mockReset();
        screenMock.mockReset();
        terminalMock.mockReset();
        boxMock.mockReturnValue({});
        listMock.mockReturnValue({});
        logMock.mockReturnValue({});
        screenMock.mockReturnValue({});
        terminalMock.mockReturnValue({});
    });

    it('creates the Blessed screen with the expected terminal settings', () => {
        AppRenderer.createScreen();

        expect(screenMock).toHaveBeenCalledWith(expect.objectContaining({
            smartCSR: true,
            title: 'VIMAI - Integrated Dev Environment',
            fullUnicode: true,
        }));
    });

    it('enables tag parsing for the sidebar', () => {
        AppRenderer.createSidebar({} as any);

        expect(listMock).toHaveBeenCalledWith(expect.objectContaining({
            label: ' EXPLORER ',
            keys: false,
            tags: true,
        }));
    });

    it('disables Blessed keyboard selection for the nav list', () => {
        AppRenderer.createSidebarNav({} as any);

        expect(listMock).toHaveBeenCalledWith(expect.objectContaining({
            label: ' NAV ',
            keys: false,
        }));
    });

    it('creates terminal log panes with scrolling enabled', () => {
        AppRenderer.createTerminalBox({} as any);
        AppRenderer.createSecondaryTerminalBox({} as any);

        expect(logMock).toHaveBeenNthCalledWith(1, expect.objectContaining({
            scrollable: true,
            alwaysScroll: true,
            tags: true,
        }));
        expect(logMock).toHaveBeenNthCalledWith(2, expect.objectContaining({
            top: '70%',
            left: '25%',
            width: '75%',
            scrollable: true,
            alwaysScroll: true,
            tags: true,
        }));
    });

    it('creates PTY-backed pane boxes through the Blessed terminal widget', () => {
        const pane = AppRenderer.createPaneBox({} as any, ' EDITOR ');

        expect(terminalMock).toHaveBeenCalledWith(expect.objectContaining({
            mouse: true,
            keys: true,
            screenKeys: false,
            cursorBlink: false,
            handler: expect.any(Function),
        }));
        expect(pane).toEqual({});
    });

    it('throws when the Blessed terminal widget is unavailable', async () => {
        const blessed = await import('blessed');
        const originalTerminal = (blessed as any).terminal;
        (blessed as any).terminal = undefined;

        try {
            expect(() => AppRenderer.createPaneBox({} as any, ' EDITOR ')).toThrow(
                'Blessed terminal widget is unavailable. Install term.js to render PTY panes.',
            );
        } finally {
            (blessed as any).terminal = originalTerminal;
        }
    });

    it('creates managed panes, status bar, help box, and applies rects with minimum size', () => {
        AppRenderer.createManagedPaneBox({} as any, ' LOGS ');
        AppRenderer.createStatusBar({} as any);
        AppRenderer.createHelpBox({} as any);

        expect(logMock).toHaveBeenCalledWith(expect.objectContaining({
            scrollable: true,
            alwaysScroll: true,
            mouse: true,
            keys: true,
            tags: true,
        }));
        expect(boxMock).toHaveBeenNthCalledWith(1, expect.objectContaining({
            bottom: 0,
            width: '100%',
            height: 1,
            mouse: false,
            keys: false,
        }));
        expect(boxMock).toHaveBeenNthCalledWith(2, expect.objectContaining({
            label: ' SHORTCUTS ',
            hidden: true,
            scrollable: true,
            mouse: true,
            keys: true,
            tags: true,
            border: { type: 'line' },
        }));

        const element: any = {};
        AppRenderer.applyRect(element, { x: 3, y: 4, width: 0, height: -1 });

        expect(element).toEqual({
            top: 4,
            left: 3,
            width: 1,
            height: 1,
        });
    });
});