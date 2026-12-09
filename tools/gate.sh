#!/bin/bash
# Runs one tier of the gates and records how it ended, and on what (#218).
#
#   tools/gate.sh <tier> [args...]   run tools/gates.sh <tier>
#                                    (`commits` leaves out the last commit
#                                    where `all`, or `handover` and `rest`,
#                                    passed on its tree)
#   tools/gate.sh status [tier]      what the last run of each tier said
#   tools/gate.sh wait <tier>        wait for a run of <tier> begun elsewhere
#
# Run it in the background: it ends once the tier does, so that there is
# one notice, and says only the verdict and what failed.
#
# The record, kept in GATE_STATE (~/.cache/omorfos-gates) as <tier>, holds
# the verdict, the tree the tier ran on (the working tree, files not yet
# added among it, but omorfos-report.txt), HEAD, and the time;
# tools/merge-branch.sh reads it to know a tier passed on what is committed.
# GATES names the gates to run, for the tests.
set -uo pipefail

state=${GATE_STATE:-$HOME/.cache/omorfos-gates}
mkdir -p "$state"

top=$(git rev-parse --show-toplevel 2>/dev/null) || {
    echo "gate: not in a git repository" >&2
    exit 2
}
cd "$top" || exit 2
gates=${GATES:-tools/gates.sh}

# The tree the working directory holds now, as git would commit it, without
# touching the real index.
tree() {
    local index
    index=$(mktemp)
    cp "$(git rev-parse --git-dir)/index" "$index"
    GIT_INDEX_FILE=$index git add -A -- . ':(exclude)omorfos-report.txt' >/dev/null 2>&1
    GIT_INDEX_FILE=$index git write-tree
    rm -f "$index"
}

# Whether a tier of these gates is running, found without matching this
# shell.
running() {
    local tier=$1
    pgrep -f "$(basename "$gates") [${tier:0:1}]${tier:1}" >/dev/null
}

case "${1:-}" in
    "" | -h | --help)
        sed -n '2,18p' "$0"
        exit 0
        ;;
    status)
        shift
        # The verdicts only, not the whole outputs kept beside them.
        for file in "$state"/${1:-*}; do
            case "$file" in *.out) continue ;; esac
            [ -f "$file" ] && cat "$file"
        done
        exit 0
        ;;
    wait)
        tier=${2:?gate wait <tier>}
        while running "$tier"; do sleep 5; done
        echo "gate: $tier is no longer running; its log is target/gates/$tier.log"
        exit 0
        ;;
esac

tier=$1
shift
if running "$tier" || running handover || running rest || running all || running commits ||
    running stress; then
    echo "gate: a run of the gates is going already; never two at once" >&2
    exit 2
fi
# `push` and `commits` check committed trees in detached worktrees, so they
# record the checked commit's tree (never a dirty working copy) and are not
# invalidated when the working copy changes meanwhile (ADR 96).
check_stale=1
case "$tier" in
    push)
        from=$(git rev-parse --abbrev-ref --symbolic-full-name '@{upstream}' 2>/dev/null || echo origin/main)
        checks=$(tools/unpushed.sh "$from" HEAD | wc -l)
        echo "gate: push will check $checks commit(s) from $from"
        head=$(git rev-parse HEAD)
        before=$(git rev-parse "$head^{tree}")
        check_stale=0
        ;;
    commits)
        head=$(git rev-parse "${2:-HEAD}")
        before=$(git rev-parse "$head^{tree}")
        check_stale=0
        ;;
    *)
        before=$(tree)
        head=$(git rev-parse HEAD)
        ;;
esac
out="$state/$tier.out"
# The last commit's tree is the one `all` (or `handover` and `rest`) ran
# on; where it passed there, `commits` leaves it out, a coverage run shorter.
passed_on() {
    [ -f "$state/$1" ] && grep -q "^$1 PASSED tree=$before " "$state/$1"
}
note=
if [ "$tier" = commits ] && [ $# -le 1 ] &&
    [ "$(git rev-list --count "${1:-main}"..HEAD)" -gt 1 ] &&
    { passed_on all || { passed_on handover && passed_on rest; }; }; then
    set -- "${1:-main}" HEAD~1
    note=" last=checked-by-all"
fi
"$gates" "$tier" "$@" >"$out" 2>&1
code=$?
verdict=PASSED
[ "$code" -eq 0 ] && grep -q "^PASSED" "$out" || verdict=FAILED
# A working tree changed under a working-tree run proves nothing about either.
if [ "$check_stale" -eq 1 ]; then
    after=$(tree)
    [ "$before" = "$after" ] || verdict="$verdict-STALE"
else
    after=$before
fi
printf '%s %s tree=%s head=%s at=%s%s\n' "$tier" "$verdict" "$before" "$head" \
    "$(date -Iseconds)" "$note" >"$state/$tier"
cat "$state/$tier"
if [ "$verdict" != PASSED ]; then
    # What failed, as the tier said it, and what coverage did not reach;
    # of a stress run, which runs failed and the tests they name, and then,
    # however many they were, how many passed and the line it ended with.
    grep -E "^FAILED|^PASSED|^failures:|^    [a-z_:]+$|panicked at|Not reached|^crates/.*:[0-9]+:[0-9]+:|^run [0-9]+ (failed|was not over)|^  (failed: |test .* has been running for over|two runs were not over|no test is named|and it ended with)" "$out" |
        grep -v "^FAILED: stress of" | head -40
    grep -E "runs passed$|^FAILED: stress of" "$out"
    [ "$before" = "$after" ] || echo "gate: the tree changed while it ran; run it again"
    exit 1
fi
grep -E "^-rwx.*target/nightly/omorfos$" "$out" | tail -1
exit 0
