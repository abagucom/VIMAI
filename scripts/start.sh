#!/usr/bin/env bash

set -euo pipefail

ensure_cargo_available() {
	if command -v cargo >/dev/null 2>&1; then
		return
	fi
	if [ -f "$HOME/.cargo/env" ]; then
		# shellcheck source=/dev/null
		. "$HOME/.cargo/env"
	fi
	if ! command -v cargo >/dev/null 2>&1; then
		printf '[start] cargo is not available. Run ./scripts/install.sh and retry.\n'
		exit 1
	fi
}

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT_DIR"
ensure_cargo_available

cargo run --release
