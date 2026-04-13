import * as fs from 'fs-extra';
import * as path from 'path';
import * as toml from 'toml';
import { parseEnv } from 'node:util';
import { z } from 'zod';

export const ShortcutBindingsSchema = z.union([
    z.string().transform(s => [s]),
    z.array(z.string())
]);

export type ShortcutBindings = z.infer<typeof ShortcutBindingsSchema>;
export const MANAGED_NEOVIM_COMMAND_PLACEHOLDER = '${managed_neovim_command}';
const DEFAULT_ENV_FILE_NAME = 'env.dev';
const ENV_PLACEHOLDER_REGEX = /\$\{env:([A-Za-z_][A-Za-z0-9_]*)(?::-([^}]*))?\}/g;
const DEFAULT_AICODER_ENDPOINT = 'http://127.0.0.1:11434/api/generate';

const CommandPipelineSchema = z.array(z.string());

type PluginValue = string | number | boolean | PluginValue[] | { [key: string]: PluginValue };

const DEFAULT_COMMANDS = {
    pane1_left: 'explorer',
    pane2_right_top: MANAGED_NEOVIM_COMMAND_PLACEHOLDER,
    pane3_right_bottom: '',
    sidebar_default: 'explorer',
    output_default: 'explorer',
};

const DEFAULT_SHORTCUTS = {
    base_shortcut: 'alt+shift',
    split_vertical: ['${base_shortcut}+v'],
    split_horizontal: ['${base_shortcut}+space'],
    new_tab: ['${base_shortcut}+t'],
    focus_next: ['${base_shortcut}+n'],
    focus_previous: ['${base_shortcut}+P'],
    close_pane: ['${base_shortcut}+w'],
    reset_layout: ['${base_shortcut}+r'],
    resize_width_increase: ['${base_shortcut}+l'],
    resize_width_decrease: ['${base_shortcut}+h'],
    resize_height_increase: ['${base_shortcut}+k'],
    resize_height_decrease: ['${base_shortcut}+j'],
    quit: ['${base_shortcut}+q'],
    help: ['${base_shortcut}+m'],
    save_workspace: ['${base_shortcut}+s'],
    command_palette: ['${base_shortcut}+p'],
    nav_up: ['k', 'up'],
    nav_down: ['j', 'down'],
    nav_page_up: ['ctrl+b', 'pageup'],
    nav_page_down: ['ctrl+f', 'pagedown'],
    nav_open: ['enter', 'right'],
    nav_open_alt: ['l', 'right'],
    nav_left: ['h', 'left'],
    nav_right: ['l', 'right'],
    file_search_popup: ['${base_shortcut}+e'],
    search: ['${base_shortcut}+f'],
    log_clear: ['gg d G', 'd G', ': % d'],
    log_top: ['g g'],
    log_bottom: ['G'],
    output_open: ['enter'],
};

const DEFAULT_AICODER_CONFIG = {
    endpoint: DEFAULT_AICODER_ENDPOINT,
    model: 'model',
    use_thinking_model: true,
    token_count: '2048',
    no_of_parallel_requests: 1,
    navigate_up_shortcut: ['up'],
    navigate_down_shortcut: ['down'],
    navigate_left_shortcut: ['left'],
    navigate_right_shortcut: ['right'],
    send_shortcut: ['enter'],
    clear_shortcut: ['ctrl+l'],
    menu_shortcut: ['space', 'enter'],
    attach_shortcut: ['@'],
    refresh_shortcut: ['ctrl+r'],
    summary_trigger_percent: 0.8,
    output_buffer_percent: 0.5,
    summary_percent: 0.2,
    default_show_mode: 'parsed',
};

const DEFAULT_GIT_CONFIG = {
    default_path: '/',
};

const DEFAULT_NEOVIM_CONFIG = {
    enabled: true,
    app_name: 'vimai',
    base_command: 'nvim -p',
    auto_install: true,
    format_on_save: true,
    extra_mason_packages: [] as string[],
    custom_lua_files: [] as string[],
    lsp_settings: {} as Record<string, PluginValue>,
    languages: [
        { id: 'javascript', preset: 'javascript', treesitter: [], lsp_servers: [], formatters: [], linters: [], debuggers: [], mason_packages: [] },
        { id: 'typescript', preset: 'typescript', treesitter: [], lsp_servers: [], formatters: [], linters: [], debuggers: [], mason_packages: [] },
    ],
};

const DEFAULT_PLUGINS: Record<string, PluginValue> = {};

const DEFAULT_EXPLORER_AI_COMMIT = {
    model: 'qwen3.5:0.8b',
    use_thinking_model: false,
    timeout_secs: 300,
};

const DEFAULT_EXPLORER_COMMANDS = {
    walk: ['ls -a -tr -F', "grep -v '^\\.\\.\\?/$'"],
    create_dir: ['mkdir -p'],
    create_file: ['touch'],
    realpath: ['realpath'],
    item_type: ['test -d "$ITEM" && echo dir || echo file'],
};

const DEFAULT_EXPLORER_SHORTCUTS = {
    tree_up: ['k', 'up'],
    tree_down: ['j', 'down'],
    tree_open: ['l', 'right'],
    tree_select: ['enter'],
    tree_toggle: ['space'],
    tree_parent: ['h', 'esc', 'left', 'backspace'],
    tree_cancel: ['esc'],
    tree_create_dir_prefix: ['n'],
    tree_create_dir: ['d'],
    tree_create_file: ['f'],
};

const DEFAULT_SEARCH_FLAGS = {
    case_insensitive: '-i',
    whole_word: '-w',
};

const DEFAULT_SEARCH_COMMANDS = {
    search: ['grep $FLAGS -rnE "$QUERY" .', 'head -n 300'],
    replace: ['sed -i "s/$QUERY/$REPLACEMENT/g" "$FILE"'],
    replace_all: ['grep $FLAGS -lRE "$QUERY" . | xargs sed -i "s/$QUERY/$REPLACEMENT/g"'],
};

const DEFAULT_GIT_COMMANDS = {
    status: ['git status --branch --porcelain=1'],
    branches: ["git branch --format='%(refname:short)'"],
    add: ['git add -- "$FILE"'],
    reset: ['git reset HEAD -- "$FILE"'],
    commit: ['git commit -m "$MESSAGE"'],
    commit_all_modified: ['git commit -am "$MESSAGE"'],
    commit_all: ['git add --all', 'git commit -m "$MESSAGE"'],
    checkout: ['git checkout "$BRANCH"'],
    diff: ['git diff -- "$FILE"'],
    diff_staged: ['git diff --cached -- "$FILE"'],
    fetch: ['git fetch --all --prune'],
    pull: ['git pull --ff-only'],
    push: ['git push'],
    branch_create: ['git checkout -b "$BRANCH"'],
    stage_all: ['git add --all'],
    unstage_all: ['git reset HEAD'],
};

const DEFAULT_FILE_SEARCH_COMMANDS = {
    list: ['find . -maxdepth 6 -not -path "*/.*" -ipath "*$QUERY*"'],
};

const DEFAULT_STATE_CONFIG = {
    load_state_file: true,
};

const DEFAULT_WORKSPACE_CONFIG = {
    base_path: '/',
};

const DEFAULT_OUTPUT_CONFIG = {
    logs_pane_line_count: 100,
};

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
    pane1_left: z.string().default('explorer'),
    pane2_right_top: z.string().default('nvim -p'),
    pane3_right_bottom: z.string().default(''),
    sidebar_default: z.string().default('explorer'),
    output_default: z.string().default('explorer'),
}).default(DEFAULT_COMMANDS);

const ExplorerAiCommitSchema = z.object({
    model: z.string().default(DEFAULT_EXPLORER_AI_COMMIT.model),
    use_thinking_model: z.boolean().default(DEFAULT_EXPLORER_AI_COMMIT.use_thinking_model),
    timeout_secs: z.number().default(DEFAULT_EXPLORER_AI_COMMIT.timeout_secs),
}).default(DEFAULT_EXPLORER_AI_COMMIT);

const ExplorerCommandsSchema = z.object({
    walk: CommandPipelineSchema.default(DEFAULT_EXPLORER_COMMANDS.walk),
    create_dir: CommandPipelineSchema.default(DEFAULT_EXPLORER_COMMANDS.create_dir),
    create_file: CommandPipelineSchema.default(DEFAULT_EXPLORER_COMMANDS.create_file),
    realpath: CommandPipelineSchema.default(DEFAULT_EXPLORER_COMMANDS.realpath),
    item_type: CommandPipelineSchema.default(DEFAULT_EXPLORER_COMMANDS.item_type),
}).default(DEFAULT_EXPLORER_COMMANDS);

const ExplorerShortcutsSchema = z.object({
    tree_up: ShortcutBindingsSchema.default(DEFAULT_EXPLORER_SHORTCUTS.tree_up),
    tree_down: ShortcutBindingsSchema.default(DEFAULT_EXPLORER_SHORTCUTS.tree_down),
    tree_open: ShortcutBindingsSchema.default(DEFAULT_EXPLORER_SHORTCUTS.tree_open),
    tree_select: ShortcutBindingsSchema.default(DEFAULT_EXPLORER_SHORTCUTS.tree_select),
    tree_toggle: ShortcutBindingsSchema.default(DEFAULT_EXPLORER_SHORTCUTS.tree_toggle),
    tree_parent: ShortcutBindingsSchema.default(DEFAULT_EXPLORER_SHORTCUTS.tree_parent),
    tree_cancel: ShortcutBindingsSchema.default(DEFAULT_EXPLORER_SHORTCUTS.tree_cancel),
    tree_create_dir_prefix: ShortcutBindingsSchema.default(DEFAULT_EXPLORER_SHORTCUTS.tree_create_dir_prefix),
    tree_create_dir: ShortcutBindingsSchema.default(DEFAULT_EXPLORER_SHORTCUTS.tree_create_dir),
    tree_create_file: ShortcutBindingsSchema.default(DEFAULT_EXPLORER_SHORTCUTS.tree_create_file),
}).default(DEFAULT_EXPLORER_SHORTCUTS);

const ShortcutsSchema = z.object({
    base_shortcut: z.string().default('alt+shift'),
    split_vertical: ShortcutBindingsSchema.default(['${base_shortcut}+v']),
    split_horizontal: ShortcutBindingsSchema.default(['${base_shortcut}+space']),
    new_tab: ShortcutBindingsSchema.default(['${base_shortcut}+t']),
    focus_next: ShortcutBindingsSchema.default(['${base_shortcut}+n']),
    focus_previous: ShortcutBindingsSchema.default(['${base_shortcut}+P']),
    close_pane: ShortcutBindingsSchema.default(['${base_shortcut}+w']),
    reset_layout: ShortcutBindingsSchema.default(['${base_shortcut}+r']),
    resize_width_increase: ShortcutBindingsSchema.default(['${base_shortcut}+l']),
    resize_width_decrease: ShortcutBindingsSchema.default(['${base_shortcut}+h']),
    resize_height_increase: ShortcutBindingsSchema.default(['${base_shortcut}+k']),
    resize_height_decrease: ShortcutBindingsSchema.default(['${base_shortcut}+j']),
    quit: ShortcutBindingsSchema.default(['${base_shortcut}+q']),
    help: ShortcutBindingsSchema.default(['${base_shortcut}+m']),
    save_workspace: ShortcutBindingsSchema.default(['${base_shortcut}+s']),
    command_palette: ShortcutBindingsSchema.default(['${base_shortcut}+p']),
    nav_up: ShortcutBindingsSchema.default(['k', 'up']),
    nav_down: ShortcutBindingsSchema.default(['j', 'down']),
    nav_page_up: ShortcutBindingsSchema.default(['ctrl+b', 'pageup']),
    nav_page_down: ShortcutBindingsSchema.default(['ctrl+f', 'pagedown']),
    nav_open: ShortcutBindingsSchema.default(['enter', 'right']),
    nav_open_alt: ShortcutBindingsSchema.default(['l', 'right']),
    nav_left: ShortcutBindingsSchema.default(['h', 'left']),
    nav_right: ShortcutBindingsSchema.default(['l', 'right']),
    file_search_popup: ShortcutBindingsSchema.default(['${base_shortcut}+e']),
    search: ShortcutBindingsSchema.default(['${base_shortcut}+f']),
    log_clear: ShortcutBindingsSchema.default(['gg d G', 'd G', ': % d']),
    log_top: ShortcutBindingsSchema.default(['g g']),
    log_bottom: ShortcutBindingsSchema.default(['G']),
    output_open: ShortcutBindingsSchema.default(['enter']),
}).default(DEFAULT_SHORTCUTS);

const AICoderConfigSchema = z.object({
    endpoint: z.string().default(DEFAULT_AICODER_ENDPOINT),
    model: z.string().default('model'),
    use_thinking_model: z.boolean().default(true),
    token_count: z.string().default('2048'),
    no_of_parallel_requests: z.number().default(1),
    navigate_up_shortcut: ShortcutBindingsSchema.default(['up']),
    navigate_down_shortcut: ShortcutBindingsSchema.default(['down']),
    navigate_left_shortcut: ShortcutBindingsSchema.default(['left']),
    navigate_right_shortcut: ShortcutBindingsSchema.default(['right']),
    send_shortcut: ShortcutBindingsSchema.default(['enter']),
    clear_shortcut: ShortcutBindingsSchema.default(['ctrl+l']),
    menu_shortcut: ShortcutBindingsSchema.default(['space', 'enter']),
    attach_shortcut: ShortcutBindingsSchema.default(['@']),
    refresh_shortcut: ShortcutBindingsSchema.default(['ctrl+r']),
    summary_trigger_percent: z.number().default(0.8),
    output_buffer_percent: z.number().default(0.5),
    summary_percent: z.number().default(0.2),
    default_show_mode: z.string().default('parsed'),
}).default(DEFAULT_AICODER_CONFIG);

const SearchFlagsSchema = z.object({
    case_insensitive: z.string().default(DEFAULT_SEARCH_FLAGS.case_insensitive),
    whole_word: z.string().default(DEFAULT_SEARCH_FLAGS.whole_word),
}).default(DEFAULT_SEARCH_FLAGS);

const SearchCommandsSchema = z.object({
    search: CommandPipelineSchema.default(DEFAULT_SEARCH_COMMANDS.search),
    replace: CommandPipelineSchema.default(DEFAULT_SEARCH_COMMANDS.replace),
    replace_all: CommandPipelineSchema.default(DEFAULT_SEARCH_COMMANDS.replace_all),
}).default(DEFAULT_SEARCH_COMMANDS);

const GitCommandsSchema = z.object({
    status: CommandPipelineSchema.default(DEFAULT_GIT_COMMANDS.status),
    branches: CommandPipelineSchema.default(DEFAULT_GIT_COMMANDS.branches),
    add: CommandPipelineSchema.default(DEFAULT_GIT_COMMANDS.add),
    reset: CommandPipelineSchema.default(DEFAULT_GIT_COMMANDS.reset),
    commit: CommandPipelineSchema.default(DEFAULT_GIT_COMMANDS.commit),
    commit_all_modified: CommandPipelineSchema.default(DEFAULT_GIT_COMMANDS.commit_all_modified),
    commit_all: CommandPipelineSchema.default(DEFAULT_GIT_COMMANDS.commit_all),
    checkout: CommandPipelineSchema.default(DEFAULT_GIT_COMMANDS.checkout),
    diff: CommandPipelineSchema.default(DEFAULT_GIT_COMMANDS.diff),
    diff_staged: CommandPipelineSchema.default(DEFAULT_GIT_COMMANDS.diff_staged),
    fetch: CommandPipelineSchema.default(DEFAULT_GIT_COMMANDS.fetch),
    pull: CommandPipelineSchema.default(DEFAULT_GIT_COMMANDS.pull),
    push: CommandPipelineSchema.default(DEFAULT_GIT_COMMANDS.push),
    branch_create: CommandPipelineSchema.default(DEFAULT_GIT_COMMANDS.branch_create),
    stage_all: CommandPipelineSchema.default(DEFAULT_GIT_COMMANDS.stage_all),
    unstage_all: CommandPipelineSchema.default(DEFAULT_GIT_COMMANDS.unstage_all),
}).default(DEFAULT_GIT_COMMANDS);

const FileSearchCommandsSchema = z.object({
    list: CommandPipelineSchema.default(DEFAULT_FILE_SEARCH_COMMANDS.list),
}).default(DEFAULT_FILE_SEARCH_COMMANDS);

const OutputConfigSchema = z.object({
    logs_pane_line_count: z.number().int().positive().default(DEFAULT_OUTPUT_CONFIG.logs_pane_line_count),
}).default(DEFAULT_OUTPUT_CONFIG);

const NeovimLanguageSchema = z.object({
    id: z.string().default(''),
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
        show_second_explorer_toggle: z.boolean().default(true),
        ai_commit: ExplorerAiCommitSchema,
        commands: ExplorerCommandsSchema,
        shortcuts: ExplorerShortcutsSchema,
    }).default({
        show_second_explorer_toggle: true,
        ai_commit: DEFAULT_EXPLORER_AI_COMMIT,
        commands: DEFAULT_EXPLORER_COMMANDS,
        shortcuts: DEFAULT_EXPLORER_SHORTCUTS,
    }),
    search: z.object({
        flags: SearchFlagsSchema,
        commands: SearchCommandsSchema,
    }).default({
        flags: DEFAULT_SEARCH_FLAGS,
        commands: DEFAULT_SEARCH_COMMANDS,
    }),
    aicoder: AICoderConfigSchema,
    git: z.object({
        default_path: z.string().default('/'),
        commands: GitCommandsSchema,
    }).default({
        default_path: DEFAULT_GIT_CONFIG.default_path,
        commands: DEFAULT_GIT_COMMANDS,
    }),
    file_search: z.object({
        commands: FileSearchCommandsSchema,
    }).default({ commands: DEFAULT_FILE_SEARCH_COMMANDS }),
    state: z.object({
        load_state_file: z.boolean().default(DEFAULT_STATE_CONFIG.load_state_file),
    }).default(DEFAULT_STATE_CONFIG),
    neovim: z.object({
        enabled: z.boolean().default(true),
        app_name: z.string().default('vimai'),
        base_command: z.string().default('nvim -p'),
        auto_install: z.boolean().default(true),
        format_on_save: z.boolean().default(true),
        extra_mason_packages: z.array(z.string()).default([]),
        custom_lua_files: z.array(z.string()).default([]),
        lsp_settings: z.record(z.string(), PluginValueSchema).default({}),
        languages: z.array(NeovimLanguageSchema).default(DEFAULT_NEOVIM_CONFIG.languages),
    }).default(DEFAULT_NEOVIM_CONFIG),
    plugins: z.record(z.string(), PluginValueSchema).default(DEFAULT_PLUGINS),
    output: OutputConfigSchema,
    workspace: z.object({
        base_path: z.string().default(DEFAULT_WORKSPACE_CONFIG.base_path),
    }).default(DEFAULT_WORKSPACE_CONFIG),
});

export type Config = z.infer<typeof ConfigSchema>;

export class ConfigManager {
    static async load(configPath: string): Promise<Config> {
        const envBindings = await this.loadEnvBindings(configPath);
        if (!await fs.pathExists(configPath)) {
            return this.expandPlaceholders(ConfigSchema.parse({}), envBindings);
        }

        const content = await fs.readFile(configPath, 'utf-8');
        const raw = toml.parse(content);
        const config = ConfigSchema.parse(raw || {});
        return this.expandPlaceholders(config, envBindings);
    }

    private static async loadEnvBindings(configPath: string): Promise<NodeJS.Dict<string>> {
        const envFilePath = path.join(path.dirname(configPath), DEFAULT_ENV_FILE_NAME);
        if (!await fs.pathExists(envFilePath)) {
            return { ...process.env };
        }

        const content = await fs.readFile(envFilePath, 'utf-8');
        const fileBindings = content.trim().length > 0 ? parseEnv(content) : {};
        return { ...fileBindings, ...process.env };
    }

    private static expandEnvPlaceholders(value: string, envBindings: NodeJS.Dict<string>): string {
        return value.replace(ENV_PLACEHOLDER_REGEX, (match, envName: string, fallback?: string) => {
            const envValue = envBindings[envName];
            return envValue ?? fallback ?? match;
        });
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
            tree_create_dir_prefix: expand(config.explorer.shortcuts.tree_create_dir_prefix),
            tree_create_dir: expand(config.explorer.shortcuts.tree_create_dir),
            tree_create_file: expand(config.explorer.shortcuts.tree_create_file),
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
