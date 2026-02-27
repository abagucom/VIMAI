#!/usr/bin/env bash
set -euo pipefail

SESSION=vimai

if command -v screen >/dev/null 2>&1; then
	:
else
	echo "screen is not installed. Please install it (e.g. sudo dnf install -y screen)"
	exit 1
fi

# If session exists, attach to it
if screen -list | grep -q "\.${SESSION}"; then
	exec screen -r "$SESSION"
fi

# Start a detached session
screen -S "$SESSION" -d -m

# Create first window and run tree (keeps shell open afterwards)
screen -S "$SESSION" -X screen -t pane1 bash -lc 'tree || echo "tree not found"; exec bash'

# Split, focus the new region, create second pane that prints Hello World
screen -S "$SESSION" -X split
screen -S "$SESSION" -X focus
screen -S "$SESSION" -X screen -t pane2 bash -lc 'echo "Hello, World!"; exec bash'

# Split the focused region again to create a third pane (blank shell)
screen -S "$SESSION" -X split
screen -S "$SESSION" -X focus
screen -S "$SESSION" -X screen -t pane3 bash -lc 'exec bash'

# Optionally move focus back to the first region
screen -S "$SESSION" -X select 0
screen -S "$SESSION" -X focus

# Save the layout so it can be restored later
screen -S "$SESSION" -X layout save vimai_layout || true

# Attach
exec screen -r "$SESSION"
