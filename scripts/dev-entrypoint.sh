#!/usr/bin/env bash
set -e

mkdir -p "$HOME" "$npm_config_cache" /workspace/.vimai/agent

if [ ! -f /workspace/.vimai/agent/models.json ]; then
  cat <<EOF > /workspace/.vimai/agent/models.json
{
  "providers": {
    "$OPENAI_MODEL_PROVIDER": {
      "baseUrl": "$OPENAI_BASE_URL",
      "api": "openai-completions",
      "apiKey": "$OPENAI_API_KEY",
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
      ]
    }
  }
}
EOF
fi

if [ ! -f /workspace/.vimai/agent/settings.json ]; then
  cat <<EOF > /workspace/.vimai/agent/settings.json
{
  "defaultProvider": "$OPENAI_MODEL_PROVIDER",
  "defaultModel": "$OPENAI_MODEL"
}
EOF
fi

if [ ! -f /workspace/.vimai/agent/auth.json ]; then
  cat <<EOF > /workspace/.vimai/agent/auth.json
{
  "$OPENAI_MODEL_PROVIDER": {
    "type": "api_key",
    "key": "$OPENAI_API_KEY"
  }
}
EOF
  chmod 600 /workspace/.vimai/agent/auth.json 
fi

exec npm run dev:local

