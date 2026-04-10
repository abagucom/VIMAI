import * as blessed from 'blessed';
import { Rect } from '../core/layout.js';
import { theme } from '../ui/theme.js';

const HELP_BOX_HEIGHT = '70%';
const HELP_BOX_LEFT = '20%';
const HELP_BOX_TOP = '15%';
const HELP_BOX_WIDTH = '60%';

export class AppRenderer {
    static createScreen() {
        return blessed.screen({
            smartCSR: true,
            title: 'VIMAI - Integrated Dev Environment',
            fullUnicode: true,
        });
    }

    static createSidebar(parent: blessed.Widgets.Screen) {
        return blessed.list({
            parent: parent,
            label: ' EXPLORER ',
            keys: true,
            mouse: true,
            ...theme.sidebar as any
        });
    }

    static createSidebarNav(parent: blessed.Widgets.Screen) {
        return blessed.list({
            parent,
            label: ' NAV ',
            keys: true,
            mouse: true,
            ...theme.sidebar as any,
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
        return blessed.log({
            parent,
            label,
            top: 0,
            left: 0,
            width: 1,
            height: 1,
            scrollable: true,
            alwaysScroll: true,
            mouse: true,
            keys: true,
            tags: true,
            ...theme.mainContent as any,
        });
    }

    static createHelpBox(parent: blessed.Widgets.Screen) {
        return blessed.box({
            parent,
            label: ' SHORTCUTS ',
            top: HELP_BOX_TOP,
            left: HELP_BOX_LEFT,
            width: HELP_BOX_WIDTH,
            height: HELP_BOX_HEIGHT,
            hidden: true,
            scrollable: true,
            mouse: true,
            keys: true,
            tags: true,
            border: { type: 'line' },
            style: {
                fg: theme.colors.fg,
                bg: theme.colors.bg,
                border: { fg: theme.colors.active },
                label: { fg: theme.colors.active, bold: true },
            },
        });
    }

    static applyRect(element: blessed.Widgets.BoxElement, rect: Rect): void {
        element.top = rect.y;
        element.left = rect.x;
        element.width = Math.max(1, rect.width);
        element.height = Math.max(1, rect.height);
    }
}
