import * as blessed from 'blessed';
import { theme } from '../ui/theme.js';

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

    static createTerminalBox(parent: blessed.Widgets.Screen) {
        return blessed.log({
            parent: parent,
            label: ' TERMINAL ',
            scrollable: true,
            alwaysScroll: true,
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
            ...theme.mainContent as any
        });
    }
}
