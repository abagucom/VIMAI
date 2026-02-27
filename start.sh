#!/usr/bin/env bash
SESSION=vimai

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

# Open a new terminal and attach to the session there but keep this script running in the current terminal
gnome-terminal -- bash -c "screen -r $SESSION; exec bash"

# Create left region and run tree (keeps shell open)
screen -S "$SESSION" -X screen -t left bash -lc 'while true; do clear; tree; sleep 1; done'

# Create a vertical split for left/right. Try common variants.
screen -S "$SESSION" -X eval 'split -v'

# Attempt to make the left region the requested width.
screen -S "$SESSION" -X eval "resize -h $left_cols"

# Create top-right window and send Hello World
screen -S "$SESSION" -X focus
screen -S "$SESSION" -X screen -t top_right bash -lc 'echo "Hello, World!"; exec bash'

# Split the right region horizontally to make a bottom-right pane
screen -S "$SESSION" -X split

# Try to set the top-right height to ~2/3 of the terminal
screen -S "$SESSION" -X eval "resize $top_height"

# Create bottom-right shell
screen -S "$SESSION" -X focus
screen -S "$SESSION" -X screen -t bottom_right bash -lc 'exec bash'

# Save layout if supported
screen -S "$SESSION" -X layout save vimai_layout

