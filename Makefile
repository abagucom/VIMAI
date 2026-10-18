.PHONY: dev uat prod prune lint test test-ui verify ensure-dev

dev:
	@clear 
	-systemctl --user restart podman.service podman.socket 2>/dev/null || true
	podman compose -p vimai-dev -f docker-compose.dev.yml down --remove-orphans
	podman image prune -f
	podman compose -p vimai-dev -f docker-compose.dev.yml up -d --build --remove-orphans
	@echo "==> Running pre-flight checks (lint, test, test-ui, verify)..."
	podman exec vimai-dev npm run verify
	@echo "==> All checks passed (structure, lint, tests, UI & shortcuts). Launching VIMAI..."
	podman attach vimai-dev

uat:
	@clear 
	-systemctl --user restart podman.service podman.socket 2>/dev/null || true
	podman compose -p vimai-uat -f docker-compose.uat.yml down --remove-orphans
	podman image prune -f
	podman compose -p vimai-uat -f docker-compose.uat.yml up -d --build --remove-orphans
	podman attach vimai-uat

prod:
	@clear 
	-systemctl --user restart podman.service podman.socket 2>/dev/null || true
	podman compose -p vimai-prod -f docker-compose.prod.yml down --remove-orphans
	podman image prune -f
	podman compose -p vimai-prod -f docker-compose.prod.yml up -d --build --remove-orphans
	podman attach vimai-prod

prune:
	podman image prune -f

ensure-dev:
	@if [ "$$(podman container inspect -f '{{.State.Running}}' vimai-dev 2>/dev/null)" != "true" ]; then \
		echo "Container vimai-dev is not running. Starting it..."; \
		if podman container exists vimai-dev 2>/dev/null; then \
			podman start vimai-dev; \
		else \
			podman compose -p vimai-dev -f docker-compose.dev.yml up -d; \
		fi; \
		until [ "$$(podman container inspect -f '{{.State.Running}}' vimai-dev 2>/dev/null)" = "true" ]; do \
			sleep 0.5; \
		done; \
	fi

lint: ensure-dev
	podman exec vimai-dev npm run lint

test: ensure-dev
	podman exec vimai-dev npm test

test-ui: ensure-dev
	podman exec vimai-dev npm run test:ui

verify: ensure-dev
	podman exec vimai-dev npm run verify



