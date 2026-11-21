# Docker: the reproducible way to run brandkit (pinned resvg, locked dependencies, non-root user).

docker-build:
    DOCKER_BUILDKIT=1 docker build -t brandkit:local .

# Run brandkit in the image on the current directory: `just docker-run build .`
docker-run *ARGS:
    docker run --rm -v "$PWD:/work" -w /work brandkit:local {{ARGS}}
