---
name: handover
description: The routine for a change to omorfos from start to merge - branch, implement, run every gate, build for the maintainer to try on real hardware, and commit and merge only on their word. Use when starting a roadmap item or any feature or fix, when about to say a change is ready, and when told "commit and merge".
---

# Handing a change over

The rules are in `AGENTS.md` and how to test is in `docs/TESTING.md`. This
is the order things are done in, and what the maintainer expects to be told.

## 1. Start

- Take the next open item from `docs/ROADMAP.md` unless told otherwise.
- Branch from `main`: `feat/<what>`, `fix/<what>` or `docs/<what>`.
- A repair to a `main` that is already pushed and broken (CI failing) is
  the one thing done straight on `main` and committed without being asked.
  Say so afterwards.

## 2. Implement

- The model first (`omorfos-core`, `omorfos-config`), with its tests, then
  the compositor, then a test through a real client.
- Write the failing test first, and after each step run the tests of what
  is being changed, which take a second or two, not the whole suite:

  ```sh
  tools/gates.sh area -p omorfos-core tiles::
  ```

- After changing configuration types, regenerate the schemas and
  `schemas/promised.txt`:
  `OMORFOS_BLESS=1 cargo test -p omorfos-config --all-features --test schemas`.
  A line gone from `promised.txt` is a breaking change: its commit is
  marked with `!` (ADR 73), or CI fails it.
- Update the guide, `docs/guide/`, for anything a user can set or do: the
  page of the file it is set in, the page of what it is about, and the
  first page if it changes what a first login meets. The files' examples
  and the copy of the built-in theme are checked by tests against the
  defaults, and the keys the first page names against the built-in
  bindings.
- Tick the item in `docs/ROADMAP.md`, and add what the work showed is
  still missing.
- A library or program that is now needed, to build, to test or to run,
  is recorded everywhere at once: "What it needs" in `README.md`, the
  packages installed in `.github/workflows/`, `depends` or `recommends`
  in the `[package.metadata.deb]` of `crates/omorfos/Cargo.toml` (shared
  libraries are found by `$auto`; what is loaded or run at run time is
  not), and `depends`, `makedepends` or `optdepends` in
  `packaging/aur/PKGBUILD`.
- A decision someone would later ask "why" about gets an ADR, numbered
  after the last in `docs/adr/`, or a paragraph added to the ADR it
  belongs to.
- A test that passes the first time it runs is shown to fail with the
  fault it is about put in for one run, with `tools/mutate.sh`
  (`docs/TESTING.md`, "A test that passes at once"); `docs/TESTING.md`
  lists what else catches tests out.
- A change to how a part looks or moves, beyond a colour or a size, goes
  by "How a part is redesigned" in `docs/DESIGN.md`: what was asked
  written down first, what it does settled before how it looks, built
  in steps that can each be seen.
- Some changes touch the same places every time; each place is checked
  by a test or the build, but one at a time:
  - **A part of the theme**: the `Part` enum in
    `crates/omorfos-config/src/style.rs`, its doc comment saying which
    properties are used and which states it has, `Part::ALL` and its
    count, its name in `Part::name` and in the list of names in the test
    there; its rule in `crates/omorfos-config/src/default.css`, and the
    same in the copy of the built-in theme in `docs/guide/theme.css.md`;
    the list of parts in the guide; and the `backdrop-filter` or
    `box-shadow` row of the guide if it uses them.
  - **An action**: the `Action` enum in
    `crates/omorfos-config/src/action.rs`, its doc comment (the schemas'
    words), the parse test there; its arm in `Compositor::perform`; a row
    in the guide's table of actions; the schemas blessed, which adds a
    line for `keys.yaml` and `menu.yaml` to `promised.txt`; and no
    default key unless the review of the defaults says so.
  - **A key of `config.yaml`**: the type in
    `crates/omorfos-config/src/general.rs` with `deny_unknown_fields`, a
    parse test of its default, each value and a wrong one, its export in
    `lib.rs`; the schemas blessed; the example `config.yaml` at the top of
    the guide, which is checked against the defaults, and a section of the
    guide.

## 3. Gates

Before running the `handover` tier, have the unit read by an independent
reviewer that changes nothing: the agent tool's `verify` agent where it
has one, or else an agent on a model other than the one that wrote the
change, given this section. Give it the base and head of this unit of
work and identify any uncommitted and untracked changes. Keep unrelated
work out of the unit. On the first pass it reads the full unit and
checks that no errors were
swallowed (`let _ =`, `.ok()`), no coverage was left unasserted, no logic
was added to excluded files, no scope was silently dropped, and no referee
files were altered
without approval. Include its verdict in the handover report, and with
it, as a command prints it rather than as anyone says it, what changed
among the referee files:

```sh
paths="tools .githooks .cargo .github .agents deny.toml clippy.toml \
  rustfmt.toml Cargo.toml committed.toml _typos.toml rust-toolchain.toml \
  crates/omorfos-pipewire/Cargo.toml AGENTS.md"
git diff --stat <base> -- $paths
git status --porcelain -uall -- $paths
```

A second pass is given the first's findings and what changed between the
trees it read, and reads the full unit again if the base, the scope,
shared test helpers or referee files changed. After two passes, what is
still open goes to the maintainer before going on.

With that reviewer, and at once with it, start the reviewers the change calls
for, over the same range, each as the `review` skill says under "Start
the reviewers":

| What the change touches | Reviewer |
|---|---|
| Anything that comes to omorfos from outside it: what a Wayland or X11 program, a relayed program, an IPC peer or a D-Bus caller sends; a file it reads, as the configuration, a theme, a cursor, an icon, a picture or a desktop entry; the environment; what a program it starts gives back; what comes over the air | `review-security` |
| The lock screen, and what unlocks it | `review-security` |
| A secret, as a password, a key or a token, and the boxes that ask for one; anything else private, as what is on the screen, what is typed, the clipboard or a private window (ADR 84) | `review-security` |
| What a program is let do: its role (ADR 37), its sandbox, a protocol or a portal that is not for every program | `review-security` |
| A thread of its own, a process it starts, a socket, a file it watches, a lock between threads or on a file, a restart, or how an error is recovered from | `review-reliability` |

A row names a kind of change and gives cases of it, not the whole of it:
a change of that kind calls for the reviewer though its case is not
listed, and where it is not plain whether a row applies, it does. A
reviewer more than one row calls for is started once. The other
reviewers are run when a review is asked for. A change to a dependency
calls for no reviewer yet, whether it is made by hand or is one of
Dependabot's updates, which go by the `dependencies` skill and do not
pass through here: no reviewer's file says what to look for in a
dependency. The gates hold it meanwhile, `cargo deny` among them, and
having a reviewer read one is an item of the roadmap. What comes back is
checked as `review` says under "Check what comes back". A finding ranked
high or medium is put right before the change is handed over, by a test
written first; a low one goes on the roadmap. These make no write-up in
`docs/reviews/`, which is for a review that was asked for: the handover
report says which reviewers ran, what each found and what was done about
it, and, where a row applied and its reviewer was not run, why.

In tiers, each of which `docs/TESTING.md` says the steps of under
"Tiers", the one place they are said. Before handing over, the
`handover` tier, on the tree as it will be committed.

```sh
tools/gate.sh handover
```

Run every tier but `area`, which takes seconds, through `tools/gate.sh`,
in the background: it runs
`tools/gates.sh <tier>`, records the verdict with the tree it ran on,
which `tools/merge-branch.sh` reads, and says only what failed, or on a
pass of `handover`, the size of `target/nightly/omorfos`. A verdict marked
`STALE` is of a tree that changed while it ran, and proves nothing: run
it again. `tools/gate.sh status` says the last verdict of each tier.

The `rest` tier is started in the background as the build is handed
over (step 5). Before a commit,
the `commit` tier has to have passed; before the maintainer is told
`main` is ready to push, the `push` tier (step 6). A tier that runs the
coverage gate waits for one already running it, as two would share the
machine and the tests that wait on a clock would time out.

The tools are in `~/.cargo/bin`, but for `gh actions-lock`, an extension
of `gh`, at the version CI installs. Each tier keeps its whole output in
`target/gates/<tier>.log`: read that, not a filtered copy, when a step
fails. When the coverage gate fails, the tier lists each line it did not
reach, with the file, the line and the column; `tools/gates.sh uncovered` lists
them again from the last run. Mark a line put in only to find something
out with the word `DBG`, as `eprintln!("DBG ...")`: the `handover` tier
and the commit hook refuse a change that still has one. The agent's
formatter hook formats a Rust file each time it is edited or written as a
file, but not one changed by a command, such as a script that rewrites
it: the format gate still counts. If the change touches anything that runs on a thread
of its own, starts a process, uses a socket or watches a file, stress the
tests that reach it as `docs/TESTING.md` says, and say in the report how
many runs passed. A test that fails only sometimes is a bug ("Flaky tests"
there), never one to run again until it passes.
If the change touches buffers of the graphics card, pictures of the screen
or sharing it, run the tests that need a card, which CI skips, as
`docs/TESTING.md` says, and say in the report whether they ran.

## 4. Build for trying by hand

The `handover` tier builds it, with the nightly profile, and says the
size of `target/nightly/omorfos`.

## 5. Report, and stop there

Leave the work uncommitted, start the `rest` tier in the background, and
tell the maintainer:

- what to try, step by step, and what they should see;
- what they might not expect: a default that changed, something that
  only real hardware can show, what was left out and put on the roadmap;
- the install command, and the size in bytes of `target/nightly/omorfos`,
  so that a stale install shows:

  ```sh
  sudo make install PROFILE=nightly
  ```

- what is next in the order;
- that the `rest` tier is running, and, once it ends, how.

Say what was not verified. Code in the hardware backend is never run by
the tests; say so when a change depends on it.

## 6. On "commit and merge"

`tools/merge-branch.sh` does what the steps below say of merging: it
refuses unless `commit` passed on what the branch holds, checks its
messages, fast-forwards `main` and deletes the branch.

- The `commit` tier has to have passed on the tree as it is committed. If
  anything changed since it ran, run it again, as the last thing before
  `git commit`.
- One logical change per commit, each of which builds and passes alone. If
  a change has to be split, split it by whole files. Never by staging
  hunks and stashing the rest: that broke `main` once. Split only where
  the parts are changes someone would revert alone.
- Where one file holds parts of two commits, give the first commit a
  version of the whole file that has only its part: `main`'s version with
  that part made, or, where the work went in steps, the file as it was
  after the first step, kept aside then for the purpose (copy the files a
  step touched before going on to the next). Commit it, put the final
  version back, and commit the rest. Before merging, the last commit's
  tree is the tree the gates passed on: `git rev-parse 'HEAD^{tree}'`.
- The commit hook is in `.githooks/`. If `git config core.hooksPath` does
  not say `.githooks`, set it, and say so.
- The message follows `AGENTS.md`: Conventional Commits, a body that says
  why and what and the trade-off, wrapped at 100 columns. Check it:
  `committed --config committed.toml main..HEAD`.
- Merge into `main` by fast-forward only, and delete the branch.
- Then, on `main`, run `tools/gate.sh push` in the background: every gate on
  the last commit, and each other commit not yet pushed that did not pass
  `commit` as it was made, each in a worktree of its own (ADR 96). The
  working copy is not what it checks, so take up the next item on a
  branch meanwhile. If it fails, put the commit right where it is,
  amending it or, for one further back, rebasing onto `origin/main`, and
  run it again: nothing of it has been pushed. The push hook refuses
  any commit it has not passed. If `origin/main` has moved, rebase onto
  it first, as what is pushed is what has to have passed.
- Never push. The maintainer pushes. Say how far `main` is ahead of
  `origin/main`, and that `push` passed on it.
