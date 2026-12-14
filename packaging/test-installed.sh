#!/usr/bin/env bash
# Verifies an installed omorfos package inside a clean container: every
# program answers --version, and the session entry, portal files, PAM
# services, manual pages and licences are where they should be.
#
# Usage: packaging/test-installed.sh [deb|aur]
set -euo pipefail

kind="${1:-deb}"

programs=(
    omorfos
    omorfos-hold
    omorfos-relay
    omorfosctl
    omorfos-panel
    omorfos-launcher
    omorfos-notifications
    omorfos-screenshot
    omorfos-clipboard
    omorfos-recording
    omorfos-session
    omorfos-ask
    omorfos-pinentry
    omorfos-wallpaper
    omorfos-lock
    omorfos-tasks
    xdg-desktop-portal-omorfos
)

for program in "${programs[@]}"; do
    "/usr/bin/${program}" --version
    # Debian (cargo-deb) and Arch (makepkg) both compress manual pages.
    if [ ! -f "/usr/share/man/man1/${program}.1.gz" ] && [ ! -f "/usr/share/man/man1/${program}.1" ]; then
        echo "missing manual page for ${program}" >&2
        exit 1
    fi
done

for section5 in omorfos-config omorfos-keys omorfos-menu omorfos-rules omorfos-theme; do
    if [ ! -f "/usr/share/man/man5/${section5}.5.gz" ] && [ ! -f "/usr/share/man/man5/${section5}.5" ]; then
        echo "missing manual page ${section5}(5)" >&2
        exit 1
    fi
done

files=(
    /usr/share/wayland-sessions/omorfos.desktop
    /usr/share/applications/omorfos-tasks.desktop
    /usr/share/xdg-desktop-portal/portals/omorfos.portal
    /usr/share/xdg-desktop-portal/omorfos-portals.conf
    /usr/lib/systemd/user/omorfos-session.target
    /etc/pam.d/omorfos-lock
    /etc/pam.d/omorfos-lock-fingerprint
    /etc/pam.d/omorfos-lock-key
    /usr/share/doc/omorfos/README.md
    /usr/share/doc/omorfos/theme.css
    /usr/share/doc/omorfos/guide/README.md
    /usr/share/omorfos/schemas/config.schema.json
    /usr/share/bash-completion/completions/omorfosctl
    /usr/share/fish/vendor_completions.d/omorfosctl.fish
)

case "${kind}" in
    deb)
        files+=(
            /usr/share/doc/omorfos/LICENSE-crates
            /usr/share/zsh/vendor-completions/_omorfosctl
        )
        ;;
    aur)
        files+=(
            /usr/share/licenses/omorfos/LICENSE-crates
            /usr/share/zsh/site-functions/_omorfosctl
        )
        ;;
    *)
        echo "usage: test-installed.sh [deb|aur]" >&2
        exit 2
        ;;
esac

for file in "${files[@]}"; do
    if [ ! -f "${file}" ]; then
        echo "missing installed file: ${file}" >&2
        exit 1
    fi
done
