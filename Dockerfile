FROM docker.io/library/node:22-bookworm-slim

ENV DEBIAN_FRONTEND=noninteractive \
    NODE_ENV=development \
    TERM=xterm-256color

RUN apt-get update \
    && apt-get install -y --no-install-recommends \
        build-essential \
        git \
        neovim \
        python3 \
        unzip \
        util-linux \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /workspace

RUN chown node:node /workspace

USER node

COPY --chown=node:node package*.json ./

RUN npm install

COPY --chown=node:node . .

CMD ["npm", "start"]