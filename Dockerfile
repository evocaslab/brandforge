# syntax=docker/dockerfile:1.7
# Reproducible brandforge: a pinned resvg (PNG/ICO rendering) and the locked Python dependencies.
#   docker build -t brandforge .
#   docker run --rm -v "$PWD:/work" -w /work brandforge build .
# Base images are pinned by digest; bump a digest on purpose (`docker buildx imagetools inspect <tag>`).

FROM rust:1-slim-bookworm@sha256:7c7d4eb4d05b7781187a327809466cfddf29753f6defdc3d19a0e291951b7a37 AS resvg
ARG RESVG_VERSION=0.45.1
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    cargo install --locked --root /out "resvg@${RESVG_VERSION}"

FROM ghcr.io/astral-sh/uv:0.9@sha256:538e0b39736e7feae937a65983e49d2ab75e1559d35041f9878b7b7e51de91e4 AS uv

FROM python:3.14-slim@sha256:9aaa474097d094040649f2162a627c0049b408f52138d980916788d80f04802f AS runtime
ENV UV_COMPILE_BYTECODE=1 UV_LINK_MODE=copy UV_PYTHON_DOWNLOADS=never PYTHONDONTWRITEBYTECODE=1
COPY --from=uv /uv /usr/local/bin/uv
COPY --from=resvg /out/bin/resvg /usr/local/bin/resvg
WORKDIR /opt/brandforge
COPY pyproject.toml uv.lock README.md ./
COPY src ./src
RUN --mount=type=cache,target=/root/.cache/uv uv sync --locked --no-dev --no-editable
ENV PATH="/opt/brandforge/.venv/bin:${PATH}"
RUN useradd --create-home --uid 10001 brandforge
USER 10001
WORKDIR /work
ENTRYPOINT ["brandforge"]
CMD ["--help"]
