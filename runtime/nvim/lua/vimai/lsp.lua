local M = {}

local NULL_LS_ESLINT_CONFIG_FIELD = "eslintConfig"
local NULL_LS_ESLINT_MODULE = "eslint"
local NULL_LS_ESLINT_SOURCE = "eslint"
local NULL_LS_ESLINT_D_SOURCE = "eslint_d"
local NULL_LS_PRETTIER_MODULE = "prettier"
local NULL_LS_PRETTIERD_SOURCE = "prettierd"
local NODE_BIN_DIRECTORY = ".bin"
local NODE_MODULES_DIRECTORY = "node_modules"

local function notify(message, level)
  vim.schedule(function()
    vim.notify(message, level or vim.log.levels.INFO)
  end)
end

local FORMAT_AUGROUP = "VimaiFormatOnSave"

function M.create_on_attach(runtime)
  local format_group = vim.api.nvim_create_augroup(FORMAT_AUGROUP, { clear = false })

  return function(client, bufnr)
    local opts = { buffer = bufnr, silent = true }
    vim.keymap.set("n", "gd", vim.lsp.buf.definition, opts)
    vim.keymap.set("n", "gD", vim.lsp.buf.declaration, opts)
    vim.keymap.set("n", "gr", vim.lsp.buf.references, opts)
    vim.keymap.set("n", "gi", vim.lsp.buf.implementation, opts)
    vim.keymap.set("n", "K", vim.lsp.buf.hover, opts)
    vim.keymap.set("n", "<leader>rn", vim.lsp.buf.rename, opts)
    vim.keymap.set("n", "<leader>ca", vim.lsp.buf.code_action, opts)
    vim.keymap.set("n", "<leader>f", function()
      vim.lsp.buf.format({ async = true })
    end, opts)

    if runtime.format_on_save and client.supports_method("textDocument/formatting") then
      vim.api.nvim_clear_autocmds({ group = format_group, buffer = bufnr })
      vim.api.nvim_create_autocmd("BufWritePre", {
        group = format_group,
        buffer = bufnr,
        callback = function()
          vim.lsp.buf.format({ bufnr = bufnr, async = false })
        end,
      })
    end
  end
end

function M.setup_cmp()
  local cmp = require("cmp")
  local luasnip = require("luasnip")
  require("luasnip.loaders.from_vscode").lazy_load()

  cmp.setup({
    snippet = { expand = function(args) luasnip.lsp_expand(args.body) end },
    mapping = cmp.mapping.preset.insert({
      ["<C-Space>"] = cmp.mapping.complete(),
      ["<CR>"] = cmp.mapping.confirm({ select = true }),
      ["<Tab>"] = cmp.mapping(function(fallback)
        if cmp.visible() then cmp.select_next_item()
        elseif luasnip.expand_or_locally_jumpable() then luasnip.expand_or_jump()
        else fallback() end
      end, { "i", "s" }),
      ["<S-Tab>"] = cmp.mapping(function(fallback)
        if cmp.visible() then cmp.select_prev_item()
        elseif luasnip.locally_jumpable(-1) then luasnip.jump(-1)
        else fallback() end
      end, { "i", "s" }),
    }),
    sources = cmp.config.sources({
      { name = "nvim_lsp" }, { name = "luasnip" }, { name = "path" },
      { name = "buffer" }, { name = "nvim_lsp_signature_help" },
    }),
  })
end

function M.setup_lsp(runtime, on_attach)
  local mason_lspconfig = require("mason-lspconfig")
  local cmp_lsp = require("cmp_nvim_lsp")
  local configured = {}
  local capabilities = cmp_lsp.default_capabilities()
  local auto_install = runtime.auto_install ~= false
  local ensure_installed = auto_install and (runtime.lsp_servers or {}) or {}
  local has_setup_handlers = type(mason_lspconfig.setup_handlers) == "function"
  local has_native_lsp =
    (type(vim.lsp.config) == "table" or type(vim.lsp.config) == "function")
    and type(vim.lsp.enable) == "function"
  local lspconfig = nil

  if not has_native_lsp then
    local ok_lspconfig, legacy_lspconfig = pcall(require, "lspconfig")
    if ok_lspconfig then
      lspconfig = legacy_lspconfig
    end
  end

  require("mason").setup()
  if has_setup_handlers then
    mason_lspconfig.setup({
      ensure_installed = ensure_installed,
      automatic_installation = auto_install,
    })
  else
    mason_lspconfig.setup({
      ensure_installed = ensure_installed,
      automatic_enable = false,
    })
  end

  local function setup_server(server_name)
    if configured[server_name] then
      return
    end

    local server_settings = runtime.lsp_settings and runtime.lsp_settings[server_name] or {}
    local server_config = {
      capabilities = capabilities,
      on_attach = on_attach,
    }
    if type(server_settings) == "table" then
      server_config = vim.tbl_deep_extend("force", server_config, server_settings)
    end

    configured[server_name] = true

    if has_native_lsp then
      if vim.lsp.config[server_name] == nil then
        notify("vimai: missing lspconfig server: " .. server_name, vim.log.levels.WARN)
        return
      end

      vim.lsp.config(server_name, server_config)
      vim.lsp.enable(server_name)
      return
    end

    if not lspconfig or not lspconfig[server_name] then
      notify("vimai: missing lspconfig server: " .. server_name, vim.log.levels.WARN)
      return
    end

    lspconfig[server_name].setup(server_config)
  end

  if has_setup_handlers then
    mason_lspconfig.setup_handlers({
      function(server_name)
        if has_value(runtime.lsp_servers, server_name) then
          setup_server(server_name)
        end
      end,
    })
  end

  for _, server_name in ipairs(runtime.lsp_servers or {}) do
    setup_server(server_name)
  end
end

local function load_none_ls_source(null_ls, method, name)
  local ok_extra, extra_source = pcall(require, "none-ls." .. method .. "." .. name)
  if ok_extra then
    return extra_source
  end

  local ok_builtin, builtin_source = pcall(function()
    return null_ls.builtins[method][name]
  end)
  if ok_builtin then
    return builtin_source
  end

  return nil
end

local function is_eslint_none_ls_source(name)
  return name == NULL_LS_ESLINT_SOURCE or name == NULL_LS_ESLINT_D_SOURCE
end

local function get_project_scoped_none_ls_config(name)
  if is_eslint_none_ls_source(name) then
    return NULL_LS_ESLINT_MODULE, NULL_LS_ESLINT_CONFIG_FIELD
  end

  if name == NULL_LS_PRETTIERD_SOURCE then
    return NULL_LS_PRETTIER_MODULE, nil
  end

  return nil, nil
end

local function resolve_local_node_modules_command(null_ls_utils, bufname, root, command)
  if not bufname or bufname == "" or not root or not command then
    return nil
  end

  for dir in vim.fs.parents(bufname) do
    local executable = null_ls_utils.path.join(dir, NODE_MODULES_DIRECTORY, NODE_BIN_DIRECTORY, command)
    if vim.fn.executable(executable) == 1 then
      return executable
    end

    if dir == root then
      break
    end
  end

  return nil
end

local function configure_none_ls_source(source, name, null_ls_utils, resolve_source_root)
  local module_name = get_project_scoped_none_ls_config(name)
  if not source or type(source.with) ~= "function" or not module_name then
    return source
  end

  return source.with({
    cwd = function(params)
      return resolve_source_root(name, params)
    end,
    runtime_condition = function(params)
      return resolve_source_root(name, params) ~= nil
    end,
    dynamic_command = function(params, done)
      local root = resolve_source_root(name, params)
      local command =
        resolve_local_node_modules_command(null_ls_utils, params.bufname, root, params.command)
      done(command or params.command)
    end,
  })
end

function M.setup_none_ls(runtime, on_attach)
  local ok, null_ls = pcall(require, "null-ls")
  if not ok then
    return
  end

  local null_ls_helpers = require("null-ls.helpers")
  local null_ls_utils = require("null-ls.utils")
  local cached_source_roots = {}
  local resolve_source_root = function(name, params)
    local resolver = cached_source_roots[name]
    if not resolver then
      local module_name, package_field = get_project_scoped_none_ls_config(name)
      if not module_name then
        return nil
      end

      local find_root = null_ls_utils.cosmiconfig(module_name, package_field)
      local cached_root = null_ls_helpers.cache.by_bufnr(function(cache_params)
        if not cache_params.bufname or cache_params.bufname == "" then
          return nil
        end

        return find_root(cache_params.bufname)
      end)
      resolver = function(inner_params)
        local root = cached_root(inner_params)
        return root ~= false and root or nil
      end
      cached_source_roots[name] = resolver
    end

    return resolver(params)
  end

  local sources = {}
  for _, formatter in ipairs(runtime.none_ls_formatters or {}) do
    local builtin = load_none_ls_source(null_ls, "formatting", formatter)
    builtin = configure_none_ls_source(builtin, formatter, null_ls_utils, resolve_source_root)
    if builtin then
      table.insert(sources, builtin)
    else
      notify("vimai: missing none-ls formatter: " .. formatter, vim.log.levels.WARN)
    end
  end

  for _, linter in ipairs(runtime.none_ls_linters or {}) do
    local builtin = load_none_ls_source(null_ls, "diagnostics", linter)
    builtin = configure_none_ls_source(builtin, linter, null_ls_utils, resolve_source_root)
    if builtin then
      table.insert(sources, builtin)
    else
      notify("vimai: missing none-ls diagnostic: " .. linter, vim.log.levels.WARN)
    end
  end

  if #sources == 0 then
    return
  end

  null_ls.setup({
    sources = sources,
    on_attach = on_attach,
  })
end

return M
