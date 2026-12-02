# 125. Super is the desktop's alone, and Ctrl the programs'

- Status: accepted, on 1 December 2026
- Date: 2026-12-01
- Takes the place of: [ADR 78](0078-super-belongs-to-the-desktop.md) and
  [ADR 101](0101-super-drives-the-desktop-and-the-ordinary-way-is-a-setting.md)
- Amended by: [ADR 119](0119-what-the-box-that-asks-for-a-secret-says.md), for Super and a program that
  asks for every key

## Context

ADR 78 gave Super to the desktop, and handed a chord with Super that
nothing binds to the program as Ctrl, so that Super+C copies as Cmd+C
does on a Mac. ADR 101 took that further, the Mac's way first, with the
ordinary way, Ctrl and Alt as Windows, GNOME and KDE have them, as a
setting beside it.

Handing Super on as Ctrl only works where omorfos knows what the program
does with that Ctrl. Terminals stop a command with Ctrl+C and copy with
Ctrl+Shift+C, so they are given Ctrl+Shift instead, from a list,
`keyboard.terminals`. Tried by hand on 1 December 2026 (#290), `xterm`,
on that list, binds nothing to Ctrl+Shift+C and reads it as Ctrl+C:
Super+C stopped the command it was meant to copy from. Other programs
will differ in other ways, and a list of how each does cannot be kept
for every program there is and will be.

What would end the guessing is a way for omorfos to ask a program to
copy, paste, undo, save or reload by name, not by a chord. On
1 December 2026 there is none a program supports today:

- **Wayland's desktop actions**, wayland-protocols!478,
  `xx-desktop-actions-v1`, is that, with about 45 actions named, cut,
  copy, paste, undo, redo, save, reload, close, search and select all
  among them. It is a draft, opened in December 2025 and not changed
  since, whose author does not mean to push it on unless others want it.
  As it stands it cannot be built: its XML does not parse (a tag left
  open at line 216), and every action has the value 0. No program
  speaks it.
- **GTK's actions over D-Bus** (`org.gtk.Actions`) are GTK's programs'
  alone, under names each program chooses, and GLib calls the interface
  its own detail.
- **Accessibility's editable text** (AT-SPI `EditableText`) copies, cuts
  and pastes in a field, and nothing else: no undo, save or reload.
- **A program's menus, exported** (DBusMenu, for a global menu), are
  named in the user's language, and on Wayland exported by hardly any
  program but Qt's.

So the maintainer decided, on 1 December 2026: Super stops standing for
Command.

## Decision

**Super is omorfos's alone, Ctrl and Alt are the programs', and there is
one way, not two.**

- **A chord with Super is never handed to a program**, as Ctrl or as it
  is. One that nothing binds does nothing. What Super does is omorfos's
  to choose, and there is room on it for more of omorfos as it grows. A
  program that asks for every
  key (`keyboard-shortcuts-inhibit`) is still given them, as before, and
  `Super+Escape` still takes them back (amended by ADR 119: every key but
  those with Super, so that a fake of the box that asks cannot take it).
- **A chord with Ctrl or Alt reaches the program as typed**, but for the
  few that are the desktop's below. Ctrl+C copies where the program
  copies with it and stops a command in a terminal, as the program
  decides.
- **The shell's own fields**, in the launcher, the lock screen and the
  boxes that ask for a password, read Ctrl as every program does:
  Ctrl+C, X, V, A and Z copy, cut, paste, choose all and undo. The
  launcher's modes stay on Super with a digit while it is open, as
  Super is omorfos's and the launcher is too.

The bindings, from the ordinary way's and the Mac's way's where they
do not clash, **one chord to each action**: two chords that do the same
are one to learn and one in the way of a binding of one's own. A key
of the keyboard's own, as the lock key, Print, the Display key or
Mission Control, is not counted a second chord, as not every keyboard
has it.

- **Switching: Alt+Tab** switches programs, as Super+Tab did, and
  Alt+Shift+Tab goes back; **Alt+\`** goes to the next window of the
  program in front, and Alt+Shift+\` to the one before, so that between
  them every window is reached. Super+Tab and Super+\` are no longer
  bound. (This said "switches windows" when it was accepted; settled as
  programs by the maintainer on 2 December 2026, as it was built.)
- **Closing: Super+W** closes the window, as `close` does, and **Super+Q**
  asks every window of the program to close, `close_program`, as now.
  Alt+F4 is no longer bound.
- **Locking: Super+L**, as GNOME, KDE and Windows have it, and the
  keyboard's own lock key (`XF86ScreenSaver`); Super+Ctrl+Q is no
  longer bound. ADR 101 kept Super+L off because it would have
  reached a browser as Ctrl+L, its address bar; nothing is handed on now.
  **The locker is `omorfos-lock` unless the configuration names
  another**, where today there is none until `locker` is written, so that
  locking works on a session with nothing written; `locker: null`
  written still means no locker.
- **Super with the arrows goes to the ends of the line and of the
  text**, as now: Super+Left and Right are Home and End, Super+Up and
  Down are Ctrl+Home and Ctrl+End, and with Shift they choose as they
  go. This is the one place a chord with Super reaches a program, and
  not as Super or as Ctrl: omorfos does the moving, by the keys that
  move so in every program, the same in a terminal, so no list of
  programs is needed. The shell's own fields read them so too.
- **The rest stays where it is**: the launcher on Super+Space, the
  terminal on Super+Return, the card of the keys on Super+?, the
  workspaces on Super with a digit and Super+Ctrl+Left and Right, the
  overview on Super+Ctrl+Up, the halves on Super+Alt+Left and Right,
  minimizing and hiding on Super+M and Super+H, full screen on
  Super+Ctrl+F, logging out on Super+Shift+Q, the pictures of the
  screen, the media keys. Super+Shift+5, which starts the same picker as
  Super+Shift+4, is no longer bound.

What goes, and with it the code that reads it:

- `keyboard.super_as_ctrl` and `keyboard.terminals` in `config.yaml`:
  nothing is handed on, so there is nothing to choose and no terminal to
  know.
- `defaults: ordinary` in `keys.yaml`: there is one way.
- Super read as Command in the shell's fields, but for the arrows.

They are taken away outright, not read and passed over with a notice
as ADR 101 said for `super_as_ctrl`: omorfos has not been released, so
there is no file written for a version before this one to keep loading,
and the code and tests that would read them for nothing are spared. A
`config.yaml` or `keys.yaml` that still names one is a mistake, said as
any other is.

Lines go from `schemas/promised.txt`, so this is a breaking change
(ADR 73), and the release that makes it says so. As built, nothing hands
a key on to a program as another, so Super+C and the rest cannot be had
back by a binding; the release says to copy with Ctrl, as programs do.

## Not decided here

- **Implementing the desktop actions now.** It is the only way that
  would let omorfos ask a program to undo or save, and omorfos speaking
  it would show the draft working. But it cannot be built as it is: to
  speak it now omorfos would have to mend it, which is making a protocol
  of our own under its name ([ADR 99](0099-standards-before-inventions.md)),
  with no program but our own to try it with. Proposed instead: it goes
  into [STANDARDS.md](../STANDARDS.md) as one to watch; once omorfos is
  released, the maintainer says on the merge request that omorfos would
  speak it, and what it needs to be built; omorfos speaks it once it
  can be, its own fields first.

## Alternatives

- **Keeping the Mac's way, with the terminals' list made longer.** Every
  list of how programs read Ctrl is wrong for some program, and the
  wrong ones stop commands.
- **Copying and pasting done by omorfos itself**: Super+C putting what is
  selected on the clipboard, Super+V typing the clipboard in as an input
  method. It would make those two safe everywhere, but leaves undo, save
  and the rest to the program's Ctrl anyway, types a line break into a
  terminal as Enter, which runs what is pasted, and gets in the way of an
  input method of the user's.
- **Keeping both ways, ordinary the default.** Two ways are two sets of
  bindings, two manuals and two of every test, for a way the maintainer
  no longer wants.
- **A chord with Super that nothing binds handed to the program as it
  is**, as the ordinary way does today. A program could then bind Super
  and have it taken from it by the next binding omorfos adds.

## Consequences

- #290 is gone with the terminals' list: nothing is handed to `xterm`.
- Keys move under hands already: Super+C, V, X, Z, A, S, F, T, W and the
  rest no longer reach programs; Super+W closes a window rather than a
  tab; Super+Tab no longer switches. The release says so.
- The welcome card, the card of the keys, the manual pages and the guide
  each lose the second way, and the tests of both ways become one.
- The code that hands Super on as Ctrl (`super_as_ctrl`, the terminals'
  match) and the ordinary way's bindings go, with their tests; Super
  with the arrows stays.
- A session with nothing written locks with `omorfos-lock`, on Super+L,
  where it could not lock at all.
