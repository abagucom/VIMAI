#!/usr/bin/env bash

set -euo pipefail

log() {
  printf '[smoke] %s\n' "$1"
}

require_command() {
  if ! command -v "$1" >/dev/null 2>&1; then
    log "Missing required command: $1"
    exit 1
  fi
}

ensure_cargo_available() {
  if command -v cargo >/dev/null 2>&1; then
    return
  fi
  if [ -f "$HOME/.cargo/env" ]; then
    # shellcheck source=/dev/null
    . "$HOME/.cargo/env"
  fi
  require_command cargo
}

main() {
  if [ "$(uname -s)" != "Linux" ]; then
    log "Linux is required for this smoke flow."
    exit 1
  fi

  ensure_cargo_available

  log "Formatting and validating test/check pipeline."
  cargo fmt --all
  cargo test
  cargo check

  log "Building release binary."
  cargo build --release

  if command -v script >/dev/null 2>&1; then
    log "Running non-interactive startup smoke via pseudo-terminal."
    timeout 5s script -qec "cargo run --release" /dev/null || true
  elif command -v python3 >/dev/null 2>&1; then
    log "Running non-interactive startup smoke via python3 PTY fallback."
    timeout 5s python3 -c 'import pty; pty.spawn(["cargo", "run", "--release"])' || true
  else
    log "Skipping PTY startup smoke because neither 'script' nor 'python3' is installed."
  fi

  log "Smoke complete. For interactive validation, run: cargo run --release"
}

main
