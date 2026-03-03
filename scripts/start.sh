#!/usr/bin/env bash

set -euo pipefail

ensure_cargo_available() {
	if ! command -v cargo >/dev/null 2>&1; then
		echo "Error: cargo is not installed running start.sh"
		exit 1
	fi
}

run_watch() {
	if [[ "${1:-}" == "--help" || "${1:-}" == "-h" || "${1:-}" == "-help" || "${1:-}" == "/?" || "${1:-}" == "man" ]]; then
		echo "Usage: ./scripts/start.sh"
		echo "Runs VIMAI in hot-reload watch mode (nodemon-style)."
		echo "Watches: src/**/*.rs and Cargo.toml"
		return
	fi
	if [[ "$#" -gt 0 ]]; then
		echo "Unknown argument: $1"
		echo "Run ./scripts/start.sh --help"
		exit 1
	fi

	if command -v watchexec >/dev/null 2>&1; then
		exec watchexec --restart --clear --watch src --watch Cargo.toml --exts rs,toml -- cargo run
	fi

	if cargo watch --version >/dev/null 2>&1; then
		exec cargo watch --watch src --watch Cargo.toml --clear -x run
	fi

	echo "Hot reload requires one of:"
	echo "  1) watchexec (recommended): cargo install watchexec-cli"
	echo "  2) cargo-watch: cargo install cargo-watch"
	exit 1
}

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT_DIR"

ensure_cargo_available
run_watch "$@"
