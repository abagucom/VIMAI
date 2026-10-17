.PHONY: dev uat prod prune lint test

dev:
	@clear 
	systemctl --user restart podman.service podman.socket
	podman compose -p vimai-dev -f docker-compose.dev.yml down --remove-orphans
	podman image prune -f
	podman compose -p vimai-dev -f docker-compose.dev.yml up --build --remove-orphans

uat:
	@clear 
	systemctl --user restart podman.service podman.socket
	podman compose -p vimai-uat -f docker-compose.uat.yml down --remove-orphans
	podman image prune -f
	podman compose -p vimai-uat -f docker-compose.uat.yml up --build --remove-orphans

prod:
	@clear 
	systemctl --user restart podman.service podman.socket
	podman compose -p vimai-prod -f docker-compose.prod.yml down --remove-orphans
	podman image prune -f
	podman compose -p vimai-prod -f docker-compose.prod.yml up --build --remove-orphans

prune:
	podman image prune -f

lint:
	podman exec vimai-dev npm run lint

test:
	podman exec vimai-dev npm test



