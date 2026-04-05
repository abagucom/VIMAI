# VIMAI

VIMAI is now a Rust terminal-first IDE prototype.

## Prerequisites (Linux)

- `rustup` / Rust stable toolchain
- `gcc-c++` or `build-essential`
- `make`
- `tree`
- `neovim`
- `git`
- `nodejs` + `npm`
- `util-linux` (for `script`, used by smoke PTY probe)

Install dependencies on Fedora:

```bash
sudo dnf install make gcc-c++ tree neovim git nodejs npm util-linux unzip
```

Or use one command setup:

```bash
./scripts/install.sh
```

## First-time setup

```bash
./scripts/install.sh
```

## Hot Reload (Development)

To run the app with automatic hot-reloading on file changes:

```bash
cargo watch -q -c -s 'cargo run; kill $PPID'
```

*(Requires `cargo-watch`: run `cargo install cargo-watch` if not installed)*

## Run

```bash
cargo run
```

## Config (`vimai.toml`)

On first run, VIMAI creates a `vimai.toml` file in the project root. You can edit it to change default startup commands (including window `W2`), all app shortcuts, and the managed Neovim IDE stack used by the editor pane.

```toml
[commands]
pane1_left = "tree"
pane2_right_top = "${managed_neovim_command}"
pane3_right_bottom = ""

[shortcuts]
split_vertical = ["${base_shortcut}+v"]
split_horizontal = ["${base_shortcut}+s"]
new_tab = ["${base_shortcut}+t"]
focus_next = ["${base_shortcut}+n"]
focus_previous = ["${base_shortcut}+p"]
close_pane = ["${base_shortcut}+w"]
reset_layout = ["${base_shortcut}+r"]
resize_width_increase = ["${base_shortcut}+l"]
resize_width_decrease = ["${base_shortcut}+h"]
resize_height_increase = ["${base_shortcut}+k"]
resize_height_decrease = ["${base_shortcut}+j"]
quit = ["${base_shortcut}+q"]
help = ["${base_shortcut}+m"]
nav_up = ["k", "up"]
nav_down = ["j", "down"]
nav_open = ["enter", "right"]
file_search_popup = ["${base_shortcut}+e"]
log_clear = ["gg d G", "d G", ": % d"]
log_top = ["g g"]
log_bottom = ["G"]
output_open = ["enter"]
tree_up = ["k", "up"]
tree_down = ["j", "down"]
tree_open = ["l"]
tree_parent = ["esc", "left"]
tree_create_dir_prefix = ["n"]
tree_create_dir = ["d"]
tree_create_file = ["f"]

[state]
load_state_file = true

[workspace]
base_path = "/"

[neovim]
enabled = true
app_name = "vimai"
base_command = "nvim -p"
auto_install = true
format_on_save = true

[[neovim.languages]]
id = "javascript"
preset = "javascript"

[[neovim.languages]]
id = "typescript"
preset = "typescript"

[extensions]

```

The managed Neovim runtime bootstraps `lazy.nvim`, `mason.nvim`, `nvim-lspconfig`, `nvim-cmp`, `LuaSnip`, `none-ls.nvim`, `none-ls-extras.nvim`, `nvim-dap`, and Treesitter automatically inside the `NVIM_APPNAME` profile you configure. The default profile installs a JS/TS IDE stack with `vtsls`, `eslint`, `prettierd`, `eslint_d`, and `js-debug-adapter`.

To add another language, add another `[[neovim.languages]]` block. If the Mason package name differs from the LSP or formatter name, add the exact package to either `mason_packages` on that language block or `extra_mason_packages` under `[neovim]`.

```toml
[[neovim.languages]]
id = "lua"
treesitter = ["lua"]
lsp_servers = ["lua_ls"]
formatters = ["stylua"]
mason_packages = ["lua-language-server", "stylua"]

[neovim.lsp_settings.lua_ls]
settings = { Lua = { diagnostics = { globals = ["vim"] } } }
```

Each shortcut entry accepts one or more bindings, so you can assign both Vim-style keys and arrow keys to the same action. Bindings can be either single combos like `ctrl+\\` or multi-step chords like `ctrl+k ctrl+right`.

Set `state.load_state_file = false` to start with a fresh layout on every launch and skip reading or writing `.vimai-state.json`.

All extensions must be created under the `extensions/` directory only, including out-of-process extensions written in Python or other languages.

## Extensions

Rust sidebar extensions are auto-discovered from the `extensions/` directory at build time. To add a new built-in extension, add a new `.rs` file there and expose a `create_extension(cwd, persisted)` factory that returns `Box<dyn SidebarExtension>`, plus a `SIDEBAR_NAV_ORDER` constant to control where it appears in the nav list.

The built-in `aicoder` sidebar acts like a local copilot front-end for the ollama endpoint. It also supports command-style tool actions inside the sidebar:

- `/create path :: content` creates a file. Use escaped `\n` for multi-line content.
- `/modify path :: find :: replace` performs one exact replacement in a file. Use escaped `\n` for multi-line text.
- `/clear` clears the aicoder transcript.

Out-of-process extensions should also live in the same `extensions/` directory and can be started from the `[extensions]` table in `vimai.toml`.

## Run (release)

```bash
cargo run --release
```

## Test

```bash
cargo test
```

This smoke flow runs `cargo fmt --all`, `cargo test`, `cargo check`, `cargo build --release`, and a short PTY startup check (using `script` when available, otherwise `python3` PTY fallback).

## Verification checklist

- Launch app and confirm default 3-pane starting geometry + status bar:
	- `cargo run`
 - Split focused panes repeatedly (use the configured `base_shortcut`, default `${base_shortcut}`, e.g. `${base_shortcut}+V` / `${base_shortcut}+S`) and confirm each split creates a new visible pane.
- Press `${base_shortcut}+?` and confirm shortcuts overlay appears/closes.
- Drag any split boundary with mouse and confirm panes resize live.
- Right-click and confirm terminal-native context behavior remains available when not dragging splits.
- Confirm pane titles show pane number and command prefix (example: `P7 nvim`).
- Restart app and confirm focused pane, layout tree, compact mode, and explorer root persist.
 - Press `${base_shortcut}+R` to reset layout and confirm default 3-pane layout returns.

## Terminal compatibility

- Linux terminal emulators with mouse support (GNOME Terminal, Kitty, Alacritty, WezTerm, tmux-compatible sessions)
- Mouse mode must be enabled by your terminal (the app enables terminal mouse capture while running)

## Current MVP behavior

- Terminal UI with a bottom status bar and fully dynamic visible panes
- Default startup layout: left 1/3, right side split top 2/3 + bottom 1/3
 - Default Output area: single logical window `W5` containing two visible tabs side-by-side: `T1` (primary Output, left, 1/3 width) and `T2` (buffered log, right, 2/3 width).
- Sidebar extensions: explorer, search, git, and aicoder
- If persisted layout is missing explorer window `W1`, startup self-heals to default layout so `W1 tree` is visible.
- Unlimited visible panes via recursive splitting (no fixed pane count)
- Keyboard controls:
	- `${base_shortcut}+V` split focused pane vertically
	- `${base_shortcut}+S` split focused pane horizontally
	- `${base_shortcut}+L` increase focused pane width by 5%
	- `${base_shortcut}+H` decrease focused pane width by 5%
	- `${base_shortcut}+N` focus next pane
	- `${base_shortcut}+P` focus previous pane
	- `${base_shortcut}+W` close focused pane (except last pane)
	- `${base_shortcut}+R` reset layout to default 3-pane structure
	- `${base_shortcut}+?` toggle shortcuts help overlay
	- `${base_shortcut}+Q` quit app
- Shortcut policy is documented in [docs/neovim-shortcuts-reference.md](docs/neovim-shortcuts-reference.md) and avoids default Neovim keyspace collisions.
	- terminal-native text selection, cut/copy/paste context options, and right-click behavior (like normal terminal apps)
	- drag-resize is disabled while native terminal mouse behavior is active
	- right-click uses terminal/system context menu
	- `j` / `k` move selection up/down
	- `Up` / `Down` also move selection up/down in nav and tree panes
	- `n` then `d` starts new directory creation in selected folder context
	- `n` then `f` starts new file creation in selected folder context
	- while creating, type name then press `Enter`; press `Esc` to cancel
	- `Esc` or `Left` goes one folder up (parent directory)
	- `Enter`, `Right`, or click toggles selected folder collapse/expand
	- `Enter` or click on a file opens it in right `P2` pane using `nvim`
	- git sidebar behavior:
	- `j` / `k` or arrows move between git actions and changed files
	- `Enter` runs the selected git action
	- `Enter` on an unstaged file stages it; `Enter` on a staged file unstages it
	- `Right` or `o` opens the selected changed file in the editor pane
	- `d` toggles an inline diff preview for the selected changed file
	- local branches are listed in the sidebar; `Enter` switches to the selected branch
	- `new branch` opens an inline prompt and creates the branch with checkout
	- clone and clone-recursive prompts accept `<repo-url> [directory]`
	- commit opens an inline commit-message prompt before running `git commit -m`
	- fetch, pull, push, stage-all, unstage-all, and refresh are available from the sidebar
 - Window title format: `W<id> <cmd-prefix> | cmd:<last-command>`
 - 	- Tab labels in pane headers use a `T` prefix (for tab previews, e.g. `T2`) while window identifiers in status and commands use `W` (e.g. `W5`).
- Layout tree, focused pane, and explorer root persist between runs in `.vimai-state.json` when `state.load_state_file = true`
- Tree pane behavior (when left pane command is `tree`):
- aicoder sidebar behavior:
	- attached files are embedded into the next text request from the workspace only
	- `/read`, `/fetch`, `/run`, `/create`, and `/modify` execute locally, then send a structured tool
## Tests