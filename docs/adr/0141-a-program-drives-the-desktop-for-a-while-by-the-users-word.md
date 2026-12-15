# 141. A program drives the desktop for a while, by the user's word

- Status: accepted, on 15 December 2026
- Date: 2026-12-15
- Issue: [#412](https://github.com/omorfos/desktop/issues/412)

## Context

Much of what is under "To be tried by hand" on the roadmap is a person
looking at the screen, doing one thing, looking again and saying what
changed: a corner of a window dragged a fraction of a cell (#373), a
menu opened and a shortcut pressed, a screen shared, the compositor
started anew and the screen shared again (#139, #263). An agent could do
the looking and the doing, if it could see the screen and drive the
pointer and the keys, and the maintainer could let it for a short while,
once, rather than click for it.

Nothing lets it. ADR 37 gives no program a pointer of its own to drive:
the `input` role is an input method and a virtual keyboard, and its keys
go to whatever has the keyboard without passing the compositor's
bindings (its addendum of 2 December 2026). Roles are given by the
configuration to a program the compositor starts, for good; an agent's
tools are started by the agent. Pictures of the screen are the `capture`
role's, which is the same.

Finding 13 of the accessibility review of 26 November 2026 (#180) asks
for the same thing from the other side: tools that drive the pointer and
the keys for a person who cannot, which need a virtual pointer, and an
ADR for a role for assistive tools, which is still to come.

What there is to drive a desktop with, by ADR 99's order:

- **The RemoteDesktop portal, with libei.** A freedesktop
  specification. A program asks `xdg-desktop-portal` for a session, for
  which devices (keyboard, pointer, touchscreen) and, through the
  ScreenCast portal on the same session, which screens to be shown; the
  desktop asks the user; since its second version the program is given
  a socket, by a call of its own, that speaks libei's protocol, on which
  the compositor offers it devices to send keys, presses and movements
  through, each pointer's region being a screen's place and scale.
  GNOME and KDE serve it; remote desktops, input-sharing tools and
  test harnesses speak it. `reis`, a crate of pure Rust, speaks both its
  ends.
- **wlroots' `virtual-pointer`**, beside the virtual keyboard omorfos
  has. A family's own protocol (the review of 20 November 2026 found
  sway, niri and Hyprland offer it, and GNOME, KDE and COSMIC do not),
  given to whatever binds it, with no question to the user and nothing
  that ends it.
- **omorfos's own IPC**, with requests to move, click and type. Quickest,
  and of no use to any program but ours.

Two facts from ADR 37 bound what can honestly be promised. A program in
a sandbox reaches nothing of this but through the portal, which asks.
A program not in one runs as the user, and could already give itself
`input` by editing the configuration or asking over the IPC socket to
start a program with it. The grant below does not wall that off. It
makes driving the desktop something the user said yes to, can see, and
can stop, and keeps it from being given by anything else: an agent's
own permission to call a tool, as OpenCode's, is not the desktop's
word.

What the grant shares with the user is the harder part. There is one
seat, one keyboard state and one pointer: a key the program lets go of
is let go of for the user too, unless something keeps them apart, and
the desktop's questions are answered by whoever presses first.

## Decision

**A program drives the desktop through the RemoteDesktop portal and
libei, asked of the user each time, for a while, and the compositor
holds it to that.**

### Asked for through the portal

`xdg-desktop-portal-omorfos` answers
`org.freedesktop.impl.portal.RemoteDesktop`, at its second version,
with the keyboard and the pointer; not a touchscreen, which omorfos does
not have yet. Pictures are asked for as the specification has it: the
ScreenCast portal's sources selected on the same session, given as a
PipeWire stream that ends with it, each stream carrying the
`mapping_id` of the libei region it is the picture of, so that a point
in a picture is found in its region without guessing which is which. No
interface of omorfos's own is offered to programs for any of it. The
interface's older way, a call over D-Bus for each key and movement
(`NotifyPointerMotion` and the rest), fails: what is sent goes by libei
alone, so that it is held in one place. A session gives no clipboard:
`clipboard_enabled` is false, and the Clipboard portal is not answered.

It is listed in both files that say which backend answers what,
`omorfos.portal` and `omorfos-portals.conf`. The backend answers calls of
an interface only from `xdg-desktop-portal`, as it already does for four
(ADR 37, "Asking the user"), and from now on refuses by default: every
interface but those open to all today is the portal's alone, so that one
added later is not open to every program on the bus until someone
remembers to close it. Those open to all stay so, each held by a test of
a caller that is not the portal: the settings, Inhibit, the screen saver
(`org.freedesktop.ScreenSaver`, which Chromium, Electron, VLC and
programs written for X11 call directly), and D-Bus's own `Properties`,
`Introspectable` and `Peer`.

**Off unless turned on.** `config.yaml` gains, under `portals`,

```yaml
portals:
  remote_desktop: { enabled: false, minutes: 15 }
```

The compositor reads both from its own configuration and holds the
backend to them: off, no grant is made, whatever the backend asks; on,
none lasts longer than `minutes`, from 1 to 60. The backend refuses a
session while it is off, and puts nothing to the user: a desktop that is
never driven has no question to learn to say yes to.

**Asked each time, and never remembered.** Starting a session asks the
user, saying which program asks; what it would have (the keyboard, the
pointer, which screens it would be shown); and for how long. This is an
exception to ADR 37, by which a program outside a sandbox is never
asked, its roles being written in the configuration: a grant is for a
program the agent starts, which the configuration cannot name, and
asking is the only word the user can give for it. Nothing is offered
"always": a `persist_mode` asked for is taken as 0, and no
`restore_data` is given or read. What may type as the user is not
remembered (ADR 37), and a program whose grant has ended cannot have it
back by connecting again.

**Named as the system knows it.** Whether a program is in a sandbox is
decided as `xdg-desktop-portal` decides it, by the process the bus names
for the caller, held by the descriptor the bus gives for it and not by
its number, which may be another's by the time it is read: a Flatpak's
has `.flatpak-info` at its root. A program in a sandbox is named by what
its sandbox calls it, as the portal passes on. A program outside one is
named by its file, as the mark for capture names one (ADR 114), shown
as it is and never through a desktop entry's name or icon. Having an id
decides nothing: `xdg-desktop-portal` gives a program outside a sandbox
one it chooses, by the name of the unit it was started in or by saying
it. A program outside a sandbox can still pose as another by a copy of
itself under that one's name; the question says only what file asks.

### Held by the compositor

**The compositor makes each grant, and nothing else does.** The backend
asks for one over its own Wayland connection, by a request of a small
protocol of omorfos's own, `omorfos_grant_manager_v1`, offered to the
one program the compositor started to answer the portals, whichever
program the configuration names for it, and to no other. It is a
protocol between two parts of omorfos, as GNOME's portal and Mutter
speak over a D-Bus interface of their own, and none is agreed for it
(ADR 99). It goes over the Wayland connection, and not a channel beside
it as the recorder's, because the backend is kept by the relay through a
change of compositor (ADR 60) and the next compositor can reach it only
there: the relay knows the protocol, passes the socket it carries, and
keeps nothing of it, there being nothing to make again (`protocols.rs`
says so). The next compositor knows the backend again by the name the
one before wrote for it in the desk, `portal`, matched to the part the
relay hands over by its process (`desk_back`, `insert_part`): a part
with no such name, one the configuration started, which is never given
it, and one handed only with the portal's roles are not offered the
protocol, and there is no falling back to roles, as there is for the
clipboard's keeper. Where the relay is older than the compositor, it
hides the protocol from the backend, which refuses every session until
the next login. It is not a role: the byte a part's roles are handed in has a bit
for each of the seven roles and the last for a part that is the user's,
and a compositor before this one could not read a hand with more. That
the backend's question has gone before its grant is asked for follows
from the same connection: both are on it, in order.

The request says which devices, which screens and an id of the
backend's choosing; the compositor makes a pair of connected sockets,
serves libei on one, and hands the other back, which the backend gives
the program through the call the portal has for it, keeping no copy.
That socket is the grant. Nothing on disk, no socket anyone can connect
to, and no network listener is made; nothing needs root or the input
devices themselves. The backend may end a grant by its id at any time,
before the socket has come back too.

**One grant at a time, asked for last.** A second is refused while one
lasts, as a second question is while one is up. The backend asks for it
only once everything is settled, any screen picked, and the time and
the mark start as it is made, not when the program first speaks.

**What is sent goes where the user's own would, but for a few places.**
Keys pass through the compositor's bindings as the keyboard's do, so
that its shortcuts can be tried, and a press goes to what is under the
pointer, which moves the keyboard as a click does. A pointer's region
is each screen's place in the desktop and its scale, so a point in a
picture of a screen is a point in its region by that scale. Absolute
movements are held by a pointer's lock and confinement as relative ones
are. Nothing is taken that is not a finite number, a position is held to
the regions, and a key code that would overflow is refused.

Nothing a grant sends is given to a private window (ADR 84): no enter,
movement, scroll, press, key or drop; a drag a grant holds let go over
one is cancelled. What is kept out of pictures for being private is kept
from what cannot see it. What the user copied from one is not: the
clipboard is read by whatever has the keyboard, and a grant can give the
keyboard to a window of its own program. What a grant holds is let go
before the keyboard moves to one, so that it is not entered with a
modifier down, and while one has the keyboard the grant's keys change
nothing it is told.

The keys that change virtual terminal are not taken from a grant.

**What only the user's hands may answer.** The compositor knows, as one
test, the surfaces whose answer is the user's own: the lock screen, the
sealed prompt, every surface on the connection of the program that
answers the portals, its questions and its picker among them, known by
whose connection they are on and not by what they call themselves, and
its own questions, before leaving and of the screens. It is read from the surfaces as they
are when each event and request is handled, not from a mark set once a
turn, so that a question destroyed just before its grant is asked for,
in the same flush, is gone. No grant is made while one is up, but the
asker's own question, gone before its request comes. A
grant ends as one comes up, before the keyboard moves to it, so that
nothing it sent or let go of reaches it. A program cannot say yes to a
question omorfos puts, its own or another's, nor to a second grant, nor
type into the lock screen or the sealed prompt.

That is not every question. What another backend answers, the file
chooser and the questions of `xdg-desktop-portal`'s own, as whether a
program may use the camera, is put in an ordinary window, which a grant
can click; and a yes to some of them is kept by the portal after the
grant has ended. For a program in a sandbox, a grant is the end of its
sandbox while it lasts, and what it does with it may outlast it. The
question says so, in words.

**The keyboard moves where a grant presses.** Its keys are kept apart
from the user's, but what has the keyboard is one window: a press of the
grant's moves it, and what the user is typing goes on into wherever it
went. A grant's press does not move the keyboard while a key of the
physical keyboards is down, nor for a moment after the last is let go,
so that a password being typed into one window is not carried into
another.

**The user's keys and the grant's are kept apart.** The compositor keeps
what the physical devices hold and what each grant holds as separate
sets. A key or button goes on to programs as the first of either presses
it and the last lets it go. A grant cannot let go of what it did not
press, nor of what the user holds, and what it holds does not count
towards keeping a question from the keyboard. libei's `modifiers` tell
a grant the modifiers it pressed and the lock keys, never when the
user's own go down: when keys are typed is not told (ADR 37).

**Bounded.** What a grant may send in one turn of the compositor's loop
has a budget, in bytes and in events, past which the rest waits for the
next, which a turn that leaves something over asks for at once, so that
nothing read waits on the program sending more; what it sends without ending a frame, and what is to be written to
it and is not read, have limits past which the grant ends. A program
that floods its socket, or never reads it, costs the desktop one grant
and no more. `reis` is taken only if it can be held to these from
outside, or once it can.

### Ended, and not taken up again

A grant ends, and its socket is closed, as soon as any of these holds;
each is a condition, checked as the grant is made as well as when it
changes, so that a grant asked for while one already holds is never
made:

- its time is up, or the machine has slept, which the clock its time is
  counted by does not see;
- `portals.remote_desktop` is turned off, or its `minutes` made shorter
  than the grant has lasted;
- the user presses `Super+Escape`;
- the program closes the session or its socket, or has not greeted the
  compositor over it within 30 seconds;
- the backend ends it, closes the session, is replaced, or its
  connection to the compositor closes;
- the session is locked, the screens are put out for idleness, a
  surface only the user's hands may answer comes up, or the seat is
  paused for another virtual terminal;
- the user presses the mark with the pointer of their own;
- the compositor is started anew, or ends however it ends.

When the screens change, the devices offered are taken away and new ones
offered with the new regions, with what they held let go, as below; a
screen still shown keeps the `mapping_id` its stream was given.

**`Super+Escape` is matched first.** Before anything else in the
compositor sees a key, against a keyboard state of its own fed only by
the physical keyboards, under the same keymap, so that it is the keys the
user knows as Super and Escape whatever the layout's options, and nothing
a grant sends can change it: no menu, question or overview
takes the Escape, and no keyboard shortcuts asked for are needed. It
takes back every grant, beside the keys a program asked for (ADR 78).

**Cancelled, not finished.** What a grant had begun is undone before its
keys and buttons are let go: a drag it held, a menu, the switcher or a
button it pressed are dropped as Escape drops them, so that being
stopped never finishes the press it was stopped for. The pointer is taken
off every surface before a button is let go, so that a drag it held has
nowhere to drop and is cancelled, and a program sees the pointer leave
before the release, as it takes a press given up. Then what it still
held, and only that, is let go to the programs that had it, a lock key it
turned, as Caps Lock, is put back as it was, and what it sent that the
compositor has not read is dropped. Where a program takes a release after
a leave as a click after all, that is said under "To be tried by hand"
and not promised here. The backend closes the
portal's session, so that the program is told (`Closed`), and libei says
to it that its devices are gone. A program wanting it again asks again,
and the user is asked again.

**Started anew, the compositor cannot know a grant.** libei's socket is
the compositor's own, and is not carried by the relay (ADR 60), so it
ends with the compositor that made it, whether replaced or crashed. The
relay hides a change of compositor from programs, so the backend is told
by the protocol itself: each grant is an object with an `ended` event,
which the relay lists among what ends with the compositor and, as it does
for a menu that was open, sends itself for every grant that lived or was
still unanswered, sending nothing of it to the next compositor. Neither
is the grant asked for again unseen, nor the backend let go for holding
one. The backend closes the session of each grant ended. Nothing of a grant is written down to be
found again. A grant is counted as the desktop being used, so that an
update does not replace the compositor in a quiet moment between two of
the program's clicks; and what a grant sends is not counted as the user
being there, so that one who has walked away is locked out on time, and
the grant ends with it.

### Seen while it lasts

**A mark, as for capture.** While a grant lasts, the compositor draws a
mark of its own over everything, as it draws the one for capture
(ADR 37), and leaves it out of pictures. It says, without the pointer
resting on it, which the grant drives, who has the keyboard and the
pointer, as the question named it, and how long is left, and that
`Super+Escape` takes them back. A press on it by the user's own pointer
takes them back too, for one with no keyboard to hand. Screens put out
for idleness end the grant, as a lock does: nothing is driven unseen. Pictures taken for
the grant set the mark for capture as any do.

### The tools that use it

`omorfos-test` is a program of its own, a local MCP server over its
standard input and output, for an agent's operator to drive a session
by. It offers three tools, `screenshot`, `mouse` (move, click, press,
release, drag, scroll) and `keyboard` (keys, shortcuts, text), and
reaches the desktop only as any other program would, through the portal.
Nothing of omorfos needs it, nor any agent, to run or to be tested. How
it is registered with an agent, and how a run is stopped, go in
`docs/TESTING.md` with it.

## Alternatives

- **`virtual-pointer` given to a new role.** Less to build. A family's
  protocol where a freedesktop one does the same (ADR 99); a role is
  given for good by the configuration, to a program the compositor
  starts, where this wants a while, by a question, to a program the
  agent starts; and it gives no pictures.
- **Requests on the IPC socket.** An invention of our own, of use to no
  program but ours, where there is a standard. Nor could the grant be
  asked for there: any program of the user's may use that socket, and
  could have one made without a question.
- **A channel beside the backend's Wayland connection**, as the screen
  recorder has. Lost at the first change of compositor, the backend
  being kept and the recorder not.
- **A role for asking for grants**, given in the configuration as the
  others are. The hand a part's roles go to the relay in has no bit
  left, and widening it would leave a compositor before it unable to
  read the hand of the part that has it; and no program but the one that
  answers the portals is meant to ask.
- **libei's own socket, without the portal** (`LIBEI_SOCKET`). Any
  program of the user's could connect, with no question asked and none
  to name it by.
- **Asking once and remembering, as sharing a screen may be.** A grant a
  program can take up again unseen is the one the user would forget
  having given.
- **Leaving the grant on through a lock or the sealed prompt.** What an
  assistive tool will need (finding 13); not for a program being let
  try things. That is for the ADR on assistive technology to decide,
  for a role of its own.

## Consequences

- A dependency, `reis`, in the compositor for libei's server end, and in
  `omorfos-test` for its client end; checked by `cargo deny` as any, and
  read first for what it buffers, and whether it can panic on what a
  program sends.
- A protocol of omorfos's own, for its portal backend alone, in
  `protocols.rs` and known to the relay, written up in `STANDARDS.md` as
  ours. No role is added, and the hands to the relay are as they were.
  The backend gains a question, translated as its others are (ADR 79).
  `config.yaml` gains `portals.remote_desktop`, in the schemas and the
  guide.
- `Super+Escape` takes back more than it did, from wherever the keyboard
  is. A program that asked for every key, as a remote desktop's viewer
  does, is told nothing new.
- The keyboard and the pointer are counted by who holds what, not only
  by the seat: a change under every key and press, kept in a small type
  of its own that is tested without a session.
- Keys sent through a grant reach the compositor's bindings, a binding
  that starts a program with roles among them, and what it starts
  outlives the grant. That is acting as the user, which is what was
  granted; the IPC socket already lets a program outside a sandbox do as
  much.
- What is under "To be tried by hand" that needs a question answered,
  the sharing of a screen among them, still needs the user's hand for
  that one press: the program can do the rest.
- Pictures for a grant are in memory, not the graphics card's, so that
  reading them needs nothing `unsafe` in `omorfos-test`.
- Finding 13's tools that drive the pointer and the keys have a way in.
  Assistive tools still have no role, and no way over the lock screen or
  the sealed prompt: that ADR is still to come.
- Built in steps, each its own change: the compositor's grants, with
  their mark, their stop, their ends and the keys kept apart; the
  portal's RemoteDesktop and its question; `omorfos-test`; and the first
  thing it is for, a `foot` window's corner dragged and looked at before
  and after, in a session on the machine for building and then on real
  hardware. Each is tested through a real client of libei that does not
  block, as the integration tests run on one thread, and nothing is
  decided in the hardware backend, which is not covered (ADR 2): a pause
  of the seat calls a method that is.
