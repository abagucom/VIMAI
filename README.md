# VIMAI

VIMAI is now a Rust terminal-first IDE prototype.

## Prerequisites (Linux)

- `rustup` / Rust stable toolchain
- `gcc-c++` or `build-essential`
- `make`
- `tree`
- `neovim`
- `util-linux` (for `script`, used by smoke PTY probe)

Install dependencies on Fedora:

```bash
sudo dnf install make gcc-c++ tree neovim util-linux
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
cargo watch -q -c -x run
```

*(Requires `cargo-watch`: run `cargo install cargo-watch` if not installed)*

## Run

```bash
cargo run
```

## Config (`vimai.toml`)

On first run, VIMAI creates a `vimai.toml` file in the project root. You can edit it to change default startup commands (including pane `P2`) and all app shortcuts.

```toml
[commands]
pane1_left = "tree"
pane2_right_top = "nvim"
pane3_right_bottom = ""

[shortcuts]
split_vertical = "v"
split_horizontal = "s"
focus_next = "n"
focus_previous = "p"
close_pane = "w"
reset_layout = "r"
resize_increase = "l"
resize_decrease = "h"
quit = "q"
help = "?"
```

All shortcuts use the `Alt+Shift+<key>` pattern in the app.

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
- Split focused panes repeatedly (`Alt+Shift+V` / `Alt+Shift+S`) and confirm each split creates a new visible pane.
- Press `Alt+Shift+?` and confirm shortcuts overlay appears/closes.
- Drag any split boundary with mouse and confirm panes resize live.
- Right-click and confirm terminal-native context behavior remains available when not dragging splits.
- Confirm pane titles show pane number and command prefix (example: `P7 nvim`).
- Restart app and confirm focused pane, layout tree, compact mode, and explorer root persist.
- Press `Alt+Shift+R` to reset layout and confirm default 3-pane layout returns.

## Terminal compatibility

- Linux terminal emulators with mouse support (GNOME Terminal, Kitty, Alacritty, WezTerm, tmux-compatible sessions)
- Mouse mode must be enabled by your terminal (the app enables terminal mouse capture while running)

## Current MVP behavior

- Terminal UI with a bottom status bar and fully dynamic visible panes
- Default startup layout: left 1/3, right side split top 2/3 + bottom 1/3
- If persisted layout is missing explorer pane `P1`, startup self-heals to default layout so `P1 tree` is visible.
- Unlimited visible panes via recursive splitting (no fixed pane count)
- Keyboard controls:
	- `Alt+Shift+V` split focused pane vertically
	- `Alt+Shift+S` split focused pane horizontally
	- `Alt+Shift+L` increase focused pane width by 5%
	- `Alt+Shift+H` decrease focused pane width by 5%
	- `Alt+Shift+N` focus next pane
	- `Alt+Shift+P` focus previous pane
	- `Alt+Shift+W` close focused pane (except last pane)
	- `Alt+Shift+R` reset layout to default 3-pane structure
	- `Alt+Shift+?` toggle shortcuts help overlay
	- `Alt+Shift+Q` quit app
- Shortcut policy is documented in [docs/neovim-shortcuts-reference.md](docs/neovim-shortcuts-reference.md) and avoids default Neovim keyspace collisions.
	- terminal-native text selection, cut/copy/paste context options, and right-click behavior (like normal terminal apps)
	- drag-resize is disabled while native terminal mouse behavior is active
	- right-click uses terminal/system context menu
	- `j` / `k` move selection up/down
	- `n` then `d` starts new directory creation in selected folder context
	- `n` then `f` starts new file creation in selected folder context
	- while creating, type name then press `Enter`; press `Esc` to cancel
	- `Esc` goes one folder up (parent directory)
	- `Enter` or click toggles selected folder collapse/expand
	- `Enter` or click on a file opens it in right `P2` pane using `nvim`
- Pane title format: `P<id> <cmd-prefix> | cmd:<last-command>`
- Layout tree, focused pane, and explorer root persist between runs in `.vimai-state.json`
- Tree pane behavior (when left pane command is `tree`):
