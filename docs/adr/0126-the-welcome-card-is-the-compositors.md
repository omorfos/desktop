# 126. The welcome card is the compositor's, and the cards are drawn by one set of parts

- Status: accepted; its choices given over to Settings, once it is
  built, by [133. The welcome card shows, and Settings sets](0133-the-welcome-card-shows-and-settings-sets.md)
- Date: 2026-12-01
- Takes up: [ADR 98](0098-which-programs-stand-alone.md), which listed
  the welcome card among omorfos's own programs;
  [ADR 81](0081-programs-change-config-yaml-as-a-person-would.md), for
  who writes `config.yaml`; [ADR 123](0123-the-launcher-and-the-cards-drawn-anew.md),
  for the parts it drew with

## Context

The welcome card was a program of its own, `omorfos-welcome`, a surface
of layer-shell drawn in the launcher's parts of the theme, with its own
copy of how a card is laid out, how its keys and its pointer are taken,
which button the keyboard is on and how a press is made. "About" and
the card of the keys are the compositor's. Trying the three side by
side on 1 December 2026, the maintainer found the welcome card did not
follow the rules the other two do: not glass, its button that closes
badly placed in a corner of another radius, its keys not drawn as keys,
what its steps list not drawn as the cards' rows, its buttons not
behaving as theirs do, and its foot saying that a click beside it puts
it away, which it did not.

The [review of it for accessibility](../reviews/2026-12-01-the-welcome-card.md)
found ten things more, seven of which come of that copy: the pointer
lighting only one button and leaving it lit, the launcher's corners,
Tab reaching its button that closes last, its ring following the
pointer, no hand over its buttons. Each could be put right in the
program, and would drift again: a fix to one card would be a fix to it
alone.

What the program stood on for being one is little. ADR 98 has it among
omorfos's own, not among what stands alone: it never runs where omorfos
is not. All it reads and writes, the compositor already links: the
desktop entries and default applications its root menu opens,
`omorfos-brand`, which draws "About"'s mark, and `omorfos_config::edit`.

## Decision

**The welcome card is a card of the compositor's, shown, drawn and
driven as "About" and the card of the keys are, and the three are drawn
by one set of parts, each made once: the box and its glass, the head,
the button that closes, the line at the foot, the rows of what is
listed with keys drawn as keys, the buttons and how they are pressed,
what Tab walks and when the ring is shown, the list that scrolls with
its shades and its bar, and what the pointer is over.**

- **The program `omorfos-welcome` and its crate go.** What of them was
  not a card, which wallpapers are offered, which applications open
  what, saving a choice and marking the card closed, goes into the
  compositor, which links nothing it did not.
- **It is shown at a first login by the compositor itself**, unless the
  file `welcomed` is in the session's state directory, the same file
  as before, so that whoever closed it is not greeted again; and from
  `show_welcome` and the menu. Asked for while it is shown, it stays,
  so that a step half done is not lost. Closing it, by Finish, its
  button, Escape or a press beside it, marks it closed.
- **The compositor writes `config.yaml` for it, and only so**: through
  `omorfos_config::edit` alone (ADR 81), only on a person's own choice
  on the card, only the keys and values the card offers, on the
  compositor's loop, reading the configuration again at once, so that
  the desktop behind changes in the same turn. A file it will not
  change is left alone and said on the card, in full.
- **Its words are the compositor's**, in `compositor.ftl`; the keys it
  lists are said as the card of the keys says them (ADR 79).
- **It is drawn in "About"'s parts**, and in `dialog.welcome`'s where it
  has something of its own: the heading of each step, and the pictures
  it offers. `launcher`'s parts no longer reach it.

What changes, against the program, besides what the review found:
a press beside it puts it away, as beside the other cards; the
bindings of the keys work while it is shown, as they do while "About"
is; nothing is dimmed behind it; and a compositor started anew, losing
its cards, loses the step it was at.

## Consequences

- A fix to how a card is drawn or driven is made once, for all three.
- The compositor writes a file of the user's on the user's word. A
  write to a slow or distant home holds the desktop for as long as it
  takes, as `edit` makes sure it is on the disk; it is tried by hand,
  and moved to a thread of its own if it shows.
- Packages no longer install `omorfos-welcome`, nor its manual page;
  `launcher { ... }` in a theme of one's own no longer changes the
  welcome card. Both are breaking changes, and said so.

## Alternatives

- **Each finding put right in the program.** Seven fixes made a second
  time, and drifting again with the next change to the cards.
- **A library of cards both draw with.** The program would still take
  its own keys and pointer, and be glass only by the compositor's say;
  half the copy would remain.
- **The crate kept, as a library of the card's steps.** It would hold
  little the compositor's own module does not, and keep a program's
  name, its manual page and its packaging for nothing.
- **The write by `omorfosctl` or on a thread.** Either is a second way
  for a choice to go astray, for a stall not yet seen.

## Addendum: the card steps aside for what a binding opens

Asked by the maintainer on 1 December 2026, from finding 4 of the
[review of the three cards](../reviews/2026-12-01-the-three-cards.md),
and settled then.

The card teaches the keys that start a terminal and open the launcher,
and kept the keyboard while what they opened could have been typed
into. Now a binding that opens something, a program, the launcher, its
programs or what opens a kind of thing, has the card step aside: it
keeps its step and what was chosen, and is drawn behind the windows,
with neither the keyboard nor the pointer. A press on it, where nothing
is over it, or `show_welcome` takes it back, over everything with the
keyboard again. A binding that does something else, such as showing the
card of the keys, leaves it where it is.

The alternatives were to put the card away, which loses the step and
marks it closed for something the user did not mean to close; and to
have it take only its own keys once something else has the keyboard,
which leaves a card over the window being typed into.

## Addendum: no Skip

Asked by the maintainer on 1 December 2026, trying the card: Skip did
what the bead in its corner, Escape and a press beside it already do,
which the line at its foot says, and took room from Back and Next. It
is gone; the foot has Back and Next alone, the line's words running as
far as Back's place. This undoes ADR 123's "Skip stays where it is".
