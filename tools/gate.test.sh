#!/bin/bash
# The tests of gate.sh, with gates and a repository made for them and
# thrown away. Run by the gates and by CI. Run from the top of the
# repository.
set -uo pipefail
script=$PWD/tools/gate.sh
unpushed=$PWD/tools/unpushed.sh
failed=0
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
# Named apart from the real gates, whose tier may be running this.
export GATE_STATE=$dir/state GATES=$dir/stand-in-gates.sh
export GIT_AUTHOR_NAME=test GIT_AUTHOR_EMAIL=test@example.invalid
export GIT_COMMITTER_NAME=test GIT_COMMITTER_EMAIL=test@example.invalid
mkdir "$dir/repo" "$dir/repo/tools"
cd "$dir/repo" || exit 1
git init -q -b main .
git config commit.gpgsign false
cp "$unpushed" tools/unpushed.sh
echo one >file
git add -A
git commit -q -m base
git update-ref refs/remotes/origin/main HEAD

# Gates that pass, fail, or change the tree as they run, as $GATES_DO says.
cat >"$GATES" <<'GATES'
#!/bin/bash
case ${GATES_DO:-pass} in
    pass) echo "PASSED: $1" ;;
    fail) echo "FAILED after 1s: a step" && exit 1 ;;
    change) echo changed >>file && echo "PASSED: $1" ;;
    stress)
        echo "=== tested env -C crates/omorfos tools/stress.sh 9 kept integration"
        echo "run 3 failed, the whole of it in kept/run-3.log:"
        echo "  failed: x11::a_test"
        echo "run 7 was not over in 20m, the whole of it in kept/run-7.log; still running:"
        echo "  test x11::b_test has been running for over 60 seconds"
        echo "  two runs were not over in time: the 2 runs after it are not made, and count as failed"
        echo "run 8 failed, the whole of it in kept/run-8.log:"
        echo "  no test is named as failed; it ended with 139, saying last:"
        echo "  and it ended with 139, not as a run whose tests failed does"
        echo "7 of 9 runs passed"
        echo "FAILED after 9s: tested env -C crates/omorfos tools/stress.sh"
        exit 1
        ;;
    stress-many)
        for run in $(seq 1 30); do
            echo "run $run failed, the whole of it in kept/run-$run.log:"
            echo "  failed: x11::a_test"
        done
        echo "7 of 37 runs passed"
        echo "FAILED: stress of integration; what each said is above"
        exit 1
        ;;
esac
GATES
chmod +x "$GATES"

# What gate.sh says and whether it passes.
outcome() {
    local name=$1 passes=$2 says=$3 got status
    shift 3
    got=$("$script" "$@" 2>&1)
    status=$?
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
}

tree=$(git rev-parse 'HEAD^{tree}')
outcome "a tier that passes is recorded with its tree" yes "commit PASSED tree=$tree " commit
GATES_DO=fail outcome "a tier that fails says what failed" no "FAILED after 1s: a step" handover
GATES_DO=change outcome "a tree changed under a run proves nothing" no "commit PASSED-STALE" commit
for line in "run 3 failed, the whole of it in kept/run-3.log:" "  failed: x11::a_test" \
    "run 7 was not over in 20m" "  test x11::b_test has been running for over 60 seconds" \
    "  two runs were not over in time" "  no test is named as failed; it ended with 139" \
    "  and it ended with 139" "7 of 9 runs passed"; do
    GATES_DO=stress outcome "a stress run that fails says, of its runs, '$line'" no "$line" stress 9
done
GATES_DO=stress-many outcome "a stress run with many runs failed still says how many passed" no \
    "7 of 37 runs passed" stress 37
GATES_DO=stress-many outcome "and that it failed" no "FAILED: stress of integration" stress 37
# A stress run going, as a stand-in named as the gates running it.
bash -c 'sleep 30; :' "$GATES" stress &
going=$!
sleep 0.5
outcome "no tier is run while a stress run is going" no "a run of the gates is going already" handover
kill "$going"
wait "$going" 2>/dev/null
git checkout -q file
outcome "the last verdict of each tier is told" yes "handover FAILED tree=" status
outcome "and of one" yes "commit PASSED-STALE" status commit
outcome "it says how it is used" yes "Runs one tier of the gates" --help
outcome "and that a run of it has ended" yes "rest is no longer running" wait rest
# A branch whose upstream is main as it was before main gained a commit,
# rebased onto it: push checks the branch's own commit, and none of
# main's, which origin/main has.
git remote add origin "$dir/repo"
git switch -q -c branch
git update-ref refs/remotes/origin/branch HEAD
git config branch.branch.remote origin
git config branch.branch.merge refs/heads/branch
git switch -q main
echo two >>file
git commit -q -am more
git update-ref refs/remotes/origin/main HEAD
git switch -q branch
git rebase -q main
echo three >>file
git commit -q -am own
outcome "push says how many commits it will check" yes "push will check 1 commit(s) from origin/branch" push
# push checks HEAD in a detached worktree, so working-copy edits during it do
# not make it stale, and a dirty working copy still records HEAD's tree.
head_tree=$(git rev-parse 'HEAD^{tree}')
GATES_DO=change outcome "push ignores working-copy edits while running" yes "push PASSED tree=$head_tree " push
outcome "push on a dirty working copy records HEAD's tree" yes "push PASSED tree=$head_tree " push
git checkout -q file
cd / || exit 1
outcome "outside a repository it says so" no "not in a git repository" commit

exit "$failed"
