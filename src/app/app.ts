import * as blessed from 'blessed';
import * as path from 'path';
import fs from 'fs-extra';
import { ConfigManager } from '../core/config.js';
import { PersistedState, StateManager } from '../core/state.js';
import { PtyManager } from '../core/pty.manager.js';
import { SidebarCommand, SidebarCommandType, SidebarHost } from '../core/plugins.js';
import { PaneManager } from '../core/pane.js';
import { JobManager } from '../core/job.manager.js';
import { ExplorerPlugin } from '../plugins/explorer/explorer.plugin.js';
import { FileSearchPlugin } from '../plugins/search/file_search.plugin.js';
import { SearchPlugin } from '../plugins/search/search.plugin.js';
import { GitPlugin } from '../plugins/git/git.plugin.js';
import { AICoderPlugin } from '../plugins/aicoder/aicoder.plugin.js';
import { HistoryMemoryPlugin } from '../plugins/history_memory/history_memory.plugin.js';
import { AppRenderer } from './rendering.js';
import { EventManager } from './event.manager.js';
import { NeovimService } from '../core/neovim.service.js';

export class VimaiApp {
    private screen: blessed.Widgets.Screen;
    private sidebar: blessed.Widgets.ListElement;
    private terminalBox: blessed.Widgets.Log;
    private ptyManager: PtyManager;
    private sidebarHost: SidebarHost;
    private paneManager: PaneManager;
    private jobManager: JobManager;
    private currentPty: any = null;
    private cwd: string;
    private editorCommand: string = '';

    constructor(cwd: string) {
        this.cwd = cwd;
        this.ptyManager = new PtyManager();
        this.sidebarHost = new SidebarHost();
        this.paneManager = new PaneManager();
        this.jobManager = new JobManager();

        this.screen = AppRenderer.createScreen();
        this.sidebar = AppRenderer.createSidebar(this.screen);
        this.terminalBox = AppRenderer.createTerminalBox(this.screen);
        this.sidebar.focus();
    }

    static builtinPluginIds(): string[] {
        return ['explorer', 'file_search', 'search', 'git', 'history_memory', 'aicoder'];
    }

    private createBuiltinPlugins() {
        return [
            new ExplorerPlugin(this.cwd),
            new FileSearchPlugin(this.cwd),
            new SearchPlugin(this.cwd),
            new GitPlugin(this.cwd),
            new HistoryMemoryPlugin(),
            new AICoderPlugin(),
        ];
    }

    private setupPlugins(state: PersistedState) {
        for (const plugin of this.createBuiltinPlugins()) {
            plugin.restoreState(this.cwd, state.sidebar_plugin_state[plugin.id]);
            this.sidebarHost.registerPlugin(plugin);
        }
    }

    private refreshSidebar() {
        const plugin = this.sidebarHost.getActiveView();
        if (plugin) {
            this.sidebar.setLabel(` ${plugin.label.toUpperCase()} `);
            this.sidebar.setItems(plugin.renderLines(this.sidebar.width as number));
        }
        this.screen.render();
    }

    private async resolveLaunchCwd(defaultPath: string): Promise<string> {
        if (defaultPath && await fs.pathExists(defaultPath)) {
            return defaultPath;
        }

        return this.cwd;
    }

    async run() {
        const config = await ConfigManager.load(path.join(this.cwd, 'vimai.toml'));
        const persistedState = config.state.load_state_file
            ? await StateManager.load(this.cwd)
            : StateManager.defaultState();

        await NeovimService.ensureRuntime(this.cwd, config.neovim);
        this.setupPlugins(persistedState);

        const launchCwd = await this.resolveLaunchCwd(config.git.default_path);
        const editorCommand = NeovimService.rewriteCommandForWorkspace(this.cwd, config.neovim, config.commands.pane2_right_top);
        this.editorCommand = editorCommand;
        this.sidebarHost.activateView(persistedState.sidebar_active_view || config.commands.sidebar_default);
        this.refreshSidebar();

        const mainPane = this.paneManager.createPane();
        this.currentPty = this.ptyManager.spawn(launchCwd, editorCommand);
        this.currentPty.onData((data: string) => {
            mainPane.addData(data);
            this.terminalBox.log(data);
            this.screen.render();
        });

        EventManager.setup(
            this.screen,
            this.sidebar,
            this.terminalBox,
            this.sidebarHost,
            config,
            () => this.currentPty,
            async commands => this.applySidebarCommands(commands),
            () => this.refreshSidebar()
        );

        this.screen.render();
    }

    private async applySidebarCommands(commands: SidebarCommand[]): Promise<void> {
        for (const command of commands) {
            switch (command.type) {
                case SidebarCommandType.ActivateView:
                    if (typeof command.payload === 'string') {
                        this.sidebarHost.activateView(command.payload);
                    }
                    break;
                case SidebarCommandType.OpenFile:
                    if (command.payload?.path) {
                        this.terminalBox.log(`{yellow-fg}Opening file: ${command.payload.path}{/yellow-fg}`);
                        if (this.currentPty && this.editorCommand.includes('nvim')) {
                            const paneCommand = NeovimService.buildPaneOpenCommand(command.payload.path, command.payload.focus !== false);
                            this.currentPty.write(`${paneCommand}\r`);
                        }
                    }
                    break;
                case SidebarCommandType.RunCommand:
                    if (typeof command.payload === 'string' && this.currentPty) {
                        this.currentPty.write(`${command.payload}\r`);
                    }
                    break;
                case SidebarCommandType.SetStatus:
                    if (command.payload) {
                        this.terminalBox.log(String(command.payload));
                    }
                    break;
                case SidebarCommandType.SetError:
                    if (command.payload) {
                        this.terminalBox.log(`{red-fg}${String(command.payload)}{/red-fg}`);
                    }
                    break;
                case SidebarCommandType.SetWorkspacePath:
                    if (typeof command.payload === 'string') {
                        this.cwd = command.payload;
                    }
                    break;
                case SidebarCommandType.ClearStatus:
                case SidebarCommandType.ClearError:
                case SidebarCommandType.FocusTarget:
                    break;
            }
        }
    }
}
