# VIMAI

This repo now contains two ways to run VIMAI:

1. **Desktop IDE prototype (recommended):** Electron + Angular + TypeScript app in [app](app)
2. **Legacy terminal layout script:** GNU Screen setup via [start.sh](start.sh)

## Desktop IDE prototype

### Prerequisites (Linux)

- Node.js 20+
- `tree`
- `vim` or `neovim`

Install runtime tools if needed:

```bash
sudo dnf install tree vim-enhanced neovim
```

### Run

```bash
cd app
npm install
npm run dev
```

### Build

```bash
cd app
npm run build
```

## Features implemented in desktop prototype

- Default 3-pane layout (left 1/3, right side split top 2/3 + bottom 1/3)
- Mouse-resizable splitters
- Right-click pane header menu: split vertical, split horizontal, hide
- Bottom full-width status bar with hidden-pane restore buttons
- Embedded terminals with default commands:
	- left: live `tree`
	- top-right: `nvim || vim`
	- bottom-right: idle shell
- Per-pane command bar: run, stop (Ctrl+C), show/hide last command
- Left sidebar directory picker + create folder/file actions
- Persistent layout/panes/tabs/selected-directory state via `localStorage`

## Legacy Screen mode

```bash
chmod +x install.sh
./install.sh

chmod +x start.sh
screen -S vimai -X quit
./start.sh
```

To stop:

```bash
screen -X quit
```