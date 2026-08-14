local M = {}

local JS_DEBUG_ADAPTER = "js-debug-adapter"
local NVIM_012_FEATURE = "nvim-0.12"
local TREESITTER_MAIN_BRANCH = "main"
local TREESITTER_LEGACY_BRANCH = "master"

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

function M.get_treesitter_branch()
  return vim.fn.has(NVIM_012_FEATURE) == 1 and TREESITTER_MAIN_BRANCH or TREESITTER_LEGACY_BRANCH
end

function M.setup_treesitter(runtime)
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

function M.setup_dap(runtime)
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

function M.load_custom_lua_files(runtime)
  for _, path in ipairs(runtime.custom_lua_files or {}) do
    if vim.fn.filereadable(path) == 1 then
      vim.cmd("luafile " .. vim.fn.fnameescape(path))
    else
      notify("vimai: custom lua file not found: " .. path, vim.log.levels.WARN)
    end
  end
end

return M
