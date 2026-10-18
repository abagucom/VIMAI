import blessed from 'blessed';
import { Rect } from '../../system-layout/layout.js';
import { theme } from '../../modes/interactive-theme/theme.js';

const HELP_BOX_HEIGHT = '70%';
const HELP_BOX_LEFT = '20%';
const HELP_BOX_TOP = '15%';
const HELP_BOX_WIDTH = '60%';
import {
	TerminalInputUnavailableError,
	createWithMouseFallback,
	initializeMouseSupport,
	patchBlessedUnicode,
	patchTermJs,
	resetMouseSupport,
	setMouseSupportProbe,
} from './event-types.js';

export { TerminalInputUnavailableError };


type TerminalPaneElement = blessed.Widgets.BoxElement & {
    write(data: string): void;
};

export class AppRenderer {
    static resetMouseSupport() {
        resetMouseSupport();
    }

    static setMouseSupportProbe(probe: () => void) {
        setMouseSupportProbe(probe);
    }


    static createScreen() {
        if (!process.env.LANG && !process.env.LC_ALL && !process.env.LC_CTYPE) {
            process.env.LANG = 'C.UTF-8';
        }
        initializeMouseSupport();
        patchTermJs();
        patchBlessedUnicode();
        const screen = blessed.screen({
            smartCSR: true,
            title: 'VIMAI - Integrated Dev Environment',
            fullUnicode: true,
            dockBorders: true,
            useBCE: true,
        });

        (screen as any).fullUnicode = true;
        (screen as any)._unicode = true;

        if (screen && (screen as any).tput?.strings) {
            (screen as any).tput.strings.parm_right_cursor = '';
        }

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

        return createWithMouseFallback({ mouse: true, keys: true }, ({ mouse, keys }) => {
            const box = terminalFactory({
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
            }) as TerminalPaneElement;
            if ((box as any).term) {
                (box as any).term.refresh = () => {};
            }
            return box;
        });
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
