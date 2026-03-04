## Plan: Rust Terminal IDE MVP (Terminal-First, Dynamic Panes)

You want Linux-first, terminal-native behavior with VS Code-like pane conventions, mouse-resizable splits, right-click pane actions, file/folder creation in user-selected directories, unlimited visible dynamic panes, and persistence. The best fit is a pure terminal UI (TUI) in Rust using `ratatui` + `crossterm` for rendering/layout/input and a Rust PTY backend (`portable-pty`) for real shell processes per pane. This keeps everything inside the terminal emulator (Kitty/Alacritty/GNOME Terminal/Tmux-compatible) without desktop GUI dependencies.

**Steps**
1. Initialize terminal-first app shell in Rust as a CLI executable (no Electron/Angular/browser runtime), keeping startup simple and adding optional `start.sh` wiring only for one-command startup.
2. Build dynamic recursive layout engine: default starts as left 1/3 + right (top 2/3, bottom 1/3), then supports unlimited visible pane splits (horizontal/vertical) from any focused pane, plus mouse drag resizing on any active split boundary.
3. Integrate terminal runtime: one PTY per pane via Rust PTY backend, terminal widget rendering per pane, default startup commands (`tree`, `nvim`, shell), and free command input in every pane.
4. Add pane title/context actions via terminal-native right-click menu and keyboard fallback: split horizontal, split vertical, close pane, close app, and focus management after split/close.
5. Add left tree/explorer pane actions in TUI: vim-style navigation (`j`/`k`), click/Enter open behavior, directory traversal, and file-open action that launches `nvim -p <file>` in the same pane.
6. Add command visibility controls: show current running command in pane header/status and pane identity (`P<number> <cmd-prefix>`), plus compact mode toggle (compact mode shows only the most recent pane output lines).
7. Add persistence: save/restore layout tree, focused pane id, explorer root, compact mode, and next pane id across restarts; if persisted layout is missing explorer pane `P1`, self-heal to default layout so `P1 tree` is visible on startup.
8. Add reset-layout action with dedicated shortcut and command (`F10` / `!reset`): restore default layout and persist reset state.
9. Enforce input policy: app-level shortcuts must not collide with default Vim shortcuts; keep a dedicated reference file at `docs/neovim-shortcuts-reference.md` and only use approved non-colliding keymap (current: `Alt+Shift+...` actions). Also support terminal-native mouse text selection/copy-paste by passing through `Shift+mouse` interactions.
10. Package Linux CLI/TUI build and update docs in [README.md](../../README.md): prerequisites, run flow, terminal compatibility, and mouse-mode requirements.
11. Add tests for dynamic layout tree operations (split/remove/rect mapping), pane-id progression, command prefix naming, and reset behavior.

**Verification**
- Launch app in a terminal and confirm default 3-pane startup geometry + status bar.
- Split repeatedly from any pane and confirm each split creates a new visible pane.
- Verify titles use pane number + command prefix (`P<number> <cmd-prefix>`).
- Confirm approved shortcuts from `docs/neovim-shortcuts-reference.md` work (`Alt+Shift+V/H/N/P/W/I/M/Z/R/:/?/Q`) and do not conflict with default Vim single-key motions/operators.
- In tree pane, confirm `j`/`k` navigation, click/Enter open behavior, and file-open into `nvim -p` in the same pane.
- Drag any split boundary with mouse and confirm live pane resize + PTY reflow.
- Hold `Shift` and use mouse drag/right-click to confirm terminal-native text selection and copy/paste context options still work.
- Use reset layout (`F10` and `!reset`) and confirm default geometry restores and persists after restart.
- Restart app and confirm dynamic layout tree/focused pane/compact mode/explorer root restore correctly.
- Run Linux packaging smoke test and verify PTY execution works after install.

**Decisions**
- Chose terminal-native TUI over Electron/Tauri so the editor remains fully terminal-first.
- Chose Rust PTY backend for real shell process handling and per-pane session control.
- Chose `ratatui` layout widgets over custom raw ANSI splitter logic to reduce risk for nested splits, tabs, and persistence.

**Progress Update (2026-03-04)**
- Implemented unlimited visible dynamic panes via recursive split tree.
- Added pane identity naming in headers (`P<number> <cmd-prefix>`).
- Added reset layout command/shortcut (`!reset` / `F10`).
- Moved app shortcuts to function keys to avoid Vim default shortcut collisions.
- Added dynamic split-boundary mouse drag resize support and shortcuts help overlay (invoked via `Alt+Shift+?`).
- Added dedicated Neovim collision reference file: `docs/neovim-shortcuts-reference.md`.
