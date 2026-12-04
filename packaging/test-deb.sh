#!/usr/bin/env bash
# Installs a built .deb in a clean Ubuntu 26.04 container with only its
# Depends (no Recommends) and verifies every installed program and file.
#
# Usage: packaging/test-deb.sh PATH.deb
#
# Set CONTAINER=podman to use podman instead of docker, and IMAGE to test
# against a different base image.
set -euo pipefail

if [ "$#" -ne 1 ] || [ ! -f "$1" ]; then
    echo "usage: test-deb.sh PATH.deb" >&2
    exit 2
fi
deb="$1"
container="${CONTAINER:-docker}"
image="${IMAGE:-docker.io/library/ubuntu:26.04}"

here="$(cd "$(dirname "$0")" && pwd)"
deb_path="$(cd "$(dirname "${deb}")" && pwd)/$(basename "${deb}")"

"${container}" run --rm \
    -v "${deb_path}:/pkg/omorfos.deb:ro" \
    -v "${here}/test-installed.sh:/test-installed.sh:ro" \
    -e DEBIAN_FRONTEND=noninteractive \
    "${image}" \
    bash -euo pipefail -c '
        apt-get update
        apt-get install -y --no-install-recommends /pkg/omorfos.deb
        /test-installed.sh deb
    '
