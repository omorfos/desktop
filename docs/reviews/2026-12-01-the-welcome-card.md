# Accessibility: the welcome card, against the other two cards

A review of 1 December 2026, of the welcome card as of commit `0e864b40`
on the branch of [pull request 278](https://github.com/omorfos/desktop/pull/278),
for accessibility first and then for where it does not follow the rules
"About" and the card of the keys follow. Each finding is written so that
it can be taken up on its own: where it is, how it was shown, what to
change, and the test to write first.

Nothing was changed by the review. The maintainer, reading it, chose to
make the welcome card a card of the compositor's again, drawn and driven
by what draws and drives the other two, rather than to put each finding
right in a program of its own; each finding below says whether that
change is what puts it right, or whether it is a change of its own.

## What was asked, and of whom

One reviewer, for the experience dimension
([`.agents/agents/review-experience.md`](../../.agents/agents/review-experience.md)),
read `crates/omorfos-welcome`, its messages in English and in Polish,
and the theme parts it draws with, against "About", the card of the keys
and the launcher, for WCAG 2.2 at AA as [DESIGN.md](../DESIGN.md) and
the [review of 26 November](2026-11-26-accessibility-design-wcag.md)
read it: keyboard reach and order, focus seen and not hidden, the size
of what is pressed, the contrast of every state, text at twice its size,
`reduce_motion` and `reduce_transparency`, consistent help and naming
across the cards.

Already known, and not found again: its foot saying that a click beside
it puts it away, which it does not (ADR 113); its keys not drawn as
`kbd`; it not being glass
([finding 8 of 19 November](2026-11-19-after-the-redesign-of-windows.md#8-the-welcome-card-the-bars-popovers-and-a-components-tooltips-are-see-through-with-nothing-blurred-behind-them-and-reduce_transparency-does-not-make-them-solid));
its bead badly placed in its corner; what its steps list not drawn as
the cards' rows; its buttons not behaving as elsewhere.

Two findings were shown by a scratch program measuring the theme; the
rest are from reading the code, and five of those were checked against
it before they were written here (1, 2, 6, 9, and the order of `:hover`
and `:default`).

## In short

None high, five medium, five low. Seven of them come of the card being a
program of its own, with its own copy of how a card is drawn and driven,
and go with it becoming a card of the compositor's: 1, 2, 3, 4, 6, 7 and
8. Three are to be put right whichever it is: 5, 9 and 10.

## Findings

### 1. Hovering lights only Back

Medium. Shown by measuring: the parts the card borrows, `launcher > list
> item` for a picture, `launcher > list > item > description` for Skip,
and `dialog.question > button:default` for Next, look the same under the
pointer as not; only Back, a question's plain button, changes. In
`default.css`, `:default` comes after `:hover` at the same specificity,
so a question's default button has no hover in any box that asks either.

To change: by the card being drawn in the cards' own parts, which have
a look under the pointer for each thing that is pressed; and the
default button's `:hover` given after its `:default`.

Test first: the pointer on a picture, on Skip and on Next, each drawn
otherwise than with the pointer off the card.

### 2. A button stays lit after the pointer leaves the card

Medium. Shown by reading `crates/omorfos-welcome/src/client.rs`: the
card is told where the pointer is only while it is on the card's surface,
and `wl_pointer::Leave` is not handled, so what was under the pointer as
it left stays lit.

To change: by the card being the compositor's, which knows where the
pointer is wherever it is.

Test first: the pointer on Back, then beside the card; Back drawn as
with the pointer nowhere near it.

### 3. The card has the launcher's corners, not a card's

Medium. Shown by measuring: the card is drawn as `launcher`, of radius
41 and padding 13, where "About" is of radius 12 and padding 21; the
bead, placed for a corner of 12, stands 3 from the card's edge, and its
ring, 12 round its middle, is drawn past the edge on what is behind. A
theme that changes `launcher` changes the welcome card.

To change: by the card being drawn as a card, in `dialog.about`'s parts
or parts of its own that follow them.

Test first: the bead with the keyboard on it; nothing drawn outside the
card's rounded outline.

### 4. A picture's square corners cover its round ring

Medium. Shown by reading: a picture's box is of radius 28, its ring 2
out from it, and the picture is drawn square 4 inside it, over the box
and its ring, whose corners it covers (WCAG 2.4.11).

To change: the picture's box of a radius its picture fits, in a part of
the card's own, with its ring drawn over the picture.

Test first: the keyboard on the first scheme; the ring's colour on its
diagonal at the top left corner.

### 5. At twice the size, the note under the applications and why a choice was refused are cut

Medium. Shown by measuring at 22pt: the note is 1117 wide in a row of
666, and a refusal 1223 in 694; each is drawn on one line and cut, the
refusal losing the reason that says what to put right (WCAG 1.4.4,
3.3.1).

To change: each wrapped as the greeting is, with the room for its
lines.

Test first: at 22pt, a long refusal leaves ink on a second line.

### 6. Tab reaches the bead last, and Up and Down do not go between rows of wallpapers

Low. Shown by reading `card.rs`: the bead is last of what Tab walks,
where on "About" it is first, as it stands at the top left; and with two
rows of wallpapers, Down from the first goes to Next and Up from the
second does nothing (WCAG 2.4.3).

To change: by the card being walked as the cards are, the bead first;
and Up and Down going a row at a time among the pictures, to Next only
from the last.

Test first: five wallpapers; Up from Next to the last, Up again to the
first row, Down to the second, Down to Next.

### 7. The ring follows the pointer

Low. Shown by reading: the welcome card rings Next as each step opens
and rings what is clicked; "About" rings nothing until Tab, and a press
takes its ring away.

To change: by the card having the keyboard as the cards do, the ring
shown only once a key has moved it. Enter still goes on to the next
step as it opens.

Test first: a click on a picture; no ring. Tab; a ring.

### 8. The pointer never becomes a hand over its buttons

Low. Shown by reading: the welcome program asks for no cursor, where
"About" shows a hand over each button.

To change: by the card being the compositor's, which sets the cursor
over the cards.

Test first: the pointer over Next; the hand.

### 9. The same keys are said otherwise than on the card of the keys, and nothing says which key shows them all

Low. Shown by reading the messages: "Open a terminal" against "Start a
terminal", "Start anything by its name" against "Open the launcher",
"Switch between windows" against "Go back to the program before, or hold
Super to choose one"; and the key of the card of the keys is not among
those the welcome card lists (WCAG 3.2.4, 3.2.6).

To change: one wording for each, the card of the keys', in both
languages; and that key listed with "See every key".

Test first: the keys the welcome card lists include `Super+Shift+/`, and
each is said as the card of the keys says it.

### 10. The wallpapers have no names

Low. Shown by reading: the schemes are named under their pictures, the
wallpapers are not, and are told apart only by a small dark picture
(WCAG 1.1.1).

To change: a name for each in English and in Polish, drawn under its
picture.

Test first: every wallpaper named in both languages, and ink under each
picture.

## Looked at and sound

Pressing as the button is let go (ADR 113); Enter, space and Escape;
the size of what is pressed, every target at least 24 by 24; the dots
saying the step by shape as well as colour; the heading clear of the
bead on either side; its foot and Skip fitting in English and in
Polish, and its rows and buttons growing with their text, each tested;
every message in Polish; the colours of dim text and the buttons, the
same as "About"'s; no animation of its own for `reduce_motion` to stop.

## Not looked at

How the compositor brings the card in and takes it away; contrast over
a wallpaper with nothing blurred, already known; the launcher, but for
the parts the card borrows; and, seen in passing and left for the
review of all three cards once the welcome card is one of them: the
card's backdrop on one screen only, and the program taking Ctrl+Return
as Return where "About" takes keys with nothing held.
