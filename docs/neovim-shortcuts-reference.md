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

 - Use the configured `base_shortcut` (default: ${base_shortcut}) combinations for app-level actions:

- `${base_shortcut}+V` split vertical
- `${base_shortcut}+S` split horizontal
- `${base_shortcut}+L` increase focused pane width by 5%
- `${base_shortcut}+H` decrease focused pane width by 5%
- `${base_shortcut}+N` focus next panel (`NAV -> sidebar -> content panes`)
- `${base_shortcut}+P` focus previous panel (`content panes -> sidebar -> NAV`)
- `${base_shortcut}+W` close focused pane
- `${base_shortcut}+R` reset layout
- `${base_shortcut}+M` shortcuts help overlay
- `${base_shortcut}+Q` quit app

## Explorer pane behavior

When the explorer sidebar is active (bundled config default):

- `j` / `k` / `Up` / `Down` move selection
- `Enter` opens the selected directory or file in the configured target pane
- `Right` expands the selected directory without rebasing, or opens the selected file in the target pane without focusing it
- `l` behaves like `Right`
- `Esc` / `Left` moves to the parent directory
- `o` shows the explorer external-open prompt
- `o` then `f` browses from the configured parent dir and adds the selected external file under `External`, then opens it in the editor
- `o` then `d` browses from the configured parent dir and adds the selected external dir under `External`
- `o` then `w` opens the workspace picker from explorer
- `n` then `d` starts new dir creation
- `n` then `f` starts new file creation
- `r` removes the selected external file or dir from the `External` section
- While creating: type the name, `Enter` creates, `Esc` cancels
- Moving over a file previews it in the editor pane without adding it to open editors
- Opening a file adds it to open editors and runs `commands.pane2_right_top` there, which defaults to `${managed_neovim_command}`
- External dirs appear under the `External` section and can be expanded/collapsed without rebasing the workspace root

## Config format

- Shortcut entries in `vimai.toml` accept arrays, for example `tree_down = ["j", "down"]`
- Explorer-specific bindings live under `[explorer.shortcuts]`
- Multi-step chords are written as space-separated combos, for example `focus_next = ["ctrl+k ctrl+right"]`
- Nav pane bindings are configurable via `nav_up`, `nav_down`, and `nav_open`

## Mouse context menu

- Right-click uses your terminal/system-provided context menu.
- Native terminal text selection works without holding `Shift`.
- App-level mouse drag-resize is disabled.

## Rule

Any new app shortcut must be checked against this file before implementation.
