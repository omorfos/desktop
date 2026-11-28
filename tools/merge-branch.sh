#!/bin/bash
# Ends the handover routine for the branch checked out (#218): refuses
# unless the gates passed on what is committed, then checks the messages,
# merges into main by fast-forward, deletes the branch, and says how far
# main is ahead of origin/main. Never pushes.
#
#   tools/merge-branch.sh   the branch checked out
#
# Needs, from tools/gate.sh (GATE_STATE, ~/.cache/omorfos-gates), `commit`
# or `push` PASSED on the tree HEAD holds; then `tools/gate.sh push` on
# main, before it is pushed. COMMITTED names committed, for the tests.
set -euo pipefail

state=${GATE_STATE:-$HOME/.cache/omorfos-gates}
committed=${COMMITTED:-$HOME/.cargo/bin/committed}
top=$(git rev-parse --show-toplevel)
cd "$top"

branch=$(git branch --show-current)
[ -n "$branch" ] && [ "$branch" != main ] || {
    echo "merge-branch: check out the branch to merge, not main" >&2
    exit 2
}
# Nothing but the report left uncommitted.
dirty=$(git status --porcelain | grep -v '^?? omorfos-report.txt$' || true)
[ -z "$dirty" ] || {
    echo "merge-branch: uncommitted changes:" >&2
    echo "$dirty" >&2
    exit 2
}
tree=$(git rev-parse 'HEAD^{tree}')

# A tier's record, if it passed on `tree`.
passed_on() {
    local file="$state/$1"
    [ -f "$file" ] && grep -q "^$1 PASSED tree=$tree " "$file"
}
passed_on commit || passed_on push || {
    echo "merge-branch: the commit tier has not passed on the tree HEAD holds; tools/gate.sh commit first" >&2
    cat "$state/commit" 2>/dev/null >&2 || true
    exit 2
}
"$committed" --config committed.toml main..HEAD
# No attribution in a message, whatever a tool asked for.
attributed=$(git log --format='%h %s' -i -E \
    --grep='^(Claude-Session|Co-Authored-By):|claude\.ai/code|Generated with' main..HEAD)
[ -z "$attributed" ] || {
    echo "merge-branch: attribution in these commit messages; take it out:" >&2
    echo "$attributed" >&2
    exit 2
}
git switch -q main
git merge -q --ff-only "$branch"
git branch -q -d "$branch"
echo "main is $(git rev-list --count origin/main..main) commits ahead of origin/main"
echo "next: tools/gate.sh push on main, before it is pushed"
