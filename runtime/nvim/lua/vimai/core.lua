local M = {}

local RUNTIME_FILE_NAME = "vimai.runtime.json"
local JS_DEBUG_ADAPTER = "js-debug-adapter"
local NULL_LS_ESLINT_CONFIG_FIELD = "eslintConfig"
local NULL_LS_ESLINT_MODULE = "eslint"
local NULL_LS_ESLINT_SOURCE = "eslint"
local NULL_LS_ESLINT_D_SOURCE = "eslint_d"
local NULL_LS_PRETTIER_MODULE = "prettier"
local NULL_LS_PRETTIERD_SOURCE = "prettierd"
local NODE_BIN_DIRECTORY = ".bin"
local NODE_MODULES_DIRECTORY = "node_modules"
local NVIM_012_FEATURE = "nvim-0.12"
local TREESITTER_MAIN_BRANCH = "main"
local TREESITTER_LEGACY_BRANCH = "master"
local FORMAT_AUGROUP = "VimaiFormatOnSave"
local uv = vim.uv or vim.loop

local function lazy_entrypoint(lazy_path)
  return lazy_path .. "/lua/lazy/init.lua"
end

local function notify(message, level)
  vim.schedule(function()
    vim.notify(message, level or vim.log.levels.INFO)
  end)
end

local function has_value(values, target)
  for _, value in ipairs(values or {}) do
    if value == target then
      return true
    end
  end

  return false
end

local function get_treesitter_branch()
  return vim.fn.has(NVIM_012_FEATURE) == 1 and TREESITTER_MAIN_BRANCH or TREESITTER_LEGACY_BRANCH
end

local function read_runtime_config()
  local defaults = {
    auto_install = true,
    format_on_save = true,
    lsp_servers = {},
    mason_packages = {},
    none_ls_formatters = {},
    none_ls_linters = {},
    treesitter_parsers = {},
    debuggers = {},
    custom_lua_files = {},
    lsp_settings = {},
  }
  local runtime_path = vim.fn.stdpath("config") .. "/" .. RUNTIME_FILE_NAME
  local file = io.open(runtime_path, "r")
  if not file then
    return defaults
  end

  local content = file:read("*a")
  file:close()
  local ok, decoded = pcall(vim.json.decode, content)
  if not ok or type(decoded) ~= "table" then
    notify("vimai: failed to parse " .. runtime_path, vim.log.levels.ERROR)
    return defaults
  end

  return vim.tbl_deep_extend("force", defaults, decoded)
end

local function bootstrap_lazy()
  local lazy_path = vim.fn.stdpath("data") .. "/lazy/lazy.nvim"
  local function has_lazy_module()
    return uv.fs_stat(lazy_entrypoint(lazy_path)) ~= nil
  end

  local function ensure_parent_dir()
    vim.fn.mkdir(vim.fn.fnamemodify(lazy_path, ":h"), "p")
  end

  local function restore_existing_checkout()
    if uv.fs_stat(lazy_path .. "/.git") == nil then
      return false
    end

    local reset_output = vim.fn.system({ "git", "-C", lazy_path, "reset", "--hard", "HEAD" })
    if vim.v.shell_error ~= 0 then
      notify("vimai: failed to repair lazy.nvim checkout: " .. reset_output, vim.log.levels.WARN)
      return false
    end

    local clean_output = vim.fn.system({ "git", "-C", lazy_path, "clean", "-fd" })
    if vim.v.shell_error ~= 0 then
      notify("vimai: failed to clean lazy.nvim checkout: " .. clean_output, vim.log.levels.WARN)
      return false
    end

    return has_lazy_module()
  end

  local function clone_lazy()
    ensure_parent_dir()
    local output = vim.fn.system({
      "git",
      "clone",
      "--filter=blob:none",
      "https://github.com/folke/lazy.nvim.git",
      "--branch=stable",
      lazy_path,
    })
    if vim.v.shell_error ~= 0 then
      error("vimai: failed to bootstrap lazy.nvim: " .. output)
    end
  end

  if has_lazy_module() then
    return lazy_path
  end

  if uv.fs_stat(lazy_path) and restore_existing_checkout() then
    return lazy_path
  end

  if uv.fs_stat(lazy_path) then
    vim.fn.delete(lazy_path, "rf")
  end

  clone_lazy()
  if not has_lazy_module() then
    error("vimai: lazy.nvim bootstrap completed without lua/lazy/init.lua")
  end

  return lazy_path
end

local function setup_options()
  vim.g.mapleader = " "
  vim.g.maplocalleader = " "
  vim.opt.number = true
  vim.opt.relativenumber = true
  vim.opt.termguicolors = true
  vim.o.background = "dark"
  vim.opt.signcolumn = "yes"
  vim.opt.completeopt = { "menu", "menuone", "noselect" }
  vim.opt.updatetime = 200
  vim.diagnostic.config({
    severity_sort = true,
    float = { border = "rounded" },
  })
end

local function create_on_attach(runtime)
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

local function setup_cmp()
  local cmp = require("cmp")
  local luasnip = require("luasnip")

  require("luasnip.loaders.from_vscode").lazy_load()

  cmp.setup({
    snippet = {
      expand = function(args)
        luasnip.lsp_expand(args.body)
      end,
    },
    mapping = cmp.mapping.preset.insert({
      ["<C-Space>"] = cmp.mapping.complete(),
      ["<CR>"] = cmp.mapping.confirm({ select = true }),
      ["<Tab>"] = cmp.mapping(function(fallback)
        if cmp.visible() then
          cmp.select_next_item()
        elseif luasnip.expand_or_locally_jumpable() then
          luasnip.expand_or_jump()
        else
          fallback()
        end
      end, { "i", "s" }),
      ["<S-Tab>"] = cmp.mapping(function(fallback)
        if cmp.visible() then
          cmp.select_prev_item()
        elseif luasnip.locally_jumpable(-1) then
          luasnip.jump(-1)
        else
          fallback()
        end
      end, { "i", "s" }),
    }),
    sources = cmp.config.sources({
      { name = "nvim_lsp" },
      { name = "luasnip" },
      { name = "path" },
      { name = "buffer" },
      { name = "nvim_lsp_signature_help" },
    }),
  })
end

local function setup_lsp(runtime, on_attach)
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

local function setup_none_ls(runtime, on_attach)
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

local function setup_treesitter(runtime)
  local parsers = runtime.treesitter_parsers or {}
  local auto_install = runtime.auto_install ~= false
  local ok_configs, treesitter_configs = pcall(require, "nvim-treesitter.configs")
  if ok_configs then
    treesitter_configs.setup({
      ensure_installed = auto_install and parsers or {},
      auto_install = auto_install,
      highlight = {
        enable = true,
      },
      indent = {
        enable = true,
      },
    })
    return
  end

  local ok, treesitter = pcall(require, "nvim-treesitter")
  if not ok then
    return
  end

  if auto_install and #parsers > 0 then
    local ok_install = pcall(treesitter.install, parsers, { summary = false })
    if not ok_install then
      notify("vimai: failed to start Treesitter parser installation", vim.log.levels.WARN)
    end
  end

  local group = vim.api.nvim_create_augroup("VimaiTreesitter", { clear = true })
  vim.api.nvim_create_autocmd("FileType", {
    group = group,
    callback = function(args)
      local ok_start = pcall(vim.treesitter.start, args.buf)
      if ok_start then
        vim.bo[args.buf].indentexpr = "v:lua.require'nvim-treesitter'.indentexpr()"
      end
    end,
  })
end

local function setup_dap(runtime)
  local ok_dap, dap = pcall(require, "dap")
  local ok_dapui, dapui = pcall(require, "dapui")
  local ok_virtual_text, dap_virtual_text = pcall(require, "nvim-dap-virtual-text")

  if not ok_dap or not ok_dapui then
    return
  end

  dapui.setup()
  if ok_virtual_text then
    dap_virtual_text.setup({})
  end

  dap.listeners.after.event_initialized["vimai_dapui"] = function()
    dapui.open()
  end
  dap.listeners.before.event_terminated["vimai_dapui"] = function()
    dapui.close()
  end
  dap.listeners.before.event_exited["vimai_dapui"] = function()
    dapui.close()
  end

  vim.keymap.set("n", "<F5>", dap.continue, { silent = true })
  vim.keymap.set("n", "<F10>", dap.step_over, { silent = true })
  vim.keymap.set("n", "<F11>", dap.step_into, { silent = true })
  vim.keymap.set("n", "<F12>", dap.step_out, { silent = true })
  vim.keymap.set("n", "<leader>db", dap.toggle_breakpoint, { silent = true })
  vim.keymap.set("n", "<leader>dr", dap.repl.open, { silent = true })

  if not has_value(runtime.debuggers, JS_DEBUG_ADAPTER) then
    return
  end

  local ok_dapjs, dapjs = pcall(require, "dap-vscode-js")
  if not ok_dapjs then
    return
  end

  local js_debug_adapter = vim.fn.exepath(JS_DEBUG_ADAPTER)
  if js_debug_adapter == "" then
    return
  end

  dapjs.setup({
    debugger_cmd = { js_debug_adapter },
    adapters = {
      "pwa-node",
      "pwa-chrome",
      "pwa-msedge",
      "node-terminal",
      "pwa-pluginHost",
    },
  })

  local js_filetypes = {
    "javascript",
    "typescript",
    "javascriptreact",
    "typescriptreact",
  }

  for _, language in ipairs(js_filetypes) do
    dap.configurations[language] = {
      {
        type = "pwa-node",
        request = "launch",
        name = "Launch current file",
        program = "${file}",
        cwd = "${workspaceFolder}",
      },
      {
        type = "pwa-node",
        request = "attach",
        name = "Attach to process",
        processId = require("dap.utils").pick_process,
        cwd = "${workspaceFolder}",
      },
      {
        type = "pwa-chrome",
        request = "launch",
        name = "Launch Chrome",
        url = "http://localhost:3000",
        webRoot = "${workspaceFolder}",
      },
    }
  end
end

local function setup_swap_handling(runtime)
  local action = runtime.swap_file_action or "delete"
  vim.g.vimai_swap_file_action = action
  vim.opt.shortmess:append("A")

  if action == "delete" then
    vim.opt.swapfile = false
  end

  local group = vim.api.nvim_create_augroup("VimaiSwapHandling", { clear = true })
  vim.api.nvim_create_autocmd("SwapExists", {
    group = group,
    callback = function()
      local act = vim.g.vimai_swap_file_action or "delete"
      if act == "delete" then
        local swap_file = vim.v.swapname
        if swap_file and swap_file ~= "" then
          pcall(os.remove, swap_file)
        end
        vim.v.swapchoice = "e"
      elseif act == "edit_anyway" then
        vim.v.swapchoice = "e"
      elseif act == "recover" then
        vim.v.swapchoice = "r"
      elseif act == "read_only" then
        vim.v.swapchoice = "o"
      else
        local swap_file = vim.v.swapname
        if swap_file and swap_file ~= "" then
          pcall(os.remove, swap_file)
        end
        vim.v.swapchoice = "e"
      end
    end,
  })
  vim.api.nvim_create_autocmd({ "BufReadPre", "BufNewFile", "BufWinEnter", "BufEnter" }, {
    group = group,
    pattern = "*",
    callback = function()
      local act = vim.g.vimai_swap_file_action or "delete"
      if act == "delete" then
        vim.opt_local.swapfile = false
      end
    end,
  })
end

local function load_custom_lua_files(runtime)
  for _, path in ipairs(runtime.custom_lua_files or {}) do
    if vim.fn.filereadable(path) == 1 then
      vim.cmd("luafile " .. vim.fn.fnameescape(path))
    else
      notify("vimai: custom lua file not found: " .. path, vim.log.levels.WARN)
    end
  end
end

function M.setup()
  local runtime = read_runtime_config()
  setup_options()
  setup_swap_handling(runtime)

  local lazy_path = bootstrap_lazy()
  vim.opt.rtp:prepend(lazy_path)

  local on_attach = create_on_attach(runtime)

  require("lazy").setup({
    {
      "williamboman/mason.nvim",
      opts = {},
    },
    {
      "williamboman/mason-lspconfig.nvim",
      dependencies = {
        "williamboman/mason.nvim",
        "neovim/nvim-lspconfig",
      },
    },
    {
      "WhoIsSethDaniel/mason-tool-installer.nvim",
      dependencies = { "williamboman/mason.nvim" },
      opts = {
        ensure_installed = runtime.mason_packages or {},
        auto_update = false,
        run_on_start = runtime.auto_install ~= false,
        start_delay = 3000,
      },
    },
    {
      "neovim/nvim-lspconfig",
      dependencies = { "hrsh7th/cmp-nvim-lsp" },
      config = function()
        setup_lsp(runtime, on_attach)
      end,
    },
    {
      "nvimtools/none-ls.nvim",
      dependencies = {
        "nvim-lua/plenary.nvim",
        "nvimtools/none-ls-extras.nvim",
      },
      config = function()
        setup_none_ls(runtime, on_attach)
      end,
    },
    {
      "L3MON4D3/LuaSnip",
      build = "make install_jsregexp",
    },
    {
      "rafamadriz/friendly-snippets",
      dependencies = { "L3MON4D3/LuaSnip" },
    },
    {
      "hrsh7th/nvim-cmp",
      dependencies = {
        "hrsh7th/cmp-buffer",
        "hrsh7th/cmp-nvim-lsp",
        "hrsh7th/cmp-nvim-lsp-signature-help",
        "hrsh7th/cmp-path",
        "saadparwaiz1/cmp_luasnip",
      },
      config = setup_cmp,
    },
    {
      "nvim-treesitter/nvim-treesitter",
      branch = get_treesitter_branch(),
      build = ":TSUpdate",
      config = function()
        setup_treesitter(runtime)
      end,
    },
    {
      "mfussenegger/nvim-dap",
      dependencies = {
        "mxsdev/nvim-dap-vscode-js",
        "nvim-neotest/nvim-nio",
        "rcarriga/nvim-dap-ui",
        "theHamsta/nvim-dap-virtual-text",
      },
      config = function()
        setup_dap(runtime)
      end,
    },
  }, {
    checker = { enabled = false },
    change_detection = { enabled = false },
    ui = {
      icons = {
        cmd = "",
        config = "",
        event = "",
        ft = "",
        init = "",
        keys = "",
        plugin = "",
        runtime = "",
        require = "",
        source = "",
        start = "",
        task = "",
        lazy = "",
        loaded = "*",
        not_loaded = " ",
        list = { "*", "*", "*", "*" }
      }
    }
  })

  load_custom_lua_files(runtime)
end

return M