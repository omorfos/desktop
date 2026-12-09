# 123. The launcher and the cards drawn anew

- Status: proposed
- Date: 2026-11-30
- Takes up: [ADR 109](0109-the-launcher-is-spotlights-with-modes-and-providers.md),
  for how the launcher looks and where its modes are; and
  [ADR 120](0120-a-card-of-the-keys-that-matter.md), for the button
  that closes the cards and where it is

## Context

What was asked, by the maintainer on 30 November 2026 (#277), from two
mockups of their own, one of the cards ("About", the keys that matter,
the welcome card) and one of the launcher:

- The cards they liked as drawn, "although the close button's could have
  some work on them".
- Of the launcher: "I like a lot of what we have - but these designs do
  bring some improvements I think, especially when it comes to headers
  in the general view of the launcher, the legend at the bottom, and
  maybe the way 'selection' of items is presented".
- Then: "we need to apply the best practices and not lose what we've
  established thus far" in accessibility.

From a third mockup, made from theirs with the settings of
accessibility in it (both schemes, the six accents, keys as signs or as
words, reduced motion, reduced transparency, twice the text, a sketch
of high contrast), and its contrast measured, they asked further:

- The button that closes looks out of place on "About" and on the card
  of the keys, as it pushes what is at their left aside: "Maybe
  centralising the headers would help? The About card's header in three
  rows though, [Logo; title with version; license info]", so that the
  button sits clear at either side. "The copy button is in the way
  though. So maybe find a different/better position for it?"
- The line at the foot of the cards, "Escape, or a click outside, puts
  it away": "use `kbd` for the key unless it's 'Words' setting".
- On the launcher, "the modes selection followed by the legend seems
  crowded. Should we consider moving modes selection to the top? Or make
  it a separate thing that only appears on hover like macOS does?" Of
  the two, the second was chosen: the modes float over the launcher, on
  glass of their own.

What exists, and what the mockups measured, on 30 November 2026:

- **The headings** of the launcher's sections (Top hit, Programs) are
  as tall as a row of 24 and at the size of the body, evenly spaced, and
  read as a dim row rather than as the head of what follows.
- **The row lit** is filled with the accent, its words in `--on-accent`.
  A program's icon of its own colours stands on it badly, an orange icon
  on cyan above all, and its description loses being dim.
- **Nothing says what the keys do** but the guide; the top hit is
  outlined as what Enter takes, and that the outline means that is not
  said.
- **The modes** are a row at the foot under a hairline, shown while the
  pointer is over the empty launcher, and reached by the keyboard by
  Down past the last row. A line of what the keys do would be at the
  foot too, and the two would take turns in one place under the pointer.
- **The cards** have the overview's button that closes, a disc ringed in
  red, on their top left corner while the pointer is on them, and not
  otherwise. "About"'s Copy is at its head, at the right, by the foot
  of the mark. The welcome card has no such button: Skip, at its foot,
  closes it, keeping what was chosen; and its steps are dots between Back
  and Next, the one shown in the accent and the rest in `--border`.
- **Measured** as WCAG 2 and DESIGN.md do, over a middle grey and over
  the worst behind the glass:
  - Dim text on the tint of the accent is 3.1 to 4.4 to 1: under 4.5.
  - A ring of the accent against a tint of it at 20%, `--accent-tint`
    today, is 2.77 to 1 with the blue accent over a white window in the
    dark scheme, and under 3 with purple. At 12% the least of every
    accent in both schemes is 3.10, and text on it 6.8.
  - The red of `--close` is 2.3 to 2.6 to 1 on the cream glass; the
    light scheme's `--danger` is 4.2 and 4.8, and cream on it 5.4.
  - The welcome card's dots in `--border` are well under 3 to 1 on the
    glass; even `--border-strong` is 2.7 over the worst, and
    `--text-dim` 4.5.
  - A row of the launcher is 56 high whatever its text, so at twice the
    text its words are cut.

## Decision

**The launcher keeps its shape and its ways, with smaller headings with
room above them, a lit row tinted and ringed, the key of Enter on what
it takes, a line at its foot of what the keys do, and its modes on glass
of their own over it; the cards have their heads centred, the button
that closes in their top corner always, and a key in a sentence drawn as
a key.**

### One heading for a section, everywhere

A section's heading, in the launcher and on the cards (This computer,
Workspaces), is drawn by one rule of the built-in theme: the caption's
size, 9pt, at 600, in `--text-dim`, with 16 above it and 4 below, so that
it belongs to what follows; the first in a list has 4 above. Each keeps
its own part of the theme, so that a theme may change one alone. Nothing
is set in capitals, as DESIGN.md has it, and nothing is spaced out,
which the theme cannot say.

### The launcher

- **The row lit**, by the arrows or the pointer, has `--accent-tint`
  behind it and a ring of the accent 2 wide inside its edge; its name
  and its description are in `--text`, as dim is under 4.5 on the tint.
  A program's icon keeps its colours. A tile of the grid is lit the same.
  The ground still slides from one to the next.
- **`--accent-tint` is 12% of the accent**, not 20%, so that the ring
  stands at 3 to 1 against it with every accent that comes with omorfos,
  in both schemes, over anything. It is fainter wherever else it is
  used: a menu's row while it is pressed, and a mode under the pointer.
- **The key of Enter** is drawn at the end of the row that Enter will
  take, as a key is drawn on the card of the keys: the top hit while
  the field has the keyboard, the row lit once one is. The top hit is
  outlined while nothing is lit, as now, and not once something else
  is. A tile has no room for it; the line at the foot says it.
- **The line at the foot** says what the keys do, under a hairline:
  Enter and what it will do to what it takes (open, run, copy the
  answer, show all, go to the mode), the arrows that move, and Escape
  and what it will do (clear what is typed, go back to everything, or
  close). It changes as what is lit and what is typed change, in place,
  without moving. At its right, in the same dim caption, how many were
  found, or how many there are in a mode with nothing typed. It is shown
  whenever something is listed, or nothing matches; with nothing typed
  in the mode that finds everything, the launcher is the field alone, as
  now. Each of its words is a message (ADR 79) with the key in it, so
  that a language puts the key where it goes.
- **The modes** are on glass of their own, a bar with round ends, 8
  over the launcher's top, which does not move for them: a surface of
  their own, on the launcher's screen, which the compositor gives its
  glass, its shadow and its coming and going as it gives every part
  named for one. They come, fading, once the pointer moves over the
  launcher or over them, whatever is typed, and not for a pointer that
  was only resting where the launcher opened, as a row is not lit by
  one (#180, finding 20); and go 300 ms after it leaves the two, so that
  it can cross the room between them, a pointer that stays in that room
  losing them then; and while the keyboard is on them. Each keeps its
  sign, its name and its digit; the one shown is lit, and the one the
  keyboard is on has a ring. **Up from the field** takes the keyboard to
  them, and Left and Right walk them, Enter goes to one keeping what is
  typed, and Down, Escape or typing go back to the field; Up held stops
  at the field, as Down held stops at the last row. Down past the last
  row no longer goes to them; it stays on the last. While the keyboard
  is on them the line at the foot says Enter, Go to mode; the arrows,
  Move; Escape, Back. On a screen with no room above the launcher for
  them, they are not shown and Up does nothing; `Super` with a digit is
  as it was, there and everywhere.

### The cards

- **Their heads are centred.** "About" has three lines: the mark; the
  name with the version beside it; and the licence under them. The card
  of the keys has its heading alone; each of the welcome card's steps
  has its heading centred, as its first step's greeting already is.
  What follows the head is laid out as it is, a list read
  from the left. The welcome card gets the button that closes too, the
  same on the three cards, doing what Skip does; Skip stays where it is.
- **The button that closes** is in the card's top corner, on the side a
  titlebar's is, as `appearance.buttons` says (ADR 107), on the welcome
  card as on the other two, and moved as that changes; inside the curve of the corner and clear of the head
  whatever its width, the same on the three. It is a titlebar's button,
  a bead 16 across with its cross, in 32 to hit, **always shown**,
  cross and all: it is the card's only such button, with none beside it
  to be read with. It is `--close` in the dark scheme and `--danger` in
  the light, its cross in `--background`, so that both are seen at 3 to
  1 or more on the glass. The keyboard reaches it by Tab, with a ring.
  It is one part of the theme, `dialog.about > button.close`, which the
  welcome card borrows until it has parts of its own (ADR 110); it does
  not change under the pointer, whose hand says it can be pressed,
  though a theme may give it `:hover`.
- **"About"'s Copy** stands at the right of the heading of what it
  copies, This computer, as a small button of the same words; it still
  says, with a tick, that it has copied. That heading is the first of
  the list, and Copy scrolls with it, pressed only while it is in sight;
  Tab onto it brings it back.
- **The line at the foot** of "About" and of the card of the keys draws
  a key as a key with
  `appearance.key_names: signs`, "[Esc], or a click outside, puts it
  away", and writes it as a word with `words`, "Escape, or a click
  outside, puts it away", as it is today. It is a message with the key
  in it. This is the rule for a key in any sentence the desktop writes,
  the launcher's line at its foot among them; a list of keys, as on the
  card of the keys, draws each in a box with either setting, as ADR 120
  has it. It is a part of its own, `dialog.about > legend`, and its key
  `dialog.about > legend > kbd`.
- **The welcome card's steps** are dots ringed in `--text-dim`, the one
  shown wider and filled with the accent, the ones done filled in dim:
  the step is said by the shape as well as the colour, and every dot is
  seen at 3 to 1. They are no part of the theme: they take the dim
  text's colour and the accent, and their sizes are the card's own.
- **Tab** walks what can be pressed on a card, and stays on it: the
  button that closes, Copy, a list that scrolls, the welcome card's
  buttons. On "About" and the card of the keys the keyboard is on
  nothing as the card opens, and nothing is ringed until Tab is pressed,
  as a ring is shown only once the keyboard is used (DESIGN.md); the
  first Tab goes to the button that closes, Shift+Tab goes back, and a
  list has the keyboard by a ring of its own part, `dialog.about >
  list`.

### For all of them

- **A row, a field and a button are as tall as their text needs, and
  no less than the theme says**, so that twice the text makes them
  taller rather than cutting it.
- **What a screen reader is to be told**, once the desktop's parts are
  told to one (ACCESSIBILITY.md, "What is not there yet"): the launcher's
  field as a box that lists, its sections as groups named by their
  headings, a row by its name and description, its kind and where it is
  in its section; how many were found, a moment after typing stops; a
  key by its name, never by its sign; and a card as a dialog by its
  heading. The mockup used these, and nothing built now may stand in
  their way.
- **Every new piece is a part of the theme**, named in the tree (ADR
  110), with its rule in the built-in theme: the line at the foot and
  its keys, the key of Enter on a row, a card's section heading, and
  the button that closes a card.

## Alternatives

- **The modes at the top of the launcher, under the field.** Near the
  field and the mode's sign, but they would push what is found down as
  the pointer came over, or take room all the time.
- **The modes beside the field as signs alone**, as macOS shows them.
  Little room taken, but a sign without its name is told only by a
  tooltip, which needs the pointer to rest, and the digits would go.
- **The modes and the line taking turns at the foot**, as the mockup
  had them first: the place under the pointer would change what it says
  as the pointer came over it, the crowding that was asked to go.
- **The lit row kept in the accent**, as now: seen from across the room,
  as a menu's row the keyboard is on is, but icons stand badly on it, and
  its text changes colour. The ring is seen from across the room too.
- **A bar of the accent at the lit row's left**, as the launcher's
  mockup drew it: needs rows of small corners, as a bar meets the round
  end of a pill badly, and a border on one side, which the theme cannot
  draw.
- **`--accent-tint` kept at 20%, and the ring measured against the glass
  alone.** WCAG asks a ring to stand apart from what is next to it, and
  the tint is next to it.
- **The button that closes at the right, or at a side set in the
  configuration**, as the cards' mockup offered: omorfos's titlebars have
  theirs at the left (ADR 97), and a setting for the cards alone is not
  worth having. If the titlebar's side becomes a setting, the cards
  follow it.
- **Copy in the card's foot**, at its right, where the welcome card has
  its buttons: the same everywhere, but it would not say what it copies.

## Consequences

- The built-in theme changes for the launcher and the cards, and with it
  the copy in the guide and the tests on pixels; a theme of the user's
  that styled the lit row or the modes' row looks different. The
  `--accent-tint` of an accent of one's own is fainter too.
- New messages to translate: the line at the foot's words and its
  count, and the line under a card with a key in it.
- The modes' glass is a surface of its own over the launcher's top,
  named for `launcher > modes`, which comes and goes as it is shown; the
  launcher's own surface does not grow for it. A click in the room
  between the two, or beside the modes, closes the launcher as a click
  beside it does now.
- ADR 109's "the row of modes is at the bottom, under a hairline" and
  "Down past the last result ... takes it there" are replaced by this;
  ADR 120's "the same button that closes it on its top corner" is now
  the titlebar's bead, always shown.
- The titlebar's own button that closes is `--close` on cream as well,
  at the same 2.3 to 1, with an edge of navy at 14%. It is not changed
  here, and is put on the roadmap to look at with high contrast.

## The parts, in order

Each a commit that can be seen and tried alone, as DESIGN.md asks:

1. Rows, fields and buttons as tall as their text needs, and no less
   than the theme says.
2. The one heading for a section.
3. The lit row tinted and ringed, `--accent-tint` at 12%, and the key of
   Enter on what it takes.
4. The line at the foot of the launcher, and a key in a sentence drawn
   as the setting says.
5. The modes on glass of their own over the launcher, and Up from the
   field.
6. The cards: their heads centred, the button that closes, Copy on its
   heading, the line at their foot, the welcome card's steps, and Tab.

Left to the builder: how the theme says the ring inside the edge, and
the words of each message.

Settled with the maintainer on 30 November 2026, as the fifth step was
planned: the modes a surface of their own; 300 ms for the pointer to
cross from the launcher to them; no modes on a screen with no room for
them over the launcher; Up held stopping at the field; the modes shown
for a pointer only once it moves; and the line at the foot's words for
the modes.

Settled with the maintainer on 30 November 2026, as the sixth step was
planned: the button that closes on the side `appearance.buttons` says,
on all three cards; one part for it, which the welcome card borrows; the
line at the foot a part of its own, its words "[Esc], or a click
outside, puts it away"; Copy scrolling with its heading; the keyboard on
nothing as a card opens; every step's heading centred on the welcome
card; and the dots no part of the theme.

## Addendum: after the six steps

Asked by the maintainer on 1 December 2026, from the six steps as built,
and settled then:

- **A card's list is set apart from its head and its foot** by 16, where
  it was 12, so that what scrolls does not run up against either.
- **A list that scrolls is shaded at an edge past which there is more**:
  at its top once it has been scrolled, the shade growing with each unit
  scrolled until it is whole after 24; at its foot while there is more
  below, shrinking over the last 24. It is drawn from how far the list is
  scrolled, so it seems to come and go without being an animation, and is
  the same with `reduce_motion`. Its colour and depth are a part of the
  theme of their own.
- **"About" keeps This computer still, and lists what is someone else's
  in a box of its own that scrolls**, which Tab reaches, where the screen
  leaves that box room for four lines at least; where it does not, as on
  a screen of 540 units or with text twice the size, the whole of what
  "About" lists scrolls as one, as before. Only one thing on the card
  scrolls at a time, for the keyboard and a screen reader alike. As the
  maintainer's mockup of "About" has them:
  - **This computer has a row for each kind of thing**, what there is of
    it joined by a middle dot, as "1.1 TB · 8.6 GB", so that it is as
    tall on any computer and the box keeps its room on more screens;
    each thing's name at the left, what it is at the right, in a font of
    fixed width, a hairline between rows.
  - **The box is set into the card**, rounded and a little darker than
    its glass, or in the light scheme a little lighter, as dim words on
    its cream are read at 4.5 to 1 on no darker a ground; each credit has its licence at the right of its name, and
    whose it is under them, dim, as `CREDITS.md` says it, which the
    mockup left out and is kept so that the card credits as much as the
    file does.
  - **A thin scroll bar** shows where in the box one is, while the
    pointer is over the box and for a moment after it is scrolled by any
    means, so that one scrolling by the keyboard sees it too; the shades
    say at all times that there is more.
  - The version stands in a small pill beside the name; a hairline is
    over the line at the foot. Its headings in capitals are not taken
    (below).
- **From the maintainer's mockups of the card of the keys and the
  welcome card**, taken as they asked:
  - The card of the keys has what each key does at the left and its keys
    at the right, a hairline between rows, as This computer has. What
    the mockup says of recording a new
    key is left out, as nothing records one yet.
  - The welcome card has its dots in its body, under what each step
    shows, and its foot under a hairline: the line saying how it is put
    away at the left, and Skip, Back and Next at the right. The heading
    of each step is bold. Its dots keep their ring, so that a step is
    told by shape as well as colour.
  - On all three cards the line at the foot is at its left, under a
    hairline, where it was in the middle.
- **From the maintainer's mockups of the launcher**, taken as they
  asked, its accent bar at the left of the top hit, and its modes under
  the field, being ruled out above:
  - A key drawn as a key looks the same everywhere, on the launcher, the
    lines at the foot and the cards: small and quiet, a dark ground, a
    hairline round it, its name in small letters of fixed width.
  - The top hit is larger than the other rows: its icon 48 and its name
    bold.
  - The line at the foot has the keys of each thing close together, a
    faint middle dot between one thing and the next, its words lighter,
    and what is counted at its right in a font of fixed width; its
    hairline runs from edge to edge; and the cards' lines at their foot
    are spaced as it is.
  - The field shows Esc, as a key, at its right end, which clears what
    is typed and then closes the launcher.
- **The launcher's list and grid are set apart from the line at its
  foot** by more room than the line's own padding.
- The modes as buttons of their own, coming out of the launcher, are to
  be tried apart, and decided once they have been seen.

Settled with the maintainer on 1 December 2026, as the addendum was
planned:

- On a screen too short for both, the box goes before the mark: "About"
  scrolls as one with its mark until the head would leave less than a
  few lines, and then goes without its mark too.
- Esc at the end of the field is pressed by the pointer as well, as it
  is let go, doing what Escape does.
- The words of the line at the launcher's foot keep their colour, the
  faintest that is read at 4.5 to 1.
- Nothing is set in capitals: the mockups' headings in capitals read
  more slowly, as a word in capitals has no shape of its own, and the
  headings stay small and heavy as they are.
- Enter, and a click on a row, forget what was typed (ADR 122's
  addendum).

## Addendum: the modes as buttons of their own

Decided by the maintainer on 1 December 2026, from "the modes as
buttons of their own, coming out of the launcher", which the addendum
before left to be tried apart:

- **The modes come out of the launcher as buttons of their own, and the
  bar they stood on goes.** Each mode stands on glass of its own, a
  surface of its own named for `launcher > modes`, as the bar was, so
  that the compositor gives each its glass, its shadow and its coming
  and going as it gave the bar, and is not changed for them. They stand
  in a line, in the middle across, 8 over the launcher's top, where the
  bar was, 8 apart, as they are from the launcher. Each keeps its sign, its name, its
  digit and its looks; what the keyboard and the pointer do to them, Up
  from the field, the 300 ms for the pointer to cross, and a screen with
  no room for them, are as the decision has them.
- **They blossom.** They come out one after another from the middle
  outward, 40 ms apart, the last coming no more than 120 ms after the
  first, so that more modes come closer together; each fades in and grows
  from 96% over 180 ms, as anything coming onto the screen does, and
  rises 8 to its place as it does. They leave all at once, as anything
  leaving does. With two modes, the two are as near the middle as each
  other, and come together, rising side by side.
- **With `reduce_motion`, they appear all at once, in place**: nothing
  grows or rises, and they only fade, over no more than 120 ms, as
  everything does with it (ADR 71).
- **The launcher moves them by its own clock**, as it moves its size and
  its lit row, drawing again only while one of them is on its way.
- **A press in the room between two modes closes the launcher**, as a
  press beside the launcher, between it and the modes, or beside the
  modes does: there is nothing there, and the pointer crossing it keeps
  them shown for 300 ms as crossing to the launcher does.

## Addendum: the modes after trying them

Decided by the maintainer on 2 December 2026, after trying the modes as
the addendum before had them. This takes the place of its "They
blossom" and of the modes spreading from the middle, which was tried and
dropped:

- **They come out one by one, in the order they are read**, as a palm
  opens a finger at a time: from the left, and from the right where a
  language is read from the right, 70 ms apart, the gaps shrinking with
  more modes so that the last starts 170 ms after the first at most.
  Each fades in, grows from 96% and rises 8 over 180 ms, as before; two
  take about 250 ms, and any number no more than 350. Every language the
  desktop speaks today is read from the left, and nothing yet says which
  way one is read: the order is the launcher's to be told once something
  does.
- **Each mode's glass is exactly its button**: nothing of the glass round
  the button, the same curve, the hairline on the button, so that a mode
  under the pointer, and the mode shown, fill their glass. A button is 32
  high, over the 24 every target has at least (DESIGN.md).
- **The ring round the mode the keyboard is on is 2 wide inside its
  glass's edge**, as the lit row's is, as nothing outside a surface can
  be drawn on; on the mode shown, filled with the accent, it is in
  `--on-accent`, the colour written on it, so that it is seen there too,
  and Up first lands there. Both are held at 3 to 1 by the theme's tests.
- **They fold back as they go**: the last out is let go first, and each
  of the others 40 ms after the one read after it, for the compositor to
  fade each out over 120 ms, ease-in, to 98%, as it does anything that
  goes; whether they go for Escape, for the keyboard going back to the
  field, or for the pointer having left them for 300 ms. A glass folding
  back takes no pointer, so that a press where it was falls on what is
  behind, as a press beside the launcher does. With `reduce_motion` they
  are all let go at once, and only fade.
- **They do not sink as they fold.** The compositor draws a glass's blur
  and shadow at its own opacity, so the launcher cannot fade one itself
  without leaving them behind; and once let go, a surface is the
  compositor's and cannot be moved. Sinking as it fades needs the
  compositor to move a part in its `:state(closing)`, which is put on the
  roadmap; sinking first and fading after would make going slower than
  coming, which DESIGN.md does not have.
- **They do not fold back when the launcher itself closes**, at Enter, a
  click outside it or the last Escape: its surfaces all go at once, and
  the compositor fades them together. Folding them first would hold up
  what the launcher was closed to open.

## Addendum, 9 December 2026: a menu taller than its screen scrolls

What was asked, by the review of accessibility of 26 November 2026,
finding 10 (#380): "a menu taller than its screen scrolls, with a sign
that there is more". At a scale of 2 on a screen of 1366 by 768, 683 by
384 units, the root menu needs 436: its last rows were below the screen,
though the arrows still went to them.

What others do: GTK, Qt and macOS each make a menu taller than the screen
as tall as the screen; macOS and GTK put an arrow at the edge past which
there is more, which scrolls while the pointer is on it, and the wheel
scrolls it too. What is agreed across them is that the menu is no taller
than the screen, that the wheel scrolls it, and that the keyboard brings
the row it goes to onto it.

Decided:

- **A panel of a menu is no taller than the area it is opened in**, its
  rows scrolling in it where they are taller; a submenu too.
- **The keys bring the row they go to onto it**, by as little as they
  must, round from the last row to the first as from the first to the
  last; **the wheel over a panel scrolls it**, a touchpad's small turns
  kept until they come to a unit, and the row under the pointer is then
  the one scrolled to it. A part of a row scrolled under the panel's
  padding is not pressed there.
- **Scrolling a panel closes the submenus opened from it**, which stood
  beside a row that has moved; the row under the pointer opens its own
  again, beside where it is now.
- **It looks as a card's list does**: a shade at an edge past which there
  are more rows, as far as it is scrolled from each, and a thin bar at its
  right that says where in them one is, each a part of the theme of its
  own, `menu > shade` and `menu > scrollbar`. The bar is there whenever
  the panel scrolls, where a card's comes only while the pointer is over
  its list: a menu is open only while it is being used.
- **No arrows at its edges that scroll while pointed at**: the wheel and
  the keyboard reach every row, and an arrow taking a row's room would
  be a second sign of what the shade says.

Left for later: the bar is not dragged or pressed, as a card's is.
