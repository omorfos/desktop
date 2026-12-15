#!/bin/bash
# The tests of review-log.sh, on logs made for them and thrown away.
# Run by the gates and by CI. Run from the top of the repository.
set -uo pipefail
script=$PWD/tools/review-log.sh
failed=0
# Absolute, as mktemp gives a relative one where TMPDIR is, and a relative
# XDG_STATE_HOME is passed over for the home's; and a home of its own, so
# that nothing here can read, or print, the session log of whoever runs it.
made=$(mktemp -d) || exit 1
# What is removed at the end is what mktemp made, and nothing worked out
# from it after.
trap 'rm -rf -- "$made"' EXIT
dir=$(CDPATH='' cd -- "$made" && pwd -P) || exit 1
export HOME=$dir/home
export XDG_STATE_HOME=$dir/state
export REVIEW_LOG_STATE=$dir/read
export INSTALLED=$dir/installed
export NIGHTLY=$dir/nightly
export GATE_LOGS=$dir/gates
# Every place the script is told of is one of the tests' own, or nothing is
# done: a value left over from whoever runs this would be a real log.
for each in "HOME home" "XDG_STATE_HOME state" "REVIEW_LOG_STATE read" \
    "INSTALLED installed" "NIGHTLY nightly" "GATE_LOGS gates"; do
    name=${each% *}
    if [[ "$dir" != /* ]] || [ ! -d "$dir" ] || [ "$dir" -ef / ] ||
        [ "${!name:-}" != "$dir/${each#* }" ]; then
        echo "FAILED: $name is ${!name:-not set}, not in the tests' own directory; nothing is done"
        exit 1
    fi
done
logs=$XDG_STATE_HOME/omorfos
mkdir -p "$logs" "$GATE_LOGS"
restart() {
    echo "omorfos-hold: the session stood still for $1 ms between one compositor and the" \
        "next: 5 ms for the one before to end, 1 ms to close what it had, 1 ms for its" \
        "process to be gone, 2 ms to start the next, $2 ms for it to come up, and 9 ms" \
        "for it to show the session"
}

# What review-log.sh says, and how it ends: each of what follows `--` is
# to be in what it says, and each of what follows `!` is not.
outcome() {
    local name=$1 expected=$2 got status want=1 each
    shift 2
    args=()
    while [ $# -gt 0 ] && [ "$1" != -- ]; do
        args+=("$1")
        shift
    done
    shift
    got=$("$script" "${args[@]}" 2>&1)
    status=$?
    if [ "$status" != "$expected" ]; then
        echo "FAILED: $name: expected it to end $expected, got $status: $got"
        failed=1
    fi
    for each in "$@"; do
        if [ "$each" = ! ]; then
            want=0
        elif [ "$want" = 1 ] && [[ "$got" != *"$each"* ]]; then
            echo "FAILED: $name: expected '$each' in: $got"
            failed=1
        elif [ "$want" = 0 ] && [[ "$got" == *"$each"* ]]; then
            echo "FAILED: $name: did not expect '$each' in: $got"
            failed=1
        fi
    done
}

outcome "with no log it says where it looked" 0 -- "no session log at $logs/session.log" \
    ! "installed:"

{
    echo "omorfos: the configuration has a mistake"
    restart 120 80
    echo "omorfos-hold: starting the compositor again, as it asked"
    echo "omorfos: the configuration has a mistake"
    echo
    echo "omorfos: a program was let go"
} >"$logs/session.log"
outcome "a peek sums up each restart and says each other line once" 0 --peek -- \
    "5 new line(s)" "restart: stood still 120 ms, came up in 80 ms" \
    "2x omorfos: the configuration has a mistake" "omorfos: a program was let go" \
    ! "starting the compositor again" "slow to come up" "gate log"
outcome "a peek keeps nothing as read" 0 --peek -- "5 new line(s)"
outcome "a review says it all" 0 -- "5 new line(s)"
outcome "and then has nothing new to say" 0 -- "0 new line(s)" ! "restart:"

restart 300 900 >>"$logs/session.log"
# All in one second, so that only what is finer than a second orders them.
for each in a:4 b:3 c:2 d:1; do
    touch -d "2026-01-01 10:00:00.${each#*:}" "$GATE_LOGS/${each%:*}.log"
done
outcome "what came since is new, and a slow restart names the gates' last three runs" 0 -- \
    "1 new line(s)" "came up in 900 ms  <- slow to come up" \
    "gate log c.log last written 2026-01-01 10:00:00
gate log b.log last written 2026-01-01 10:00:00
gate log a.log last written 2026-01-01 10:00:00" \
    "a slow restart while a tier builds" ! "mistake" "d.log"

# Longer than the log before was when it was read, so that only its
# being another file tells it is new.
mv "$logs/session.log" "$logs/session.log.old"
printf 'omorfos: this login, %01000d\n' 0 >"$logs/session.log"
outcome "a log begun again is new from its start" 0 -- \
    "the log was begun again" "1 new line(s)" "omorfos: this login"
outcome "the whole log, with the login before's" 0 --all -- \
    "--- the login before:" "omorfos: a program was let go" "--- this login:" \
    "omorfos: this login" ! "begun again"

echo "omorfos: cut short" >"$logs/session.log"
outcome "a log cut shorter than was read is new from its start" 0 -- \
    "the log was begun again" "1 new line(s)" "omorfos: cut short"

echo "a broken record" >"$REVIEW_LOG_STATE"
outcome "a record that makes no sense is taken for a log begun again" 0 -- \
    "the log was begun again" "1 new line(s)"
echo "$(stat -c %i "$logs/session.log") many" >"$REVIEW_LOG_STATE"
outcome "and so is one of this log with no length read in it" 0 -- \
    "the log was begun again" "1 new line(s)" ! "integer"
echo "$(stat -c %i "$logs/session.log") 08" >"$REVIEW_LOG_STATE"
outcome "and so is one whose length is not written as this writes it" 0 -- \
    "the log was begun again" "1 new line(s)" ! "octal"

# A log that cannot be read, as a directory cannot, even by root: it fails,
# and what was kept as read is kept as it was.
mv "$logs/session.log" "$dir/kept.log"
mkdir "$logs/session.log"
echo "kept" >"$REVIEW_LOG_STATE"
outcome "a log that cannot be read fails, and is not kept as read" 1 -- \
    "could not read $logs/session.log" ! "new line(s)"
if [ "$(cat "$REVIEW_LOG_STATE")" != kept ]; then
    echo "FAILED: a log that cannot be read was kept as read"
    failed=1
fi
rmdir "$logs/session.log"
mv "$dir/kept.log" "$logs/session.log"
mv "$logs/session.log.old" "$dir/kept.log"
mkdir "$logs/session.log.old"
outcome "a login before that cannot be read fails too, and nothing is kept as read" 1 --all -- \
    "could not read $logs/session.log.old" ! "--- this login:"
if [ "$(cat "$REVIEW_LOG_STATE")" != kept ]; then
    echo "FAILED: a login before that cannot be read had this one kept as read"
    failed=1
fi
rmdir "$logs/session.log.old"
mv "$dir/kept.log" "$logs/session.log.old"

# Where XDG_STATE_HOME is not a path from the root, the home's is read.
# Written only into the home made above: never into a real one.
case "$HOME" in
    "$dir"/*) ;;
    *)
        echo "FAILED: the home is $HOME, not one of the tests' own; nothing is written to it"
        exit 1
        ;;
esac
mkdir -p "$HOME/.local/state/omorfos"
echo "omorfos: the home's own" >"$HOME/.local/state/omorfos/session.log"
XDG_STATE_HOME=relative outcome "a relative state directory is passed over for the home's" 0 \
    --peek -- "omorfos: the home's own" ! "this login"

# A language whose decimal sign is not a full stop nor a comma, as
# Pashto's is the Arabic one, which date cannot read, does not change how
# the gates' logs are ordered, nor stop their times being read.
other=$(locale -a 2>/dev/null | grep -m1 -E '^ps_AF')
if [ -n "$other" ]; then
    restart 300 900 >>"$logs/session.log"
    LC_ALL=$other outcome "the gates' logs are told of in $other" 0 --peek -- \
        "gate log c.log last written 2026-01-01 10:00:00
gate log b.log last written 2026-01-01 10:00:00
gate log a.log last written 2026-01-01 10:00:00" ! "invalid date"
else
    echo "not checked: the gates' logs in another language, as ps_AF is not installed"
fi

printf 'built' >"$INSTALLED"
printf 'built' >"$NIGHTLY"
outcome "an install of what was built says so" 0 --peek -- \
    "installed:" ", 5 bytes (the nightly build, as built)"
printf 'built again' >"$NIGHTLY"
outcome "an install of something else says the build is not it" 0 --peek -- \
    "(target/nightly is 11 bytes: not what is installed)"

outcome "it says how it is used" 2 --everything -- "Reviews omorfos's session log" \
    "for the tests." ! "set -uo"

exit "$failed"
