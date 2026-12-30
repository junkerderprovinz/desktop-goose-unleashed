# Desktop Goose Unleashed: the goose in the browser, with an agent on the server
#
# GitHub:  https://github.com/junkerderprovinz/desktop-goose-unleashed
# Image:   ghcr.io/junkerderprovinz/desktop-goose-unleashed
# License: AGPL-3.0-only

ARG BUILDPLATFORM

FROM docker:29.10.2-cli@sha256:cc8dfc3346c62e18fef4a763004e6a4a09edbe23c2796b5a531bc416fea27439 AS docker-cli

FROM ghcr.io/astral-sh/uv:0.14.0@sha256:63f073253f2826c7776cfd6072c08003422c4ada0ed87c7edc734ad2358f2c7f AS uv

# Built for the platform of the image, and on the Debian release of its last stage,
# because a program linked against a newer glibc does not start there.
FROM rust:1.100.1-slim-bookworm@sha256:47145dcd375f5f2a29b245a79009b5a341c6001cf42e9bff5f5e5ab9f4abf16a AS server
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY xtask ./xtask
RUN cargo build --release --locked --package goose-server

# The pages are the same for every platform, so they build once on the runner's
# own one instead of under emulation.
FROM --platform=$BUILDPLATFORM rust:1.100.1-slim-bookworm@sha256:47145dcd375f5f2a29b245a79009b5a341c6001cf42e9bff5f5e5ab9f4abf16a AS wasm
WORKDIR /app
RUN rustup target add wasm32-unknown-unknown
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY xtask ./xtask
RUN cargo run --locked --package xtask

FROM --platform=$BUILDPLATFORM node:24-bookworm-slim@sha256:57701ab7c5e907b8a28c043c4ae5dad66156fc2016bc05602f07d688cf2c0202 AS pages
WORKDIR /app
COPY package.json package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY settings ./settings
COPY ui ./ui
COPY src ./src
# The info page takes the versions of what is in here from these three.
COPY Cargo.lock Dockerfile ./
COPY installer/go.mod ./installer/
RUN npm run settings && npm run ui

FROM node:24-bookworm-slim@sha256:57701ab7c5e907b8a28c043c4ae5dad66156fc2016bc05602f07d688cf2c0202
LABEL org.opencontainers.image.title="desktop-goose-unleashed" \
      org.opencontainers.image.description="A naughty goose that is your AI assistant" \
      org.opencontainers.image.source="https://github.com/junkerderprovinz/desktop-goose-unleashed" \
      org.opencontainers.image.licenses="AGPL-3.0-only"
# The upgrade takes the security fixes published since the base image was built.
# git and ps are what agents reach for first, and tini reaps what they leave behind.
RUN apt-get update && apt-get -y upgrade \
  && apt-get install -y --no-install-recommends ca-certificates curl git procps tini tzdata \
  && rm -rf /var/lib/apt/lists/*
# Lets the agent manage the host's containers once somebody mounts the Docker socket.
COPY --from=docker-cli /usr/local/bin/docker /usr/local/bin/docker
# Starts the tools written in Python, such as the one for email.
COPY --from=uv /uv /uvx /usr/local/bin/
WORKDIR /app
COPY LICENSE ./
COPY --from=server /app/target/release/goose-server ./
COPY --from=pages /app/src ./pages
COPY --from=wasm /app/target/pages ./pages
COPY docker/entrypoint.sh docker/print-banner.sh ./
COPY .github/assets/banner-raw.txt /usr/local/share/banner-raw.txt
# The art is checked out with whatever line endings the build machine uses.
RUN tr -d '\r' < /usr/local/share/banner-raw.txt > /usr/local/share/banner.txt \
  && chmod 0755 entrypoint.sh print-banner.sh
# HOME, npm's global folder and the keys from the settings lie in the volume, so an
# agent and its sign-in outlive an update.
ENV PUID=99 \
    PGID=100 \
    UMASK=000 \
    HOST=0.0.0.0 \
    PORT=5173 \
    HOME=/config \
    GOOSE_DATA=/config \
    GOOSE_PAGES=/app/pages \
    NPM_CONFIG_PREFIX=/config/.npm-global \
    PATH=/config/.npm-global/bin:/config/.local/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin
VOLUME /config
EXPOSE 5173
HEALTHCHECK --interval=30s --timeout=3s --start-period=120s --retries=3 \
  CMD curl -fsS -o /dev/null "http://localhost:$PORT/" || exit 1
ENTRYPOINT ["/usr/bin/tini", "--", "/app/entrypoint.sh"]
