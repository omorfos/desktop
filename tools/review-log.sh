#!/bin/bash
# Reviews omorfos's session log: what it has said since the last review.
#
#   tools/review-log.sh          the new lines, summed up, and kept as read
#   tools/review-log.sh --peek   the same, not kept as read
#   tools/review-log.sh --all    the whole log, and the login before's
#
# Run on the machine the session runs on. It says when the omorfos
# installed was installed, and its size against target/nightly/omorfos,
# so that a stale install shows; each restart's pause and how long the
# compositor took to come up; every other line once, with how often it
# came; and where a restart was slow, when the gates last ran, as a slow
# restart while a tier builds says nothing of the compositor.
#
# What was read is kept in REVIEW_LOG_STATE (~/.cache/omorfos-gates/
# review-log, beside what tools/gate.sh keeps, as ~/.cache/omorfos is the
# compositor's). INSTALLED, NIGHTLY and GATE_LOGS name the program
# installed, the one built and the gates' logs, for the tests.
set -uo pipefail

# How long, in ms, a compositor may take to come up before it is said.
slow=600

mode=new
case "${1:-}" in
    "") ;;
    --peek) mode=peek ;;
    --all) mode=all ;;
    *)
        sed -n '2,18p' "$0" | sed 's/^# \{0,1\}//' >&2
        exit 2
        ;;
esac

top=$(cd "$(dirname "$0")/.." && pwd)
state=${REVIEW_LOG_STATE:-$HOME/.cache/omorfos-gates/review-log}
installed=${INSTALLED:-/usr/local/bin/omorfos}
nightly=${NIGHTLY:-$top/target/nightly/omorfos}
gates=${GATE_LOGS:-$top/target/gates}
# Where omorfos_ipc::session_log::directory has the logs: a relative
# XDG_STATE_HOME is passed over, as the XDG Base Directory specification says.
case "${XDG_STATE_HOME:-}" in
    /*) logs=$XDG_STATE_HOME/omorfos ;;
    *) logs=$HOME/.local/state/omorfos ;;
esac
log=$logs/session.log

when() {
    date -d "@$1" '+%Y-%m-%d %H:%M:%S'
}

if [ -e "$installed" ]; then
    size=$(stat -c %s "$installed")
    line="installed: $(when "$(stat -c %Y "$installed")"), $size bytes"
    if [ -e "$nightly" ]; then
        built=$(stat -c %s "$nightly")
        if [ "$built" = "$size" ]; then
            line+=" (the nightly build, as built)"
        else
            line+=" (target/nightly is $built bytes: not what is installed)"
        fi
    fi
    echo "$line"
fi
if [ ! -e "$log" ]; then
    echo "no session log at $log"
    exit 0
fi

inode=$(stat -c %i "$log")
length=$(stat -c %s "$log")
offset=0
if [ "$mode" != all ] && [ -f "$state" ]; then
    read -r was_inode was_offset <"$state"
    # A length as this writes it, with no leading zero, which bash would
    # take for octal.
    if [ "${was_inode:-}" = "$inode" ] && [[ "${was_offset:-}" =~ ^(0|[1-9][0-9]*)$ ]] &&
        [ "$was_offset" -le "$length" ]; then
        offset=$was_offset
    else
        echo "the log was begun again (a new login) since the last review: all of it is new"
    fi
fi
if [ "$mode" = all ] && [ -e "$logs/session.log.old" ]; then
    echo "--- the login before:"
    cat "$logs/session.log.old" || {
        echo "review-log: could not read $logs/session.log.old" >&2
        exit 1
    }
    echo "--- this login:"
fi

# Exactly what was there as it was measured, so that what is kept as read
# is what was read, though the log grows meanwhile. What cannot be read
# fails, and is not kept as read.
new=$(head -c "$length" "$log" | tail -c "+$((offset + 1))") || {
    echo "review-log: could not read $log" >&2
    exit 1
}
count=$(printf '%s\n' "$new" | grep -c '[^[:space:]]')
echo "log last written $(when "$(stat -c %Y "$log")"); $count new line(s)"

# Each restart summed up, then every other line once, in the order they
# first came. It ends 3 if a compositor was slow to come up.
printf '%s\n' "$new" | awk -v slow="$slow" '
    !/[^[:space:]]/ { next }
    /starting the compositor again, as it asked/ { next }
    /stood still for [0-9]+ ms.* [0-9]+ ms for it to come up/ {
        still = $0
        sub(/.*stood still for /, "", still)
        sub(/ ms.*/, "", still)
        up = $0
        sub(/ ms for it to come up.*/, "", up)
        sub(/.* /, "", up)
        mark = ""
        if (up + 0 > slow) {
            mark = "  <- slow to come up"
            slowed = 1
        }
        restarts[++r] = "restart: stood still " still " ms, came up in " up " ms" mark
        next
    }
    {
        if (!($0 in seen)) order[++n] = $0
        seen[$0]++
    }
    END {
        for (i = 1; i <= r; i++) print restarts[i]
        for (i = 1; i <= n; i++) {
            line = order[i]
            print (seen[line] > 1 ? seen[line] "x " line : line)
        }
        exit (slowed ? 3 : 0)
    }'
said=$?
case "$said" in
    0) ;;
    3)
        # Ordered to the nanosecond, as a tier writes several in a second.
        for each in "$gates"/*.log; do
            # With a full stop, whatever the language says a decimal is.
            [ -e "$each" ] && LC_ALL=C stat -c '%.9Y %n' "$each"
        done | LC_ALL=C sort -n | tail -3 | while read -r time path; do
            echo "gate log $(basename "$path") last written $(when "${time%.*}")"
        done
        echo "a slow restart while a tier builds or tests says nothing of the compositor"
        ;;
    *) exit "$said" ;;
esac

if [ "$mode" != peek ]; then
    mkdir -p "$(dirname "$state")" && echo "$inode $length" >"$state" || exit 1
fi
exit 0
