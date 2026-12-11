# 37. Who may do what

- Status: accepted
- Date: 2026-10-13

## Context

On X11 any program could read every key, see every window and act as the
user. Wayland's answer is that a program sees and controls only its own
windows, and anything more is a privilege the compositor grants.

omorfos grants several, and today to anyone who asks: any program may
put a surface on the screen as a panel or over everything, lock the
session, and list every window by title. More are coming that matter
more: capturing the screen, reading the clipboard at any time, typing
and clicking as the user, arranging the screens.

Two facts decide what can honestly be promised.

- **A program in a sandbox** (Flatpak and the like) cannot read the
  user's files or reach other programs. The compositor is one of the few
  ways out of the sandbox, so what it refuses there is truly refused.
- **A program not in a sandbox** runs as the user. It can already read
  the user's files, change the user's configuration, and start programs.
  Whatever the compositor refuses it, it can get by rewriting the file
  that says who is allowed. Refusing it is worth doing, to make
  privileges plain and to stop the careless and the casual, and it is
  not a wall.

## Decision

### Privilege comes from who started the program

The compositor grants a privilege to a program **it started itself, for
a role it was told to give**. Nothing is granted by a program's name,
its window's name or its process number, each of which a program can
choose or borrow.

- The compositor starts the program and hands it its connection. That
  connection, and no other, has the role.
- Components of ours are found beside the compositor's own executable,
  not by searching the user's `PATH`.
- A program started any other way, from a terminal or by another
  program, is an ordinary program.

### Three kinds of program

| | Ordinary windows, clipboard while it has focus, ask to be activated | Privileged things | The IPC socket |
|---|---|---|---|
| **Given a role** by the configuration | yes | what its role names, and nothing else | as now |
| **Ordinary**, not in a sandbox | yes | none; told how it could be given them | as now |
| **In a sandbox** | yes | none, ever; it asks the portals, which ask the user | cannot reach it |

A sandbox is recognised by `security-context-v1`, which is how the
sandbox itself tells the compositor "the programs on this connection are
mine, and this is the application". A program cannot say it of itself or
unsay it.

A program refused something is not shown that the thing exists. The user
is told once, among the notifications, what asked and how to allow it,
so that trying another panel is one line of configuration and not a
puzzle.

### The roles

A program is given roles where it is started, in `autostart` or where a
component is named:

```yaml
autostart:
  - run: [waybar]
    may: [panel]
```

| Role | What it may do | Who has it by default |
|---|---|---|
| `panel` | Put surfaces on the screen outside windows and keep room for them; list windows, and show, close and move them; know the workspaces | The bar, the dock, notifications |
| `overlay` | Cover the screen and take the keyboard while it does | The launcher |
| `lock` | Lock the session | `omorfos-lock`, and only one program at a time |
| `ask` | Show the sealed prompt (below) | `omorfos-ask` |
| `capture` | Take pictures of the screen and of windows | The portal backend, which asks the user each time |
| `clipboard` | Read and set the clipboard at any time | `omorfos-clipboard`, which keeps it, and the clipboard's history |
| `input` | Type and click as the user; see what is typed into fields, as an input method must | Nobody. An input method is given it by the user |
| `screens` | Arrange the screens; change their colour, as a night light does | Settings |

Every one of ours can be replaced: name another program for the role and
ours is not started.

### What is not left to roles

Some things protect the user from a program that has a role, or from one
that got it by rewriting the configuration. They are the compositor's
and no role alters them.

- **A mark while the screen is being captured.** The compositor draws
  it, in a corner, over everything, for as long as any program is taking
  pictures, whoever the program is and however it was allowed. The mark
  is left out of the pictures. The bar may say more; the mark does not
  depend on the bar. The pointer resting on it is told, in a tooltip of
  the compositor's own, which programs are taking pictures and of what,
  each by the name of its file as the system knows it, which a program
  cannot choose for itself as it can its title, or by the name of the
  desktop entry installed for that file (ADR 114). Over everything a
  program draws, that is: what the compositor draws of the mark and for
  it alone is over it (#235). Its tooltip and the compositor's own
  menus, the mark's list among them, are; and so is the pointer, whole
  and wherever it is, while it is a picture of the compositor's own,
  from its theme, as one asked for by name through `wp_cursor_shape_v1`
  is: small, and ours, it hides nothing. Which goes over is decided by
  whose picture it is, not where its hot spot is, as a rule by where
  cut the arrow in two at the mark's edge. A program's own picture of
  the pointer, which may be as large as 256 pixels across, stays under
  the mark wherever it is; one a program hides is hidden as before.
- **One locker.** While a session is locked nothing else is drawn or
  given input (ADR 14), and the lock is not lifted by anyone but the
  locker that holds it. A locker that dies leaves the session locked.
- **The sealed prompt cannot be imitated.** While something asks for a
  secret, the rest of the screen is dimmed and blurred by the
  compositor, which no program can do to the screen, and the keyboard
  goes to the prompt alone: no binding, no other program and no input
  method sees a key. A window that draws a password box is just a
  window, with the desktop sharp around it.
- **The edge that answers to a push** in a fullscreen workspace
  (ADR 36).
- **Keys typed into a window go to that window.** No role but `input`
  sees them, and `input` is shown in the same list as capture is: the
  user can always find out that something has it.
- **Focus is not taken.** A program may ask to be activated, and is, if
  the user just did something in the program that asks. Otherwise its
  window is marked as wanting attention. (Added 16 November 2026.) The
  same holds a menu that asks for the keyboard while it is up, an
  `xdg_popup` grab: it must give the serial of a press that went to its
  program, or one since, or it is closed at once. Else a program in the
  background would open a menu of a pixel and be given every key typed
  into the window the user is in.
- **When keys are typed is not told.** (Added 16 November 2026.) Any
  program may be told when the user has been away for a while, as a
  chat program sets its user away; but a program in a sandbox is told no
  sooner than after a minute, whatever it asks. Told after a few
  milliseconds, it would learn the moment each key is let go of in
  whatever window has the keyboard, and how someone types is enough to
  guess at what. A program outside a sandbox could learn as much in
  other ways, and is not held to it.

### Asking the user

- A program in a sandbox reaches privileges only through the portals,
  and the portal backend asks, with the sealed prompt, saying which
  application asks and for what. "Always for this application" can be
  chosen for sharing a screen, and is listed in Settings to be taken
  back. Nothing is remembered for typing as the user.
- A program not in a sandbox is never asked about with a prompt. A
  prompt for every panel and screenshot tool teaches saying yes; the
  configuration says who has what, in one place that can be read.
- (Added 16 November 2026.) The portal backend asks only for
  `xdg-desktop-portal`, the program with the name
  `org.freedesktop.portal.Desktop`, which knows which application asks.
  Any other program on the bus is refused what would put the prompt up,
  or take a question back or end a share: else it could have the prompt
  name any application it liked. The name an application is shown by is
  its identifier, or none if what is given is not written as one.

### Programs written for X11

They all speak through one X server and can read each other's windows,
keys and clipboard, as X11 has always allowed. They cannot see or reach
programs written for Wayland. The X server is an ordinary program here
and is given no role.

### The IPC socket

It stays as ADR 8 has it: the user's own programs may read the state and
ask for actions, among them starting a program. That makes it as
powerful as a shell, and it is guarded as one: owned by the user, closed
to others, and not reachable from a sandbox. A program given a role
through it gains nothing it could not have had by editing the
configuration.

## What was built first, and what it settled

The first three roles: `panel`, `overlay` and `lock`. The others are
names the configuration accepts, with nothing behind them yet.

**Handed over as what the program reads from.** The compositor makes
both ends of a connection, keeps one as a client it knows the roles of,
and gives the program the other as its standard input, with
`WAYLAND_SOCKET=0` to say so. Every Wayland program understands that.
Our own components take a copy of their standard input, which needs
nothing `unsafe`, as taking a descriptor by its number would.

**Refused, not hidden.** The decision had a refused program "not shown
that the thing exists", and also had the user told what asked. The two
do not go together: a program that is not shown a thing never asks for
it. For a program that is not in a sandbox, being told matters more, so
it is shown that panels and locking exist, asks, and is refused, and the
user is told once with what to write. The list of windows is the
exception: it is simply not offered to a program without the `panel`
role, since offering it is giving it.

**Hidden, in a sandbox.** A sandbox makes a place to connect of its own
and tells the compositor so (`security-context-v1`); whatever connects
there is inside it. Such a program is not shown panels, locking or the
list of windows at all. It could not be let have them by anything the
user writes, so there is nothing to tell the user, and a program that
sees less has less to try. It is not shown the way a sandbox is made
either, or it could make one and say it is some other program. What the
sandbox says the program is called is not kept yet: nothing reads it
until the portals do.

**Capture is refused like a panel, and marked.** An ordinary program
that asks for pictures of the screen is told there will be none, and the
user is told once what asked; a program in a sandbox is not shown that
pictures can be asked for. The mark is on the screen being captured from
the moment a program may take pictures of it until a second and a half
after it stops, so that one picture cannot be taken unseen. It is drawn
after a picture has been read back, which is what keeps it out of the
pictures without a second way of drawing the screen. While the session
is locked a picture asked for fails, and a program following the pointer
is told it has left and nothing more until the session is unlocked
(#362): where the pointer goes over the lock screen is not given either.

*Amended:* a picture of the screen is drawn whole in a picture
of its own, as one of a window by itself or of a turned screen was
already, not into what the screen is drawn into and read back from
there. On a graphics card the screen is drawn into two or three
pictures in turn, and only what changed since one was last shown is
drawn into it again; a picture drawn into it in between made that count
wrong, and what it had shown, a private window's picture or title among
anything else, was left in it to be read into the next picture and shown
on the screen. Drawing it whole costs a drawing of the screen for each
picture taken, which is only while one is.

**The pointer by itself goes to the same programs.** One that may take
pictures may also follow the pointer over a screen: it is told when the
pointer comes over it and leaves, where it is in the screen's pixels,
and where its position is in its picture, and given that picture, the
theme's own pixels as they are loaded, at the top left of a square as
large as any pointer, so that nothing is drawn to give it. A pointer an
application draws itself, as every program written for X11 does, is
drawn again by itself, by the renderer that draws the screen, into a
square of its own that is read back: reading what the application drew
straight from its memory would take a second `unsafe` block. It is drawn
only while a program takes pictures of the pointer, and only when the
application changes it, comes to give it, or the pointer goes to a screen
of another scale; a picture asked for meanwhile waits for it, and until
the first is drawn the pointer is said to be the ordinary one. Following
the pointer does not set the mark;
what it is followed for, a picture of the screen, does.

**The clipboard at any time is not offered, like the list of windows.**
A program without the `clipboard` role is not shown
`ext-data-control-v1` at all, in a sandbox or out of one: what is copied
has passwords in it, and offering it is giving it. So nothing is refused
and the user is told nothing; a program that needs it and has not got
it says so itself, as `omorfos-screenshot` does.

**`overlay` is the keyboard.** It was to be "cover the screen and take
the keyboard". Which layer a surface is on does not say whether it
covers the screen, and the notifications that come with omorfos are on
the top layer of all without covering anything. So any layer is the
`panel` role's, and `overlay` adds the one thing that reaches further:
taking the keyboard from whatever has it.

**`spawn` takes `may` too**, in a key binding or a menu entry, since
those are the configuration as much as `autostart` is.

**Locking has an action.** With locking refused to ordinary programs, a
key bound to `spawn: [swaylock]` and an idle daemon that starts a locker
both stop working. `locker` in the configuration names the program and
the `lock` action starts it with the role, from a key or over IPC, which
is what an idle daemon is now told to do.

**A socket can be served with roles.** `Session::serve` takes the roles
its clients have. The session's own socket is served with none. It is
there for tests, which run a component against a socket as a user would
have before this, and for whoever builds on the library.

## Alternatives

- **Leave it open, as most small compositors do.** Any program that runs
  can then show a false lock screen or record the screen unseen.
- **Know programs by their executable.** The compositor can learn which
  file a connected program is. But a program not in a sandbox can make a
  trusted file do its bidding, so this is the same soft line as now with
  more to go wrong, and it breaks for scripts and wrappers.
- **Ask about everything.** See above: it teaches yes.
- **Trust only ours.** Then omorfos could not be given another panel or
  launcher, which ADR 18 promises.

## Consequences

- Programs that work today by being started from a terminal, a panel or
  a wallpaper setter tried by hand, stop until they are named in the
  configuration. The notification that says how is part of this, not an
  extra.
- `autostart` entries gain `may`, and components gain a place to be
  replaced. The compositor starts components by handing them their
  connection, not by their finding the socket.
- Every privileged protocol is behind a check of the role, in one place,
  and a protocol added later is refused to everyone until it is given
  to a role.
- The portal backend and `omorfos-ask` (ADR 35) carry the asking.
- The mark for capture is drawn by the compositor and is tested as
  pixels: there while a capture is live, gone after, absent from the
  capture.
- What is promised is written in the guide as it is here: a hard line
  round sandboxes, a plain and honest one round everything else.

## Addendum, 2 December 2026: what `input` does, and attention, as built

The accessibility review of 26 November 2026 (#180, findings 13, 11 and
25) found two lines above that say more than is so.

**`input` types; it does not click.** The table gives it "type and
click as the user". What it is given is to be an input method
(`zwp_input_method_manager_v2`) and a virtual keyboard
(`zwp_virtual_keyboard_manager_v1`); no program, with the role or
without, is offered a pointer of its own to drive, so a tool that
clicks for its user cannot be written for omorfos yet. That is finding
13's, to be an ADR of its own.

**A window refused the keyboard is not marked.** "Otherwise its window
is marked as wanting attention" is what is meant, not what is built: an
activation without a press or key of the user's is refused, and nothing
follows. The desktop has no state for wanting attention, nothing on the
bar or the titlebar shows one, and an X11 window's hint that it is
urgent is not read. That is finding 11's.

## Addendum, 11 December 2026: a window that wants attention is marked

As the maintainer decided on 11 December 2026 (#396, finding 11 of the
review of 26 November 2026), what the line above means is now built,
on the titlebar and in the panel.

- **What wants attention.** A window whose program asked for it to be
  activated without the right to move focus, and a window of a program
  written for X11 whose hints say it is urgent (ICCCM's `UrgencyHint`,
  read as it joins the desktop and whenever its hints change; its
  program unsetting it takes the wish back). ICCCM leaves unsetting it to
  the program: one that leaves it set once its window has had focus, and
  writes its hints again later, for a new icon, is taken to want
  attention again. `_NET_WM_STATE_DEMANDS_ATTENTION` is not read, as
  Smithay does not pass it on.
- **Until it has focus.** The focused window cannot want attention, and
  one that wanted it stops as soon as it is the shown tab of the focused
  frame, however it came to be: a tab not shown in a focused frame still
  wants it. It is a mark on the window in the desktop model, gone with
  it, and not kept across the compositor being started anew (ADR 60):
  a program written for X11 still urgent says so again as its window
  joins the new desktop; one written for Wayland does not.
- **What is drawn.** A bell, Lucide's `bell`, before the title on the
  window's tab, in the title's colour: a shape, as DESIGN.md asks of
  what says a state. The panel draws one before the window's title on
  its button, and on the button of its workspace while any window there
  wants attention, so that one on a workspace not shown is seen too.
  The state over IPC says it as each window's `attention`, false from a
  compositor that does not say, and which workspace a window is on as
  its `workspace_id`, so that of the workspaces made for windows, each
  numbered 0, the one rung is the window's own, a dialog over its
  windows too; it is no more than the panel needs, as a program with the
  `panel` role already knows each window.

**A token without the right is kept.** Smithay drops a token
`token_created` refuses, so that its activation never comes to the
compositor and there is nothing to mark. Every token is now kept, and
one made without the right is marked so as it is made. Used, it marks
its window; it never moves focus, nor counts as asking for a window
before it opens, by activation or named in `_NET_STARTUP_ID`: such a
window is shown as any nobody asked for is. Tokens without the right are
kept within a bound of their own: as each token is made, those of each
kind beyond the 32 newest, and those made more than a minute before, are
forgotten, so that 33 of the kind made last stay until the next is made;
and where it is used, one made more than a minute before is used as one
without the right, with or without it, as is a window activated with one
before it opens that opens more than a minute after (#397).
A program making them without end pushes out none that has the right, as
one the launcher hands a program it starts; those omorfos makes for the
programs it starts count towards no bound until a program makes one.
A program written for Wayland can mark only its own windows: the surface
it activates is an object of its own connection. One written for X11
can mark another's, or unmark it, by writing its hints, as any X client
may write any window's properties; that is the reach ADR 37 already
gives programs written for X11 over each other.
