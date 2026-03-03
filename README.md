# VIMAI

VIMAI is now a Rust terminal-first IDE prototype.

## Prerequisites (Linux)

- `rustup` / Rust stable toolchain
- `gcc-c++` or `build-essential`
- `make`
- `tree`
- `neovim`

Install dependencies on Fedora:

```bash
sudo dnf install make gcc-c++ tree neovim
```

## First-time setup

```bash
./scripts/install.sh
```

## Run

```bash
cargo run
```

## Test

```bash
cargo test
```

## Current MVP behavior

- Terminal UI with three panes and a bottom status bar
- Default layout: left 1/3, right side split top 2/3 + bottom 1/3
- Keyboard controls:
	- `h` / `l` adjust left-right split
	- `j` / `k` adjust top-bottom split on right side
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
- Layout ratios and explorer root persist between runs in `.vimai-state.json`
