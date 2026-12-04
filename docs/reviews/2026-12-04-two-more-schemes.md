# The mock of two more schemes, Slate and Dusk

A review of 4 December 2026, of a mock the maintainer brought of two
built-in colour schemes beside the dark and the light, before either is
built: a page of HTML that switches among four schemes, and a
screenshot of each, kept on the branch `mocks` under `schemes/`, outside
this tree.

- **Slate** is a scheme of its own, a neutral graphite between navy and
  cream: ground `#23272f`, surface `#2b303a`, text `#e9ebf1`, with the
  same variables as the other two.
- **Dusk** is two schemes at once: the desk (the ground, and windows
  with what is in them) is the light scheme's cream, and the bar, the
  titlebars and the notifications are painted the dark scheme's navy,
  with the dark accent on them.

The maintainer called the four screenshots Omorfos Dark, Omorfos Light,
an unnamed one (Slate), and a mix of Omorfos Dark and Light (Dusk).

It asks how the two would play into what omorfos has, what would have
to change for them, what a scheme built as drawn would make harder to
read or to use, how the designs could be bettered, and what of them
should be written down. As with the mocks before it
([1 December](2026-12-01-the-mocks-and-the-components-proposal.md),
[2 December](2026-12-02-notifications-and-quick-settings.md)), the mock
is an influence and an inspiration, not the way: where a finding says
"the mock does", read "a scheme built as drawn would".

Each finding is written so that it can be taken up on its own: where it
is, how it was shown, what to change, and the test to write first.
Nothing was built, and nothing in the code was changed by the review;
one figure of DESIGN.md it found to be stale was put right, as a commit
of its own (finding 14). The review decided nothing; the maintainer
decided the same day, and ADR 132 records it (below).

## What was asked, and of whom

Two reviewers, at once, each read-only, over `main` at `c5fc0866`:

- **Experience**
  ([`.agents/agents/review-experience.md`](../../.agents/agents/review-experience.md)),
  for accessibility, WCAG 2.2 at AA as DESIGN.md and ACCESSIBILITY.md
  read it: every pair DESIGN.md's "Contrast" and "Glass" ask for,
  computed from the mock's own colours, for Slate and for each half of
  Dusk, with each of the six accents; who either scheme helps or hurts;
  how they stand to high contrast; and how a user would pick among them.
- **Architecture**
  ([`.agents/agents/review-architecture.md`](../../.agents/agents/review-architecture.md)),
  for how they fit what is built: the two-valued `Scheme` and where it
  is matched, the one accent of a scheme, what the portal tells
  programs, `scheme: auto`, the schema's promise, the brand's pictures,
  and what an ADR would have to decide.

Contrast is WCAG 2's. Glass is its surface at its opacity, channel by
channel, over what is behind it; the worst behind is a white window
under dark glass and a black one under light, and the ordinary is
`#808080`, as the theme's tests take them (`theme.rs:1215`). The tint
of a lit row is the accent at 12% over its ground (`scheme.rs:208`).

Already known, and not found again: the open findings of the earlier
reviews in this folder, among them that the mocks' light scheme keeps
the dark scheme's accent and red
([finding 18 of 1 December](2026-12-01-the-mocks-and-the-components-proposal.md#18-in-the-apps-light-scheme-red-stays-the-dark-schemes),
[finding 1 of 2 December](2026-12-02-notifications-and-quick-settings.md#1-the-light-scheme-keeps-the-dark-schemes-accent-red-and-green)),
and faint text used for words to be read
([finding 2 of 2 December](2026-12-02-notifications-and-quick-settings.md#2-much-that-is-read-is-in-the-faint-colour));
and the roadmap's open items, among them high contrast, the gaps of
`scheme: auto`, and `Config.scheme` and `theme` to be worked out in one
place.

Every place in the code and the documents the findings name was checked
against `main` before it was written here, and every figure worked out
again.

## In short

Slate fits what omorfos has. It is a third sheet of variables, dark in
kind: it takes the dark scheme's accents, its pictures and its pointer,
and what the portal tells programs is "dark". Built as drawn it would
miss two floors: its glass at 86% leaves dim text at 3.9 to 1 over a
white window, where 91% is needed (4); and its red cannot be read as
the notice's heading (5). Both are its values, not its idea.

Dusk does not fit yet. Three findings are high, and all three are of
Dusk. The tree asks "dark or light?" once for the desktop, and Dusk
answers it twice (1). No accent, red, amber or green reads on both the
navy and the cream, so every one of them is needed twice, against "one
accent, one meaning" (2). And the theme can give the chrome other
colours than a window's only by a second set of variables, as its
variables are one list for every part (3). Dusk can be built; it is a
design decision of its own, with an ADR of its own, after Slate.

The rest is medium and low: the contrast tests hold one worst ground
per theme, which checks half of Dusk (6); a third scheme is not held to
the contrast rules unless fourteen lists remember it (7); which parts
are chrome, programs that draw their own titlebars, and a titlebar
without focus (8); `auto` with four schemes (9); high contrast, which
neither is (10); how a user picks among five (11); the pictures (12);
and values of the mock the design language does not have (13).

## What the maintainer decided

The same day, asked, the maintainer put the question another way:
Omorfos is one theme, with a dark and a light scheme, and any theme
should be able to carry both, in CSS's own
`@media (prefers-color-scheme: ..)`. So Slate and Dusk are themes, not
schemes. [ADR 132](../adr/0132-a-theme-carries-its-schemes.md) records
it, with the rest decided:

- `appearance.scheme` stays `dark`, `light` or `auto`; a new
  `appearance.theme` chooses `omorfos`, `slate` or `dusk`; the four
  preferences of CSS that omorfos has settings for are understood in
  `@media`.
- A theme that does not say a scheme stays as it is; every theme that
  comes with omorfos is to have both, growing into them.
- The six accents stay, each theme giving their colours for each
  scheme; a colour of one's own is checked against the theme in use.
- Slate's glass is 91%, it is offered as a look and not for seeing, and
  it and Dusk keep their names, each with a line saying which way round
  its writing is.
- Dusk's navy is on the edges alone: the bar and what opens from it,
  titlebars, notifications.
- High contrast is a theme of its own.
- The mocks are left as they are, as the design will move under them
  before the release.

Later the same day the maintainer dropped Dusk, and asked for Slate's
light scheme to be proposed; it was drawn as a mock, a cool neutral grey
beside Omorfos's warm cream, kept on the branch `mocks`, and the
maintainer approved it by eye; ADR 132 gives its values.

What that does to each finding: 1, 4, 5, 7, 10 and 11 stand, taken up
in ADR 132's order; 2, 6 and 8 were Dusk's alone, and go with it; 3, 9
and 12 are answered by the decision itself, as the schemes stay two;
13 is left with the mocks.

## Findings

### 1. In Dusk, dark or light is asked once and answered twice

Rank: high. Shown by reading.

Where:

- `crates/omorfos-config/src/theme.rs:265-275`: `Theme::dark()` tells
  dark from light by whether the menu's text is brighter than its
  ground.
- `crates/xdg-desktop-portal-omorfos/src/appearance.rs:47,61-63`: what
  programs are told in `color-scheme`, 1 or 2, is `Theme::dark()`; and
  so is which of a pair of wallpapers is shown
  (`crates/omorfos-wallpaper/src/wallpaper.rs:525,544`).
- `crates/omorfos-config/src/general.rs:652-662`,
  `crates/omorfos/src/compositor.rs:3009,5696-5699`,
  `crates/omorfos/src/x11.rs:679`, `crates/omorfos/src/card/mod.rs:80-83`,
  `crates/omorfos/src/card/welcome.rs:970-973`: the pointer's theme and
  the marks on the cards go by `Config.scheme` instead.

What happens: the mock paints the bar, the titlebars and the
notifications navy (`schemes.html:15-17`) and says nothing of menus. If
menus are navy, `dark()` is true: the portal tells programs "dark", so
GTK and Qt draw dark windows on what was to be a cream desk, and the
wallpaper shows its dark picture. If menus are cream, both come out
right, by the luck of which part is probed. The roadmap already has the
two sources to be made one; Dusk makes them differ by design.

What to change: a scheme says two kinds, one for the desk and one for
the chrome, each dark or light. What is of the desk asks the desk's:
the wallpaper, `color-scheme`, the pointer, a mark on a card. `dark()`
stays for a user's `theme.css` that turns the theme over, but probes a
part that is of the desk whatever the scheme (`Part::Question`, solid
`--surface`, `default.css:623-631`), not the menu.

Test first: `Appearance::of(&Theme::built_in(Scheme::Dusk, Accent::Cyan), ..).scheme()`
is 2, light; and a pair of wallpapers shows its light picture in Dusk.

### 2. In Dusk no one accent, red, amber or green reads on both the navy and the cream

Rank: high. Shown by computing; to be shown by
`an_accent_is_said_to_be_hard_to_see` taken over Dusk's grounds.

Where: `crates/omorfos-config/src/scheme.rs:78-92` (`Accent::color`, one
colour for a scheme), `:104-123` (`seen_in`, one set of grounds),
`:131-152` (`on`), `:178-191` (`grounds`), `:201-232` (`sheet`);
`crates/omorfos-config/src/config.rs:161-165`, the advice.

What happens: the mock's own Dusk leaves the desk at `#22d3ee` (1.68 to
1 on cream), which is finding 1 of 2 December again. What is new is
that putting that right is not enough:

| On | The dark scheme's set | The light scheme's set |
|---|---|---|
| The chrome, navy glass at 90% over the cream behind | 4.8 to 7.4, the ring on its tint 4.0 or more | 2.1 to 2.6; red, amber, green 2.5, 2.3, 2.5 |
| The desk, cream | 1.7 to 2.7; red, amber, green 3.0, 1.3, 1.5 | as the light scheme, held by its tests |

What is written on the accent turns over as well: navy on the light
cyan is 3.5, cream on the dark cyan 1.8. Between navy glass over white
and cream glass over black, a colour is 3 to 1 against both only with a
luminance between about 0.19 and 0.22, and none is 4.5 to 1 against
both. So an accent of one's own, the same colour in every scheme
(`scheme.rs:60`), would draw the advice in Dusk whatever it was. And
the ring round what the keyboard is on takes the colour of the half it
is drawn on: a control ADR 128 puts in the titlebar of a cream window
is ringed in `#22d3ee`, and the row under it in `#0e7490`; a ring of
the desk's accent drawn on the titlebar is 2.1 to 2.6.

So Dusk is two accents in one scheme, where DESIGN.md has one, with one
meaning.

What to change, if Dusk is built: an accent's colour is keyed on the
kind of ground it is on, not on the scheme (`color(kind)`, `on(kind)`),
and `seen_in` checks each half against its own grounds. `sheet()` writes
`--accent`, `--on-accent`, `--accent-tint` and `--accent-raised`, and
the same four for the chrome (finding 3). For an accent of one's own,
the ADR chooses between one colour on both halves, with advice that
names the half it is lost on, and a second colour worked out for the
chrome, which changes what "one's own" means.

Test first: for each accent of `ACCENTS`, `seen_in` holds on both halves
of Dusk; and the light set on the chrome is refused, which it is not
today, as nothing asks.

### 3. The theme cannot give the chrome other colours than a window's

Rank: high. Shown by reading.

Where: `crates/omorfos-config/src/css.rs:158-188` (only `:root`
declares variables); `crates/omorfos-config/src/theme.rs:571-575` (one
map of variables), `:697-732` and `:952-984` (each rule's values
worked out once, whatever parts it names); rules that name parts of
both halves, as `default.css:634-687`
(`dialog.question > button, .. notification > button`) and `:91-143`.

What happens: the mock does Dusk with variables set inside a selector
(`body.dusk .topbar, .titlebar, .toast { --text: .. }`), which this
engine does not have. There are three ways:

| Way | What it costs |
|---|---|
| Dusk's sheet adds rules that colour each part of the chrome again | About 25 rules written twice; a user's `:root { --text: .. }` no longer reaches the chrome |
| A second set of variables, `--chrome-text`, `--chrome-glass-thick`, `--chrome-accent` and the rest | Every rule of the chrome in `default.css` written with them; the rules shared by both halves split; new variables promised (additive, ADR 73) |
| Variables set on a part and inherited down `Part::parent()` (`style.rs:630`) | A change to the engine: values worked out per rule and per scope; and a popover opened from the bar has no parent, so it inherits nothing |

What to change: the second. In the dark, the light and Slate each
variable of the chrome stands for the plain one (`--chrome-text:
var(--text)`; a variable may stand for another, `theme.rs:3430`), so
nothing changes in them, and a user's `--text` still reaches the
chrome; Dusk's sheet is then only values, so a scheme is still a sheet
of variables. The `looks` snapshot (`crates/omorfos-config/tests/looks.rs`)
changes for where the chrome's colours come from, not for the colours.

Test first: in `Theme::built_in(Scheme::Dusk, ..)`, `Part::Clock`'s
text is `#e6eaf5` and `Part::QuestionDetail`'s is `#576382`; and in the
dark scheme every part looks as it does today.

### 4. Slate's glass at 86% is under the floor: it is to be 91%

Rank: medium. Shown by computing.

Where: `schemes.html:10` (`--glass: rgba(43,48,58,.86)`); the floor is
DESIGN.md's "Glass", and the ring on a lit row ADR 123's.

What happens: over a white window, as a menu, a notification or a
titlebar is over a white page:

| Pair | At 86% | At 91% | Needs |
|---|---|---|---|
| Dim text | 3.93 | 4.62 | 4.5 |
| Dim text on a row under the pointer | 4.39 | 4.75 | 4.5 |
| `--border-strong` | 3.33 | 3.91 | 3 |
| The ring on its tint, blue | 2.65 | 3.03 | 3 |
| The ring on its tint, purple | 2.70 | 3.08 | 3 |
| The ring on its tint, pink | 2.93 | 3.38 | 3 |
| Each accent on the glass | 3.03 (blue) | 3.56 or more | 3 |

Over the ordinary grey, 75% would do; dim text over white sets the
floor, as it does in the other two. A titlebar without focus, on
`--surface-dim` at 86%, is already 4.61, so Slate needs no thicker
glass for it, unlike the light scheme's 97%. On solid grounds every
pair holds: text 11.1, dim text 6.2, dim text on a raised row 4.8,
`--border-strong` 5.2, text on the accent 9.6.

At 91%, blue's and purple's rings hold by a hundredth or so. Dim text a
step brighter would let the glass be thinner; that is a choice between
seeing through and the gap between text and dim text, the maintainer's.

What to change: Slate's `--glass-thick` at 0.91, and its
`--glass-thick-dim` at no less than 0.86.

Test first: `the_built_in_theme_meets_the_contrast_the_design_language_asks`
over Slate with each of the six accents; its worst ground is already
white, as Slate's menu is light writing on dark (`theme.rs:265-275`).

### 5. Slate's red cannot be read as the notice's heading

Rank: medium. Shown by computing.

Where: `schemes.html:10` (`--danger: #ec6a74`); red is text in
`crates/omorfos-config/src/default.css:313` (`notice > heading`) and a
sign at `:599` (the edge of an urgent notification).

What happens: `#ec6a74` is 4.34 on Slate's solid surface, 3.73 on the
notice's sealed glass over white (the dark scheme's red is 4.84
there), and 2.78 as the urgent edge on Slate's glass at 86%, 3.26 at
91%. Its amber and green hold everywhere: 5.41 and 4.62 at the worst.

What to change: a lighter red; `#f4848d` is the first found that reads
on sealed glass over white, 4.62, and is 5.38 on the surface.

Test first: `every_part_is_read` over Slate, which takes in
`notice > heading` and fails on `#ec6a74`.

### 6. The contrast tests hold one worst ground for a theme, and would check half of Dusk

Rank: medium. Shown by reading.

Where: `crates/omorfos-config/src/theme.rs:2389`, `:2439`, `:2796`
(`let worst = if theme.dark() { white } else { black }`).

What happens: the worst thing behind glass is chosen once for a theme,
by its menu. If Dusk's menus are navy, its cream parts are checked over
a white window, where their worst is a black one; if cream, its navy
parts are checked over black, where their worst is white. Either way,
what DESIGN.md's "Glass" asks would be held for one half only.

What to change: the worst ground follows each part's half, which
`Part` says once the chrome is a list (finding 8).

Test first: a Dusk sheet whose chrome's `--text-dim` passes over black
and fails over white; the test passes today and is to fail.

### 7. A third scheme is held to the contrast rules only if fourteen lists remember it

Rank: medium. Shown by reading.

Where: lists written out, which still build when a scheme is added:
`crates/omorfos-config/src/theme.rs:1678,2292,2314,2326,2381,2414,2437,3227`;
`scheme.rs:288,327`; `tests/looks.rs:52`;
`crates/omorfos/src/card/welcome.rs:1915`; and two that are not tests,
but what is installed, `crates/omorfos-brand/src/lib.rs:645,647`.
Matches, which the compiler does find: `scheme.rs:88,105,132,179,203`;
`theme.rs:129,134`; `general.rs:417,654`; `compositor.rs:5696`;
`card/mod.rs:80`; `card/welcome.rs:970`; `welcome.rs:313`. And `on()` and
`grounds()` write the stylesheets' colours again by hand
(`scheme.rs:133-134,180-189`), of which only `grounds` is held to them.

What happens: Slate added as a variant builds once the matches are
filled in, and the test of contrast passes without ever drawing it.

What to change, first and alone, with two schemes, changing nothing a
user sees: one table in `scheme.rs`. `Scheme` stays a closed enum, with
`Scheme::ALL`, and one `const fn` gives each its name, sheet, the kind
of its desk and of its chrome, its text and what is written on its
accent. Every other match asks the table; every loop runs over `ALL`.
Schemes the user adds as files are not needed: a `theme.css` over a
built-in scheme is that already.

Test first: none fails today. The guard is that the loops read
`Scheme::ALL`, and that `ALL` is checked against the table's match.

### 8. Which parts of Dusk are chrome is not said, a program's own titlebar is cream, and a titlebar without focus is not told apart

Rank: medium. Shown by reading; what GTK and libadwaita draw when told
"light", and that `color-scheme` has only 0, 1 and 2, from memory of
their documents, not read here.

Where: `schemes.html:15-17` (three parts painted);
`crates/xdg-desktop-portal-omorfos/src/appearance.rs:42-48` (the
accent told is read from `Part::LauncherItem`); DESIGN.md's "Glass" and
"Focus"; `docs/adr/0128-a-programs-controls-stand-in-the-titlebar-the-compositor-draws.md`.

What happens:

- DESIGN.md's thick glass is the titlebar, the bar, menus, tooltips,
  notifications, the launcher, the switcher and "About"; its sealed
  glass the notice and what asks for a password; and the lock screen is
  over all. The mock paints three. Each of the rest needs a half, and
  with it its field, its ring and its red; a menu opened from a navy
  titlebar over a cream window is where the two would be mixed.
- Programs with titlebars of their own, GTK 4 and libadwaita, Firefox
  and Chromium among them, told "light", draw cream headerbars beside
  the compositor's navy ones. Dusk is whole only over windows the
  compositor frames. omorfos's own programs put their controls under the
  compositor's glass (ADR 128), so ADR 128's new parts are chrome.
- The mock's chrome is the dark scheme's `--surface-dim` at 90% for
  every titlebar, so one with focus and one without share a ground, and
  focus is told only by text against dim text and by the shadow. The
  dark scheme's own `--glass-thick` and `--glass-thick-dim` over cream
  keep dim text at 4.59 and 4.89, so they can be used as they are, and
  a titlebar keeps both its looks.
- The accent the portal tells is the launcher's; in Dusk the launcher is
  to be of the desk, or the probe moves to a part that is.

What to change: the ADR lists the chrome. The two reviewers drew the
line in two places: everything on glass is chrome and only what is in a
window is desk; or the bar and what hangs from it, titlebars and
notifications are chrome, and menus, the launcher, the switcher, the
cards, what asks and the lock are desk. The second keeps the chrome to
the edges, as the mock draws it. The portal tells "light"; DESIGN.md
says that in Dusk a program that draws its own titlebar shows focus in
its own way.

Test first: under Dusk, the portal says 2, and the accent it tells is
`#0e7490`.

### 9. scheme: auto has no room for four schemes

Rank: medium. Shown by reading.

Where: `crates/omorfos-config/src/general.rs:354-361,416-430`;
`schemas/promised.txt:12-14,23-26`; `schemas/config.schema.json:941-960`;
`crates/omorfos-config/src/completion.rs:107-110`;
`crates/omorfos-config/src/edit.rs:729-765`; ADR 65.

What happens: `slate` and `dusk` as words of `appearance.scheme` add
two lines to `promised.txt` and take none away, so they are additive
(ADR 73). `auto` must go on meaning light by day and dark by night, or
it breaks. `appearance.day` is already the hours, so it cannot name a
scheme. The tree's way of saying one or a pair is `wallpaper.picture`, a
path or `{dark, light}`; `scheme` as a word or `{day, night}` would
follow it, but `edit` refuses a word written over a mapping
(`edit.rs:738,764`), so the welcome card and the quick settings' chips
would have to write pairs.

What to change: `scheme` stays a word, `dark | light | slate | dusk |
auto`, and a new key, `appearance.auto: { day, night }`, says what
`auto` turns between, light and dark unless it is given. The minute's
blend (`Theme::blended`) holds for any two. Two steps a day, never
three, though the name Dusk invites a third.

Test first: `appearance: { scheme: auto, auto: { night: slate } }` at
midnight is `Scheme::Slate`; and the `schemas` test with
`promised.txt` gaining lines only.

### 10. Neither scheme is high contrast, and Dusk keeps the glare where most of the screen is

Rank: low. Shown by computing; what each condition asks, from memory.

Where: `docs/ACCESSIBILITY.md:109-113`; the roadmap's high contrast,
stage 4.

What happens: Slate is lower in contrast than the dark scheme, text
11.1 against 13.9 and dim text 6.2 against 7.4. A ground lighter than
navy may spread light-on-dark letters less for some with astigmatism;
for low vision it is a small step back. Dusk keeps a window's content,
most of the screen, cream, so whoever is hurt by glare gains nothing
from it over the light scheme, and every window gains an edge of 13 to
1 along its top. And each scheme is one more that high contrast must be
made over, two of them in halves, unless high contrast is a scheme of
its own.

What to change: Slate is not offered, in the guide or in Settings, as a
setting for seeing. Whether high contrast is a scheme or something laid
over any scheme is decided before more schemes are added for it to lay
over.

Test first: none; it is what is written.

### 11. Picking among five: the names say nothing without the picture, and the welcome card is made for three

Rank: low. Shown by reading.

Where: `crates/omorfos-i18n/i18n/en/compositor.ftl:295`
(`welcome-scheme = Light or dark`); `crates/omorfos/src/card/welcome.rs:62`
(`SCHEMES: [SchemeChoice; 3]`), `:172`; `crates/omorfos/src/welcome.rs:313`;
the mock's Settings card; ADR 129's chips, "dark, light or auto".

What happens: "Slate" and "Dusk" do not say whether the writing is
light or dark; only the picture does, and a screen reader, once there
is one, would say only the word. "Dusk" reads as a time of day, beside
"With the day", `auto`, which turns at dusk. The welcome card's heading
would no longer be true. The mock's control is four toggle buttons,
not one named group: each would be "Dark, toggle button, not pressed",
said apart from "Colour scheme", and its swatches have no names; and
at 340 px it wraps, more with `auto` and more again in Polish, where
DESIGN.md does not say what Up and Down do in a wrapped row.

What to change: names that say which way round the writing is, or a
line under each ("dark grey", "light, under dark bars"); a heading that
names none; `SCHEMES` from `SchemeChoice` whole; in Settings one named
group, walked by the arrows, wrapping in reading order.

Test first: the welcome card offers every `SchemeChoice`, and its
heading names no two of them.

### 12. The brand's pictures are made, named and promised in twos

Rank: low. Shown by reading.

Where: `crates/omorfos-brand/src/lib.rs:44-83,603-611,642-662`;
`crates/omorfos-brand/src/pointer.rs:509-514,572-574`;
`crates/omorfos-config/src/wallpaper.rs:94-128`;
`crates/omorfos-wallpaper/src/slides.rs:3-5,305-311`;
`schemas/promised.txt:191-192`; BRAND.md.

What happens: wallpapers are `{design}-{dark|light}.png`, the pointer
themes `omorfos-dark` and `omorfos-light`, and a pair of one's own
`{dark, light}`. Graphite is not a ground of the brand; pictures for it
would be five more of 3840 by 2160 in every package, a third pointer
and a third key of `wallpaper.picture`.

What to change: pictures go by kind, and the brand stays at two. Slate
takes the dark ones; Dusk takes the light wallpaper, lock picture and
pointer, and a mark by the ground it stands on. Nothing promised
changes. Whether the navy wallpaper sits well under graphite glass is
for the eye, on real hardware.

Test first: `Cursor::theme_in(Scheme::Slate)` is `omorfos-dark`, and
`Scheme::Dusk`'s `omorfos-light`.

### 13. The mock has values the design language does not, and its light is not light.css

Rank: low. Shown by reading the mock against `default.css`,
`light.css` and DESIGN.md.

What happens, if carried over:

- Its light scheme sets no `--accent`, `--danger`, `--warning` or
  `--success`, so cream keeps the dark ones: the Discard button is cyan
  `#22d3ee` with cream on it, 1.8 to 1, and the warning's sign `#fde047`
  is 1.3, all but unseen in the screenshot of the light scheme. This is
  the third mock in a row with this fault (findings 18 of 1 December and
  1 of 2 December), and the screenshots of the light scheme and Dusk are
  paler than omorfos is.
- A titlebar's buttons take the status colours (`schemes.html:54`),
  where the theme has `--close`, `--minimize` and `--maximize`, the same
  in every scheme, with a rim on cream (`default.css:58-66`); in Slate
  they come out duller.
- Edges are `--border-strong` at 26% to 42%, where the theme's are white
  at 8% and navy at 10%; the light scheme's shadows are brown, where
  shadows are black; a window's content is glass; Slate's text on the
  accent, `#181a20`, is a colour of no table.
- The Settings card says "One colour, one meaning, in every scheme"
  over four swatches of the dark accents, against DESIGN.md, which
  gives each a value for each scheme, and against Dusk.

What to change: a sheet for a new scheme is written from `default.css`'s
whole list of variables (the glass, `--shade`, `--sunken`,
`--scrollbar`, `--edge`, `--close-on-glass` among them), with its glass
worked out by the tests. And a mock is best made over the theme's own
variables, `default.css` and `light.css` as they are, so that its light
scheme is omorfos's.

Test first: the test of contrast over `Scheme::ALL` (finding 7).

### 14. DESIGN.md gave dim text's contrast as it was in October

Rank: low. Shown by computing. Fixed: `docs(design): give dim text's
contrast as the colours now have it`.

Where: `docs/DESIGN.md:161-163`.

What happens: it said dim text reads at 6.8 and 5.4 to 1, and at 4.9
and 5.5 on a raised row; with `#a2abcc` and `#576382`, moved towards the
text since for glass, it is 7.4 and 5.9, and 5.3 and 6.0.

## How the designs could be better

What the mock is right about, and is worth keeping:

- A third ground between navy and cream answers what neither does: a
  dark desktop that is not blue. Slate's solid pairs all hold, its warm
  status colours hold but for red, and it needs no new pictures.
- Navy bars over cream windows is a look of its own, and the mock shows
  it reads: the chrome's text is 11.2 over white, dim text 5.9, every
  dark accent 4.8 or more.
- A page that switches the schemes live, with the variables beside, is
  a good way to judge them; it would be better still made over the
  theme's own sheets (finding 13).

Slate as it would be built, from the findings:

| Variable | The mock | To be |
|---|---|---|
| `--glass-thick` | 86% | 91% |
| `--glass-thick-dim` | 86% | 86% or more |
| `--danger` | `#ec6a74` | `#f4848d`, or another that reads on sealed glass over white |
| `--close`, `--minimize`, `--maximize` | the status colours | as in every scheme |
| `--on-accent` | `#181a20` | from a table; Slate's ground, or the dark scheme's navy |
| The accents | the dark set | the dark set, held to Slate's grounds by the test |
| The rest of `default.css`'s variables | not given | each given, from the same three greys |

Dusk as it would be built, in order:

1. The schemes as one table (finding 7), with nothing a user sees
   changed.
2. The chrome's variables, standing for the plain ones in every other
   scheme (finding 3).
3. An accent keyed on the kind of its ground (finding 2), and the tests'
   worst ground by part (finding 6).
4. The list of the chrome's parts, and the portal and the pictures by
   the desk's kind (findings 1, 8 and 12).
5. Then Dusk's sheet: the light scheme for the desk, the dark scheme's
   glass and colours for the chrome.

## What should be written down

As the review first had it, before the maintainer decided, one ADR,
amending ADRs 65, 97, 123, 128 and 129, was to record what follows.
[ADR 132](../adr/0132-a-theme-carries-its-schemes.md) records each, in
the model of themes that carry their schemes:

- what a scheme is: a row of one table, a name, a sheet, and the kind of
  its desk and of its chrome; closed, not files of the user's;
- whether Slate is built, and with which values;
- whether Dusk is built, and if so: which parts are chrome; that its
  accent is two colours, and what an accent of one's own does there;
  that programs are told "light"; and that a program which draws its
  own titlebar is cream, admitted;
- what `auto` turns between, and the key that says it;
- what the schemes are called, and how they are offered;
- whether high contrast is a scheme, or laid over every scheme.

And with it, DESIGN.md's "Colour" (a column for each scheme, and the
accents'), "Glass" (each scheme's floor), and "Focus"; BRAND.md, that
the pictures go by the kind of ground; ACCESSIBILITY.md, that the
built-in theme is held to the contrast in every scheme; the guide's
`config.yaml.md` and `theme.css.md`; and the schemas, `promised.txt`,
the manual pages and the completions, made again.

## What was looked at and found sound

- Slate on its solid grounds: every pair holds, and its titlebar
  without focus at 86%. `theme.dark()` takes it as dark, so the tests'
  worst ground is the right one for it.
- Dusk's chrome with the dark scheme's values: text 11.2, dim text 5.9,
  `--border-strong` 3.6, each dark accent 4.8 or more, each ring on its
  tint 4.0 or more. Its desk with the light scheme's values is the light
  scheme, held by its tests.
- `edit.rs` knows nothing of schemes and needs no change for new words.
- The IPC protocol carries no scheme: nothing there to break.
- `omorfos-lock`, `omorfos-ask`, `omorfos-launcher`, `omorfos-panel`,
  `omorfos-notifications` and `omorfos-shell` match on no `Scheme`;
  they read the theme's parts, so a new scheme reaches them through the
  theme alone.
- `Theme::blended` and the store's turning at dawn and dusk work for any
  two schemes.
- New words of `appearance.scheme` and new variables are additive under
  ADR 73.
- The mock stops its wallpaper's drift under reduced motion.

## What was not looked at

- How `reduce_transparency` makes glass solid, and whether it would for
  a set of the chrome.
- The pointer crossing from the navy chrome to the cream desk.
- Night light over Slate.
- How each part is drawn by the compositor, beyond that each takes its
  style by `Part`.
- The portal's specification itself, and what GTK, libadwaita and Qt
  draw for each value: from memory, as said in finding 8.
- Slate's whole sheet: only the text, dim text, the borders, the six
  accents, the status colours and the glass were worked out.

## Seen in passing

- The accent the portal tells programs is the ground of a lit launcher
  row, which since ADR 123 is `--accent-tint` with its opacity dropped
  (`appearance.rs:42-48`): right only while the tint is the accent's own
  colour.
- The welcome card draws the wallpapers' miniatures dark whatever the
  scheme (`crates/omorfos/src/welcome.rs:248`).
