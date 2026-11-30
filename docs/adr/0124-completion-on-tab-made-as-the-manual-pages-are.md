# 124. Completion on Tab, made as the manual pages are

- Status: accepted
- Date: 2026-11-30
- Takes up: [ADR 77](0077-manual-pages.md), for what is made from each
  program's `About` and the schemas

## Context

What was asked, by the maintainer on 29 November 2026 (#248), after
trying `omorfosctl config set`: `omorfosctl` completing on Tab in bash,
zsh and fish, its commands and options, and what it can know of their
arguments, as the keys of `config.yaml` after `config set` and the values
a key takes where they are few; made, as the manual pages are, from its
`About` and the schemas, with a test that fails while they are not made
again; and installed where each shell looks.

## Decision

**A script for each shell, made by a test from the program's `About` and
what else it knows, kept in `completions/` and installed by every
packaging, as the manual pages are.**

- **What is offered depends only on the words typed before the one being
  completed**, and each script is that, written out: a list of the words
  that may have been typed, and what follows each. The shells are not
  asked to understand the program, and the three scripts cannot differ in
  what they offer, only in how they say it. An option that takes
  something, as `--socket PATH`, is passed over with it first; after it,
  where it takes a path, files are offered.
- **What `About` says**: the first words of the commands and the options
  at first, the next word of a command of several after the one before
  it, as `check` after `config`, and a command's own options, as
  `--whole` after `report`. Each with what it does, where the shell shows
  it, as zsh and fish do.
- **What `omorfosctl` knows besides**: the actions after `action`, with
  what each does, and the words one takes where they are few, as `left`
  after `tile`, from the schema of `keys.yaml`; a program to start after
  `action spawn`; the keys of `config.yaml` that take one value written
  as a word after `config set`, and after each its values by name, or
  `true` and `false`. A key in a list, or under a name of the user's own,
  is left out, as a path cannot reach it.
- **A key, and a value by name, are told by the first sentence their
  schema says them in**, on one line without its full stop, where the
  shell shows what a word is, as `git`'s completions are in zsh and fish;
  as are the words an action takes. More than a sentence would not fit on
  the line; the manual page says the rest.
- **Only words every shell reads as themselves** are offered: letters,
  digits, `_`, `.`, `+` and `-`. Making a script fails on any other, as
  bash would split it and zsh read a `:` in it as the start of what it
  is.
- **Made again by the command that makes the manual pages**, `OMORFOS_BLESS=1
  cargo test --workspace --all-features manual_page`, as the test that
  keeps them is named with it.
- **Installed where each shell looks**: bash's under
  `share/bash-completion/completions/`, zsh's under
  `share/zsh/site-functions/`, and fish's under
  `share/fish/vendor_completions.d/`; but for the `.deb`'s zsh script,
  under `/usr/share/zsh/vendor-completions/`, the one Debian's zsh reads.
- **The tests run the scripts in the shells**, bash and zsh with what
  they would call to offer each word stood in for, fish completing a line
  itself, so `zsh` and `fish` are needed to run them, as `bash` is.

## Alternatives

- **A script for each shell that asks the program**, as a hidden
  `omorfosctl complete` command would answer. Always as new as the
  program, but a command to keep that is not for people, and a process
  started at every Tab.
- **Written by hand.** What the issue asked against: they would fall
  behind the program at its first new key.
- **A library such as `clap_complete`.** Made for `clap`, which omorfos
  does not use (ADR 77).
- **Nushell's as well.** The only other shell worth it on Linux, and
  left until asked for.

## Consequences

- A new command, option, action or key of `config.yaml` is followed by
  making the scripts again, as the manual pages are, or the test fails.
- The other programs that take options, `omorfos` and `omorfos-session`
  among them, can be given theirs the same way, each from its `About`;
  none is yet.
- What the scripts do once a shell loads them is tried by the tests with
  stand-ins for bash's and zsh's own functions; Tab in each shell is to
  be tried by hand.
