import fs from 'fs-extra';
import * as path from 'path';
import * as os from 'os';
import * as toml from 'toml';
import { parseEnv } from 'node:util';
import { fileURLToPath } from 'node:url';
import { z } from 'zod';

export const ShortcutBindingsSchema = z.union([
    z.string().transform(s => [s]),
    z.array(z.string())
]);

export type ShortcutBindings = z.infer<typeof ShortcutBindingsSchema>;
export const MANAGED_NEOVIM_COMMAND_PLACEHOLDER = '${managed_neovim_command}';
const DEFAULT_CONFIG_FILE_NAME = 'vimai.toml';
const DEFAULT_ENV_FILE_NAME = 'env.dev';
const ENV_PLACEHOLDER_REGEX = /\$\{env:([A-Za-z_][A-Za-z0-9_]*)(?::-([^}]*))?\}/g;
const MODULE_DIR = path.dirname(fileURLToPath(import.meta.url));

function resolveBundledDefaultConfigPath(): string {
    const candidates = [
        path.resolve(MODULE_DIR, '..', '..', DEFAULT_CONFIG_FILE_NAME),
        path.resolve(MODULE_DIR, '..', '..', '..', DEFAULT_CONFIG_FILE_NAME),
    ];

    const matchedPath = candidates.find(candidate => fs.existsSync(candidate));
    if (!matchedPath) {
        throw new Error(`Unable to locate bundled config template ${DEFAULT_CONFIG_FILE_NAME}`);
    }

    return matchedPath;
}

const BUNDLED_DEFAULT_CONFIG_PATH = resolveBundledDefaultConfigPath();

const CommandPipelineSchema = z.array(z.string());

type PluginValue = string | number | boolean | PluginValue[] | { [key: string]: PluginValue };
type ConfigTomlValue = string | number | boolean | ConfigTomlValue[] | { [key: string]: ConfigTomlValue };
type ConfigTomlObject = Record<string, ConfigTomlValue>;

function isConfigTomlObject(value: unknown): value is ConfigTomlObject {
    return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function parseTomlObject(content: string, sourcePath: string): ConfigTomlObject {
    const parsed = toml.parse(content);
    if (!isConfigTomlObject(parsed)) {
        throw new Error(`Invalid TOML root in ${sourcePath}`);
    }

    return parsed;
}

function loadBundledDefaultConfig(): ConfigTomlObject {
    const content = fs.readFileSync(BUNDLED_DEFAULT_CONFIG_PATH, 'utf-8');
    return parseTomlObject(content, BUNDLED_DEFAULT_CONFIG_PATH);
}

const BUNDLED_DEFAULT_CONFIG = loadBundledDefaultConfig();

const PluginValueSchema: z.ZodType<PluginValue> = z.lazy(() =>
    z.union([
        z.string(),
        z.number(),
        z.boolean(),
        z.array(PluginValueSchema),
        z.record(z.string(), PluginValueSchema),
    ])
);

const CommandsSchema = z.object({
    pane1_left: z.string(),
    pane2_right_top: z.string(),
    pane3_right_bottom: z.string(),
    sidebar_default: z.string(),
    output_default: z.string(),
});

const ExplorerAiCommitSchema = z.object({
    model: z.string(),
    use_thinking_model: z.boolean(),
    timeout_secs: z.number(),
});

const ExplorerCommandsSchema = z.object({
    walk: CommandPipelineSchema,
    create_dir: CommandPipelineSchema,
    create_file: CommandPipelineSchema,
    realpath: CommandPipelineSchema,
    item_type: CommandPipelineSchema,
});

const ExplorerShortcutsSchema = z.object({
    tree_up: ShortcutBindingsSchema,
    tree_down: ShortcutBindingsSchema,
    tree_open: ShortcutBindingsSchema,
    tree_select: ShortcutBindingsSchema,
    tree_toggle: ShortcutBindingsSchema,
    tree_parent: ShortcutBindingsSchema,
    tree_cancel: ShortcutBindingsSchema,
    tree_open_prefix: ShortcutBindingsSchema,
    tree_open_file: ShortcutBindingsSchema,
    tree_open_dir: ShortcutBindingsSchema,
    tree_open_workspace: ShortcutBindingsSchema,
    tree_remove_external: ShortcutBindingsSchema,
    tree_create_dir_prefix: ShortcutBindingsSchema,
    tree_create_dir: ShortcutBindingsSchema,
    tree_create_file: ShortcutBindingsSchema,
    tree_delete_prefix: ShortcutBindingsSchema,
    tree_delete_file: ShortcutBindingsSchema,
    tree_delete_dir: ShortcutBindingsSchema,
    tree_restore_prefix: ShortcutBindingsSchema,
    tree_restore_file: ShortcutBindingsSchema,
    tree_restore_dir: ShortcutBindingsSchema,
});

const ShortcutsSchema = z.object({
    base_shortcut: z.string(),
    split_vertical: ShortcutBindingsSchema,
    split_horizontal: ShortcutBindingsSchema,
    new_tab: ShortcutBindingsSchema,
    focus_next: ShortcutBindingsSchema,
    focus_previous: ShortcutBindingsSchema,
    close_pane: ShortcutBindingsSchema,
    reset_layout: ShortcutBindingsSchema,
    resize_width_increase: ShortcutBindingsSchema,
    resize_width_decrease: ShortcutBindingsSchema,
    resize_height_increase: ShortcutBindingsSchema,
    resize_height_decrease: ShortcutBindingsSchema,
    quit: ShortcutBindingsSchema,
    help: ShortcutBindingsSchema,
    save_workspace: ShortcutBindingsSchema,
    command_palette: ShortcutBindingsSchema,
    nav_up: ShortcutBindingsSchema,
    nav_down: ShortcutBindingsSchema,
    nav_page_up: ShortcutBindingsSchema,
    nav_page_down: ShortcutBindingsSchema,
    nav_open: ShortcutBindingsSchema,
    nav_open_alt: ShortcutBindingsSchema,
    nav_left: ShortcutBindingsSchema,
    nav_right: ShortcutBindingsSchema,
    file_search_popup: ShortcutBindingsSchema,
    search: ShortcutBindingsSchema,
    log_clear: ShortcutBindingsSchema,
    log_top: ShortcutBindingsSchema,
    log_bottom: ShortcutBindingsSchema,
    output_open: ShortcutBindingsSchema,
});

const AICoderConfigSchema = z.object({
    endpoint: z.string(),
    model: z.string(),
    use_thinking_model: z.boolean(),
    token_count: z.string(),
    no_of_parallel_requests: z.number(),
    navigate_up_shortcut: ShortcutBindingsSchema,
    navigate_down_shortcut: ShortcutBindingsSchema,
    navigate_left_shortcut: ShortcutBindingsSchema,
    navigate_right_shortcut: ShortcutBindingsSchema,
    send_shortcut: ShortcutBindingsSchema,
    clear_shortcut: ShortcutBindingsSchema,
    menu_shortcut: ShortcutBindingsSchema,
    attach_shortcut: ShortcutBindingsSchema,
    refresh_shortcut: ShortcutBindingsSchema,
    summary_trigger_percent: z.number(),
    output_buffer_percent: z.number(),
    summary_percent: z.number(),
    default_show_mode: z.string(),
});

const SearchFlagsSchema = z.object({
    case_insensitive: z.string(),
    whole_word: z.string(),
});

const SearchCommandsSchema = z.object({
    search: CommandPipelineSchema,
    replace: CommandPipelineSchema,
    replace_all: CommandPipelineSchema,
});

const GitCommandsSchema = z.object({
    status: CommandPipelineSchema,
    branches: CommandPipelineSchema,
    add: CommandPipelineSchema,
    reset: CommandPipelineSchema,
    commit: CommandPipelineSchema,
    commit_all_modified: CommandPipelineSchema,
    commit_all: CommandPipelineSchema,
    checkout: CommandPipelineSchema,
    diff: CommandPipelineSchema,
    diff_staged: CommandPipelineSchema,
    fetch: CommandPipelineSchema,
    pull: CommandPipelineSchema,
    push: CommandPipelineSchema,
    branch_create: CommandPipelineSchema,
    stage_all: CommandPipelineSchema,
    unstage_all: CommandPipelineSchema,
});

const FileSearchCommandsSchema = z.object({
    list: CommandPipelineSchema,
});

const OutputConfigSchema = z.object({
    logs_pane_line_count: z.number().int().positive(),
});

const NeovimLanguageSchema = z.object({
    id: z.string(),
    preset: z.string().default(''),
    treesitter: z.array(z.string()).default([]),
    lsp_servers: z.array(z.string()).default([]),
    formatters: z.array(z.string()).default([]),
    linters: z.array(z.string()).default([]),
    debuggers: z.array(z.string()).default([]),
    mason_packages: z.array(z.string()).default([]),
});

export const ConfigSchema = z.object({
    commands: CommandsSchema,
    shortcuts: ShortcutsSchema,
    explorer: z.object({
        show_second_explorer_toggle: z.boolean(),
        swap_file_action: z.enum(['delete', 'edit_anyway', 'recover', 'read_only']).default('delete'),
        ai_commit: ExplorerAiCommitSchema,
        commands: ExplorerCommandsSchema,
        shortcuts: ExplorerShortcutsSchema,
    }),
    search: z.object({
        flags: SearchFlagsSchema,
        commands: SearchCommandsSchema,
    }),
    aicoder: AICoderConfigSchema,
    git: z.object({
        default_path: z.string(),
        commands: GitCommandsSchema,
    }),
    file_search: z.object({
        commands: FileSearchCommandsSchema,
    }),
    state: z.object({
        load_state_file: z.boolean(),
    }),
    neovim: z.object({
        enabled: z.boolean(),
        app_name: z.string(),
        base_command: z.string(),
        auto_install: z.boolean(),
        format_on_save: z.boolean(),
        extra_mason_packages: z.array(z.string()).default([]),
        custom_lua_files: z.array(z.string()).default([]),
        custom_keymaps_lua: z.string().default(''),
        lsp_settings: z.record(z.string(), PluginValueSchema).default({}),
        languages: z.array(NeovimLanguageSchema).default([]),
    }),
    plugins: z.record(z.string(), PluginValueSchema),
    output: OutputConfigSchema,
    packages: z.array(z.string()).default([]),
    workspace: z.object({
        default_path: z.string().optional(),
        base_path: z.string(),
    }),
});

export type Config = z.infer<typeof ConfigSchema>;

export class ConfigManager {
    static defaults(envBindings: NodeJS.Dict<string> = process.env): Config {
        return this.expandPlaceholders(ConfigSchema.parse(structuredClone(BUNDLED_DEFAULT_CONFIG)), envBindings);
    }

    static async load(configPath: string): Promise<Config> {
        const envBindings = await this.loadEnvBindings(configPath);
        
        const globalConfigPath = path.join(os.homedir(), '.vimai', DEFAULT_CONFIG_FILE_NAME);
        const globalConfig = await this.loadConfigOverrides(globalConfigPath);
        const workspaceConfig = await this.loadConfigOverrides(configPath);
        
        let mergedConfig = this.mergeConfigObjects(structuredClone(BUNDLED_DEFAULT_CONFIG), globalConfig);
        mergedConfig = this.mergeConfigObjects(mergedConfig, workspaceConfig);
        
        const config = ConfigSchema.parse(mergedConfig);
        return this.expandPlaceholders(config, envBindings);
    }

    private static async loadConfigOverrides(configPath: string): Promise<ConfigTomlObject> {
        if (!await fs.pathExists(configPath)) {
            return {};
        }

        const content = await fs.readFile(configPath, 'utf-8');
        return parseTomlObject(content, configPath);
    }

    private static async loadEnvBindings(configPath: string): Promise<NodeJS.Dict<string>> {
        const configDir = path.dirname(configPath);
        const envDevPath = path.join(configDir, DEFAULT_ENV_FILE_NAME);
        const dotEnvPath = path.join(configDir, '.env');

        let fileBindings: NodeJS.Dict<string> = {};

        if (await fs.pathExists(envDevPath)) {
            const content = await fs.readFile(envDevPath, 'utf-8');
            if (content.trim().length > 0) {
                fileBindings = { ...fileBindings, ...parseEnv(content) };
            }
        }

        if (await fs.pathExists(dotEnvPath)) {
            const content = await fs.readFile(dotEnvPath, 'utf-8');
            if (content.trim().length > 0) {
                fileBindings = { ...fileBindings, ...parseEnv(content) };
            }
        }

        return { ...fileBindings, ...process.env };
    }

    private static expandEnvPlaceholders(value: string, envBindings: NodeJS.Dict<string>): string {
        return value.replace(ENV_PLACEHOLDER_REGEX, (match, envName: string, fallback?: string) => {
            const envValue = envBindings[envName];
            return envValue ?? fallback ?? match;
        });
    }

    private static mergeConfigObjects(base: ConfigTomlObject, override: ConfigTomlObject): ConfigTomlObject {
        for (const [key, value] of Object.entries(override)) {
            const baseValue = base[key];
            base[key] = isConfigTomlObject(baseValue) && isConfigTomlObject(value)
                ? this.mergeConfigObjects(baseValue, value)
                : value;
        }

        return base;
    }

    static expandPlaceholders(config: Config, envBindings: NodeJS.Dict<string> = process.env): Config {
        const base = config.shortcuts.base_shortcut;
        const expand = (bindings: string[]) => (Array.isArray(bindings) ? bindings : []).map(b => b.replace(/\$\{base_shortcut\}/g, base));
        const expandEnv = (value: string) => this.expandEnvPlaceholders(value, envBindings);

        const expandedShortcuts: Config['shortcuts'] = {
            ...config.shortcuts,
            split_vertical: expand(config.shortcuts.split_vertical),
            split_horizontal: expand(config.shortcuts.split_horizontal),
            new_tab: expand(config.shortcuts.new_tab),
            focus_next: expand(config.shortcuts.focus_next),
            focus_previous: expand(config.shortcuts.focus_previous),
            close_pane: expand(config.shortcuts.close_pane),
            reset_layout: expand(config.shortcuts.reset_layout),
            resize_width_increase: expand(config.shortcuts.resize_width_increase),
            resize_width_decrease: expand(config.shortcuts.resize_width_decrease),
            resize_height_increase: expand(config.shortcuts.resize_height_increase),
            resize_height_decrease: expand(config.shortcuts.resize_height_decrease),
            quit: expand(config.shortcuts.quit),
            help: expand(config.shortcuts.help),
            save_workspace: expand(config.shortcuts.save_workspace),
            command_palette: expand(config.shortcuts.command_palette),
            nav_up: expand(config.shortcuts.nav_up),
            nav_down: expand(config.shortcuts.nav_down),
            nav_page_up: expand(config.shortcuts.nav_page_up),
            nav_page_down: expand(config.shortcuts.nav_page_down),
            nav_open: expand(config.shortcuts.nav_open),
            nav_open_alt: expand(config.shortcuts.nav_open_alt),
            nav_left: expand(config.shortcuts.nav_left),
            nav_right: expand(config.shortcuts.nav_right),
            file_search_popup: expand(config.shortcuts.file_search_popup),
            search: expand(config.shortcuts.search),
            log_clear: expand(config.shortcuts.log_clear),
            log_top: expand(config.shortcuts.log_top),
            log_bottom: expand(config.shortcuts.log_bottom),
            output_open: expand(config.shortcuts.output_open),
        };

        const expandedExplorerShortcuts: Config['explorer']['shortcuts'] = {
            tree_up: expand(config.explorer.shortcuts.tree_up),
            tree_down: expand(config.explorer.shortcuts.tree_down),
            tree_open: expand(config.explorer.shortcuts.tree_open),
            tree_select: expand(config.explorer.shortcuts.tree_select),
            tree_toggle: expand(config.explorer.shortcuts.tree_toggle),
            tree_parent: expand(config.explorer.shortcuts.tree_parent),
            tree_cancel: expand(config.explorer.shortcuts.tree_cancel),
            tree_open_prefix: expand(config.explorer.shortcuts.tree_open_prefix),
            tree_open_file: expand(config.explorer.shortcuts.tree_open_file),
            tree_open_dir: expand(config.explorer.shortcuts.tree_open_dir),
            tree_open_workspace: expand(config.explorer.shortcuts.tree_open_workspace),
            tree_remove_external: expand(config.explorer.shortcuts.tree_remove_external),
            tree_create_dir_prefix: expand(config.explorer.shortcuts.tree_create_dir_prefix),
            tree_create_dir: expand(config.explorer.shortcuts.tree_create_dir),
            tree_create_file: expand(config.explorer.shortcuts.tree_create_file),
            tree_delete_prefix: expand(config.explorer.shortcuts.tree_delete_prefix),
            tree_delete_file: expand(config.explorer.shortcuts.tree_delete_file),
            tree_delete_dir: expand(config.explorer.shortcuts.tree_delete_dir),
            tree_restore_prefix: expand(config.explorer.shortcuts.tree_restore_prefix),
            tree_restore_file: expand(config.explorer.shortcuts.tree_restore_file),
            tree_restore_dir: expand(config.explorer.shortcuts.tree_restore_dir),
        };

        return {
            ...config,
            shortcuts: expandedShortcuts,
            explorer: {
                ...config.explorer,
                shortcuts: expandedExplorerShortcuts,
            },
            aicoder: {
                ...config.aicoder,
                endpoint: expandEnv(config.aicoder.endpoint),
                navigate_up_shortcut: expand(config.aicoder.navigate_up_shortcut),
                navigate_down_shortcut: expand(config.aicoder.navigate_down_shortcut),
                navigate_left_shortcut: expand(config.aicoder.navigate_left_shortcut),
                navigate_right_shortcut: expand(config.aicoder.navigate_right_shortcut),
                send_shortcut: expand(config.aicoder.send_shortcut),
                clear_shortcut: expand(config.aicoder.clear_shortcut),
                menu_shortcut: expand(config.aicoder.menu_shortcut),
                attach_shortcut: expand(config.aicoder.attach_shortcut),
                refresh_shortcut: expand(config.aicoder.refresh_shortcut),
            }
        };
    }
}
