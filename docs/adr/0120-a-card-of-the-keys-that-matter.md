# 120. A card of the keys that matter

- Status: accepted
- Date: 2026-11-29

## Context

What was asked, by the maintainer on 25 November 2026 (#147): "a card
like 'About', opened by a new action (`show_keys`), with no key of its
own until one is chosen, listing the most important bindings grouped as
the guide's first page does: programs and windows, workspaces, the
screen, the session. It is worked out from the bindings in force each
time it is shown, and drawn again if they change while it is up, so that
`defaults: ordinary` (#133), a change to keys.yaml, or one made by
Settings is in it at once. Translated as 'About' is; in the root menu."

What exists. The guide's first page has a table of the keys that matter;
a test holds each key in it to the built-in bindings. The welcome card
has a step of four of them, worked out from the bindings as it starts.
The menus show beside a row the keys of its action, as they are bound
when the menu opens. GNOME has a window of shortcuts each program may
give, and lists the desktop's own in Settings; macOS lists them in
System Settings only; KDE has a sheet of them, opened by a key, for some
programs. None shows the desktop's own keys, as they are bound, at a
key's distance.

## Decision

**`show_keys` shows "About"'s card with the keys that matter in it, in
four groups, as they are bound; asked again, or at Escape, it goes.**

- **One card.** It is "About"'s card, showing another list: the same
  place in the middle of the screen it was asked on, the same glass,
  the same way of scrolling a list taller than the screen, the same
  button that closes it on its top corner, and the same keys: Escape, a
  click beside it, its button and asking again put it away. It has no
  mark, version or button that copies. Asked for while "About" is
  shown, it takes its place, and "About" asked for takes its; there is
  one card of the two at a time. It is not shown on a locked session.
- **Its look.** It is drawn with "About"'s parts of the theme: its
  heading as `about-heading`, a group's heading the same, the keys as
  `about-detail`, what they do as `about`. A part of its own, with each
  key drawn as a key, as the menus draw them, can come once the theme's
  parts are drawn anew (#180, finding 22; #249); until then a theme that
  changes "About" changes it.
- **What it lists.** `omorfos_config::matter` lists the actions, each in
  its group, in the order of the guide's first page, with the words that
  say what each does: a test holds each key of that page to a row of the
  list. Each row's keys are drawn as keys, in boxes of the theme's
  `dialog.about > kbd`, Super, Ctrl, Alt, Shift, the arrows, Enter, Tab,
  Backspace and the space bar by the menus' signs, and the rest by the
  name printed on the key, as Esc or Page Down (#249); or, with
  `appearance.key_names: words`, every key by its name, the space bar and
  the arrows in the user's language (#272); of two bindings of one
  action, the one with Super, as the welcome card does, which
  works its rows out the same way. An action bound to nothing is left
  out, and so is a group with nothing left in it. Copying is said as the
  keyboard does it, as `Config::copying` works it out for this card, the
  welcome card and the keyboard alike: with Super while `super_as_ctrl`
  is on and the bindings are not the ordinary way's; with Ctrl in the
  ordinary way, in which Super with C reaches the program as it is; and
  not at all where Super is left alone in a Mac's way (#254).
- **As they are bound.** It is worked out from the bindings in force as
  it is painted, and painted again whenever they differ from those it
  was painted with, while it is up.
- **Where it is.** In the built-in root menu, as "Keyboard shortcuts",
  after "About omorfos"; `show_keys` has no key until one is chosen.
  Taken out of the root menu again on 30 November 2026, by the
  maintainer's word, as not needed there for now: `show_keys` is offered
  by nothing built in until a key or an entry of `menu.yaml` is given it.
  Then given `Super+?`, as `Super+Shift+slash`, in the Mac's way, the
  same day, by the maintainer's word, as `?` asks for help in many
  programs; the ordinary way leaves Super's chords to programs (ADR 101),
  and has no key for it.

## Consequences

- One thing to scroll, put away and point at, and its tests, serves
  both; but the card cannot be laid out otherwise than "About" without
  being parted from it again.
- A key bound in `keys.yaml` to something not in the list is not shown:
  the card is of what matters, not every key. Every key is in the table
  of the guide.
- The list is in the configuration's crate, beside the bindings, so the
  welcome card and the compositor read the same, and the guide is held
  to it.
