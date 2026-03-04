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
- Press `F10` to reset layout and confirm default 3-pane layout returns.

## Terminal compatibility

- Linux terminal emulators with mouse support (GNOME Terminal, Kitty, Alacritty, WezTerm, tmux-compatible sessions)
- Mouse mode must be enabled by your terminal (the app enables terminal mouse capture while running)

## Current MVP behavior

- Terminal UI with a bottom status bar and fully dynamic visible panes
- Default startup layout: left 1/3, right side split top 2/3 + bottom 1/3
- Unlimited visible panes via recursive splitting (no fixed pane count)
- Keyboard controls:
	- `F1` toggles shortcuts help overlay
	- `F2` cycles focused pane
	- `F3` split focused pane horizontally
	- `F4` split focused pane vertically
	- `F5` sends interrupt to focused pane
	- `F6` closes focused pane (except last pane)
	- `F7` opens pane actions menu for focused pane
	- `F8` toggles compact mode
	- `F9` enters command mode for focused pane (`Enter` runs, `Esc` cancels)
	- `F10` resets layout to default 3-pane structure
	- `F12` quits app
	- App commands use `!` prefix in command mode:
		- `!help`
		- `!split-h`
		- `!split-v`
		- `!close`
		- `!compact`
		- `!reset`
		- `!quit`
- Shortcuts are function-key based to avoid collisions with default Vim keybindings.
- Mouse controls:
	- left-click focuses a pane
	- left-click and drag split boundaries to resize panes
	- right-click opens pane actions menu
- Pane title format: `P<id> <cmd-prefix> | cmd:<last-command>`
- Layout tree, focused pane, compact mode, and explorer root persist between runs in `.vimai-state.json`
