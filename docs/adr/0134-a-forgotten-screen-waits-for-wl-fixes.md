# 134. A forgotten screen waits for `wl_fixes`, from Smithay

- Status: accepted
- Date: 2026-12-05
- Builds on: [15. Several outputs](0015-several-outputs.md), whose five
  seconds a screen is kept for after it goes are, until then, all there
  is; [99. The standards there are, before any of our own](0099-standards-before-inventions.md)
- Takes up: the maintainer's decision of 5 December 2026 on what is left
  of [#323](https://github.com/omorfos/desktop/issues/323), after its
  cause was found

## Context

A screen taken away stops being offered at once, but what programs were
told of it is kept to be bound for five seconds before it goes for good
(ADR 15). A program that reads nothing for those five seconds while a
screen comes and goes, stopped (Ctrl+Z, a debugger) or starved, then
reads of the screen and of its going in one go, binds it as any program
does, and is ended for binding what is gone (#323). The compositor
cannot tell that from a mistake: the protocol had no way for a program
to say it has been told. A longer wait only moves the race. The panel,
the wallpaper, the lock screen, the launcher, the notifier, the picker
and the portal bind `wl_output` as they are told of it, and are no
better off. A test shows what holds today
(`outputs::a_program_that_read_nothing_until_a_screen_that_came_and_went_was_forgotten_is_ended`).

What is agreed for it is `wl_fixes.ack_global_remove`: the second
version of `wl_fixes`, in the core protocol (`wayland.xml`) from Wayland
1.26. A program answers every `wl_registry.global_remove` with it, and
the compositor forgets what was removed once every program told has
answered. libwayland sends nothing by itself: each toolkit does, and Qt,
GTK 3 and 4, SDL, Xwayland, Mesa, Chromium and Firefox had changes for
it written in March 2026; whether each is released was not looked into.

`wayland-server` 0.31.14, in `Cargo.lock`, is made from that file, so
the requests can be read. But Smithay 0.7.0 has no `wl_fixes` at all,
and the registries a program has are known to `wayland-backend` alone
(`known_registries`), which lets nothing outside it ask which they are.
Offering it here would mean a global and handler of our own, with the
first version's `destroy_registry` beside it, and a count of answers
kept against registries that only a change to `wayland-backend` or to
Smithay would let us see; a program often has more than one, its
toolkit's and Mesa's. And a program the relay keeps (ADR 61) is told of
screens through the relay, which keeps its own account of what was
announced.

## Decision

**What is left of #323 is done with `wl_fixes.ack_global_remove`, once
Smithay offers `wl_fixes` at its second version, and not by a `wl_fixes`
of our own on Smithay 0.7.**

- **Until then, nothing changes.** What was told of a screen is kept for
  five seconds after it goes, as ADR 15 says, and a program that binds
  it later is ended. The test above holds that, so that the change, when
  it comes, shows.
- **The wait is watched.** [UPSTREAM.md](../UPSTREAM.md) has the check,
  under Smithay, "A screen that went is forgotten by a clock, not by an
  answer", run with every update of Smithay, as every check there is.
- **When Smithay offers it**, `wl_fixes` goes on the list in
  `omorfos-ipc` (ADR 60) at the version Smithay offers, and what is
  removed is forgotten once every program told has answered. What is not
  decided here is decided then, with what Smithay gives: the bound for a
  program that never answers (one that binds no `wl_fixes`, or only its
  first version, never will), whether that bound is counted by a clock
  that stops while the machine sleeps, as `Instant` is, what the relay
  does, and whether our own programs answer, which comes with
  `wayland-client` or the toolkit they are built on.
- **Nothing of our own is proposed or made meanwhile** (ADR 99): the
  answer is agreed, and only the libraries are behind it.

## Consequences

- A program that reads nothing for five seconds while a screen comes and
  goes is still ended, ours among them. It takes a screen that comes and
  goes within those seconds, which is rare outside a cable that is bad
  or a dock being plugged in, and a program not reading meanwhile.
- No handler of ours has to be kept beside Smithay's, nor taken out
  again when Smithay's comes, and nothing has to reach into
  `wayland-backend`.
- How long it lasts is Smithay's to say. The roadmap's item for #323
  stays open until it does.

## Alternatives

- **`wl_fixes` offered by a handler of ours on Smithay 0.7.** The
  answers could be read, but not counted against a program's registries
  without a change to `wayland-backend` or to Smithay first, the same
  wait by a longer way; and a second handler to keep, and to take out
  when Smithay's comes.
- **A longer wait than five seconds.** It moves the race and does not
  end it, and what is kept for each screen that went is kept longer.
- **Never forgetting a screen that went.** No program is ended, but each
  screen that comes and goes is kept for good, and a dock or a bad cable
  plugged and unplugged over a day grows that without end.
- **Ignoring a bind of what is gone.** The protocol makes it an error,
  and the program would hold an object for a screen that is not there,
  told nothing of it.
