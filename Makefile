.PHONY: all build run test verify check lint dev uat prod prune clean

all: build

build:
	cargo build --release

run:
	cargo run --release

check:
	cargo check

lint:
	cargo check

test:
	cargo test

verify:
	cargo test -- --nocapture

dev:
	cargo run

uat:
	cargo run --release

prod:
	cargo run --release

prune: clean

clean:
	cargo clean
