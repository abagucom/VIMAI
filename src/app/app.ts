import * as blessed from 'blessed';
import * as path from 'path';
import fs from 'fs-extra';
import { ConfigManager } from '../core/config.js';
import { PluginManager } from '../core/plugin.manager.js';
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
import { OutputPlugin } from '../plugins/output/output.plugin.js';
import { AppRenderer } from './rendering.js';
import { EventManager } from './event.manager.js';
import { NeovimService } from '../core/neovim.service.js';

export class VimaiApp {
    private screen: blessed.Widgets.Screen;
    private sidebar: blessed.Widgets.ListElement;
    private terminalBox: blessed.Widgets.Log;
    private secondaryTerminalBox: blessed.Widgets.Log;
    private ptyManager: PtyManager;
    private pluginManager: PluginManager;
    private sidebarHost: SidebarHost;
    private paneManager: PaneManager;
    private jobManager: JobManager;
    private currentPty: any = null;
    private secondaryPty: any = null;
    private cwd: string;
    private editorCommand: string = '';
    private secondaryEditorCommand: string = '';
    private shouldPersistState: boolean = false;
    private initialState: PersistedState = StateManager.defaultState();

    constructor(cwd: string) {
        this.cwd = cwd;
        this.ptyManager = new PtyManager();
        this.pluginManager = new PluginManager();
        this.sidebarHost = new SidebarHost();
        this.paneManager = new PaneManager();
        this.jobManager = new JobManager();

        this.screen = AppRenderer.createScreen();
        this.sidebar = AppRenderer.createSidebar(this.screen);
        this.terminalBox = AppRenderer.createTerminalBox(this.screen);
        this.secondaryTerminalBox = AppRenderer.createSecondaryTerminalBox(this.screen);
        this.secondaryTerminalBox.hide();
        this.sidebar.focus();
    }

    static builtinPluginIds(): string[] {
        return ['explorer', 'file_search', 'search', 'git', 'history_memory', 'aicoder', 'output'];
    }

    static resolveStartupCommands(
        defaults: { pane2_right_top: string; pane3_right_bottom: string },
        persistedCommands: Record<number, string>
    ): { primary: string; secondary: string } {
        return {
            primary: persistedCommands[2] || defaults.pane2_right_top,
            secondary: persistedCommands[3] || defaults.pane3_right_bottom,
        };
    }

    private createBuiltinPlugins(outputDefault: string) {
        return [
            new ExplorerPlugin(this.cwd),
            new FileSearchPlugin(this.cwd),
            new SearchPlugin(this.cwd),
            new GitPlugin(this.cwd),
            new HistoryMemoryPlugin(),
            new AICoderPlugin(),
            new OutputPlugin(outputDefault),
        ];
    }

    private setupPlugins(state: PersistedState, outputDefault: string) {
        for (const plugin of this.createBuiltinPlugins(outputDefault)) {
            plugin.restoreState(this.cwd, state.sidebar_plugin_state[plugin.id]);
            this.sidebarHost.registerPlugin(plugin);
        }
    }

    private refreshSidebar() {
        const plugin = this.sidebarHost.getActiveView();
        if (plugin) {
            this.sidebar.setLabel(` ${plugin.label.toUpperCase()} `);
            this.sidebar.setItems(this.sidebarHost.renderActiveLines(this.sidebar.width as number));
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
        this.shouldPersistState = config.state.load_state_file;
        const persistedState = config.state.load_state_file
            ? await StateManager.load(this.cwd)
            : StateManager.defaultState();
        this.initialState = persistedState;

        await NeovimService.ensureRuntime(this.cwd, config.neovim);
        this.setupPlugins(persistedState, config.commands.output_default);

        const launchCwd = await this.resolveLaunchCwd(config.git.default_path);
        const startupCommands = VimaiApp.resolveStartupCommands(config.commands, persistedState.pane_commands);
        const editorCommand = NeovimService.rewriteCommandForWorkspace(this.cwd, config.neovim, startupCommands.primary);
        const secondaryEditorCommand = startupCommands.secondary
            ? NeovimService.rewriteCommandForWorkspace(this.cwd, config.neovim, startupCommands.secondary)
            : '';
        this.editorCommand = editorCommand;
        this.secondaryEditorCommand = secondaryEditorCommand;
        this.sidebarHost.setWorkspaceRoots([launchCwd]);
        this.sidebarHost.activateView(persistedState.sidebar_active_view || config.commands.sidebar_default);
        this.refreshSidebar();

        for (const [name, pluginCommand] of Object.entries(config.plugins)) {
            if (typeof pluginCommand !== 'string') {
                continue;
            }

            try {
                this.pluginManager.startPlugin(name, pluginCommand);
            } catch (error) {
                this.terminalBox.log(`{red-fg}Plugin failed: ${String(error)}{/red-fg}`);
            }
        }

        const mainPane = this.paneManager.createPane();
        mainPane.lastCommand = editorCommand;
        this.currentPty = this.ptyManager.spawn(launchCwd, editorCommand);
        this.currentPty.onData((data: string) => {
            mainPane.addData(data);
            this.terminalBox.log(data);
            this.screen.render();
        });

        if (secondaryEditorCommand.trim()) {
            this.terminalBox.height = '70%' as any;
            this.secondaryTerminalBox.show();

            const secondaryPane = this.paneManager.createPane();
            secondaryPane.lastCommand = secondaryEditorCommand;
            this.secondaryPty = this.ptyManager.spawn(launchCwd, secondaryEditorCommand);
            this.secondaryPty.onData((data: string) => {
                secondaryPane.addData(data);
                this.secondaryTerminalBox.log(data);
                this.screen.render();
            });
        } else {
            this.terminalBox.height = '100%' as any;
            this.secondaryTerminalBox.hide();
        }

        EventManager.setup(
            this.screen,
            this.sidebar,
            this.terminalBox,
            this.sidebarHost,
            config,
            () => this.currentPty,
            async commands => this.applySidebarCommands(commands),
            () => this.refreshSidebar(),
            async () => this.shutdown()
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
                        this.sidebarHost.trackOpenFile(command.payload.path, command.payload.add_to_open_editors !== false);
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
                        this.sidebarHost.setWorkspaceRoots([command.payload]);
                    }
                    break;
                case SidebarCommandType.ClearStatus:
                case SidebarCommandType.ClearError:
                case SidebarCommandType.FocusTarget:
                    break;
            }
        }
    }

    private async shutdown(): Promise<void> {
        if (this.shouldPersistState) {
            await StateManager.save(this.cwd, {
                ...this.initialState,
                pane_commands: {
                    ...this.initialState.pane_commands,
                    2: this.editorCommand,
                    3: this.secondaryEditorCommand,
                },
                sidebar_active_view: this.sidebarHost.getActiveViewId(),
                sidebar_plugin_state: this.sidebarHost.persistedPluginState(),
            });
        }

        this.secondaryPty?.kill?.();
        this.pluginManager.stopAll();
        process.exit(0);
    }
}
