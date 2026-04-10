import * as blessed from 'blessed';
import { Config } from '../core/config.js';
import { SidebarHost, SidebarCommandType } from '../core/plugins.js';
import { ShortcutSequenceTracker } from './input-dispatch.js';
import { ExplorerPlugin } from '../plugins/explorer/explorer.plugin.js';

interface EventManagerActions {
    onQuit: () => Promise<void>;
    onToggleHelp: () => void;
    onSplitVertical: () => void;
    onSplitHorizontal: () => void;
    onNewTab: () => void;
    onFocusNext: () => void;
    onFocusPrevious: () => void;
    onClosePane: () => void;
    onResetLayout: () => void;
    onResizeWidthIncrease: () => void;
    onResizeWidthDecrease: () => void;
    onResizeHeightIncrease: () => void;
    onResizeHeightDecrease: () => void;
}

export class EventManager {
    static setup(
        screen: blessed.Widgets.Screen,
        sidebar: blessed.Widgets.ListElement,
        sidebarHost: SidebarHost,
        config: Config,
        getCurrentPty: () => { write(data: string): void } | null,
        shouldRouteTerminalInput: () => boolean,
        executeCommands: (commands: any[]) => Promise<void>,
        refreshSidebar: () => void,
        actions: EventManagerActions,
    ) {
        const shortcutTracker = new ShortcutSequenceTracker({
            fileSearchPopup: config.shortcuts.file_search_popup,
            help: config.shortcuts.help,
            splitVertical: config.shortcuts.split_vertical,
            splitHorizontal: config.shortcuts.split_horizontal,
            newTab: config.shortcuts.new_tab,
            focusNext: config.shortcuts.focus_next,
            focusPrevious: config.shortcuts.focus_previous,
            closePane: config.shortcuts.close_pane,
            resetLayout: config.shortcuts.reset_layout,
            resizeWidthIncrease: config.shortcuts.resize_width_increase,
            resizeWidthDecrease: config.shortcuts.resize_width_decrease,
            resizeHeightIncrease: config.shortcuts.resize_height_increase,
            resizeHeightDecrease: config.shortcuts.resize_height_decrease,
            quit: config.shortcuts.quit,
        });

        const handleGlobalKey = async (key: blessed.Widgets.Events.IKeyEventArg): Promise<boolean> => {
            if (key.full === 'C-c') {
                shortcutTracker.reset();
                await actions.onQuit();
                return true;
            }

            const result = shortcutTracker.handleKey(key);
            if (result.pending) {
                return true;
            }

            switch (result.matchedAction) {
                case 'fileSearchPopup':
                    await executeCommands([{ type: SidebarCommandType.ActivateView, payload: 'file_search' }]);
                    sidebar.focus();
                    refreshSidebar();
                    return true;
                case 'help':
                    actions.onToggleHelp();
                    return true;
                case 'splitVertical':
                    actions.onSplitVertical();
                    return true;
                case 'splitHorizontal':
                    actions.onSplitHorizontal();
                    return true;
                case 'newTab':
                    actions.onNewTab();
                    return true;
                case 'focusNext':
                    actions.onFocusNext();
                    return true;
                case 'focusPrevious':
                    actions.onFocusPrevious();
                    return true;
                case 'closePane':
                    actions.onClosePane();
                    return true;
                case 'resetLayout':
                    actions.onResetLayout();
                    return true;
                case 'resizeWidthIncrease':
                    actions.onResizeWidthIncrease();
                    return true;
                case 'resizeWidthDecrease':
                    actions.onResizeWidthDecrease();
                    return true;
                case 'resizeHeightIncrease':
                    actions.onResizeHeightIncrease();
                    return true;
                case 'resizeHeightDecrease':
                    actions.onResizeHeightDecrease();
                    return true;
                case 'quit':
                    await actions.onQuit();
                    return true;
                default:
                    return false;
            }
        };

        screen.on('keypress', (ch, key) => {
            if (screen.focused === sidebar) {
                return;
            }

            void (async () => {
                if (await handleGlobalKey(key)) {
                    return;
                }

                if (!shouldRouteTerminalInput()) {
                    return;
                }

                const pty = getCurrentPty();
                const input = ch ?? key.sequence;
                if (pty && input) {
                    pty.write(input);
                }
            })();
        });

        sidebar.on('keypress', (ch, key) => {
            void (async () => {
                if (await handleGlobalKey(key)) {
                    return;
                }

                if (!sidebarHost.getActiveView()) {
                    return;
                }

                const commands = await sidebarHost.handleActiveKey(ch ?? '', key, config);
                await executeCommands(commands);
                refreshSidebar();
            })();
        });

        sidebar.on('select', (_item, index) => {
            void (async () => {
                const plugin = sidebarHost.getActiveView();
                if (plugin?.id === 'explorer') {
                    const commands = await (plugin as ExplorerPlugin).handleSelect(index);
                    await executeCommands(commands);
                    refreshSidebar();
                }
            })();
        });
    }
}
