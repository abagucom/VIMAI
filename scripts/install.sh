#!/usr/bin/env bash

set -euo pipefail

MIN_NODE_MAJOR=24
REQUIRED_COMMANDS=(node npm)
APT_PACKAGES=(build-essential tree vim neovim lsof curl ca-certificates)
DNF_PACKAGES=(make gcc-c++ tree vim-enhanced neovim lsof curl ca-certificates)
PACMAN_PACKAGES=(base-devel tree vim neovim lsof curl ca-certificates)
ZYPPER_PACKAGES=(make gcc-c++ tree vim neovim lsof curl ca-certificates)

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

  log "Unsupported Linux package manager. Install prerequisites manually: make/gcc-c++ (or build-essential), tree, vim or neovim, lsof, curl, ca-certificates."
  exit 1
}

install_node_with_nodesource() {
  require_sudo
  if command_exists curl; then
    log "Installing Node.js 24 from NodeSource."
    curl -fsSL https://deb.nodesource.com/setup_24.x | sudo -E bash -
    sudo apt-get install -y nodejs
    return
  fi

  log "curl is required to install Node.js automatically. Install Node.js 24+ manually and rerun."
  exit 1
}

ensure_node_version() {
  if ! command_exists node; then
    log "Node.js not found."
    if command_exists apt-get; then
      install_node_with_nodesource
    else
      log "Install Node.js 24+ manually for this distribution and rerun."
      exit 1
    fi
  fi

  local node_major
  node_major="$(node -p 'process.versions.node.split(".")[0]')"

  if [ "$node_major" -lt "$MIN_NODE_MAJOR" ]; then
    log "Node.js $(node -v) detected but v${MIN_NODE_MAJOR}+ is required."
    if command_exists apt-get; then
      install_node_with_nodesource
    else
      log "Upgrade Node.js to v${MIN_NODE_MAJOR}+ manually and rerun."
      exit 1
    fi
  fi

  log "Using Node.js $(node -v)."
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

main() {
  if [ "$(uname -s)" != "Linux" ]; then
    log "This installer currently supports Linux only."
    exit 1
  fi

  log "Installing Linux system prerequisites."
  install_system_packages

  log "Validating Node.js and npm."
  ensure_node_version
  ensure_required_commands

  log "Installing project npm dependencies."
  npm install

  log "Install complete. Run: npm run dev"
}

main