#!/usr/bin/env bash

set -euo pipefail

REQUIRED_COMMANDS=(git vim)
APT_PACKAGES=(build-essential make vim git util-linux curl)
DNF_PACKAGES=(make gcc-c++ vim git util-linux curl)
PACMAN_PACKAGES=(base-devel vim git util-linux curl)
ZYPPER_PACKAGES=(make gcc-c++ vim git util-linux curl)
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

install_system_packages() {
  if command_exists apt-get; then
    require_sudo
    log "Detected apt-based Linux distribution."
    sudo apt-get update
    sudo apt-get install -y "${APT_PACKAGES[@]}"
    return
  fi

  if command_exists dnf; then
    require_sudo
    log "Detected dnf-based Linux distribution."
    sudo dnf install -y "${DNF_PACKAGES[@]}"
    return
  fi

  if command_exists pacman; then
    require_sudo
    log "Detected pacman-based Linux distribution."
    sudo pacman -Sy --noconfirm --needed "${PACMAN_PACKAGES[@]}"
    return
  fi

  if command_exists zypper; then
    require_sudo
    log "Detected zypper-based Linux distribution."
    sudo zypper --non-interactive install "${ZYPPER_PACKAGES[@]}"
    return
  fi

  log "Unsupported Linux package manager. Install prerequisites manually: git, vim, curl, and a C/C++ toolchain."
}

ensure_rust() {
  if ! command_exists cargo || ! command_exists rustc; then
    log "Rust toolchain not found. Installing via rustup..."
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
    # shellcheck source=/dev/null
    source "$HOME/.cargo/env"
  fi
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
  fi
}

build_vimai() {
  log "Building VIMAI Rust binary in $REPO_ROOT..."
  (cd "$REPO_ROOT" && cargo build --release)
}

main() {
  if [ "$(uname -s)" != "Linux" ]; then
    log "This installer currently supports Linux only."
    exit 1
  fi

  log "Installing Linux system prerequisites."
  install_system_packages

  log "Checking Rust toolchain."
  ensure_rust

  log "Validating required commands."
  ensure_required_commands

  build_vimai

  log "Install complete. Run: cargo run --release (or make run)"
}

main