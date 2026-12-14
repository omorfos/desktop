# The design language

What omorfos looks like out of the box, and the rules a part of it is
drawn by. The reasons are in
[ADR 32](adr/0032-the-design-language.md). The built-in theme and every
component and application that comes with omorfos follow this; a user's
`theme.css` may do anything it likes.

Not all of this can be drawn yet. What waits for something is marked with
the stage of the [roadmap](ROADMAP.md) that brings it.

## In one paragraph

Quiet glass. Surfaces are sheets of tinted, frosted glass over the
wallpaper, with rounded corners, a hairline edge and a soft shadow. There
is one accent colour and it means one thing: this has focus, or this is
what will happen. Text is Inter. Things arrive quickly and leave quicker.
Nothing is decoration only: if an effect makes something harder to read,
slower, or less safe, the effect goes.

## Principles, in order

1. **Legible before lovely.** Text meets the contrast below on every
   surface, over any wallpaper. Glass is given as much tint as that takes.
2. **Honest.** Nothing drawn by omorfos can be imitated by a program:
   what asks for a password, and what says which program has the keyboard,
   is drawn by the compositor or by a component it started, above
   everything a program can draw.
3. **Calm.** One accent. No gradients for their own sake, no glow, nothing
   that moves without having been caused.
4. **The same everywhere.** One scale of sizes, one of spacing, one of
   radii. A menu in the dock is the menu of a titlebar.
5. **Cheap.** Nothing is drawn when nothing changes. An effect that costs
   a frame on a modest laptop is off there.
6. **Yours.** Every colour is a variable and every part can be restyled
   or done without.

## Type

| Use | Family | Falls back to |
|---|---|---|
| The interface | Inter | `sans-serif` |
| Code, figures in columns, the terminal, a key drawn as a key | JetBrains Mono | `monospace` |

Both are under the SIL Open Font Licence. Packages of omorfos recommend
them and do not require them: without them the system's `sans-serif` and
`monospace` are used and nothing breaks. Inter has Latin, Greek and
Cyrillic; other scripts come from whatever fontconfig finds, which on
most systems is Noto.

Sizes, in points, at a weight of 400 unless said:

| Name | Size | Weight | Used for |
|---|---|---|---|
| caption | 9pt | 400 | What is beside the point: a time, a count, a hint of a key |
| body | 11pt | 400 | Nearly everything |
| strong | 11pt | 600 | The title of a notification, a heading in a menu |
| title | 14pt | 600 | The heading of a dialog or a pane |
| display | 22pt | 600 | The clock of the lock screen, and little else |

Numbers that change in place (a clock, a percentage) use tabular figures,
so that nothing beside them shifts. Nothing is set in capitals, and
nothing is underlined that is not a link.

## Space and size

Everything is a multiple of 4 pixels of layout.

| Name | Pixels | Used for |
|---|---|---|
| hair | 1 | An edge |
| tight | 4 | Between an icon and its label |
| snug | 8 | Padding inside a control; between rows that belong together |
| room | 12 | Padding inside a surface |
| wide | 16 | Between groups |
| far | 24 | Between sections; from a floating surface to the edge of the screen |

| What | Height |
|---|---|
| A titlebar | 48, which has room for a control |
| A row: a task | 28 |
| A menu entry, with room round its sign | 32 |
| A control: a field, a button | 32 |
| The top bar | 28 |
| The dock | 56, with icons of 40 |
| A row of the launcher | 56, with icons of 40 |
| The launcher's top hit | 64, with an icon of 48 |

Nothing that can be clicked is to be smaller than 24 by 24, however small
it is drawn: the buttons of a titlebar are 16 across and are hit in 24 by
48. Four things are smaller today
([finding 18 of the review of 26 November 2026](reviews/2026-11-26-accessibility-design-wcag.md#18-four-things-are-smaller-than-24-by-24)):
a part of an arrangement's picture, which is 44 by 30, so that a quarter
is 21 by 14; a window's edge, taken hold of on its border and 6 outside
it, 7 with the built-in border, and 24 along it at a corner; the line
between tiled windows, taken hold of 4 either side; and the mark that
says what is captured, 16 tall.

## Corners

| Name | Radius | Used for |
|---|---|---|
| small | 6 | A row that is picked out, a field, a button |
| medium | 10 | A menu, a tooltip, a notification, the launcher |
| large | 12 | A window, a dialog, the dock |
| round | half the height | A dot, a pill, a switch |

A corner inside another is the outer radius less the room between them,
so that the two curves are parallel. A window that is maximized or
fullscreen has square corners, and so has the top bar.

## Colour

Two schemes, dark and light. Dark is the default, light can be chosen,
and `auto` goes by the sun (see below). Each colour is a variable of the
theme; the names are the same in both. The grounds are the brand's
([BRAND.md](BRAND.md)): navy in the dark and a warm cream in the light,
not white.

| Variable | Dark | Light | Used for |
|---|---|---|---|
| `--background` | `#0c1226` | `#fcf7e3` | Behind everything, where there is no wallpaper |
| `--surface` | `#141c38` | `#fffdf4` | Glass: bars, menus, windows with focus |
| `--surface-dim` | `#10172f` | `#f6f0da` | The same where focus is elsewhere; a program's button or chip under the pointer |
| `--surface-raised` | `#243364` | `#ffffff` | A field, a row under the pointer |
| `--text` | `#e6eaf5` | `#0c1226` | |
| `--text-dim` | `#a2abcc` | `#576382` | What is beside the point |
| `--text-faint` | `#727b9c` | `#8d95a8` | What is only there to fill, never to be read: other months' days in a month |
| `--border` | `#2b3a6b` | `#e4ddc4` | A hairline between or around surfaces |
| `--border-faint` | `#222e57` | `#efead7` | Fainter, as the lines between days in a month |
| `--border-strong` | `#7482b3` | `#7a8099` | The edge of something that takes input |
| `--accent` | `#22d3ee` | `#0e7490` | Focus, and what is picked out |
| `--on-accent` | `#0c1226` | `#fffdf4` | Text on the accent |
| `--danger` | `#f8616d` | `#c4303a` | Delete, an error |
| `--warning` | `#fde047` | `#8a5a00` | Something to look at |
| `--success` | `#a3e635` | `#2f7a35` | Something that went well |
| `--close`, `--minimize`, `--maximize` | `#f8616d`, `#fde047`, `#a3e635` | the same | A titlebar's buttons, which are never text |

The accent is a setting. The ones that come with omorfos, each with a
dark and a light value that meets the contrast below. The brand's cyan
is too pale to be seen on cream, so the light scheme has a deeper one.

| Accent | Dark | Light |
|---|---|---|
| Cyan (default) | `#22d3ee` | `#0e7490` |
| Blue | `#5b9cf5` | `#2563d9` |
| Teal | `#4fc3b5` | `#0f766e` |
| Purple | `#a78bfa` | `#6d3fd4` |
| Pink | `#f27fb0` | `#c02a72` |
| Orange | `#f29b5c` | `#b84a0e` |

The brand's other colours, the five of its spectrum together, are for
the logo, the wallpapers and the lock screen's picture, not for the
interface, which has one accent.

### Contrast

Measured as WCAG 2 does. These hold for every pair in the tables above
and must hold for anything added:

- Text on the surface it is on: at least **4.5 to 1**. With the values
  above: text 13.9 (dark) and 18.2 (light), dim text 7.4 and 5.9, dim
  text on a raised row 5.3 and 6.0, text on the accent 10.3 and 5.3.
- The edge of something that takes input, and anything that says a state
  without words: at least **3 to 1**. `--border-strong` is 4.5 and 3.8 on
  the surface; every accent is at least 4.9 on the background.
- Colour is never the only sign. A titlebar's buttons show their signs
  while the pointer is on any of them; what is urgent is to have a mark as
  well as a red edge, and what has focus a ring as well as a tint (a
  critical notification's mark and a focused notification's ring are not
  built yet, #180). A window that wants attention has a bell, Lucide's
  `bell`, before its title on its tab, in the title's colour, until it
  has focus; a title alone in its titlebar stands in the middle with its
  bell, the two together. The panel has the same bell before the title
  on its button, and on its workspace's button
  ([ADR 37](adr/0037-who-may-do-what.md)).

### Following the sun

With `appearance.scheme: auto` the scheme is light from sunrise to sunset
and dark otherwise.

- Sunrise and sunset are worked out, from the date and from where the
  user says they are: `appearance.location`, a latitude and a longitude.
  omorfos does not ask the network where the machine is; that would tell
  someone else where the user is, to choose a colour.
- Without a location, light is from 07:00 to 19:00, and both hours can be
  set.
- Where the sun does not rise or does not set that day, the scheme is
  the one that suits: dark through the polar night, light through the
  midnight sun.
- The change that follows the sun is drawn over a minute, too slowly to
  be seen happening ([ADR 65](adr/0065-a-scheme-by-the-time-of-day.md)).
- Programs that ask are told when it changes, as they are told the
  scheme.

## Glass

A surface is glass when what is behind it is worth being reminded of and
not worth reading: bars, the dock, menus, notifications, the launcher,
the titlebar of a window. The content of another program's window is
never glass, unless its program asks for what is behind it to be
blurred, which is its own choice to make.

**A window of omorfos's own stands on the glass of its titlebar**, the
two one sheet, decided with the maintainer on 8 December 2026
([ADR 138](adr/0138-the-task-managers-window.md)): its ground is the
titlebar's tint, with focus and without as the titlebar's is, and it asks
the compositor, through `ext-background-effect-v1`, for what is behind
the whole window blurred, as far as behind the titlebar, `--blur`. Focus
is the desktop's, as the compositor tells the window it is `activated`,
not the keyboard's: with the launcher open over it, or a menu or the
panel taking the keyboard, the window and its titlebar keep focus
together. Where the compositor says no program may have blur, or does
not offer the protocol, its ground is the same tint solid. With
`reduce_transparency` on, the titlebar is solid too, and the two one
sheet still; where only the theme gives programs no blur,
`window { backdrop-filter: none }`, the titlebar keeps its own blur over
the solid window, as the theme takes no more than that. It follows the
theme while it is open, edited or turning with the sun, as the
compositor draws its titlebar.
It is built once, in `omorfos_shell::window`, so that every window of
omorfos's own has it by painting `Window::ground` under everything, as
the task manager does. What is solid on it stays solid: a
tile, the sidebar, a row under the pointer and the row chosen, whose
edge is seen at 3 to 1 on the accent's tint only where that tint is
laid on the surface, `--accent-tint-solid`, and not over glass.

| Glass | Tint | Blur | Used for | What may be written on it |
|---|---|---|---|---|
| Thick | 84% in the dark scheme, 89% in the light | 32 px | The bar, a menu, a tooltip, a notification, the launcher, the switcher, "About" | Anything |
| Window | 93% in the dark scheme, 92% in the light; without focus 91% and 98% | 32 px | A titlebar, and the window of omorfos's own under it | Anything, the edges of what takes input and the colour of danger among it |
| Sealed | 95% | 32 px | The notice of what is wrong, whose heading is red; and, with everything else dimmed and blurred 24 px, what asks for a password | Anything |

One blur for all of them, `--blur`, as there is one hairline (ADR 97),
and one tint for what floats, `--glass-thick`: a theme changes each
once. A window's glass, `--glass-window` and `--glass-window-dim`, is
thicker, as an application writes on it what floats does not: the edge
of its search and its buttons, `--border-strong`, at 3 to 1, and End
task in `--danger` at 4.5 to 1, over the worst behind it. End task sets
it in every case: 4.54 to 1 over a white window in the dark scheme at
93%, 4.61 without focus at 91%, 4.51 over a black one in the light
scheme at 92%, and 4.59 without focus at 98%, on the dimmer cream. A
thinner glass for the bar and the dock, on which only `--text` could be
written, was the first plan and is not built: the bar writes dim text
too.

- The tint is the surface colour at that opacity, and it has a floor
  that is worked out, not chosen: what is written on glass keeps 4.5 to
  1 over an ordinary ground behind it, a grey half way between light and
  dark, and over the worst thing that can be there, a white window in
  the dark scheme and a black one in the light. Dim text sets it, with
  the glass: each was moved a step, the glass from 80% to 84% in the dark
  scheme and from 85% to 89% in the light, and dim text a tenth and a
  sixteenth of the way towards the text, so that it reads at 4.5 to 1
  over the worst and still stands apart from the text. Before 28
  November 2026 the floor over the worst was 3 to 1, as rare
  ([ADR 97](adr/0097-a-windows-frame-bulkier-glass-buttons-at-the-left.md));
  the review of 26 November found that dim text, which is read, fell to
  3.6 to 1 there (finding 1). Reaching 4.5 by the glass alone would have
  made it 90% and 94%, thick enough that little of what was behind could
  be seen. Whoever needs more has `reduce_transparency`.
- No setting of the built-in theme takes glass below its floor. The
  light scheme's window without focus, on whose dimmer cream End task is
  written in `--danger`, is 98%.
- Glass has the hairline edge of everything that floats, `--edge`, light
  seen through in the dark scheme and navy seen through in the light,
  and is blurred as far as `--blur` says, each said once for every
  surface; and in the dark scheme a
  second, inner hairline of white at 6% along the top, as light on the
  rim of a sheet.
- The picture behind is given a little more saturation as it is blurred,
  so that glass over grey is not mud.
- The blur is what tells a sheet of glass from what is under it. A tint
  alone over a busy picture leaves the eye to work out where the sheet
  ends; blurred, what is behind becomes colour and light and nothing that
  can be read, and the edge of the sheet is plain. So the blur is wide
  enough that no letter behind keeps its shape, and no wider, since a
  wider blur costs more to draw.
- Where blur cannot be drawn, or would cost too much, the surface is
  solid. Nothing is ever see-through and not blurred: that is text over
  text. So no theme blurs glass less than 16 px, whatever it asks: less
  leaves letters behind to be read, and a bright line along the edge of
  a wallpaper, under the bar, a line.

## Depth

Three levels, and a shadow says which. Shadows are black, soft, and fall
straight down.

| Level | What is on it | Shadow |
|---|---|---|
| 0 | The wallpaper, the top bar | none |
| 1 | Windows, the dock | 0 8px 24px at 28%; half that for a window without focus |
| 2 | Menus, tooltips, notifications and the notice of what is wrong, the launcher, the switcher, dialogs | 0 12px 32px at 24%, `--shadow-float` |

What floats is told from a window by a shadow that falls further and
spreads wider, more than by a darker one: at 36%, the second level's
shadow was seen over a white page as a dark edge of its own, and was
made 24% on 28 November 2026.

## Focus

- The window with focus has its titlebar in `--surface` and its text in
  `--text`, its buttons in their colours and its shadow deeper; the
  others are in `--surface-dim` and `--text-dim`. A window of omorfos's
  own follows it, its ground the titlebar's glass, so that the two stay
  one sheet with focus and without: it is told which window has focus by
  the compositor, `activated`, as the titlebar is drawn by, and not by
  where the keyboard is, which the launcher, a menu or the panel may hold
  meanwhile. Every window's edge is
  the same hairline, `--edge`, with focus or without, and it is the one
  round everything that floats: light at 8 in a hundred in the dark
  scheme and navy at 10 in the light, seen through, so that it takes its
  colour from what is under it. A brighter edge round the focused
  window is louder than it need be once there are shadows
  ([ADR 97](adr/0097-a-windows-frame-bulkier-glass-buttons-at-the-left.md)).
- A titlebar's buttons are at its left: close, minimize, maximize, in
  red, amber and green, the same in both schemes, with a faint edge on
  cream. Programs that draw their own titlebars are told the order.
  A title alone is in the middle of its titlebar. A program of omorfos's
  own puts its controls in the titlebar instead, under the buttons and
  the glass the compositor draws, and no title (stage 7,
  [ADR 128](adr/0128-a-programs-controls-stand-in-the-titlebar-the-compositor-draws.md)).
- Inside a surface, what the keyboard is on has a ring: 2 pixels of the
  accent, 2 pixels out from the thing. On anything else, as a button, a
  chip, a row, a list or a graph, it shows when the keyboard is being
  used and not when the pointer is. A field that takes typing is ringed whenever it has the
  keyboard, however it got it, by a click or as its window opened, as a
  browser's `:focus-visible` rings a text field: where the next key goes
  is to be seen before it is pressed
  ([ADR 138](adr/0138-the-task-managers-window.md)).
- A button of an application's own window, as the task manager's, and
  a chip, under the pointer is a step darker, `--surface-dim`, not
  raised, so that a button written in `--danger`, as the task manager's
  End task, is still read at 4.5 to 1: on `--surface-raised` it is 4.0
  in the dark scheme, and on `--surface-dim` 5.8 in the dark and 4.8 in
  the light ([ADR 138](adr/0138-the-task-managers-window.md)). The
  buttons of the compositor's own cards and boxes (the boxes that ask,
  notifications, the lock screen, the welcome card and About) are
  raised, as none of them is written in `--danger`; the launcher's
  modes take the accent's tint.
- A row under the pointer is `--surface-raised`. In a menu, the row the
  keyboard is on is the accent with `--on-accent`. In a list, as the
  launcher's, the row that is lit is the accent's tint with a ring of 2
  pixels of the accent inside its edge, its text in `--text`, so that a
  program's picture keeps its colours; a tint alone, or a hairline, is
  under 3 to 1 over glass
  ([ADR 123](adr/0123-the-launcher-and-the-cards-drawn-anew.md)).
- A list or a grid is one stop of Tab, walked by the arrows; Enter acts on
  what is lit, as the launcher's are. Its row that is lit is kept in sight.
- Escape undoes the innermost thing first: a tooltip
  ([ADR 117](adr/0117-a-tooltip-stays-goes-at-escape-and-is-shown-to-the-keyboard.md)),
  then a menu, then a sidebar opened over the content, then what was typed
  in a search, then a mode, then the card or the launcher itself. Whatever takes the keyboard gives it back on
  Escape alone.
- What takes no key and no press for now is `:disabled`: its text in
  `--text-dim`, on nothing picked out, the button that goes on as well,
  as the box that asks for a password is while what was typed is checked.
  Dim text is still read at 4.5 to 1, so what it says can be read.

## Lists, fields and cards

What the launcher and the cards do, and every part that has the same
pieces is to do the same, so that the hand learns them once.

- **A list** has its labels at the left, in Inter, and its figures at the
  right, in JetBrains Mono: sizes, counts, versions, what a computer is.
  In a card, its rows stand under hairlines of `--edge`; in the launcher,
  where the rows are what is chosen, they have none. A heading over a part of
  it is a caption, 9pt at 600, in `--text-dim`, with more room above it
  than below.
- **Emptiness, failure and overflow are said in words.** A list with
  nothing in it says so, as the launcher's "Nothing matches"; a list
  never shows a blank where there is nothing.
- **A list that changes as it is looked at,** as of what is running,
  never moves a row from under the pointer or the keyboard, keeps the
  row the keyboard is on as it changes, and can be held still.
- **A folded sidebar** is a strip of its entries' signs, beside the
  content, each entry square and still a stop of Tab, pressed and walked
  by the keyboard as open: what is folded is narrower, not out of sight
  nor out of reach. Each entry has its sign before its words, as far from
  the entry's start as from its top, and folded, its words in a tooltip:
  once the pointer has rested on it half a second, and at once where the
  keyboard rings it, against the strip, level with the entry. It folds and
  opens over the theme's transitions, the content beside it following and
  the signs staying where they are, and at once under `reduce_motion`.
  The button that folds it stays in sight, at the start of the row over
  the content, its sign saying what a press does, with a tooltip saying
  it in words; and a sidebar is its strip by itself where the window is
  narrower than it open and the content's least width, where its button
  opens it over the content, nothing under it moving, until an entry is
  chosen, the keyboard leaves it, a press lands off it, or Escape, which
  gives the keyboard back to where it was. A screen reader is told its
  entries the same, folded or not. Asked by the maintainer on 8 December
  2026: what finding 12 of the review of the mocks found, a folded
  sidebar's entries as stops of Tab that could not be seen, is a rule for
  how a folded sidebar behaves, not a case against sidebars; and on 11
  December 2026, that it keep its signs and tell its words in a tooltip
  ([ADR 138](adr/0138-the-task-managers-window.md)).
  What is folded away otherwise, and so not to be seen, is no stop of Tab.
- **A field's caption** says what to type, in `--text-dim`. It stays while
  the field has the keyboard, until the first character is typed, and
  comes back as the field is emptied.
- **A wrong answer is said until the person acts on it**, by typing
  again or moving away; it never goes by itself, nor with a key let go.
  Said to a screen reader, it is said once, as it happens; so is any
  state that changes, as Caps Lock, never again at every key.
- **A card**, as "About", the card of the keys and the welcome card are
  ([ADR 123](adr/0123-the-launcher-and-the-cards-drawn-anew.md),
  [ADR 126](adr/0126-the-welcome-card-is-the-compositors.md)), has three
  parts on thick glass: its head, in the middle, clear of its corners,
  with the titlebar's red bead that closes it in the corner
  `appearance.buttons` names, in a box of 32 to press; its body, in rows
  and sections as a list's, what is long and secondary in a sunken box
  that scrolls where the screen has the room for it; and its foot, under a
  hairline from edge to edge, how it is put away at the left, its keys
  drawn as keys, and its buttons at the right, the two standing in the
  middle of the foot.
- **The box that asks for a secret**, as for the administrator's password
  or a key's passphrase, is to be built so
  ([ADR 119](adr/0119-what-the-box-that-asks-for-a-secret-says.md)): its
  head, what it is for; its body, what is asked as the asker says it in
  full, the command in JetBrains Mono broken anywhere, who is asked on a
  row of its own, and a note of what the user can check; its field,
  labelled by the question as PAM asks it, ringed 2 pixels out as
  anything the keyboard is on, and under it one line that holds an error
  and Caps Lock together, each after its sign, the error in `--danger`;
  and its foot, the hint with its keys drawn as keys in `--text-dim`,
  and its buttons. Nothing on it is in `--text-faint`. Every row is as
  tall as its text in the theme's fonts, and its buttons as wide as
  their words; where the hint has no room beside the buttons it has a
  line of its own over them. Where the screen is narrower than it, it
  is as narrow as the screen. Where the screen is too short for it the
  note goes first, and then the box scrolls as one, with the thin bar
  and the shade at an edge with more past it that "About" has.

The parts the bar's popovers are drawn with are to be built so, in
`omorfos-ui`, before the first program that uses each
([ADR 129](adr/0129-quick-settings-and-the-notification-centre.md)).
Each has a part of the theme, named in the test of contrast, and a test
of its pixels in each state.

- **A switch**, to be built, is a pill, round at its ends, with a round
  knob in it. Off, its track is the glass under it edged in
  `--border-strong`, at least 3.8 to 1, and the knob is at the left in
  `--text-dim`; on, the track is the accent and the knob, at the right,
  `--on-accent`, and the sign of the row it is in turns the accent as
  well, so that where the knob is is never the only sign. Off is 3 to 1
  against the glass, and on 3 to 1 against off. It is named by its row,
  hit across the whole row, and turned by a press, Space or Enter.
- **A slider**, to be built, is a track with a round thumb, each at
  least 3 to 1 against the glass, the part up to the thumb in the
  accent; its value at the right in JetBrains Mono, "65", and "Muted" in
  words where it is. The arrows move it a step of 5, Home and End to its
  ends; it is said as "65 percent". What it sets keeps its own floor:
  the brightness never goes to nothing.
- **Chips**, built in `omorfos_ui::chips`, choose one of a few, as dark,
  light or auto (the task manager's views, which had them first, are a
  sidebar's since 8 December 2026):
  a row of pills of 24 at least, the one chosen in the accent with
  `--on-accent`, the others edged in `--border-strong`. The row is one
  stop of Tab, walked by the arrows. A chip may have a sign before its
  word, in its word's colour; never a sign alone.
- **A sidebar**, built in `omorfos_ui::sidebar` for the task manager's
  views and to be Settings' and Files', is a column at the window's start
  under the row of controls, a step darker than the content, with a
  hairline along it, as wide as the theme's `sidebar` says, 160 in the
  built-in theme. Its entries are rows of 32, raised under the pointer; the
  view shown is the accent's tint, heavier, and marked at its start by a bar
  of the accent 3 wide, so that it is told by more than a tint. It is one
  stop of Tab, walked by Up, Down, Home and End, Enter or Space showing the
  view the keyboard is on; folded, it is as
  [a folded sidebar](#lists-fields-and-cards) is.
- **A menu in a program's own window**, as the task manager's View, built
  in `omorfos_ui::menu`, is drawn with the theme's `menu` and its rows, as
  the compositor's menus are: its heading a caption over its rows; each
  row a sign before its words; a row of what is chosen, or on, ticked at
  its end, its sign in the accent too, so that the tick is never the only
  sign; a line between groups. It hangs 4 under the button that opens it,
  its edge under the button's, and is drawn in the window's own picture,
  over the window's glass, which it cannot blur again, so it is solid. Enter, Space or
  Down on its button open it with the keyboard on what is chosen; Up,
  Down, Home and End walk it, Enter or Space choose and close it; Escape,
  and a press off it, close it, the keyboard back on its button. A row
  that takes nothing for now is `:disabled`, `menu > item:disabled`: its
  words and its sign in `--text-dim`, never lit, and after its words why,
  dim too, so that it is not told by its colour alone; the arrows pass
  over it, the pointer is on no row over it, so that a press there
  chooses nothing, and a screen reader is told it takes nothing, and why.
  A menu never ticks what is not so: where the task manager's graphs
  cannot stand two side by side, its View menu ticks List, which is what
  is shown, and Grid is disabled, "Grid needs a wider window", until the
  window is wide enough again, the choice kept
  ([ADR 138](adr/0138-the-task-managers-window.md)).
- **Graphs of the same readings shown together**, as the task manager's,
  point at one moment: the pointer over any, or the arrows on the one
  the keyboard is on, point every graph at the same reading, each marked
  by a fine line down it from the top of its readings to its axis of
  time, `chart > crosshair`, and each graph's head says its figure then,
  in place of its newest, with when that was before it, small and dim.
  Nothing is drawn over a graph, so that no line is hidden; the graphs
  in sight share the room of their widest figures, so that the line
  stands in one column down them. The pointer leaving the graphs, or
  Escape, puts the moment away and the newest figures back; a moment the
  keyboard moved stays that reading as readings come, until it is older
  than the graphs show. Nothing in it moves by itself, so `reduce_motion`
  has nothing to still ([ADR 138](adr/0138-the-task-managers-window.md)).
- **A list's row**, to be built, is a button, the whole of it: its sign,
  its label and a caption under in `--text-dim`, and a column at the
  right for its state or its figure, in JetBrains Mono where it is a
  figure. It holds no button of its own. **A row that opens** for its
  details, as the network joined, opens a sunken box under it, its
  details as a list's, and what is done with it, as Disconnect, at the
  box's right. A list of them changes as
  [a list that changes as it is looked at](#lists-fields-and-cards)
  does.
- **A popover's head**, to be built, is its title, at the title's size.
  On a view opened from another, the back sign stands before the view's
  own name, in the title's place, the two one button of 24 at least: the
  list of networks reads "‹ Wi-Fi", and a press on it goes back to
  Connections. It has no ×: a popover closes by a press elsewhere and by
  Escape, which goes back a view first.

## Movement

| What | How long | Curve |
|---|---|---|
| A colour changing with a state | 120 ms | ease-out |
| Something coming onto the screen | 180 ms | ease-out, from 96% of its size and no opacity |
| Something leaving | 120 ms | ease-in, to 98% and no opacity |
| A window moving to where it was sent: maximize; the rest of the way, the windows set aside to show the desktop let go of by the fingers; and those coming back as their workspace is left | 240 ms | ease-in-out |
| A workspace sliding, by the fingers or a key: a page turned, which the eye follows across the whole screen | 320 ms | ease-in-out |

- Of things that move, nothing but a workspace sliding is longer than
  300 ms (the scheme following the sun and the night light turn over
  minutes, too slowly to be seen moving); nothing bounces, nothing loops.
- What the user drags follows the hand with no easing at all, and so
  does what fingers on a touchpad carry: the workspaces, the overview,
  the windows set aside. Let go of, each goes on or back by one rule, in
  `crates/omorfos/src/fingers.rs`: on if taken past half way, or flicked
  on past a twitch; back otherwise.
- Leaving is quicker than arriving: what has been dismissed should not
  be in the way of what is next.
- Movement never holds input up. A menu can be clicked the frame it
  appears.
- With `reduce_motion`, things that move change opacity only, over 120
  ms, and things that slide appear.

## Icons

Two kinds, never mixed in one row.

- **Signs** are ours: one colour, lines with round ends, taking the
  colour of the text beside them. They are for actions and states: close,
  a tick, a submenu's arrow, battery, network, volume. They are taken
  from [Lucide](https://lucide.dev) (ISC licence), which is drawn on a
  grid of 24 with lines 2 wide; here they are shown at 16 with lines 1.5
  wide, and only the ones used are built in.
- **Pictures** are a program's own icon, from the icon theme in use, in
  full colour, at 16 in a row, 24 in a list and 40 in the dock. Where a
  program has none, a plain rounded square with its initial.

A sign is always beside words or has a tooltip, except the three buttons
of a titlebar, whose places are learnt, and the signs of keys, which
`appearance.key_names: words` names instead (#272); the task manager's
button that folds its sidebar and the entries of its sidebar folded to
their signs have tooltips, drawn in its own window, and the button is
to be told to a screen reader by its name, which says what a press does,
"Hide sidebar" or "Show sidebar", and whether the sidebar is folded (a
value its tests read, until AccessKit tells it,
[ADR 138](adr/0138-the-task-managers-window.md)); the overview's `+`
button and the calendar's month arrows do not yet have tooltips (#180).

In a menu every row keeps room for one, 16 across, as far from its
label and from the row's start as from its top and bottom, 8 in a row of
32, so that the labels stand in a line: a sign for what the row does, or
a program's picture for one that starts it. A row that turns something
on and off has a sign of its own too, and its words are the same either
way; while it is on, its sign is in the accent, as a toggle is, with
nothing behind it: a faint square of the accent left it under 3 to 1 over
glass at its worst. And a tick stands at the end of its row, in the
label's colour, so that on is told from off by a shape in any accent
and to anyone who does not see colour; every entry of a panel with such
a row keeps room for it there, so that their keys stand in one column. A
submenu lies 4 over the edge of the menu it opens from
([ADR 70](adr/0070-signs-and-pictures-in-menus.md)).

What is not ours is credited. Everything drawn or designed by someone
else that omorfos ships or recommends is named, with its authors and its
licence, in [CREDITS.md](CREDITS.md); the licence texts go into every
package; and "About" in the menu shows the same list. Nothing of someone
else's is built in before it is in that file.

## The pointer

The cursor theme and size are settings (`cursor.theme`, `cursor.size`),
24 by default and the same over every program, including those written
for X11.

The pointer is omorfos's own unless another theme is named: the 36
shapes a program can ask for, drawn as shapes and not as pictures, so
that it is sharp at any size and any scale, and there when no cursor
theme is installed. It is navy rimmed with cream in the dark scheme, a
navy lighter than the ground's so that it is seen to be navy, and cream
rimmed with navy in the light one, so that it shows on any ground,
and changes with the scheme, with a soft shadow under it for the grounds
as light as its rim; the quarter of the ring of waiting is orange. [BRAND.md](BRAND.md) says how it is drawn, and
[ADR 66](adr/0066-a-pointer-of-our-own.md) how programs that draw their
own are given it. The ring does not turn yet.

What shape it takes over a part is the desktop's rule, the same in every
program of omorfos's own, decided with the maintainer on 8 December
2026 ([ADR 138](adr/0138-the-task-managers-window.md)):

| Over | Shape |
|---|---|
| A field that takes typing | The text beam |
| A button, a chip, an entry of a sidebar or a menu, a row, a heading, a graph, and nothing | The arrow |
| A link, and nothing else | The hand |
| What is dragged to change its size, as an edge | The arrows of resizing, along the way it moves |
| Anything, while it is dragged | The closed hand |

Pressing does not change it: a button is the arrow pressed or not, as on
every desktop. The rule is kept by how the parts are built, not
remembered: each widget of `omorfos-ui` says the shape over it beside
what a point falls on (`omorfos_ui::Pointing`, as `field::POINTING`), a
program says which widget the pointer is over, and its window has the
pointer take that shape, asking the compositor only when it changes
(`omorfos_shell::window::Window::point_as`). The task manager is the
first built so. The launcher, the boxes that ask and the lock screen
draw on surfaces of their own and set no shape yet: the pointer over
their fields is the arrow, until the same is done for them.

## Settings for those who need them

Those there are now are in `config.yaml` from the start, and every part
honours them; those still to come are listed in
[ACCESSIBILITY.md](ACCESSIBILITY.md).
(Stage 4 brings the settings, `scheme` and `accent` first; the rules are
binding on what is drawn before then.)

| Setting | What it does |
|---|---|
| `appearance.scheme` | `dark`, `light`, or `auto`: light while the sun is up |
| `appearance.location` | A latitude and a longitude, for `auto` to work out sunrise and sunset from |
| `appearance.accent` | One of the accents above, or any colour, with a notice where it is under 3 to 1 against the scheme |
| `appearance.reduce_motion` | As under Movement |
| `appearance.reduce_transparency` | Every surface solid, no blur |

A program that asks is told the scheme, the accent and whether motion is
reduced, through the settings portal, so that applications can match.

## What a new part must answer

1. Which level is it on, and so which shadow and which glass?
2. Which sizes of type, from the five?
3. Is everything on the 4 pixel grid, with radii from the four?
4. Does every piece of text meet 4.5 to 1, with the tint at its least?
   The theme's test walks every part, each saying what its text is
   written on, so a new part cannot be added without saying.
5. What does it look like with focus, under the pointer, under the
   keyboard, disabled, and urgent?
6. What does it do under each of the settings above, and under high
   contrast once there is one?
7. Can it be worked with the keyboard alone?
8. Is any state of it said by colour alone, or by a mark under 3 to 1?
9. Does anything in it go by itself, and can that be held or put off?
10. Can all of it be done with one press, without dragging, resting the
    pointer or a second finger?
11. Does a press on it act as the button is let go?
12. What does it do at twice the text, and on a screen 384 units tall?
13. What is a screen reader told of it, and when?
14. Do its emptiness, its failure and its overflow each have words?

## How a part is redesigned

The launcher's redesign, as Spotlight's (ADR 109, #170), went from what
was asked to what was tried with little taken back, and these are the
steps it went by. A part drawn anew, or one whose look or motion changes
much, goes by them too.

1. **What was asked is written down first, in the words it was asked
   in**, at the head of the decision's context, before anything is
   settled: what is wanted, what it is to be like, and what it is not to
   be ("enhanced, not copied").
2. **What already exists is looked at before anything is made**: the
   part it is to be like, by name, what other desktops do, and what is
   agreed across them, which is used first (ADR 99).
3. **What it does is settled before how it looks**, and each in the
   decision before it is built: the launcher's modes, sources and keys
   were part 1, built and tried; its look and motion were then written
   into ADR 109 as part 2, and only then drawn.
4. **It is built in steps that can each be seen**: one commit for the
   large field, one for the mode's sign, one for the row of modes, one
   for each glide and fade. A step that can be seen can be tried, and
   one that is wrong is taken back alone.
5. **Its times and sizes are the theme's**, not numbers in the code: the
   launcher opens over 220 ms and closes over 140, in the configuration.
6. **Every new piece of it is an element of the theme**, named in the
   tree (ADR 110), with its rule in the built-in theme, so that a theme
   can change it from the first.
7. **It is held to this page while it is built, not after**: the
   questions above, the contrast test over light and over dark, and in
   both schemes. A review of accessibility found the launcher's
   dim text under 4.5 to 1 while it was being drawn; an edge too sharp
   in the dark scheme was found only afterwards, by eye, and shown by
   the pixels of a screenshot, which is how a doubt about the look is
   settled: measured, not argued.
8. **What is to be tried is written as steps, with what should be
   seen**, under "To be tried by hand" in the roadmap, so that it is
   tried quickly and what is wrong is plain.
