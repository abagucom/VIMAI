# ── Container runtime (Podman preferred, Docker fallback) ─────────────────────
RUNTIME         := $(shell command -v podman 2>/dev/null || command -v docker 2>/dev/null)
DEV_IMAGE       := vimai-dev-env
DEV_CONTAINER   := vimai-dev
PROD_IMAGE      := vimai:prod
PROD_CONTAINER  := vimai-prod

.PHONY: build run prod test check dev dev-build shell clean-dev clean-prod clean

# ── Clean up any leftover dev containers + dangling images ────────────────────
clean-dev:
	@echo "→ Removing any existing '$(DEV_CONTAINER)' container..."
	@$(RUNTIME) rm -f $(DEV_CONTAINER) && echo "  Removed." || echo "  None found, skipping."
	@echo "→ Removing dangling images..."
	@$(RUNTIME) image prune -f

# ── Clean up any leftover prod containers ──────────────────────────────────────
clean-prod:
	@echo "→ Removing any existing '$(PROD_CONTAINER)' container..."
	@$(RUNTIME) rm -f $(PROD_CONTAINER) && echo "  Removed." || echo "  None found, skipping."

clean: clean-dev clean-prod

# ── Dev: live-reload inside container (no local Rust needed) ──────────────────
dev: clean-dev dev-build
	$(RUNTIME) run --rm -it \
		--name $(DEV_CONTAINER) \
		--network=host \
		--userns=keep-id \
		-e HOME=/tmp/vimai-home \
		-e TERM=xterm-256color \
		-e COLORTERM=truecolor \
		-e OPENAI_API_KEY=$${OPENAI_API_KEY:-} \
		-e OPENAI_BASE_URL=$${OPENAI_BASE_URL:-} \
		-e OPENAI_MODEL=$${OPENAI_MODEL:-} \
		-e OPENAI_MODEL_PROVIDER=$${OPENAI_MODEL_PROVIDER:-} \
		-e VIMAI_WORKSPACE_NAME=$(notdir $(CURDIR)) \
		-v $(CURDIR):/workspace:z \
		-v vimai-cargo-cache:/usr/local/cargo/registry \
		-v vimai-target-cache:/workspace/target \
		$(DEV_IMAGE)

dev-build:
	$(RUNTIME) build --target dev -t $(DEV_IMAGE) .

# ── Shell: drop into the dev container interactively ─────────────────────────
shell: dev-build
	$(RUNTIME) run --rm -it \
		--network=host \
		--userns=keep-id \
		-e HOME=/tmp/vimai-home \
		-e TERM=xterm-256color \
		-e COLORTERM=truecolor \
		-e VIMAI_WORKSPACE_NAME=$(notdir $(CURDIR)) \
		-v $(CURDIR):/workspace:z \
		-v vimai-cargo-cache:/usr/local/cargo/registry \
		-v vimai-target-cache:/workspace/target \
		$(DEV_IMAGE) bash

# ── Build release binary inside container ─────────────────────────────────────
build:
	$(RUNTIME) build --target prod -t $(PROD_IMAGE) .

# ── Run the production image ──────────────────────────────────────────────────
run: clean-prod build
	$(RUNTIME) run --rm -it \
		--name $(PROD_CONTAINER) \
		--network=host \
		--userns=keep-id \
		-e HOME=/tmp/vimai-home \
		-e TERM=xterm-256color \
		-e COLORTERM=truecolor \
		-e OPENAI_API_KEY=$${OPENAI_API_KEY:-} \
		-e OPENAI_BASE_URL=$${OPENAI_BASE_URL:-} \
		-e OPENAI_MODEL=$${OPENAI_MODEL:-} \
		-e OPENAI_MODEL_PROVIDER=$${OPENAI_MODEL_PROVIDER:-} \
		-e VIMAI_WORKSPACE_NAME=$(notdir $(CURDIR)) \
		-v $(CURDIR):/workspace:z \
		$(PROD_IMAGE)

prod: run

# ── Run tests inside container ────────────────────────────────────────────────
test:
	$(RUNTIME) run --rm \
		--userns=keep-id \
		--pids-limit=4096 \
		-e VIMAI_WORKSPACE_NAME=$(notdir $(CURDIR)) \
		-v $(CURDIR):/workspace:z \
		-v vimai-cargo-cache:/usr/local/cargo/registry \
		-v vimai-target-cache:/workspace/target \
		$(DEV_IMAGE) cargo test

# ── Check (fast compile check) inside container ───────────────────────────────
check:
	$(RUNTIME) run --rm \
		--userns=keep-id \
		-e VIMAI_WORKSPACE_NAME=$(notdir $(CURDIR)) \
		-v $(CURDIR):/workspace:z \
		-v vimai-cargo-cache:/usr/local/cargo/registry \
		-v vimai-target-cache:/workspace/target \
		$(DEV_IMAGE) cargo check
