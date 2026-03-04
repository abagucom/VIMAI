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
- Split focused panes repeatedly (`F3`/`F4`) and confirm each split creates a new visible pane.
- Press `F1` and confirm shortcuts overlay appears/closes.
- Drag any split boundary with mouse and confirm panes resize live.
- Right-click a pane and verify context actions (`split horizontal`, `split vertical`, `close pane`, `close app`).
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
	- `Alt+Shift+H` split focused pane horizontally
	- `Alt+Shift+N` / `Alt+Shift+P` focus next / previous pane
	- `Alt+Shift+W` close focused pane (except last pane)
	- `Alt+Shift+I` send interrupt (`Ctrl+c`) to focused pane
	- `Alt+Shift+M` open pane actions menu
	- `Alt+Shift+Z` toggle compact mode (shows only the last few lines in each pane)
	- `Alt+Shift+R` reset layout to default 3-pane structure
	- `Alt+Shift+:` enter command mode
	- `Alt+Shift+?` toggle shortcuts help overlay
	- `Alt+Shift+Q` quit app
	- App commands use `!` prefix in command mode:
		- `!help`
		- `!split-h`
		- `!split-v`
		- `!close`
		- `!compact`
		- `!reset`
		- `!quit`
- Shortcut policy is documented in [docs/neovim-shortcuts-reference.md](docs/neovim-shortcuts-reference.md) and avoids default Neovim keyspace collisions.
- Mouse controls:
	- left-click focuses a pane
	- left-click and drag split boundaries to resize panes
	- right-click opens pane actions menu
	- hold `Shift` + mouse drag/right-click for terminal-native selection/copy/paste menu passthrough
- Tree pane behavior (when left pane command is `tree`):
	- `j` / `k` move selection up/down
	- `Enter` opens selected directory/file
	- clicking a file/folder opens it
	- opening a file runs `nvim -p <file>` in the same pane
- Pane title format: `P<id> <cmd-prefix> | cmd:<last-command>`
- Layout tree, focused pane, compact mode, and explorer root persist between runs in `.vimai-state.json`
