# 122. The launcher keeps what was typed for a while

- Status: accepted
- Date: 2026-11-30
- Takes up: [ADR 109](0109-the-launcher-is-spotlights-with-modes-and-providers.md),
  for what closing the launcher keeps

## Context

What was asked, by the maintainer on 29 November 2026 (#245), trying the
launcher: `Super+Space` closes the launcher while it is open, as
Cmd+Space closes Spotlight; what was typed is kept when it is closed so,
or by a click beside it, and shown again, all of it chosen, when it is
opened again; and Escape empties the field, and with the field empty
closes the launcher, keeping nothing. Settled with them on 30 November:
what was typed is forgotten after a while, a minute unless
`config.yaml` says otherwise; the mode it was in is kept with it, until
it is forgotten, or while nothing is typed; and nothing typed is kept
across a lock of the session, as it may be private.

The launcher is a program of its own, started by the compositor when it
is asked for and gone once it closes (ADR 22). So what is kept cannot be
kept in it.

## Decision

**What was typed in the launcher, and the mode it was typed in, are kept
in a file of the user's alone for `launcher.forget` seconds once it
closes, 60 unless set; Escape and a lock of the session forget them; and
the key that opens the launcher closes it.**

- **Where.** `$XDG_RUNTIME_DIR/omorfos/launcher-typed`, made for the user
  alone (a directory `0700`, the file `0600`), in memory rather than on a
  disk, and emptied when they log out. It holds when it was written, in
  seconds, the mode by name, and what was typed; it is written beside
  itself first and put in place whole. It is not passed to the launcher
  as an argument, which every program of the user's could read in the
  list of processes.
- **When it is kept.** As the launcher closes for any reason but Escape:
  `Super+Space`, a click beside it, a program started, or the compositor
  closing it. With nothing typed, nothing is kept, and what was kept is
  forgotten, the mode with it.
- **When it is taken up.** As the launcher opens, if it was written no
  more than `launcher.forget` seconds before, or at any time if that is
  `0`; never if it says it was written after now, as a clock put back
  would have it. It is taken up in its mode, if the launcher offers it,
  with all of it chosen, so that typing takes its place and Enter does
  again what it did. Opened onto every program (`show_programs`), the
  launcher starts empty, and keeps and forgets nothing as it closes: that
  is not what was asked for, and what the launcher kept is left as it is.
- **Escape** takes away what is typed first; with nothing typed, in a
  mode it goes back to everything, as before, and there closes the
  launcher, keeping nothing.
- **A lock** ends the launcher if it is open, before it can keep what was
  typed in it, and removes the file; and removes it again as the session
  is unlocked, since a launcher on its way out as the lock came may have
  written it all the same; and with it, what was being written beside it. Waiting for the launcher to end instead would
  hold the compositor up for as long as it took. Where the file cannot
  be removed, the compositor says so among its problems.
- **The key that opens it.** Asked for while the launcher it started is
  open, the compositor tells the launcher that its surfaces are closed,
  if it has the keyboard, which it holds all the while it is open. It is
  known by what it calls its box, `launcher`, among the programs that may
  lie over everything, as the panel is known by `panel`; another of them
  with the keyboard, as the welcome card, is left be. The launcher takes
  that as a close, and keeps what was typed. Asked for every program
  while it is open, it is left as it is.

## Alternatives

- **The launcher kept running, hidden**, and shown again: what was typed
  in memory, and nothing written; but a program that is not on the screen
  holding the keyboard's last words, and the compositor needing a way to
  show it again that it does not have.
- **The compositor holding what was typed**, told by the launcher over
  IPC: kept in the compositor's memory alone, but a request of the IPC to
  carry private text, which every peer of the socket's could send.
- **Forgetting by a count of locks** given to each launcher started:
  free of any race, but more to pass and keep for what removing the file
  again at the unlock does as well.

## Consequences

- A minute after closing it, the launcher opens empty again; within it,
  what was typed is there to be taken up or typed over.
- What is typed lies in memory, in a file of the user's, for up to
  `launcher.forget` seconds, or until the next lock.
- Escape now takes two presses to close the launcher with something
  typed in it, as Spotlight's does.
- One case is left: with `launcher.forget: 0`, a launcher that was
  writing as the lock came, and won that race, leaves what it wrote if
  the compositor is started anew before the session is unlocked, as the
  new one does not see the unlock. The file is still the user's alone,
  in memory, and gone at logout; removing it as the compositor starts
  would close that too, if it is wanted.

## Addendum: what Enter has taken is not kept

Asked by the maintainer on 1 December 2026, from ADR 123's addendum
(#277): once Enter, or a click on a row, has taken what was found, a
program started or an answer copied, what was typed has done its work,
and the launcher forgets it as Escape does, so that it opens empty the
next time. `Super+Space`, a click beside it, and the compositor closing
it keep what was typed, as above.
