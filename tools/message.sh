#!/bin/bash
# Holds one commit message, in `file`, to what AGENTS.md asks of it: what
# `committed` checks, as CI runs it, by `committed.toml`, so that a subject
# too long is found as it is written and not first by CI (#237); and what
# it does not check, a body after its subject, which says why, and no word
# `typos` knows to be misspelt. A line of git's own, a comment, is not part
# of it, and nor are trailers, as `Fixes #214`, which say no why. A fix-up
# or a squash, to be folded into a commit before it is pushed, keeps that
# commit's message, already held to all this, and committed would refuse
# it: it is not given to committed; a rewording (`amend!`) is held to the
# message it puts in place. Run by the commit-msg hook, and by CI for each
# commit of a pull request.
#
#   tools/message.sh <file>
set -uo pipefail
file=${1:?message.sh <file>}
if ! command -v typos >/dev/null; then
    echo "message.sh: typos is not installed, so the spelling cannot be checked"
    exit 2
fi
if ! command -v committed >/dev/null; then
    echo "message.sh: committed is not installed, so the message cannot be checked as CI does"
    exit 2
fi
config="$(dirname "$0")/../committed.toml"
text=$(grep -v '^#' "$file")
# The body: what follows the subject, but trailers.
body=$(printf '%s\n' "$text" | sed '1d' |
    grep -v -E '^[A-Za-z][A-Za-z-]*: |^(Fixes|Closes|Resolves|Part of) #[0-9]+' |
    grep -c '[^[:space:]]')
failed=0
if [ "$body" -eq 0 ]; then
    echo "message.sh: the message has no body; say why the change is made"
    failed=1
fi
if ! printf '%s\n' "$text" | typos -; then
    echo "message.sh: a word of the message is misspelt"
    failed=1
fi
# What committed is given: the message, or the one a rewording puts in place.
case "$text" in
    "fixup! "* | "squash! "*) conventional="" ;;
    "amend! "*) conventional=$(printf '%s\n' "$text" | sed '1,2d') ;;
    *) conventional=$text ;;
esac
if [ -n "$conventional" ] &&
    ! printf '%s\n' "$conventional" |
    committed --config "$config" --no-merge-commit --commit-file -; then
    echo "message.sh: the message is not as committed.toml asks"
    failed=1
fi
exit "$failed"
