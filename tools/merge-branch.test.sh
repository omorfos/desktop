#!/bin/bash
# The tests of merge-branch.sh, in a repository made for them and thrown
# away. Run by the gates and by CI. Run from the top of the repository.
set -uo pipefail
script=$PWD/tools/merge-branch.sh
failed=0
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
export GATE_STATE=$dir/state COMMITTED=true
export GIT_AUTHOR_NAME=test GIT_AUTHOR_EMAIL=test@example.invalid
export GIT_COMMITTER_NAME=test GIT_COMMITTER_EMAIL=test@example.invalid
mkdir "$dir/repo" "$GATE_STATE"
cd "$dir/repo" || exit 1
git init -q -b main .
git config commit.gpgsign false
echo one >file
git add -A
git commit -q -m base
git update-ref refs/remotes/origin/main HEAD

# What merge-branch.sh says and whether it passes.
outcome() {
    local name=$1 passes=$2 says=$3 got status
    got=$("$script" 2>&1)
    status=$?
    if [ "$passes" = yes ] && [ "$status" != 0 ]; then
        echo "FAILED: $name: expected it to pass, got: $got"
        failed=1
    elif [ "$passes" = no ] && [ "$status" = 0 ]; then
        echo "FAILED: $name: expected it to refuse, got: $got"
        failed=1
    fi
    if [[ "$got" != *"$says"* ]]; then
        echo "FAILED: $name: expected '$says' in: $got"
        failed=1
    fi
}

# That the commit tier passed on what HEAD holds.
passed() {
    echo "commit PASSED tree=$(git rev-parse 'HEAD^{tree}') head=x at=y" >"$GATE_STATE/commit"
}

outcome "main is not merged into itself" no "check out the branch to merge, not main"
git switch -q -c branch
echo two >>file
git commit -q -am "two" -m "Co-Authored-By: someone"
passed
echo three >>file
outcome "what is not committed is refused" no "uncommitted changes"
git checkout -q file
rm "$GATE_STATE/commit"
outcome "a tree the gates have not passed is refused" no "has not passed on the tree HEAD holds"
passed
outcome "attribution in a message is refused" no "attribution in these commit messages"
git commit -q --amend -m "two" -m "Why it is."
passed
outcome "a branch passed is merged into main" yes "main is 1 commits ahead of origin/main"
if [ "$(git branch --show-current)" != main ] || git rev-parse -q --verify branch >/dev/null; then
    echo "FAILED: merged, main is checked out and the branch gone"
    failed=1
fi

exit "$failed"
