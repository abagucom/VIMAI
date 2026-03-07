# Neovim Shortcut Reference (Collision Avoidance)

This file defines default Neovim keyspaces we avoid intercepting at the app layer, and the approved app keymap.

## Avoid intercepting (default Neovim)

- Single keys in Normal mode: `h j k l w b e 0 $ gg G d c y p u x o O i a A I` and many others
- Common window/navigation keys: `Ctrl+w` combinations
- Paging/search/editing keys: `Ctrl+u`, `Ctrl+d`, `Ctrl+f`, `Ctrl+b`, `/`, `?`, `n`, `N`, `:`
- Insert/completion/control keys commonly used by plugins

## Prefixes reviewed

- `tmux` default prefix `Ctrl+b` collides with Neovim paging (`Ctrl+b`)
- `screen` default prefix `Ctrl+a` collides with Neovim line-start (`Ctrl+a`)
- `zellij` default prefix `Ctrl+g` collides with Neovim file info (`Ctrl+g`)

## Approved app keymap (non-colliding with default Neovim)

Use **Alt+Shift** combinations for app-level actions:

- `Alt+Shift+V` split vertical
- `Alt+Shift+S` split horizontal
- `Alt+Shift+L` increase focused pane width by 5%
- `Alt+Shift+H` decrease focused pane width by 5%
- `Alt+Shift+N` focus next pane
- `Alt+Shift+P` focus previous pane
- `Alt+Shift+W` close focused pane
- `Alt+Shift+R` reset layout
- `Alt+Shift+?` shortcuts help overlay
- `Alt+Shift+Q` quit app

## Tree pane behavior

When pane command is `tree` (left pane default):

- `j` / `k` / `Up` / `Down` move selection
- `Enter` / `Right` opens selected item
- `Esc` / `Left` moves to the parent directory
- `n` then `d` starts new directory creation
- `n` then `f` starts new file creation
- While creating: type the name, `Enter` creates, `Esc` cancels
- Opening a file runs `nvim -p <file>` in `P2`

## Config format

- Shortcut entries in `vimai.toml` accept arrays, for example `tree_down = ["j", "down"]`
- Multi-step chords are written as space-separated combos, for example `focus_next = ["ctrl+k ctrl+right"]`
- Nav pane bindings are configurable via `nav_up`, `nav_down`, and `nav_open`

## Mouse context menu

- Right-click uses your terminal/system-provided context menu.
- Native terminal text selection works without holding `Shift`.
- App-level mouse drag-resize is disabled.

## Rule

Any new app shortcut must be checked against this file before implementation.
