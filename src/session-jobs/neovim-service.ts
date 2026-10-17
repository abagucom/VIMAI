import * as path from 'path';
import fs from 'fs-extra';

const DEFAULT_APP_NAME = 'vimai';
const DEFAULT_BASE_COMMAND = 'nvim -n -p';
const XDG_CONFIG_DIRECTORY = 'config';
const XDG_DATA_DIRECTORY = 'data';
const XDG_STATE_DIRECTORY = 'state';
const XDG_CACHE_DIRECTORY = 'cache';
const RUNTIME_FILE_NAME = 'vimai.runtime.json';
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

interface RuntimeConfig {
    auto_install: boolean;
    format_on_save: boolean;
    swap_file_action?: string;
    lsp_servers: string[];
    mason_packages: string[];
    none_ls_formatters: string[];
    none_ls_linters: string[];
    treesitter_parsers: string[];
    debuggers: string[];
    custom_lua_files: string[];
    lsp_settings: Record<string, unknown>;
}

const JAVASCRIPT_PRESET: NeovimLanguageConfig = {
    id: 'javascript',
    preset: 'javascript',
    treesitter: ['javascript', 'jsdoc', 'json', 'html', 'css'],
    lsp_servers: ['vtsls', 'eslint'],
    formatters: ['prettierd'],
    linters: ['eslint_d'],
    debuggers: ['js-debug-adapter'],
    mason_packages: [],
};

const TYPESCRIPT_PRESET: NeovimLanguageConfig = {
    id: 'typescript',
    preset: 'typescript',
    treesitter: ['typescript', 'tsx', 'json', 'html', 'css'],
    lsp_servers: ['vtsls', 'eslint'],
    formatters: ['prettierd'],
    linters: ['eslint_d'],
    debuggers: ['js-debug-adapter'],
    mason_packages: [],
};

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

        const runtimeConfig = this.buildRuntimeConfig(cwd, config);
        await fs.writeJson(path.join(managedConfigDir, RUNTIME_FILE_NAME), runtimeConfig, { spaces: 2 });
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

    private static buildRuntimeConfig(cwd: string, config: NeovimConfig): RuntimeConfig {
        const lspServers = new Set<string>();
        const masonPackages = new Set<string>();
        const formatters = new Set<string>();
        const linters = new Set<string>();
        const treesitterParsers = new Set<string>();
        const debuggers = new Set<string>();

        for (const language of config.languages.map(language => this.resolveLanguage(language))) {
            this.insertAll(lspServers, language.lsp_servers);
            this.insertAll(masonPackages, language.mason_packages);
            this.insertAll(formatters, language.formatters);
            this.insertAll(linters, language.linters);
            this.insertAll(treesitterParsers, language.treesitter);
            this.insertAll(debuggers, language.debuggers);
            this.insertAll(masonPackages, language.formatters);
            this.insertAll(masonPackages, language.linters);
            this.insertAll(masonPackages, language.debuggers);
        }

        this.insertAll(masonPackages, config.extra_mason_packages);

        return {
            auto_install: config.auto_install,
            format_on_save: config.format_on_save,
            swap_file_action: config.swap_file_action,
            lsp_servers: Array.from(lspServers),
            mason_packages: Array.from(masonPackages),
            none_ls_formatters: Array.from(formatters),
            none_ls_linters: Array.from(linters),
            treesitter_parsers: Array.from(treesitterParsers),
            debuggers: Array.from(debuggers),
            custom_lua_files: config.custom_lua_files.map(filePath => this.resolveCustomLuaPath(cwd, filePath)),
            lsp_settings: config.lsp_settings || {},
        };
    }

    private static resolveLanguage(language: NeovimLanguageConfig): NeovimLanguageConfig {
        const preset = this.languagePreset(language.preset);
        return {
            ...preset,
            ...language,
            id: language.id?.trim() || preset.id,
            preset: language.preset?.trim() || preset.preset,
            treesitter: this.extendUnique(preset.treesitter, language.treesitter),
            lsp_servers: this.extendUnique(preset.lsp_servers, language.lsp_servers),
            formatters: this.extendUnique(preset.formatters, language.formatters),
            linters: this.extendUnique(preset.linters, language.linters),
            debuggers: this.extendUnique(preset.debuggers, language.debuggers),
            mason_packages: this.extendUnique(preset.mason_packages, language.mason_packages),
        };
    }

    private static languagePreset(name: string): NeovimLanguageConfig {
        switch ((name || '').trim()) {
            case JAVASCRIPT_PRESET.preset:
                return { ...JAVASCRIPT_PRESET };
            case TYPESCRIPT_PRESET.preset:
                return { ...TYPESCRIPT_PRESET };
            default:
                return {
                    id: '',
                    preset: '',
                    treesitter: [],
                    lsp_servers: [],
                    formatters: [],
                    linters: [],
                    debuggers: [],
                    mason_packages: [],
                };
        }
    }

    private static extendUnique(existing: string[], nextValues: string[]): string[] {
        const merged = [...existing];
        for (const value of nextValues || []) {
            const trimmed = value.trim();
            if (trimmed && !merged.includes(trimmed)) {
                merged.push(trimmed);
            }
        }
        return merged;
    }

    private static insertAll(target: Set<string>, values: string[]) {
        for (const value of values || []) {
            const trimmed = value.trim();
            if (trimmed) {
                target.add(trimmed);
            }
        }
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

    private static resolveCustomLuaPath(cwd: string, filePath: string): string {
        return path.isAbsolute(filePath) ? filePath : path.join(cwd, filePath);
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

