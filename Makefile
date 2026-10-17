.PHONY: dev uat prod prune

PODMAN := $(shell command -v podman >/dev/null 2>&1 && echo "podman" || (command -v distrobox-host-exec >/dev/null 2>&1 && echo "distrobox-host-exec podman") || echo "podman")

dev:
	@clear 2>/dev/null || true
	systemctl --user restart podman.service podman.socket
	$(PODMAN) compose -p vimai-dev -f docker-compose.dev.yml down --remove-orphans
	$(PODMAN) image prune -f
	$(PODMAN) compose -p vimai-dev -f docker-compose.dev.yml up --build --remove-orphans

uat:
	@clear 2>/dev/null || true
	systemctl --user restart podman.service podman.socket
	$(PODMAN) compose -p vimai-uat -f docker-compose.uat.yml down --remove-orphans
	$(PODMAN) image prune -f
	$(PODMAN) compose -p vimai-uat -f docker-compose.uat.yml up --build --remove-orphans

prod:
	@clear 2>/dev/null || true
	systemctl --user restart podman.service podman.socket
	$(PODMAN) compose -p vimai-prod -f docker-compose.prod.yml down --remove-orphans
	$(PODMAN) image prune -f
	$(PODMAN) compose -p vimai-prod -f docker-compose.prod.yml up --build --remove-orphans

prune:
	$(PODMAN) image prune -f


