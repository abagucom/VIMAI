#!/usr/bin/env bash

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"

if [[ -f "$REPO_ROOT/env.dev" ]]; then
  set -o allexport
  source "$REPO_ROOT/env.dev"
  set +o allexport
fi

if [[ -f "$REPO_ROOT/.env" ]]; then
  set -o allexport
  source "$REPO_ROOT/.env"
  set +o allexport
fi
IMAGE_NAME="${VIMAI_IMAGE_NAME:-vimai}"
APP_CONTAINER_NAME="${VIMAI_APP_CONTAINER_NAME:-vimai-app}"
DEV_CONTAINER_NAME="${VIMAI_DEV_CONTAINER_NAME:-vimai-dev}"
DEV_SETUP_CONTAINER_NAME="${VIMAI_DEV_SETUP_CONTAINER_NAME:-vimai-dev-setup}"
LLAMA_CONTAINER_NAME="${VIMAI_LLAMA_CONTAINER_NAME:-vimai-llama}"
NODE_MODULES_VOLUME="${VIMAI_NODE_MODULES_VOLUME:-vimai-node_modules}"
RUNTIME_DIR="${VIMAI_RUNTIME_DIR:-$REPO_ROOT/temp/podman-runtime}"
DEV_SETUP_STAMP="$RUNTIME_DIR/dev-setup.sha256"
DEV_TEMP_ROOT="$RUNTIME_DIR/workspace-temp"
DEV_TEMP_DIR=""
MANAGED_IMAGE_LABEL_KEY="io.vimai.managed"
MANAGED_IMAGE_LABEL_VALUE="true"
MANAGED_IMAGE_LABEL="$MANAGED_IMAGE_LABEL_KEY=$MANAGED_IMAGE_LABEL_VALUE"
WORKSPACE_TARGET="/workspace"
NODE_MODULES_TARGET="$WORKSPACE_TARGET/node_modules"
RUNTIME_TARGET="$WORKSPACE_TARGET/.vimai"
NETWORK_MODE="${VIMAI_PODMAN_NETWORK:-host}"
CONTAINER_USERNS="${VIMAI_PODMAN_USERNS:-keep-id}"
MOUNT_SUFFIX=",Z"
HOST_UID="$(id -u)"
HOST_GID="$(id -g)"
HOST_USER_SPEC="$HOST_UID:$HOST_GID"
CONTAINER_HOME="${VIMAI_CONTAINER_HOME:-/tmp/vimai-home}"
OPENAI_API_KEY="${OPENAI_API_KEY:-${VIMAI_OPENAI_API_KEY:-}}"
OPENAI_BASE_URL="${OPENAI_BASE_URL:-${VIMAI_OPENAI_BASE_URL:-https://api.openai.com/v1}}"
OPENAI_MODEL="${OPENAI_MODEL:-${VIMAI_OPENAI_MODEL:-gpt-4o}}"
OPENAI_MODEL_PROVIDER="${VIMAI_OPENAI_MODEL_PROVIDER:-openai}"
LLAMA_IMAGE="${VIMAI_LLAMA_IMAGE:-ghcr.io/ggml-org/llama.cpp:server}"
MODEL_DOWNLOAD_IMAGE="${VIMAI_MODEL_DOWNLOAD_IMAGE:-docker.io/curlimages/curl:8.12.1}"
LLAMA_MODEL_DIR="${VIMAI_LLAMA_MODEL_DIR:-$REPO_ROOT/models}"
LLAMA_MODEL_FILENAME="${VIMAI_LLAMA_MODEL_FILENAME:-}"
LLAMA_MODEL_ALIAS="${VIMAI_LLAMA_MODEL_ALIAS:-gemma-3-270m}"
LLAMA_MODEL_PROVIDER="${VIMAI_LLAMA_MODEL_PROVIDER:-llama-cpp}"
LLAMA_PORT="${VIMAI_LLAMA_PORT:-8080}"
LLAMA_CONTEXT_SIZE="${VIMAI_LLAMA_CONTEXT_SIZE:-32768}"
LLAMA_REASONING="${VIMAI_LLAMA_REASONING:-off}"
LLAMA_REASONING_FORMAT="${VIMAI_LLAMA_REASONING_FORMAT:-none}"

die() {
  printf '[podman] ERROR: %s\n' "$1" >&2
  exit 1
}

log() {
  printf '[podman] %s\n' "$1" >&2
}

PODMAN_CMD=()

detect_podman() {
  if [[ ${#PODMAN_CMD[@]} -gt 0 ]]; then
    return 0
  fi

  if [[ -n "${VIMAI_PODMAN_BIN:-}" ]]; then
    # shellcheck disable=SC2206
    PODMAN_CMD=($VIMAI_PODMAN_BIN)
    return 0
  fi

  # Check if running in distrobox (e.g. feforabox) or if podman is not locally available
  if command -v distrobox-host-exec >/dev/null 2>&1; then
    if [[ -n "${DISTROBOX_ENTERED:-}" || ! -x "$(command -v podman 2>/dev/null || true)" ]]; then
      if distrobox-host-exec podman --version >/dev/null 2>&1; then
        PODMAN_CMD=(distrobox-host-exec podman)
        return 0
      fi
    fi
  fi

  if command -v podman >/dev/null 2>&1; then
    PODMAN_CMD=(podman)
    return 0
  fi

  if command -v distrobox-host-exec >/dev/null 2>&1; then
    if distrobox-host-exec podman --version >/dev/null 2>&1; then
      PODMAN_CMD=(distrobox-host-exec podman)
      return 0
    fi
  fi

  return 1
}

require_podman() {
  detect_podman || die "podman is required (or distrobox-host-exec podman) but was not found in PATH"
}

podman() {
  detect_podman || die "podman is required (or distrobox-host-exec podman) but was not found in PATH"
  if [[ "${PODMAN_CMD[0]}" == "podman" && ${#PODMAN_CMD[@]} -eq 1 ]]; then
    command podman "$@"
  else
    "${PODMAN_CMD[@]}" "$@"
  fi
}

run_in_repo() {
  (
    cd "$REPO_ROOT"
    "$@"
  )
}

ensure_runtime_dir() {
  mkdir -p "$RUNTIME_DIR/agent"
}

ensure_dev_temp_dir() {
  mkdir -p "$DEV_TEMP_ROOT"
  DEV_TEMP_DIR="$(mktemp -d "$DEV_TEMP_ROOT/run-XXXXXX")"
  mkdir -p "$DEV_TEMP_DIR/agent-mode-harness" "$DEV_TEMP_DIR/legacy-runtime-tools" "$DEV_TEMP_DIR/legacy-tool-adapter"
  chmod 0777 "$DEV_TEMP_DIR" "$DEV_TEMP_DIR/agent-mode-harness" "$DEV_TEMP_DIR/legacy-runtime-tools" "$DEV_TEMP_DIR/legacy-tool-adapter"
}

compute_dev_setup_hash() {
  (
    cd "$REPO_ROOT"
    cat package.json package-lock.json packages/agent/package.json packages/ai/package.json packages/tui/package.json | sha256sum | awk '{print $1}'
  )
}

dev_setup_dependencies_ready() {
  local expected_hash="$1"
  local current_hash=""

  if ! run_in_repo podman volume exists "$NODE_MODULES_VOLUME" >/dev/null 2>&1; then
    return 1
  fi

  if [[ ! -f "$DEV_SETUP_STAMP" ]]; then
    return 1
  fi

  current_hash="$(tr -d '[:space:]' < "$DEV_SETUP_STAMP")"
  if [[ "$current_hash" != "$expected_hash" ]]; then
    return 1
  fi

  run_in_repo podman run --rm \
    --network="$NETWORK_MODE" \
    --userns="$CONTAINER_USERNS" \
    --user "$HOST_USER_SPEC" \
    --env HOME="$CONTAINER_HOME" \
    --env npm_config_cache="$CONTAINER_HOME/.npm" \
    --mount type=bind,src="$REPO_ROOT",target="$WORKSPACE_TARGET""$MOUNT_SUFFIX" \
    --mount type=volume,src="$NODE_MODULES_VOLUME",target="$NODE_MODULES_TARGET" \
    --mount type=bind,src="$RUNTIME_DIR",target="$RUNTIME_TARGET""$MOUNT_SUFFIX" \
    "$IMAGE_NAME" \
    sh -lc 'mkdir -p "$HOME" "$npm_config_cache" && test -x "$0"' "$NODE_MODULES_TARGET/.bin/nodemon"
}

ensure_app_image() {
  require_podman
  if ! run_in_repo podman image exists "$IMAGE_NAME" >/dev/null 2>&1; then
    build_image
  fi
}

write_runtime_models_json() {
  cat > "$RUNTIME_DIR/agent/models.json" <<EOF
{
  "providers": {
    "$OPENAI_MODEL_PROVIDER": {
      "baseUrl": "$OPENAI_BASE_URL",
      "api": "openai-completions",
      "apiKey": "${OPENAI_API_KEY:-OPENAI_API_KEY}",
      "compat": {
        "supportsDeveloperRole": false,
        "supportsReasoningEffort": false
      },
      "models": [
        {
          "id": "$OPENAI_MODEL",
          "name": "$OPENAI_MODEL",
          "reasoning": false,
          "input": ["text"],
          "contextWindow": 128000,
          "maxTokens": 4096,
          "cost": { "input": 0, "output": 0, "cacheRead": 0, "cacheWrite": 0 }
        }
EOF
  if [[ "$OPENAI_MODEL" != "gpt-4o" ]]; then
    cat >> "$RUNTIME_DIR/agent/models.json" <<EOF
        ,{
          "id": "gpt-4o",
          "name": "GPT-4o",
          "reasoning": false,
          "input": ["text"],
          "contextWindow": 128000,
          "maxTokens": 4096,
          "cost": { "input": 0, "output": 0, "cacheRead": 0, "cacheWrite": 0 }
        }
EOF
  fi
  if [[ "$OPENAI_MODEL" != "gpt-4o-mini" ]]; then
    cat >> "$RUNTIME_DIR/agent/models.json" <<EOF
        ,{
          "id": "gpt-4o-mini",
          "name": "GPT-4o mini",
          "reasoning": false,
          "input": ["text"],
          "contextWindow": 128000,
          "maxTokens": 4096,
          "cost": { "input": 0, "output": 0, "cacheRead": 0, "cacheWrite": 0 }
        }
EOF
  fi
  cat >> "$RUNTIME_DIR/agent/models.json" <<EOF
      ]
    }
  }
}
EOF
}

write_runtime_settings_json() {
  cat > "$RUNTIME_DIR/agent/settings.json" <<EOF
{
  "defaultProvider": "$OPENAI_MODEL_PROVIDER",
  "defaultModel": "$OPENAI_MODEL"
}
EOF
}

write_runtime_auth_json() {
  if [[ -n "$OPENAI_API_KEY" ]]; then
    cat > "$RUNTIME_DIR/agent/auth.json" <<EOF
{
  "$OPENAI_MODEL_PROVIDER": {
    "type": "api_key",
    "key": "$OPENAI_API_KEY"
  }
}
EOF
    chmod 600 "$RUNTIME_DIR/agent/auth.json" 2>/dev/null || true
  fi
}

ensure_runtime_config() {
  ensure_runtime_dir
  write_runtime_models_json
  write_runtime_settings_json
  write_runtime_auth_json
}

resolve_local_model_path() {
  local explicit_path="${VIMAI_LLAMA_MODEL_FILE:-}"
  if [[ -n "$explicit_path" ]]; then
    if [[ "$explicit_path" = /* ]]; then
      [[ -f "$explicit_path" ]] || return 1
      printf '%s\n' "$explicit_path"
      return 0
    fi

    [[ -f "$LLAMA_MODEL_DIR/$explicit_path" ]] || return 1
    printf '%s\n' "$LLAMA_MODEL_DIR/$explicit_path"
    return 0
  fi

  if [[ -f "$LLAMA_MODEL_DIR/$LLAMA_MODEL_FILENAME" ]]; then
    printf '%s\n' "$LLAMA_MODEL_DIR/$LLAMA_MODEL_FILENAME"
    return 0
  fi

  [[ -d "$LLAMA_MODEL_DIR" ]] || return 1

  local discovered
  discovered="$(find "$LLAMA_MODEL_DIR" -maxdepth 1 -type f -name '*.gguf' | sort | head -n 1 || true)"
  [[ -n "$discovered" ]] || return 1
  printf '%s\n' "$discovered"
}

ensure_image() {
  local image="$1"
  if ! run_in_repo podman image exists "$image" >/dev/null 2>&1; then
    log "Pulling image $image"
    run_in_repo podman pull "$image"
  fi
}

ensure_model_path() {
  local model_path
  model_path="$(resolve_local_model_path || true)"
  if [[ -n "$model_path" ]]; then
    log "Using local model $model_path"
    printf '%s\n' "$model_path"
    return 0
  fi

  local expected_path="$LLAMA_MODEL_DIR/$LLAMA_MODEL_FILENAME"
  if [[ -n "${VIMAI_LLAMA_MODEL_FILE:-}" ]]; then
    if [[ "$VIMAI_LLAMA_MODEL_FILE" = /* ]]; then
      expected_path="$VIMAI_LLAMA_MODEL_FILE"
    else
      expected_path="$LLAMA_MODEL_DIR/$VIMAI_LLAMA_MODEL_FILE"
    fi
  fi

  die "Local model file not found at path: '$expected_path' (or in directory: '$LLAMA_MODEL_DIR'). Expected model format: GGUF (.gguf file)."
}

wait_for_llama() {
  local attempts=30
  local attempt
  ensure_image "$MODEL_DOWNLOAD_IMAGE"
  for (( attempt=1; attempt<=attempts; attempt+=1 )); do
    if run_in_repo podman run --rm --network="$NETWORK_MODE" "$MODEL_DOWNLOAD_IMAGE" -fsS "http://127.0.0.1:$LLAMA_PORT/v1/models" >/dev/null 2>&1; then
      return 0
    fi
    sleep 1
  done

  run_in_repo podman logs "$LLAMA_CONTAINER_NAME" || true
  die "llama.cpp server did not become ready on port $LLAMA_PORT"
}

start_llama_container() {
  local model_path="$1"
  local model_basename
  model_basename="$(basename "$model_path")"

  ensure_image "$LLAMA_IMAGE"
  log "Starting llama.cpp container $LLAMA_CONTAINER_NAME (reasoning: ${LLAMA_REASONING:-off}, reasoning-format: ${LLAMA_REASONING_FORMAT:-none})"

  local extra_args=()
  if [[ -n "${LLAMA_REASONING:-}" ]]; then
    extra_args+=("--reasoning" "$LLAMA_REASONING")
  fi
  if [[ -n "${LLAMA_REASONING_FORMAT:-}" ]]; then
    extra_args+=("--reasoning-format" "$LLAMA_REASONING_FORMAT")
  fi

  run_in_repo podman run -d --replace --name "$LLAMA_CONTAINER_NAME" \
    --network="$NETWORK_MODE" \
    --mount type=bind,src="$LLAMA_MODEL_DIR",target=/models"$MOUNT_SUFFIX" \
    "$LLAMA_IMAGE" \
    -m "/models/$model_basename" \
    --alias "$LLAMA_MODEL_ALIAS" \
    --host 0.0.0.0 \
    --port "$LLAMA_PORT" \
    -c "$LLAMA_CONTEXT_SIZE" \
    "${extra_args[@]}" >/dev/null

  wait_for_llama
}

bootstrap_llama() {
  local model_path
  require_podman
  ensure_runtime_config
  model_path="$(ensure_model_path)"
  start_llama_container "$model_path"
}

stop_llama_container() {
  require_podman
  if run_in_repo podman container exists "$LLAMA_CONTAINER_NAME" >/dev/null 2>&1; then
    log "Stopping llama.cpp container $LLAMA_CONTAINER_NAME"
    run_in_repo podman rm -f "$LLAMA_CONTAINER_NAME" >/dev/null 2>&1 || true
  fi
}

build_image() {
  local previous_image_id
  local next_image_id

  require_podman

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

ensure_dev_setup_ready() {
  local expected_hash
  ensure_runtime_dir
  expected_hash="$(compute_dev_setup_hash)"

  if ! dev_setup_dependencies_ready "$expected_hash"; then
    run_dev_setup
  fi
}

run_app() {
  ensure_app_image
  ensure_runtime_config
  log "Starting container $APP_CONTAINER_NAME"
  local parent_dir
  parent_dir="$(cd "$REPO_ROOT/.." && pwd)"
  if [[ "$#" -eq 0 ]]; then
    run_in_repo podman run --rm -it --replace --name "$APP_CONTAINER_NAME" \
      --network="$NETWORK_MODE" \
      --userns="$CONTAINER_USERNS" \
      --user "$HOST_USER_SPEC" \
      --env HOME="$CONTAINER_HOME" \
      --env OPENAI_API_KEY="$OPENAI_API_KEY" \
      --env OPENAI_BASE_URL="$OPENAI_BASE_URL" \
      --env OPENAI_MODEL="$OPENAI_MODEL" \
      --mount type=bind,src="$REPO_ROOT",target="$WORKSPACE_TARGET""$MOUNT_SUFFIX" \
      --mount type=bind,src="$parent_dir",target="$parent_dir""$MOUNT_SUFFIX" \
      --mount type=bind,src="$RUNTIME_DIR",target="$RUNTIME_TARGET""$MOUNT_SUFFIX" \
      "$IMAGE_NAME"
    return
  fi

  run_in_repo podman run --rm -it --replace --name "$APP_CONTAINER_NAME" \
    --network="$NETWORK_MODE" \
    --userns="$CONTAINER_USERNS" \
    --user "$HOST_USER_SPEC" \
    --env HOME="$CONTAINER_HOME" \
    --env OPENAI_API_KEY="$OPENAI_API_KEY" \
    --env OPENAI_BASE_URL="$OPENAI_BASE_URL" \
    --env OPENAI_MODEL="$OPENAI_MODEL" \
    --mount type=bind,src="$REPO_ROOT",target="$WORKSPACE_TARGET""$MOUNT_SUFFIX" \
    --mount type=bind,src="$parent_dir",target="$parent_dir""$MOUNT_SUFFIX" \
    --mount type=bind,src="$RUNTIME_DIR",target="$RUNTIME_TARGET""$MOUNT_SUFFIX" \
    "$IMAGE_NAME" node dist/src/index.js "$@"
}

run_dev_setup() {
  build_image
  ensure_runtime_config
  log "Preparing dependencies volume $NODE_MODULES_VOLUME from image $IMAGE_NAME"
  if run_in_repo podman volume exists "$NODE_MODULES_VOLUME" >/dev/null 2>&1; then
    run_in_repo podman volume rm -f "$NODE_MODULES_VOLUME" >/dev/null 2>&1 || true
  fi

  run_in_repo podman run --rm -it --replace --name "$DEV_SETUP_CONTAINER_NAME" \
    --network="$NETWORK_MODE" \
    --userns="$CONTAINER_USERNS" \
    --user "$HOST_USER_SPEC" \
    --env HOME="$CONTAINER_HOME" \
    --env npm_config_cache="$CONTAINER_HOME/.npm" \
    --env OPENAI_API_KEY="$OPENAI_API_KEY" \
    --env OPENAI_BASE_URL="$OPENAI_BASE_URL" \
    --env OPENAI_MODEL="$OPENAI_MODEL" \
    --mount type=volume,src="$NODE_MODULES_VOLUME",target="$NODE_MODULES_TARGET" \
    --mount type=bind,src="$RUNTIME_DIR",target="$RUNTIME_TARGET""$MOUNT_SUFFIX" \
    "$IMAGE_NAME" sh -lc 'mkdir -p "$HOME" "$npm_config_cache" && test -x "$0"' "$NODE_MODULES_TARGET/.bin/nodemon"

  compute_dev_setup_hash > "$DEV_SETUP_STAMP"
}

run_dev() {
  ensure_app_image
  ensure_dev_setup_ready
  ensure_dev_temp_dir
  ensure_runtime_config
  log "Starting bind-mounted dev container $DEV_CONTAINER_NAME"
  local parent_dir
  parent_dir="$(cd "$REPO_ROOT/.." && pwd)"
  run_in_repo podman run --rm -it --replace --name "$DEV_CONTAINER_NAME" \
    --network="$NETWORK_MODE" \
    --userns="$CONTAINER_USERNS" \
    --user "$HOST_USER_SPEC" \
    --env HOME="$CONTAINER_HOME" \
    --env npm_config_cache="$CONTAINER_HOME/.npm" \
    --env OPENAI_API_KEY="$OPENAI_API_KEY" \
    --env OPENAI_BASE_URL="$OPENAI_BASE_URL" \
    --env OPENAI_MODEL="$OPENAI_MODEL" \
    --mount type=bind,src="$REPO_ROOT",target="$WORKSPACE_TARGET""$MOUNT_SUFFIX" \
    --mount type=bind,src="$parent_dir",target="$parent_dir""$MOUNT_SUFFIX" \
    --mount type=volume,src="$NODE_MODULES_VOLUME",target="$NODE_MODULES_TARGET" \
    --mount type=bind,src="$RUNTIME_DIR",target="$RUNTIME_TARGET""$MOUNT_SUFFIX" \
    --mount type=bind,src="$DEV_TEMP_DIR",target="$WORKSPACE_TARGET/temp""$MOUNT_SUFFIX" \
    "$IMAGE_NAME" sh -lc 'mkdir -p "$HOME" "$npm_config_cache" && npm run dev:local'
}

usage() {
  cat <<EOF
Usage: ./scripts/podman.sh <command> [args]

Commands:
  build           Build the image and prune replaced VIMAI images
  run [args...]   Run the compiled app container
  dev-setup       Install dependencies into the dev volumes
  dev             Run npm run dev with bind mounts
  llama-up        Start or replace the llama.cpp sidecar container
  llama-down      Stop the llama.cpp sidecar container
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
    llama-up)
      bootstrap_llama
      ;;
    llama-down)
      stop_llama_container
      ;;
    *)
      usage
      exit 1
      ;;
  esac
}

main "$@"