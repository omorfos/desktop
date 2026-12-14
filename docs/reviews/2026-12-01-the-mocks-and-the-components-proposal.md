# The mocks of the dock, the lock and login, and the apps, and the COMPONENTS.md proposal

A review of 1 December 2026, of design material the maintainer brought
before any of it is built: four mocks (a dock; the lock screen and a
login greeter; Files, Settings, Tasks and an on-screen keyboard as apps
of the desktop), fifteen screenshots of them, and a proposed
`docs/COMPONENTS.md` of the patterns the parts would behave by, with
amendments to [DESIGN.md](../DESIGN.md) and
[ACCESSIBILITY.md](../ACCESSIBILITY.md). It asks what of them omorfos
already has, what they would change, what they would make hard to use,
and what of them should be written down, and where.

The mocks are an influence and an inspiration, not the way: they give a
rough idea of how a part could look, and what is built from them is to
be better, made as omorfos needs it, with its usability and
accessibility. So the findings below are not faults of the mocks to be
mended in them, but what a part made from them is to answer: where a
finding says "the mock does", read "a part built as drawn would".

Each finding is written so that it can be taken up on its own: where it
is, how it was shown, what to change, and the test to write first where
there is code to test. Nothing was built, run in a browser or heard
through a screen reader, and nothing in the repository was changed by
the review.

## What was asked, and of whom

Three reviewers, at once, each read-only:

- **Experience**
  ([`.agents/agents/review-experience.md`](../../.agents/agents/review-experience.md)),
  for accessibility, WCAG 2.2 at AA as DESIGN.md reads it, of what the
  mocks would make and of the rules the proposal would set: keyboard
  reach, focus, contrast in both schemes (computed from the mocks' own
  colours), colour as the only sign, motion, the screen reader, text at
  twice its size, and the lock screen and the greeter.
- **Docs**
  ([`.agents/agents/review-docs.md`](../../.agents/agents/review-docs.md)),
  the proposal against DESIGN.md, BRAND.md, ACCESSIBILITY.md, the ADRs,
  the guide, the schemas and the code: rule by rule, whether it agrees,
  repeats, contradicts or adds, and what the document should be if it is
  taken up.
- **Components**
  ([`.agents/agents/review-components.md`](../../.agents/agents/review-components.md)),
  each mock against what is built and planned, and the patterns that
  recur across them, against what `omorfos-ui`, `omorfos-shell` and the
  theme already share.

Already known, and not found again: the open findings of the earlier
reviews in this folder, and the roadmap's open items.

The findings that rest on what the code or the documents say were
checked against them before they were written here: the name of the
setting of a titlebar's buttons, the default of `key_names`, `STILL`,
what `--text-faint` is for, "Nothing is set in capitals", and which ring
ACCESSIBILITY.md leaves to high contrast.

## In short

Each piece the mocks show is built already or on the roadmap: the dock
at stage 5, the greeter at stage 8, and Files, Settings, Tasks and the
on-screen keyboard at stage 7. How some of them are drawn goes against
what omorfos decided (findings 10, 15 and 16). What needs changing is
mostly in the mocks and the proposal, not in what is built.

Three findings are high: the apps put their own controls in the
titlebar, which the frame does not allow, and which omorfos had
decided both ways (1), decided since by ADR 128;
"End task" is a button armed for 4 seconds that a double click fires
(2); and in Files and Tasks nothing can be chosen from the keyboard (3).

The proposal, though it says DESIGN.md wins where they disagree,
contradicts DESIGN.md and the ADRs in many places: the names of a
setting and of three colours that do not exist, a colour for text that
is not for reading, sizes and timings of the mocks rather than of the
design, the close button and headings ADR 123 decided against (5 to 9).
Where it does not contradict, much of it is already true, and a little
of it is new and good.

The recommendation on what to write down is at the end: not a new
COMPONENTS.md, but what is sound folded into DESIGN.md now, and what
is new for the dock and the apps decided in their ADRs when their stages
are taken up.

## Findings

### 1. The apps put their own search and controls in the titlebar, which the frame does not allow

Rank: high. Shown: by reading. Decided by
[ADR 128](../adr/0128-a-programs-controls-stand-in-the-titlebar-the-compositor-draws.md), the same day.

Every app mock draws a header bar as its titlebar: back, forward, a
search field, a menu of views (`app-suite.html`, Files, Settings and
Tasks). ADR 34 has every application with the same titlebar as every
other window; DESIGN.md has a title alone in its middle; and a program
that draws its own titlebar gets no frame and cannot be a tab (ADR 97).
Built as drawn, an app either loses the frame and tabs, or needs a way
to put a program's controls in the compositor's titlebar. And omorfos
had decided it both ways: ADR 34 with the compositor's titlebar, ADR 97
and 98 with each program drawing its own. The proposal's window anatomy (§4) and its amendment
naming "the centre seat" as the search field's take that for granted.

To change: decide it in an ADR before Settings, the first app with a
search field: the controls in the content under the titlebar, which the
mocks survive with their search a row lower, or a protocol for a
titlebar's middle.

### 2. "End task" is armed for 4 seconds, and a double click ends the task

Rank: high. Shown: by reading. All three reviewers found it.

The proposal's §9 and the Tasks mock end a task, close unsaved work or
power off by a second press of a button its first press arms, which
disarms after 4 seconds of doing nothing.

- A double click, a tremor or a key that bounces fires it with no pause
  between, which ADR 111 guards a question's buttons against.
- The 4 seconds cannot be turned off, set or put off, against ADR 112
  and WCAG 2.2.1: whoever uses a switch, a screen reader or the
  on-screen keyboard may never manage the second press.
- Nothing announces that it is armed; the mock's timer is never cleared,
  so one arming can disarm the next; and the button, disabled once the
  task has ended, takes the focus with it.
- Powering off is already asked by a question (ADR 88, 111, 112) and on
  the lock screen by Cancel and a confirm (ADR 53), and the compositor
  cannot know of a window's unsaved text: §9 would be a second way of
  asking beside the one ADR 92 made.

To change: in the proposal, drop the arm-in-place; ending a task asks in
`omorfos_ui::question`, as leaving does, decided in the ADR for Tasks.
Test first, once Tasks is built: a double click on End task leaves the
process running.

### 3. In Files and Tasks nothing can be chosen from the keyboard, and the view menu does not take it

Rank: high. Shown: by reading.

Files' tiles and rows and Tasks' rows are pointed at only: no stop of
Tab, no role (`app-suite.html:433, 440, 622`), and End task stays off
until a row is clicked. The view menu opens without the focus, has no
arrows and no Escape, closes only on a click beside it, and holds a
slider a screen reader's menu skips. Editing the path opens only on a
click in empty space. From the keyboard no file can be opened and no
task ended (WCAG 2.1.1). The proposal promises reach (§10) but its lists
and menus (§6) never say how the keyboard goes through them.

To change: in the mocks, one stop of Tab for a list or grid, walked by
the arrows, Enter to open, a menu that takes the focus and gives it
back on Escape, the slider out of it. In what is written: a list or
grid is one stop of Tab walked by the arrows, as the launcher's is.
Test first, once built: from the keyboard alone, end `nvim`.

### 4. The greeter's on-screen keyboard cannot type most passwords

Rank: low, as the mock's keyboard only gives an idea of its look, and a
real one will have the layout in use and every key. Shown: by reading.

The greeter's keyboard is digits and lowercase letters, with no Shift,
no symbols and no space (`lock-login.html:585-587`); the apps' has Shift
and three signs, and its Enter and Super do nothing. The roadmap has the
on-screen keyboard as the only way to type a secret without a keyboard
on the lock and login screens: with this one, whoever needs it cannot
type a password with a capital, a sign or a space.

What the real one is to have, written down so that it is not missed:
on the lock and login screens, the layout in use, a layer of signs,
Shift that can be held or locked, space, and an Enter that submits. Test first, once built: a password `Aa1!` typed on
its keys alone unlocks.

### 5. The proposal names a setting and three colours that do not exist, and reverses a default

Rank: medium (high for the document as drafted). Shown: by reading.

- `appearance.close_side` (§7, and the Settings mock) is
  `appearance.buttons` (ADR 107); `config.yaml` refuses the other name.
- `appearance.key_names` defaults to `signs`, words being what is
  chosen; the proposal has it the other way round.
- `--chip-bg`, `--edge-faint` and `--tile` are no colours or sizes of
  the theme: `--surface-raised`, `--edge`, and the launcher's grid
  item's `min-width` are what there is.

To change: the names and the default as the code has them, before any
of the proposal is written into the tree.

### 6. The proposal draws what is read, and what says a state, in colours too faint for it

Rank: medium. Shown: by computing and reading. Two reviewers found it.

- `--text-faint` for the search field's caption and glass, the close
  button at rest, the foot's hint and a running program's mark: it is
  "only there to fill, never to be read" (DESIGN.md), 4.0:1 on the dark
  surface, under 3:1 in the light, under 2:1 on glass at its worst. The
  launcher's caption and the cards' feet use `--text-dim` for this.
- `--border-strong` for the dock's dot on glass: 2.7:1 at worst, under
  the 3:1 a mark without words needs, which is why the welcome card's
  dots are `--text-dim` (ADR 123).
- A chosen row marked by a wash, or a wash and `--edge`: neither reaches
  3:1, which is why the launcher's lit row has a ring of the accent
  (ADR 123). The same holds of the Settings mock's chosen segment and its
  switch's track, each about 1.2:1.

To change: `--text-dim` for what is read or marks a state, and a mark
of 3:1 on what is chosen. The theme's test of contrast already holds
every part to this.

### 7. The proposal's icons and motion are the mocks', not the design's

Rank: medium. Shown: by reading. Two reviewers found it.

- Signs at lines 2 wide and sizes of 13, 14, 15, 16 and 34: DESIGN.md
  draws them at 16 with lines 1.5 wide, on a grid of 4 (`omorfos-icons`
  holds them to it), and the code uses 12, 14 and 16.
- Motion of 140, 200 and 110 ms on a curve of its own, and
  `reduce_motion` as a fade of 100 ms: DESIGN.md and the theme have 120
  for a state, 180 and 220 to come, 120 and 140 to go, 240 and 320 to
  glide and slide; `Theme::still` holds fades to `STILL`, 120 ms, keeps
  every part its size, and makes what slides or grows do so at once.
  The proposal does not say that a field growing or a sidebar folding
  stops under `reduce_motion`; the mocks drop every transition instead.

To change: drop both tables from the proposal; a new movement, as a
sidebar folding, goes into DESIGN.md's table when the part that needs it
is built, at once under `reduce_motion`.

### 8. The proposal's cards and lists are those ADR 123 decided against

Rank: medium. Shown: by reading. Two reviewers found it.

A faint close sign with a target of 24 and a wash on hover, where the
cards have the titlebar's bead, always shown, in a box of 32; headings
in spaced capitals, where nothing is set in capitals; and a scrolling
panel always, where "About" scrolls its credits in a box only where the
screen has the room. The cards are built as ADR 123 and ADR 126 say,
and those are right.

### 9. The proposal's two amendments of the accent and of ACCESSIBILITY.md misread what is there

Rank: low. Shown: by reading.

- "The accent is also the colour of the armed state and of the caret":
  every field draws its caret in `--text`, and the proposal's own §9 and
  the mock draw the armed state in red. The accent is also more than
  attention: a question's default button, the selection, today in the
  calendar, the menu's row the keyboard is on, the meter.
- "Promote the accent focus ring to the default": it is the default
  inside the desktop's own parts already (DESIGN.md, Focus). What
  ACCESSIBILITY.md leaves to high contrast is a ring round a whole
  window with focus.

### 10. The lock screen mock shows what a locked screen must not, and moves by itself

Rank: medium. Shown: by reading and computing. Two reviewers found it.

The sleeping lock screen shows a notification's text and lets it be
dismissed, the network's name, the battery, an accessibility button and
power (`lock-login.html`), where ADR 52 has the time alone until a key
or a press, and ADR 53 keeps power from the sleeping screen and keeps
the locker free of D-Bus, which the network and the battery need.
Whoever is at the machine can read the notification without unlocking.
Its hint, the only words that say how to wake it, breathes down to about
3.2:1, and a picture spins: both loop, against DESIGN.md.

To change: keep `omorfos-lock` as it is built. The date under the
clock is small and safe; a hint, if wanted, does not move.
Notifications on the lock screen, and the chips, are each a decision of
their own first, as is the accessibility menu (see 14).
Test first, for the date: the lock screen's clock has a second line
under it.

### 11. The mocks teach keys the desktop does not bind

Rank: medium. Shown: by reading.

Settings' page of keys and the dock's tooltip name Super+/ for the
launcher, Super+Shift+L to lock and Super+Shift+E to log out; ADR 125
and `keys.rs` bind Super+Space, Super+L and Super+Shift+Q. A page built
from the mock would teach keys that do nothing.

To change: Settings' keys read `keys.yaml` as the card of the keys does
(ADR 120), with no chord of their own. Test first, once built: the
chords on the page are those `keys.rs` binds.

### 12. Errors, live lists and folded sidebars in the mocks hide things from the keyboard and the screen reader

Rank: medium. Shown: by reading.

- A wrong password's words are cleared as Enter is let go, so they show
  only while it is held, and under `reduce_motion`, with the shake
  stopped, not at all; Caps Lock is announced after every key.
- Tasks re-sorts its rows every second and builds them again, so a row
  can move between aiming and pressing, and the keyboard's place and a
  screen reader's are lost each second (WCAG 2.2.2).
- A folded sidebar's entries stay stops of Tab, invisible.

To change, as rules for what is built: an error stays until the person
acts on it; an announcement is made on a change, never on every key; a
live list never moves a row under the pointer or the focus, can be
paused, and keeps the focus as it updates; what is folded away is no
stop of Tab. (Read again on 8 December 2026: a folded sidebar is no
hidden stop, as it comes in over the content as Tab reaches it; and
since 11 December 2026, as it is folded to a strip of its signs, which
never goes out of sight; see DESIGN.md, "A folded sidebar", and ADR
138.)

### 13. The ghost search is hard to find at rest, and cut at twice the size

Rank: medium. Shown: by computing and reading.

At rest the field is a glass of 13 and a caption in `--text-faint`,
under 3:1 in the light scheme (WCAG 1.4.11); its accessible name is not
its caption; and since the titlebar never grows a second row (§4), at
twice the size its caption can only be cut. The launcher's field, built,
keeps its caption while focused and has the Escape the proposal asks
for; what is new is the field with no box.

To change: at rest a sign of 3:1, its name its caption, and what does
not fit at the person's size goes into a menu or a row below, never cut;
decided with finding 1.

### 14. The greeter promises what it cannot do, and shows who uses the machine

Rank: low (the privacy of it, medium). Shown: by reading. Two reviewers
found it.

- It shows the users and when each last logged in, before anyone has,
  which tells whoever is at the screen whom to aim at; showing the
  password (its eye) is decided nowhere.
- "Same settings as `appearance.*`": the greeter runs as a user of its
  own and reads `/etc`, not anyone's home; and a lock screen that writes
  the user's settings would write them without a password.
- "Nothing was locked out": untrue where `pam_faillock` counts attempts.
- "Ctrl+Alt+L, back to the lock": a greeter has no lock; and the mock's
  code takes Ctrl+Alt+Left.
- The screen reader is offered only as an entry in a menu the person who
  needs it cannot see; the key that starts it (Super+Alt+S on the
  roadmap) is not said to work before login.

To change: correct the mock's words before the greeter is designed, and
decide in its ADR what it shows of the users, the key for the screen
reader before login, and that it changes nothing of anyone's settings.

### 15. The dock names its programs by a letter, says their state to no one, bounces, and spends the accent on what is hidden

Rank: medium. Shown: by reading. Two reviewers found it.

- A tile's only text is its mark ("f", ">_"); its name is in a CSS
  `::after`; its tooltip shows on hover but not on focus, and has no
  Escape; and running, focused or minimised is told by a mark of 5 px
  alone.
- It bounces, which DESIGN.md forbids, magnifies with no regard for
  `reduce_motion`, and moves to the top, where the bar is.
- A minimised program's mark is a hollow ring of the accent, the colour
  the proposal's own §1 keeps for attention.
- Its tooltip waits 250 ms where omorfos's wait 500 (ADR 87), and its
  launcher tile opens a launcher of its own, where there is one
  launcher (ADR 109).

To change, in the dock's ADR: the state in the tile's name, a mark of 7
or more, a minimised mark neutral and told by its shape, no bounce,
magnifying and its place open questions, its tooltip omorfos's, and its
launcher tile performing `ShowLauncher`.

### 16. The on-screen keyboard is drawn as a window that takes the focus

Rank: medium. Shown: by reading.

The apps' keyboard has a titlebar and a close button, as a window would,
where ADR 98 has it a layer surface that never takes the keyboard,
typing through the virtual keyboard's protocol: built as drawn, it
would take the focus from the field it types into. It has a Super key,
and under ADR 125 Super is the desktop's: whether a virtual keyboard's
Super runs the desktop's bindings, as Super+L, is not decided.

To change: no titlebar; a layer surface; the question of Super settled
in the ADR for its role.

### 17. What the dock and the apps need is built twice, or held where they cannot reach it

Rank: medium. Shown: by reading.

- **The line at the foot:** `omorfos_ui::legend` holds one key in words;
  the launcher draws its own, with several keys, signs, dots and a
  count. The dock's launcher, the greeter, Tasks and every app's foot
  would copy one or make a third.
- **Menus:** a menu's row is drawn only by the compositor
  (`crates/omorfos/src/paint.rs`); `omorfos-shell` places a popover but
  has no rows; the dock's menu and the apps' would be a second.
- **What Settings offers:** the choosers of scheme, wallpaper and
  applications are the welcome card's, inside the compositor, and the
  reading of the machine is "About"'s; Settings stands alone (ADR 98)
  and cannot reach either.

To change: grow `legend` to hold the launcher's line, and draw the
launcher's foot with it; move the menu row into `omorfos-ui`; lift the
choosers' model and the reading of the machine into crates Settings can
depend on. Each before the first program that would need it; none
changes what a user sees. Test first: the launcher's and the menus'
pixel tests, unchanged after each move.

### 18. In the apps' light scheme, red stays the dark scheme's

Rank: low. Shown: by computing.

The apps mock's light scheme leaves `--danger` as the dark one's, so
End task and its armed state are 2.98:1 on cream. The lock mock has the
light red; copy it.

### 19. DESIGN.md still says a chosen row is the accent

Rank: low. Shown: by reading. Two reviewers found it.

DESIGN.md, Focus: "A row that is chosen, or that the keyboard is on, is
the accent with `--on-accent`". That is so of a menu's row; the
launcher's lit row has, since ADR 123, the accent's tint and a ring of
the accent. To change: say both.

## Looked at and sound

- The battery shows its figure beside its colour; the dock's focused
  program is a dash, not a dot, so it differs by shape; the Tasks graphs
  each have a label and a figure.
- Targets: dock tiles, buttons, the greeter's arrows and the
  keyboard's keys are all at least 24, most well over.
- The accent and the text on it, in both schemes.
- The greeter's arrows, its eye button and its field are named, and its
  accessibility menu walks with the arrows and closes on Escape.
- `reduce_transparency` makes the glass solid in all three mocks.
- The six accents of the Settings mock are DESIGN.md's.
- Presses act as they are let go (ADR 113), and the lock wakes on a key
  without typing it (ADR 52).
- The proposal's placeholder that stays until the first character, its
  Escape that empties a search then gives the key back, its figures in
  a font of fixed width at the right, and its "Nothing matches." are
  what the launcher and the cards already do.
- Default applications are read by one reader, so Settings, the menu
  and the welcome card cannot disagree (ADR 106).

## Not looked at

- The mocks running in a browser, zoomed to 200% or 400%, in a real
  screen reader, or right to left.
- Contrast over the worst ground for each new part, beyond the pairs of
  colours computed; glass over the worst ground is a known finding.
- Lucide's signs at 13 and 14 against their grounds.
- Some screenshots were read only through the HTML they were taken of.

## What to write down, and where

The proposal would add `docs/COMPONENTS.md` beside DESIGN.md. It should
not: DESIGN.md already says what a part looks like and the rules it is
drawn by, with its focus, movement, icons, questions and the way a part
is redesigned, and the ADRs are where a part's decisions are argued.
A second file of colour rules, tables and a checklist would be two
places saying one thing, and, as findings 5 to 9 show, already
disagreeing.

What is sound and true of every part now goes into DESIGN.md:

- **Escape, as one rule:** it undoes the innermost thing first, a
  tooltip, a menu, a search's words, a mode, then the card or launcher;
  and whatever takes the keyboard gives it back by Escape alone.
- **A field's caption** stays while it has the focus until the first
  character, and comes back as it is emptied; it is `--text-dim`.
- **Lists:** labels at the left, figures at the right in the font of
  fixed width, rows under hairlines, headings small and heavy and never
  in capitals; a list or grid is one stop of Tab walked by the arrows;
  emptiness said in words; a live list never moves a row under the
  pointer or the focus.
- **Cards,** as built: the head in the middle, the bead in its corner,
  the body, the foot's line and its buttons, centred in the foot.
- **Errors and announcements:** an error stays until the person acts;
  an announcement is made on a change, not on every key.
- **A fourteenth question** for a new part: do its emptiness, its
  failure and its overflow each have words?
- **The correction of finding 19.**

What is new and belongs to a stage goes into that stage's ADR when it is
taken up, the findings above standing as what it is to answer:

- **The dock** (stage 5): finding 15.
- **The apps** (stage 7): how a program's controls stand with the
  titlebar (1), how a destructive act is asked (2), the keyboard in
  lists and menus (3), the ghost search (13), Settings' keys (11), and
  the shared parts first (17).
- **The on-screen keyboard** (stage 7): findings 4 and 16.
- **The greeter** (stage 8): finding 14, and the screen reader before
  login.
- **The lock screen:** the date now, if wanted; notifications and chips
  on it each a decision first (10).
