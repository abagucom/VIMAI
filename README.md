# VIMAI

VIMAI is now a Rust terminal-first IDE prototype.

## Prerequisites (Linux)

- `rustup` / Rust stable toolchain
- `gcc-c++` or `build-essential`
- `make`
- `neovim`
- `git`
- `nodejs` + `npm`
- `util-linux` (for `script`, used by smoke PTY probe)

Install dependencies on Fedora:

```bash
sudo dnf install make gcc-c++ neovim git nodejs npm util-linux unzip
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

VIMAI reads the repo-local `vimai.toml` file on startup. This repository already ships one in the project root; edit it to change startup commands, shortcuts, explorer behavior, and the managed Neovim IDE stack used by the editor pane.

```toml
[commands]
pane1_left = "explorer"
pane2_right_top = "${managed_neovim_command}"
pane3_right_bottom = ""
sidebar_default = "explorer"
output_default = "explorer"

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
nav_page_up = ["ctrl+b", "pageup"]
nav_page_down = ["ctrl+f", "pagedown"]
nav_open = ["enter", "right"]
nav_left = ["h", "left"]
nav_right = ["l", "right"]
file_search_popup = ["${base_shortcut}+e"]
log_clear = ["gg d G", "d G", ": % d"]
log_top = ["g g"]
log_bottom = ["G"]
output_open = ["enter"]

[explorer.shortcuts]
tree_up = ["k", "up"]
tree_down = ["j", "down"]
tree_open = ["l"]
tree_toggle = [" "]
tree_parent = ["esc", "left", "backspace"]
tree_create_dir_prefix = ["n"]
tree_create_dir = ["d"]
tree_create_file = ["f"]

[state]
load_state_file = false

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

[aicoder]
endpoint = "http://127.0.0.1:11434/api/generate"
model = "qwen3.5:9b"

[extensions]

```

The managed Neovim runtime is generated under `.vimai/nvim/{config,data,state,cache}/` inside the current VIMAI workspace and bootstraps `lazy.nvim`, `mason.nvim`, `nvim-lspconfig`, `nvim-cmp`, `LuaSnip`, `none-ls.nvim`, `none-ls-extras.nvim`, `nvim-dap`, and Treesitter inside the configured `NVIM_APPNAME` profile. The default profile installs a JS/TS IDE stack with `vtsls`, `eslint`, `prettierd`, `eslint_d`, and `js-debug-adapter`. If the debug adapter is still installing, startup stays silent and DAP wiring is skipped until the executable becomes available.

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
- Press `${base_shortcut}+M` and confirm shortcuts overlay appears/closes.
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
- Default output area: single logical window `W5` containing two visible tabs side-by-side: `T1` (primary Output, left, 1/3 width) and `T2` (buffered log, right, 2/3 width)
- Sidebar extensions: explorer, search, git, and aicoder
- If persisted layout is missing explorer window `W1`, startup self-heals to the default layout so the explorer pane is visible.
- The editor pane uses `commands.pane2_right_top`, which defaults to `${managed_neovim_command}` and resolves to `NVIM_APPNAME=<app_name> nvim -p`.
- The managed Neovim profile is regenerated at startup from the checked-in Lua runtime and current `vimai.toml` language/tool settings.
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
	- `${base_shortcut}+M` toggle shortcuts help overlay
	- `${base_shortcut}+Q` quit app
- Shortcut policy is documented in [docs/neovim-shortcuts-reference.md](docs/neovim-shortcuts-reference.md) and avoids default Neovim keyspace collisions.
- Explorer behavior:
	- `j` / `k` and arrow keys move selection
	- `n` then `d` starts directory creation; `n` then `f` starts file creation
	- `Esc` / `Left` goes to the parent directory
	- `Enter` opens or toggles the selected entry; `Right` previews files in the editor pane without moving focus
- Git behavior:
	- `j` / `k` and arrow keys move between actions and changed files
	- `Enter` runs the selected action or toggles stage/unstage for the selected file
	- `Right` / `o` opens the selected changed file in the editor pane
	- `d` toggles inline diff preview
	- branch, clone, fetch, pull, push, commit, stage-all, and unstage-all flows are available from the sidebar
- Window title format: `W<id> <cmd-prefix> | cmd:<last-command>`
- Tab labels in pane headers use a `T` prefix while window identifiers in status and commands use `W`.
- Layout tree, focused pane, and explorer root persist between runs in `.vimai-state.json` when `state.load_state_file = true`
- aicoder sidebar behavior:
	- attached files are embedded into the next text request from the workspace only
	- `/read`, `/fetch`, `/run`, `/create`, and `/modify` execute locally, then send a structured tool
## Tests