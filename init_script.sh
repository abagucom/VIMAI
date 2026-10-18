#!/bin/bash
# ==============================================================================
# VIMAI Terminal Initialization Script (init_script.sh)
# ==============================================================================
# This script runs automatically whenever any terminal pane is opened or split.
# Environment variables from .env (e.g. {{VAR_NAME}}) are substituted automatically.
# When an interactive command (e.g. 'su - <user>' or 'sudo') prompts for a password,
# it is answered automatically using the matching {{ENV_VAR}} from your .env file.
#
# Example:
#   su - priti
#   {{PRITI_PASSWORD}}
#   cd Desktop/llama
#   ls -ltr
# ==============================================================================

# su - priti
# {{PRITI_PASSWORD}}
# cd Desktop/llama
# ls -ltr
