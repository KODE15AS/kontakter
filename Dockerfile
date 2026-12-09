# 1. Flaten: Svelte 5 og TypeScript, bygget med Vite. Feiler en av
#    svelte-check, vitest eller bygget, feiler bildet.
FROM node:24-slim AS flate
WORKDIR /app
COPY frontend/package.json frontend/package-lock.json frontend/
RUN cd frontend && npm ci
COPY frontend frontend
COPY web web
RUN cd frontend && npm run check && npm run test && npm run build

# 2. Programmet. Bygg og kjøring bruker samme Debian-utgave (glibc).
#    Flaten bygges inn i programmet (rust-embed).
FROM rust:1-slim-trixie AS bygg
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src src
COPY migrations migrations
COPY tests tests
COPY --from=flate /app/frontend/dist frontend/dist
RUN cargo build --release --locked

# 3. Prøvene. Bygges bare av sjekk.sh, som kjører dem mot en
#    midlertidig database.
FROM bygg AS prove
RUN cargo test --release --locked --no-run

# 4. Kjøring.
FROM debian:trixie-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*
COPY --from=bygg /app/target/release/tjeneste /usr/local/bin/tjeneste
EXPOSE 8000
CMD ["tjeneste"]
