# syntax=docker/dockerfile:1.7
# Reproducible brandforge: the Rust binary built from the locked dependencies (resvg is compiled in).
#   docker build -t brandforge .
#   docker run --rm -v "$PWD:/work" -w /work brandforge build .
# Base images are pinned by digest; bump a digest on purpose (`docker buildx imagetools inspect <tag>`).

FROM rust:1-slim-bookworm@sha256:7c7d4eb4d05b7781187a327809466cfddf29753f6defdc3d19a0e291951b7a37 AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --release --locked -p evocaslab-brandforge --bin brandforge \
    && install -D target/release/brandforge /out/brandforge

FROM debian:bookworm-slim@sha256:e67eeead736ff7bbe258ef088bff683635c561b1fcfefad0806c1df4ab49ce0e AS runtime
COPY --from=build /out/brandforge /usr/local/bin/brandforge
RUN useradd --create-home --uid 10001 brandforge
USER 10001
WORKDIR /work
ENTRYPOINT ["brandforge"]
CMD ["--help"]
