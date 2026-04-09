import * as fs from 'fs-extra';
import * as path from 'path';
import * as toml from 'toml';
import { z } from 'zod';

export const ShortcutBindingsSchema = z.union([
    z.string().transform(s => [s]),
    z.array(z.string())
]);

export type ShortcutBindings = z.infer<typeof ShortcutBindingsSchema>;

export const ConfigSchema = z.object({
    commands: z.object({
        pane1_left: z.string().default('explorer'),
        pane2_right_top: z.string().default('nvim -p'),
        pane3_right_bottom: z.string().default(''),
        sidebar_default: z.string().default('explorer'),
        output_default: z.string().default('explorer'),
    }).default({}),
    shortcuts: z.object({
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
    }).default({}),
    aicoder: z.object({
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
    }).default({}),
    git: z.object({
        default_path: z.string().default('/'),
    }).default({}),
    neovim: z.object({
        enabled: z.boolean().default(true),
        app_name: z.string().default('vimai'),
        base_command: z.string().default('nvim -p'),
        auto_install: z.boolean().default(true),
    }).default({}),
    plugins: z.record(z.string()).default({}),
});

export type Config = z.infer<typeof ConfigSchema>;

export class ConfigManager {
    static async load(configPath: string): Promise<Config> {
        if (!await fs.pathExists(configPath)) {
            return ConfigSchema.parse({});
        }

        const content = await fs.readFile(configPath, 'utf-8');
        const raw = toml.parse(content);
        const config = ConfigSchema.parse(raw);

        // Expand placeholders like ${base_shortcut}
        return this.expandPlaceholders(config);
    }

    private static expandPlaceholders(config: Config): Config {
        const base = config.shortcuts.base_shortcut;
        const expand = (bindings: string[]) => bindings.map(b => b.replace(/\$\{base_shortcut\}/g, base));

        const expandedShortcuts: any = { ...config.shortcuts };
        for (const key in expandedShortcuts) {
            if (Array.isArray(expandedShortcuts[key])) {
                expandedShortcuts[key] = expand(expandedShortcuts[key]);
            }
        }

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
