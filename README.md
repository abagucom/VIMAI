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

## One-command startup

```bash
./scripts/start.sh
```

`./scripts/start.sh` now runs in hot-reload mode by default (nodemon-style restart on `src/**/*.rs` and `Cargo.toml` changes).

Options:

```bash
./scripts/start.sh --once
./scripts/start.sh --release
./scripts/start.sh --once --release
```

If hot reload fails due to missing watcher tools, install one:

```bash
cargo install watchexec-cli
# or
cargo install cargo-watch
```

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

## Linux smoke verification

```bash
./scripts/smoke.sh
```

This smoke flow runs `cargo fmt --all`, `cargo test`, `cargo check`, `cargo build --release`, and a short PTY startup check (using `script` when available, otherwise `python3` PTY fallback).

## Verification checklist

- Launch app and confirm default 3-pane geometry + status bar:
	- `./scripts/start.sh`
- Mouse-resize both split boundaries and confirm terminal reflow in panes.
- Right-click pane title and verify actions (`hide`, `close shell`, `close app`, `split horizontal`, `split vertical`, `duplicate`) plus keyboard fallback.
- Open multiple tabs in a pane, close from tab `×` and verify close confirmation.
- Set explorer root and create file/folder:
	- `:!root <path>`
	- `:!mkdir <folder>`
	- `:!touch <file>`
- Stop default `tree` in left pane and run arbitrary command (`htop`, `python`, etc.).
- Restart app and confirm persisted layout, tabs, visibility, focused pane, explorer root, and compact mode restore.
- Run reset layout command and verify restore + persistence:
	- `:!reset`
- Run packaging smoke test after install:
	- `./scripts/smoke.sh`

## Terminal compatibility

- Linux terminal emulators with mouse support (GNOME Terminal, Kitty, Alacritty, WezTerm, tmux-compatible sessions)
- Mouse mode must be enabled by your terminal (the app enables terminal mouse capture while running)

## Current MVP behavior

- Terminal UI with three panes and a bottom status bar
- Default layout: left 1/3, right side split top 2/3 + bottom 1/3
- Keyboard controls:
	- `h` / `l` adjust left-right split
	- `j` / `k` move explorer selection when left pane is focused
	- `j` / `k` adjust top-bottom split on right side when right pane is focused
	- `Enter` opens selected directory in explorer
	- `Backspace` navigates explorer to parent directory
	- `tab` cycles focused pane
	- `[` / `]` switch tabs in focused pane
	- `t` creates a new tab in focused pane
	- `x` closes active tab in focused pane (prompts when multiple tabs exist)
	- `m` opens pane actions menu for focused pane
	- `z` toggles compact mode
	- `:` enters command mode for focused pane, `Enter` runs, `Esc` cancels
	- App commands use `!` prefix in command mode:
		- `!help`
		- `!compact`
		- `!reset`
		- `!refresh`
		- `!root <path>`
		- `!mkdir <name>`
		- `!touch <name>`
		- `!quit`
	- `Ctrl+c` sends interrupt to focused pane
	- `q` quits
- Mouse controls:
	- left-click and drag split boundaries to resize panes
	- right-click a pane title to open pane actions
	- click tab labels to switch tabs and click `×` to close tab
- Left pane shows explorer view for selected root directory
- Layout ratios, pane visibility, focused pane, tabs, compact mode, and explorer root persist between runs in `.vimai-state.json`
