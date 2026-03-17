## Plan: Rust Terminal IDE MVP (Terminal-First, Dynamic Panes)

You want Linux-first, terminal-native behavior with VS Code-like pane conventions, mouse-resizable splits, file/folder creation in user-selected directories, unlimited visible dynamic panes, pane-embedded Neovim in `P2`, and persistence. The best fit is a pure terminal UI (TUI) in Rust using `ratatui` + `crossterm` for rendering/layout/input and a Rust PTY backend (`portable-pty`) for real shell processes per pane. This keeps everything inside the terminal emulator (Kitty/Alacritty/GNOME Terminal/Tmux-compatible) without desktop GUI dependencies.

**Steps**
1. Initialize terminal-first app shell in Rust as a CLI executable (no Electron/Angular/browser runtime), keeping startup simple and adding optional `start.sh` wiring only for one-command startup.
2. Build dynamic recursive layout engine: default starts as left 1/3 + right (top 2/3, bottom 1/3), then supports unlimited visible pane splits (horizontal/vertical) from any focused pane, plus mouse drag resizing on any active split boundary.
3. Integrate terminal runtime: one PTY per pane via Rust PTY backend, terminal widget rendering per pane, default startup commands (`tree`, `nvim`, shell), and free command input in every pane.
4. Keep pane controls shortcut-only (no pane action menu): split horizontal/vertical, close pane, focus next/previous, reset, and quit.
5. Add left tree/explorer pane actions in TUI: vim-style navigation (`j`/`k`), click/Enter open behavior, directory traversal, and file-open action that launches `nvim -p <file>` in the same pane.
6. Add command visibility controls: show current running command in pane header/status and pane identity (`P<number> <cmd-prefix>`). Tabs in headers will be labeled with a `T` prefix (e.g. `T5`) while pane identifiers use `P`.
7. Add persistence: save/restore layout tree, focused window id, explorer root, and next window id across restarts; if persisted layout is missing explorer window `W1`, self-heal to default layout so `W1 tree` is visible on startup.
8. Add reset-layout action with dedicated shortcut and command (`${base_shortcut}+R` / `!reset`): restore default layout and persist reset state.
 9. Enforce input policy: app-level shortcuts must not collide with default Vim shortcuts; keep a dedicated reference file at `docs/neovim-shortcuts-reference.md` and only use approved non-colliding keymap (current: `${base_shortcut}+...` actions). Support split-boundary drag resize with mouse capture and split-ratio updates.
10. Package Linux CLI/TUI build and update docs in [README.md](../../README.md): prerequisites, run flow, terminal compatibility, and mouse-mode requirements.
11. Add broad tests for dynamic layout tree operations (split/remove/rect mapping), pane-id progression, command prefix naming, reset behavior, mouse boundary utilities, key helper parsing/encoding, explorer item/line builders, and state persistence helpers.

**Verification**
- Launch app in a terminal and confirm default 3-pane startup geometry + status bar.
- Split repeatedly from any pane and confirm each split creates a new visible pane.
- Verify titles use pane number + command prefix (`P<number> <cmd-prefix>`) and tab previews use `T` (e.g. `T5`).
- Confirm the default Output area shows two related views side-by-side (window `W5` and buffered log `W6`).
- Confirm approved shortcuts from `docs/neovim-shortcuts-reference.md` work (use `${base_shortcut}`, e.g. `${base_shortcut}+V`) and do not conflict with default Vim single-key motions/operators.
- In tree window, confirm `j`/`k` navigation, click/Enter open behavior, and file-open into `nvim -p` in window `W2`.
- Drag any split boundary with mouse and confirm live pane resize + PTY reflow.
- Drag any split boundary with mouse and confirm live pane resize + PTY reflow.
- Confirm terminal-native text selection and copy/paste context options still work when not resizing.
- Use reset layout (`${base_shortcut}+R` and `!reset`) and confirm default geometry restores and persists after restart.
- Restart app and confirm dynamic layout tree/focused pane/explorer root restore correctly.
- Run Linux packaging smoke test and verify PTY execution works after install.

**Decisions**
- Chose terminal-native TUI over Electron/Tauri so the editor remains fully terminal-first.
- Chose Rust PTY backend for real shell process handling and per-pane session control.
- Chose `ratatui` layout widgets over custom raw ANSI splitter logic to reduce risk for nested splits, tabs, and persistence.

**Progress Update (2026-03-04)**
- Implemented unlimited visible dynamic panes via recursive split tree.
- Added pane identity naming in headers (`P<number> <cmd-prefix>`).
- Added reset layout command/shortcut (`!reset` / `${base_shortcut}+R`).
- Standardized app shortcuts on the configured `base_shortcut` combinations to avoid Vim default shortcut collisions.
- Restored split-boundary drag resize via mouse events and dynamic split-ratio updates.
- Expanded method-level regression tests across app helper functions and persistence utilities.
- Added dedicated Neovim collision reference file: `docs/neovim-shortcuts-reference.md`.
- Added pane-embedded Neovim rendering/input in `P2` via VT parsing and PTY key forwarding.
- Removed pane action menu (`${base_shortcut}+M`) and kept shortcut-only pane controls.
- Added broader method-level tests for key encoding paths and helper edge cases.
- Added tree explorer scrolling bounds tracking for entries extending past terminal view height.

**Progress Update (2026-03-06)**
- Rewrote shortcut processing system to support full keycombo strings dynamically via `crossterm` modifiers parsing.
- App shortcuts and tree explorer navigation keys (`j`, `k`, `enter`, `esc`, etc.) are now fully configurable via `vimai.toml`.
- Updated `P2` default command to `nvim -p`.
- **Implemented Out-of-Process RPC Extension System**:
  - Extensions run in backgound processes, communicating with VIMAI via JSON-RPC 2.0 over standard I/O.
  - VIMAI exposes new config table `[extensions]` in `vimai.toml` to register executables (e.g. `test_ext = "python3 ext.py"`).
  - Main app loop broadcasts notifications (`on_key_press`, `on_pane_output`) strictly non-blocking.
  - Implemented initial Host handlers for extensions manipulating the UI: `vimai.pane.write`, `vimai.pane.split`, `vimai.show_status_message`.

**Extension System Plan (Out-of-Process RPC)**
- **Architecture**: Run extensions as separate background processes (like VSCode or Neovim RPC plugins). 
- **Protocol**: JSON-RPC 2.0 over standard input/output streams between the core Rust TUI app and extension processes.
- **Capability**: Allows extensions to be written in any language (Rust, Python, Node.js, etc.). Extensions can freely use their own REST API libraries (e.g., `reqwest` in Rust or `requests`/`aiohttp` in Python) natively in the background without freezing the main TUI thread.
- **Integration**: The app will broadcast UI events (keys, mouse, pane focus) as JSON-RPC notifications and handle incoming JSON-RPC commands from extensions (e.g., `create_pane`, `write_pane_input`).
- **Placement Rule**: All extension implementations, including out-of-process extensions in Python or other languages, must be created under `extensions/` only.

**Neovim Full Compatibility Guarantee**
To ensure Neovim runs natively and flawlessly inside VIMAI, the app must serve strictly as a transparent PTY host. It must never intercept, restrict, or interfere with:
1. **Pure Lua/Vimscript Plugins**: Immediate compatibility with plugin managers (lazy.nvim, packer) downloading to `~/.local/share/nvim/site/pack` and running natively.
2. **Heavy Extensions (LSPs, Telescope, Treesitter)** requiring external system dependencies:
   - **LSP Servers (Code Autocomplete)**: Must allow Neovim to freely spawn background language servers (Node.js, pip/Python, Go, etc.).
   - **Treesitter (Syntax Highlighting)**: Must allow Neovim to invoke system C compilers (`gcc` or `clang`) to compile syntax parsers on the fly.
   - **Telescope (Fuzzy Finding)**: Must allow Neovim to execute OS-level search binaries like `ripgrep` (`rg`) and `fd`.
All shell environments, default terminal behaviors, and PTY processes must run as transparently as they would in Kitty, Alacritty, or GNOME Terminal, fully preserving the user's host environment and Neovim ecosystem.

**Tabbed Panes Implementation Plan**
- Update LayoutNode: Change Leaf to TabGroup { active: usize, panes: Vec<u32> } or add a new TabGroup variant.
- Add New Commands and Settings: Update vimai.toml with shortcuts like new_tab, next_tab, previous_tab. Update src/config.rs to parse them.
- Update Layout Mutations: Introduce add_tab(pane_id, target_group), and update close pane to remove the active tab vs removing the group.
-- Update Rendering: Add a tab bar rendering step (e.g. [ T1 tree ] [ T2 idle ]) to ratatui layout logic.
- Persistence: Update PersistedState to correctly serialize and deserialize tab arrays and active indices.
