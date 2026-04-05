use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

pub const MANAGED_NEOVIM_COMMAND_PLACEHOLDER: &str = "${managed_neovim_command}";

const DEFAULT_APP_NAME: &str = "vimai";
const DEFAULT_BASE_COMMAND: &str = "nvim -p";
const WORKSPACE_RUNTIME_ROOT_DIR: &str = ".vimai";
const WORKSPACE_NEOVIM_DIRECTORY: &str = "nvim";
const XDG_CONFIG_DIRECTORY: &str = "config";
const XDG_DATA_DIRECTORY: &str = "data";
const XDG_STATE_DIRECTORY: &str = "state";
const XDG_CACHE_DIRECTORY: &str = "cache";
const DEFAULT_INIT_FILE_NAME: &str = "init.lua";
const DEFAULT_RUNTIME_FILE_NAME: &str = "vimai.runtime.json";
const LUA_DIRECTORY: &str = "lua";
const LUA_NAMESPACE: &str = "vimai";
const LUA_CORE_FILE_NAME: &str = "core.lua";
const JAVASCRIPT_LANGUAGE_ID: &str = "javascript";
const TYPESCRIPT_LANGUAGE_ID: &str = "typescript";
const JAVASCRIPT_PRESET: &str = "javascript";
const TYPESCRIPT_PRESET: &str = "typescript";
const JS_DEBUG_ADAPTER: &str = "js-debug-adapter";
const ESLINT_SERVER: &str = "eslint";
const VTSLS_SERVER: &str = "vtsls";
const ESLINT_D_TOOL: &str = "eslint_d";
const PRETTIERD_TOOL: &str = "prettierd";
const JAVASCRIPT_TREE_SITTER: &str = "javascript";
const JSDOC_TREE_SITTER: &str = "jsdoc";
const TYPESCRIPT_TREE_SITTER: &str = "typescript";
const TSX_TREE_SITTER: &str = "tsx";
const JSON_TREE_SITTER: &str = "json";
const HTML_TREE_SITTER: &str = "html";
const CSS_TREE_SITTER: &str = "css";
const INIT_LUA_TEMPLATE: &str = include_str!("../runtime/nvim/init.lua");
const CORE_LUA_TEMPLATE: &str = include_str!("../runtime/nvim/lua/vimai/core.lua");

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct NeovimConfig {
    pub enabled: bool,
    pub app_name: String,
    pub base_command: String,
    pub auto_install: bool,
    pub format_on_save: bool,
    pub extra_mason_packages: Vec<String>,
    pub custom_lua_files: Vec<String>,
    pub lsp_settings: BTreeMap<String, Value>,
    pub languages: Vec<NeovimLanguageConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct NeovimLanguageConfig {
    pub id: String,
    pub preset: String,
    pub treesitter: Vec<String>,
    pub lsp_servers: Vec<String>,
    pub formatters: Vec<String>,
    pub linters: Vec<String>,
    pub debuggers: Vec<String>,
    pub mason_packages: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
struct RuntimeConfig {
    auto_install: bool,
    format_on_save: bool,
    lsp_servers: Vec<String>,
    mason_packages: Vec<String>,
    none_ls_formatters: Vec<String>,
    none_ls_linters: Vec<String>,
    treesitter_parsers: Vec<String>,
    debuggers: Vec<String>,
    custom_lua_files: Vec<String>,
    lsp_settings: BTreeMap<String, Value>,
}

struct WorkspaceRuntimeDirs {
    config_home: PathBuf,
    data_home: PathBuf,
    state_home: PathBuf,
    cache_home: PathBuf,
}

impl Default for NeovimConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            app_name: DEFAULT_APP_NAME.to_string(),
            base_command: DEFAULT_BASE_COMMAND.to_string(),
            auto_install: true,
            format_on_save: true,
            extra_mason_packages: Vec::new(),
            custom_lua_files: Vec::new(),
            lsp_settings: BTreeMap::new(),
            languages: vec![javascript_language_preset(), typescript_language_preset()],
        }
    }
}

impl Default for NeovimLanguageConfig {
    fn default() -> Self {
        Self {
            id: String::new(),
            preset: String::new(),
            treesitter: Vec::new(),
            lsp_servers: Vec::new(),
            formatters: Vec::new(),
            linters: Vec::new(),
            debuggers: Vec::new(),
            mason_packages: Vec::new(),
        }
    }
}

impl NeovimConfig {
    pub fn build_launch_command(&self) -> String {
        let base_command = self.base_command.trim();
        if !self.enabled || self.app_name.trim().is_empty() {
            return if base_command.is_empty() {
                DEFAULT_BASE_COMMAND.to_string()
            } else {
                base_command.to_string()
            };
        }

        let base = if base_command.is_empty() {
            DEFAULT_BASE_COMMAND
        } else {
            base_command
        };

        format!("NVIM_APPNAME={} {}", shell_env_value(&self.app_name), base)
    }

    pub fn build_workspace_launch_command(&self, cwd: &Path) -> String {
        if !self.enabled || self.app_name.trim().is_empty() {
            return self.build_launch_command();
        }

        let runtime_dirs = workspace_runtime_dirs(cwd);
        format!(
            "XDG_CONFIG_HOME={} XDG_DATA_HOME={} XDG_STATE_HOME={} XDG_CACHE_HOME={} {}",
            shell_env_value(runtime_dirs.config_home.to_string_lossy().as_ref()),
            shell_env_value(runtime_dirs.data_home.to_string_lossy().as_ref()),
            shell_env_value(runtime_dirs.state_home.to_string_lossy().as_ref()),
            shell_env_value(runtime_dirs.cache_home.to_string_lossy().as_ref()),
            self.build_launch_command()
        )
    }

    pub fn rewrite_command_for_workspace(&self, cwd: &Path, command: &str) -> String {
        let trimmed = command.trim();
        if trimmed.is_empty() {
            return command.to_string();
        }

        let workspace_command = self.build_workspace_launch_command(cwd);
        if trimmed == workspace_command {
            return workspace_command;
        }

        let mut legacy_prefixes = Vec::new();
        legacy_prefixes.push(self.build_launch_command());

        let base_command = if self.base_command.trim().is_empty() {
            DEFAULT_BASE_COMMAND.to_string()
        } else {
            self.base_command.trim().to_string()
        };
        if !legacy_prefixes.iter().any(|value| value == &base_command) {
            legacy_prefixes.push(base_command);
        }
        if !legacy_prefixes
            .iter()
            .any(|value| value == DEFAULT_BASE_COMMAND)
        {
            legacy_prefixes.push(DEFAULT_BASE_COMMAND.to_string());
        }

        for legacy_prefix in legacy_prefixes {
            let legacy_prefix = legacy_prefix.trim();
            if trimmed == legacy_prefix {
                return workspace_command.clone();
            }

            let Some(rest) = trimmed.strip_prefix(&format!("{legacy_prefix} ")) else {
                continue;
            };
            return format!("{} {}", workspace_command, rest);
        }

        command.to_string()
    }
}

pub fn ensure_runtime(cwd: &Path, config: &NeovimConfig) -> Result<()> {
    if !config.enabled {
        return Ok(());
    }

    let runtime_dirs = workspace_runtime_dirs(cwd);
    for directory in [
        &runtime_dirs.config_home,
        &runtime_dirs.data_home,
        &runtime_dirs.state_home,
        &runtime_dirs.cache_home,
    ] {
        fs::create_dir_all(directory).with_context(|| {
            format!(
                "failed to create managed neovim runtime directory {}",
                directory.display()
            )
        })?;
    }

    let config_dir = managed_config_dir(cwd, &config.app_name)?;
    let lua_dir = config_dir.join(LUA_DIRECTORY).join(LUA_NAMESPACE);
    fs::create_dir_all(&lua_dir).with_context(|| {
        format!(
            "failed to create managed neovim runtime directory {}",
            lua_dir.display()
        )
    })?;

    write_if_changed(&config_dir.join(DEFAULT_INIT_FILE_NAME), INIT_LUA_TEMPLATE)?;
    write_if_changed(&lua_dir.join(LUA_CORE_FILE_NAME), CORE_LUA_TEMPLATE)?;

    let runtime_config = build_runtime_config(cwd, config);
    let runtime_json = serde_json::to_string_pretty(&runtime_config)
        .context("failed to serialize managed neovim runtime config")?;
    write_if_changed(&config_dir.join(DEFAULT_RUNTIME_FILE_NAME), &runtime_json)?;

    Ok(())
}

pub fn build_open_command(base_command: &str, path: &Path) -> String {
    let trimmed = base_command.trim();
    let command = if trimmed.is_empty() {
        DEFAULT_BASE_COMMAND
    } else {
        trimmed
    };

    format!(
        "{} {}",
        command,
        shell_quote(path.to_string_lossy().as_ref())
    )
}

fn build_runtime_config(cwd: &Path, config: &NeovimConfig) -> RuntimeConfig {
    let mut lsp_servers = BTreeSet::new();
    let mut mason_packages = BTreeSet::new();
    let mut none_ls_formatters = BTreeSet::new();
    let mut none_ls_linters = BTreeSet::new();
    let mut treesitter_parsers = BTreeSet::new();
    let mut debuggers = BTreeSet::new();

    for language in config.languages.iter().map(resolved_language_config) {
        insert_all(&mut lsp_servers, &language.lsp_servers);
        insert_all(&mut mason_packages, &language.mason_packages);
        insert_all(&mut none_ls_formatters, &language.formatters);
        insert_all(&mut none_ls_linters, &language.linters);
        insert_all(&mut treesitter_parsers, &language.treesitter);
        insert_all(&mut debuggers, &language.debuggers);
        insert_all(&mut mason_packages, &language.formatters);
        insert_all(&mut mason_packages, &language.linters);
        insert_all(&mut mason_packages, &language.debuggers);
    }

    insert_all(&mut mason_packages, &config.extra_mason_packages);

    RuntimeConfig {
        auto_install: config.auto_install,
        format_on_save: config.format_on_save,
        lsp_servers: lsp_servers.into_iter().collect(),
        mason_packages: mason_packages.into_iter().collect(),
        none_ls_formatters: none_ls_formatters.into_iter().collect(),
        none_ls_linters: none_ls_linters.into_iter().collect(),
        treesitter_parsers: treesitter_parsers.into_iter().collect(),
        debuggers: debuggers.into_iter().collect(),
        custom_lua_files: config
            .custom_lua_files
            .iter()
            .map(|path| resolve_custom_lua_path(cwd, path))
            .collect(),
        lsp_settings: config.lsp_settings.clone(),
    }
}

fn resolved_language_config(language: &NeovimLanguageConfig) -> NeovimLanguageConfig {
    let preset_name = if language.preset.trim().is_empty() {
        language.id.trim()
    } else {
        language.preset.trim()
    };

    let mut resolved = language_preset(preset_name).unwrap_or_default();
    if !language.id.trim().is_empty() {
        resolved.id = language.id.trim().to_string();
    }
    if !language.preset.trim().is_empty() {
        resolved.preset = language.preset.trim().to_string();
    }

    extend_unique(&mut resolved.treesitter, &language.treesitter);
    extend_unique(&mut resolved.lsp_servers, &language.lsp_servers);
    extend_unique(&mut resolved.formatters, &language.formatters);
    extend_unique(&mut resolved.linters, &language.linters);
    extend_unique(&mut resolved.debuggers, &language.debuggers);
    extend_unique(&mut resolved.mason_packages, &language.mason_packages);

    resolved
}

fn language_preset(name: &str) -> Option<NeovimLanguageConfig> {
    match name {
        JAVASCRIPT_PRESET => Some(javascript_language_preset()),
        TYPESCRIPT_PRESET => Some(typescript_language_preset()),
        _ => None,
    }
}

fn javascript_language_preset() -> NeovimLanguageConfig {
    NeovimLanguageConfig {
        id: JAVASCRIPT_LANGUAGE_ID.to_string(),
        preset: JAVASCRIPT_PRESET.to_string(),
        treesitter: vec![
            JAVASCRIPT_TREE_SITTER.to_string(),
            JSDOC_TREE_SITTER.to_string(),
            JSON_TREE_SITTER.to_string(),
            HTML_TREE_SITTER.to_string(),
            CSS_TREE_SITTER.to_string(),
        ],
        lsp_servers: vec![VTSLS_SERVER.to_string(), ESLINT_SERVER.to_string()],
        formatters: vec![PRETTIERD_TOOL.to_string()],
        linters: vec![ESLINT_D_TOOL.to_string()],
        debuggers: vec![JS_DEBUG_ADAPTER.to_string()],
        mason_packages: Vec::new(),
    }
}

fn typescript_language_preset() -> NeovimLanguageConfig {
    NeovimLanguageConfig {
        id: TYPESCRIPT_LANGUAGE_ID.to_string(),
        preset: TYPESCRIPT_PRESET.to_string(),
        treesitter: vec![
            TYPESCRIPT_TREE_SITTER.to_string(),
            TSX_TREE_SITTER.to_string(),
            JSON_TREE_SITTER.to_string(),
            HTML_TREE_SITTER.to_string(),
            CSS_TREE_SITTER.to_string(),
        ],
        lsp_servers: vec![VTSLS_SERVER.to_string(), ESLINT_SERVER.to_string()],
        formatters: vec![PRETTIERD_TOOL.to_string()],
        linters: vec![ESLINT_D_TOOL.to_string()],
        debuggers: vec![JS_DEBUG_ADAPTER.to_string()],
        mason_packages: Vec::new(),
    }
}

fn workspace_runtime_dirs(cwd: &Path) -> WorkspaceRuntimeDirs {
    let root = cwd
        .join(WORKSPACE_RUNTIME_ROOT_DIR)
        .join(WORKSPACE_NEOVIM_DIRECTORY);
    WorkspaceRuntimeDirs {
        config_home: root.join(XDG_CONFIG_DIRECTORY),
        data_home: root.join(XDG_DATA_DIRECTORY),
        state_home: root.join(XDG_STATE_DIRECTORY),
        cache_home: root.join(XDG_CACHE_DIRECTORY),
    }
}

fn managed_config_dir(cwd: &Path, app_name: &str) -> Result<PathBuf> {
    if app_name.trim().is_empty() {
        anyhow::bail!("managed neovim app_name cannot be empty")
    }

    let config_dir = workspace_runtime_dirs(cwd)
        .config_home
        .join(app_name.trim());
    (!config_dir.as_os_str().is_empty())
        .then_some(config_dir)
        .context("failed to resolve managed neovim config directory")
}

fn write_if_changed(path: &Path, content: &str) -> Result<()> {
    if fs::read_to_string(path).ok().as_deref() == Some(content) {
        return Ok(());
    }

    fs::write(path, content).with_context(|| format!("failed to write {}", path.display()))
}

fn resolve_custom_lua_path(cwd: &Path, path: &str) -> String {
    let raw = PathBuf::from(path);
    let resolved = if raw.is_absolute() {
        raw
    } else {
        cwd.join(raw)
    };
    resolved.to_string_lossy().to_string()
}

fn insert_all(set: &mut BTreeSet<String>, values: &[String]) {
    for value in values {
        let trimmed = value.trim();
        if !trimmed.is_empty() {
            set.insert(trimmed.to_string());
        }
    }
}

fn extend_unique(target: &mut Vec<String>, values: &[String]) {
    for value in values {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            continue;
        }
        if !target.iter().any(|existing| existing == trimmed) {
            target.push(trimmed.to_string());
        }
    }
}

fn shell_env_value(value: &str) -> String {
    if value.chars().all(|character| {
        character.is_ascii_alphanumeric() || matches!(character, '_' | '-' | '.' | '/')
    }) {
        value.to_string()
    } else {
        shell_quote(value)
    }
}

fn shell_quote(value: &str) -> String {
    if value.is_empty() {
        return "''".to_string();
    }

    let escaped = value.replace('\'', "'\\''");
    format!("'{}'", escaped)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_launch_command_uses_managed_app_name() {
        let config = NeovimConfig::default();
        assert_eq!(config.build_launch_command(), "NVIM_APPNAME=vimai nvim -p");
    }

    #[test]
    fn build_workspace_launch_command_uses_workspace_local_xdg_dirs() {
        let config = NeovimConfig::default();

        assert_eq!(
            config.build_workspace_launch_command(Path::new("/workspace")),
            "XDG_CONFIG_HOME=/workspace/.vimai/nvim/config XDG_DATA_HOME=/workspace/.vimai/nvim/data XDG_STATE_HOME=/workspace/.vimai/nvim/state XDG_CACHE_HOME=/workspace/.vimai/nvim/cache NVIM_APPNAME=vimai nvim -p"
        );
    }

    #[test]
    fn rewrite_command_for_workspace_updates_legacy_launch_and_open_commands() {
        let config = NeovimConfig::default();

        assert_eq!(
            config.rewrite_command_for_workspace(Path::new("/workspace"), "NVIM_APPNAME=vimai nvim -p"),
            "XDG_CONFIG_HOME=/workspace/.vimai/nvim/config XDG_DATA_HOME=/workspace/.vimai/nvim/data XDG_STATE_HOME=/workspace/.vimai/nvim/state XDG_CACHE_HOME=/workspace/.vimai/nvim/cache NVIM_APPNAME=vimai nvim -p"
        );
        assert_eq!(
            config.rewrite_command_for_workspace(
                Path::new("/workspace"),
                "NVIM_APPNAME=vimai nvim -p 'file.ts'"
            ),
            "XDG_CONFIG_HOME=/workspace/.vimai/nvim/config XDG_DATA_HOME=/workspace/.vimai/nvim/data XDG_STATE_HOME=/workspace/.vimai/nvim/state XDG_CACHE_HOME=/workspace/.vimai/nvim/cache NVIM_APPNAME=vimai nvim -p 'file.ts'"
        );
    }

    #[test]
    fn build_open_command_quotes_paths() {
        let command = build_open_command(
            "NVIM_APPNAME=vimai nvim -p",
            Path::new("dir with space/it's.ts"),
        );

        assert_eq!(
            command,
            "NVIM_APPNAME=vimai nvim -p 'dir with space/it'\\''s.ts'"
        );
    }

    #[test]
    fn runtime_config_merges_presets_and_custom_packages() {
        let mut config = NeovimConfig::default();
        config.extra_mason_packages = vec!["stylua".to_string()];
        config.custom_lua_files = vec!["lua/custom.lua".to_string()];
        config.languages.push(NeovimLanguageConfig {
            id: "lua".to_string(),
            treesitter: vec!["lua".to_string()],
            lsp_servers: vec!["lua_ls".to_string()],
            formatters: vec!["stylua".to_string()],
            mason_packages: vec!["lua-language-server".to_string()],
            ..NeovimLanguageConfig::default()
        });

        let runtime = build_runtime_config(Path::new("/workspace"), &config);

        assert!(runtime.lsp_servers.contains(&"vtsls".to_string()));
        assert!(runtime.lsp_servers.contains(&"eslint".to_string()));
        assert!(runtime.lsp_servers.contains(&"lua_ls".to_string()));
        assert!(runtime
            .mason_packages
            .contains(&"js-debug-adapter".to_string()));
        assert!(runtime.mason_packages.contains(&"stylua".to_string()));
        assert!(runtime
            .mason_packages
            .contains(&"lua-language-server".to_string()));
        assert!(runtime
            .custom_lua_files
            .contains(&"/workspace/lua/custom.lua".to_string()));
    }

    #[test]
    fn core_lua_template_loads_none_ls_extras() {
        assert!(CORE_LUA_TEMPLATE.contains("nvimtools/none-ls-extras.nvim"));
        assert!(
            CORE_LUA_TEMPLATE.contains("pcall(require, \"none-ls.\" .. method .. \".\" .. name)")
        );
    }

    #[test]
    fn core_lua_template_repairs_incomplete_lazy_bootstrap() {
        assert!(CORE_LUA_TEMPLATE.contains("lazy_path .. \"/lua/lazy/init.lua\""));
        assert!(CORE_LUA_TEMPLATE
            .contains("{ \"git\", \"-C\", lazy_path, \"reset\", \"--hard\", \"HEAD\" }"));
        assert!(CORE_LUA_TEMPLATE.contains("vim.fn.delete(lazy_path, \"rf\")"));
    }

    #[test]
    fn core_lua_template_guards_eslint_sources_without_project_root() {
        assert!(CORE_LUA_TEMPLATE.contains("NULL_LS_PRETTIERD_SOURCE"));
        assert!(CORE_LUA_TEMPLATE.contains("null_ls_utils.cosmiconfig"));
        assert!(CORE_LUA_TEMPLATE.contains("runtime_condition = function(params)"));
        assert!(CORE_LUA_TEMPLATE.contains("dynamic_command = function(params, done)"));
        assert!(CORE_LUA_TEMPLATE.contains(
            "configure_none_ls_source(builtin, linter, null_ls_utils, resolve_source_root)"
        ));
    }

    #[test]
    fn core_lua_template_supports_old_and_new_mason_lspconfig_apis() {
        assert!(CORE_LUA_TEMPLATE.contains("type(mason_lspconfig.setup_handlers) == \"function\""));
        assert!(CORE_LUA_TEMPLATE.contains("automatic_enable = false"));
    }

    #[test]
    fn core_lua_template_supports_old_and_new_treesitter_apis() {
        assert!(CORE_LUA_TEMPLATE.contains("vim.lsp.config(server_name, server_config)"));
        assert!(CORE_LUA_TEMPLATE.contains("pcall(require, \"nvim-treesitter.configs\")"));
        assert!(CORE_LUA_TEMPLATE.contains("pcall(require, \"nvim-treesitter\")"));
        assert!(CORE_LUA_TEMPLATE.contains("branch = get_treesitter_branch()"));
        assert!(CORE_LUA_TEMPLATE.contains("debugger_cmd = { js_debug_adapter }"));
    }

    #[test]
    fn core_lua_template_silently_skips_missing_js_debug_adapter() {
        assert!(!CORE_LUA_TEMPLATE.contains("js-debug-adapter has not finished installing yet"));
    }
}
