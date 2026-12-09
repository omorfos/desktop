#!/bin/bash
# The tests of stress.sh, with stand-in test binaries made for them and
# thrown away. Run by the gates and by CI. Run from the top of the
# repository.
set -uo pipefail
script=$PWD/tools/stress.sh
failed=0
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT

# Stand-ins for a test binary, each saying what libtest says:
# - passes: passes, and given EXPECT, fails if asked for anything else,
#   each word it was given said apart;
# - fails: fails a test, naming it in the line of its result and in the
#   list at the end;
# - listed: fails a test whose line of result another's output broke, so
#   that only the list at the end names it;
# - sometimes: fails every other run;
# - crashes: ends without a word of which test failed, as one that
#   crashed does;
# - fails-then-crashes: names a test that failed, then crashes;
# - hangs: on its second run, says a test has been running long, and
#   waits for good;
# - always-hangs: waits for good on every run;
# - killed: is killed from outside, as by the kernel short of memory;
# - fails-then-hangs: names a test that failed, then waits for good.
cat >"$dir/passes" <<'BINARY'
#!/bin/bash
asked=$(for word in "$@"; do printf '<%s>' "$word"; done)
if [ -n "${EXPECT+set}" ] && [ "$asked" != "$EXPECT" ]; then
    echo "asked for $asked, not $EXPECT"
    exit 1
fi
echo "test a::passes ... ok"
BINARY
cat >"$dir/fails" <<'BINARY'
#!/bin/bash
echo "test a::passes ... ok"
echo "test a::fails ... FAILED"
echo "thread 'a::fails' panicked"
printf '\nfailures:\n    a::fails\n\n'
exit 101
BINARY
cat >"$dir/listed" <<'BINARY'
#!/bin/bash
echo "test a::broken ... said by another FAILED with more"
printf '\nfailures:\n\n---- a::broken stdout ----\n\nfailures:\n    a::broken\n\n'
exit 101
BINARY
cat >"$dir/sometimes" <<'BINARY'
#!/bin/bash
count=$(($(cat "$(dirname "$0")/count" 2>/dev/null || echo 0) + 1))
echo "$count" >"$(dirname "$0")/count"
if [ $((count % 2)) -eq 0 ]; then
    echo "test a::flaky ... FAILED"
    exit 101
fi
echo "test a::flaky ... ok"
BINARY
cat >"$dir/crashes" <<'BINARY'
#!/bin/bash
echo "running 1 test"
echo "the last thing it said"
exit 139
BINARY
cat >"$dir/fails-then-crashes" <<'BINARY'
#!/bin/bash
echo "test a::fails ... FAILED"
exit 139
BINARY
cat >"$dir/hangs" <<'BINARY'
#!/bin/bash
count=$(($(cat "$(dirname "$0")/hung" 2>/dev/null || echo 0) + 1))
echo "$count" >"$(dirname "$0")/hung"
if [ "$count" = 2 ]; then
    echo "test a::slow has been running for over 60 seconds"
    exec sleep 600
fi
echo "test a::slow ... ok"
BINARY
cat >"$dir/always-hangs" <<'BINARY'
#!/bin/bash
exec sleep 600
BINARY
cat >"$dir/killed" <<'BINARY'
#!/bin/bash
echo "test a::big ... "
kill -9 $$
BINARY
cat >"$dir/fails-then-hangs" <<'BINARY'
#!/bin/bash
echo "test a::fails ... FAILED"
exec sleep 600
BINARY
chmod +x "$dir"/passes "$dir"/fails "$dir"/listed "$dir"/sometimes "$dir"/crashes \
    "$dir"/fails-then-crashes "$dir"/hangs "$dir"/always-hangs "$dir"/killed \
    "$dir"/fails-then-hangs

# What stress.sh says, whether it passes, and which runs' logs it kept.
# `says` must be in what it said, and `not` must not.
outcome() {
    local name=$1 passes=$2 says=$3 not=$4 kept=$5 got status logs
    shift 5
    rm -rf "$dir/kept"
    got=$("$script" "$@" 2>&1)
    status=$?
    logs=$(find "$dir/kept" -type f -printf '%f\n' 2>/dev/null | sort | tr '\n' ' ')
    if [ "$passes" = yes ] && [ "$status" != 0 ]; then
        echo "FAILED: $name: expected it to pass, got: $got"
        failed=1
    elif [ "$passes" = no ] && [ "$status" = 0 ]; then
        echo "FAILED: $name: expected it to fail, got: $got"
        failed=1
    fi
    if [[ "$got" != *"$says"* ]]; then
        echo "FAILED: $name: expected '$says' in: $got"
        failed=1
    fi
    if [ -n "$not" ] && [[ "$got" == *"$not"* ]]; then
        echo "FAILED: $name: expected no '$not' in: $got"
        failed=1
    fi
    if [ "$logs" != "$kept" ]; then
        echo "FAILED: $name: expected the logs kept to be '$kept', got '$logs'"
        failed=1
    fi
}

outcome "runs that all pass keep nothing" yes "3 of 3 runs passed" "a::passes" "" \
    3 "$dir/kept" "$dir/passes" x11::
[ ! -e "$dir/kept" ] || {
    echo "FAILED: runs that all pass leave a directory for logs behind"
    failed=1
}
EXPECT="<x11::><lock_screen::>" outcome "what to run is passed to each run, word by word" \
    yes "2 of 2 runs passed" "" "" 2 "$dir/kept" "$dir/passes" x11:: lock_screen::
EXPECT="" outcome "with nothing to pick, the whole binary is run" yes \
    "1 of 1 runs passed" "" "" 1 "$dir/kept" "$dir/passes"
outcome "a failing run names the tests that failed, and not those that passed" no \
    "failed: a::fails" "a::passes" "run-1.log run-2.log " 2 "$dir/kept" "$dir/fails"
outcome "a failing run says where its whole output is" no "$dir/kept/run-1.log" "" \
    "run-1.log run-2.log " 2 "$dir/kept" "$dir/fails"
outcome "runs that all fail are counted" no "0 of 2 runs passed" "" \
    "run-1.log run-2.log " 2 "$dir/kept" "$dir/fails"
outcome "a test named only in the list at the end is named" no "failed: a::broken" "" \
    "run-1.log " 1 "$dir/kept" "$dir/listed"
outcome "a test that fails only sometimes fails the run" no "2 of 4 runs passed" "" \
    "run-2.log run-4.log " 4 "$dir/kept" "$dir/sometimes"
outcome "a run that names no failed test says how it ended" no "the last thing it said" "" \
    "run-1.log " 1 "$dir/kept" "$dir/crashes"
outcome "a run that names no failed test says what it ended with" no "ended with 139" "" \
    "run-1.log " 1 "$dir/kept" "$dir/crashes"
outcome "a run that names a failed test and then crashes says both" no "ended with 139" "" \
    "run-1.log " 1 "$dir/kept" "$dir/fails-then-crashes"
STRESS_WITHIN=2 outcome "a run not over in time fails alone, and the runs after it go on" \
    no "3 of 4 runs passed" "" "run-2.log " 4 "$dir/kept" "$dir/hangs"
rm -f "$dir/hung"
STRESS_WITHIN=2 outcome "a run not over in time says so" no "run 2 was not over in 2s" "" \
    "run-2.log " 2 "$dir/kept" "$dir/hangs"
rm -f "$dir/hung"
STRESS_WITHIN=2 outcome "a run not over in time names the tests still running" no \
    "a::slow has been running for over" "" "run-2.log " 2 "$dir/kept" "$dir/hangs"
STRESS_WITHIN=1 outcome "a binary not over in time twice has the runs after not made" no \
    "the 48 runs after it are not made" "" "run-1.log run-2.log " 50 "$dir/kept" \
    "$dir/always-hangs"
STRESS_WITHIN=1 outcome "and they count as failed" no "0 of 50 runs passed" "" \
    "run-1.log run-2.log " 50 "$dir/kept" "$dir/always-hangs"
outcome "a run killed from outside is not said to be one not over in time" no \
    "ended with 137" "not over" "run-1.log " 1 "$dir/kept" "$dir/killed"
STRESS_WITHIN=1 outcome "a run not over in time names the tests that failed before" no \
    "failed: a::fails" "" "run-1.log " 1 "$dir/kept" "$dir/fails-then-hangs"
for runs in "" 0 -1 abc 1x; do
    outcome "a number of runs that is not one, '$runs', is refused" no "usage:" "" "" \
        "$runs" "$dir/kept" "$dir/passes"
done
outcome "nothing to run is refused" no "usage:" "" "" \
    2 "$dir/kept"

[ "$failed" = 0 ] && echo "stress.sh: all tests passed"
exit "$failed"
