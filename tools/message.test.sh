#!/bin/bash
# The tests of message.sh, on messages written for them and thrown away.
# Run by the `commit` tier and by CI. Run from the top of the repository.
set -uo pipefail
script=$PWD/tools/message.sh
failed=0
place=$(mktemp -d)
trap 'rm -rf "$place"' EXIT

# Whether message.sh takes the message `text`, as `expected`, yes or no.
takes() {
    local name=$1 expected=$2 text=$3 got
    printf '%s' "$text" >"$place/message"
    if "$script" "$place/message" >/dev/null 2>&1; then got=yes; else got=no; fi
    if [ "$got" != "$expected" ]; then
        echo "FAILED: $name: expected $expected, got $got"
        failed=1
    fi
}

takes "a subject and a body" yes $'fix: mend a thing\n\nIt was wrong, and is now right.\n'
takes "a subject alone" no $'fix: mend a thing\n'
takes "a subject and blank lines" no $'fix: mend a thing\n\n\n'
takes "a subject and a trailer alone" no $'fix: mend a thing\n\nFixes #214\n'
takes "a subject and git's comments alone" no $'fix: mend a thing\n\n# Please enter the commit message\n'
takes "a body and a trailer" yes $'fix: mend a thing\n\nIt was wrong.\n\nFixes #214\n'
# A misspelling, put together here so that this file holds none.
wrong="t"
wrong+="eh"
takes "a word misspelt in the body" no $'fix: mend a thing\n\nThis is '"$wrong"$' reason.\n'
takes "a word misspelt in the subject" no $'fix: mend '"$wrong"$' thing\n\nIt was wrong.\n'

# What CI's committed asks, here before CI: a subject of at most 72
# characters, of a type it knows. It measures a subject without its last
# word, so the subjects made here are of short words.
subject() {
    local made="fix: mend"
    [ $(($1 % 2)) -eq 0 ] && made+="s"
    while [ "${#made}" -lt "$1" ]; do made+=" a"; done
    printf '%s' "$made"
}
takes "a subject of 72 characters" yes "$(subject 72)"$'\n\nIt was wrong.\n'
takes "a subject of 75 characters" no "$(subject 75)"$'\n\nIt was wrong.\n'
takes "a subject of no known type" no $'fixed: mend a thing\n\nIt was wrong.\n'
takes "git's comments past the longest line" yes $'fix: mend a thing\n\nIt was wrong.\n# '"$(subject 120)"$'\n'
# A fix-up is squashed before it is pushed, into a message already held to
# it: it is let be, as committed would refuse it. A rewording is held to
# the message it puts in place.
takes "a fix-up with a body" yes $'fixup! fix: mend a thing\n\nThe test, put right.\n'
takes "a squash with a body" yes $'squash! fix: mend a thing\n\nThe test, put right.\n'
takes "a rewording to a good message" yes $'amend! fix: mend a thing\n\nfix: mend another thing\n\nIt was wrong.\n'
takes "a rewording to a subject too long" no $'amend! fix: mend a thing\n\n'"$(subject 75)"$'\n\nIt was wrong.\n'

[ "$failed" -eq 0 ] && echo "message.sh: as expected"
exit "$failed"
