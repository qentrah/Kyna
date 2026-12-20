# syntax=docker/dockerfile:1
FROM rust:1.98-slim-bookworm AS compiler
WORKDIR /src
COPY Cargo.lock Cargo.toml LICENSE install.sh install.ps1 ./
COPY crates crates
COPY templates templates
RUN cargo build --locked --release -p ky --no-default-features && \
    cp target/release/ky /usr/local/bin/ky && rm -rf target /usr/local/cargo/registry

FROM rust:1.98-slim-bookworm
COPY --from=compiler /usr/local/bin/ky /usr/local/bin/ky
RUN useradd -m -u 10001 kyna && mkdir /work
USER 10001:10001
ENV HOME=/tmp CARGO_HOME=/tmp/cargo CARGO_TARGET_DIR=/tmp/target CARGO_NET_OFFLINE=true
WORKDIR /work
ENTRYPOINT ["ky"]
CMD ["--help"]
