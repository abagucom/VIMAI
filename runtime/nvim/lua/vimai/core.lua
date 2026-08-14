local M = {}

local RUNTIME_FILE_NAME = "vimai.runtime.json"
local FORMAT_AUGROUP = "VimaiFormatOnSave"
local uv = vim.uv or vim.loop

local lsp_module = require("vimai.lsp")
local dap_module = require("vimai.dap")

local function lazy_entrypoint(lazy_path)
  return lazy_path .. "/lua/lazy/init.lua"
end

local function notify(message, level)
  vim.schedule(function()
    vim.notify(message, level or vim.log.levels.INFO)
  end)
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

function M.setup()
  local runtime = read_runtime_config()
  setup_options()

  local lazy_path = bootstrap_lazy()
  vim.opt.rtp:prepend(lazy_path)

  local on_attach = lsp_module.create_on_attach(runtime)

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
        lsp_module.setup_lsp(runtime, on_attach)
      end,
    },
    {
      "nvimtools/none-ls.nvim",
      dependencies = {
        "nvim-lua/plenary.nvim",
        "nvimtools/none-ls-extras.nvim",
      },
      config = function()
        lsp_module.setup_none_ls(runtime, on_attach)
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
      config = lsp_module.setup_cmp,
    },
    {
      "nvim-treesitter/nvim-treesitter",
      branch = dap_module.get_treesitter_branch(),
      build = ":TSUpdate",
      config = function()
        dap_module.setup_treesitter(runtime)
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
        dap_module.setup_dap(runtime)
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

  dap_module.load_custom_lua_files(runtime)
end

return M