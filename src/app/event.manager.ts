import * as blessed from 'blessed';
import { Config } from '../core/config.js';
import { SidebarHost, SidebarCommandType } from '../core/plugins.js';
import { ShortcutSequenceTracker } from './input-dispatch.js';
import { ExplorerPlugin } from '../plugins/explorer/explorer.plugin.js';

type SidebarNavElement = blessed.Widgets.ListElement & {
    selected?: number;
    items?: blessed.Widgets.BlessedElement[];
    height?: number | string;
};

type SidebarElement = blessed.Widgets.ListElement & {
    vimaiSyncingSelection?: boolean;
};

interface EventManagerActions {
    onQuit: () => Promise<void>;
    onToggleHelp: () => void;
    onSaveWorkspace: () => Promise<void>;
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

const SIDEBAR_BORDER_OFFSET = 1;

export class EventManager {
    static setup(
        screen: blessed.Widgets.Screen,
        sidebarNav: blessed.Widgets.ListElement,
        sidebar: blessed.Widgets.ListElement,
        sidebarHost: SidebarHost,
        config: Config,
        getCurrentPty: () => { write(data: string): void } | null,
        shouldRouteTerminalInput: () => boolean,
        executeCommands: (commands: any[]) => Promise<void>,
        refreshSidebar: () => void,
        actions: EventManagerActions,
    ) {
        const paletteItemBindings: Record<string, string[]> = {};
        for (let i = 1; i <= 9; i++) {
            paletteItemBindings[`paletteItem${i}`] = [`${config.shortcuts.base_shortcut}+${i}`];
        }

        const shortcutTracker = new ShortcutSequenceTracker({
            fileSearchPopup: config.shortcuts.file_search_popup,
            search: config.shortcuts.search,
            commandPalette: config.shortcuts.command_palette,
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
            saveWorkspace: config.shortcuts.save_workspace,
            ...paletteItemBindings,
        });
        const sidebarNavTracker = new ShortcutSequenceTracker({
            navUp: config.shortcuts.nav_up,
            navDown: config.shortcuts.nav_down,
            navPageUp: config.shortcuts.nav_page_up,
            navPageDown: config.shortcuts.nav_page_down,
            navOpen: [
                ...config.shortcuts.nav_open,
                ...config.shortcuts.nav_open_alt,
                ...config.shortcuts.nav_right,
            ],
            navLeft: config.shortcuts.nav_left,
        });

        const readSidebarNavState = (): { selected: number; itemCount: number; pageSize: number } => {
            const nav = sidebarNav as SidebarNavElement;
            const selected = typeof nav.selected === 'number' ? nav.selected : 0;
            const itemCount = Array.isArray(nav.items) ? nav.items.length : 0;
            const rawHeight = typeof nav.height === 'number'
                ? nav.height
                : typeof nav.height === 'string'
                    ? Number.parseInt(nav.height, 10)
                    : 0;

            return {
                selected,
                itemCount,
                pageSize: Math.max(1, rawHeight > 0 ? rawHeight - 1 : 1),
            };
        };

        const moveSidebarNavSelection = (delta: number): void => {
            const { selected, itemCount } = readSidebarNavState();
            if (itemCount === 0) {
                return;
            }

            const nextIndex = Math.max(0, Math.min(itemCount - 1, selected + delta));
            sidebarNav.select(nextIndex);
            screen.render();
        };

        const activateSidebarNavSelection = async (): Promise<void> => {
            const { selected, itemCount } = readSidebarNavState();
            if (itemCount === 0) {
                return;
            }

            const viewId = sidebarHost.getAllPluginIds()[selected];
            if (!viewId) {
                return;
            }

            await executeCommands([{ type: SidebarCommandType.ActivateView, payload: viewId }]);
            sidebar.focus();
            refreshSidebar();
        };

        const handleSidebarNavKey = async (key: blessed.Widgets.Events.IKeyEventArg): Promise<boolean> => {
            const result = sidebarNavTracker.handleKey(key);
            if (result.pending) {
                return true;
            }

            switch (result.matchedAction) {
                case 'navUp':
                    moveSidebarNavSelection(-1);
                    return true;
                case 'navDown':
                    moveSidebarNavSelection(1);
                    return true;
                case 'navPageUp': {
                    const { pageSize } = readSidebarNavState();
                    moveSidebarNavSelection(-pageSize);
                    return true;
                }
                case 'navPageDown': {
                    const { pageSize } = readSidebarNavState();
                    moveSidebarNavSelection(pageSize);
                    return true;
                }
                case 'navOpen':
                    await activateSidebarNavSelection();
                    return true;
                case 'navLeft':
                    sidebar.focus();
                    screen.render();
                    return true;
                default:
                    return false;
            }
        };

        const isFocusedWithin = (target: blessed.Widgets.BlessedElement): boolean => {
            let current: blessed.Widgets.BlessedElement | null = screen.focused as blessed.Widgets.BlessedElement | null;

            while (current) {
                if (current === target) {
                    return true;
                }

                current = (current.parent as blessed.Widgets.BlessedElement | undefined) ?? null;
            }

            return false;
        };

        const handleFocusedSidebarKey = async (ch: string, key: blessed.Widgets.Events.IKeyEventArg): Promise<void> => {
            if (await handleGlobalKey(key)) {
                return;
            }

            if (!sidebarHost.getActiveView()) {
                return;
            }

            const commands = await sidebarHost.handleActiveKey(ch, key, config);
            await executeCommands(commands);
            refreshSidebar();
        };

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
                case 'search':
                    await executeCommands([{ type: SidebarCommandType.ActivateView, payload: 'search' }]);
                    sidebar.focus();
                    refreshSidebar();
                    return true;
                case 'commandPalette':
                    await executeCommands([{ type: SidebarCommandType.ActivateView, payload: 'command_palette' }]);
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
                case 'saveWorkspace':
                    await actions.onSaveWorkspace();
                    return true;
                case 'quit':
                    await actions.onQuit();
                    return true;
                default: {
                    // Handle dynamic paletteItem1..9
                    const paletteMatch = result.matchedAction?.match(/^paletteItem(\d)$/);
                    if (paletteMatch) {
                        const index = parseInt(paletteMatch[1], 10) - 1;
                        await executeCommands([{ type: SidebarCommandType.ExecutePaletteItem, payload: index }]);
                        return true;
                    }
                    return false;
                }
            }
        };

        let sidebarMouseActive = false;

        const sidebarMousePosition = (mouse: blessed.Widgets.Events.IMouseEventArg): { col: number; row: number } | null => {
            const bounds = (sidebar as SidebarElement).lpos;
            if (!bounds || typeof mouse?.x !== 'number' || typeof mouse?.y !== 'number') {
                return null;
            }

            return {
                col: mouse.x - bounds.xi - SIDEBAR_BORDER_OFFSET,
                row: mouse.y - bounds.yi - SIDEBAR_BORDER_OFFSET,
            };
        };

        const runAICoderMouseHandler = async (
            handler: 'handleMouseDown' | 'handleMouseDrag' | 'handleMouseUp' | 'handleWheelDown' | 'handleWheelUp',
            mouse: blessed.Widgets.Events.IMouseEventArg,
        ): Promise<void> => {
            const plugin = sidebarHost.getActiveView();
            if (plugin?.id !== 'aicoder' || typeof plugin[handler] !== 'function') {
                return;
            }

            const position = sidebarMousePosition(mouse);
            if (!position) {
                return;
            }

            const commands = plugin[handler]({} as any, position.col, position.row);
            await executeCommands(commands);
            refreshSidebar();
        };

        screen.on('keypress', (ch, key) => {
            void (async () => {
                if (screen.focused === sidebarNav || screen.focused === sidebar) {
                    return;
                }

                if (isFocusedWithin(sidebarNav)) {
                    if (await handleGlobalKey(key)) {
                        return;
                    }

                    await handleSidebarNavKey(key);
                    return;
                }

                if (isFocusedWithin(sidebar)) {
                    await handleFocusedSidebarKey(ch ?? '', key);
                    return;
                }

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

        sidebarNav.removeAllListeners('keypress');
        sidebarNav.on('keypress', (_ch, key) => {
            void (async () => {
                if (await handleGlobalKey(key)) {
                    return;
                }

                await handleSidebarNavKey(key);
            })();
        });

        sidebar.removeAllListeners('keypress');
        sidebar.on('keypress', (ch, key) => {
            void (async () => {
                await handleFocusedSidebarKey(ch ?? '', key);
            })();
        });

        sidebar.on('mousedown', mouse => {
            void (async () => {
                sidebarMouseActive = true;
                await runAICoderMouseHandler('handleMouseDown', mouse);
            })();
        });

        sidebar.on('mousemove', mouse => {
            void (async () => {
                if (!sidebarMouseActive) {
                    return;
                }

                await runAICoderMouseHandler('handleMouseDrag', mouse);
            })();
        });

        sidebar.on('mouseup', mouse => {
            void (async () => {
                if (!sidebarMouseActive) {
                    return;
                }

                sidebarMouseActive = false;
                await runAICoderMouseHandler('handleMouseUp', mouse);
            })();
        });

        sidebar.on('wheeldown', mouse => {
            void (async () => {
                await runAICoderMouseHandler('handleWheelDown', mouse);
            })();
        });

        sidebar.on('wheelup', mouse => {
            void (async () => {
                await runAICoderMouseHandler('handleWheelUp', mouse);
            })();
        });

        screen.on('mouseup', mouse => {
            void (async () => {
                if (!sidebarMouseActive) {
                    return;
                }

                sidebarMouseActive = false;
                await runAICoderMouseHandler('handleMouseUp', mouse);
            })();
        });

        sidebar.on('select item', (_item, index) => {
            void (async () => {
                if ((sidebar as SidebarElement).vimaiSyncingSelection) {
                    return;
                }

                const plugin = sidebarHost.getActiveView();
                if (plugin?.id === 'explorer') {
                    const commands = await (plugin as ExplorerPlugin).handleSelect(index);
                    await executeCommands(commands);
                    refreshSidebar();
                    return;
                }
            })();
        });
    }
}
