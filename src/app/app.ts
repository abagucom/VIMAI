import * as blessed from 'blessed';
import * as path from 'path';
import { ConfigManager } from '../core/config.js';
import { StateManager } from '../core/state.js';
import { PtyManager } from '../core/pty.manager.js';
import { SidebarHost, SidebarCommandType } from '../core/plugins.js';
import { ExplorerPlugin } from '../plugins/explorer/explorer.plugin.js';
import { GitPlugin } from '../plugins/git/git.plugin.js';
import { AICoderPlugin } from '../plugins/aicoder/aicoder.plugin.js';
import { AppRenderer } from './rendering.js';
import { InputDispatcher } from './input-dispatch.js';
import { NeovimService } from '../core/neovim.service.js';

export class VimaiApp {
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

        this.screen = AppRenderer.createScreen();
        this.sidebar = AppRenderer.createSidebar(this.screen);
        this.terminalBox = AppRenderer.createTerminalBox(this.screen);

        this.setupPlugins();
        this.setupEvents();
    }

    private setupPlugins() {
        this.sidebarHost.registerPlugin(new ExplorerPlugin(this.cwd));
        this.sidebarHost.registerPlugin(new GitPlugin(this.cwd));
        this.sidebarHost.registerPlugin(new AICoderPlugin());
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
        InputDispatcher.setupGlobalKeys(
            this.screen, 
            () => process.exit(0),
            () => {
                const ids = this.sidebarHost.getAllPluginIds();
                const current = this.sidebarHost.getActiveView()?.id;
                const nextIdx = (ids.indexOf(current!) + 1) % ids.length;
                this.sidebarHost.activateView(ids[nextIdx]);
                this.refreshSidebar();
            }
        );

        InputDispatcher.setupTerminalInput(this.screen, this.currentPty, this.sidebar);

        this.sidebar.on('select', async (item, index) => {
            const plugin = this.sidebarHost.getActiveView();
            if (plugin?.id === 'explorer') {
                const commands = await (plugin as ExplorerPlugin).handleSelect(index);
                commands.forEach(cmd => {
                    if (cmd.type === SidebarCommandType.OpenFile) {
                        this.terminalBox.log(`{yellow-fg}Opening file: ${cmd.payload.path}{/yellow-fg}`);
                    }
                });
                this.refreshSidebar();
            }
        });
    }

    async run() {
        const config = await ConfigManager.load(path.join(this.cwd, 'vimai.toml'));
        await StateManager.load(this.cwd);

        // Neovim isolated setup
        await NeovimService.ensureRuntime(this.cwd, config.neovim);
        
        this.currentPty = this.ptyManager.spawn(this.cwd);
        this.currentPty.onData((data: string) => {
            this.terminalBox.add(data);
            this.screen.render();
        });

        this.screen.render();
    }
}
