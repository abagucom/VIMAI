import * as blessed from 'blessed';

export class InputDispatcher {
    static setupGlobalKeys(screen: blessed.Widgets.Screen, onQuit: () => void, onTab: () => void) {
        screen.key(['q', 'C-c'], onQuit);
        screen.key(['tab'], onTab);
    }

    static setupTerminalInput(screen: blessed.Widgets.Screen, pty: any, sidebar: blessed.Widgets.ListElement) {
        screen.on('keypress', (ch, key) => {
            const input = ch ?? key.sequence;
            if (pty && screen.focused !== sidebar && input) {
                pty.write(input);
            }
        });
    }
}
