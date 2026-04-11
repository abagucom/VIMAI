#!/usr/bin/env bash

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
IMAGE_NAME="${VIMAI_IMAGE_NAME:-vimai}"
APP_CONTAINER_NAME="${VIMAI_APP_CONTAINER_NAME:-vimai-app}"
DEV_CONTAINER_NAME="${VIMAI_DEV_CONTAINER_NAME:-vimai-dev}"
DEV_SETUP_CONTAINER_NAME="${VIMAI_DEV_SETUP_CONTAINER_NAME:-vimai-dev-setup}"
NODE_MODULES_VOLUME="${VIMAI_NODE_MODULES_VOLUME:-vimai-node_modules}"
RUNTIME_VOLUME="${VIMAI_RUNTIME_VOLUME:-vimai-runtime}"
MANAGED_IMAGE_LABEL_KEY="io.vimai.managed"
MANAGED_IMAGE_LABEL_VALUE="true"
MANAGED_IMAGE_LABEL="$MANAGED_IMAGE_LABEL_KEY=$MANAGED_IMAGE_LABEL_VALUE"
WORKSPACE_TARGET="/workspace"
NODE_MODULES_TARGET="$WORKSPACE_TARGET/node_modules"
RUNTIME_TARGET="$WORKSPACE_TARGET/.vimai"
NETWORK_MODE="${VIMAI_PODMAN_NETWORK:-host}"
MOUNT_SUFFIX=",Z"

log() {
  printf '[podman] %s\n' "$1"
}

run_in_repo() {
  (
    cd "$REPO_ROOT"
    "$@"
  )
}

build_image() {
  local previous_image_id
  local next_image_id

  previous_image_id="$(run_in_repo podman images --noheading --quiet "$IMAGE_NAME" | head -n 1 || true)"
  log "Building image $IMAGE_NAME"
  run_in_repo podman build --label "$MANAGED_IMAGE_LABEL" -t "$IMAGE_NAME" .
  next_image_id="$(run_in_repo podman images --noheading --quiet "$IMAGE_NAME" | head -n 1 || true)"

  if [[ -n "$previous_image_id" && "$previous_image_id" != "$next_image_id" ]]; then
    log "Removing replaced image $previous_image_id when it is no longer in use"
    run_in_repo podman image rm "$previous_image_id" >/dev/null 2>&1 || true
  fi

  log "Pruning dangling VIMAI images"
  run_in_repo podman image prune --force --filter "label=$MANAGED_IMAGE_LABEL" >/dev/null
}

run_app() {
  log "Starting container $APP_CONTAINER_NAME"
  run_in_repo podman run --rm -it --replace --name "$APP_CONTAINER_NAME" --network="$NETWORK_MODE" "$IMAGE_NAME" "$@"
}

run_dev_setup() {
  log "Installing dependencies into volume $NODE_MODULES_VOLUME"
  run_in_repo podman run --rm -it --replace --name "$DEV_SETUP_CONTAINER_NAME" \
    --network="$NETWORK_MODE" \
    --mount type=bind,src="$REPO_ROOT",target="$WORKSPACE_TARGET""$MOUNT_SUFFIX" \
    --mount type=volume,src="$NODE_MODULES_VOLUME",target="$NODE_MODULES_TARGET" \
    --mount type=volume,src="$RUNTIME_VOLUME",target="$RUNTIME_TARGET" \
    "$IMAGE_NAME" npm ci
}

run_dev() {
  log "Starting bind-mounted dev container $DEV_CONTAINER_NAME"
  run_in_repo podman run --rm -it --replace --name "$DEV_CONTAINER_NAME" \
    --network="$NETWORK_MODE" \
    --mount type=bind,src="$REPO_ROOT",target="$WORKSPACE_TARGET""$MOUNT_SUFFIX" \
    --mount type=volume,src="$NODE_MODULES_VOLUME",target="$NODE_MODULES_TARGET" \
    --mount type=volume,src="$RUNTIME_VOLUME",target="$RUNTIME_TARGET" \
    "$IMAGE_NAME" npm run dev
}

usage() {
  cat <<EOF
Usage: ./scripts/podman.sh <command> [args]

Commands:
  build           Build the image and prune replaced VIMAI images
  run [args...]   Run the compiled app container
  dev-setup       Install dependencies into the dev volumes
  dev             Run npm run dev with bind mounts
EOF
}

main() {
  local command="${1:-}"
  if [[ -z "$command" ]]; then
    usage
    exit 1
  fi

  shift || true

  case "$command" in
    build)
      build_image
      ;;
    run)
      run_app "$@"
      ;;
    dev-setup)
      run_dev_setup
      ;;
    dev)
      run_dev
      ;;
    *)
      usage
      exit 1
      ;;
  esac
}

main "$@"