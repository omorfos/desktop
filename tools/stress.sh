#!/bin/bash
# Runs a test binary many times over, as docs/TESTING.md asks under
# "Stress" after a test that starts a process, watches a file or starts an
# X server: a test that fails only sometimes is a bug, and shows only so.
#
#   tools/stress.sh <runs> <kept> <binary> [what to run]...
#
# Each run's whole output is kept in <kept> as run-<n>.log if it failed,
# and thrown away if it passed. Of each run that failed it names the tests
# that failed, says how it ended where that was not as a run whose tests
# failed ends, and what it said last where it names none. A run not over
# in STRESS_WITHIN seconds (1200, twenty minutes, as the nightly stress
# run has it) is stopped, names the tests still running, and fails alone:
# the runs after it go on. Once two runs were not over in time, the runs
# after them are not made, and count as failed: a test that waits for good
# every time would otherwise hold the gates for runs times twenty minutes.
# It fails if any run did. `tools/gates.sh stress` builds what is to be
# run and runs this.
set -uo pipefail

usage() {
    echo "usage: $0 <runs> <kept> <binary> [what to run]..." >&2
    exit 2
}

runs=${1:-}
[[ "$runs" =~ ^[1-9][0-9]*$ ]] || usage
[ $# -ge 3 ] || usage
kept=$2
within=${STRESS_WITHIN:-1200}
[[ "$within" =~ ^[1-9][0-9]*$ ]] || usage
shift 2
mkdir -p "$kept"

# The tests a run's output names as failed: in the line of each result,
# and in the list libtest ends with, which another test's output breaking
# into a line of result does not reach.
named() {
    {
        sed -n 's/^test \(.*\) \.\.\. FAILED$/\1/p' "$1"
        awk '/^failures:$/ { list = ""; within = 1; next }
            within && /^    [^ ]/ { sub(/^    /, ""); list = list $0 "\n"; next }
            within && /^$/ && list == "" { next }
            { within = 0 }
            END { printf "%s", list }' "$1"
    } | sort -u
}

# Milliseconds, now.
now() {
    local seconds=${EPOCHREALTIME%[.,]*} fraction=${EPOCHREALTIME#*[.,]}
    echo $((seconds * 1000 + 10#${fraction:0:3}))
}

failed=0 hung=0
for run in $(seq 1 "$runs"); do
    out="$kept/run-$run.log"
    began=$(now)
    timeout --kill-after=60 "$within" "$@" </dev/null >"$out" 2>&1
    status=$?
    took=$(($(now) - began))
    if [ "$status" = 0 ]; then
        rm -f "$out"
        continue
    fi
    failed=$((failed + 1))
    mapfile -t names < <(named "$out")
    # Stopped by `timeout`, and not killed by anything else, as by the
    # kernel short of memory, which ends it with what `timeout` ends one
    # with after its last warning.
    if { [ "$status" = 124 ] || [ "$status" = 137 ]; } && [ "$took" -ge $((within * 1000)) ]; then
        hung=$((hung + 1))
        echo "run $run was not over in ${within}s, the whole of it in $out; still running:"
        grep "has been running for over" "$out" | tail -10 | sed 's/^/  /'
        [ ${#names[@]} = 0 ] || printf '  failed: %s\n' "${names[@]}"
        if [ "$hung" = 2 ] && [ "$run" -lt "$runs" ]; then
            echo "  two runs were not over in time: the $((runs - run)) runs after it are not made, and count as failed"
            failed=$((failed + runs - run))
            break
        fi
        continue
    fi
    echo "run $run failed, the whole of it in $out:"
    [ ${#names[@]} = 0 ] || printf '  failed: %s\n' "${names[@]}"
    if [ ${#names[@]} = 0 ]; then
        echo "  no test is named as failed; it ended with $status, saying last:"
        tail -5 "$out" | sed 's/^/  /'
    elif [ "$status" != 101 ]; then
        echo "  and it ended with $status, not as a run whose tests failed does"
    fi
done
rmdir "$kept" 2>/dev/null
echo "$((runs - failed)) of $runs runs passed"
[ "$failed" = 0 ]
