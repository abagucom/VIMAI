import * as blessed from 'blessed';
import { SidebarHost, SidebarCommandType } from '../core/plugins.js';
import { InputDispatcher } from './input-dispatch.js';
import { ExplorerPlugin } from '../plugins/explorer/explorer.plugin.js';

export class EventManager {
    static setup(
        screen: blessed.Widgets.Screen,
        sidebar: blessed.Widgets.ListElement,
        terminalBox: blessed.Widgets.LogElement,
        sidebarHost: SidebarHost,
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

        // This is a simplification of terminal input setup
        // screen.on('keypress', (ch, key) => { ... });

        sidebar.on('select', async (item, index) => {
            const plugin = sidebarHost.getActiveView();
            if (plugin?.id === 'explorer') {
                const commands = await (plugin as ExplorerPlugin).handleSelect(index);
                commands.forEach(cmd => {
                    if (cmd.type === SidebarCommandType.OpenFile) {
                        terminalBox.log(`{yellow-fg}Opening file: ${cmd.payload.path}{/yellow-fg}`);
                    }
                });
                refreshSidebar();
            }
        });
    }
}
