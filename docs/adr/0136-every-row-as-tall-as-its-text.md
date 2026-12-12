# 136. Every row as tall as its text

- Status: accepted
- Date: 2026-12-12
- Takes up: [ADR 123](0123-the-launcher-and-the-cards-drawn-anew.md)'s
  "a row, a field and a button are as tall as their text needs, and no
  less than the theme says", for the parts it left out; and
  [ADR 92](0092-one-button-and-one-box-that-asks.md)'s "a button is ...
  as tall as its `height`"

## Context

The review of accessibility of 26 November 2026 found that larger text is
cut (#180, finding 10; #400). ADR 123 made the launcher's rows, its
field and the welcome card's buttons as tall as their text needs, and
no less than the theme says (`Theme::tall`), and since then "About"'s
rows, a box that asks for a password, the lock screen's lines, a
question's lines, a tooltip and the notices grow with their text too.
What is left is every part whose `height` the theme sets and the code
takes as it is, the text drawn in it and clipped where it is taller.
ADR 123 is itself still proposed, though built; this takes up its rule
as it stands.

Traced on 12 December 2026, in the built-in theme, a line of text being
five thirds of its points tall:

| Part | `height` | Padding and border, top and bottom | Text cut from | Where the height is taken |
|---|---|---|---|---|
| `menu > item` | 32 | 0 | 20pt | `crates/omorfos/src/compositor.rs:2063`, into `omorfos_core::Menu` |
| `panel` | 28 | 0 | 18pt | `Bar::thickness`, `crates/omorfos-panel/src/bar.rs:114`, which is also how much of the screen it keeps from windows (`panel.rs:964`) |
| `dialog.question > button`, `lock > dialog > button`, `notification > button` | 36 | 0 | 23pt | of the part in no state, each its own way: a question's by `omorfos_ui::button_size` (`crates/omorfos-ui/src/button.rs:21`), a notification's by `button_look` (`crates/omorfos-notifications/src/note.rs:810, 834`), the lock screen's from its style (`crates/omorfos-lock/src/screen.rs:1716, 1767`) |
| `window > titlebar` | 48 | 0 | 30pt | `crates/omorfos/src/bridge.rs:57`, into the layout of every window's frame |
| `popover > calendar > day` | 32, or `min-width` | 2 | 19pt | the panel's calendar |

The built-in text is 11pt, 18 units: none of these is cut by it, and
none would be any taller by this. `font-size` may be 6pt to 72pt;
ACCESSIBILITY.md offers it as a way to see better, and at twice the
built-in size, 22pt, a menu's row, the bar and a day of the calendar are
cut, and a button a point beyond.

## Decision

**A part's `height` is the least it is, everywhere: each part that has
one is as tall as its text, with its padding and its border, where that
is taller, in whichever of its states it is tallest in (`Theme::tallest`),
as ADR 123 has it for the launcher.** So larger text makes a row, a bar
or a button taller rather than being cut, and a theme's `height` holds
its parts to no less, as it does the launcher's rows already.

- **A menu's row.** The compositor gives the menu its rows as tall as the
  tallest of `menu > item`'s states makes its label and its keys, and the menu lays
  out, scrolls (ADR 123's addendum of 9 December) and takes presses by
  that, as it does now by the theme's height.
- **The panel.** The bar is as tall as its text needs, and keeps that
  much of the screen from windows: larger text gives windows less room,
  as a taller `height` does now. What stands on it, the workspaces, the
  windows and the clock, is laid out in that height, as it is now in the
  theme's.
- **A button**, of a question, the lock screen or a notification, is as
  tall as the tallest of its states makes its words, from one function
  of `omorfos_ui`'s that the three take up, where each takes its height
  its own way now: a theme that writes a button larger under
  the pointer, or with the keyboard on it, moves nothing as it changes,
  as a box that asks must not move its buttons (ADR 111).
- **A day of the calendar** is as large as its `height`, its `min-width`
  or its text, whichever is most, as each day, arrow and day of the week
  is now as large as the first two.
- **The limit of 16 to 64 on `height`** stays the limit on what a theme
  may write. A part may be taller than 64 by its text alone, as at 72pt
  a row is 120.
- **The built-in theme looks as it does.** At 11pt every part above is
  taller than its text.

## Settled with the maintainer on 12 December 2026

- **The titlebar is taken up**, as the last of the steps below, alone,
  so that what it changes in the layout of windows is seen by itself.
  Its height is the frame of every window: the space a window is given
  in a tile, the place of its buttons, and of the window's own top, for
  programs written for Wayland and for X11 alike.
- **The bar has no bound but its text.** A bar of 72pt text is 120 units
  tall, a third of a screen 384 units tall; whoever sets such text has
  chosen it, and a theme may write the bar's text smaller than the rest.

## Alternatives

- **As now: a theme raises the heights itself.** Each `height` is a
  number to change by hand with the font, in five rules, and the
  built-in theme's words are cut with the setting ACCESSIBILITY.md offers.
- **The font held to what each part can take**, so that a menu's row
  never draws text over 19pt. Nothing is cut, and nothing is larger
  either: the larger text was asked for to be read.
- **The whole desktop scaled**, `output.scale`: it makes everything
  larger, which is the other way to see better, and not this one: the
  review found that a larger scale runs off the screen, which is why
  larger text is offered beside it.

## Consequences

- A theme that set a part's `height` shorter than its text, as `16px` for
  a menu's row of 11pt text, which is 18, sees the row grow to its text;
  what it wrote is now the least. No promise of the theme's
  (`schemas/promised.txt`, which names its parts) goes, so this is not a
  breaking change by ADR 73.
- The guide says of `height` what this ADR says, where it says it now of
  the launcher's parts and the welcome card's button alone
  (`docs/guide/theme.css.md`, under its table of properties).
- ADR 92's "as tall as its `height`" is replaced by this; its "as wide as
  its words and the `padding` either side, held to its `min-width` and
  `max-width`" stands.

## The parts, in order

Each a change that can be seen and tried alone, its test first: at 22pt,
or at 30pt for the titlebar, the text of the part is drawn whole, its
ink within the part and clear of its edges.

1. Buttons: one function as tall as the tallest of a button's states
   makes its words, taken up by the questions, the lock screen and the
   notifications.
2. A menu's row.
3. The panel, and how much of the screen it keeps.
4. The days of the calendar.
5. The titlebar.

## Addendum, 12 December 2026: how tall a part can be made

The figure the maintainer was asked about, a bar of 72pt text 120 units
tall, counted the text alone. A part is as tall as its text with its
padding, border and margin, and the bar holds what stands on it with
theirs: at every limit a theme has, 72pt, padding and margin of 64 and a
border of 16 on each side, on the bar and on its clock, the bar is 696
units tall, as a test of `Bar::thickness` shows, where the most a theme
could make it before was 192. A button or a menu's row can be 280, where
it could be 64. A bar of 696 keeps more than the whole of a screen 540
units tall from windows, as 1920 by 1080 pixels at a scale of two; the
windows were then given an area whose height Smithay leaves negative,
which omorfos took as its size without the sign, a band under the bar
(settled below).

"The bar has no bound but its text" was settled on 120, and is for the
maintainer to confirm on 696: kept as it is; kept, the area given windows
held to none where the panels keep more than the screen; or what the bar
keeps from windows bounded, the bar drawn whole over them.

## Addendum, 12 December 2026: a day of the calendar, as tall as its text

A day of the calendar is square, and its fourth step makes it as tall as
a line of what is written in a day, an arrow, the month or a day of the
week, with what is drawn round it, and no less than its `height` and
`min-width`: how wide the words are is not measured, as it is not for a
menu or a box that asks. So from about 22pt, by the font, the days of the
week and the month's name are cut short across, and at 40pt a day's
number may be. The step's test holds the words to the part's height, its
ink clear of its top and its foot, at 40pt, where words that rise and
fall are inked over more than the 32 a day is built in; not to its width.
How wide a day is to be, square or as wide as its words, is for the
maintainer to decide, with the width of the menu and of a box that asks.

## Settled with the maintainer on 12 December 2026: the bar's bound

The bar keeps no bound but its text. Where the panels keep as much of a
screen as there is or more, windows are given none of it, an area of
nothing at its corner, where Smithay leaves a size below nothing, which
was a band under the bar at the foot and past the screen at the top; a
window made to fill the screen is left to choose its own size. This is
the compositor's for every panel, not only omorfos's own.

## Addendum, 12 December 2026: the titlebar, the last step

A titlebar is now as tall as the theme says, or as a line of a title with
its tab's padding and border and the window's border above it, in
whichever state writes it largest, if that is more: one function, which
every window's frame is laid out by, and by which what is brought back at
the top of a screen a window fills reaches down. A title alone is drawn
without its tab's border, so it may have the room of that border to
spare, as the tab shown has a line of 2 under it in the built-in theme.
Its buttons are as tall as the theme's `height` makes them, in the middle
of a titlebar a title makes taller, so that they keep their shape rather
than being drawn down it; each is still pressed anywhere in its share,
from the top of the titlebar to its foot. The window's border counted is
the one it has in no state: one a theme makes wider with focus takes as
much from the title's room, as it took before.
By reading, and not tested, the most a theme can make it is the window's
border of 16, and a title of 72pt, 120, in a padding of 64 and a border
of 16 above and below: 296. A titlebar taller than the tile a window is
given leaves the window none of it, as the sums in the domain stop at
nothing, as they did for a theme's `height` of 64 in a tile shorter than
that.
