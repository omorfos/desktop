# Accessibility: the three cards, once the welcome card is the compositor's

A review of 1 December 2026, of "About", the card of the keys and the
welcome card as of commit `72166278` on the branch of
[pull request 278](https://github.com/omorfos/desktop/pull/278), after
the welcome card became a card of the compositor's
([ADR 126](../adr/0126-the-welcome-card-is-the-compositors.md)). Each
finding is written so that it can be taken up on its own: where it is,
how it was shown, what to change, and the test to write first.

Nothing was changed by the review.

## What was asked, and of whom

One reviewer, for the experience dimension
([`.agents/agents/review-experience.md`](../../.agents/agents/review-experience.md)),
read the cards' code in `crates/omorfos/src/card/`,
`crates/omorfos/src/welcome.rs`, the routing of keys and the pointer to
them in `crates/omorfos/src/input.rs`, what they draw with in
`omorfos-ui`, their parts of the theme and their messages in English and
Polish, for WCAG 2.2 at AA: keyboard reach and order, focus seen, the
contrast of every state, text at twice its size and small screens,
`reduce_motion` and `reduce_transparency`, the hand over what is
pressed, tooltips for what is cut, what is said by colour alone,
translation; and whether the three behave alike where one would expect
them to, as the aim of the work is that they share what they are made of.

Already known, and not found again: the ten findings of the
[review of the welcome card](2026-12-01-the-welcome-card.md), which the
reviewer checked are all put right; the modes as buttons out of the
launcher; a question's button as tall as its words everywhere; findings
8 and 9 of the
[review of 19 November](2026-11-19-after-the-redesign-of-windows.md).

Two findings were shown by a scratch program measuring the built-in
theme with this machine's fonts at its size and at 22pt; the rest are
from reading the code, and 1, 2, 3, 5, 6 and 7 were checked against it
before they were written here.

## In short

None high. Four medium: on the card of the keys and the welcome card a
row cut short cannot be read whole (1); at twice the size the line that
says how a card is put away is cut, and so is Polish "Pomiń" (2); at
twice the size the welcome card's rows of applications are shorter than
their text (3); and the welcome card keeps the keyboard while the keys it
teaches open what is to be typed into (4). Five low.

## Findings

### 1. A row cut short on the card of the keys or the welcome card cannot be read whole, as on "About" it can

Rank: medium. Shown: by reading, with widths measured.

`keys_list` (`crates/omorfos/src/card/paint.rs`) makes each row with
`Row::item` and an empty `whole`, and throws away what `listed` says was
cut; the card of the keys leaves `cuts` empty. The welcome card's step of
the keys and the names under its pictures are drawn with an ellipsis. At
22pt "Switch between programs" is 887 wide in English and 1004 in
Polish, where a row of the card of the keys has 598 less its keys; "Wraz
z porą dnia" is 247 under a picture of 226. On "About" a row cut short
shows itself whole under the pointer and is a stop of Tab (WCAG 1.4.4).

To change: `keys_list` fills `whole` and gives back its cuts as
`about_list` does, so that the card of the keys has the tooltip, the
ring and the stop of Tab "About" has; the welcome card's step of the keys
drawn by the same.

Test first: the card of the keys at 22pt, the pointer on the row of
switching programs: ink of a tooltip under it; Tab, Tab rings the row.

### 2. At twice the size the line that says how a card is put away is cut, and Polish "Pomiń" too

Rank: medium. Shown: by measuring.

`omorfos_ui::legend` draws its line on one line, cut where it has no
more room. At 22pt the welcome card's has 348, up to Skip, and needs 467
and a key in English, 568 in Polish; "About"'s has 598, too little in
Polish (568 and a key, or 672 as words). Skip is 80 wide, Back and Next
120, whatever their words: "Pomiń" is 90 at 22pt.

To change: `legend` wraps its line, `legend::tall` given the words and
the room, so that the foot grows; Skip, Back and Next sized by
`omorfos_ui::button_size`.

Test first: in Polish at 22pt the welcome card's foot has the line's ink
on a second line, and Skip is as wide as its word needs.

### 3. At twice the size the welcome card's rows of applications are shorter than their text

Rank: medium. Shown: by working out the layout.

`paint_openers` (`crates/omorfos/src/card/welcome.rs`) makes the rows
shorter to give the note under them its lines, which is how the note was
kept whole: at 22pt six rows of 45 and a note of two lines of 36 leave
rows of 31 for text 36 tall, each over the next one's hairline.

To change: rows no shorter than `layout.pitch`, the step made taller in
`Layout::new` where the note needs it.

Test first: at 22pt the rows of applications are each as tall as a line
of `dialog.about > detail`.

### 4. The welcome card keeps the keyboard while the keys it teaches open what is to be typed into

Rank: medium. Shown: by reading.

While a card is shown, a key it does not take goes to the bindings and
no further (`card_has_keyboard` in `crates/omorfos/src/input.rs`). The
welcome card lists the keys that start a terminal and open the launcher:
each opens, and nothing typed reaches it until the card is put away.
"About" does the same, but does not invite the keys to be tried.

To change, a decision: the welcome card put away, or set aside, when a
binding opens a program or the launcher; or it takes only its own keys
once something else has the keyboard. Either changes what ADR 126 says.

Test first: with the welcome card shown, the launcher's key and then
`a`: the launcher has the `a`.

### 5. With the card of the keys over the welcome card, the welcome card under it still answers

Rank: low. Shown: by reading.

The welcome card's "See every key" opens the card of the keys over it.
`cards_take` gives a key "About" does not take to the welcome card,
`point_welcome` follows the pointer whether or not "About" is shown, and
the hand is asked of the welcome card before "About": so Left and Right
move the hidden ring, and the pointer lights and is a hand over what of
the welcome card is under the card of the keys.

To change: the card on top has the keyboard and the pointer, in one
place.

Test first: the welcome card shown, the card of the keys over it, Left,
then Escape: the welcome card's ring has not moved; over the card of the
keys, above the welcome card's Next, the pointer is the arrow.

### 6. On the pictures, the one in use and the one the keyboard is on look nearly alike

Rank: low. Shown: by reading.

`dialog.welcome > thumbnail:checked` has a border of the accent;
`:focus` a ring of the accent two further out (`default.css`). On the
step of the schemes or the wallpapers, with the keyboard on another, two
outlines of the accent are hard to tell apart (WCAG 2.4.7).

To change: the one in use shown otherwise, as by the accent's tint and
its name heavier, or a tick; the ring the keyboard's alone.

Test first: one in use, not focused, and one focused, not in use, differ
by more than where the ring is.

### 7. Shift and Tab, as a step opens, goes to Back, not to the last stop as on "About"

Rank: low. Shown: by reading.

The welcome card walks its own order (`Card::key`), not the cards'
`Walk`: from Next, unringed, Shift and Tab rings Back, or Skip on the
first step, where "About" goes from nothing to its last stop.

To change: the welcome card's ring held in `Walk`, Next where Enter goes
while nothing is ringed.

Test first: on the second step, Shift and Tab rings Next.

### 8. Why a choice was refused is said in English in a Polish sentence, and the mark is always dark

Rank: low. Shown: by reading.

`omorfos_config::edit` says why it refused in English (`Refused`), which
`welcome-refused` puts after its colon. The welcome card's mark is drawn
dark in either scheme, where "About"'s follows the scheme.

To change: `Refused` a message with its values, said through the
compositor's words; the mark drawn in the card's scheme.

Test first: a refusal said in Polish has no English after the colon.

### 9. On a screen narrower or shorter than the welcome card, part of it is off the screen

Rank: low. Shown: by working out the layout.

The welcome card is 740 wide and as tall as its step, and is placed by
`repaint_welcome` (`crates/omorfos/src/card/greeting.rs`) at the left or
top of a screen smaller than that, the rest off it: on a screen 640
wide, Next. "About" shrinks to its screen and scrolls.

To change: the card no wider than its screen less its margins, its rows
and foot laid out in what is left, and its step scrolling where it is
taller.

Test first: on a screen 640 wide, Next is drawn inside it.

## Seen in passing

- Two comments still say the welcome card is drawn in the launcher's
  parts (`default.css`, `card/welcome.rs`); put right with this review.
- `no-descriptors` has no Polish, and its English seems to stop short.
- The welcome card comes and goes without the fade "About" has.

## Looked at and sound

- The ten findings of the review of the welcome card, each put right.
- Escape, a press beside, and the bead put each card away alike; a press
  acts as it is let go on all three (ADR 113); the release of a press
  beside the welcome card reaches no window.
- Only Shift with Tab is taken with a modifier held.
- The bar of a list is about 3.5:1 in the light scheme and 5.2:1 in the
  dark; dim words, the dots and the bead are "About"'s parts.
- `reduce_transparency` reaches the welcome card's glass as "About"'s.
- Polish has every message the cards say.

## Not looked at

- Contrast over a bright wallpaper with nothing blurred (known).
- Whether a refusal longer than two lines at 22pt loses its reason.
- Accents of one's own; real hardware.
