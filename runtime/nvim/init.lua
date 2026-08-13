vim.opt.swapfile = false
vim.opt.shortmess:append("A")

local group = vim.api.nvim_create_augroup("VimaiEarlySwapChoice", { clear = true })
vim.api.nvim_create_autocmd("SwapExists", {
  group = group,
  callback = function()
    local swap_file = vim.v.swapname
    if swap_file and swap_file ~= "" then
      pcall(os.remove, swap_file)
    end
    vim.v.swapchoice = "e"
  end,
})

require("vimai.core").setup()