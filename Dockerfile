FROM docker.io/library/node:slim

ENV DEBIAN_FRONTEND=noninteractive \
    NODE_ENV=development \
    TERM=xterm-256color \
    COLORTERM=truecolor \
    VIMAI_CODING_AGENT_DIR=/workspace/.vimai/agent

RUN apt-get update \
    && apt-get install -y --no-install-recommends \
        build-essential \
        ca-certificates \
        git \
        neovim \
        python3 \
        unzip \
        util-linux \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /workspace

RUN mkdir -p /workspace/.vimai \
    && chown -R node:node /workspace

USER node

COPY --chown=node:node package*.json ./
COPY --chown=node:node packages/ai/package*.json ./packages/ai/
COPY --chown=node:node packages/tui/package*.json ./packages/tui/
COPY --chown=node:node packages/agent/package*.json ./packages/agent/

RUN npm install && \
    npm install --prefix packages/ai && \
    npm install --prefix packages/tui && \
    npm install --prefix packages/agent

COPY --chown=node:node . .

RUN npm run build:app-local

CMD ["node", "dist/src/index.js"]