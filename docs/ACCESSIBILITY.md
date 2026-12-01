# Accessibility

omorfos is to be usable by everyone who uses a computer, however they see,
move or read. That is part of how it is designed, not added after:
[docs/DESIGN.md](DESIGN.md) puts legibility before looks, measures
the contrast of every colour it names, never lets colour be the only sign
of something, and asks of every new part whether it can be worked with
the keyboard alone.

omorfos is early, and not all of that is there yet. This says what there
is, what is not there yet, and how to tell us what stands in your way.

## What there is

**Seeing**

- Everything can be drawn larger, by a scale for each screen of 1 to 4 in
  steps of a quarter (`output.scale`, and `scale` under `outputs`). Each
  of these settings can be set without opening the file, as
  `omorfosctl config set output.scale 2`.
- The text of the desktop's parts can be set larger in the theme, from
  6pt to 72pt (`font-size` in `theme.css`), as can every colour.
- The pointer can be from 8 to 128 pixels, in any cursor theme installed
  (`cursor.size` and `cursor.theme`).
- The colours of the design language are measured as WCAG 2 does: text at
  least 4.5 to 1 on what it is on, and the edge of what takes input at
  least 3 to 1. The built-in theme is drawn in them, in both schemes,
  and a theme of your own can set any colour. An accent of your own
  (`appearance.accent`) is used as you choose it, and you are advised where
  it is under 3 to 1, too faint for the ring round what the keyboard is
  on, in the session's log and by `omorfosctl config check`; what is written on it is read at 4.5.
- Glass, and what is blurred behind it, is made solid with
  `appearance.reduce_transparency` in `config.yaml`, or
  `omorfosctl config set appearance.reduce_transparency true`.

**Movement**

- `appearance.reduce_motion` in `config.yaml` has nothing move: what
  comes and goes only fades. Applications that ask are told of it,
  through the settings portal, so that they can do the same.
- Every change of colour, fade and movement of the desktop's parts that
  the theme times is turned off with `* { transition: none; }` in
  `theme.css`, and one picture of the wallpaper changes into the next at
  once with `wallpaper.fade: 0`. The slide between workspaces, the
  switcher's turn and the overview read no theme: `reduce_motion` keeps
  them still.

**The keyboard**

- Every action of the desktop can be bound to a key, and chains of keys,
  in `keys.yaml`. Keys repeat as fast and as soon as you set
  (`keyboard.repeat_rate` and `keyboard.repeat_delay` in `config.yaml`),
  or not at all.
- The menus and the card of the keys show Super, Ctrl, Alt, Shift, the
  arrows, Enter, Tab, Backspace and the space bar as signs, as a Mac
  does. `appearance.key_names: words` in `config.yaml` names every key
  instead, as "Super+Shift+Enter", for anyone who finds the signs hard to
  read; the space bar and the arrows are said in your language.
- In the boxes that ask, for a password or about what a program wants,
  the button the keyboard is on has a ring of the accent round it as
  well as its colour.
- The root menu and a window's menu are steered with the arrows, Enter
  and Escape; windows are switched with Alt and Tab; the launcher is
  typed into.
- The lock screen and the administrator's prompt are used with Tab,
  Shift and Tab, Enter and Escape. On the lock screen, a question that
  would end the session is answered no by Enter unless you move to yes.
- "About", the card of the keys and the welcome card are used with Tab
  and Shift and Tab, which walk the button that closes each first, then
  Copy on "About", the list where it scrolls and a row cut short, or the
  welcome card's choices and buttons, with a ring of the accent round
  what the keyboard is on once a key has moved it; Enter or the space bar
  presses it, and Escape puts the card away. On the welcome card the
  arrows go among the choices of a step, Up and Down a row at a time. The
  pointer is a hand over what a press does something with. The welcome
  card's steps are told by the shape of their dots as well as their
  colour.
- The pictures and windows to share or take a picture of are picked with
  the keyboard as well as the pointer.
- The fields for a password take Backspace held down, which goes on
  taking out as keys repeat, and Ctrl and A, or Super and A, to choose
  all of what was typed; each has a line where the next character goes.
- Languages that are written through an input method can be.

**The pointer**

- A mouse and a touchpad are set apart: speed, acceleration, the way they
  scroll, and tapping to click.

## What is not there yet

These are on the [roadmap](ROADMAP.md), and some are waited on by
others:

- **Screen readers.** Nothing the desktop draws itself is told to one yet:
  the panel, the menus, the launcher, the lock screen and the
  administrator's prompt are pictures to it. Programs that speak to a
  screen reader themselves, as GTK and Qt programs do, may be read by one
  such as Orca, but that has not been tried, and Orca's own keys are not
  yet given to it. This is the largest gap, and it waits on how the
  desktop's parts are to be written.
- **Settings for those who need them**: high contrast and larger text as
  settings of their own, which applications are told of, rather than by
  writing a theme, as reduced motion is. High contrast is to be black and
  white surfaces, `--border-strong` for every edge, a ring on the window
  with focus, and signs on the titlebar's buttons always.
- **A magnifier**, **sticky keys** and **slow keys**.
- **An on-screen keyboard.**
- **Everything from the keyboard**: notifications are reached through the
  action `focus_notifications`, which no key is bound to until the
  defaults are reviewed.
- **A window's focus shown by more than colour and shadow.** The window
  with focus has its titlebar, its text and its buttons in other colours,
  and its shadow deeper; its edge is the same as every window's. A ring
  round it comes with high contrast, which is not there yet.

## Telling us

If something in omorfos stands in your way, open an
[issue](https://github.com/omorfos/desktop/issues/new/choose) and say that
it is about accessibility. Say what you were trying to do, what you use
to do it, such as a screen reader, a magnifier, a switch or only the
keyboard, and what happened. Such an issue is taken as a bug, not a wish:
something omorfos should do and does not.

A change that touches what is drawn is held to the same: see
[CONTRIBUTING.md](CONTRIBUTING.md).
