import blessed from 'blessed';
import { Rect } from '../../system-layout/layout.js';
import { theme } from '../../modes/interactive-theme/theme.js';

const HELP_BOX_HEIGHT = '70%';
const HELP_BOX_LEFT = '20%';
const HELP_BOX_TOP = '15%';
const HELP_BOX_WIDTH = '60%';
const RAW_MODE_EIO_CODE = 'EIO';
const MOUSE_FALLBACK_MESSAGE = 'Blessed mouse support disabled after terminal raw-mode EIO; continuing without mouse input.';
const TERMINAL_INPUT_UNAVAILABLE_MESSAGE = 'Terminal raw-mode input is unavailable in this terminal. VIMAI requires raw-mode keyboard support for its Blessed TUI. Run it in a terminal that supports raw mode or use --agent.';

type TerminalPaneElement = blessed.Widgets.BoxElement & {
    write(data: string): void;
};

export class TerminalInputUnavailableError extends Error {
    override readonly cause?: unknown;

    constructor(cause?: unknown) {
        super(TERMINAL_INPUT_UNAVAILABLE_MESSAGE);
        this.name = 'TerminalInputUnavailableError';
        this.cause = cause;
        this.stack = `${this.name}: ${this.message}`;
    }
}

let mouseSupportEnabled = true;
let mouseSupportInitialized = false;
let mouseSupportProbe = defaultMouseSupportProbe;

function isRawModeEio(error: unknown): error is NodeJS.ErrnoException {
    return typeof error === 'object'
        && error !== null
        && 'code' in error
        && (error as NodeJS.ErrnoException).code === RAW_MODE_EIO_CODE;
}

function createTerminalInputUnavailableError(error: unknown): TerminalInputUnavailableError {
    return new TerminalInputUnavailableError(error);
}

function defaultMouseSupportProbe(): void {
    if (!process.stdin.isTTY || typeof process.stdin.setRawMode !== 'function') {
        mouseSupportEnabled = false;
        return;
    }

    if (process.stdin.isRaw) {
        return;
    }

    process.stdin.setRawMode(true);
    process.stdin.setRawMode(false);
}

function initializeMouseSupport(): void {
    if (mouseSupportInitialized) {
        return;
    }

    mouseSupportInitialized = true;
    try {
        mouseSupportProbe();
    } catch (error) {
        if (!isRawModeEio(error)) {
            throw error;
        }

        throw createTerminalInputUnavailableError(error);
    }
}

function createWithMouseFallback<T>(
    options: { mouse: boolean; keys?: boolean },
    createWidget: (inputOptions: { mouse: boolean; keys: boolean }) => T,
): T {
    const initialMouse = options.mouse && mouseSupportEnabled;
    const keys = options.keys ?? false;

    try {
        return createWidget({ mouse: initialMouse, keys });
    } catch (error) {
        if (!initialMouse || !isRawModeEio(error)) {
            throw error;
        }

        if (keys) {
            throw createTerminalInputUnavailableError(error);
        }

        mouseSupportEnabled = false;
        console.error(MOUSE_FALLBACK_MESSAGE);
        return createWidget({ mouse: false, keys });
    }
}

let termJsPatched = false;

function patchTermJs(): void {
    if (termJsPatched) {
        return;
    }
    termJsPatched = true;

    try {
        // eslint-disable-next-line @typescript-eslint/no-require-imports
        const termJs = require('term.js');
        const proto = termJs?.Terminal?.prototype;
        if (proto && !proto.__vimai_patched__) {
            proto.__vimai_patched__ = true;
            proto.setScrollRegion = function (params: number[]) {
                if (this.prefix) return;
                const maxRow = Math.max(0, this.rows - 1);
                const top = Math.max(0, Math.min(maxRow, (params[0] || 1) - 1));
                const bottom = Math.max(top, Math.min(maxRow, (params[1] || this.rows) - 1));
                this.scrollTop = top;
                this.scrollBottom = bottom;
                this.x = 0;
                this.y = 0;
            };

            const origWrite = proto.write;
            proto.write = function (data: string) {
                try {
                    return origWrite.call(this, data);
                } catch {
                    while (this.lines && this.lines.length < this.rows) {
                        this.lines.push(this.blankLine ? this.blankLine() : []);
                    }
                    if (this.y >= this.rows) {
                        this.y = Math.max(0, this.rows - 1);
                    }
                }
            };
        }
    } catch {
        // term.js might not be installed or available in all environments
    }
}

export class AppRenderer {
    static resetMouseSupport() {
        mouseSupportEnabled = true;
        mouseSupportInitialized = false;
        mouseSupportProbe = defaultMouseSupportProbe;
    }

    static setMouseSupportProbe(probe: () => void) {
        mouseSupportEnabled = true;
        mouseSupportInitialized = false;
        mouseSupportProbe = probe;
    }

    static createScreen() {
        if (!process.env.LANG && !process.env.LC_ALL && !process.env.LC_CTYPE) {
            process.env.LANG = 'C.UTF-8';
        }
        initializeMouseSupport();
        patchTermJs();
        const screen = blessed.screen({
            smartCSR: true,
            title: 'VIMAI - Integrated Dev Environment',
            fullUnicode: true,
            dockBorders: true,
            useBCE: true,
        });

        (screen as any).fullUnicode = true;
        (screen as any)._unicode = true;

        if (screen && (screen as any).program) {
            const program = (screen as any).program;
            let resized = false;
            if (!process.stdout.columns || process.stdout.columns <= 1) {
                program.cols = 120;
                resized = true;
            }
            if (!process.stdout.rows || process.stdout.rows <= 1) {
                program.rows = 40;
                resized = true;
            }
            if (resized && typeof (screen as any).alloc === 'function') {
                (screen as any).alloc();
            }
            if (typeof program.clear === 'function') {
                program.clear();
            }
        }

        return screen;
    }

    static createSidebar(parent: blessed.Widgets.Screen) {
        return createWithMouseFallback({ mouse: true }, ({ mouse }) => blessed.list({
            parent: parent,
            label: ' NAV ',
            keys: false,
            mouse,
            tags: true,
            ...theme.sidebar as any,
        }));
    }

    static createSidebarNav(parent: blessed.Widgets.Screen) {
        return createWithMouseFallback({ mouse: true }, ({ mouse }) => {
            const list = blessed.list({
                parent,
                label: ' ICONS ',
                keys: false,
                mouse,
                ...((theme as any).sidebarNav ?? theme.sidebar) as any,
            });
            if ((list as any)._label) {
                (list as any)._label.wrap = false;
                (list as any)._label.height = 1;
            }
            return list;
        });
    }

    static createTerminalBox(parent: blessed.Widgets.Screen) {
        return blessed.log({
            parent: parent,
            label: ' TERMINAL ',
            scrollable: true,
            alwaysScroll: true,
            tags: true,
            ...theme.mainContent as any
        });
    }

    static createSecondaryTerminalBox(parent: blessed.Widgets.Screen) {
        return blessed.log({
            parent: parent,
            label: ' TERMINAL 2 ',
            top: '70%',
            left: '25%',
            width: '75%',
            height: '30%',
            scrollable: true,
            alwaysScroll: true,
            tags: true,
            ...theme.mainContent as any
        });
    }

    static createPaneBox(parent: blessed.Widgets.Screen, label: string) {
        patchTermJs();
        const terminalFactory = (blessed as any).terminal;
        if (typeof terminalFactory !== 'function') {
            throw new Error('Blessed terminal widget is unavailable. Install term.js to render PTY panes.');
        }

        const initialWidth = Math.max(80, typeof parent?.width === 'number' && parent.width > 0 ? parent.width : 80);
        const initialHeight = Math.max(24, typeof parent?.height === 'number' && parent.height > 0 ? parent.height : 24);

        return createWithMouseFallback({ mouse: true, keys: true }, ({ mouse, keys }) => terminalFactory({
            parent,
            label,
            ...theme.mainContent as any,
            top: 0,
            left: 0,
            width: initialWidth,
            height: initialHeight,
            mouse,
            keys,
            screenKeys: false,
            cursorBlink: false,
            handler: () => undefined,
        }) as TerminalPaneElement);
    }

    static createStatusBar(parent: blessed.Widgets.Screen) {
        return blessed.box({
            parent,
            left: 0,
            bottom: 0,
            width: '100%',
            height: 1,
            tags: false,
            mouse: false,
            keys: false,
            ...theme.statusBar as any,
        });
    }

    static createHelpBox(parent: blessed.Widgets.Screen) {
        return createWithMouseFallback({ mouse: true, keys: true }, ({ mouse, keys }) => blessed.box({
            parent,
            label: ' SHORTCUTS ',
            top: HELP_BOX_TOP,
            left: HELP_BOX_LEFT,
            width: HELP_BOX_WIDTH,
            height: HELP_BOX_HEIGHT,
            hidden: true,
            scrollable: true,
            mouse,
            keys,
            tags: true,
            ...theme.helpBox as any,
        }));
    }

    static applyRect(element: blessed.Widgets.BoxElement, rect: Rect): void {
        element.top = rect.y;
        element.left = rect.x;
        element.width = Math.max(1, rect.width);
        element.height = Math.max(1, rect.height);
    }
}
