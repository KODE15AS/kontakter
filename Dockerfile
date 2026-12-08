# Bygg og kjøring bruker samme Debian-utgave (glibc).
FROM rust:1-slim-trixie AS bygg
WORKDIR /app
COPY Cargo.toml ./
COPY src src
# Websiden bygges inn i programmet (include_str! i src/main.rs).
COPY web web
RUN cargo build --release

# Prøvene. Bygges bare av sjekk.sh.
FROM bygg AS prove
RUN cargo test --release

FROM debian:trixie-slim
COPY --from=bygg /app/target/release/tjeneste /usr/local/bin/tjeneste
EXPOSE 8000
CMD ["tjeneste"]
