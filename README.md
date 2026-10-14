# VIMAI

VIMAI is a TypeScript terminal-first IDE prototype. The current runtime, plugin system, tests, and build pipeline are all Node.js based.

## Prerequisites & Installation

To run and develop VIMAI, you will need the following tools installed on your system:

1. **Node.js & npm**
   - Required for running the IDE and managing dependencies.
   - Install from: [Node.js Downloads](https://nodejs.org/en/download/)

2. **Neovim**
   - The core editor engine behind the IDE.
   - Install instructions: [Neovim Installation Guide](https://neovim.io/doc/install/)

3. **Tree-sitter CLI**
   - Required by `nvim-treesitter` to compile language parsers.
   - Install globally via npm:
     ```bash
     npm install -g tree-sitter-cli
     ```
   - More info: [Tree-sitter Setup](https://tree-sitter.github.io/tree-sitter/creating-parsers#installation)

4. **Git**
   - Required for version control features and cloning Neovim plugins.
   - Install from: [Git Downloads](https://git-scm.com/downloads)

5. **Python 3**
   - Required for building some native node modules and out-of-process plugins.
   - Install from: [Python Downloads](https://www.python.org/downloads/)

6. **C/C++ Compiler (`gcc-c++` or `build-essential`) & `make`**
   - Required for compiling native dependencies and Tree-sitter parsers.
   - Install via your system's package manager (e.g., `sudo apt install build-essential` or `sudo dnf install gcc-c++ make`).

7. **util-linux & unzip** (Linux only)
   - Required by the setup scripts and Neovim package managers.
   - Install via your system's package manager.

### Package Manager Commands (Linux)

Install dependencies on Fedora:

```bash
sudo dnf install make gcc-c++ python3 neovim git nodejs npm util-linux unzip
```

Install dependencies on Debian / Ubuntu:

```bash
sudo apt-get update && sudo apt-get install -y build-essential python3 make neovim git nodejs npm util-linux unzip
```

Or run the automated setup installer:

```bash
./scripts/install.sh
```

## First-time setup

```bash
./scripts/install.sh
```

## Development

Install workspace dependencies:

```bash
npm install
```

Run the app from TypeScript sources with direct terminal input and automatic restart on watched source, runtime, and root config file changes. Each cycle runs lint first, then tests, then launches the app, and the watcher exits as soon as that command chain ends:

```bash
npm run dev
```

Run the TypeScript entrypoint once without the watcher:

```bash
npm run dev:run
```

The watcher forwards stdin directly to the app, so Vim-style navigation keys continue to work normally.
Nodemon also needs an explicit extension list in this setup because it is executing `npm run dev:check`; without that, it falls back to `js,mjs,cjs,json` and misses `.ts` and `.lua` edits.

Build the compiled output:

```bash
npm run build
```

Build and launch the compiled app:

```bash
npm start
```

## Container run with Podman

Use the helper script from the repo root:

```bash
./scripts/podman.sh build
./scripts/podman.sh run
```

For live development against your local checkout:

```bash
./scripts/podman.sh dev-setup
./scripts/podman.sh dev
```

The helper uses fixed container names with `--replace`, so rerunning it replaces the previous container instead of accumulating stale ones. Its `build` command also removes the previous image ID when it is no longer in use and prunes dangling VIMAI images after each rebuild.

If you want the raw Podman commands, build the image from the repo root:

```bash
PREVIOUS_IMAGE_ID="$(podman images --noheading --quiet vimai | head -n 1)"
podman build --label io.vimai.managed=true -t vimai .
NEXT_IMAGE_ID="$(podman images --noheading --quiet vimai | head -n 1)"
if [ -n "$PREVIOUS_IMAGE_ID" ] && [ "$PREVIOUS_IMAGE_ID" != "$NEXT_IMAGE_ID" ]; then podman image rm "$PREVIOUS_IMAGE_ID" || true; fi
podman image prune -f --filter label=io.vimai.managed=true
```

The checked-in `env.dev` sets `VIMAI_AICODER_ENDPOINT=http://127.0.0.1:11434/api/generate`, and `vimai.toml` reads that value. The Podman commands below use `--network=host`, so the container keeps talking to your host Ollama instead of trying to start one inside the image.

Run the app with an interactive terminal:

```bash
podman run --rm -it --replace --name vimai-app --network=host vimai
```

If you want to force the startup command explicitly instead of using the image default:

```bash
podman run --rm -it --replace --name vimai-app --network=host vimai npm start
```

### Bind-mounted dev run

Use a bind mount for the repo and a named volume for container-managed dependencies. Populate the volume from the existing lockfile once:

```bash
podman run --rm -it --replace --name vimai-dev-setup --network=host \
	--mount type=bind,src="$(pwd)",target=/workspace,Z \
	--mount type=volume,src=vimai-node_modules,target=/workspace/node_modules \
	--mount type=volume,src=vimai-runtime,target=/workspace/.vimai \
	vimai npm ci
```

Then start the watch mode against the mounted source tree:

```bash
podman run --rm -it --replace --name vimai-dev --network=host \
	--mount type=bind,src="$(pwd)",target=/workspace,Z \
	--mount type=volume,src=vimai-node_modules,target=/workspace/node_modules \
	--mount type=volume,src=vimai-runtime,target=/workspace/.vimai \
	vimai npm run dev
```

If you want to point the container at a different host-side Ollama endpoint, change `VIMAI_AICODER_ENDPOINT` in `env.dev` before starting the container.

## Validation

Run the TypeScript checks:

```bash
npm run lint
```

Run the test suite:

```bash
npm test
```

Run the full verification flow used during migration work:

```bash
npm run lint && npm test
```

## Config (`vimai.toml`)

VIMAI reads the repo-local `vimai.toml` file on startup. This repository already ships one in the project root; edit it to change startup commands, shortcuts, explorer behavior, and the managed Neovim IDE stack used by the editor pane.

```toml
[commands]
pane1_left = "explorer"
pane2_right_top = "${managed_neovim_command}"
pane3_right_bottom = ""
sidebar_default = "explorer"
output_default = "explorer"

[shortcuts]
split_vertical = ["${base_shortcut}+v"]
split_horizontal = ["${base_shortcut}+s"]
new_tab = ["${base_shortcut}+t"]
focus_next = ["${base_shortcut}+n"]
focus_previous = ["${base_shortcut}+p"]
close_pane = ["${base_shortcut}+w"]
reset_layout = ["${base_shortcut}+r"]
resize_width_increase = ["${base_shortcut}+l"]
resize_width_decrease = ["${base_shortcut}+h"]
resize_height_increase = ["${base_shortcut}+k"]
resize_height_decrease = ["${base_shortcut}+j"]
quit = ["${base_shortcut}+q"]
help = ["${base_shortcut}+m"]
nav_up = ["k", "up"]
nav_down = ["j", "down"]
nav_page_up = ["ctrl+b", "pageup"]
nav_page_down = ["ctrl+f", "pagedown"]
nav_open = ["enter", "right"]
nav_left = ["h", "left"]
nav_right = ["l", "right"]
file_search_popup = ["${base_shortcut}+e"]
log_clear = ["gg d G", "d G", ": % d"]
log_top = ["g g"]
log_bottom = ["G"]
output_open = ["enter"]

[explorer.shortcuts]
tree_up = ["k", "up"]
tree_down = ["j", "down"]
tree_open = ["l"]
tree_toggle = [" "]
tree_parent = ["esc", "left", "backspace"]
tree_create_dir_prefix = ["n"]
tree_create_dir = ["d"]
tree_create_file = ["f"]

[state]
load_state_file = false

[workspace]
base_path = ".."

[neovim]
enabled = true
app_name = "vimai"
base_command = "nvim -p"
auto_install = true
format_on_save = true

[[neovim.languages]]
id = "javascript"
preset = "javascript"

[[neovim.languages]]
id = "typescript"
preset = "typescript"

[aicoder]
endpoint = "${env:VIMAI_AICODER_ENDPOINT:-http://127.0.0.1:11434/api/generate}"
model = "qwen3.5:9b"

[plugins]

```

The managed Neovim runtime is generated under `.vimai/nvim/{config,data,state,cache}/` inside the current VIMAI workspace and bootstraps `lazy.nvim`, `mason.nvim`, `nvim-lspconfig`, `nvim-cmp`, `LuaSnip`, `none-ls.nvim`, `none-ls-extras.nvim`, `nvim-dap`, and Treesitter inside the configured `NVIM_APPNAME` profile. The default profile installs a JS/TS IDE stack with `vtsls`, `eslint`, `prettierd`, `eslint_d`, and `js-debug-adapter`. If the debug adapter is still installing, startup stays silent and DAP wiring is skipped until the executable becomes available.

To add another language, add another `[[neovim.languages]]` block. If the Mason package name differs from the LSP or formatter name, add the exact package to either `mason_packages` on that language block or `extra_mason_packages` under `[neovim]`.

```toml
[[neovim.languages]]
id = "lua"
treesitter = ["lua"]
lsp_servers = ["lua_ls"]
formatters = ["stylua"]
mason_packages = ["lua-language-server", "stylua"]

[neovim.lsp_settings.lua_ls]
settings = { Lua = { diagnostics = { globals = ["vim"] } } }
```

Each shortcut entry accepts one or more bindings, so you can assign both Vim-style keys and arrow keys to the same action. Bindings can be either single combos like `ctrl+\\` or multi-step chords like `ctrl+k ctrl+right`.

Set `state.load_state_file = false` to start with a fresh layout on every launch and skip reading or writing `.vimai-state.json`.

All plugins must be created under the `plugins/` directory only, including out-of-process plugins written in Python or other languages.

## Plugins

Built-in sidebar plugins are implemented in TypeScript under `plugins/` and discovered at runtime by the core app. The code under `src/` no longer imports builtin plugin classes directly, so missing or broken plugins degrade functionality instead of breaking startup. Out-of-process plugins are still started from the `[plugins]` table in `vimai.toml`.

The built-in `aicoder` sidebar acts like a local copilot front-end for the Ollama endpoint. It also supports command-style tool actions inside the sidebar:

- `/create path :: content` creates a file. Use escaped `\n` for multi-line content.
- `/modify path :: find :: replace` performs one exact replacement in a file. Use escaped `\n` for multi-line text.
- `/clear` clears the aicoder transcript.

The aicoder runtime now honors the `vimai.toml` aicoder settings for endpoint, model, token count, attach shortcut, refresh shortcut, history summary thresholds, and default raw/parsed output mode.

## Verification checklist

- Launch app and confirm the default six-region startup geometry: nav, sidebar, editor target, secondary terminal, output, and buffered logs:
	- `npm run dev`
- Split focused panes repeatedly (use the configured `base_shortcut`, default `${base_shortcut}`, e.g. `${base_shortcut}+V` / `${base_shortcut}+S`) and confirm each split creates a new visible pane.
- Press `${base_shortcut}+M` and confirm shortcuts overlay appears/closes.
- Confirm pane titles show pane number and command prefix (example: `P7 nvim`).
- Restart app and confirm focused pane, layout tree, compact mode, and explorer root persist.
- Press `${base_shortcut}+R` to reset layout and confirm the default reserved layout returns.

## Terminal compatibility

- Linux terminal emulators with mouse support (GNOME Terminal, Kitty, Alacritty, WezTerm, tmux-compatible sessions)
- Mouse mode must be enabled by your terminal (the app enables terminal mouse capture while running)

## Current MVP behavior

- Terminal UI with a bottom status bar and fully dynamic visible panes
- Default startup layout: left sidebar column split into navigation + active sidebar, with the content area split into editor target, secondary terminal, output, and buffered logs
- Default output area: dedicated output and buffered-log panes are restored on startup alongside the editor and secondary terminal panes
- Sidebar plugins: explorer, search, git, and aicoder
- If persisted layout is missing explorer window `W1`, startup self-heals to the default layout so the explorer pane is visible.
- The editor pane uses `commands.pane2_right_top`, which defaults to `${managed_neovim_command}` and resolves to `NVIM_APPNAME=<app_name> nvim -p`.
- The managed Neovim profile is regenerated at startup from the checked-in Lua runtime and current `vimai.toml` language/tool settings.
- Unlimited visible panes via recursive splitting (no fixed pane count)
- Keyboard controls:
	- `${base_shortcut}+V` split focused pane vertically
	- `${base_shortcut}+S` split focused pane horizontally
	- `${base_shortcut}+L` increase focused pane width by 5%
	- `${base_shortcut}+H` decrease focused pane width by 5%
	- `${base_shortcut}+N` focus next panel, including NAV and the active sidebar
	- `${base_shortcut}+P` focus previous panel, including NAV and the active sidebar
	- `${base_shortcut}+W` close focused pane (except last pane)
	- `${base_shortcut}+R` reset layout to the default reserved-pane structure
	- `${base_shortcut}+M` toggle shortcuts help overlay
	- `${base_shortcut}+Q` quit app
- Shortcut policy is documented in [docs/neovim-shortcuts-reference.md](docs/neovim-shortcuts-reference.md) and avoids default Neovim keyspace collisions.
- Explorer behavior:
	- `j` / `k` and arrow keys move selection
	- `n` then `d` starts directory creation; `n` then `f` starts file creation
	- `Esc` / `Left` goes to the parent directory
	- `Enter` opens or toggles the selected entry; `Right` previews files in the editor pane without moving focus
- Git behavior:
	- `j` / `k` and arrow keys move between actions and changed files
	- `Enter` runs the selected action or toggles stage/unstage for the selected file
	- `Right` / `o` opens the selected changed file in the editor pane
	- `d` toggles inline diff preview
	- fetch, pull, push, stage-all, unstage-all, commit, tracked commit, full commit, clone, clone --recursive, branch creation, branch search, undo, revert, and fetch-and-merge flows are available from the sidebar
- Window title format: `W<id> <cmd-prefix> | cmd:<last-command>`
- Tab labels in pane headers use a `T` prefix while window identifiers in status and commands use `W`.
- Layout tree, focused pane, and explorer root persist between runs in `.vimai-state.json` when `state.load_state_file = true`
- aicoder sidebar behavior:
	- attached files are embedded into the next text request from the workspace only
	- attach and model refresh shortcuts come from `vimai.toml`
	- history responses are mirrored into the history sidebar and summarized once the configured context threshold is crossed
	- `/read`, `/fetch`, `/run`, `/create`, and `/modify` execute locally, then send a structured tool

## Tests

- `tests/app.test.ts` covers app-level helpers and startup defaults.
- `tests/core/*.test.ts` covers layout, state, PTY, Neovim, config, plugin host, and workflow helpers.
- `tests/plugins/**/*.test.ts` covers explorer, search, git, output, history memory, and aicoder plugin behavior.
