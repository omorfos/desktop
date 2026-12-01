# 128. A program's controls stand in the titlebar the compositor draws

- Status: accepted
- Date: 2026-12-01
- Amends: [ADR 97](0097-a-windows-frame-bulkier-glass-buttons-at-the-left.md),
  its last paragraph of the decision;
  [ADR 98](0098-which-programs-stand-alone.md), its consequence that the
  programs of stage 7 draw their own titlebars;
  [ADR 34](0034-what-applications-are-written-with.md), that an
  application has the same titlebar as every other window, which it
  keeps for the titlebar's ground, glass and buttons and not for its
  middle; and [ADR 73](0073-what-a-version-promises.md), which now says
  that a protocol of omorfos's own made while nothing is agreed is not
  promised
- Takes up: finding 1 of the
  [review of the mocks](../reviews/2026-12-01-the-mocks-and-the-components-proposal.md)

## Context

The maintainer's mocks of Files, Settings and Tasks put each program's
own controls in its titlebar: back and forward, a field to search in, a
menu of views, and what the program is showing where nothing else says
it. The maintainer wants that, and more there later.

omorfos had decided this twice, and each way. ADR 34 has an
application with the same titlebar as every other window, drawn by the
compositor. ADR 97 and ADR 98 have omorfos's own programs drawing their
own titlebars with their controls in them, and the plain titlebar 48
tall so that a control of 32 has room in it. A program that draws its
own titlebar is given no frame: it cannot be a tab (ADR 7), its buttons,
glass and colours of focus are made again in the toolkit and only told
the side `appearance.buttons` names, and the button that closes it is
dead when it hangs.

Nothing agreed lets a program and a compositor share a titlebar.
`xdg-decoration` has two answers, the program or the compositor. It has
been proposed to wayland-protocols three times, as of what could be read
on 1 December 2026: issue 167; a draft, merge request 274, of a mode of
`xdg-decoration` in which the compositor draws over the program; and
issue 219 with merge request 354, a titlebar with a notch the program
draws into. None is merged, and 274 is said to have stalled. What
xdg-specs had in 2022, issue 95, is the other way about: the program
describing its controls for the compositor to draw.

## Decision

**omorfos's programs, and any built on its crates, put their controls in
the titlebar the compositor draws, by a protocol of omorfos's own,
`omorfos-titlebar-v1`, until one is agreed.**

- **What each draws.** The compositor draws the titlebar's ground, its
  glass and its colours with focus and without, and its buttons, on the
  side `appearance.buttons` names. The program's surface reaches up under
  that strip and draws its controls into it, leaving the strip clear
  where it has none, so that the ground shows through it. It is told, in
  the configure it acknowledges, the strip's height and the room to
  leave at each end for the buttons, and the frame does not show the new
  layout until the program has drawn it.
- **What a press beside the controls is.** Where the program takes no
  input, a press in the strip is the titlebar's, as on every window: a
  drag moves the window, a double click maximises it, the right button
  opens the window's menu, the middle drags it to a frame. The program
  leaves at least 48 of the strip free to take hold of, one strip's
  height, and is held to it.
- **What stands there.** The compositor draws no title in the strip. The
  program may show what is being looked at, a folder, a page, a
  document, where nothing else of it already says so; never its own
  name, which the dock and the switcher say. The window's title is still
  given as every window's is, for the switcher, the overview, the dock
  and the screen reader.
- **Where there is no strip.** In a frame with other tabs, at full
  screen and shaded, the program is told there is none, and puts its
  controls in a row of its own under the titlebar. It does the same
  under a desktop that draws titlebars and does not speak the protocol,
  as KDE and sway, so that it fits there and follows that desktop's
  settings; and where no one draws one, as under GNOME, it draws its own
  with its controls in it. The row under is built first.
- **Who is offered it.** Any program may ask for it, as what it changes
  is that program's own window; omorfos's toolkit, `omorfos-ui` with
  `omorfos-shell`, is what speaks it. It is not promised, as ADR 73 now
  says of such a protocol: it may change until it is given up.
- **It is given up as soon as something is agreed.** Its shape follows
  the closest of the proposals, so that moving to what is agreed is a
  change of the toolkit and the compositor and of no program's code.
  [STANDARDS.md](../STANDARDS.md) keeps it under "Controls in a titlebar"
  with the proposals to read, its line in `protocols.rs` says so, and so
  does its own description.

The plain titlebar stays 48 tall: a control of 32 with its ring has room
in it.

### Its accessibility

- Whoever draws a control says it. The program's controls are in its own
  tree for a screen reader and its own order of Tab, the same wherever
  they stand: in the strip, in the row under, or in a titlebar of its
  own.
- The compositor's buttons are reached by the keys and the window's menu
  as on every window (ADR 116).
- Nothing needs a drag: what the strip's free room does, the keys and
  the window's menu do.
- At twice the text, what does not fit in the strip goes into the row
  under, never cut, as finding 13 of the review asks.
- What is written on the strip is held to the floors of contrast over
  glass by the theme's tests, as every part is.

## Consequences

- The first protocol of omorfos's own, and the first description of a
  protocol in the tree. `wayland-scanner`, already in the tree through
  Smithay, becomes a direct dependency; code made from a description of a
  test protocol was built under `forbid(unsafe_code)` on 1 December 2026
  and passed. It is added to the list in `protocols.rs`, with how a
  program's state in it is made again under a new compositor (ADR 60).
- The frame learns of a strip a window reaches under; the surface's top
  corners are cut as its bottom ones are.
- `omorfos-shell` becomes able to make an ordinary window, where it has
  only surfaces of the shell and popovers today.
- The drawing of the titlebar's buttons moves into `omorfos-ui`, for a
  program drawing a titlebar of its own outside omorfos.
- New parts of the theme, promised as every part is.
- The window's menu is asked for by programs that draw their own
  titlebars, `show_window_menu`, and the compositor answers nothing
  today; it is to answer, which is wanted now and does not wait for this.

## Risks

- What is agreed takes another shape, or nothing is ever agreed, and
  programs come to lean on ours. It is not promised, and only omorfos's
  toolkit speaks it.
- A slow program would show its old layout under buttons that moved; the
  frame waits for the program's acknowledgement.
- Two processes draw one strip, and three layouts, the strip, the row
  under and a titlebar of its own, are to be kept alike, which the
  toolkit's tests are to hold.

## How it is shown, once built

- A client that asks is told a strip of 48 and the room for the buttons,
  and a press in the strip beside its controls moves the window.
- The buttons are drawn over whatever the client draws under them, and
  the strip is dimmer without focus.
- `appearance.buttons` changed moves the buttons and the room told in
  one frame.
- Made a tab, the client is told there is no strip.
- A client that has stopped reading can still be closed.
- A client that never asks is framed as before.
- Under a new compositor, the window comes back as it was.
- In the toolkit: at twice the text, the row under with nothing cut; and
  the same tree for the screen reader in each place.

## Alternatives

- **The row under the titlebar alone, until something is agreed.** No
  protocol of our own, but two bars, not what is wanted; and nothing is
  agreed to wait for.
- **Each program its own titlebar** (ADR 97 as it was). No frame: no
  tabs, a dead button when the program hangs, and buttons, glass and the
  colours of focus made twice.
- **The program describing its controls for the compositor to draw**
  (xdg-specs, issue 95). A toolkit, a field to type in with an input
  method, and focus within the compositor; never built anywhere.
- **The program's own titlebar on every desktop.** One layout fewer, but
  foreign on KDE and in the way on sway, where titlebars are mostly
  turned off.
- **The program's name in the strip,** as the mocks have it. It says what
  the dock and the switcher already say, in room the controls need.
