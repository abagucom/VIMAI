
import { z } from 'zod';
import parseToml from 'toml';

export type PluginValue = string | number | boolean | PluginValue[] | { [key: string]: PluginValue };

export const DEFAULT_CONFIG_FILE_NAME = 'vimai.toml';
export const DEFAULT_ENV_FILE_NAME = 'env.dev';
export const ENV_PLACEHOLDER_REGEX = /\$\{env:([A-Za-z0-9_]+)(?::-([^}]+))?\}/gi;
export const MANAGED_NEOVIM_COMMAND_PLACEHOLDER = '${MANAGED_NEOVIM_COMMAND}';
export const MANAGED_VIM_COMMAND_PLACEHOLDER = '${MANAGED_VIM_COMMAND}';

export type ConfigTomlObject = Record<string, any>;

export function isConfigTomlObject(val: unknown): val is ConfigTomlObject {
	return typeof val === 'object' && val !== null && !Array.isArray(val);
}

export function parseTomlObject(content: string, filePath: string): ConfigTomlObject {
	try {
		return parseToml.parse(content);
	} catch (e: any) {
		throw new Error(`Failed to parse TOML at ${filePath}: ${e?.message || e}`);
	}
}

export function parseEnv(content: string): NodeJS.Dict<string> {
	const result: NodeJS.Dict<string> = {};
	for (const line of content.split('\n')) {
		const trimmed = line.trim();
		if (!trimmed || trimmed.startsWith('#')) continue;
		const eqIndex = trimmed.indexOf('=');
		if (eqIndex > 0) {
			const key = trimmed.slice(0, eqIndex).trim();
			let val = trimmed.slice(eqIndex + 1).trim();
			if ((val.startsWith('"') && val.endsWith('"')) || (val.startsWith("'") && val.endsWith("'"))) {
				val = val.slice(1, -1);
			}
			result[key] = val;
		}
	}
	return result;
}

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
	pane1_left: z.string().default('explorer'),
	pane2_right_top: z.string().default('${managed_neovim_command}'),
	pane3_right_bottom: z.string().default(''),
	sidebar_default: z.string().default(''),
	output_default: z.string().default(''),
});

export const ExplorerAiCommitSchema = z.object({
	model: z.string().default(''),
	use_thinking_model: z.boolean().default(false),
	timeout_secs: z.number().default(30),
});

export const ExplorerCommandsSchema = z.object({
	walk: CommandPipelineSchema.default([]),
	create_dir: CommandPipelineSchema.default([]),
	create_file: CommandPipelineSchema.default([]),
	realpath: CommandPipelineSchema.default([]),
	item_type: CommandPipelineSchema.default([]),
});

export const ExplorerShortcutsSchema = z.object({
	tree_up: ShortcutBindingsSchema.default([]),
	tree_down: ShortcutBindingsSchema.default([]),
	tree_open: ShortcutBindingsSchema.default([]),
	tree_select: ShortcutBindingsSchema.default([]),
	tree_toggle: ShortcutBindingsSchema.default([]),
	tree_parent: ShortcutBindingsSchema.default([]),
	tree_cancel: ShortcutBindingsSchema.default([]),
	tree_open_prefix: ShortcutBindingsSchema.default([]),
	tree_open_file: ShortcutBindingsSchema.default([]),
	tree_open_dir: ShortcutBindingsSchema.default([]),
	tree_open_workspace: ShortcutBindingsSchema.default([]),
	tree_remove_external: ShortcutBindingsSchema.default(['x']),
	tree_create_dir_prefix: ShortcutBindingsSchema.default([]),
	tree_create_dir: ShortcutBindingsSchema.default([]),
	tree_create_file: ShortcutBindingsSchema.default([]),
	tree_delete_prefix: ShortcutBindingsSchema.default([]),
	tree_delete_file: ShortcutBindingsSchema.default([]),
	tree_delete_dir: ShortcutBindingsSchema.default([]),
	tree_restore_prefix: ShortcutBindingsSchema.default([]),
	tree_restore_file: ShortcutBindingsSchema.default([]),
	tree_restore_dir: ShortcutBindingsSchema.default([]),
});

export const ShortcutsSchema = z.object({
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
	save_workspace: ShortcutBindingsSchema.default(['${base_shortcut}+s']),
	command_palette: ShortcutBindingsSchema.default(['${base_shortcut}+p']),
	nav_up: ShortcutBindingsSchema.default(['k', 'up']),
	nav_down: ShortcutBindingsSchema.default(['j', 'down']),
	nav_page_up: ShortcutBindingsSchema.default(['pageup']),
	nav_page_down: ShortcutBindingsSchema.default(['pagedown']),
	nav_open: ShortcutBindingsSchema.default(['enter']),
	nav_open_alt: ShortcutBindingsSchema.default([]),
	nav_left: ShortcutBindingsSchema.default(['h', 'left']),
	nav_right: ShortcutBindingsSchema.default(['l', 'right']),
	file_search_popup: ShortcutBindingsSchema.default(['${base_shortcut}+p']),
	search: ShortcutBindingsSchema.default(['ctrl+f']),
	log_clear: ShortcutBindingsSchema.default([]),
	log_top: ShortcutBindingsSchema.default([]),
	log_bottom: ShortcutBindingsSchema.default([]),
	output_open: ShortcutBindingsSchema.default([]),
});

export const AICoderConfigSchema = z.object({
	endpoint: z.string().default(''),
	model: z.string().default(''),
	use_thinking_model: z.boolean().default(false),
	token_count: z.string().default('0'),
	no_of_parallel_requests: z.number().default(1),
	navigate_up_shortcut: ShortcutBindingsSchema.default([]),
	navigate_down_shortcut: ShortcutBindingsSchema.default([]),
	navigate_left_shortcut: ShortcutBindingsSchema.default([]),
	navigate_right_shortcut: ShortcutBindingsSchema.default([]),
	send_shortcut: ShortcutBindingsSchema.default([]),
	clear_shortcut: ShortcutBindingsSchema.default([]),
	menu_shortcut: ShortcutBindingsSchema.default([]),
	attach_shortcut: ShortcutBindingsSchema.default([]),
	refresh_shortcut: ShortcutBindingsSchema.default([]),
	summary_trigger_percent: z.number().default(80),
	output_buffer_percent: z.number().default(20),
	summary_percent: z.number().default(50),
	default_show_mode: z.string().default('diff'),
});

export const SearchFlagsSchema = z.object({
	case_insensitive: z.string().default(''),
	whole_word: z.string().default(''),
});

export const SearchCommandsSchema = z.object({
	search: CommandPipelineSchema.default([]),
	replace: CommandPipelineSchema.default([]),
	replace_all: CommandPipelineSchema.default([]),
});

export const GitCommandsSchema = z.object({
	status: CommandPipelineSchema.default([]),
	branches: CommandPipelineSchema.default([]),
	add: CommandPipelineSchema.default([]),
	reset: CommandPipelineSchema.default([]),
	commit: CommandPipelineSchema.default([]),
	commit_all_modified: CommandPipelineSchema.default([]),
	commit_all: CommandPipelineSchema.default([]),
	checkout: CommandPipelineSchema.default([]),
	diff: CommandPipelineSchema.default([]),
	diff_staged: CommandPipelineSchema.default([]),
	fetch: CommandPipelineSchema.default([]),
	pull: CommandPipelineSchema.default([]),
	push: CommandPipelineSchema.default([]),
	branch_create: CommandPipelineSchema.default([]),
	stage_all: CommandPipelineSchema.default([]),
	unstage_all: CommandPipelineSchema.default([]),
});

export const FileSearchCommandsSchema = z.object({
	list: CommandPipelineSchema.default([]),
});

export const OutputConfigSchema = z.object({
	logs_pane_line_count: z.number().int().positive().default(1000),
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
export const VimLanguageSchema = NeovimLanguageSchema;

export const ConfigSchema = z.object({
	commands: CommandsSchema.default(() => ({} as any)),
	shortcuts: ShortcutsSchema.default(() => ({} as any)),
	explorer: z.object({
		show_second_explorer_toggle: z.boolean().default(false),
		swap_file_action: z.enum(["delete", "edit_anyway", "recover", "read_only"]).default("delete"),
		ai_commit: ExplorerAiCommitSchema.default(() => ({} as any)),
		commands: ExplorerCommandsSchema.default(() => ({} as any)),
		shortcuts: ExplorerShortcutsSchema.default(() => ({} as any)),
	}).default(() => ({} as any)),
	search: z.object({
		flags: SearchFlagsSchema.default(() => ({} as any)),
		commands: SearchCommandsSchema.default(() => ({} as any)),
	}).default(() => ({} as any)),
	aicoder: AICoderConfigSchema.default(() => ({} as any)),
	git: z.object({
		default_path: z.string().default(''),
		commands: GitCommandsSchema.default(() => ({} as any)),
	}).default(() => ({} as any)),
	file_search: z.object({
		commands: FileSearchCommandsSchema.default(() => ({} as any)),
	}).default(() => ({} as any)),
	state: z.object({
		load_state_file: z.boolean().default(false),
	}).default(() => ({} as any)),
	neovim: z.object({
		enabled: z.boolean().default(false),
		app_name: z.string().default('nvim'),
		base_command: z.string().default('nvim'),
		auto_install: z.boolean().default(false),
		format_on_save: z.boolean().default(false),
		extra_mason_packages: z.array(z.string()).default([]),
		custom_lua_files: z.array(z.string()).default([]),
		custom_keymaps_lua: z.string().default(""),
		lsp_settings: z.record(z.string(), PluginValueSchema).default(() => ({} as any)),
		languages: z.array(NeovimLanguageSchema).default([]),
	}).default(() => ({} as any)),
	vim: z.object({
		enabled: z.boolean().default(false),
		app_name: z.string().default('vim'),
		base_command: z.string().default('vim'),
		auto_install: z.boolean().default(false),
		format_on_save: z.boolean().default(false),
		extra_mason_packages: z.array(z.string()).default([]),
		custom_lua_files: z.array(z.string()).default([]),
		custom_keymaps_lua: z.string().default(""),
		lsp_settings: z.record(z.string(), PluginValueSchema).default(() => ({} as any)),
		languages: z.array(VimLanguageSchema).default([]),
	}).default(() => ({} as any)),
	plugins: z.record(z.string(), PluginValueSchema).default(() => ({} as any)),
	output: OutputConfigSchema.default(() => ({} as any)),
	packages: z.array(z.string()).default([]),
	workspace: z.object({
		default_path: z.string().optional(),
		base_path: z.string().default('.'),
	}).default(() => ({} as any)),
});

export type Config = z.infer<typeof ConfigSchema>;

export const BUNDLED_DEFAULT_CONFIG: ConfigTomlObject = ConfigSchema.parse({});
