# VIMAI

> **High-Performance AI-Enhanced Terminal Multiplexer & Editor TUI in Rust**

[![Rust](https://img.shields.io/badge/rust-2021%20edition-orange.svg)](https://www.rust-lang.org/)
[![Container](https://img.shields.io/badge/container-Podman%20%2F%20Docker-blue.svg)](https://podman.io/)
[![Terminal UI](https://img.shields.io/badge/tui-Ratatui%20%2B%20Crossterm-green.svg)](https://ratatui.rs/)
[![Version](https://img.shields.io/badge/version-1.0.0-purple.svg)](Cargo.toml)

**VIMAI** is an ultra-fast, modal-driven terminal multiplexer and integrated workspace manager designed for developers who live in the terminal. Built with [Ratatui](https://ratatui.rs/), [Crossterm](https://github.com/crossterm-rs/crossterm), and [portable-pty](https://github.com/wez/wezterm/tree/main/pty), VIMAI seamlessly embeds your favorite modal editor (**Vim**, **Neovim**, or **Vi**) alongside customizable terminal split-trees, multi-tab pane groups, multi-root file management, inotify-driven live filesystem tracking, integrated Git control, and out-of-the-box AI tooling (including pre-installed Google Antigravity CLI and GitHub Copilot CLI).

---

## Table of Contents

- [Features](#features)
- [Architecture & Layout](#architecture--layout)
- [Container Runtime & Makefile Guide](#container-runtime--makefile-guide)
  - [Prerequisites](#prerequisites)
  - [Makefile Targets](#makefile-targets)
  - [Docker Compose Environments](#docker-compose-environments)
- [Quick Start](#quick-start)
  - [Running via Makefile (Recommended)](#running-via-makefile-recommended)
  - [Running Natively with Cargo](#running-natively-with-cargo)
- [Sidebar Plugins](#sidebar-plugins)
  - [1. File Explorer (`📁`)](#1-file-explorer-)
  - [2. Search (`🔍`)](#2-search-)
  - [3. File Search (`📄`)](#3-file-search-)
  - [4. Git (`🌿`)](#4-git-)
  - [5. AI Coder (`🤖`)](#5-ai-coder-)
  - [6. Layout (`🪟`)](#6-layout-)
  - [7. Command Palette (`⚙️`)](#7-command-palette-️)
- [Core Subsystems](#core-subsystems)
  - [Linux Inotify File Watcher & Silent Auto-Reload](#linux-inotify-file-watcher--silent-auto-reload)
  - [Automatic Swap File Cleanup](#automatic-swap-file-cleanup)
  - [Intelligent Cursor Styling & Mode Detection](#intelligent-cursor-styling--mode-detection)
  - [Workspace State Persistence](#workspace-state-persistence)
- [Configuration (`vimai.toml`)](#configuration-vimaitoml)
  - [Configuration Precedence](#configuration-precedence)
  - [Environment Variable Interpolation](#environment-variable-interpolation)
  - [Example Configuration](#example-configuration)
- [Keyboard Shortcuts & Navigation](#keyboard-shortcuts--navigation)
  - [Global Hotkeys](#global-hotkeys)
  - [Pane & Window Management](#pane--window-management)
  - [Explorer Keybindings](#explorer-keybindings)
  - [Mouse Support](#mouse-support)
- [Codebase Structure](#codebase-structure)
- [Running Tests](#running-tests)
- [License](#license)

---

## Features

- **Blazing Fast Native Rust Performance**: Zero-lag asynchronous PTY handling with non-blocking threads, VT100 terminal parsing (`vt100`), and smooth Ratatui rendering.
- **Embedded Editor Host**: Directly runs Vim / Neovim inside a dedicated primary pane with child process inspection (`/proc/<pid>/task/<pid>/children`), insert-mode detection, and cursor-shape synchronization.
- **Inotify Live File Watcher**: Event-driven Linux inotify file monitoring with atomic rename detection. Automatically triggers silent buffer reloads (`:checktime`) when files change on disk, while strictly protecting dirty/modified buffers.
- **Automated Vim Swap File Management**: Scans and cleans stale `.swp`, `.swo`, and `.viminfo.tmp` files across the workspace when switching files, eliminating annoying Vim swap file warning dialogs.
- **Dynamic Binary Split Trees & Tab Groups**: Unlimited horizontal and vertical splits with configurable split ratios, interactive boundary resizing, and multi-tab grouping per pane.
- **Multi-Root Workspaces**: Add, manage, and remove multiple external project roots simultaneously. Rename files/folders (F2) and open folders in new GUI terminal windows (`ptyxis`, `gnome-terminal`, `kitty`, `alacritty`, etc.).
- **Live Git Status & Visual Markers**: Colored tree items reflecting Git status in real time (green for untracked/added, red for modified, crossed-out red for deleted). Allows instant previewing of deleted files without dirtying git index.
- **Container-First Workflow**: Full Podman (rootless with `--userns=keep-id`) and Docker support via a clean multi-stage `Dockerfile` and developer-focused `Makefile`. Includes live code reloading with `cargo-watch`.
- **Pre-installed AI Tooling**: Dev and production container stages automatically bundle Google Antigravity CLI (`agy`) and GitHub Copilot CLI (`copilot`).

---

## Architecture & Layout

VIMAI structures the terminal screen into three primary functional zones, topped by interactive tabs and grounded by a live status bar:

```
┌──────────────────────────────────────────────────────────────────────────────────┐
│ [ICONS]  📁  🔍  📄  🌿  🤖  🪟  ⚙️                                                  │
├──────────────┬───────────────────────────────────────────────────────────────────┤
│ * NAV-EXPL   │ [* 1: main.rs] [+]                                                │
│              │                                                                   │
│ ▾ WORKSPACE  │   1  use anyhow::Result;                                          │
│   ▾ 📁 src   │   2  use crossterm::event::{self, Event, KeyCode};                │
│     📄 main.r│   3                                                               │
│     📄 lib.rs│   4  fn main() -> Result<()> {                                    │
│   📄 Cargo.t │   5      // VIMAI Primary Editor Pane                             │
│   📄 README.m│   6  }                                                            │
│              │                                                                   │
│              ├───────────────────────────────────────────────────────────────────┤
│              │ [1: TERMINAL] [+]                                                 │
│              │                                                                   │
│              │ $ git status                                                      │
│              │ On branch master                                                  │
│              │ nothing to commit, working tree clean                             │
│              │ $                                                                 │
├──────────────┴───────────────────────────────────────────────────────────────────┤
│ VIMAI  Base alt | File Search base+e | Search base+f | Split base+v,h | Help base+m│
└──────────────────────────────────────────────────────────────────────────────────┘
```

1. **ICONS Panel (Top-Left, 3 rows)**: Icon switcher displaying all loaded sidebar plugins. Focusable via `0` or `sidebarNav`.
2. **NAV Sidebar (Bottom-Left, customizable 10%–50% width)**: Active plugin panel (File Explorer, Search, File Search, Git, Layout, or Command Palette). Scrollable and interactive.
3. **Panes Area (Right, remaining width)**: Binary split tree containing one or more pane groups.
   - **Primary Pane (`2`)**: Dedicated Vim/Neovim editor pane.
   - **Secondary Pane (`3`)**: Interactive shell / terminal multiplexer.
   - **Additional Panes (`4+`)**: Created on demand via vertical (`Alt+v`) or horizontal (`Alt+h`) splits, or new tabs (`Alt+t`).
4. **Status Bar (Bottom Row)**: Highlighting active keybindings, current base modifier, operational feedback messages, and system shortcuts.

---

## Container Runtime & Makefile Guide

The repository includes a battle-tested `Makefile` that automatically detects whether **Podman** or **Docker** is installed, configuring user namespaces (`--userns=keep-id`) and volume mount flags (`:z`) accordingly.

### Prerequisites

- **Container Engine**: [Podman](https://podman.io/) (preferred on Linux) or [Docker](https://www.docker.com/).
- **Host Dependencies**: No local Rust installation is required to build or run VIMAI when using the container targets.

### Makefile Targets

| Target | Description |
|---|---|
| `make dev` | **Live-Reload Development Mode**. Builds the dev image and runs VIMAI inside the container with `cargo-watch` watching `src/`, `vimai.toml`, and `Cargo.toml`. Automatically rebuilds on file changes. |
| `make dev-build` | Builds the intermediate dev container image (`vimai-dev-env`) targeting the `--target dev` stage in `Dockerfile`. |
| `make shell` | Spawns an interactive `bash` shell inside the development container with all tools and cached cargo volumes mounted. |
| `make build` | Builds the slim production container image (`vimai:prod`) containing the optimized release binary and system configurations. |
| `make run` / `make prod` | Cleans leftover prod containers, builds the release image, and executes `vimai` in an interactive full-color TUI container. |
| `make test` | Executes the complete test suite (`cargo test`) inside the container with `--pids-limit=4096`. |
| `make check` | Runs a fast compilation check (`cargo check`) inside the container using cached cargo registry and target volumes. |
| `make clean-dev` | Removes any lingering `vimai-dev` container and prunes dangling container images. |
| `make clean-prod`| Removes any running or stopped `vimai-prod` container. |
| `make clean` | Executes both `clean-dev` and `clean-prod`. |

### Docker Compose Environments

Pre-configured Docker Compose files are available for various deployment targets:
- `docker-compose.yml`: General container deployment.
- `docker-compose.dev.yml`: Development environment with `vimai:dev` and workspace bind-mounts.
- `docker-compose.uat.yml`: User Acceptance Testing (UAT) environment (`vimai-uat`).
- `docker-compose.prod.yml`: Production environment (`vimai-prod`).

---

## Quick Start

### Running via Makefile (Recommended)

1. **Clone the repository**:
   ```bash
   git clone https://github.com/your-username/VIMAI.git
   cd VIMAI
   ```

2. **Launch development mode with live reloading**:
   ```bash
   make dev
   ```

3. **Or build and run production mode**:
   ```bash
   make run
   ```

### Running Natively with Cargo

If you have Rust and Cargo installed locally:

```bash
# Fast compilation check
cargo check

# Run tests
cargo test

# Build and run directly
cargo run --release
```

---

## Sidebar Plugins

VIMAI features six built-in sidebar plugins accessible from the top ICONS bar or via keyboard shortcuts:

### 1. File Explorer (`📁`) — `Ctrl+Shift+E` / `Alt+Shift+E`
- **Hierarchical Tree View**: Expand/collapse folders with `Space`, `Enter`, or `h`/`l`.
- **Git Status Coloring**:
  - `Green`: New untracked or staged files (`?`, `A`, `U`).
  - `Red`: Modified files (`M`, `*`).
  - `Strikethrough Red`: Deleted files (`D`).
- **Deleted File Previews**: Select a deleted file to preview its original git content in the editor without resurrecting it on disk or dirtying git status.
- **Incremental Creation**:
  - Press `n` to automatically create incremental files (`test-1.txt`, `test-2.txt`, etc.).
  - Press `d` to automatically create incremental directories (`test-1`, `test-2`, etc.).
- **Item Renaming & Deletion**: Press `F2` to rename any file or directory. Press `Delete` to remove files to deleted history with full restore capability.

### 2. Search (`🔍`) — `Ctrl+Shift+F` / `Alt+F`
- **Workspace-Wide Grep**: Searches all workspace roots using regular expressions.
- **Flags**: Toggles Case-Insensitive (`Alt+C` / `Alt+I` or click) and Whole Word (`Alt+W` or click) matching.
- **Interactive Results**: Navigate results with `Up`/`Down`; press `Enter` to open the file directly at the matched line number in the editor.
- **Find & Replace**: Dedicated query and replacement fields with global replace capabilities.

### 3. File Search (`📄`) — `Ctrl+E` / `Alt+E`
- **Rapid File Finder**: Recursively scans workspace directories (skipping `.git`, `node_modules`, `target`, `dist`).
- **Fuzzy Filtering**: Instant filtering as you type; press `Enter` to open the selected file in the editor pane.

### 4. Git (`🌿`)
- **Branch Tracking**: Displays current checked-out branch.
- **Staging Actions**: Quick one-click / hotkey actions:
  - `[Stage All]`: Runs `git add --all`.
  - `[Unstage All]`: Runs `git reset HEAD`.
  - `[Commit Changes]`: Prompts for commit message directly in the TUI and commits.
- **Diff Inspection**: Select any changed file to view status and open it in the editor.

### 5. AI Coder (`🤖`) — `Ctrl+Shift+A` / `Alt+A`
An intelligent AI coding assistant powered by a dummy OpenAI-compatible client (`DummyOpenAiClient`) with Copilot-aligned prompts, multi-turn conversational agents, queueing, steering, and parallel execution:
- **`[1] Agent (Multiple Parallel & Multi-Turn Agents)`** (top section, similar to VS Code Copilot):
  - **Multi-Turn Interaction**: Once an agent response arrives, continue the conversation by typing your next instruction and pressing `Enter`. Full turn history (`History: N turn(s) completed`) is preserved.
  - **Queueing (`Enter`)**: Submit follow-up tasks while the agent is running; requests are queued and executed sequentially in the background.
  - **Steering (`Alt+Enter`)**: Inject real-time priority steering directives directly into the active running agent without restarting.
  - **Multiple Parallel Agents**: Spawn and manage multiple concurrent agent tasks (`[+ New]` or `n`), switch between them (`Tab` / `Shift+Tab`), run all in parallel (`p`), cancel (`c`), delete (`d`), or rerun (`r`).
- **`[2] Summarize`**: Generates a high-level overview, architectural components, and control flow breakdown using the default Copilot `/summarize` prompt.
- **`[3] Explain`**: Step-by-step logic walkthrough, key functions, and edge cases using the default Copilot `/explain` prompt.
- **`[4] Add Missing Unit Tests`**: Generates idiomatic Rust unit test suites (`#[cfg(test)]`, `#[test]`) covering happy paths, edge cases, and boundary conditions using the default Copilot `/tests` prompt.
- **Hotkeys**: Press `1` for Agent, `2` for Summarize, `3` for Explain, and `4` for Unit Tests. In Agent section: `Enter` (Send/Queue), `Alt+Enter` (Steer), `n` (new agent), `p` (run all parallel), `Tab` (cycle agents), `c` (cancel), `d` (delete), `r` (rerun).

### 6. Layout (`🪟`)
- **Interactive Pane Presets**:
  1. `Split Pane Vertically` (`Alt+v`)
  2. `Split Pane Horizontally` (`Alt+h`)
  3. `Close Pane` (`Ctrl+w` / `Alt+w`)
  4. `New Tab` (`Alt+t`)
  5. `Increase Pane Width` (`Alt+Right`)
  6. `Decrease Pane Width` (`Alt+Left`)
  7. `Increase Pane Height` (`Alt+Up`)
  8. `Decrease Pane Height` (`Alt+Down`)
  9. `Reset Layout` (`Alt+r`)
- Press keys `1`–`9` while in the Layout view to execute any action instantly.

### 7. Command Palette (`⚙️`) — `Ctrl+Shift+P` / `Alt+P`
Central command runner providing quick access to:
- Open External File / Folder
- Add / Remove Folder from Workspace
- Open Workspace Picker
- Open Folder in New GUI Window
- Rename File / Folder
- Create New File / Folder
- Delete Selected / Restore Deleted
- Save Workspace State with custom name

---

## Core Subsystems

### Linux Inotify File Watcher & Silent Auto-Reload

VIMAI includes an event-driven `FileWatcher` (`src/watcher.rs`) utilizing Linux `libc::inotify_init1`. 
- Watches both the open file descriptor and its parent directory for `IN_MODIFY`, `IN_CLOSE_WRITE`, `IN_MOVED_TO`, and `IN_ATTRIB`.
- **Protected Buffer Preservation**: If an external process or git checkout changes the active file on disk, VIMAI checks whether the user has unsaved edits in Vim (`[+]` or `[Modified]`).
  - If the buffer is **unmodified**, VIMAI silently executes `:checktime` to refresh the buffer instantly without interrupting the user.
  - If the buffer has **unsaved changes**, external reload is deferred to prevent data loss.

### Automatic Swap File Cleanup

VIMAI eliminates Vim's disruptive `ATTENTION: Found a swap file` prompt via `src/swap_file.rs`:
- Automatically searches workspace directories and standard swap paths (`~/.local/state/nvim/swap`, `~/.vim/swap`, etc.).
- When opening or switching files:
  - If the prior file had **no unsaved changes**, its leftover `.swp` files and temporary `.viminfo.tmp` files are automatically removed.
  - If the file **is currently dirty**, swap files are protected.

### Intelligent Cursor Styling & Mode Detection

- **Mode Inspection**: Inspects the VT100 terminal screen buffer of the embedded Vim process to detect whether Vim is in Normal Mode or Insert Mode (`-- INSERT`).
- **Cursor Synchronization**:
  - **Normal Mode**: Steady Block cursor (`SteadyBlock`).
  - **Insert Mode**: Blinking Bar cursor (`BlinkingBar`).

### Workspace State Persistence

- Workspace state is saved to `.vimai-state.json` via `Alt+s` or through the Command Palette.
- Remembers:
  - Binary layout tree structure and split ratios.
  - Open panes and terminal commands.
  - Active sidebar view.
  - Multi-root workspace directories.
  - Custom workspace names and sidebar width percentages.

---

## Configuration (`vimai.toml`)

VIMAI is fully configurable via `vimai.toml`.

### Configuration Precedence

Settings are merged with the following discovery hierarchy:
1. `/etc/vimai/vimai.toml` (System-wide default)
2. `/usr/local/share/vimai/vimai.toml` (Packaged fallback)
3. `~/.vimai/vimai.toml` (User global configuration)
4. `./vimai.toml` (Project / workspace configuration)

### Environment Variable Interpolation

`vimai.toml` supports dynamic variable resolution from `.env`, `env.dev`, or process environment variables:
- `${env:VAR_NAME:-fallback_value}`
- `{{VAR_NAME}}`
- `${base_shortcut}` (dynamically expands to `alt` or your chosen base key)

### Example Configuration

```toml
[commands]
pane1_left = "explorer"
pane2_right_top = "${managed_vim_command}"
pane3_right_bottom = "bash"
sidebar_default = "explorer"

[shortcuts]
base_shortcut = "alt"
split_vertical = ["${base_shortcut}+v"]
split_horizontal = ["${base_shortcut}+h"]
new_tab = ["${base_shortcut}+t"]
next_tab = ["${base_shortcut}+]"]
previous_tab = ["${base_shortcut}+["]
focus_next = ["tab", "${base_shortcut}+n"]
focus_previous = ["shift+tab", "${base_shortcut}+b"]
close_pane = ["ctrl+w", "${base_shortcut}+w"]
reset_layout = ["${base_shortcut}+r"]
resize_width_increase = ["${base_shortcut}+right"]
resize_width_decrease = ["${base_shortcut}+left"]
resize_height_increase = ["${base_shortcut}+up"]
resize_height_decrease = ["${base_shortcut}+down"]
quit = ["${base_shortcut}+q"]
help = ["${base_shortcut}+m"]
save_workspace = ["${base_shortcut}+s"]
command_palette = ["${base_shortcut}+p", "ctrl+shift+p"]
file_search_popup = ["ctrl+e", "${base_shortcut}+e"]
search = ["ctrl+shift+f", "${base_shortcut}+f"]
explorer = ["ctrl+shift+e", "${base_shortcut}+shift+e"]
open_file = ["ctrl+o"]
open_folder = ["ctrl+k ctrl+o"]
new_file = ["ctrl+n"]
save_file = ["ctrl+s"]
rename = ["f2"]

[explorer]
show_second_explorer_toggle = true
swap_file_action = "delete" # Options: "delete", "edit_anyway", "recover", "read_only"

[explorer.ai_commit]
model = "${env:OPENAI_MODEL:-gpt-4o}"
use_thinking_model = false
timeout_secs = 300

[state]
load_state_file = false
```

---

## Keyboard Shortcuts & Navigation

The default modifier key is `Alt` (configurable via `base_shortcut`).

### Global Hotkeys

| Shortcut | Action |
|---|---|
| `Alt+p` / `Ctrl+Shift+P` | Open Command Palette |
| `Alt+e` / `Ctrl+E` | Open File Search |
| `Alt+f` / `Ctrl+Shift+F` | Open Workspace Search |
| `Alt+Shift+E` / `Ctrl+Shift+E` | Open File Explorer |
| `Alt+a` / `Ctrl+Shift+a` | Open AI Coder (`🤖`) |
| `Ctrl+O` | Open File Popup (open file in editor) |
| `Ctrl+K Ctrl+O` | Open Folder Popup (launch workspace in new window) |
| `Ctrl+N` | Open New Tab in Editor |
| `Ctrl+S` | Save Active File in Editor (`:w`) |
| `F2` | Rename Selected File or Directory |
| `Alt+M` | Toggle Interactive Shortcuts Help Overlay |
| `Alt+S` | Save Workspace State (`.vimai-state.json`) |
| `Alt+Q` | Quit VIMAI |

### Pane & Window Management

| Shortcut | Action |
|---|---|
| `Tab` / `Alt+n` | Cycle focus to next pane (`sidebarNav` → `sidebar` → `editor` → `terminal`) |
| `Shift+Tab` / `Alt+b` | Cycle focus to previous pane |
| `Alt+v` | Split active pane vertically |
| `Alt+h` | Split active pane horizontally |
| `Alt+t` | Add new tab to active pane group |
| `Alt+]` | Next tab in focused group |
| `Alt+[` | Previous tab in focused group |
| `Ctrl+w` / `Alt+w` | Close focused pane or tab |
| `Alt+r` | Reset layout to default 2-pane configuration |
| `Alt+Left` / `Alt+Right` | Adjust pane / sidebar width |
| `Alt+Up` / `Alt+Down` | Adjust pane height ratio |
| `Alt+1` .. `Alt+9` | Fast-trigger palette actions |

### Explorer Keybindings

When focused inside the Explorer (`sidebar`):

| Key | Action |
|---|---|
| `j` / `Down` | Move cursor down |
| `k` / `Up` | Move cursor up |
| `Enter` / `Space` | Toggle directory expansion / Open file |
| `h` / `Left` | Collapse directory or jump to parent |
| `l` / `Right` | Expand directory |
| `n` | Create auto-incrementing file (`test-1.txt`, etc.) |
| `d` | Create auto-incrementing directory (`test-1`, etc.) |
| `Delete` | Delete selected file/folder (moves to restore history) |
| `F2` | Rename selected item |

### Mouse Support

- **Click Tab Header**: Selects and activates the clicked pane tab.
- **Click `[+]` Tab Button**: Spawns a new shell tab inside that pane group.
- **Click ICONS Slot**: Switches sidebar plugin immediately.
- **Click NAV Entry**: Selects file/folder and opens it in editor.
- **Mouse Scroll**: Scrolls sidebar file lists smoothly.

---

## Codebase Structure

```
VIMAI/
├── Cargo.toml                  # Crate metadata and dependencies
├── Dockerfile                  # Multi-stage build (base, dev, builder, prod)
├── Makefile                    # Container-aware build and run automation
├── docker-compose.yml          # Container compose configurations
├── vimai.toml                  # Default workspace and shortcut configuration
│
├── src/
│   ├── main.rs                 # Entry point, PID singleton check, event loop
│   ├── lib.rs                  # Module exports and public API
│   │
│   ├── app/                    # Application lifecycle and state orchestration
│   │   ├── mod.rs              # VimaiApp initialization
│   │   ├── types.rs            # Application state definitions
│   │   ├── commands.rs         # SidebarCommand dispatcher
│   │   ├── editor.rs           # Editor lifecycle, child inspection, checktime
│   │   ├── panes.rs            # Tab grouping, pane splitting, layout reset
│   │   ├── labels.rs           # Tab bar rendering, icons, status line builders
│   │   ├── render.rs           # Ratatui frame drawing and layout splits
│   │   ├── key_events/         # Global shortcuts and navigation handlers
│   │   └── popups/             # Open Folder and Rename modal dialogs
│   │
│   ├── config/                 # TOML loader, env resolution, shortcut expansion
│   ├── layout/                 # Binary tree layout, rect calculations, tab groups
│   ├── session.rs              # PTY process spawning and vt100 screen buffer
│   ├── watcher.rs              # Linux inotify live file watcher
│   ├── swap_file.rs            # Vim swap file discovery and auto-cleaner
│   ├── state.rs                # Workspace JSON state persistence
│   ├── input.rs                # Key combo parser and PTY byte translator
│   ├── ui.rs                   # VT100-to-Ratatui color and style mapping
│   │
│   └── plugins/                # Modular sidebar plugins
│       ├── mod.rs              # SidebarPlugin trait & SidebarHost
│       ├── aicoder/            # AI Coder assistant with dummy OpenAI API & Copilot prompts
│       ├── explorer/           # Inotify-backed live file tree & Git decorators
│       ├── search/             # Regex grep search & replace
│       ├── file_search/        # Fast recursive fuzzy file finder
│       ├── git/                # Git branch status, stage/unstage, commit
│       ├── layout/             # Visual layout actions
│       └── command_palette/    # Centralized action command palette
│
└── tests/                      # Exhaustive test suite
    ├── app.rs                  # Application integration tests
    ├── app_key_events.rs       # Key event simulation tests
    ├── app_render.rs           # Terminal frame rendering tests
    ├── config.rs               # Configuration parser tests
    ├── editor_reload.rs        # External file modification and reload tests
    ├── features_verification.rs# Core features and multi-root workspace tests
    ├── swap_file.rs            # Swap file discovery and deletion tests
    ├── ui_verification/        # Clicks, navigation, and shortcut verifications
    └── plugins/                # Unit & integration tests for all 7 plugins
```

---

## Running Tests

VIMAI includes comprehensive integration and regression test coverage across all subsystems.

To execute tests inside the container:
```bash
make test
```

To execute tests natively:
```bash
cargo test
```

---

## License

This project is licensed under the MIT License. See the repository for details.
