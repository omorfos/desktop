# 133. The welcome card shows, and Settings sets

- Status: accepted
- Date: 2026-12-04
- Amends: [ADR 126](0126-the-welcome-card-is-the-compositors.md), whose
  card writes `config.yaml` for its choices; from when Settings is
  built, it writes nothing
- Takes up: the maintainer's decisions of 4 December 2026, after the
  [review of two more schemes](../reviews/2026-12-04-two-more-schemes.md),
  whose finding 11 found the card's "Light or dark" made for a choice of
  three

## Context

The welcome card has four steps: the keys that matter, light or dark,
the wallpaper, and what opens what. Three of them are choices, which the
compositor writes into `config.yaml` (ADR 126). With themes that carry
their schemes (ADR 132), the choice of a look is a theme, a scheme and
an accent, and each new way to change the look would be one more choice
on a card meant to be read in a minute. Settings, when it is built
(stage 7), offers every one of them, and is where they are changed
later; two places to choose the same thing drift apart.

The maintainer asked for the card to teach instead: to show something
being done, the scheme changed and the desktop turning with it, and to
offer a button to Settings, which does not put the card away.

## Decision

**Once Settings is built, the welcome card sets nothing. Each step that
was a choice shows what can be changed, as a picture the compositor
draws moving, and offers a button that opens Settings at that page; the
card steps aside for it and keeps its place.**

- **Until Settings is built, the card is as it is**, its choices
  written by the compositor as ADR 126 has them. The change comes in the
  same change that brings Settings, so that no step ever points to
  something that is not there.
- **The steps**: the keys that matter, as now; the look, the desktop
  turning from light to dark; the wallpaper, changing behind the
  windows; what opens what, a file opening in the program chosen for
  it; and the gestures, fingers on a touchpad and what each does (three
  fingers sideways change the workspace, four spread show the desktop,
  four pinched open the launcher, four down show the program's
  windows), shown only where a device that takes gestures is found.
  The gestures step is shown, not tried: what a gesture does to the
  desktop under the card is not the card's to teach by.
- **Drawn, not recorded.** Each moving picture is a small desktop the
  compositor draws from the theme in use, with the user's accent, at the
  screen's scale, in the user's language where it has words. Nothing is
  recorded and shipped, which would go stale with every change to the
  look and be no one's language.
- **Once, then still.** A picture plays once when its step opens, in
  under five seconds, and rests on its last frame, with a button, Play
  again, which the keyboard reaches as any other (WCAG 2.2.2). With
  `reduce_motion` it does not move: the first frame and the last are
  shown side by side.
- **The button opens Settings at that step's page**, and the card steps
  aside as it does for a binding that opens something (ADR 126's
  addendum): it keeps its step, goes behind with neither keyboard nor
  pointer, and comes back with a press on it or `show_welcome`.
- **The compositor no longer writes `config.yaml` for the card.** What
  ADR 126 let it write, and only on a person's word, it writes no more:
  the card offers nothing to write. Settings writes the file (ADR 81).

## Consequences

- The compositor writes none of the user's files; `edit`, and the
  refusal said on the card, go out of it with the choices.
- The card no longer needs choosers of its own. Finding 17 of the
  [review of the mocks](../reviews/2026-12-01-the-mocks-and-the-components-proposal.md),
  by which Settings' choosers were to be made once with the card's, is
  answered by there being one set, Settings'.
- `welcome-scheme` and the other words of the choices go from
  `compositor.ftl`; each picture's words, and Play again, come in, and
  are translated (ADR 79).
- The steps are five where a touchpad is, four where none is.
- What the card teaches changes with the look: a theme of the user's
  draws its pictures too.

## Risks

- A small desktop drawn moving is more to draw than a picture to show,
  for a minute at a first login: it is drawn only while its step is
  open and moving, and nothing is drawn once it rests.
- A person who wanted to choose dark at once has a step more, through
  Settings. The card says where, and Settings opens at the page.

## How it is shown, once built

- Each step opens with its picture moving, rests within five seconds,
  and Play again plays it again; under `reduce_motion` it shows the two
  frames side by side and nothing moves.
- The button on the look's step opens Settings at its page; the card is
  behind it, at the same step, and a press on it brings it back.
- With no touchpad the gestures step is not among the steps; with one,
  it is.
- Nothing the card does changes `config.yaml`.

## Alternatives

- **The choices kept for good.** A card that grows with every way to
  change the look, and a second place beside Settings to choose it in.
- **A recorded clip.** Stale with each change to the look, larger
  packages, and in one language.
- **The real desktop turned to the other scheme and back as a
  demonstration.** It changes what the person is looking at without
  their asking.
- **A loop with a Pause button.** Moving for as long as the step is
  open, where once says it.
- **The gestures tried on the card, each ticked off as done.** Each
  would move the desktop under the card while it is being read.
