# 12. The pointer's picture

- Status: accepted
- Date: 2026-10-09

## Context

On its own screen the compositor draws the pointer (ADR 10), and at first
it was always one arrow painted in code. Applications could not change it,
so there was no I-beam over text or hand over a link, and nothing showed
that a border could be dragged.

Three parties have a say in what the pointer looks like: the application
under it, the compositor where the pointer is over something of its own,
and the user, who has cursor themes installed and may prefer one.

## Decision

**The compositor decides who has the say, from where the pointer is.**
Over an application's surface it is whatever that application last asked
for. Everywhere else, and during a drag wherever the pointer goes, it is
the compositor's: a resize arrow over a border, a closed hand while a
frame or tab is held, and the ordinary pointer over the desktop, the
titlebar, the menu and the notice. This is one function,
`Compositor::cursor_wanted`, and is tested through pixels.

**Applications are heard both ways they can speak.** They may attach a
picture of their own (`wl_pointer.set_cursor`), which is drawn with its
hotspot at the position, told the scale and sent frame callbacks like any
surface. Or they may name a shape (cursor-shape), which the compositor
draws from its theme; this is what lets an application's pointer match the
rest of the desktop. Either can hide the pointer.

**Named shapes come from Xcursor themes, read by our own lookup.** The
`xcursor` crate parses the files. Finding them is done here instead of by
that crate's theme loader, which reads the environment itself; ours is
given its directories, so it can be tested against a theme made up for the
test. It follows a theme's `Inherits` and ends at `default`, within a
limit so that themes naming each other cannot loop.

**Theme files are untrusted.** They are whatever the user installed. Files
are size-capped, one that does not parse is not used, and a theme's name,
ours or inherited, must be a plain directory name so that it cannot lead
out of the theme directories.

**There is always a pointer.** A shape the theme lacks is shown as the
ordinary pointer; with no theme at all, the painted arrow remains. So a
missing or broken theme costs prettiness, never the pointer.

**The picture is chosen for the scale, not stretched.** A theme holds each
shape at several sizes; the one nearest the configured size times the
scale is used and drawn pixel for pixel.

**The nested backend draws the pointer too,** and hides the host's over
its window, so that what applications ask for is visible there as well and
both backends behave alike.

**Programs the compositor starts are given `XCURSOR_THEME` and
`XCURSOR_SIZE`,** so that those which draw their own pointer use the same
one.

## Consequences

- `theme.yaml` gains `cursor: { theme, size }`.
- `xcursor` is named as a direct dependency. It was already in the tree
  through Smithay's winit backend.
- Animated cursors show their first frame only.
- The pointer is still drawn into the frame, not on a hardware cursor
  plane, so moving it redraws a little of the screen.
- An application's picture that is larger than the scale warrants is drawn
  as large as it says, up to 256 logical pixels across and down (addendum
  below).
- Tablets are not supported. The cursor-shape protocol covers them, so the
  trait it needs is implemented, empty.

## Addendum, 2 December 2026: a program's picture of the pointer is under questions, and at most 256 pixels square

A security re-audit of the boxes that ask (#180, ADR 111) found that a
program's own picture of the pointer was drawn over everything at any
size it gave, as the consequence above says: a picture as large as the
screen hid a question that came up under it until the press that
answered it, the program having drawn a button of its own where the
question's button that gives was. And a surface was taken to have been
shown, for `wp_presentation`, if it was in the frame at all, though
nothing of it could be seen.

**A program's picture of the pointer, and the picture of what it drags,
are drawn under the overlay layer, where questions and prompts for a
secret are, and over everything else; and the pointer's is cut to 256 by
256 logical pixels from its corner, what is larger not drawn.** Decided
by the maintainer. The cut alone was found not to be enough by the audit
after it: a picture's corner is wherever the program puts its hot spot,
so 256 pixels laid over a question's words and its Cancel, its button
that gives left in view, made it a question about something else, and
what is dragged was not cut at all. Under the overlays, nothing a program
draws of the pointer is over a question. Pointers are 24 to 48 pixels
across at most scales, and a large one 128, so the cut takes nothing a
pointer needs, and keeps one from covering a screen of panels and
windows. The compositor's own pointer stays over everything; and so does a
program's picture while the pointer is over a surface of that program's on
the overlay layer, whatever role put it there: a prompt for a secret, or a
panel over everything, has its own pointer over itself. An ordinary
program has no surface there, so its picture is under questions wherever
it is; and a program of the shell's, over a panel of its own, is under
another's question too. What is dragged goes by role: its picture is over
everything only from a program with the role to be over everything. **And a
surface is said to have been shown only where some of it could be seen**,
its visible area in the frame not nothing: one wholly under something
opaque keeps what it asked to be told for the next frame it is seen in.
The portal counts its question seen by that (ADR 111).
