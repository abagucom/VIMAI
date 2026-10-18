import blessed from 'blessed';
import { Config } from '../app-entry/config.ts';
import { SidebarHost, SidebarCommandType } from '../../plugins-tool-read/plugins.ts';
import {
	EventManagerActions,
	calculateSidebarMousePosition,
	createShortcutTrackers,
	isFocusedWithin,
	moveSidebarNavSelection,
	readSidebarNavState,
	SIDEBAR_NAV_HEADER_OFFSET,
	SidebarElement,
} from "../events-extra/event.types.js";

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
        onTerminalInputRouted?: () => void,
    ) {
        const { shortcutTracker, sidebarNavTracker } = createShortcutTrackers(config);

        const moveSelection = (delta: number): void => moveSidebarNavSelection(sidebarNav, screen, delta);

        const activateSidebarNavSelection = async (): Promise<void> => {
            const { selected } = readSidebarNavState(sidebarNav);
            const viewIndex = Math.max(0, selected - SIDEBAR_NAV_HEADER_OFFSET);
            const viewId = sidebarHost.getAllPluginIds()[viewIndex];
            if (!viewId) return;
            await executeCommands([{ type: SidebarCommandType.ActivateView, payload: viewId }]);
            sidebar.focus();
            refreshSidebar();
        };

        const handleSidebarNavKey = async (key: blessed.Widgets.Events.IKeyEventArg): Promise<boolean> => {
            const result = sidebarNavTracker.handleKey(key);
            if (result.pending) return true;
            switch (result.matchedAction) {
                case 'navUp': moveSelection(-1); return true;
                case 'navDown': moveSelection(1); return true;
                case 'navPageUp': moveSelection(-readSidebarNavState(sidebarNav).pageSize); return true;
                case 'navPageDown': moveSelection(readSidebarNavState(sidebarNav).pageSize); return true;
                case 'navOpen': await activateSidebarNavSelection(); return true;
                case 'navLeft': sidebar.focus(); screen.render(); return true;
                default: {
                    if (key.name === 'tab' || key.full === 'tab' || key.full === 'S-tab') {
                        if (key.shift || key.full === 'S-tab') {
                            actions.onFocusPrevious();
                        } else {
                            actions.onFocusNext();
                        }
                        return true;
                    }
                    return false;
                }
            }
        };

        const handleFocusedSidebarKey = async (ch: string, key: blessed.Widgets.Events.IKeyEventArg): Promise<void> => {
            if (await handleGlobalKey(key)) {
                return;
            }

            if (!sidebarHost.getActiveView()) {
                return;
            }

            const activePlugin = sidebarHost.getActiveView();
            const isTextPlugin = activePlugin?.id === 'search';
            if ((key.name === 'tab' || key.full === 'tab' || key.full === 'S-tab') && !isTextPlugin) {
                if (key.shift || key.full === 'S-tab') {
                    actions.onFocusPrevious();
                } else {
                    actions.onFocusNext();
                }
                return;
            }

            if (!isTextPlugin && (key.name === 'left' || key.name === 'right')) {
                if (key.name === 'left') {
                    actions.onFocusPrevious();
                } else {
                    actions.onFocusNext();
                }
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
                case 'explorer':
                    await executeCommands([{ type: SidebarCommandType.ActivateView, payload: 'explorer' }]);
                    sidebar.focus();
                    refreshSidebar();
                    return true;
                case 'openFile':
                    if (actions.onOpenFile) {
                        await actions.onOpenFile();
                    } else {
                        await executeCommands([{ type: SidebarCommandType.OpenExternalFilePicker }]);
                    }
                    return true;
                case 'newFile':
                    await actions.onNewFile?.();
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
                    await actions.onResetLayout();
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

        const runSidebarMouseHandler = async (
            handler: 'handleMouseDown' | 'handleMouseDrag' | 'handleMouseUp' | 'handleWheelDown' | 'handleWheelUp',
            mouse: blessed.Widgets.Events.IMouseEventArg,
        ): Promise<void> => {
            const plugin = sidebarHost.getActiveView();
            if (!plugin || typeof plugin[handler] !== 'function') {
                return;
            }

            const position = calculateSidebarMousePosition(sidebar, mouse);
            if (!position) {
                return;
            }

            const commands = plugin[handler]({} as any, position.col, position.row);
            await executeCommands(commands);
            refreshSidebar();
        };

        screen.on('keypress', (ch, key) => {
            void (async () => {
                if (isFocusedWithin(screen, sidebarNav)) {
                    if (await handleGlobalKey(key)) {
                        return;
                    }

                    await handleSidebarNavKey(key);
                    return;
                }

                if (isFocusedWithin(screen, sidebar)) {
                    await handleFocusedSidebarKey(ch ?? '', key);
                    return;
                }

                if (await handleGlobalKey(key)) {
                    return;
                }

                if (!shouldRouteTerminalInput()) {
                    return;
                }

                const isLeftArrow = (key.name === 'left' || key.full === 'left') && !key.ctrl && !key.meta && !key.shift;
                if (isLeftArrow) {
                    const inEditor = actions.isEditorFocused ? actions.isEditorFocused() : (actions.onFocusNav !== undefined || actions.isEditorAtStartOfLine !== undefined);
                    if (inEditor) {
                        const atStartOfLine = actions.isEditorAtStartOfLine ? actions.isEditorAtStartOfLine() : true;
                        if (atStartOfLine) {
                            if (actions.onFocusNav) {
                                actions.onFocusNav();
                            } else {
                                actions.onFocusPrevious();
                            }
                            return;
                        }
                    }
                }

                const pty = getCurrentPty();
                const input = (ch && ch.length > 0) ? ch : key.sequence;
                if (pty && input) {
                    pty.write(input);
                    onTerminalInputRouted?.();
                }
            })();
        });

        sidebar.on('mousedown', mouse => { void (async () => { sidebarMouseActive = true; await runSidebarMouseHandler('handleMouseDown', mouse); })(); });
        sidebar.on('mousemove', mouse => { void (async () => { if (sidebarMouseActive) await runSidebarMouseHandler('handleMouseDrag', mouse); })(); });
        sidebar.on('mouseup', mouse => { void (async () => { if (sidebarMouseActive) { sidebarMouseActive = false; await runSidebarMouseHandler('handleMouseUp', mouse); } })(); });
        sidebar.on('wheeldown', mouse => { void (async () => { await runSidebarMouseHandler('handleWheelDown', mouse); })(); });
        sidebar.on('wheelup', mouse => { void (async () => { await runSidebarMouseHandler('handleWheelUp', mouse); })(); });
        screen.on('mouseup', mouse => { void (async () => { if (sidebarMouseActive) { sidebarMouseActive = false; await runSidebarMouseHandler('handleMouseUp', mouse); } })(); });

        sidebar.on('select item', (_item, index) => {
            void (async () => {
                if ((sidebar as SidebarElement).vimaiSyncingSelection) {
                    return;
                }

                const plugin = sidebarHost.getActiveView();
                if (!plugin) {
                    return;
                }

                const commands = typeof plugin.handleSelect === 'function'
                    ? await Promise.resolve(plugin.handleSelect(index))
                    : plugin.handleClick({} as any, 0, index);
                await executeCommands(commands);
                refreshSidebar();
            })();
        });
    }
}
