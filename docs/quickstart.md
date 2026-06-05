# Quickstart

This page gets you from install to a useful first vimai session.

## Install

Vimai is distributed as an npm package:

```bash
npm install -g --ignore-scripts @earendil-works/vimai-coding-agent
```

`--ignore-scripts` disables dependency lifecycle scripts during install. Vimai does not require install scripts for normal npm installs.

### Uninstall

Use the package manager that installed vimai. The curl installer uses npm globally, so curl and npm installs are removed with npm:

```bash
# curl installer or npm install -g
npm uninstall -g @earendil-works/vimai-coding-agent

# pnpm
pnpm remove -g @earendil-works/vimai-coding-agent

# Yarn
yarn global remove @earendil-works/vimai-coding-agent

# Bun
bun uninstall -g @earendil-works/vimai-coding-agent
```

Uninstalling vimai leaves settings, credentials, sessions, and installed vimai packages in `~/.vimai/agent/`.

Then start vimai in the project directory you want it to work on:

```bash
cd /path/to/project
vimai
```

## Authenticate

Vimai can use subscription providers through `/login`, or API-key providers through environment variables or the auth file.

### Option 1: subscription login

Start vimai and run:

```text
/login
```

Then select a provider. Built-in subscription logins include Claude Pro/Max, ChatGPT Plus/Pro (Codex), and GitHub Copilot.

### Option 2: API key

Set an API key before launching vimai:

```bash
export ANTHROPIC_API_KEY=sk-ant-...
vimai
```

You can also run `/login` and select an API-key provider to store the key in `~/.vimai/agent/auth.json`.

See [Providers](providers.md) for all supported providers, environment variables, and cloud-provider setup.

## First session

Once vimai starts, type a request and press Enter:

```text
Summarize this repository and tell me how to run its checks.
```

By default, vimai gives the model four tools:

- `read` - read files
- `write` - create or overwrite files
- `edit` - patch files
- `bash` - run shell commands

Additional built-in read-only tools (`grep`, `find`, `ls`) are available through tool options. Vimai runs in your current working directory and can modify files there. Use git or another checkpointing workflow if you want easy rollback.

## Give vimai project instructions

Vimai loads context files at startup. Add an `AGENTS.md` file to tell it how to work in a project:

```markdown
# Project Instructions

- Run `npm run check` after code changes.
- Do not run production migrations locally.
- Keep responses concise.
```

Vimai loads:

- `~/.vimai/agent/AGENTS.md` for global instructions
- `AGENTS.md` or `CLAUDE.md` from parent directories and the current directory

Restart vimai, or run `/reload`, after changing context files.

## Common things to try

### Reference files

Type `@` in the editor to fuzzy-search files, or pass files on the command line:

```bash
vimai @README.md "Summarize this"
vimai @src/app.ts @src/app.test.ts "Review these together"
```

Images can be pasted with Ctrl+V (Alt+V on Windows) or dragged into supported terminals.

### Run shell commands

In interactive mode:

```text
!npm run lint
```

The command output is sent to the model. Use `!!command` to run a command without adding its output to the model context.

### Switch models

Use `/model` or Ctrl+L to choose a model. Use Shift+Tab to cycle thinking level. Use Ctrl+P / Shift+Ctrl+P to cycle through scoped models.

### Continue later

Sessions are saved automatically:

```bash
vimai -c                  # Continue most recent session
vimai -r                  # Browse previous sessions
vimai --session <path|id> # Open a specific session
```

Inside vimai, use `/resume`, `/new`, `/tree`, `/fork`, and `/clone` to manage sessions.

### Non-interactive mode

For one-shot prompts:

```bash
vimai -p "Summarize this codebase"
cat README.md | vimai -p "Summarize this text"
vimai -p @screenshot.png "What's in this image?"
```

Use `--mode json` for JSON event output or `--mode rpc` for process integration.

## Next steps

- [Using Vimai](usage.md) - interactive mode, slash commands, sessions, context files, and CLI reference.
- [Providers](providers.md) - authentication and model setup.
- [Settings](settings.md) - global and project configuration.
- [Keybindings](keybindings.md) - shortcuts and customization.
- [Vimai Packages](packages.md) - install shared extensions, skills, prompts, and themes.

Platform notes: [Windows](windows.md), [Termux](termux.md), [tmux](tmux.md), [Terminal setup](terminal-setup.md), [Shell aliases](shell-aliases.md).
