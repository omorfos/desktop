#!/bin/bash
# The gates, in tiers that each stop at the first failure. See
# docs/TESTING.md, "Tiers".
#
#   tools/gates.sh area <filter>...  the tests of what is being changed
#   tools/gates.sh commit            what every commit needs: the tests of what it reaches, no coverage
#   tools/gates.sh handover          what a build for trying by hand needs
#   tools/gates.sh rest              the rest, run while it is tried
#   tools/gates.sh all               handover, then rest
#   tools/gates.sh commits [base [tip]]  each commit after base (main) alone, to tip (HEAD)
#   tools/gates.sh push              all on the last commit, in a worktree of its own,
#                                                      or what it reaches alone if it has built nothing new,
#                                                      then commits for each other commit not yet pushed
#   tools/gates.sh uncovered         what the last coverage run missed
#   tools/gates.sh stress <runs> [-p <crate>]... [<filter>]...
#                                    tests run many times over, kept where they fail
#
# What passed is written down by the tree it passed on, in
# target/gates/passed, and `.githooks/pre-push` refuses to push a commit
# whose tree is not there (see docs/TESTING.md, "Tiers").
#
# Each tier's whole output is kept in target/gates/<tier>.log. `area` takes
# what to run: a crate, as `-p omorfos-core`, or tests of the
# integration binary by name, as `tiles::`; it builds what they need and
# runs only them. `stress` takes how many times, and what to run as `area`
# does. Run from the top of the repository.
# Where a commit is built in a worktree, in a subshell that goes into it,
# what it is built in is set for that subshell alone, as it is meant to be.
# shellcheck disable=SC2030,SC2031
set -uo pipefail
export PATH="$HOME/.cargo/bin:$PATH"

# Everything each step says is kept whole in a log of the tier's own, so
# that what a test that fails only sometimes said is not lost to a filter.
top=$PWD
log=""
coverage_ran=0

# Runs a step, and stops the tier if it fails. A step whose failure needs
# explaining is run with what explains it in `explain`.
step() {
    local started=$SECONDS
    echo "=== $*" | tee -a "$log"
    if ! "$@" 2>&1 | tee -a "$log"; then
        [ -z "${explain:-}" ] || "$explain" 2>&1 | tee -a "$log"
        echo "FAILED after $((SECONDS - started))s: $*, the whole of it in $log"
        exit 1
    fi
    echo "--- $((SECONDS - started))s" | tee -a "$log"
}

# Runs a command that runs tests. Where the directory X servers keep
# their sockets in cannot be written to, as under WSL, every test of a
# program written for X11 would fail; the command then has one of its own,
# through bubblewrap, and sees the rest of the machine as it is. A run not
# over in an hour and a half, or OMORFOS_TESTS_WITHIN, as `20m`, is stopped
# and fails, naming the tests it was still waiting on: one that waits for
# good would otherwise hold the tier, and the coverage gate after it, for
# good too.
tested() {
    local within=${OMORFOS_TESTS_WITHIN:-90m} status=0
    if [ -w /tmp/.X11-unix ] || [ ! -e /tmp/.X11-unix ]; then
        timeout --kill-after=60 "$within" "$@" || status=$?
    elif command -v bwrap >/dev/null; then
        timeout --kill-after=60 "$within" \
            bwrap --dev-bind / / --tmpfs /tmp/.X11-unix -- "$@" || status=$?
    else
        echo "/tmp/.X11-unix cannot be written to and bwrap is not installed:" \
            "the tests of programs written for X11 will fail." >&2
        timeout --kill-after=60 "$within" "$@" || status=$?
    fi
    if [ "$status" -ge 124 ] && [ "$status" -le 137 ]; then
        echo "The tests were not over in $within; still running:"
        grep "has been running for over" "$log" | tail -10 || true
    fi
    return "$status"
}

# The tree of what is in the working copy now, untracked files that are
# not ignored included: what a tier ran on, and what a commit of it all
# would hold. Worked out in an index of its own, so that what is staged
# is left as it is.
tree_now() {
    local index
    index=$(mktemp)
    rm -f "$index"
    GIT_INDEX_FILE=$index git read-tree HEAD &&
        GIT_INDEX_FILE=$index git add -A &&
        GIT_INDEX_FILE=$index git write-tree
    rm -f "$index"
}

# Writes down that `tier` passed on `tree`, for the hook that checks a
# push and for `rest`, which need not run again what `handover` ran.
passed() {
    echo "$1 $2" >>"$top/target/gates/passed"
}

# Whether `tier` has passed on `tree`.
has_passed() {
    grep -qx "$1 $2" "$top/target/gates/passed" 2>/dev/null
}

# Each line on which a region begins that the last coverage run did not
# reach, by its file, line and the column of the first such region, with
# the line itself: what the summary only counts. The
# files the gate leaves out are left out here too, as the alias in
# .cargo/config.toml names them.
uncovered() {
    local ignored tab
    tab=$(printf '\t')
    ignored=$(sed -n 's/.*"--ignore-filename-regex=\(.*\)",$/\1/p' .cargo/config.toml)
    # Written in TOML, a backslash is two.
    ignored=${ignored//\\\\/\\}
    # A run in which tests failed reaches less than it would have, and
    # what it did not reach says nothing.
    local check_log=$log candidate
    if [ "$tier" = uncovered ]; then
        check_log=""
        for candidate in "$top/target/gates/handover.log" "$top/target/gates/rest.log" \
            "$top/target/gates/all.log" "$top/target/gates/push.log"; do
            [ -f "$candidate" ] || continue
            if [ -z "$check_log" ] || [ "$candidate" -nt "$check_log" ]; then
                check_log=$candidate
            fi
        done
    fi
    if [ -n "$check_log" ] && grep -q "^test result: FAILED" "$check_log" 2>/dev/null; then
        echo "Tests failed, so what coverage did not reach is not listed."
        return
    fi
    echo "Not reached, by where each region begins:"
    cargo llvm-cov report --json --ignore-filename-regex="$ignored" 2>/dev/null |
        jq -r '.data[0].files[] | .filename as $file | .segments[]
            | select(.[2] == 0 and .[3] and .[4] and (.[5] | not))
            | "\($file)\t\(.[0])\t\(.[1])"' |
        sort -u -t "$tab" -k1,1 -k2,2n -k3,3n |
        # A line once, at the first region on it.
        awk -F "$tab" '!seen[$1 FS $2]++' |
        while IFS="$tab" read -r file line column; do
            printf '%s:%s:%s: %s\n' "${file#"$PWD"/}" "$line" "$column" \
                "$(sed -n "${line}s/^ *//p" "$file")"
        done
}

cleanup_worktree() {
    local wt=$1
    [ -n "$wt" ] || return 0
    git worktree remove --force "$wt" 2>/dev/null || rm -rf "$wt"
    rmdir "${wt%/*}" 2>/dev/null || true
}

# Each commit after `base` by itself, oldest first, up to `tip`, in a
# worktree of its own: formatting, clippy, and once, without the coverage
# gate, the tests of each crate it reaches, as `commit` runs them. A
# commit that passes only with what came after it is found here, as one
# split badly is. The coverage gate is the last commit's alone (ADR 96):
# one that builds and passes its tests is what a bisect or a revert
# needs. One that passed `commit` as it was committed is not checked
# again.
commits() {
    local base=${1:-main} tip=${2:-HEAD} tree commit list
    list=$(tools/unpushed.sh "$base" "$tip")
    [ -n "$list" ] || {
        echo "nothing after $base"
        return
    }
    # Outside the repository: cargo reads the configuration of every folder
    # above the one it runs in, and would take the coverage alias twice.
    tree="$(mktemp -d)/commit"
    trap 'cleanup_worktree "$tree"' EXIT
    trap 'exit 130' INT
    trap 'exit 143' TERM
    for commit in $list; do
        # One whose tree has passed already, as a commit unchanged by a
        # rebase has, would pass again: it is not checked twice.
        local done_before
        done_before=$(git rev-parse "$commit^{tree}")
        if has_passed commit "$done_before" || has_passed commits "$done_before" ||
            has_passed push "$done_before" || has_passed all "$done_before"; then
            echo "=== $(git log -1 --format='%h %s' "$commit"): passed already, as it is" | tee -a "$log"
            continue
        fi
        git worktree remove --force "$tree" 2>/dev/null || rm -rf "$tree"
        git worktree add -q --detach "$tree" "$commit"
        echo "=== $(git log -1 --format='%h %s' "$commit")" | tee -a "$log"
        # One that changes nothing that is built or tested passes as the one
        # before it did, which has passed: `base` was pushed, and the tier
        # stops at the first that fails. Its spelling and links are checked.
        local crates
        crates=$(reached "$commit^" "$commit") || exit 1
        if [ -z "$crates" ]; then
            if ! (
                cd "$tree" &&
                    export CARGO_TARGET_DIR="$top/target/commits" &&
                    step typos &&
                    step cargo test -p omorfos-config --all-features --locked --test links
            ); then
                cleanup_worktree "$tree"
                trap - EXIT INT TERM
                echo "FAILED at $(git log -1 --format='%h %s' "$commit"), the whole of it in $log"
                exit 1
            fi
            passed commits "$(git rev-parse "$commit^{tree}")"
            continue
        fi
        # Each is built where the one before was, so only what changed is.
        if ! (
            cd "$tree" &&
                export CARGO_TARGET_DIR="$top/target/commits" &&
                step cargo fmt --all --check &&
                step cargo clippy --workspace --all-targets --all-features --locked -- -D warnings &&
                reaching "$crates"
        ); then
            cleanup_worktree "$tree"
            trap - EXIT INT TERM
            echo "FAILED at $(git log -1 --format='%h %s' "$commit"), the whole of it in $log"
            exit 1
        fi
        passed commits "$(git rev-parse "$commit^{tree}")"
    done
    cleanup_worktree "$tree"
    trap - EXIT INT TERM
}

# The commit a push's change is counted from: the last before `commit`,
# back to what is pushed, on which everything has passed, as it had on
# what is pushed before it went. Newest first.
passed_before() {
    local each first
    for each in $(tools/unpushed.sh "$1" "$2~1" 2>/dev/null | tac); do
        each=$(git rev-parse "$each^{tree}")
        if has_passed push "$each" || has_passed all "$each"; then
            echo "$each"
            return
        fi
    done
    first=$(tools/unpushed.sh "$1" "$2" 2>/dev/null | head -1)
    if [ -n "$first" ]; then
        git rev-parse "$first^^{tree}" 2>/dev/null && return
    fi
    git rev-parse "$1^{tree}"
}

# Whether what a change reaches, as `reached` says it, has anything that
# is built in it: a crate, or everything. One of a crate's tests alone,
# the scripts and the workflows are not.
built() {
    local word
    for word in $1; do
        case "$word" in
            scripts | workflows | *:*) ;;
            *) return 0 ;;
        esac
    done
    return 1
}

# What a push needs of a commit that has built nothing new since one on
# which everything passed: the code is that code, and the coverage gate,
# its tests and its documentation would say what they said (ADR 96). What
# the change can reach is run, by the one list every tier asks, with what
# is quick and reads the whole tree.
light() {
    echo "=== nothing that is built has changed since everything passed:" \
        "the coverage gate and the tests of the code are not run again" | tee -a "$log"
    step typos
    step .githooks/pre-commit --tree
    step cargo fmt --all --check
    step cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
    step tools/affected.test.sh
    step cargo test -p omorfos-config --all-features --locked --test links
    # The workflows are checked below whether or not they changed.
    reaching "${1//workflows/}"
    step cargo deny check
    workflows
}

# Before a push: everything on the last commit, and each commit not yet
# pushed but the last alone, as the last is what everything ran on. The
# last commit is checked out in a worktree of its own, built beside the
# commits', so that the working copy can go on changing while it runs:
# what passes is the commit, whatever is done meanwhile. Nothing is
# written down for a commit added meanwhile. A commit that has built
# nothing new since one on which everything passed is not built and
# tested again: what it reaches is.
push() {
    local upstream commit worktree reach first promise_base
    upstream=$(git rev-parse --abbrev-ref --symbolic-full-name '@{upstream}' 2>/dev/null || echo origin/main)
    commit=$(git rev-parse HEAD)
    tree=$(git rev-parse "$commit^{tree}")
    echo "=== $(git log -1 --format='%h %s' "$commit")" | tee -a "$log"
    first=$(tools/unpushed.sh "$upstream" "$commit" 2>/dev/null | head -1)
    if [ -n "$first" ]; then
        promise_base=$(git rev-parse "$first^" 2>/dev/null || true)
        [ -z "$promise_base" ] || step .github/promises.sh "$promise_base" "$commit"
    fi
    reach=$(reached "$(passed_before "$upstream" "$commit")" "$tree") || exit 1
    # Outside the repository, as in `commits`.
    worktree="$(mktemp -d)/push"
    trap 'cleanup_worktree "$worktree"' EXIT
    trap 'exit 130' INT
    trap 'exit 143' TERM
    git worktree add -q --detach "$worktree" "$commit"
    if ! (
        cd "$worktree" &&
            export CARGO_TARGET_DIR="$top/target/commits" &&
            if built "$reach"; then
                checked &&
                    { [ "$coverage_ran" -eq 0 ] || passed coverage "$tree"; } &&
                    rest &&
                    fuzzing "$reach" &&
                    case " $reach " in *" scripts "* | *" everything "*) scripts ;; esac
            else
                light "$reach"
            fi
    ); then
        cleanup_worktree "$worktree"
        trap - EXIT INT TERM
        exit 1
    fi
    cleanup_worktree "$worktree"
    trap - EXIT INT TERM
    commits "$upstream" "$commit~1"
    passed push "$tree"
}

# The tests that need a graphics card, which CI does not run, are
# ignored unless asked for, and run here where this user may use one: the
# node OMORFOS_TEST_CARD names, or the first render node (its primary
# node on vgem, as in the tests' common.rs). They are run
# without the coverage gate, which runs as CI has it: what only the card
# reaches is left out of it (ADR 2), so the gate would be the same with
# them, and a second run of it would cost minutes. Where there is no card,
# it is said, so that it is not taken for their having passed. What each
# says is not held until it ends, so that one whose card's driver crashes
# as what it held is let go has said why it failed first (#372).
card() {
    local node=${OMORFOS_TEST_CARD:-/dev/dri/renderD128}
    local device=/sys/class/drm/${node##*/}/device driver=() primary target=
    # On vgem the render node opens but cannot make a dumb buffer (#371).
    # Ask for software drawing there: Mesa 26.2.7 on WSL otherwise tries
    # D3D12, which cannot make the linear buffers we ask for (#370).
    if [ -L "$device" ]; then
        target=$(readlink -f "$device") || exit 1
    fi
    if [[ $target == */vgem ]]; then
        if [ -z "${OMORFOS_TEST_CARD:-}" ]; then
            for primary in "$device"/drm/card[0-9]*; do
                if [[ ${primary##*/} =~ ^card[0-9]+$ ]]; then
                    node=/dev/dri/${primary##*/}
                    break
                fi
            done
        fi
        if [[ ${node##*/} == renderD* ]]; then
            echo "FAILED: $node is vgem's render node. Its primary node is needed to make buffers." | tee -a "$log"
            exit 1
        fi
        driver=("GALLIUM_DRIVER=${GALLIUM_DRIVER:-llvmpipe}")
    fi
    if [ -r "$node" ] && [ -w "$node" ]; then
        step tested env "OMORFOS_TEST_CARD=$node" "${driver[@]}" \
            cargo test -p omorfos --all-features --locked --test integration \
            -- --ignored --nocapture gpu:: sharing:: relayed::
    else
        echo "=== Cannot read and write $node: the tests that need a card are not run." | tee -a "$log"
    fi
}

area() {
    local crates=() tests=()
    while [ $# -gt 0 ]; do
        if [ "$1" = -p ]; then
            crates+=(-p "$2")
            shift 2
        else
            tests+=("$1")
            shift
        fi
    done
    # A whole run of the compositor's crate starts the same pinentry
    # and X servers as its integration tests chosen by name.
    if [ ${#tests[@]} -gt 0 ] || [[ " ${crates[*]} " == *" omorfos "* ]]; then
        pinentry
    fi
    [ ${#crates[@]} -eq 0 ] || step tested cargo test --all-features --locked "${crates[@]}"
    [ ${#tests[@]} -eq 0 ] || {
        step tested cargo test -p omorfos --all-features --locked --test integration -- "${tests[@]}"
    }
}

# Runs `runs` times over the test binaries of each crate `-p` names, or
# the integration binary, with the rest as what to run (#374): each from
# its crate's directory, as cargo runs it, and through `tested`, which
# gives one that starts X servers a directory for them where it must. Each
# run has a time of its own (STRESS_WITHIN, in stress.sh), and a binary two
# of whose runs were not over in it is run no more, so the tier's is not
# set: what a long stress run takes is not a run that waits for good. Every binary is run though one before it failed, so that one flake
# does not hide another. The whole output of each run that fails is kept in
# target/gates/stress/.
stress() {
    local runs=${1:-} crates=() tests=() kept=$top/target/gates/stress built failing=()
    local directory binary
    if ! [[ "$runs" =~ ^[1-9][0-9]*$ ]]; then
        echo "usage: $0 stress <runs> [-p <crate>]... [<filter>]..." >&2
        exit 2
    fi
    shift
    while [ $# -gt 0 ]; do
        if [ "$1" = -p ] && [ $# -ge 2 ]; then
            crates+=(-p "$2")
            shift 2
        elif [ "$1" = -p ]; then
            echo "usage: $0 stress <runs> [-p <crate>]... [<filter>]..." >&2
            exit 2
        else
            tests+=("$1")
            shift
        fi
    done
    [ ${#crates[@]} -gt 0 ] || crates=(-p omorfos --test integration)
    # What the integration binary starts, whichever crates are named.
    pinentry
    step cargo test --all-features --locked "${crates[@]}" --no-run
    rm -rf "$kept"
    built=$(cargo test --all-features --locked "${crates[@]}" --no-run \
        --message-format=json 2>>"$log" |
        jq -r 'select(.profile.test == true and .executable != null)
            | "\(.manifest_path | rtrimstr("/Cargo.toml"))\t\(.executable)"')
    if [ -z "$built" ]; then
        echo "FAILED: no test binary was built for ${crates[*]}" | tee -a "$log"
        exit 1
    fi
    # Read from a descriptor of its own, which nothing a run starts reads.
    while IFS="$(printf '\t')" read -r -u 3 directory binary; do
        (OMORFOS_TESTS_WITHIN=0 step tested env -C "$directory" "$top/tools/stress.sh" \
            "$runs" "$kept/${binary##*/}" "$binary" ${tests[@]+"${tests[@]}"} </dev/null 3<&-) ||
            failing+=("${binary##*/}")
    done 3<<<"$built"
    if [ ${#failing[@]} -gt 0 ]; then
        echo "FAILED: stress of ${failing[*]}; what each said is above, and each run that failed is in $kept" | tee -a "$log"
        exit 1
    fi
}

# The crates a change from `from` to `to`, two trees or commits, can
# reach, as affected.sh says: names, nothing, or `everything`. It stops the
# tier if that cannot be said, rather than take it for nothing.
reached() {
    local said
    said=$(git diff --no-renames --name-only "$1" "$2" | "$top/tools/affected.sh") || {
        echo "FAILED: what the change reaches could not be said" | tee -a "$log"
        exit 1
    }
    echo "$said"
}

# What every commit needs, in a minute or two: the checks that are quick,
# and once each, without the coverage gate, which `push` runs, the tests of
# every crate the change can reach (docs/adr/0094-the-commit-tier-tests-
# what-a-change-can-reach.md). The links between documents are a test of
# every file, and run whatever changed.
commit() {
    local crates
    step typos
    step .githooks/pre-commit --tree
    step cargo fmt --all --check
    step cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
    step tools/affected.test.sh
    step cargo test -p omorfos-config --all-features --locked --test links
    crates=$(reached HEAD "$tree") || exit 1
    reaching "$crates"
}

# The integration tests of `omorfos` start `omorfos-pinentry` from beside
# their own binary, which `cargo test -p omorfos` does not build: only a
# test of the whole workspace does. Built first wherever they are run
# alone, so that a build folder with nothing in it fails no test of
# `ask::` for want of it.
pinentry() {
    step cargo build --all-features --locked -p omorfos-ask --bin omorfos-pinentry
}

# Once, without the coverage gate, the tests of what `reached` said: each
# crate, one of a crate's tests where that is all a path is read by, and
# the checks of the scripts and of the workflows.
reaching() {
    local crates=() word
    case "$1" in
        everything)
            step tested cargo test --workspace --all-features --locked
            fuzzing everything
            return
            ;;
        *[![:space:]]*) ;;
        *)
            echo "=== nothing that is built or tested has changed: no more tests" | tee -a "$log"
            return
            ;;
    esac
    # One word to each, as the names have no spaces.
    for word in $1; do
        case "$word" in
            scripts) scripts ;;
            workflows) workflows ;;
            *:lib) step tested cargo test --all-features --locked -p "${word%:lib}" --lib ;;
            omorfos:integration)
                pinentry
                step tested cargo test --all-features --locked -p omorfos --test integration
                ;;
            *:*) step tested cargo test --all-features --locked -p "${word%%:*}" --test "${word#*:}" ;;
            omorfos)
                pinentry
                crates+=(-p "$word")
                ;;
            *) crates+=(-p "$word") ;;
        esac
    done
    [ ${#crates[@]} -eq 0 ] || step tested cargo test --all-features --locked "${crates[@]}"
    fuzzing "$1"
}

# The fuzzers, a workspace of their own that CI builds with a nightly
# toolchain and nothing else here builds, checked with the project's own
# where what `reached` said is what they call: a change to the relay's
# keeping left one unbuilt on 23 November 2026, and only CI found it.
fuzzing() {
    local word
    # One word to each, as in `reaching`.
    for word in $1; do
        case "$word" in
            everything | omorfos-core | omorfos-relay | omorfos-ipc | omorfos-config)
                step cargo check --manifest-path fuzz/Cargo.toml --target-dir "$top/target/fuzz" \
                    --bins --locked
                return
                ;;
        esac
    done
}

# The scripts of the gates, the hooks and the packaging, by shellcheck,
# and by shfmt as .editorconfig says they are written. Where either is not
# installed, it is said, so that it is not taken for their having passed.
# And the two documents a script worked out, by that script.
scripts() {
    local found=() each
    # Those there are in the commit being checked: one made before a
    # script was moved or written has it elsewhere, or not at all.
    for each in tools/*.sh .githooks/pre-commit .githooks/commit-msg .githooks/pre-push \
        packaging/*.sh packaging/aur/*.sh; do
        [ -e "$each" ] && found+=("$each")
    done
    if command -v shellcheck >/dev/null; then
        step shellcheck "${found[@]}"
    else
        echo "=== shellcheck is not installed: the scripts are not checked by it." | tee -a "$log"
    fi
    if command -v shfmt >/dev/null; then
        step shfmt -d "${found[@]}"
    else
        echo "=== shfmt is not installed: how the scripts are written is not checked." | tee -a "$log"
    fi
    # A commit made before the script was written has none to be held to.
    [ ! -e tools/scale-survey.sh ] || step tools/scale-survey.sh check
    [ ! -e tools/unpushed.test.sh ] || step tools/unpushed.test.sh
    [ ! -e tools/message.test.sh ] || step tools/message.test.sh
    [ ! -e tools/versions.test.sh ] || step tools/versions.test.sh
    [ ! -e tools/gate.test.sh ] || step tools/gate.test.sh
    [ ! -e tools/merge-branch.test.sh ] || step tools/merge-branch.test.sh
    [ ! -e tools/mutate.test.sh ] || step tools/mutate.test.sh
    [ ! -e tools/review-log.test.sh ] || step tools/review-log.test.sh
    [ ! -e tools/stress.test.sh ] || step tools/stress.test.sh
    [ ! -e tools/pre-push.test.sh ] || step tools/pre-push.test.sh
    [ ! -e tools/versions.sh ] || step tools/versions.sh workflows
}

# The workflows, as CI checks them but for what needs the network: each
# action they use has a commit in the lockfile, and actionlint finds
# nothing in them or the scripts they run.
workflows() {
    step zizmor --offline --no-progress .
    step actionlint
    step gh actions-lock --verify-local
}

handover() {
    checked
    step make nightly
    ls -l target/nightly/omorfos
}

# What `handover` checks, which `push` checks too, but for the build.
checked() {
    step typos
    step .githooks/pre-commit --tree
    step cargo fmt --all --check
    step cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
    # As CI's job of formatting and clippy runs it, beside them: a test
    # that reads a file the list of what reads what does not name fails
    # there, as it did #220 on 28 November 2026.
    step tools/affected.test.sh
    # `cargo coverage` is an alias defined in .cargo/config.toml. This is
    # every test, once, with the coverage gate, as CI runs it. Skipped if
    # coverage already passed on this exact tree.
    if ! has_passed coverage "$tree"; then
        explain=uncovered step tested cargo coverage --locked
        coverage_ran=1
    else
        echo "=== the coverage gate passed on this tree already: not run again" | tee -a "$log"
    fi
    card
}

rest() {
    # Check default features without test/dev-dependency feature unification
    # (omorfosctl's dev-dependencies enable omorfos-config/schema under --all-targets).
    step cargo clippy --workspace --lib --bins --locked -- -D warnings
    # As CI has it: the run `handover` made, if it made one on this tree.
    if [ "$coverage_ran" -eq 0 ] && ! has_passed coverage "$tree"; then
        explain=uncovered step tested cargo coverage --locked
        coverage_ran=1
    else
        echo "=== the coverage gate passed on this tree in handover: not run again" | tee -a "$log"
    fi
    step cargo test --workspace --all-features --doc --locked
    step cargo deny check
    workflows
    RUSTDOCFLAGS="-D warnings" step cargo doc --workspace --all-features --no-deps --locked
}

tier=${1:-}
mkdir -p target/gates
# Two runs of the coverage gate at once share the machine, and tests that
# wait on a clock time out: a second waits for the first to end. The lock
# is held by flock, not by a descriptor of this script's, which a program
# a test starts and leaves behind, as a gpg-agent, would keep held.
case "$tier" in
    handover | rest | all | commits | push | stress)
        if [ -z "${GATES_LOCKED:-}" ]; then
            flock -n target/gates/running.lock true ||
                echo "Another run of the gates is going; waiting for it to end." >&2
            GATES_LOCKED=1 exec flock -o target/gates/running.lock "$0" "$@"
        fi
        ;;
esac
log="$top/target/gates/${tier:-none}.log"
if [ "$tier" != uncovered ]; then
    : >"$log"
fi
# What the tier runs on. A tier whose tree changes while it runs has
# passed on neither, and is not written down as passed.
tree=$(tree_now)
# Each tier runs the tools at the versions tools/versions names, and none
# runs with one missing or at another version (#218).
case "$tier" in
    uncovered) ;;
    *) [ ! -e tools/versions.sh ] || step tools/versions.sh check ;;
esac
case "$tier" in
    area)
        shift
        area "$@"
        ;;
    commit) commit ;;
    handover) handover ;;
    rest) rest ;;
    all)
        handover
        rest
        ;;
    commits)
        shift
        commits "$@"
        ;;
    push) push ;;
    uncovered) uncovered | tee -a "$log" ;;
    stress)
        shift
        stress "$@"
        ;;
    *)
        echo "usage: $0 area <filter>... | commit | handover | rest | all | commits [base [tip]] | push | uncovered | stress <runs> [-p <crate>]... [<filter>]..." >&2
        exit 2
        ;;
esac
case "$tier" in
    commit | handover | rest | all)
        if [ "$(tree_now)" = "$tree" ]; then
            [ "$coverage_ran" -eq 0 ] || passed coverage "$tree"
            passed "$tier" "$tree"
        else
            echo "The working copy changed while the gates ran: run them again." >&2
            exit 1
        fi
        ;;
esac
echo "PASSED: $tier"
