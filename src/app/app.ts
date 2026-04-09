import * as blessed from 'blessed';
import * as path from 'path';
import { ConfigManager } from '../core/config.js';
import { StateManager } from '../core/state.js';
import { PtyManager } from '../core/pty.manager.js';
import { SidebarHost } from '../core/plugins.js';
import { PaneManager } from '../core/pane.js';
import { JobManager } from '../core/job.manager.js';
import { ExplorerPlugin } from '../plugins/explorer/explorer.plugin.js';
import { GitPlugin } from '../plugins/git/git.plugin.js';
import { AICoderPlugin } from '../plugins/aicoder/aicoder.plugin.js';
import { AppRenderer } from './rendering.js';
import { EventManager } from './event.manager.js';
import { NeovimService } from '../core/neovim.service.js';

export class VimaiApp {
    private screen: blessed.Widgets.Screen;
    private sidebar: blessed.Widgets.ListElement;
    private terminalBox: blessed.Widgets.LogElement;
    private ptyManager: PtyManager;
    private sidebarHost: SidebarHost;
    private paneManager: PaneManager;
    private jobManager: JobManager;
    private currentPty: any = null;
    private cwd: string;

    constructor(cwd: string) {
        this.cwd = cwd;
        this.ptyManager = new PtyManager();
        this.sidebarHost = new SidebarHost();
        this.paneManager = new PaneManager();
        this.jobManager = new JobManager();

        this.screen = AppRenderer.createScreen();
        this.sidebar = AppRenderer.createSidebar(this.screen);
        this.terminalBox = AppRenderer.createTerminalBox(this.screen);

        this.setupPlugins();
        EventManager.setup(
            this.screen, 
            this.sidebar, 
            this.terminalBox, 
            this.sidebarHost, 
            () => this.refreshSidebar()
        );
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

    async run() {
        const config = await ConfigManager.load(path.join(this.cwd, 'vimai.toml'));
        await StateManager.load(this.cwd);

        await NeovimService.ensureRuntime(this.cwd, config.neovim);
        
        const mainPane = this.paneManager.createPane();
        this.currentPty = this.ptyManager.spawn(this.cwd);
        this.currentPty.onData((data: string) => {
            mainPane.addData(data);
            this.terminalBox.add(data);
            this.screen.render();
        });

        this.screen.render();
    }
}
