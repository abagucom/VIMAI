import fs from "fs-extra";
import * as os from "node:os";
import * as path from "node:path";
import { parseEnv } from "node:util";
import {
	BUNDLED_DEFAULT_CONFIG,
	Config,
	ConfigSchema,
	ConfigTomlObject,
	DEFAULT_CONFIG_FILE_NAME,
	DEFAULT_ENV_FILE_NAME,
	ENV_PLACEHOLDER_REGEX,
	isConfigTomlObject,
	MANAGED_NEOVIM_COMMAND_PLACEHOLDER,
	parseTomlObject,
	ShortcutBindings,
	ShortcutBindingsSchema,
} from "./config-schemas.js";

export {
	BUNDLED_DEFAULT_CONFIG,
	Config,
	ConfigSchema,
	DEFAULT_CONFIG_FILE_NAME,
	DEFAULT_ENV_FILE_NAME,
	MANAGED_NEOVIM_COMMAND_PLACEHOLDER,
	ShortcutBindings,
	ShortcutBindingsSchema,
};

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
