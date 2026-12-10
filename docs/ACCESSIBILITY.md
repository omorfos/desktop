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
  6pt to 72pt (`font-size` in `theme.css`), as can every colour. A
  question's rows, a tooltip's, the notice's, the password box's, About's
  and the words under an arrangement's pictures grow with their text.
  The lock screen does not yet: its time and name keep sizes of their
  own whatever the theme says, and its lines, field and tooltip cut
  larger text at a height fixed in it (#180).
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
- The root menu and a window's menu, once open, are steered with the
  arrows, Enter and Escape. Neither has a key as built in: they are
  opened by a right click, on the desktop and on a titlebar, or by the
  actions `show_menu` and `window_menu` on keys of your own. Programs are
  switched with Alt and Tab, and one program's windows with Alt and
  the key above Tab (ADR 125). The launcher is typed into.
- The lock screen and the administrator's prompt are used with Tab,
  Shift and Tab, Enter and Escape. On the lock screen, a question that
  would end the session is answered no by Enter unless you move to yes.
  Under its field, what went wrong is said in words after a sign, and a
  line of its own says so while Caps Lock is on. An eye at the end of
  the field shows what is typed and hides it again; with one screen it
  is reached with Tab, but with more than one only the pointer opens
  it, so that it is not opened on a screen the keyboard user cannot see
  (ADR 52; open for the maintainer).
  Where the keyboard has more than one layout, the one typed with is
  named beside the field, and the key bound to `next_layout` changes it
  while the screen is locked.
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
- Two presses count as a double click within as long as you set, from
  200 to 2000 milliseconds (`mouse.double_click`, 400 unless set).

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
- **Text larger in programs, and high contrast, told to them.** The
  settings portal tells programs the font, the pointer's size and
  reduced motion, but no factor to scale text by, and its `contrast` is
  always 0, whatever the theme.
- **A magnifier**, **sticky keys** and **slow keys**.
- **Keys struck twice passed over** (bounce keys), for a hand that
  shakes: every press is taken.
- **The pointer moved by keys** (mouse keys), for anyone with no
  pointing device: the desktop's own parts can be worked from the
  keyboard, but nothing moves the pointer.
- **A press made by resting the pointer**, for anyone who cannot press
  a button: nothing makes one, and no program may make one either, as
  no program is offered a pointer of its own to drive.
- **The buttons changed over, and a drag locked**, for one hand or a
  hand that cannot hold a button down: a mouse and a touchpad are given
  their speed, acceleration, the way they scroll and tapping, and none
  of the other settings libinput has.
- **Caps Lock and Num Lock said.** Only the lock screen says Caps Lock
  is on, in words; the boxes that ask for a password do not, nothing
  says Num Lock, and nothing is said aloud.
- **Where the pointer is, shown on asking**, for low vision: it can be
  made larger, up to 128 pixels, and nothing else.
- **Colours told apart without colour, and filters for them**: nothing
  of omorfos's changes the colours of the screen but the night light.
- **A text cursor that is thicker**: it is one unit wide; it blinks
  unless motion is reduced.
- **The bell, seen or heard.** A program's bell, a terminal's among
  them, is not shown, and programs are not offered a way to ring one
  (`xdg-system-bell`). omorfos makes no sound of its own at all, as when
  the session is ready, is locked or asks something.
- **Notifications held back for a while**, for attention: they can only
  be turned off altogether (`notifications.enabled`).
- **Before logging in.** omorfos has no screen of its own to log in at,
  so none of the above can be had before logging in, and none of it can
  be changed from the lock screen.
- **An on-screen keyboard.**
- **Everything from the keyboard**: notifications are reached through the
  action `focus_notifications`, which no key is bound to until the
  defaults are reviewed; the root menu and a window's menu have no key
  either (above).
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
