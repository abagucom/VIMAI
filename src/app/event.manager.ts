import * as blessed from 'blessed';
import { Config } from '../core/config.js';
import { SidebarHost, SidebarCommandType } from '../core/plugins.js';
import { InputDispatcher } from './input-dispatch.js';
import { ExplorerPlugin } from '../plugins/explorer/explorer.plugin.js';

export class EventManager {
    static setup(
        screen: blessed.Widgets.Screen,
        sidebar: blessed.Widgets.ListElement,
        terminalBox: blessed.Widgets.Log,
        sidebarHost: SidebarHost,
        config: Config,
        getCurrentPty: () => any,
        executeCommands: (commands: any[]) => Promise<void>,
        refreshSidebar: () => void
    ) {
        InputDispatcher.setupGlobalKeys(
            screen,
            () => process.exit(0),
            () => {
                const ids = sidebarHost.getAllPluginIds();
                const current = sidebarHost.getActiveView()?.id;
                const nextIdx = (ids.indexOf(current!) + 1) % ids.length;
                sidebarHost.activateView(ids[nextIdx]);
                refreshSidebar();
            }
        );

        InputDispatcher.setupTerminalInput(screen, getCurrentPty, sidebar);

        sidebar.on('keypress', async (ch, key) => {
            if (InputDispatcher.matchesShortcutBindings(key, config.shortcuts.file_search_popup)) {
                await executeCommands([{ type: SidebarCommandType.ActivateView, payload: 'file_search' }]);
                refreshSidebar();
                return;
            }

            const plugin = sidebarHost.getActiveView();
            if (!plugin) {
                return;
            }

            const commands = await plugin.handleKey(ch ?? '', key, config);
            await executeCommands(commands);
            refreshSidebar();
        });

        sidebar.on('select', async (item, index) => {
            const plugin = sidebarHost.getActiveView();
            if (plugin?.id === 'explorer') {
                const commands = await (plugin as ExplorerPlugin).handleSelect(index);
                await executeCommands(commands);
                refreshSidebar();
            }
        });
    }
}
