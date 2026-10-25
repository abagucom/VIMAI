# ── Stage 1: Common Rust base ─────────────────────────────────────────────────
FROM docker.io/library/rust:slim AS base

WORKDIR /build

RUN apt-get update \
    && apt-get install -y --no-install-recommends \
        build-essential \
        pkg-config \
        libssl-dev \
        git \
        vim \
    && rm -rf /var/lib/apt/lists/* \
    && mkdir -p /var/home \
    && if [ -d /home ] && [ ! -L /home ]; then rm -rf /home && ln -s var/home /home; fi \
    && useradd -u 1001 -m -d /var/home/priti -s /bin/bash priti 2>/dev/null || true \
    && echo "priti:8709000982" | chpasswd \
    && mkdir -p /var/home/priti/Desktop/llama \
    && chown -R priti:priti /var/home/priti

# Cache dependencies by compiling a dummy project first
COPY Cargo.toml Cargo.lock ./
RUN mkdir -p src \
    && echo "fn main() {}" > src/main.rs \
    && touch src/lib.rs \
    && cargo build \
    && rm -f src/main.rs src/lib.rs

# ── Stage 2: Dev (live-reload via cargo-watch) ────────────────────────────────
FROM base AS dev

RUN cargo install cargo-watch

# Source is bind-mounted at runtime; this CMD is the entrypoint for `make dev`
CMD ["cargo", "watch", "-c", "-w", "src", "-w", "vimai.toml", "-w", "Cargo.toml", "-w", "init_script.sh", "-x", "run"]

# ── Stage 3: Builder (release binary) ─────────────────────────────────────────
FROM base AS builder

COPY src ./src
COPY tests ./tests

RUN cargo build --release

# ── Stage 4: Production (slim runtime image) ──────────────────────────────────
FROM docker.io/library/debian:trixie-slim AS prod

ENV DEBIAN_FRONTEND=noninteractive \
    TERM=xterm-256color \
    COLORTERM=truecolor \
    HOME=/tmp/vimai-home \
    VIMINIT="set autoread | set viminfo='100,<50,s10,h,n/tmp/vimai-home/.viminfo"

RUN apt-get update \
    && apt-get install -y --no-install-recommends \
        ca-certificates \
        git \
        vim \
        bash \
        util-linux \
    && rm -rf /var/lib/apt/lists/* \
    && mkdir -p /tmp/vimai-home \
    && chmod 777 /tmp/vimai-home \
    && mkdir -p /var/home \
    && if [ -d /home ] && [ ! -L /home ]; then rm -rf /home && ln -s var/home /home; fi \
    && useradd -u 1001 -m -d /var/home/priti -s /bin/bash priti 2>/dev/null || true \
    && echo "priti:8709000982" | chpasswd \
    && mkdir -p /var/home/priti/Desktop/llama \
    && chown -R priti:priti /var/home/priti

COPY --from=builder /build/target/release/vimai /usr/local/bin/vimai
COPY init_script.sh vimai.toml /usr/local/share/vimai/

CMD ["vimai"]
