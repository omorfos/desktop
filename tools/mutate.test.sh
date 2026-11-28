#!/bin/bash
# The tests of mutate.sh, in a repository made for them and thrown away.
# Run by the gates and by CI. Run from the top of the repository.
set -uo pipefail
script=$PWD/tools/mutate.sh
failed=0
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
cd "$dir" || exit 1
git init -q .
printf 'if guarded && kelvin\n' >code.txt
# The whole of it, its last newlines too.
whole() {
    cat code.txt
    printf x
}
before=$(whole)

# What mutate.sh says, and how it ends.
outcome() {
    local name=$1 expected=$2 says=$3 got status
    shift 3
    got=$("$script" "$@" 2>&1)
    status=$?
    if [ "$status" != "$expected" ]; then
        echo "FAILED: $name: expected it to end $expected, got $status: $got"
        failed=1
    fi
    if [[ "$got" != *"$says"* ]]; then
        echo "FAILED: $name: expected '$says' in: $got"
        failed=1
    fi
    if [ "$(whole)" != "$before" ]; then
        echo "FAILED: $name: the file was not put back"
        failed=1
    fi
}

outcome "a test that notices the fault catches it" 0 "CAUGHT" \
    code.txt 'guarded && ' '' -- grep -q guarded code.txt
outcome "a test that does not, misses it" 1 "MISSED" \
    code.txt 'guarded && ' '' -- grep -q kelvin code.txt
outcome "what is to be changed occurs once, or nothing is" 2 "does not occur in" \
    code.txt 'absent' '' -- true
outcome "what occurs more than once is refused, as it is not known which" 2 "does not occur in" \
    code.txt 'e' '' -- true
outcome "it says how it is used" 2 "Checks that a test notices a fault" code.txt only
printf 'a\0b' >binary
outcome "a file that is not text is refused" 2 "is not text" binary a b -- true
printf 'if guarded && kelvin\n\n\n' >code.txt
before=$(whole)
outcome "its last newlines are put back too" 0 "CAUGHT" \
    code.txt 'guarded && ' '' -- grep -q guarded code.txt

exit "$failed"
