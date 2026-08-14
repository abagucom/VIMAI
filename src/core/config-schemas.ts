import fs from "fs-extra";
import path from "path";
import * as toml from "toml";
import { fileURLToPath } from "node:url";
import { z } from "zod";

export const MANAGED_NEOVIM_COMMAND_PLACEHOLDER = "${managed_neovim_command}";
export const DEFAULT_CONFIG_FILE_NAME = "vimai.toml";
export const DEFAULT_ENV_FILE_NAME = "env.dev";
export const ENV_PLACEHOLDER_REGEX = /\$\{env:([A-Za-z_][A-Za-z0-9_]*)(?::-([^}]*))?\}/g;

const MODULE_DIR = path.dirname(fileURLToPath(import.meta.url));

function resolveBundledDefaultConfigPath(): string {
	const candidates = [
		path.resolve(MODULE_DIR, "..", "..", DEFAULT_CONFIG_FILE_NAME),
		path.resolve(MODULE_DIR, "..", "..", "..", DEFAULT_CONFIG_FILE_NAME),
	];
	const matchedPath = candidates.find((candidate) => fs.existsSync(candidate));
	if (!matchedPath) {
		throw new Error(`Unable to locate bundled config template ${DEFAULT_CONFIG_FILE_NAME}`);
	}
	return matchedPath;
}

export const BUNDLED_DEFAULT_CONFIG_PATH = resolveBundledDefaultConfigPath();

export type PluginValue = string | number | boolean | PluginValue[] | { [key: string]: PluginValue };
export type ConfigTomlValue = string | number | boolean | ConfigTomlValue[] | { [key: string]: ConfigTomlValue };
export type ConfigTomlObject = Record<string, ConfigTomlValue>;

export function isConfigTomlObject(value: unknown): value is ConfigTomlObject {
	return typeof value === "object" && value !== null && !Array.isArray(value);
}

export function parseTomlObject(content: string, sourcePath: string): ConfigTomlObject {
	const parsed = toml.parse(content);
	if (!isConfigTomlObject(parsed)) {
		throw new Error(`Invalid TOML root in ${sourcePath}`);
	}
	return parsed;
}

function loadBundledDefaultConfig(): ConfigTomlObject {
	const content = fs.readFileSync(BUNDLED_DEFAULT_CONFIG_PATH, "utf-8");
	return parseTomlObject(content, BUNDLED_DEFAULT_CONFIG_PATH);
}

export const BUNDLED_DEFAULT_CONFIG = loadBundledDefaultConfig();

export const ShortcutBindingsSchema = z.union([
	z.string().transform((s) => [s]),
	z.array(z.string()),
]);

export type ShortcutBindings = z.infer<typeof ShortcutBindingsSchema>;
export const CommandPipelineSchema = z.array(z.string());

export const PluginValueSchema: z.ZodType<PluginValue> = z.lazy(() =>
	z.union([
		z.string(),
		z.number(),
		z.boolean(),
		z.array(PluginValueSchema),
		z.record(z.string(), PluginValueSchema),
	]),
);

export const CommandsSchema = z.object({
	pane1_left: z.string(),
	pane2_right_top: z.string(),
	pane3_right_bottom: z.string(),
	sidebar_default: z.string(),
	output_default: z.string(),
});

export const ExplorerAiCommitSchema = z.object({
	model: z.string(),
	use_thinking_model: z.boolean(),
	timeout_secs: z.number(),
});

export const ExplorerCommandsSchema = z.object({
	walk: CommandPipelineSchema,
	create_dir: CommandPipelineSchema,
	create_file: CommandPipelineSchema,
	realpath: CommandPipelineSchema,
	item_type: CommandPipelineSchema,
});

export const ExplorerShortcutsSchema = z.object({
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

export const ShortcutsSchema = z.object({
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

export const AICoderConfigSchema = z.object({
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

export const SearchFlagsSchema = z.object({
	case_insensitive: z.string(),
	whole_word: z.string(),
});

export const SearchCommandsSchema = z.object({
	search: CommandPipelineSchema,
	replace: CommandPipelineSchema,
	replace_all: CommandPipelineSchema,
});

export const GitCommandsSchema = z.object({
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

export const FileSearchCommandsSchema = z.object({
	list: CommandPipelineSchema,
});

export const OutputConfigSchema = z.object({
	logs_pane_line_count: z.number().int().positive(),
});

export const NeovimLanguageSchema = z.object({
	id: z.string(),
	preset: z.string().default(""),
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
		swap_file_action: z.enum(["delete", "edit_anyway", "recover", "read_only"]).default("delete"),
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
		custom_keymaps_lua: z.string().default(""),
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
