#!/usr/bin/env bash

set -euo pipefail

REQUIRED_COMMANDS=(node npm git nvim python3)
APT_PACKAGES=(build-essential python3 make neovim git nodejs npm util-linux unzip)
DNF_PACKAGES=(make gcc-c++ python3 neovim git nodejs npm util-linux unzip)
PACMAN_PACKAGES=(base-devel python neovim git nodejs npm util-linux unzip)
ZYPPER_PACKAGES=(make gcc-c++ python3 neovim git nodejs npm util-linux unzip)
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"

log() {
  printf '[install] %s\n' "$1"
}

command_exists() {
  command -v "$1" >/dev/null 2>&1
}

require_sudo() {
  if ! command_exists sudo; then
    log "sudo is required but not found. Install sudo and run again."
    exit 1
  fi
}

install_with_apt() {
  require_sudo
  log "Detected apt-based Linux distribution."
  sudo apt-get update
  sudo apt-get install -y "${APT_PACKAGES[@]}"
}

install_with_dnf() {
  require_sudo
  log "Detected dnf-based Linux distribution."
  sudo dnf install -y "${DNF_PACKAGES[@]}"
}

install_with_pacman() {
  require_sudo
  log "Detected pacman-based Linux distribution."
  sudo pacman -Sy --noconfirm --needed "${PACMAN_PACKAGES[@]}"
}

install_with_zypper() {
  require_sudo
  log "Detected zypper-based Linux distribution."
  sudo zypper --non-interactive install "${ZYPPER_PACKAGES[@]}"
}

install_system_packages() {
  if command_exists apt-get; then
    install_with_apt
    return
  fi

  if command_exists dnf; then
    install_with_dnf
    return
  fi

  if command_exists pacman; then
    install_with_pacman
    return
  fi

  if command_exists zypper; then
    install_with_zypper
    return
  fi

  log "Unsupported Linux package manager. Install prerequisites manually: nodejs, npm, git, neovim, python3, util-linux, and a C/C++ toolchain."
  exit 1
}

ensure_required_commands() {
  local missing=()
  local command_name

  for command_name in "${REQUIRED_COMMANDS[@]}"; do
    if ! command_exists "$command_name"; then
      missing+=("$command_name")
    fi
  done

  if [ "${#missing[@]}" -gt 0 ]; then
    log "Missing required commands: ${missing[*]}"
    exit 1
  fi
}

install_node_dependencies() {
  log "Installing Node.js dependencies in $REPO_ROOT."
  (cd "$REPO_ROOT" && npm install)
}

main() {
  if [ "$(uname -s)" != "Linux" ]; then
    log "This installer currently supports Linux only."
    exit 1
  fi

  log "Installing Linux system prerequisites."
  install_system_packages

  log "Validating required commands."
  ensure_required_commands
  install_node_dependencies

  log "Install complete. Run: npm run dev"
}

main