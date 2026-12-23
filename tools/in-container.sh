#!/bin/sh
# Run a command where GnuCOBOL 3.2 and gcobol 16 are: Ubuntu 26.04.
# tools/in-container.sh python3 tools/evidence.py --check
set -eu
cd "$(dirname "$0")/.."
IMAGE=${COBMIGRATE_IMAGE:-cobmigrate-compilers}
docker image inspect "$IMAGE" >/dev/null 2>&1 || docker build -q -t "$IMAGE" - <<'DOCKER'
FROM ubuntu:26.04
RUN apt-get update -q && DEBIAN_FRONTEND=noninteractive apt-get install -y -q --no-install-recommends \
    gnucobol3 gcobol-16 python3
DOCKER
exec docker run --rm -v "$PWD:/work" -w /work -u "$(id -u):$(id -g)" -e PYTHONDONTWRITEBYTECODE=1 "$IMAGE" "$@"
