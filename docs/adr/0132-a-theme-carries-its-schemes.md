# 132. A theme carries its schemes

- Status: accepted
- Date: 2026-12-04
- Amends: [ADR 65](0065-a-scheme-by-the-time-of-day.md), whose `auto`
  now turns between the two schemes of the theme in use; and
  [ADR 123](0123-the-launcher-and-the-cards-drawn-anew.md), whose
  accents each theme now gives
- Takes up: the
  [review of two more schemes, Slate and Dusk](../reviews/2026-12-04-two-more-schemes.md),
  and the maintainer's decisions of 4 December 2026

## Context

omorfos has one built-in theme, in two schemes. The dark scheme is
`default.css`; the light scheme is `light.css`, a sheet of variables the
code lays over it when `appearance.scheme` is `light`
(`crates/omorfos-config/src/scheme.rs`). A user's `theme.css` is laid
over both, and cannot be one thing by day and another by night: a
`--background` of theirs is the background in either scheme. The six
accents are written in the code, a colour for each scheme, and checked
against grounds also written in the code.

The maintainer brought a mock of two more looks: Slate, a neutral
graphite, and Dusk, cream windows under navy bars, titlebars and
notifications. Its review found Slate fits as a third scheme, and Dusk
does not: the tree asks "dark or light?" once and Dusk answers it twice,
no accent reads on both its halves, and the theme can colour the chrome
apart only with a second set of variables.

Asked, the maintainer put it another way: Omorfos is one theme, which
comes in a dark and a light scheme, and any theme should be able to.
CSS already says how, with `@media (prefers-color-scheme: dark)` and
`(prefers-color-scheme: light)`; `config.yaml` says which is preferred,
or `auto`; a theme that has both follows it. That is a standard, and
ADR 99 has a standard used before anything of our own is made.

## Decision

**A theme is a stylesheet that carries its own schemes, in CSS's
`@media` for the user's preferences. `appearance.scheme` stays the
preference; a new key, `appearance.theme`, chooses the theme. Slate is a
theme, as high contrast will be; Dusk is not built.**

- **Schemes in the sheet.** What a theme says inside
  `@media (prefers-color-scheme: light)` holds in the light scheme,
  inside `(prefers-color-scheme: dark)` in the dark, and what it says
  outside any `@media` in both. Rules in `@media` are ordinary rules,
  weighed by specificity and then by order, as CSS has them.
- **Four of CSS's preferences, and no others**: `prefers-color-scheme`
  (`appearance.scheme`), `prefers-reduced-motion`
  (`appearance.reduce_motion`), `prefers-reduced-transparency`
  (`appearance.reduce_transparency`), and `prefers-contrast`, which is
  `more` when the user asks for more contrast, the setting the roadmap
  has. In the forms CSS writes them, `and` among them. Any other media
  feature, as a width, is refused with its line and column, as an
  at-rule not understood is today.
- **The built-in theme is one sheet.** `light.css` goes into
  `default.css`, in `@media (prefers-color-scheme: light)`, and nothing
  a user sees changes by it.
- **`appearance.theme`** names a theme that comes with omorfos:
  `omorfos`, the default, or `slate`. A user's `theme.css` is laid
  over whichever is chosen, as today, and may carry `@media` of its own.
  Themes installed by name as files are not part of this.
- **`appearance.scheme` keeps its words and their meaning**: `dark`,
  `light`, or `auto`, light by day and dark by night (ADR 65). `auto`
  turns between the two schemes of the theme in use. Nothing promised
  is taken away.
- **A theme that does not say a scheme stays as it is** in it, as a web
  page without `prefers-color-scheme` does; what programs are told, and
  which wallpaper and pointer are shown, are what is drawn, read from a
  part that is of a window and never of the chrome. Every theme that
  comes with omorfos is to have both schemes, and grows into them.
- **The accents are the theme's.** The six names stay: cyan, blue,
  teal, purple, pink, orange. Each theme gives, for each, in each
  scheme, the colour and what is written on it, as variables
  (`--accent-cyan`, `--on-accent-cyan`, and so on); a theme that gives
  none takes Omorfos's. `appearance.accent` picks one by its name, or is
  a colour of the user's own, which is checked against the grounds of
  the theme in use, worked out from the theme, not written again in the
  code. The terminal's eight are not the names: black and white are no
  accents, and red, yellow and green already say danger, warning and
  success.
- **Slate** is a built-in theme, graphite: its thick glass at 91%, the
  floor dim text sets over a white window; a red that is read on its
  sealed glass; a titlebar's buttons as in every theme. It is offered
  as a look, less blue and calmer, and never as a setting for seeing,
  as its text is lower in contrast than Omorfos's dark. Its light is a
  cool, neutral grey where Omorfos's is a warm cream, with Omorfos's
  light accents and signs and its glass at 89% (89% and 90% without
  focus): `--background #e9ebef`, `--surface #f6f7f9`, `--surface-dim
  #eceef1`, `--surface-raised #ffffff`, `--text #1f232b`, `--text-dim
  #525a68`, `--text-faint #858c99`, `--border #d4d8df`, `--border-faint
  #e2e5ea`, `--border-strong #6f7787`. The maintainer approved it by eye
  on 4 December, from the mock kept on the branch `mocks`, so Slate
  comes in both schemes.
- **Dusk is dropped**, by the maintainer on 4 December 2026: cream
  windows under navy bars needs two accents in one scheme, and is
  whole only over windows omorfos frames, as most programs draw their
  own titlebars, and would draw them cream.
- **High contrast** is a built-in theme of its own, in both schemes,
  held to the strictest test. The built-in themes need not answer
  `prefers-contrast`; a user's may.
- **Each theme is named, with a line under it** that says what it is,
  as "Slate, neutral grey", since its name alone says nothing to whoever
  cannot see the picture.
- **In this order**: `@media` and `appearance.theme`, with Omorfos made
  one sheet; then the accents per theme; then Slate; high contrast with
  its own item.

## Consequences

- The schemes stay two. The portal's 1 or 2, the welcome card's three
  choices, the wallpapers' and the pointer's pairs, and `auto` keep
  their shape. Findings 9 and 12 of the review need nothing more.
- With Dusk dropped, no part of the screen has colours apart from the
  rest, and no `--chrome-*` variables are added: findings 2, 3 and 8 of
  the review, which were Dusk's alone, go with it.
- The tests of contrast run over every scheme of every built-in theme
  (finding 7), and the list of themes is the one place a new one is
  added.
- `Theme::dark()` reads a part of a window, not the menu, so that what
  programs are told is what a window is drawn in, whatever a theme of
  the user's does to the menu (finding 1).
- The schema gains `appearance.theme` and its two words, additive
  (ADR 73). The guide's `theme.css.md` and `config.yaml.md`, DESIGN.md's
  "Colour", BRAND.md and ACCESSIBILITY.md change with it; the manual
  pages and completions are made again.
- A user's `theme.css` without `@media` draws as it does today.

## Risks

- A theme that says only one scheme leaves a user who chose the other
  with what they did not ask for. Programs are told what is drawn, so
  at least they match it.
- Every built-in theme and scheme is one more to hold to the contrast
  rules and to look at by eye; the tests do the first, the maintainer
  the second.

## How it is shown, once built

- A sheet with `@media (prefers-color-scheme: light) { :root { --text: red } }`
  draws text red in the light scheme and not in the dark.
- `@media (min-width: 800px)` is refused, with its line and column.
- With `reduce_motion`, a rule in `@media (prefers-reduced-motion: reduce)`
  holds.
- Omorfos drawn in each scheme looks as it does today, part by part.
- A theme of the user's that says only its dark, with `scheme: light`,
  draws its dark, and programs are told dark.
- Each named accent of each built-in theme is 3 to 1 on its grounds in
  each scheme; a colour of the user's own is advised against by the
  theme's grounds.

## Alternatives

- **Slate and Dusk as values of `appearance.scheme`**, as the mock had
  them. Every list of two schemes in the code grows; `auto` needs a key
  to say which two it turns between; and Dusk needs a second set of
  variables in Omorfos itself.
- **A scheme per file, laid over by the code**, as `light.css` is. A
  user's theme still cannot have two.
- **The terminal's eight as the accents' names.** As above.
- **Dusk, as a theme**: cream windows, with navy on the bar, titlebars
  and notifications. Dropped, as above.
- **High contrast as `prefers-contrast` answered by every theme.** More
  to keep, and each theme's look in the way of what high contrast is
  for.
