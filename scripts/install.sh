#!/usr/bin/env bash

set -euo pipefail

REQUIRED_COMMANDS=(rustc cargo)
APT_PACKAGES=(build-essential tree neovim curl ca-certificates util-linux)
DNF_PACKAGES=(make gcc-c++ tree neovim curl ca-certificates util-linux)
PACMAN_PACKAGES=(base-devel tree neovim curl ca-certificates util-linux)
ZYPPER_PACKAGES=(make gcc-c++ tree neovim curl ca-certificates util-linux)
RUST_ENV_FILE="$HOME/.cargo/env"
RUST_PROFILE_SNIPPET='[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"'
HOT_RELOAD_WATCHER_CRATE="watchexec-cli"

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

  log "Unsupported Linux package manager. Install prerequisites manually: Rust toolchain, make/gcc-c++ (or build-essential), tree, neovim, curl, ca-certificates, util-linux."
  exit 1
}

install_rust_with_rustup() {
  if command_exists curl; then
    log "Installing Rust toolchain with rustup."
    curl --proto '=https' --tlsv1.2 -fsSL https://sh.rustup.rs | sh -s -- -y
    return
  fi

  log "curl is required to install Rust automatically. Install Rust manually and rerun."
  exit 1
}

source_rust_env() {
  if [ -f "$RUST_ENV_FILE" ]; then
    # shellcheck source=/dev/null
    . "$RUST_ENV_FILE"
  fi
}

append_profile_snippet_if_missing() {
  local profile_path
  profile_path="$1"
  if [ ! -f "$profile_path" ]; then
    touch "$profile_path"
  fi
  if ! grep -Fq "$RUST_PROFILE_SNIPPET" "$profile_path"; then
    printf '\n%s\n' "$RUST_PROFILE_SNIPPET" >> "$profile_path"
    log "Updated shell profile: $profile_path"
  fi
}

ensure_rust_env_persisted() {
  append_profile_snippet_if_missing "$HOME/.profile"
  append_profile_snippet_if_missing "$HOME/.bashrc"
  append_profile_snippet_if_missing "$HOME/.zshrc"
}

ensure_rustup_default_stable() {
  if ! command_exists rustup; then
    return
  fi
  if rustup show active-toolchain >/dev/null 2>&1; then
    return
  fi
  log "Configuring rustup default toolchain to stable."
  rustup default stable
}

ensure_rust_toolchain() {
  local cargo_home_bin
  cargo_home_bin="$HOME/.cargo/bin"
  source_rust_env

  if command_exists rustc && command_exists cargo; then
    ensure_rustup_default_stable
    log "Using rustc $(rustc --version)."
    log "Using cargo $(cargo --version)."
    return
  fi

  log "Rust toolchain not found."
  install_rust_with_rustup

  if [ -d "$cargo_home_bin" ] && [[ ":$PATH:" != *":$cargo_home_bin:"* ]]; then
    export PATH="$cargo_home_bin:$PATH"
  fi

  source_rust_env

  if ! command_exists rustc || ! command_exists cargo; then
    log "Rust install completed but rustc/cargo not found in PATH. Restart shell and rerun script."
    exit 1
  fi

  ensure_rustup_default_stable

  log "Using rustc $(rustc --version)."
  log "Using cargo $(cargo --version)."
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

ensure_hot_reload_watcher() {
  if command_exists watchexec; then
    log "Using hot reload watcher: $(watchexec --version | head -n 1)."
    return
  fi

  if cargo watch --version >/dev/null 2>&1; then
    log "Using hot reload watcher: $(cargo watch --version | head -n 1)."
    return
  fi

  log "Installing hot reload watcher with cargo: $HOT_RELOAD_WATCHER_CRATE"
  cargo install --locked "$HOT_RELOAD_WATCHER_CRATE"

  if ! command_exists watchexec; then
    log "Hot reload watcher installation completed but watchexec is not in PATH. Restart shell and rerun installer."
    exit 1
  fi

  log "Using hot reload watcher: $(watchexec --version | head -n 1)."
}

main() {
  if [ "$(uname -s)" != "Linux" ]; then
    log "This installer currently supports Linux only."
    exit 1
  fi

  log "Installing Linux system prerequisites."
  install_system_packages

  log "Validating Rust toolchain."
  ensure_rust_toolchain
  ensure_required_commands
  ensure_rust_env_persisted
  ensure_hot_reload_watcher

  log "Fetching Rust dependencies."
  cargo fetch

  log "Install complete. Run: ./scripts/start.sh"
}

main