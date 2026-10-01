.PHONY: dev

PODMAN := $(shell which distrobox-host-exec >/dev/null 2>&1 && echo "distrobox-host-exec podman" || echo "podman")

dev:
	clear
	systemctl --user restart podman.service podman.socket
	$(PODMAN) compose -p abagu-dev -f docker-compose.dev.yml down --remove-orphans
	$(PODMAN) compose -p abagu-dev -f docker-compose.dev.yml up --build --remove-orphans

uat:
	clear
	systemctl --user restart podman.service podman.socket
	$(PODMAN) compose -p abagu-uat -f docker-compose.uat.yml down --remove-orphans
	$(PODMAN) compose -p abagu-uat -f docker-compose.uat.yml up --build --remove-orphans

prod:
	clear
	systemctl --user restart podman.service podman.socket
	$(PODMAN) compose -p abagu-prod -f docker-compose.prod.yml down --remove-orphans
	$(PODMAN) compose -p abagu-prod -f docker-compose.prod.yml up --build --remove-orphans
