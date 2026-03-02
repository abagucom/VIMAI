## Plan: TypeScript Terminal IDE MVP

You want Linux-first, VS Code-like behavior, embedded terminals, mouse-resizable panes, right-click pane actions, file/folder creation from the left sidebar in user-selected directories, and MVP plus persistence/tabs. Based on your constraints, the best fit is `Electron + Angular + TypeScript` with `xterm.js` for terminal UI, `node-pty` for real shell processes, and a dock/pane library (`FlexLayout` or `GoldenLayout`) for split/resize/hide/tab behavior. This stack gives the fastest path to your exact UX in TypeScript, while keeping command execution fully user-controlled per pane. Your current repo is `screen`-based ([start.sh](start.sh), [install.sh](install.sh), [README.md](README.md)), so this plan treats those scripts as bootstrap legacy and introduces a new desktop app structure.

**Steps**
1. Initialize app shell with Electron + Angular + TypeScript in a new app directory, keep current scripts untouched, and add launch wiring from [start.sh](start.sh) only if you want one-command startup.
2. Build pane layout engine: 1/3 left + 2/3 right, right side split 2/3 top + 1/3 bottom, global bottom status bar, mouse drag resize, pane hide/show, and tab containers.
3. Integrate terminal runtime: one PTY per pane via `node-pty`, `xterm.js` renderer, default startup commands (`tree` left, `vim`/`nvim` top-right, idle bottom-right), plus stop/kill and free command input in every pane.
4. Add pane title context menu (right click): hide pane, split horizontal, split vertical, duplicate current pane terminal on split, and focus management after split/hide.
5. Add left sidebar file explorer actions: directory picker to set working root, create file/create folder actions, and refresh behavior so users can create items in any selected directory.
6. Add command visibility controls: always show current running command in pane header/status, plus toggle for compact mode; ensure user can override/stop default commands.
7. Add persistence and tabs: save/restore layout tree, pane visibility, tabs, selected directory, and per-pane last command/session metadata across restarts.
8. Package Linux build and update docs: install prerequisites and run flow in [README.md](README.md), keep old `screen` mode documented as optional fallback.

**Verification**
- Launch app and confirm default 3-pane geometry + status bar exactly matches your proportions.
- Mouse-resize each boundary and validate live terminal reflow.
- Right-click each pane title and validate hide/split H/V/duplicate behavior.
- Choose a directory from the left sidebar, create a folder and file there, and verify they appear immediately in the tree.
- Kill `tree` in left pane and run arbitrary command (`htop`, `python`, etc.) successfully.
- Restart app and confirm layout/tabs/visibility restore.
- Restart app and confirm selected directory plus file explorer state restore correctly.
- Run Linux packaging smoke test (`AppImage` or distro package) and verify PTY execution works after install.

**Decisions**
- Chose `Electron` over `Tauri` for faster TypeScript-first delivery and mature `node-pty` integration.
- Chose embedded terminals over external terminal windows to satisfy pane-level right-click UX and split/duplicate behavior.
- Chose pane-layout library approach over custom splitter implementation to reduce risk for persistence, tabs, and nested splits.
