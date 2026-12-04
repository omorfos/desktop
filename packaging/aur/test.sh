#!/usr/bin/env bash
# Builds and installs a rendered AUR PKGBUILD in a clean Arch Linux
# container and verifies every installed program and file.
#
# Usage: packaging/aur/test.sh DIR
#
# DIR must contain the rendered PKGBUILD (from packaging/aur/render.sh).
# Set CONTAINER=podman to use podman instead of docker.
set -euo pipefail

dir="${1:?usage: test.sh DIR}"
container="${CONTAINER:-docker}"

here="$(cd "$(dirname "$0")" && pwd)"
pkg_dir="$(cd "${dir}" && pwd)"

"${container}" run --rm \
    -v "${pkg_dir}:/pkg:ro" \
    -v "${here}/../test-installed.sh:/test-installed.sh:ro" \
    docker.io/library/archlinux:base-devel \
    bash -euo pipefail -c '
        pacman -Syu --noconfirm
        useradd -m build
        install -o build /pkg/PKGBUILD /home/build/
        printf "build ALL=(ALL) NOPASSWD: /usr/bin/pacman\n" >/etc/sudoers.d/build
        chmod 0440 /etc/sudoers.d/build
        su build -c "cd /home/build && makepkg -si --noconfirm"
        /test-installed.sh aur
    '
