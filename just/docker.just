# Docker: the reproducible way to run brandforge (pinned resvg, locked dependencies, non-root user).

docker-build:
    DOCKER_BUILDKIT=1 docker build -t brandforge:local .

# Run brandforge in the image on the current directory: `just docker-run build .`
docker-run *ARGS:
    docker run --rm -v "$PWD:/work" -w /work brandforge:local {{ ARGS }}
