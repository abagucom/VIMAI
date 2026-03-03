#!/usr/bin/env bash

set -euo pipefail

ensure_cargo_available() {
	if ! command -v cargo >/dev/null 2>&1; then
		echo "Error: cargo is not installed running start.sh"
		exit 1
	fi
}

MODE="watch"
PROFILE="debug"

for arg in "$@"; do
	case "$arg" in
		--once)
			MODE="once"
			;;
		--watch)
			MODE="watch"
			;;
		--release)
			PROFILE="release"
			;;
		-h|--help)
			echo "Usage: ./scripts/start.sh [--watch|--once] [--release]"
			echo "  --watch   Start with hot reload (default)"
			echo "  --once    Run once without hot reload"
			echo "  --release Run release profile"
			exit 0
			;;
		*)
			echo "Unknown argument: $arg"
			echo "Run ./scripts/start.sh --help"
			exit 1
			;;
	esac
done

run_once() {
	if [[ "$PROFILE" == "release" ]]; then
		cargo run --release
		return
	fi
	cargo run
}

run_watch() {
	if command -v watchexec >/dev/null 2>&1; then
		if [[ "$PROFILE" == "release" ]]; then
			exec watchexec --restart --clear --watch src --watch Cargo.toml --exts rs,toml -- cargo run --release
		fi
		exec watchexec --restart --clear --watch src --watch Cargo.toml --exts rs,toml -- cargo run
	fi

	if cargo watch --version >/dev/null 2>&1; then
		if [[ "$PROFILE" == "release" ]]; then
			exec cargo watch --watch src --watch Cargo.toml --clear -x "run --release"
		fi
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

if [[ "$MODE" == "once" ]]; then
	run_once
	exit 0
fi

run_watch
