#!/bin/bash
# ==============================================================================
# VIMAI Terminal Initialization Script (init_script.sh)
# ==============================================================================
# This script runs automatically whenever any terminal pane is opened or split,
# or when triggered from the Command Palette.
#
# Credentials and environment variables are loaded automatically from .env.
# ==============================================================================

# 1. Locate and load .env file
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
for env_file in "$SCRIPT_DIR/.env" "$SCRIPT_DIR/.vimai/.env" ".env" ".vimai/.env"; do
    if [ -f "$env_file" ]; then
        set -a
        # shellcheck disable=SC1090
        source "$env_file"
        set +a
        break
    fi
done

TARGET_USER="priti"
PASSWORD="${PRITI_PASSWORD:-}"

if [ -z "$PASSWORD" ]; then
    echo "Warning: PRITI_PASSWORD is not set in .env"
    exec su - "$TARGET_USER"
fi

# 2. Authenticate as TARGET_USER using PASSWORD from .env and run initial commands
if [ -t 0 ]; then
    {
        echo "$PASSWORD"
        sleep 0.3
        echo "cd Desktop/llama 2>/dev/null || cd ~"
        echo "ls -ltr"
        cat
    } | su - "$TARGET_USER"
else
    {
        echo "$PASSWORD"
        sleep 0.3
        echo "cd Desktop/llama 2>/dev/null || cd ~"
        echo "ls -ltr"
    } | su - "$TARGET_USER"
fi
