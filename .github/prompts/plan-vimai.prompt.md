## Plan: Rust Terminal IDE MVP (Terminal-First)

You want Linux-first, terminal-native behavior with VS Code-like pane conventions, mouse-resizable splits, right-click pane actions, file/folder creation in user-selected directories, and MVP plus persistence/tabs. Based on your constraints, the best fit is a pure terminal UI (TUI) in Rust using `ratatui` + `crossterm` for rendering/layout/input and a Rust PTY backend (`portable-pty`) for real shell processes per pane. This keeps everything inside the terminal emulator (Kitty/Alacritty/GNOME Terminal/Tmux-compatible) without desktop GUI dependencies.

**Steps**
1. Initialize terminal-first app shell in Rust as a CLI executable (no Electron/Angular/browser runtime), keeping startup simple and adding optional `start.sh` wiring only for one-command startup.
2. Build TUI pane layout engine: left 1/3 + right 2/3, right side split top 2/3 + bottom 1/3, bottom status bar, mouse drag resize in terminal mouse mode, pane hide/show, and tab containers.
3. Integrate terminal runtime: one PTY per pane via Rust PTY backend, terminal widget rendering per pane, default startup commands (`tree` left, `nvim` top-right, idle bottom-right), plus stop/kill and free command input in every pane.
4. Add pane title/context actions via terminal-native right-click menu and keyboard fallback: hide pane, close shell, close app, split horizontal, split vertical, duplicate current pane terminal on split, and focus management after split/hide/close.
5. Add left explorer pane actions in TUI: set working root (path selector/input), create file/create folder, and refresh behavior so users can create items in any selected directory.
6. Add command visibility controls: always show current running command in pane header/status, plus compact mode toggle; ensure user can override/stop default commands.
7. Add persistence and tabs: save/restore layout tree, pane visibility, tabs, selected directory, and per-pane last command/session metadata across restarts; include per-tab close (`×` text glyph) and confirmation before closing when multiple shells are active.
8. Add reset-layout action as a terminal command/palette action and keybinding (not native desktop menu): restore default pane geometry/visibility and persist reset state.
9. Whenever layout behavior is ambiguous, default to VS Code-like interaction conventions adapted to terminal constraints.
10. Package Linux CLI/TUI build and update docs in [README.md](../../README.md): prerequisites, run flow, terminal compatibility, and mouse-mode requirements.
11. Add comprehensive tests: verify each and every method in Rust modules has matching coverage in Rust tests (`*_test.rs` or `#[cfg(test)]` unit tests).

**Verification**
- Launch app in a terminal and confirm default 3-pane geometry + status bar exactly matches your proportions.
- Mouse-resize each split boundary and validate live PTY reflow in panes.
- Right-click each pane title and validate hide/close shell/close app/split H/V/duplicate behavior (and keyboard fallback parity).
- In any pane with multiple shells, close from context menu and tab `×` and confirm close prompt appears.
- Choose a directory from the explorer pane, create a folder and file there, and verify immediate tree refresh.
- Kill `tree` in left pane and run arbitrary command (`htop`, `python`, etc.) successfully.
- Restart app and confirm layout/tabs/visibility/session metadata restore.
- Use reset layout command and confirm default pane geometry/visibility is restored and persists after restart.
- Restart app and confirm selected directory plus explorer state restore correctly.
- Run Linux packaging smoke test and verify PTY execution works after install.

**Decisions**
- Chose terminal-native TUI over Electron/Tauri so the editor remains fully terminal-first.
- Chose Rust PTY backend for real shell process handling and per-pane session control.
- Chose `ratatui` layout widgets over custom raw ANSI splitter logic to reduce risk for nested splits, tabs, and persistence.

**Progress Update (2026-03-03)**
- Completed explorer keyboard navigation in left pane: `j`/`k` move selection, `Enter` opens selected directory, `Backspace` goes to parent directory.
- Updated runtime behavior so `j`/`k` continue resizing top split when a right-side pane is focused.
- Updated docs and tests for explorer navigation behavior.
