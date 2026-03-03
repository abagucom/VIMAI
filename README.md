# VIMAI

This repo now contains two ways to run VIMAI:

1. **Desktop IDE prototype (recommended):** Electron + Angular + TypeScript app at the repository root

## Desktop IDE prototype

### Prerequisites (Linux)

- Node.js 20+
- `make`
- `gcc-c++`
- `tree`
- `vim` or `neovim`

Install runtime tools if needed:

```bash
sudo dnf install make gcc-c++ tree vim-enhanced neovim
```

### First-time install (Linux)

Run the setup script to install system dependencies and npm packages:

```bash
./scripts/install.sh
# or
npm run setup
```

### Run

```bash
npm install
npm run dev
```

`npm run dev` now hot-reloads renderer changes and auto-restarts Electron when `electron/main.ts` or `electron/preload.ts` changes.

### Build

```bash
npm run build
```

## Features implemented in desktop prototype

- Default 3-pane layout (left 1/3, right side split top 2/3 + bottom 1/3)
- Mouse-resizable splitters
- Right-click pane header menu: split vertical, split horizontal, hide
- Bottom full-width status bar with hidden-pane restore buttons
- Native View menu (File/Edit/View) reset action to restore default pane layout
- Embedded terminals with default commands:
	- left: live `tree`
	- top-right: `nvim || vim`
	- bottom-right: idle shell
- Per-pane command bar: run, stop (Ctrl+C), show/hide last command
- Left sidebar directory picker + create folder/file actions
- Persistent layout/panes/tabs/selected-directory state via `localStorage`
