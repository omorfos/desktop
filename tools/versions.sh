#!/bin/bash
# The tools the gates run, at the versions tools/versions names (#218).
#
#   tools/versions.sh check      each tool found is at its version
#   tools/versions.sh workflows  the workflows install those versions
#
# Run from the top of the repository. VERSIONS, WORKFLOWS and REPRODUCE
# name the list, the workflows' directory and reproduce-ci.sh, for the
# tests.
set -uo pipefail
list=${VERSIONS:-tools/versions}
workflows=${WORKFLOWS:-.github/workflows}
reproduce=${REPRODUCE:-tools/reproduce-ci.sh}

# Each tool and its version, a line each.
wanted() {
    grep -vE '^(#|$)' "$list"
}

# The version a tool says it is, or nothing where it is not there.
installed() {
    case $1 in
        gh-actions-lock)
            gh extension list 2>/dev/null |
                awk -F '\t' '$2 == "github/gh-actions-lock" { sub(/^v/, "", $3); print $3 }'
            ;;
        cargo-llvm-cov) cargo-llvm-cov llvm-cov --version 2>/dev/null | awk '{ print $2 }' ;;
        actionlint) actionlint -version 2>/dev/null | head -n 1 ;;
        shellcheck) shellcheck --version 2>/dev/null | awk '/^version:/ { print $2 }' ;;
        shfmt) shfmt --version 2>/dev/null | sed 's/^v//' ;;
        *) "$1" --version 2>/dev/null | awk '{ print $2 }' ;;
    esac
}

# How to have a tool at a version.
how() {
    case $1 in
        gh-actions-lock) echo "gh extension install github/gh-actions-lock --pin v$2" ;;
        actionlint) echo "the linux_amd64 tarball of https://github.com/rhysd/actionlint/releases/tag/v$2, its checksum checked" ;;
        shellcheck) echo "the release of https://github.com/koalaman/shellcheck/releases/tag/v$2, or the system's package at it" ;;
        shfmt) echo "the release of https://github.com/mvdan/sh/releases/tag/v$2, or the system's package at it" ;;
        typos) echo "cargo install typos-cli --version $2 --locked" ;;
        *) echo "cargo install $1 --version $2 --locked" ;;
    esac
}

check() {
    local name version got wrong=0
    while read -r name version; do
        got=$(installed "$name")
        if [ "$got" != "$version" ]; then
            echo "$name is ${got:-not installed}, and the gates want $version: $(how "$name" "$version")"
            wrong=1
        fi
    done < <(wanted)
    return "$wrong"
}

# Every version of `name` the workflows and reproduce-ci.sh pin, a line
# each as `file:line version`, and `file:line none` for one installed at
# whatever is latest.
pins() {
    local name=$1
    grep -rnoE --include='*.yml' "tool: $name(@[0-9.]+)?\$" "$workflows" |
        sed -E "s/:tool: $name@([0-9.]+)\$/ \1/; s/:tool: $name\$/ none/"
    case $name in
        typos | committed)
            grep -rnoE --include='*.yml' "crate-ci/$name@v[0-9.]+" "$workflows" | sed -E "s/:crate-ci\/$name@v/ /"
            ;;
        zizmor)
            grep -rnA2 --include='*.yml' 'zizmorcore/zizmor-action@' "$workflows" |
                sed -nE 's/^(.+)-([0-9]+)-[[:space:]]+version: ([0-9.]+)$/\1:\2 \3/p'
            ;;
        gh-actions-lock)
            grep -rnoE --include='*.yml' 'github/gh-actions-lock --pin v[0-9.]+' "$workflows" |
                sed -E 's/:github\/gh-actions-lock --pin v/ /'
            ;;
        cargo-llvm-cov)
            grep -noE 'cargo-llvm-cov/releases/(download/v[0-9.]+|latest)' "$reproduce" |
                sed -E "s|^|$reproduce:|; s|:cargo-llvm-cov/releases/download/v| |; s|:cargo-llvm-cov/releases/latest| none|"
            ;;
    esac
}

pinned() {
    local name version where got wrong=0
    while read -r name version; do
        while read -r where got; do
            if [ "$got" != "$version" ]; then
                echo "$where has $name at $got, and tools/versions has $version"
                wrong=1
            fi
        done < <(pins "$name")
    done < <(wanted)
    # What the action of cargo-deny runs is its own, at no version said.
    if grep -rnq --include='*.yml' 'cargo-deny-action' "$workflows"; then
        echo "a workflow runs cargo-deny's action, whose version is its own: install cargo-deny at its version and run cargo deny check"
        wrong=1
    fi
    return "$wrong"
}

case ${1:-} in
    check) check ;;
    workflows) pinned ;;
    *)
        echo "usage: tools/versions.sh check|workflows" >&2
        exit 2
        ;;
esac
