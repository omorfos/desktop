#!/bin/bash
# Checks that a test notices a fault (#218): puts the fault into a file,
# runs a command, and puts the file back whatever happens.
#
#   tools/mutate.sh FILE OLD NEW -- COMMAND...
#
# OLD must occur in FILE exactly once; it is replaced by NEW for the run of
# COMMAND, from the repository's top, and FILE is put back byte for byte
# after, also on an interrupt or an error, with a fresh time, so that cargo
# builds again from it. Says CAUGHT (exit 0) if COMMAND failed, as a test
# that notices the fault does, and MISSED (exit 1) if it passed. Exit 2 for
# a mistake in the asking. FILE is text: a file with a NUL byte is refused.
#
#   tools/mutate.sh crates/omorfos/src/night.rs \
#       'if self.night.asked && kelvin' 'if kelvin' \
#       -- cargo test -q -p omorfos --test integration night
set -uo pipefail

if [ $# -lt 5 ] || [ "$4" != -- ]; then
    sed -n '2,16p' "$0" | sed 's/^# \{0,1\}//' >&2
    exit 2
fi
top=$(git rev-parse --show-toplevel 2>/dev/null || pwd)
path=$1 old=$2 new=$3
shift 4
case $path in
    /*) ;;
    *) path=$top/$path ;;
esac
if [ "$(tr -d '\0' <"$path" | wc -c)" != "$(wc -c <"$path")" ]; then
    echo "mutate: $path is not text" >&2
    exit 2
fi
# The whole of it, its last newlines too, which $(...) would take off.
text=$(
    cat "$path"
    printf x
)
text=${text%x}
rest=${text#*"$old"}
if [ "$rest" = "$text" ] || [ "${rest#*"$old"}" != "$rest" ]; then
    echo "mutate: OLD does not occur in $path exactly once" >&2
    exit 2
fi

kept=$(mktemp)
cp "$path" "$kept"
# Written over in place rather than copied, so that its time is new.
restore() {
    cat "$kept" >"$path"
}
trap 'restore; rm -f "$kept"' EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

printf '%s' "${text/"$old"/"$new"}" >"$path"
output=$(cd "$top" && "$@" 2>&1)
status=$?
restore
if ! cmp -s "$kept" "$path"; then
    echo "mutate: $path was NOT put back" >&2
    exit 2
fi
said=$(grep -E 'panicked at|^test result' <<<"$output")
if [ "$status" != 0 ]; then
    echo "CAUGHT: the command failed with the fault in"
    head -n 10 <<<"$said"
    exit 0
fi
echo "MISSED: the command passed with the fault in"
tail -n 3 <<<"$said"
exit 1
