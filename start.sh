#!/usr/bin/env bash
set -euo pipefail

SESSION=vimai

if ! command -v screen >/dev/null 2>&1; then
  echo "screen is not installed. Install it (sudo dnf install -y screen)"
  exit 1
fi

# If session exists, reattach (detach elsewhere) and exit
if screen -list | grep -q "\.${SESSION}"; then
  exec screen -DR "$SESSION"
fi

# Compute terminal size and desired splits (integers)
cols=$(tput cols)
lines=$(tput lines)
left_cols=$(( (cols + 2) / 3 ))
right_cols=$(( cols - left_cols ))
top_height=$(( (lines * 2) / 3 ))
bottom_height=$(( lines - top_height ))

# Start a detached session
screen -S "$SESSION" -d -m

# Create left region and run tree (keeps shell open)
screen -S "$SESSION" -X screen -t left bash -lc 'tree || echo "tree not found"; exec bash'

# Create a vertical split for left/right. Try common variants; ignore errors.
screen -S "$SESSION" -X eval 'vsplit' 2>/dev/null || screen -S "$SESSION" -X eval 'split -v' 2>/dev/null || screen -S "$SESSION" -X eval 'split' 2>/dev/null || true

# Attempt to make the left region the requested width. Focus and try both resize forms.
screen -S "$SESSION" -X focus 2>/dev/null || true
screen -S "$SESSION" -X eval "resize -h $left_cols" 2>/dev/null || screen -S "$SESSION" -X eval "resize $left_cols" 2>/dev/null || true

# Create top-right window and send Hello World
screen -S "$SESSION" -X focus 2>/dev/null || true
screen -S "$SESSION" -X screen -t top_right bash -lc 'echo "Hello, World!"; exec bash'

# Split the right region horizontally to make a bottom-right pane
screen -S "$SESSION" -X split 2>/dev/null || screen -S "$SESSION" -X split -v 2>/dev/null || true
screen -S "$SESSION" -X focus 2>/dev/null || true

# Try to set the top-right height to ~2/3 of the terminal
screen -S "$SESSION" -X eval "resize $top_height" 2>/dev/null || true

# Create bottom-right shell
screen -S "$SESSION" -X screen -t bottom_right bash -lc 'exec bash'

# Save layout if supported
screen -S "$SESSION" -X layout save vimai_layout 2>/dev/null || true

# Attach (detach elsewhere if needed)
exec screen -DR "$SESSION"
