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
    default: {
        box: boxMock,
        list: listMock,
        log: logMock,
        screen: screenMock,
        terminal: terminalMock,
    },
    box: boxMock,
    list: listMock,
    log: logMock,
    screen: screenMock,
    terminal: terminalMock,
}));

import { AppRenderer, TerminalInputUnavailableError } from '../../../src/app/events/part1/rendering.js';

describe('AppRenderer', () => {
    beforeEach(() => {
        AppRenderer.resetMouseSupport();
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
            dockBorders: true,
            useBCE: true,
        }));
    });

    it('fails fast when the raw-mode probe throws EIO during screen creation', () => {
        const rawModeError = new Error('setRawMode EIO') as NodeJS.ErrnoException;
        rawModeError.code = 'EIO';
        AppRenderer.setMouseSupportProbe(() => {
            throw rawModeError;
        });

        expect(() => AppRenderer.createScreen()).toThrow(TerminalInputUnavailableError);
        expect(screenMock).not.toHaveBeenCalled();
        expect(listMock).not.toHaveBeenCalled();
    });

    it('enables tag parsing and high-contrast styling for the sidebar', () => {
        AppRenderer.createSidebar({} as any);

        expect(listMock).toHaveBeenCalledWith(expect.objectContaining({
            label: ' EXPLORER ',
            keys: false,
            tags: true,
            scrollbar: { ch: ' ', inverse: true },
            style: expect.objectContaining({
                fg: 'white',
                bg: 'black',
                selected: expect.objectContaining({
                    fg: 'black',
                    bg: 'yellow',
                    bold: true,
                }),
                label: expect.objectContaining({
                    fg: 'black',
                    bg: 'cyan',
                    bold: true,
                }),
            }),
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
        const blessedModule = (blessed as any).default;
        const originalTerminal = blessedModule.terminal;
        blessedModule.terminal = undefined;

        try {
            expect(() => AppRenderer.createPaneBox({} as any, ' EDITOR ')).toThrow(
                'Blessed terminal widget is unavailable. Install term.js to render PTY panes.',
            );
        } finally {
            blessedModule.terminal = originalTerminal;
        }
    });

    it('retries mouse-enabled widgets without mouse after raw-mode EIO', () => {
        const rawModeError = new Error('setRawMode EIO') as NodeJS.ErrnoException;
        const errorSpy = vi.spyOn(console, 'error').mockImplementation(() => undefined);
        rawModeError.code = 'EIO';
        listMock.mockImplementationOnce(() => {
            throw rawModeError;
        });

        try {
            AppRenderer.createSidebar({} as any);
            AppRenderer.createSidebarNav({} as any);

            expect(errorSpy).toHaveBeenCalledWith(
                'Blessed mouse support disabled after terminal raw-mode EIO; continuing without mouse input.',
            );
            expect(listMock).toHaveBeenNthCalledWith(1, expect.objectContaining({
                mouse: true,
            }));
            expect(listMock).toHaveBeenNthCalledWith(2, expect.objectContaining({
                mouse: false,
            }));
            expect(listMock).toHaveBeenNthCalledWith(3, expect.objectContaining({
                mouse: false,
            }));
        } finally {
            errorSpy.mockRestore();
        }
    });

    it('fails fast for key-enabled widgets when Blessed raises raw-mode EIO', () => {
        const rawModeError = new Error('setRawMode EIO') as NodeJS.ErrnoException;
        rawModeError.code = 'EIO';
        terminalMock.mockImplementationOnce(() => {
            throw rawModeError;
        });

        expect(() => AppRenderer.createPaneBox({} as any, ' EDITOR ')).toThrow(TerminalInputUnavailableError);
        expect(terminalMock).toHaveBeenCalledTimes(1);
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
            style: expect.objectContaining({
                fg: 'black',
                bg: 'white',
                bold: true,
            }),
        }));
        expect(boxMock).toHaveBeenNthCalledWith(2, expect.objectContaining({
            label: ' SHORTCUTS ',
            hidden: true,
            scrollable: true,
            mouse: true,
            keys: true,
            tags: true,
            border: { type: 'line' },
            scrollbar: { ch: ' ', inverse: true },
            style: expect.objectContaining({
                fg: 'white',
                bg: 'black',
                border: expect.objectContaining({ fg: 'magenta' }),
                label: expect.objectContaining({
                    fg: 'black',
                    bg: 'magenta',
                    bold: true,
                }),
            }),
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