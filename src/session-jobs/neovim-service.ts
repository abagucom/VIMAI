import * as path from 'path';
import fs from 'fs-extra';

const DEFAULT_APP_NAME = 'vimai';
const DEFAULT_BASE_COMMAND = 'nvim -n -p';
const XDG_CONFIG_DIRECTORY = 'config';
const XDG_DATA_DIRECTORY = 'data';
const XDG_STATE_DIRECTORY = 'state';
const XDG_CACHE_DIRECTORY = 'cache';
const MANAGED_NEOVIM_COMMAND_PLACEHOLDER = '${managed_neovim_command}';
const MANAGED_VIM_COMMAND_PLACEHOLDER = '${managed_vim_command}';

interface NeovimLanguageConfig {
    id: string;
    preset: string;
    treesitter: string[];
    lsp_servers: string[];
    formatters: string[];
    linters: string[];
    debuggers: string[];
    mason_packages: string[];
}

interface NeovimConfig {
    enabled: boolean;
    app_name: string;
    base_command: string;
    auto_install: boolean;
    format_on_save: boolean;
    swap_file_action?: string;
    extra_mason_packages: string[];
    custom_lua_files: string[];
    lsp_settings: Record<string, unknown>;
    languages: NeovimLanguageConfig[];
}

export class NeovimService {
    private static WORKSPACE_RUNTIME_ROOT_DIR = '.vimai';
    private static WORKSPACE_NEOVIM_DIRECTORY = 'nvim';

    static isLaunchCommand(command: string): boolean {
        return /\b(?:vim|nvim)(?:\s|$)/.test(command.trim());
    }

    static async ensureRuntime(cwd: string, config: NeovimConfig): Promise<void> {
        if (!config.enabled) return;

        const runtimeDirs = this.workspaceRuntimeDirs(cwd);

        await Promise.all([
            fs.ensureDir(runtimeDirs.configHome),
            fs.ensureDir(runtimeDirs.dataHome),
            fs.ensureDir(runtimeDirs.stateHome),
            fs.ensureDir(runtimeDirs.cacheHome)
        ]);

        const managedConfigDir = this.managedConfigDir(cwd, config.app_name);
        await fs.ensureDir(managedConfigDir);

        const templateSrc = path.join(cwd, 'runtime', 'nvim');
        if (await fs.pathExists(templateSrc)) {
            await fs.copy(templateSrc, managedConfigDir, { overwrite: true });
        }
    }

    static buildLaunchCommand(cwd: string, config: NeovimConfig): string {
        const runtimeDirs = this.workspaceRuntimeDirs(cwd);
        const appName = config.app_name.trim() || DEFAULT_APP_NAME;
        const baseCommand = config.base_command.trim() || DEFAULT_BASE_COMMAND;

        const env = [
            `XDG_CONFIG_HOME=${this.shellEnvValue(runtimeDirs.configHome)}`,
            `XDG_DATA_HOME=${this.shellEnvValue(runtimeDirs.dataHome)}`,
            `XDG_STATE_HOME=${this.shellEnvValue(runtimeDirs.stateHome)}`,
            `XDG_CACHE_HOME=${this.shellEnvValue(runtimeDirs.cacheHome)}`,
            `NVIM_APPNAME=${this.shellEnvValue(appName)}`
        ].join(' ');

        return `${env} ${baseCommand}`;
    }

    static rewriteCommandForWorkspace(cwd: string, config: NeovimConfig, command: string): string {
        const trimmed = command.trim();
        const workspaceCommand = this.buildLaunchCommand(cwd, config);
        const bareCommand = this.buildBareLaunchCommand(config);
        const baseCommand = config.base_command.trim() || DEFAULT_BASE_COMMAND;

        if (!trimmed) {
            return workspaceCommand;
        }

        if (trimmed.includes(MANAGED_NEOVIM_COMMAND_PLACEHOLDER) || trimmed.includes(MANAGED_VIM_COMMAND_PLACEHOLDER)) {
            return trimmed
                .replaceAll(MANAGED_NEOVIM_COMMAND_PLACEHOLDER, workspaceCommand)
                .replaceAll(MANAGED_VIM_COMMAND_PLACEHOLDER, workspaceCommand);
        }

        for (const prefix of [workspaceCommand, bareCommand, baseCommand, DEFAULT_BASE_COMMAND]) {
            if (trimmed === prefix) {
                return workspaceCommand;
            }
            if (trimmed.startsWith(`${prefix} `)) {
                return `${workspaceCommand}${trimmed.slice(prefix.length)}`;
            }
        }

        return trimmed;
    }

    static buildOpenCommand(baseCommand: string, filePath: string): string {
        const command = baseCommand.trim() || DEFAULT_BASE_COMMAND;
        return `${command} ${this.shellQuote(filePath)}`;
    }

    static buildPaneOpenCommand(filePath: string, addToOpenEditors: boolean): string {
        const escapedPath = filePath.replace(/'/g, "''");
        const command = addToOpenEditors ? 'tab drop ' : 'hide edit ';
        return `\x1b:execute '${command}' . fnameescape('${escapedPath}')`;
    }



    private static workspaceRuntimeDirs(cwd: string) {
        const root = path.join(cwd, this.WORKSPACE_RUNTIME_ROOT_DIR, this.WORKSPACE_NEOVIM_DIRECTORY);
        return {
            configHome: path.join(root, XDG_CONFIG_DIRECTORY),
            dataHome: path.join(root, XDG_DATA_DIRECTORY),
            stateHome: path.join(root, XDG_STATE_DIRECTORY),
            cacheHome: path.join(root, XDG_CACHE_DIRECTORY),
        };
    }

    private static managedConfigDir(cwd: string, appName: string): string {
        const resolvedAppName = appName.trim() || DEFAULT_APP_NAME;
        return path.join(this.workspaceRuntimeDirs(cwd).configHome, resolvedAppName);
    }


    private static buildBareLaunchCommand(config: NeovimConfig): string {
        const appName = config.app_name.trim() || DEFAULT_APP_NAME;
        const baseCommand = config.base_command.trim() || DEFAULT_BASE_COMMAND;
        return `NVIM_APPNAME=${this.shellEnvValue(appName)} ${baseCommand}`;
    }

    private static shellEnvValue(value: string): string {
        return /^[A-Za-z0-9_./-]+$/.test(value) ? value : this.shellQuote(value);
    }

    private static shellQuote(value: string): string {
        if (!value) {
            return "''";
        }
        return `'${value.replace(/'/g, `'\\''`)}'`;
    }
}

export { NeovimService as VimService };

