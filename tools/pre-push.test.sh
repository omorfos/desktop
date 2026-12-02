#!/bin/bash
# The tests of .githooks/pre-push, in a repository and a remote made for
# them and thrown away. Run by the `commit` tier. Run from the top of the
# repository.
set -uo pipefail
hook=$PWD/.githooks/pre-push
failed=0
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
export GIT_AUTHOR_NAME=test GIT_AUTHOR_EMAIL=test@example.invalid
export GIT_COMMITTER_NAME=test GIT_COMMITTER_EMAIL=test@example.invalid
git init -q --bare "$scratch/remote.git"
git init -q -b main "$scratch/repo"
cd "$scratch/repo" || exit 1
git config commit.gpgsign false
mkdir -p .hooks target/gates
cp "$hook" .hooks/pre-push
git config core.hooksPath .hooks
git remote add origin "$scratch/remote.git"

commit() {
    echo "$1" >"file-$1"
    git add "file-$1"
    git commit -q -m "$1"
}

# Whether the hook lets a push go, said as "goes" or "refused".
pushing() {
    if git push -q origin "$1" 2>/dev/null; then echo goes; else echo refused; fi
}

says() {
    local name=$1 expected=$2 got
    got=$(pushing "$3")
    if [ "$got" != "$expected" ]; then
        echo "FAILED: $name: expected $expected, got $got"
        failed=1
    fi
}

# main, passed as a whole and pushed.
commit first
echo "push $(git rev-parse 'HEAD^{tree}')" >target/gates/passed
git push -q origin main || {
    echo "FAILED: main passed as a whole is not pushed"
    failed=1
}

commit unpassed
says "a commit the gates have not passed is refused" refused main
git reset -q --hard HEAD~1

git switch -q --orphan mocks
git rm -rq --cached . 2>/dev/null
rm -f file-*
commit picture
says "the branch of mocks, sharing no history with main, goes unchecked" goes mocks
commit another
says "and goes again as it grows" goes mocks

git switch -q --orphan pictures
commit elsewhere
says "an unrelated branch of another name is checked as any" refused pictures

git switch -q main
git switch -q -c mocks-from-main
commit grown
git branch -q -f mocks-like mocks-from-main
# Gone from the remote first, so that the hook alone decides, not git
# refusing what does not go forward from what is there.
git push -q origin :mocks
says "a branch named mocks that grew from main is checked as any" refused mocks-like:mocks

# With neither main there to ask, nothing can be said apart from it.
git update-ref -d refs/remotes/origin/main
git switch -q --detach
git update-ref -d refs/heads/main
says "with no main to ask, a branch named mocks is checked as any" refused mocks-like:mocks
git switch -q mocks
# Gone from the remote first, if the case before let it go, so that the
# hook alone decides.
if git ls-remote --exit-code origin refs/heads/mocks >/dev/null; then
    git push -q origin :mocks
fi
says "and the orphan with no main to ask is checked too" refused mocks

exit $failed
