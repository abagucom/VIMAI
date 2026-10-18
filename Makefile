export PATH := $(HOME)/.cargo/bin:$(PATH)

.PHONY: build run test verify check lint dev

build:
	cargo build --release

run:
	cargo run --release

check:
	cargo check

test:
	cargo test

dev:
	@if command -v cargo-watch >/dev/null 2>&1; then \
		cargo watch -c -w src -w vimai.toml -w Cargo.toml -w init_script.sh -x run; \
	elif command -v nodemon >/dev/null 2>&1; then \
		nodemon --watch src --watch vimai.toml --watch Cargo.toml -e rs,toml,sh --exec "cargo run"; \
	else \
		echo "Installing cargo-watch for automatic reloading..."; \
		cargo install cargo-watch && cargo watch -c -w src -w vimai.toml -w Cargo.toml -w init_script.sh -x run; \
	fi
