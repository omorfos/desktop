# Agent guide

Read this first. It is the entry point for any AI agent (or human) picking up
work on omorfos. Deeper detail lives in `docs/`.

## What this is

omorfos is a Wayland compositor for Linux (`x86_64`, `aarch64`), written in
Rust. It needs `pkg-config`, `clang` and the development files for
libxkbcommon, pixman, udev, libinput, libseat, GBM, PipeWire (1.4 or
later) and PAM to build, and `dbus-daemon`, `pipewire`, `setpriv`, `Xwayland` and
`pam_wrapper`, GnuPG (`gpg`, `gpg-agent`), `zsh` and `fish` to run the tests. `Xwayland` needs `libEGL` to start at all,
which its package only recommends. `make`, which packages are built
by, needs cargo-about as well, for the licences of the crates.
It is a fresh implementation, not a port: see
[docs/adr/0001-fresh-implementation-on-smithay.md](docs/adr/0001-fresh-implementation-on-smithay.md).

- Every document, by who it is for: [docs/README.md](docs/README.md);
  what each crate is: [crates/README.md](crates/README.md)
- Current state and next task: [docs/ROADMAP.md](docs/ROADMAP.md)
- Layering and crate responsibilities: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)
- The IPC protocol, a compatibility surface: [docs/IPC.md](docs/IPC.md)
- How to test, and how to write code the coverage gate accepts:
  [docs/TESTING.md](docs/TESTING.md)
- What it looks like, and the rules a part is drawn by:
  [docs/DESIGN.md](docs/DESIGN.md); its mark, colours and pictures, and
  how `omorfos-brand` draws them as it is built:
  [docs/BRAND.md](docs/BRAND.md). What is someone else's is credited in
  [CREDITS.md](docs/CREDITS.md) before it is built in.
- Decisions and their reasons: [docs/adr/](docs/adr/)
- Reviews, each with what it found, how it was shown and what to change:
  [docs/reviews/](docs/reviews/)
- What is to go back to the projects omorfos is built on, and how to see
  whether it still has to: [docs/UPSTREAM.md](docs/UPSTREAM.md)
- What omorfos speaks that is not yet a standard, and where each is to
  be raised: [docs/STANDARDS.md](docs/STANDARDS.md). Something agreed
  is used before anything of our own is made
  ([ADR 99](docs/adr/0099-standards-before-inventions.md)).
- Routines, step by step, in [.agents/skills/](.agents/skills/): handing a
  change over (`handover`), a failed pipeline (`ci-failure`),
  Dependabot's updates (`dependencies`), the session's log on the
  machine it runs on (`session-log`), and a review of any kind
  (`review`), which starts the read-only reviewers in
  [.agents/agents/](.agents/agents/), one for each dimension, at once.
  Which model reads each dimension is chosen in the agent tool's own
  configuration, outside the repository; where it chooses none, each
  reviewer runs on the session's model.

## Priorities, in order

1. **Security.** No `unsafe` in our crates (`forbid`), but for the
   buffers of PipeWire streams in `omorfos-pipewire`
   ([ADR 41](docs/adr/0041-pipewire-buffers.md)), to go as soon as a
   safe way exists. Treat every Wayland client, IPC peer and config file
   as untrusted input.
2. **Correctness.** 100% coverage, enforced in CI.
3. **Performance.** No work when nothing changes; no allocation in hot paths.
4. **Clean architecture.** Dependencies point inwards; the domain knows
   nothing about Smithay, the filesystem or the clock.
5. **User experience.** Sensible with zero configuration; a mistake in the
   config never breaks the session.
6. **Lean.** Every dependency and feature has to justify itself.

## Before every push

```sh
tools/gates.sh push
```

What the gates are is said in one place, the table of tiers in
[docs/TESTING.md](docs/TESTING.md), under "Tiers", and run by
`tools/gates.sh`, at the versions of the tools `tools/versions` names:
every gate must pass on the last commit that is pushed, and each commit
before it must build and pass the tests of what it reaches, alone
(ADR 96). CI runs the same on what is pushed.
`tools/gates.sh push` runs them on the last commit, in
a worktree of its own so that work can go on meanwhile, and checks each
before it that is not yet pushed, and writes down what passed; the push
hook refuses a commit it has not written down. A commit that changes
nothing that is built, as one to the documents, is tested by what reads
what it changed and not built again. Before every commit,
`gates.sh commit` runs
what is quick: formatting, clippy, and once, without the coverage gate,
the tests of every crate the change can reach (ADR 94). A commit the push finds wanting is put right before it
goes, as nothing of it has left the machine. The tiers are in
[docs/TESTING.md](docs/TESTING.md), under "Tiers". Once per clone,
`git config core.hooksPath .githooks` sets up the hooks: the commit hook
refuses a line left in from debugging, the message hook a message that
`committed` refuses as CI does, or with no body or a word misspelt
(`tools/message.sh`, which CI runs too), and
the push hook what the gates have not passed.

To try a change by hand on real hardware, build with the `nightly` profile
and install from `target/nightly/`. It is optimised like a release but skips
link-time optimisation and keeps what did not change, so building again
after a change takes seconds where `--release` takes many minutes:

```sh
make nightly
sudo make install PROFILE=nightly
```

Packages are built with `--release`, as plain `make` does. The `Makefile`
lists the programs; a new one is added there, and to the packaging, with
an `About` in its library and its page among those the compositor's tests
make.

## Two machines

Work goes on at two machines at once, and each has its part:

- **The machine for building** (WSL, many cores, no screen of its own):
  the changes themselves, every gate, the coverage gate among them,
  reviews, measuring, and anything long.
- **The machine with real hardware**: trying what is under "To be tried
  by hand" in [docs/ROADMAP.md](docs/ROADMAP.md), what only a card, a
  TTY, a seat or a real screen shows, judging the look by eye, and small
  changes that touch nothing the other has open.

They hand work over like this:

1. **Claim before starting.** Before taking an item, look at
   `gh issue list` and `gh pr list`. An item is taken by opening an issue
   that names it as soon as work on it begins, which needs nothing
   pushed; then, with the first commit, by pushing its branch and opening
   a draft pull request that closes the issue (`Fixes #n`). The branch
   and that pull request, and only they, are pushed without being asked.
   Work given up is said so on the issue, which is closed, so that the
   item is free again.
2. **From building to trying.** A change merged that has not been tried
   on real hardware adds what to try, and what should be seen, to "To
   be tried by hand".
3. **From trying back.** What was tried comes off that list. What went
   wrong is opened as an issue, with what was done and what was seen,
   not written into the roadmap: `docs/ROADMAP.md` is changed by nearly
   every pull request, and changed at both machines at once it is where
   they would conflict. The machine for building takes it up from the
   issue, and puts it on the roadmap with the fix.
4. **A word between them, where it can be had.** The pull requests and
   the issues are all that is needed, and all that is relied on: they
   are there whoever works at each machine, a person or an agent, and
   whichever tool that agent is, and whether or not the other is at
   work. Where the two can also reach each other directly, as sessions
   of Claude Code connected by Remote Control can, one may tell the other
   when something is ready to try or has gone wrong, to save it waiting;
   but nothing is said only that way.

## Rules

- **Coverage is 100%** of lines, functions and regions (`cargo coverage`, an
  alias in `.cargo/config.toml`). Do not lower the gate. Code that cannot run
  in CI (real GPU, TTY, seat), or whose running cannot be counted (a process
  becoming another program), is kept free of decisions and listed in
  [docs/adr/0002-coverage-policy.md](docs/adr/0002-coverage-policy.md) before
  it is excluded. The files excluded today are listed there, each with its
  reason.
- **Test behaviour, not implementation.** Test names read as sentences
  describing the behaviour.
- **No panics in non-test code:** `unwrap`, `expect`, `panic!`, `todo!` and
  `dbg!` are linted. Return errors. A thread is started by
  `omorfos_ipc::threads::start`, as `std::thread::spawn` panics where none
  can be (ADR 95).
- **Document every public item** (`missing_docs` is on).
- **Never weaken a lint** to make code pass. A local `#[expect(..., reason =
  "...")]` with a real reason is acceptable; a blanket `allow` is not.
- **New dependencies** must pass `cargo deny check` and be justified in the
  commit body. Prefer the standard library. A second version of a crate
  already in the tree fails it: update both together, or list it under
  `skip` in `deny.toml` with what holds it back.
- **Error paths count.** The region gate treats an untested `?`, an untaken
  `let ... else`, and the implicit else of an `if let` as uncovered. Make
  the failure reachable from a test (a real error, not a mock, where
  possible). Where it truly cannot happen, remove the branch by modelling
  the data so the impossible case does not exist, instead of hiding it.
- **Test the compositor through a real client.** `crates/omorfos/tests/integration`
  runs the compositor and a scriptable Wayland client on one thread and draws
  with the software renderer, so tests can assert on protocol events and on
  pixels. A Smithay handler method only exists if a test makes a client
  call it.
- **Wait for effects that depend on a file descriptor closing.** A client
  disconnecting and a file-change notification both happen when the last
  copy of a descriptor closes. Tests run in parallel in one process, and a
  test that starts a program briefly duplicates every descriptor, so these
  effects can arrive late. Use `Session::eventually` instead of asserting
  straight away, and stress the suite (run the test binary a few hundred
  times) after adding tests that spawn processes or watch files.
- **Drawn text depends on the installed fonts.** CI has DejaVu; your machine
  may resolve `sans-serif` to something else, with different glyph shapes.
  Tests on text must hold for any font: assert on where ink may and may not
  be, not on exact pixels. To reproduce CI, put DejaVu's `.ttf` files in a
  directory, name it in a `<dir>` element of a minimal `fonts.conf`, and run
  the tests with `FONTCONFIG_FILE` pointing at that file.
- **A Wayland protocol is offered by being added to the list** in
  `crates/omorfos-ipc/src/protocols.rs`, at the version offered, with a
  note on how a program's state in it is made again when the compositor
  is started anew, or that there is none ([ADR 60](docs/adr/0060-the-session-outlives-the-compositor.md)).
  A test fails while what the compositor offers is not that list.
- **Configuration types validate while deserializing** (`try_from`), so parser
  errors carry a line and column. After changing them, regenerate the JSON
  Schemas, and the list of what they promise, `schemas/promised.txt`:
  `OMORFOS_BLESS=1 cargo test -p omorfos-config --all-features --test schemas`.
  A commit that takes a line away from that list is a breaking change and
  is marked as one (ADR 73); CI fails one that is not.
- **What a translated program says is a message** (ADR 79): its English
  in `crates/omorfos-i18n/i18n/en/<program>.ftl`, said through
  `omorfos-i18n`, never written
  in the code. A message added in English is said in English by every
  other language until it is translated; the tests hold each language to
  the English. The panel, the lock screen, the boxes that ask for
  passwords, `omorfos-session`'s notices, the launcher, the welcome card,
  the screenshot picker's line of help, the portal's question and what
  it says while the screen to share is picked, and the compositor's menus,
  tiling pictures, screens' question, notices and About are translated
  so far.
- **The manual pages in `man/` are made, not written** (ADR 77): from each
  program's `About`, which its `--help` is made from too, and from the
  schemas. After changing either, make them again:
  `OMORFOS_BLESS=1 cargo test --workspace --all-features manual_page`.
- **Record significant decisions** as a new ADR in `docs/adr/`, and keep
  `docs/ROADMAP.md` current when a task is finished.

## Commits

[Conventional Commits 1.0.0](https://www.conventionalcommits.org/en/v1.0.0/),
checked by `committed` in CI.

- Subject: `type(scope): imperative summary`, lower case, no full stop, at
  most 72 characters. Scope is the crate without the prefix (`core`,
  `config`, `ipc`) or an area (`ci`, `docs`).
- Body: always present. Explain why the change is needed and what it does,
  plus any trade-off taken. Wrap at 100 columns.
- Breaking changes: `!` after the type and a `BREAKING CHANGE:` footer.
- One logical change per commit (atomic commits): each commit builds and
  passes the checks on its own.
- A clean history matters more than leaving a branch as it was pushed.
  A branch other than `main`, a pull request's above all, is rebased onto
  `main` rather than merged with it, and its fix-ups squashed into the
  commits they fix, before it is merged; once rebased it is pushed again
  with `git push --force-with-lease`, which refuses to write over what
  another has pushed meanwhile.
- `main` is protected at all costs: it is never rebased, never forced,
  merged into by fast-forward only, and pushed by the maintainer alone.
  Nothing is pushed to it by an agent, by a command naming it or by one
  that does not name where it goes.
- A branch is made with `git switch -c <name> --no-track origin/main`, or
  from `main`, and pushed with `git push -u origin <name>`, naming it:
  one made from `origin/main` tracks it, and where `push.default` is
  `upstream` a plain `git push` sends the branch's commits to `main`.
- Releases are derived from these messages; see
  [docs/RELEASING.md](docs/RELEASING.md). A new workspace crate must be added
  to `.github/release-please-config.json` so its `Cargo.lock` version is
  bumped.
