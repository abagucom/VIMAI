#!/usr/bin/env bash

set -euo pipefail

ensure_cargo_available() {
	if ! command -v cargo; then
		echo "Error: cargo is not installed running start.sh"
		./start.sh
		exit 1
	fi
}

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT_DIR"

cargo run --release
