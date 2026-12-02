# 110. The theme names elements in a tree, as CSS does

- Status: accepted
- Date: 2026-11-26
- Takes up: [ADR 20](0020-themes-in-css.md), for selectors, and
  [ADR 105](0105-a-titlebars-buttons-in-their-window-controls.md), for
  how one part is named within another

## Context

`theme.css` names 59 parts, each flatly, its name saying what it is part
of: `launcher-mode-key`, `button-close`, `popover-day-outside`. ADR 20
chose that, with no tree, no combinators and no inheritance, and ADR 105
added one part named within another, `windowcontrols:hover button-close`.
ADR 105 weighed a tree, as GTK has its widgets, and kept the flat names,
but said that if a tree were to be taken it would be before the first
release, while a rename costs only being marked. 0.1.0 is near (#15), and
after it every rename is a breaking change (ADR 73).

The maintainer asked, on 26 November 2026 (#183), for a theme's syntax
that is simple, readable and familiar, which means names that nest
rather than a flat list:

- The same kind of thing, wherever it is, is one element: a `button` in a
  titlebar, a question, a card or a popover; an `input` in the launcher,
  the lock screen or a box that asks for a password. `button {
  border-radius: 8px; }` rounds every button there is, unless a rule for
  some of them, as `button.close` or `window > titlebar > controls >
  button`, says otherwise.
- `window > button` is a button directly in a window, and `window
  button` one anywhere in it, as CSS has them.
- Familiar to whoever has written CSS for the web, chosen over GTK's own
  names (`headerbar`, `button.titlebutton`), which most of what omorfos
  draws has none of, and which would suggest that GTK's themes work here.

Two ways of building it were weighed against the one taken (below).
Agreed with the maintainer on 26 November 2026, after a review of the
draft by one who would build it and by another of the maintainer's.

## Decision

**Everything omorfos draws is an element in a fixed tree: a type, perhaps
classes, and the element it is in. A selector names elements as CSS does,
by type, class, state and where they are, and is matched against the tree
once, as the theme is loaded.**

### The selectors

- **A type** names every element of it, anywhere: `button`, `input`,
  `item`. `*` names every element.
- **A class** names a kind of an element: `button.close`, `item.top`,
  `day.outside`, `dialog.about`. Classes are omorfos's, given in the tree;
  a theme cannot add one.
- **A state** is a pseudo-class, as today: `:focus`, `:active`, `:hover`,
  `:urgent`, `:closing`. It may be named on any element of a selector,
  not only the last: `window:focus titlebar`, `controls:hover button`.
  Each element has the states it can be in, given in the tree as each
  part's are in its documentation today; a selector naming a state that
  its element can never be in, as `panel:urgent task`, reaches nothing,
  and is an error (below).
- **`::backdrop`**, as CSS has it for a dialog, is what is behind an
  element over the whole screen while it is open: `launcher::backdrop`,
  `switcher::backdrop`, `overview::backdrop`. It has no states of its
  own and is in its element's, written as CSS writes them, before it:
  `launcher:closing::backdrop`, and `@starting-style { launcher::backdrop
  { … } }` for how it comes. It inherits nothing, as in CSS.
- **`:root`** is one element, the one every surface is in, as a
  document's root is in CSS: what is said of it, the font above all, is
  inherited by everything. Variables are declared in it alone, as today,
  and are the same on every surface; one declared in another rule is an
  error, as now.
- **Combinators**: `a b`, a `b` anywhere in an `a`, and `a > b`, a `b`
  directly in an `a`. A rule may list several selectors, `a, b`.
- **Nesting**, as CSS Nesting has it: a rule within a rule is relative to
  it, as though the outer selector and a space came before it, or the
  outer selector stood where `&` is: `launcher { modes { button { … } } }`
  is `launcher modes button`, and `button { &.close { … } &:hover { … } }`
  is `button.close` and `button:hover`. Nesting goes eight deep at most,
  so that the parser stays free of unbounded recursion (ADR 20).
- **Specificity** is CSS's, with no ids: a selector's classes and states
  counted, then its types and its `::backdrop`; `*` and the combinators
  count for nothing. Each selector of a list counts alone, as in CSS, and a
  nested rule counts as the selector it stands for once written out. Of
  two rules for the same element in the same origin, the one counting more
  wins, and then the later.
- **Nothing else**: no ids, no attributes, no `+` or `~`, no `:not()`,
  `:is()` or `:where()`, and no `:first-child` and its kin, which a fixed
  tree cannot answer (below). Each is an error, as anything not
  understood is (ADR 20).

### Origins

The built-in theme is the browser's own stylesheet, and `theme.css` the
page's: a rule of `theme.css` wins over a built-in one however specific
the built-in one is, as today. So `button { border-radius: 8px; }` in
`theme.css` rounds the close button too, though the built-in theme names
`button.close`; among the rules of one stylesheet, specificity decides,
then order. Origins are kept as an ordered list, so that a theme chosen
in the configuration can be put between the two later without changing
what either means, which is a decision of its own.

### Inheritance

`color`, and the font's properties (`font-family`, `font-size`,
`font-weight`, `font-style`), are inherited, as CSS has them: an element
no rule gives a colour has the colour of the element it is in, in the
states that element is in. Everything else, the box, its border and
padding, its background, is not.

As in CSS, a value given to an element, by either origin, wins over one
it would inherit: a description the built-in theme dims stays dim under
`launcher { color: red; }` in `theme.css`, which is said of the launcher,
and takes red only from `launcher item description { color: red; }`. So
the built-in theme says each colour and font once, on what holds them,
`:root` above all, and gives its own to an element only where it is meant
to differ, as a description is dimmer than its name: then a change at the
top reaches everything that is not meant to differ.

A state of an element further out that changes what is inherited, as
`launcher:focus { color: … }` would, counts as a state its elements are
named in, below, as though their own rules named it.

### The tree

Each part of today becomes an element at one path, and each surface's
elements are under one root. A component that more than one program draws
is the same elements wherever it is. Where it is a surface of its own, on
the screen by itself, it is at the root, with a class for whose it is;
where it is drawn within another surface, it is in that surface's
element. So the question of `omorfos-ui`,
which the lock screen, the boxes that ask for a password, the portal's
questions, the welcome card and "About" are drawn with, is a `dialog` at
the root for each of those, which stand alone, but in the lock screen,
which draws it on the `lock` that covers the screen, `lock > dialog`; and
its `input` and `button` are the same elements wherever it is.

| Today | Element, at its path |
|---|---|
| `desktop` | `desktop` |
| `tile-line` | `desktop > separator` |
| `offer` | `desktop > button.offer` |
| `window` | `window` |
| `titlebar` | `window > titlebar` |
| `tab` | `window > titlebar > tab` |
| `windowcontrols` | `window > titlebar > controls` |
| `button-close`, `-maximize`, `-minimize` | `window > titlebar > controls > button.close`, `.maximize`, `.minimize` |
| `menu` | `menu` |
| `menu-item` | `menu > item` |
| `menu-separator` | `menu > separator` |
| `menu-sign` | `menu > item > icon` |
| `menu-keys` | `menu > item > kbd` |
| `notice` | `notice` |
| `notice-heading` | `notice > heading` |
| `capture` | `capture` |
| `capture-border` | `frame.capture`, at the root, as it is round a screen, not in the mark |
| `tooltip` | `tooltip` |
| `panel` | `panel` |
| `workspace` | `panel > workspace` |
| `task` | `panel > task` |
| `clock` | `panel > clock` |
| `popover` | `popover` |
| `popover-item` | `popover > item` |
| `popover-day`, `popover-day-outside` | `popover > calendar > day`, `day.outside` |
| `launcher` | `launcher` |
| `launcher-input` | `launcher > input` |
| `launcher-heading` | `launcher > list > heading` |
| `launcher-item`, `launcher-top` | `launcher > list > item`, `item.top` |
| `launcher-description` | `launcher > list > item > description` |
| `launcher-tile` | `launcher > grid > item` |
| `launcher-modes` | `launcher > modes` |
| `launcher-mode` | `launcher > modes > button` |
| `launcher-mode-key` | `launcher > modes > button > kbd` |
| `launcher-backdrop` | `launcher::backdrop` |
| `notification` | `notification` |
| `notification-title`, `-body` | `notification > title`, `> body` |
| `notification-level` | `notification > meter` |
| (its buttons, drawn as `question-button`) | `notification > button`, alike through the built-in theme's `button`, and apart only where a theme says so |
| `question` | `dialog`, at the root, a class for whose it is: `dialog.question` the portal's, `dialog.password` the boxes that ask for a password, `dialog.welcome` the welcome card; and `lock > dialog`, the lock screen's, in the `lock` that covers the screen |
| `question-detail` | `dialog > detail` |
| `question-button` | `dialog > button` |
| `question-input` | `dialog > input` |
| `switcher` | `switcher` |
| `switcher-item`, `switcher-title` | `switcher > item`, `switcher > item > title` |
| `switcher-window` | `switcher > thumbnail` |
| `switcher-backdrop` | `switcher::backdrop` |
| `overview-window`, `overview-title` | `overview > thumbnail`, `overview > title` |
| `overview-workspace` | `overview > workspace` |
| `overview-add` | `overview > button.add` |
| `overview-backdrop` | `overview::backdrop` |
| `picker` | `picker` |
| `sealed` | `sealed` |
| `about`, `about-heading`, `about-detail`, `about-button` | `dialog.about`, at the root, and `dialog.about > heading`, `> detail`, `> button`: its button the same element as a question's, its own look, as the success colour while it has copied, from `dialog.about > button:active` |

The words are the web's where it has one for the same thing (`button`,
`input`, `kbd`, `meter`, `dialog`, `heading`, `title`, `icon`,
`separator`, `::backdrop`), and omorfos's own only for what the web has
no word for (`launcher`, `panel`, `overview`, `titlebar`). A window's
picture in the switcher and the overview is a `thumbnail`, not a
`window`, so that a rule for windows does not reach pictures of them.

A part added later joins the tree, with its path in the guide's list of
elements; what is added is a line of `promised.txt`, and what is taken
away or moved a breaking change, as for a part today (ADR 73).

### Matched once, as the theme is loaded

The tree is in the code, as the parts are today, and does not change
while omorfos runs. As a theme is loaded, each selector is matched
against each element's path, once; what comes of it, for each element,
is the rules that reach it and the states, of it and of the elements it
is in, that each needs. Its looks are worked out ahead, as today (ADR 20),
for each combination of its own states and of those states of the
elements it is in that some rule reaching it names. Most elements are
named with no state of what they are in, and have as many looks as they
have today; the titlebar's buttons, as since ADR 105, a few times that.

Only states an element can be in are counted, so what a theme can ask
for is bounded by the tree, not by how many states a selector names; and
an element whose looks would come to more than 4,096 is an error, which
says which states of which elements make them, so that no theme can make
the compositor work out more than it can hold. Drawing passes, for each
element, the states of it and of the elements it is in that it can be in.

Drawing asks for an element in its states and in the states of the
elements it is in, and gets a look, as it asks for a part today: nothing
is matched while drawing, and a theme is still shared by reference.

**A selector that reaches no element is an error**, with its line and
column, as an unknown part is today, and it names the elements nearest
to what was meant: `launcher > button` reaches nothing; there are
`launcher > modes > button`. Of the reasons it may reach nothing, the
first found, reading it from the left, is the one said: a type or class
that is in no element (`launcher field`); then a state that no element of its type
can be in (`panel:urgent task`: a panel is in no state); then a
path that is not in the tree. A typo that did nothing would be worse than
one reported (ADR 20). A selector that reaches some elements and not
others is no error: `window button` reaches the titlebar's three.

### The change

There has been no release, so the flat names go, with nothing to read
them still. The built-in theme, its copy in the guide, the guide's list
of parts, which becomes its tree of elements, the manual page and the
schemas' list of what is promised change at once, in the commit that
makes the tree, marked as breaking (ADR 73).

## Alternatives

- **A live tree, matched as it is drawn.** Each surface makes a tree of
  elements as it draws, as a browser has a document, and styles are
  matched against it, remembered by path and states. The most like the
  web, and it could answer `:first-child` and `:nth-child`. But it
  allocates and matches while drawing, against what omorfos puts third,
  no work when nothing changes; every surface would be drawn anew; and a
  selector that reaches nothing could not be told until it was drawn, if
  ever.
- **The new syntax, read into today's parts.** Each selector is turned
  into a part, its states, and the states of one part it is in, as ADR
  105 has it. The least work, but `window:focus titlebar controls
  button`, a state two elements out, could not be said, and the syntax
  would promise what the model could not keep.
- **GTK's names** (`headerbar`, `button.titlebutton.close`, `entry`).
  Familiar to who has themed GTK; but omorfos's launcher, panel, overview
  and switcher have no name in GTK, and GTK's names would suggest that
  its themes work here, which they would not.
- **Flat names, kept** (ADR 105). Nothing to change; but every new part
  is another name to learn, the same button is three names in three
  places, and `button { … }` cannot be said at all.

## Consequences

- One rule styles the same kind of thing everywhere: `button`, `input`,
  `item`; and what is in an element takes its colour and font from it,
  `launcher { color: … }`, but where the built-in theme gives it its own.
- Every theme written so far is renamed, the built-in one among them.
  None has been released.
- What a state of an element further out costs, in looks worked out
  ahead, is paid only where a theme names it. But it is paid by every
  element within, unseen in the rule that names it: `launcher:focus {
  color: … }` doubles the looks of all that is in the launcher, and a
  theme can come to the limit through a rule that is not the one that
  passes it. The error says which states of which elements make the
  looks too many, for that reason.
- Where a part is drawn, it is drawn now as an element at its path, in
  its states and in those of the elements it is in: the code that draws
  says, for each element, where it is.
- `:active` keeps the meaning omorfos gives it, the one of several in use
  or shown, which is not CSS's, pressed; whether the web's own words
  (`:checked`, `[aria-current]`, `[aria-selected]`) should take its place
  is left to a decision of its own.
- `:first-child`, `:nth-child`, siblings and `:not()` can not be had
  while the tree is fixed. A theme that needs them is a reason to weigh
  the live tree again.

## Addendum, 26 November 2026: states, and the tree of step 1

Agreed with the maintainer while planning the first of the three steps
the work is done in: the syntax, then states at any depth, then
inheritance and a `dialog` for each program that draws one, with the
looks unified as a fourth, after them. The built-in theme is to look the
same, pixel for pixel, through all three.

**States are the web's.** A state is a name CSS has, meaning what CSS
means by it; one CSS has no word for is written as CSS writes the state
of an element of one's own, `:state(name)`. Today's five become, element
by element:

- `:hover`, as it was.
- `:focus` where the keyboard is on the element itself: a menu's row, a
  mode, a field, a question's button.
- `:focus-within` on a `window` whose content has the keyboard; the
  titlebar, its tabs, its controls and their buttons are named in it, as
  `window:focus-within > titlebar`.
- `:checked` for the one of several picked or shown, as a radio button or
  an `<option>` is, and for what is turned on, as a box ticked: the
  workspace shown, a tab shown, a row lit, a mode shown, a toggle of a
  menu on.
- `:default` for the button of a question that gives, the one Enter
  takes, as a form's default button is.
- `::selection` for what is chosen of what is typed.
- `:state(today)`, today in the calendar: CSS's `:current` is a
  timeline's, not a calendar's; `:state(in-line)`, a day in the week, or
  on the weekday, of today; `:state(copied)`, About's button having
  copied; `:state(urgent)` and `:state(closing)`, as `:urgent` and
  `:closing` were.
- `:active` is left for what it is in CSS, pressed, which nothing is
  drawn as yet.

**The tree of step 1.** Step 1 changes no code that draws but for the
overview's close buttons, so where one part is drawn in several places
it keeps one path until step 3 gives each its own: the question of every
program, the lock screen's, the boxes that ask for a password and the
welcome card among it, is one `dialog.question`; a notification's buttons
are its `button`; and `::selection` is a state of the field, so that
what reaches a field reaches what is chosen in it. A state is written on
the element of the path it is of, which may be one the element is in:

| Part | Path | States: internal → spelling (node) |
|---|---|---|
| Desktop | `desktop` | — |
| Window | `window` | Focused → `:focus-within`; Closing → `:state(closing)`; Fullscreen → `:fullscreen` |
| TileLine | `desktop > separator` | — |
| Offer | `desktop > button.offer` | Hovered → `:hover` |
| Titlebar | `window > titlebar` | Focused → `window:focus-within`; Fullscreen → `window:fullscreen` |
| Tab | `window > titlebar > tab` | Active → `:checked`; Focused → `window:focus-within` |
| WindowControls | `window > titlebar > controls` | Focused → `window:focus-within`; Hovered → `:hover` |
| ButtonClose, ButtonMaximize, ButtonMinimize | `window > titlebar > controls > button.close` (`.maximize`, `.minimize`) | Focused → `window:focus-within`; Hovered → `:hover`; holder Hovered → `controls:hover` |
| OverviewClose, the overview's close button (#181) | `overview > thumbnail > button.close` | — |
| Menu | `menu` | Closing |
| MenuItem | `menu > item` | Hovered → `:hover`; Focused → `:focus` |
| MenuSeparator | `menu > separator` | — |
| MenuSign | `menu > item > icon` | Hovered → `item:hover`; Focused → `item:focus`; Active → `item:checked` |
| MenuKeys | `menu > item > kbd` | Hovered → `item:hover`; Focused → `item:focus` |
| Notice, NoticeHeading | `notice`, `notice > heading` | Closing on `notice` |
| Capture, CaptureBorder | `capture`, `frame.capture` | — |
| Tooltip | `tooltip` | Closing |
| Panel, Workspace, Task, Clock | `panel`, `panel > workspace`, `panel > task`, `panel > clock` | Closing on `panel`; Active → `:checked` on workspace and task |
| Popover, PopoverItem | `popover`, `popover > item` | Closing on `popover`; Hovered → `:hover` on item |
| PopoverDay, PopoverDayOutside | `popover > calendar > day`, `day.outside` | Hovered → `:hover`; Active → `:state(today)`; Focused → `:state(in-line)` |
| Launcher, LauncherBackdrop | `launcher`, `launcher::backdrop` | Closing → `:state(closing)` on `launcher`, for both |
| LauncherInput | `launcher > input` | Active → `::selection` |
| LauncherItem, LauncherTop | `launcher > list > item`, `item.top` | Active → `:checked` |
| LauncherDescription | `launcher > list > item > description` | Active → `item:checked` |
| LauncherTile | `launcher > grid > item` | Active → `:checked` |
| LauncherHeading | `launcher > list > heading` | — |
| LauncherModes, LauncherMode | `launcher > modes`, `launcher > modes > button` | Active → `:checked`; Hovered → `:hover`; Focused → `:focus` |
| LauncherModeKey | `launcher > modes > button > kbd` | Active → `button:checked` |
| Notification | `notification` | Urgent → `:state(urgent)`; Hovered → `:hover`; Focused → `:focus`; Closing |
| NotificationTitle, Body, Level | `notification > title`, `> body`, `> meter` | — |
| Question, QuestionDetail | `dialog.question`, `dialog.question > detail` | Closing on `dialog` |
| QuestionButton | `dialog.question > button` | Active → `:default`; Hovered → `:hover`; Focused → `:focus` |
| QuestionInput | `dialog.question > input` | Focused → `:focus`; Active → `::selection` |
| Switcher, SwitcherItem, SwitcherTitle | `switcher`, `switcher > item`, `switcher > item > title` | Closing on `switcher`; Active → `:checked` on item |
| SwitcherWindow, SwitcherBackdrop | `switcher > thumbnail`, `switcher::backdrop` | Active → `:checked` on thumbnail |
| OverviewWindow, OverviewTitle | `overview > thumbnail`, `overview > title` | Active → `:checked` on thumbnail |
| OverviewWorkspace, OverviewAdd, OverviewBackdrop | `overview > workspace`, `overview > button.add`, `overview::backdrop` | Active → `:checked`, Hovered → `:hover` on workspace; Hovered on add |
| Picker, Sealed | `picker`, `sealed` | — |
| About, AboutHeading, AboutDetail, AboutButton | `dialog.about`, `> heading`, `> detail`, `> button` | Closing on `dialog`; Hovered → `:hover`, Active → `:state(copied)` on button |

`:state(closing)` is given to what comes and goes over its transition,
as the built-in theme and the code that draws have it today.

**What is promised.** The list of parts is not in `schemas/promised.txt`,
as this record said above it was: step 1 puts each element's selector
there, as `theme.css <selector>`, so that the check of what is promised
holds the tree as ADR 73 has it hold the rest.

## Addendum, 30 November 2026: `:fullscreen`

A tile's titlebar had the rim of glass that floats, a line of light
along its top, which under the line across between two rows of windows
was a second line (#276). The theme needed a state to tell a window that
does not float by, and it is CSS's `:fullscreen`, on `window` and on
`window > titlebar` through it. The model has a tile as fullscreen
(ADR 39), and draws the two alike already: square, and casting no
shadow; so the name means what CSS means by it for a window alone, and
what the model means for one beside others. The built-in theme takes the
rim off with it, from both. `:state(tiled)`, for tiles alone, was the
other way: it would leave the window that fills the screen alone, which
floats over nothing either, with a rim against the top of the screen,
and be a name of our own where CSS has one.

The edge round a window, `border` on `window`, was the other look of
what floats that fell on a tile: down the side of its titlebar beside
the upright line, and along the edges of the screen. A window that fills
the screen or a part of it is laid out with no border, whatever the
theme says, so it is not the theme's to give one: the outline that goes
on with the border round the top of its titlebar is not drawn either.

## Addendum, 1 December 2026: states at any depth, step 2

Settled as the second step was built (#301). The maintainer accepted the
two choices that change what the record said, on 2 December 2026: the
limit of 4,096 looks held as omorfos is built rather than as a theme is
read, and `:state(closing)` and `::selection` not reaching what is in an
element.

**A state of an element further out is passed with the part's own.**
Step 1 passes a window's focus as its titlebar's, one bit of the
`States` drawing gives the titlebar; step 2 passes the rest the same
way, rather than a list of states for each element of the path. Each
part spells, in its table, every state of every element it is in, on
that element, and drawing gives the part those states with its own. A
part has no state of its own that is also one of an element it is in but
for a titlebar's buttons, whose pointer and their controls' are both
`:hover`, and keep the controls' apart as since ADR 105; a build in which
a part spelled one state for two fails. So nothing is added to what is
drawn, nor to how a look is found: each part still has a look for each
combination of its states, worked out as the theme is loaded.

What was added: `window:fullscreen` for a tab, the controls and the three
buttons; `item:checked` for a menu row's keys; `button:hover` and
`button:focus` for a mode's key in the launcher; a notification's
`:state(urgent)`, `:hover` and `:focus` for its title, body and meter;
`item:checked` for a title in the switcher; `thumbnail:checked` for the
overview's close button, which a workspace's, not in a thumbnail, is
never; and `list:focus` for a card's shade and scrollbar. A test holds
the table to it: every state an element is spelled in by any part is
spelled for what is in it, but for the two below.

**Two states do not reach what is in an element.** `:state(closing)`:
what is in something going from the screen is not drawn again as it
goes, a program's surface being gone and the compositor fading what it
last drew, so `menu:state(closing) item` would style what is never seen.
It is an error, which says to name the `menu` itself; the guide had said
it would be read in this step. It is valid CSS, but a rule that could
never be seen is one this record already has refused rather than, as
CSS would, passed over without a word. And `::selection`, what is
chosen of what is typed, which has nothing in it, and which CSS lets
nothing follow. A state that the element further out
is never in, though others of its type are, as `switcher item:focus`, is
an error saying which states that element can be in.

**The 4,096 looks are a limit on the tree.** Only the states the tree
gives an element are counted, so the looks a theme can ask of one are
the combinations of those, whatever it names; and that is fixed as omorfos
is built. No part is in more than five states today, a question's button,
so no theme can come to the limit, and no error is given while a theme
is read, which could never be: a tree that gave a part more than twelve
states, more than 4,096 looks, fails to build instead.

Where a part is laid out once and drawn in its states, it is laid out as
it is tallest in any of them: a place in the switcher by its title, and a
mode's button by its key, which is in the button's states now.

## Addendum, 2 December 2026: inheritance and a dialog for each, step 3

Settled with the maintainer on 2 December 2026, as the third step was
planned (#305).

**`::backdrop` inherits from its element.** The record said above that
it inherits nothing, as in CSS. That is out of date: since 2024 CSS has a
backdrop inherit from the element it is behind, as Chrome 122, Firefox
120 and Safari 17.4 do. So
`launcher { color: … }` reaches `launcher::backdrop`, as it reaches what
is in the launcher; and `::selection`, an element of its own in this
step, inherits from the field it is chosen in.

**Each program that draws a dialog draws its own.** The compositor's own
questions, and the portals', keep `dialog.question`. The boxes that ask
for a password, `omorfos-ask` and the pinentry, are `dialog.password`,
with their `detail`, `button`, `input` and `input::selection`. The lock
screen is `lock`, its ground, with `lock > dialog` in it, and that
dialog's `button`, `input` and `input::selection`; and its clock is
`lock > clock`, no longer the panel's. The welcome card's buttons are
`dialog.welcome > button`. A notification's buttons are its own,
`notification > button`. Until a theme says otherwise, each looks as
`dialog.question`'s does today, through rules of the built-in theme that
list them beside it; unifying them as `dialog > button` is the fourth
step's.

**`dialog.question > input` goes**, with its `::selection`: what drew it
draws its own. Naming it is an error that says what to write instead,
`dialog.password > input` or `lock > dialog > input`, and the commit that
takes it away is marked breaking (ADR 73).

**What narrows a selector is breaking too.** A commit that moves what a
program draws from `dialog.question` to an element of its own takes no
line from `promised.txt`, but a theme that styled that program through
`dialog.question` no longer reaches it. Such a commit is marked breaking
as well, with a `BREAKING CHANGE` footer saying what to write instead.

**The record of the built-in looks is kept in two hashes a line**, before
anything changes: one of the box, and one of the colour and the font,
over every state a part can be in, what is pressed and a window that
fills the screen among them, which it left out. Inheritance changes
colours and fonts and nothing of a box, so the record then shows which,
part by part.
