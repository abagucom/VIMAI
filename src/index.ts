import * as blessed from 'blessed';
import * as path from 'path';
import { ConfigManager } from './core/config.js';
import { StateManager } from './core/state.js';
import { theme } from './ui/theme.js';
import { PtyManager } from './core/pty.manager.js';
import { SidebarHost, SidebarCommandType } from './core/plugins.js';
import { ExplorerPlugin } from './plugins/explorer/explorer.plugin.js';
import { GitPlugin } from './plugins/git/git.plugin.js';
import { AICoderPlugin } from './plugins/aicoder/aicoder.plugin.js';
import { SearchPlugin } from './plugins/search/search.plugin.js';
import { FileSearchPlugin } from './plugins/search/file_search.plugin.js';
import { HistoryMemoryPlugin } from './plugins/history_memory/history_memory.plugin.js';


class VimaiApp {
    private screen: blessed.Widgets.Screen;
    private sidebar: blessed.Widgets.ListElement;
    private terminalBox: blessed.Widgets.LogElement;
    private ptyManager: PtyManager;
    private sidebarHost: SidebarHost;
    private currentPty: any = null;
    private cwd: string;

    constructor(cwd: string) {
        this.cwd = cwd;
        this.ptyManager = new PtyManager();
        this.sidebarHost = new SidebarHost();

        this.screen = blessed.screen({
            smartCSR: true,
            title: 'VIMAI - Integrated Dev Environment',
            fullUnicode: true,
        });

        this.sidebar = blessed.list({
            parent: this.screen,
            label: ' EXPLORER ',
            keys: true,
            mouse: true,
            ...theme.sidebar as any
        });

        this.terminalBox = blessed.log({
            parent: this.screen,
            label: ' TERMINAL ',
            scrollable: true,
            alwaysScroll: true,
            ...theme.mainContent as any
        });

        this.setupPlugins();
        this.setupEvents();
    }

    private setupPlugins() {
        this.sidebarHost.registerPlugin(new ExplorerPlugin(this.cwd));
        this.sidebarHost.registerPlugin(new GitPlugin(this.cwd));
        this.sidebarHost.registerPlugin(new AICoderPlugin());
        this.sidebarHost.registerPlugin(new SearchPlugin(this.cwd));
        this.sidebarHost.registerPlugin(new FileSearchPlugin(this.cwd));
        this.sidebarHost.registerPlugin(new HistoryMemoryPlugin());

        
        this.refreshSidebar();
    }

    private refreshSidebar() {
        const plugin = this.sidebarHost.getActiveView();
        if (plugin) {
            this.sidebar.setLabel(` ${plugin.label.toUpperCase()} `);
            this.sidebar.setItems(plugin.renderLines(this.sidebar.width as number));
        }
        this.screen.render();
    }

    private setupEvents() {
        this.screen.key(['q', 'C-c'], () => process.exit(0));
        
        // Toggle sidebars
        this.screen.key(['tab'], () => {
             const ids = this.sidebarHost.getAllPluginIds();
             const current = this.sidebarHost.getActiveView()?.id;
             const nextIdx = (ids.indexOf(current!) + 1) % ids.length;
             this.sidebarHost.activateView(ids[nextIdx]);
             this.refreshSidebar();
        });

        // Input to Terminal
        this.screen.on('keypress', (ch, key) => {
            if (this.currentPty && !this.sidebar.focused) {
                this.currentPty.write(ch || key.sequence);
            }
        });

        this.sidebar.on('select', async (item, index) => {
            const plugin = this.sidebarHost.getActiveView();
            // Handle plugin selection logic (e.g. Explorer open file)
            if (plugin?.id === 'explorer') {
                const commands = await (plugin as ExplorerPlugin).handleSelect(index);
                commands.forEach(cmd => {
                    if (cmd.type === SidebarCommandType.OpenFile) {
                        this.terminalBox.log(`{yellow-fg}Opening file: ${cmd.payload.path}{/yellow-fg}`);
                        // In a real migration, we'd spawn nvim or similar
                    }
                });
                this.refreshSidebar();
            }
        });
    }

    async run() {
        const config = await ConfigManager.load(path.join(this.cwd, 'vimai.toml'));
        const state = await StateManager.load(this.cwd);

        this.currentPty = this.ptyManager.spawn(this.cwd);
        this.currentPty.onData((data: string) => {
            this.terminalBox.add(data);
            this.screen.render();
        });

        this.screen.render();
    }
}

const app = new VimaiApp(process.cwd());
app.run();
