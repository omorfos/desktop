# 92. One button and one box that asks

- Status: accepted
- Date: 2026-11-15
- Amended by: [ADR 119](0119-what-the-box-that-asks-for-a-secret-says.md), which takes up the layout of
  the password box left apart here

## Context

Stage 9 begins with what the components each made their own of being made
once, before any of it is offered to others (asked on 15 November 2026).
A review of the buttons and the boxes that ask found seven that drew the
theme's `question-button` each its own way: the leave question and the
welcome card copied the keyboard's ring by hand, the password box and the
portal's question set their words to the left within insets of their
own and lit nothing under the pointer, and the buttons were sized five
ways, fixed at 120 by 32 or 36, or their words with 16 or 20 either side.
The boxes that ask were laid out by constants of their own, 20 round,
their question 24 or 26 tall, ignoring the theme's padding.

## Decision

**`omorfos_ui` draws a question's button (`button`, `button_look`,
`button_size`) and lays out and draws a box that asks
(`question::lay_out`, `paint_question`, `button_at`), and the components
take them up.**

- **A button is as the theme sizes it:** as wide as its words and the
  `padding` of `question-button` either side, held to its `min-width` and
  `max-width`, as tall as its `height`, which the built-in theme sets to
  `0 20px` and `36px`; its words in the middle; whatever has the keyboard
  in `:focus`, which the theme rings, rather than a ring copied onto it.
- **A box is laid out from the theme's `padding` of `question`** (20 in
  the built-in theme): what is asked, the lines under it, a band of the
  asker's own height for a field or the like, and the buttons at the
  bottom right, the one that goes on last, each as large as its words
  make it. Its buttons are a fixed number, so that each has its place
  without indexing.
- Taken up by: the leave question (box and buttons), the portal's
  question (box and buttons, its surface sized and its clicks found from
  the layout), the welcome card's Back and Next, the lock screen's power
  buttons and the password box's buttons.

## What is left apart, and why

- **The password box's layout** (`omorfos-ask`): its size, its buttons'
  places and its field's are public, the compositor sizing its surface
  and clicking in its tests by them, and it is the sealed prompt no
  program may imitate (ADR 48); it is to take up the box, its field in the
  band, as a change of its own. Its buttons are the shared button already.
  (Amended by ADR 119: taken up, every row as tall as its text, the note
  going first on a short screen.)
- **The welcome card's** Back and Next stay 120 wide, so that the dots
  between them do not move as Next becomes Finish.
- **The lock screen's** buttons stand in a row along the bottom of the
  screen, in no box, faded in with it.
- **"About"'s Copy** is `about-button`, and draws a tick as it copies.
- **The panel's** workspaces, windows and clock are a bar's, not a
  question's.
- **The portal's question** has no hover, as it is not drawn again as the
  pointer moves, and its words are English in the code, not translated.

## Consequences

- The lock screen's buttons are 36 tall and 20 either side of their words,
  from 32 and 16; the password box's and the portal's buttons have their
  words in the middle; the portal's box is laid out as the leave
  question's is.
- A theme sizes every question's button, and the room in every box that
  asks, in one place each.

## Addendum, 12 December 2026: what a box asks is wrapped whole

What is asked was laid on one row, and the lines under it each wrapped
by the program that asked, to two or three rows, the rest cut short with
an ellipsis (#180, finding 10 of the review of 26 November 2026). In the
portal's question what is asked names the application, by its
identifier where it is in a sandbox: one word with no space in it, as
long as a name on D-Bus may be, 255 characters. Cut short, a long one
showed only as much of itself as fitted, which may be a name the user
trusts, followed by an ellipsis, and that is what the user said yes to.

**`question::lay_out` wraps what is asked, and each line under it, whole,
at the spaces between words, and across the characters of a word wider
than the box, and the box is as tall as they make it; the layout holds
the rows, and the box is painted from them, so that what is drawn, where
a click lands and how large the surface is all come from the one
layout.** It wraps as the box that asks for a password does (ADR 119),
by the same function, moved to `omorfos_ui` for both.

- **A line that changes while the box is up keeps to one row**, cut
  short where it is wider than the box: the count of seconds before
  leaving, or before the screens go back. Wrapped, it could take a row
  more at one count than at the next, and the box would change its
  height, and its buttons their places, under a pointer about to press.
- **Nothing holds the box to the screen's height.** What goes in it is
  bounded: an identifier is at most 255 characters of letters, digits
  and `._-`, or the application is called "A program"; the rest is the
  box's own words, and in the screens' question the names of screens.
  The longest identifier takes about ten rows in the built-in theme, so
  that on a screen 384 units tall, with a panel, it is already taller
  than the room the compositor makes, which is held to the screen. The
  portal shows the box as large as it is laid out whatever room is made:
  it runs off the foot of the screen, its buttons with it, and is never
  squashed into the room, where its buttons would be drawn elsewhere
  than a press is taken on them, as the security review of this change
  found. The same holds across: on a screen narrower than the box, 440
  units, as 1366 pixels at a scale of four, the box stands at the left
  and runs off the right edge, the button that gives first, the buttons
  being laid from the right. A screen draws only what is on its own
  layers, so what runs off one is not drawn on another beside or below
  it. The keyboard starts on what
  refuses, so that Enter and Escape refuse there; saying yes takes the
  keyboard, a move and Enter after the half second, as no button that
  gives is on the screen to press. At the largest text a theme may set,
  72pt, the box is some thousands of units tall, a picture of tens of
  megabytes, still under the most a canvas may be. Fitting the box to
  the height the compositor gives it, and scrolling it, as the box that
  asks for a password does, is left until a box is found to need it.
