import * as fs from 'fs-extra';
import * as path from 'path';
import * as toml from 'toml';
import { z } from 'zod';

export const ShortcutBindingsSchema = z.union([
    z.string().transform(s => [s]),
    z.array(z.string())
]);

export type ShortcutBindings = z.infer<typeof ShortcutBindingsSchema>;

type PluginValue = string | number | boolean | PluginValue[] | { [key: string]: PluginValue };

const DEFAULT_COMMANDS = {
    pane1_left: 'explorer',
    pane2_right_top: 'nvim -p',
    pane3_right_bottom: '',
    sidebar_default: 'explorer',
    output_default: 'explorer',
};

const DEFAULT_SHORTCUTS = {
    base_shortcut: 'alt+shift',
    split_vertical: ['${base_shortcut}+v'],
    split_horizontal: ['${base_shortcut}+s'],
    new_tab: ['${base_shortcut}+t'],
    focus_next: ['${base_shortcut}+n'],
    focus_previous: ['${base_shortcut}+p'],
    close_pane: ['${base_shortcut}+w'],
    reset_layout: ['${base_shortcut}+r'],
    resize_width_increase: ['${base_shortcut}+l'],
    resize_width_decrease: ['${base_shortcut}+h'],
    resize_height_increase: ['${base_shortcut}+k'],
    resize_height_decrease: ['${base_shortcut}+j'],
    quit: ['${base_shortcut}+q'],
    help: ['${base_shortcut}+m'],
    nav_up: ['k', 'up'],
    nav_down: ['j', 'down'],
    nav_page_up: ['ctrl+b', 'pageup'],
    nav_page_down: ['ctrl+f', 'pagedown'],
    nav_open: ['enter', 'right'],
    nav_open_alt: ['l', 'right'],
    nav_left: ['h', 'left'],
    nav_right: ['l', 'right'],
    file_search_popup: ['${base_shortcut}+e'],
    log_clear: ['gg d G', 'd G', ': % d'],
    log_top: ['g g'],
    log_bottom: ['G'],
    output_open: ['enter'],
};

const DEFAULT_AICODER_CONFIG = {
    endpoint: 'http://127.0.0.1:11434/api/generate',
    model: 'model',
    use_thinking_model: true,
    token_count: '2048',
    no_of_parallel_requests: 1,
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
};

const DEFAULT_PLUGINS: Record<string, PluginValue> = {};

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

const ShortcutsSchema = z.object({
    base_shortcut: z.string().default('alt+shift'),
    split_vertical: ShortcutBindingsSchema.default(['${base_shortcut}+v']),
    split_horizontal: ShortcutBindingsSchema.default(['${base_shortcut}+s']),
    new_tab: ShortcutBindingsSchema.default(['${base_shortcut}+t']),
    focus_next: ShortcutBindingsSchema.default(['${base_shortcut}+n']),
    focus_previous: ShortcutBindingsSchema.default(['${base_shortcut}+p']),
    close_pane: ShortcutBindingsSchema.default(['${base_shortcut}+w']),
    reset_layout: ShortcutBindingsSchema.default(['${base_shortcut}+r']),
    resize_width_increase: ShortcutBindingsSchema.default(['${base_shortcut}+l']),
    resize_width_decrease: ShortcutBindingsSchema.default(['${base_shortcut}+h']),
    resize_height_increase: ShortcutBindingsSchema.default(['${base_shortcut}+k']),
    resize_height_decrease: ShortcutBindingsSchema.default(['${base_shortcut}+j']),
    quit: ShortcutBindingsSchema.default(['${base_shortcut}+q']),
    help: ShortcutBindingsSchema.default(['${base_shortcut}+m']),
    nav_up: ShortcutBindingsSchema.default(['k', 'up']),
    nav_down: ShortcutBindingsSchema.default(['j', 'down']),
    nav_page_up: ShortcutBindingsSchema.default(['ctrl+b', 'pageup']),
    nav_page_down: ShortcutBindingsSchema.default(['ctrl+f', 'pagedown']),
    nav_open: ShortcutBindingsSchema.default(['enter', 'right']),
    nav_open_alt: ShortcutBindingsSchema.default(['l', 'right']),
    nav_left: ShortcutBindingsSchema.default(['h', 'left']),
    nav_right: ShortcutBindingsSchema.default(['l', 'right']),
    file_search_popup: ShortcutBindingsSchema.default(['${base_shortcut}+e']),
    log_clear: ShortcutBindingsSchema.default(['gg d G', 'd G', ': % d']),
    log_top: ShortcutBindingsSchema.default(['g g']),
    log_bottom: ShortcutBindingsSchema.default(['G']),
    output_open: ShortcutBindingsSchema.default(['enter']),
}).default(DEFAULT_SHORTCUTS);

const AICoderConfigSchema = z.object({
    endpoint: z.string().default('http://127.0.0.1:11434/api/generate'),
    model: z.string().default('model'),
    use_thinking_model: z.boolean().default(true),
    token_count: z.string().default('2048'),
    no_of_parallel_requests: z.number().default(1),
    attach_shortcut: ShortcutBindingsSchema.default(['@']),
    refresh_shortcut: ShortcutBindingsSchema.default(['ctrl+r']),
    summary_trigger_percent: z.number().default(0.8),
    output_buffer_percent: z.number().default(0.5),
    summary_percent: z.number().default(0.2),
    default_show_mode: z.string().default('parsed'),
}).default(DEFAULT_AICODER_CONFIG);

export const ConfigSchema = z.object({
    commands: CommandsSchema,
    shortcuts: ShortcutsSchema,
    aicoder: AICoderConfigSchema,
    git: z.object({
        default_path: z.string().default('/'),
    }).default(DEFAULT_GIT_CONFIG),
    neovim: z.object({
        enabled: z.boolean().default(true),
        app_name: z.string().default('vimai'),
        base_command: z.string().default('nvim -p'),
        auto_install: z.boolean().default(true),
    }).default(DEFAULT_NEOVIM_CONFIG),
    plugins: z.record(z.string(), PluginValueSchema).default(DEFAULT_PLUGINS),
});

export type Config = z.infer<typeof ConfigSchema>;

export class ConfigManager {
    static async load(configPath: string): Promise<Config> {
        if (!await fs.pathExists(configPath)) {
            return ConfigSchema.parse({});
        }

        const content = await fs.readFile(configPath, 'utf-8');
        const raw = toml.parse(content);
        const config = ConfigSchema.parse(raw || {});
        return this.expandPlaceholders(config);
    }

    static expandPlaceholders(config: Config): Config {
        const base = config.shortcuts.base_shortcut;
        const expand = (bindings: string[]) => (Array.isArray(bindings) ? bindings : []).map(b => b.replace(/\$\{base_shortcut\}/g, base));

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
            nav_up: expand(config.shortcuts.nav_up),
            nav_down: expand(config.shortcuts.nav_down),
            nav_page_up: expand(config.shortcuts.nav_page_up),
            nav_page_down: expand(config.shortcuts.nav_page_down),
            nav_open: expand(config.shortcuts.nav_open),
            nav_open_alt: expand(config.shortcuts.nav_open_alt),
            nav_left: expand(config.shortcuts.nav_left),
            nav_right: expand(config.shortcuts.nav_right),
            file_search_popup: expand(config.shortcuts.file_search_popup),
            log_clear: expand(config.shortcuts.log_clear),
            log_top: expand(config.shortcuts.log_top),
            log_bottom: expand(config.shortcuts.log_bottom),
            output_open: expand(config.shortcuts.output_open),
        };

        return {
            ...config,
            shortcuts: expandedShortcuts,
            aicoder: {
                ...config.aicoder,
                attach_shortcut: expand(config.aicoder.attach_shortcut),
                refresh_shortcut: expand(config.aicoder.refresh_shortcut),
            }
        };
    }
}
