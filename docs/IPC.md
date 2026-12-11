# IPC

omorfos listens on a Unix socket for other programs of the same user:
panels, launchers, scripts, and `omorfosctl`. This is how a component
integrates beyond what Wayland protocols offer.

## `omorfosctl`

```sh
omorfosctl version                 # the compositor's version
omorfosctl state                   # workspaces, windows and problems, as JSON
omorfosctl screens                 # the screens, where they stand and their modes
omorfosctl frames                  # how long each screen's last frames took to draw
omorfosctl watch                   # the state again, one line per change
omorfosctl action                  # every action, and what each does
omorfosctl action close            # any action from keys.yaml
omorfosctl action tile left
omorfosctl action workspace 2
omorfosctl action spawn foot --title scratch
omorfosctl activate 7              # switch to the window with id 7
omorfosctl config check            # print problems; fails if there are any
omorfosctl config reload           # re-read the configuration, then check
omorfosctl report > report.txt     # what a report of a fault needs, to look over
```

It exits with 0 on success, 1 on failure or if `config check` found
problems, and 2 for a usage error.

`watch` is meant for piping into a panel or script:

```sh
omorfosctl watch | jq --unbuffered -r '.workspaces[] | select(.active) | .name'
```

## Finding the socket

In order:

1. `--socket PATH`, for `omorfosctl`.
2. `$OMORFOS_SOCKET`. The compositor sets this for programs it starts.
3. `$XDG_RUNTIME_DIR/omorfos-$WAYLAND_DISPLAY.sock`.

The socket is created readable and writable by its owner only, and the
compositor refuses a peer running as any other user.

## The protocol

Each message is one line of JSON, at most 64 KiB. A client sends a request
and reads one reply.

| Request | Reply |
|---|---|
| `"version"` | `{"version": {"protocol": 1, "compositor": "0.1.0"}}` |
| `"state"` | `{"state": {...}}` |
| `"subscribe"` | `{"state": {...}}` now, and again whenever it changes |
| `"show_problems"` | as `"subscribe"`, from a program that shows the user what is in `problems` |
| `"lock_state"` | `{"lock": {"locked": true, "veiled": false}}` |
| `"follow_lock"` | `{"lock": {...}}` now, and again whenever it changes |
| `"reload"` | `"done"` |
| `{"perform": {"action": ...}}` | `"done"` |
| `{"activate": {"window": 7}}` | `"done"` |
| `"placed"` | `{"placed": [...]}`, where the windows that can be seen are |
| `"frames"` | `{"frames": [...]}`, how each screen's last frame was drawn |
| `{"hold": {"idle": true, "sleep": false}}` | `"done"` |
| `{"radios": {"radios": [...]}}` | `"done"` |
| `{"copy": {"text": "42"}}` | `"done"` |
| `{"sleeping": {"sleeping": true}}` | `"done"` |

Anything that cannot be understood or carried out is answered with
`{"error": {"message": "..."}}`, and the connection stays open. That
includes naming something that does not exist: activating a window that is
not there, or switching or moving to a workspace more than one beyond the
last (one beyond the last is made). An
action on the focused window when no window is focused does nothing and is
answered with `"done"`, as the same key binding would be.

An action is written exactly as in `keys.yaml`: `"close"`,
`{"workspace": 2}`, `{"spawn": ["foot", "--title", "scratch"]}`.

`"hold"` says what the programs a client speaks for ask the session to be
kept from, in place of what it said before: going `idle`, which keeps it
from locking, turning the screens off and sleeping while the user is
away, but not once it is locked, since nobody is watching then; or only
`sleep`, which holds while it is locked too. It lasts for as long as the
connection does, so a client that ends lets go of it. The portal backend
that comes with omorfos speaks so for programs that ask the desktop over
D-Bus; a program that speaks Wayland asks by `idle-inhibit` instead.

`"copy"` puts text on the clipboard as the compositor's own, for any
program to paste, until something else is copied; it stays after the
client that asked has gone. The launcher copies the answer to a sum so,
as it ends at once ([ADR 82](adr/0082-the-compositor-copies-for-the-launcher.md)).
The text is at most 4096 bytes; more is refused.

`"sleeping"` says that the machine is about to sleep (`true`) or has
woken (`false`), as `omorfos-session` hears it from logind. About to
sleep with the session locked, the compositor covers what the locker
shows with black, and says `veiled` in the state once that is on every
screen. Woken, it sends each of the locker's surfaces a configure, and
shows each again once the locker has acknowledged that configure and
committed the surface after it, so that what is shown on waking is
what the locker drew, or kept, knowing the machine had woken, and not a
frame it sent before the sleep and that was handled only after
([ADR 127](adr/0127-the-locker-covered-as-the-machine-sleeps.md)).
Unlocked, nothing is covered. From `true` until `false`, and, for a
session locked when `true` was said, after it until the locker has
acknowledged one of the configures sent on waking, an unlock by the
locker leaves the session locked, and the locker named in the
configuration is started again to unlock it, so that the machine never
sleeps and wakes unlocked, nor wakes unlocked by an unlock the locker
sent before it knew the machine had woken; with none named, it unlocks.
An answer whose check the machine slept through, and that the locker
sends after it knew, is the locker's to drop.
`omorfos-session` says `false` each time it starts, unless the machine is
about to sleep, so that a `false` lost as one before it ended is said.

After `"subscribe"` the connection carries updates only. Each update is the
whole state, not a difference, so a client never has to reconstruct
anything.

`"show_problems"` is `"subscribe"` with a promise: that the program shows
the user what is in `problems`, each until it is dismissed or put right,
and what is in `events`, each once.
For as long as such a program is connected the compositor does not show
them itself, and it shows them again the moment the last one goes. The
notifications that come with omorfos ask this. A notification program of
your own may too; one that only wants to know the state asks `"subscribe"`.

`"lock_state"` and `"follow_lock"` say only what `locked` and `veiled`
in the state say, once or as `"subscribe"` does, and only when one of
the two changes. However many windows there are, that is a short line,
where the state that says the same may be longer than a program can
read. A connection that follows the lock goes on following only that,
and is sent it again if it then asks `"subscribe"`; `"show_problems"`
makes it follow the state. One that follows the state goes on doing so,
and is sent the state again if it then asks `"follow_lock"`. `omorfos-session` follows the lock so, to
hold sleep back until the session is locked; from a compositor too old
to know these, which answers with an error, it follows the state.

### State

```json
{
  "workspaces": [
    { "id": 1, "output": "eDP-1", "number": 1, "name": "web", "active": true, "kept": true }
  ],
  "windows": [
    {
      "id": 7,
      "app_id": "foot",
      "title": "~",
      "output": "eDP-1",
      "workspace": 1,
      "workspace_id": 1,
      "focused": true,
      "shown": true,
      "minimized": false,
      "attention": false,
      "shaded": false,
      "above": false,
      "sticky": false,
      "handle": "5d3a0f6c1b2e4a7f8c9d0e1f2a3b4c5d"
    }
  ],
  "problems": [],
  "advice": [],
  "events": [],
  "screens": [
    {
      "name": "eDP-1",
      "x": 0,
      "y": 0,
      "width": 1536,
      "height": 864,
      "mode": "3840x2160@60",
      "preferred": "3840x2160@60",
      "modes": ["3840x2160@60", "3840x2160@48"],
      "says": { "maker": "BOE", "product": 1992, "name": null, "serial": null },
      "known": "laptop",
      "scale": "2.5",
      "pixel_width": 3840,
      "pixel_height": 2160
    }
  ],
  "locked": false,
  "veiled": false,
  "awake": { "until": 1761400800 },
  "radios": [
    { "kind": "wlan", "off": false, "switched": false },
    { "kind": "bluetooth", "off": true, "switched": false }
  ],
  "capturing": [
    {
      "program": "firefox",
      "pid": 4242,
      "what": "screen",
      "screen": "eDP-1",
      "since": 1761397200
    },
    { "program": "zoom", "pid": 5151, "what": "microphone", "screen": null, "since": null }
  ],
  "left_out": 0
}
```

`screens` are the screens in the order they stand, as `outputs` in
`config.yaml` lists them and then the rest, each with where it stands and
how large it is in units of layout, and the modes it can be driven in,
written as a `mode` is in `config.yaml`: the one it is driven in, the one
it says suits it best, and every one it offers, each once, the largest
and fastest first. The modes are empty where the backend does not say,
as inside another desktop. A screen that mirrors another comes after
those that stand on their own, with `mirrors` naming the other, and is
said to stand where that one does; `mirrors` is empty, or absent from an
older compositor, for one that stands on its own. A screen that is off
comes last, with `off` true and no size; `off` is false, or absent from an
older compositor, for one that is on. `says` is what the screen says it
is, from its EDID, as `screens` in `config.yaml` takes it: its maker's
three letters, the maker's number for it, and its name and serial where
it says them; it is null, or absent from an older compositor, where it
says nothing, as inside another desktop. `known` is the name
`config.yaml` knows it by: one of the user's from `screens` that it is
taken for, or else its own; it is absent from an older compositor.
`width` and `height` are in units of layout, after the screen's scale,
which reads as a resolution and is not one: `scale` is that scale, as
`config.yaml` writes one, and `pixel_width` and `pixel_height` its size
in pixels as it is driven, not turned. They are empty and zero from an
older compositor.

`locked` is true while the session is locked and nothing of it is on any
screen: a screen locker holds it, and a frame with only the locker on it
has been shown everywhere. It is false while a lock is still being put
up, so a program that has to wait for the screen to be locked, as
`omorfos-session` does before the machine sleeps, waits for it to be
true. Asking for the `lock` action is refused with an error when nothing
is set to lock the session with, so that such a program knows at once.

`veiled` is true while what the locker shows is covered with black on
every screen, as `"sleeping"` asks before the machine sleeps: a frame
with only black on it has been shown everywhere, or every screen is off. `omorfos-session` waits
for it before it lets a locked machine sleep. It is false otherwise, or
from an older compositor.

`radios` are the kinds of radio the machine has, as the kernel names
them (`wlan`, `bluetooth`, `wwan`, `gps`, `fm`, `nfc`, `uwb`), each `off`
when every radio of the kind is, and `switched` when a switch or the
firmware holds one off, which no program can undo. They are what
`omorfos-session` says with `"radios"`, which holds for as long as its
connection does; empty while nothing has said, or from an older
compositor. `"radios"` saying more than 16 kinds, or naming one in more
than 32 bytes, is refused (`MOST_RADIOS`, `LONGEST_RADIO_KIND`).

`capturing` is what programs are taking of what the user shows or says
(ADR 114): pictures of a screen (`"screen"`) or of a window on one
(`"window"`), with the screen's name and since when in seconds since the
Unix epoch; and what PipeWire says is recorded, `"microphone"`,
`"sound"` or `"camera"`, with neither. A program sharing through
another, as a browser through the portal, is named as the program it
shares with. Each is a `program` by the name of its file, and its `pid`
where it is known; the action `stop_capturing` takes that `pid`, and
stops, for one shown a screen through the portal, every share the portal
makes. Empty while nothing is taken, or from an older
compositor.

`awake` is there while the user has asked for the session to stay awake,
by the `stay_awake` or `stay_awake_for` action, with `until` the time it
ends in seconds since the Unix epoch, or `null` if it lasts until it is
asked to end. It is `null`, or absent from an older compositor, otherwise.

`shaded`, `above` and `sticky` say how a window's frame stands apart, as
the titlebar's menu, the actions of those names and rules set it: rolled
up into its titlebar, kept above the windows that are not, and on every
workspace of its screen. A sticky window is carried to each desktop as it
is shown, and its `workspace` is that one; while a workspace made for
windows is shown, it stays on the desktop shown last.

A window's `workspace_id` is the `id` of the workspace it is on, which
tells apart those made for windows, each numbered 0: a window over
those it was made for, as a dialog, is on it though not among its
`windows`. It is 0, or absent, from an older compositor.

`attention` says a window wants the user's attention, as its program
said, and has not had focus since: asked to be brought forward without
the right to, or urgent by the hints of a program written for X11
(ADR 37). It is false, or absent from an older compositor, otherwise.

A window's `handle` is what it is called in the list of windows that
`ext-foreign-toplevel-list-v1` gives a program with the `panel` role, so
that a program speaking both can tell which of those windows this is.

`problems` holds each problem once, each of at most 512 bytes as JSON
writes it. What the configuration and the screens say is wrong comes
first and stays until it is put right; of what goes wrong while running,
as a program that cannot be started, only the newest 32 are kept, and one
said again becomes the newest.

The state is never longer than a message may be, 64 KiB, however many
windows programs open and whatever they call them ([ADR 135](adr/0135-the-state-within-a-message.md)).
A state that would be longer is cut, only as far as it must be: first
titles, `app_id`s and workspaces' names are cut to 128 characters; then
windows are left out, the focused one kept longest, then those on a
workspace shown, or made for them and shown, or sticky, then the rest in
order, with any workspace made only for windows left out; `left_out` says
how many windows were, and is 0 otherwise, or absent from an older
compositor. Only should what is left be too long still, with room kept
for the window kept longest, are whole lists left out: events, advice,
`capturing`, `radios`, problems, screens and last the workspaces. What it
says of the lock is never cut, and neither is anything the compositor
says, so that a problem reads the same however many windows there are.

`problems` is what is wrong: each is a line for the user, such as
`theme.css:2:13: ...`. `advice` is what the configuration advises of what it used as written, as an accent that may
be hard to see, a line each in the same form: a program shows it where it
is looked for, as Settings does, and does not put it in front of the user
as it does `problems` (ADR 118). It is empty from a compositor from before
there was advice. `events` is what has
happened in the last few seconds that the user might want to know of and
need do nothing about, such as the X server having been started again
after it stopped. Each is there for about ten seconds and then is not, so
a program that shows them shows each once when it first sees it.

Each screen has its own set of workspaces, numbered from 1, and shows one
of them. They are listed screen by screen, so numbers repeat and one
workspace per screen is `active`. Workspaces are made and go while the
session runs, and a workspace's `number` changes when one before it goes:
its `id` does not, and is never used again in a session, so that is what
to tell them apart by. `kept` is true of those the configuration names,
which are always there; one that is not goes once it is empty and another
is shown. A workspace that was made has its number for a `name`.

A window made fullscreen is alone on a workspace made for it, and two can
share one, each filling half of the screen. Such a workspace has
`"windows"`, the `id`s of its windows in the order of their parts; its
`number` is 0, since no key counts to it; and its `name` is the titles of
its windows. A window on one has 0 for its `workspace`. Other workspaces
have no `"windows"`. One with `"room": true` can take another window:
`{"join_workspace": ID}`, with its `id`, puts the focused window there and
shows it, and is answered with an error where there is no room. A window's `output` and `workspace` say which it is on. `output`
is empty while no screen is connected. Windows are listed in a stable order (by
when their frame was created, then tab order), so a task list does not
reshuffle. `shown` is false for a tab that is not the one its frame is
showing.

### Where windows are

```json
{
  "placed": [
    { "id": 7, "handle": "5d3a0f6c1b2e4a7f8c9d0e1f2a3b4c5d", "output": "eDP-1",
      "x": 120, "y": 64, "width": 1280, "height": 800, "reach": [24, 16, 24, 32] }
  ]
}
```

`"placed"` is answered with each window that can be seen, the one on top
first, and with where it is on each screen it is on: the part of it on
that screen, in the screen's pixels from its top left corner, as a
picture of the screen has them. Its frame is counted, titlebar and
border, and not the shadow round it; a window rolled up into its
titlebar is not there. `reach` says how much further a picture of the
window by itself goes on the left, at the top, on the right and at the
bottom, in the same pixels: as far as the shadow it casts, or draws
round itself, falls, and as much of it as is on no screen.
This is how a program that takes pictures, the picker of `Shift+Print`
among them, knows which window is under the pointer.

It is not in the state, and not sent to subscribers, since it changes
each time a window moves.

### How frames are drawn

```json
{
  "frames": [
    { "output": "eDP-1", "frames": 1200, "took": 850, "blurs": 1,
      "kept": 256, "middle": 800, "slowest": 4210 }
  ]
}
```

`"frames"` is answered with each screen, in the order `screens` lists
them, and how many frames have been drawn on it since the compositor
started: a frame is counted when something on the screen changed and it
was drawn again, and not when nothing did. `took` is how long the last
one took, in microseconds, and `blurs` how many blurs it made of what is
behind glass. Of the last `kept` frames, at most 256, about four
seconds' worth at 60 a second, `middle` is how long the middle one took,
half taking no longer, and `slowest` the slowest: how a drag or an
animation just done went, where the last frame alone says only how it
ended. A screen that has drawn nothing has 0 for each, and so has a
compositor too old to keep them.

`took` is the compositor's own work: laying the scene out, blurring, and
drawing, until the frame is handed to the graphics card. The card may
still be drawing it after that, which is not counted; in software, as
inside another desktop without a card, it is all of it. A frame that
blurs again, because something moved under glass, takes longer than one
that does not, and this is where to see by how much.

It is not in the state, and not sent to subscribers, since it changes
with every frame.

### Versioning

`protocol` rises only when a change would break existing clients. Fields
and requests may be added without changing it, so clients should ignore
fields they do not know.

### Limits

The compositor never waits for a peer. A line longer than 64 KiB, a peer
that does not read what it is sent (more than 1 MiB pending), and a peer
that stops listening are each disconnected. At most 32 peers are served.

## From Rust

The `omorfos-ipc` crate has the message types and a small client:

```rust
use omorfos_ipc::{Client, Reply, Request};

let path = omorfos_ipc::socket_path_from_env().expect("is omorfos running?");
let mut client = Client::connect(&path)?;
client.send(&Request::Subscribe)?;
while let Ok(Reply::State(state)) = client.receive() {
    // redraw from `state`
}
```

A program with an event loop of its own calls `set_nonblocking(true)`,
waits for the client's descriptor to be readable, and then calls
`try_receive` until it returns `None`. The panel does this.

## Between `omorfos-hold` and the compositor

Where omorfos is the whole session, `omorfos-hold` holds it while the
compositor is started again, after a crash or for a new version (ADR 60).
It speaks to the compositor over a connection of its own, not over the IPC
socket, and nothing else may: the compositor takes it, as what it reads
from, before it starts anything, and puts what it reads from to nothing.
It is described here because it is the other surface between versions:
the holder and the compositor are of different versions whenever one of
them is installed, so each passes over a line it does not know, and lines
are added, never changed.

The holder starts the compositor as `omorfos --held`, with one end of a Unix
stream as its standard input. Over it, once, it hands the socket programs
connect to, as a descriptor (`SCM_RIGHTS`), with lines telling what the
compositor before left, and an empty line after them:

| Line | Means |
|---|---|
| `again` | A compositor has been started in this login before, and started what starts with the session: it is not started again, nor the session announced to D-Bus and systemd again. |
| `locked` | The session was locked. The compositor comes up locked, held by nobody, and starts the locker. |
| `display N` | The session's X server had the number N, which the next is to have. |
| `layout N` | The keyboard's layout in place N of those `keyboard.layout` lists, counted from 0, was typed with. The compositor types with it too, if it has a layout there, and otherwise with the first. |
| `older` | The compositor is a version older than the one installed, which would not come up: the user is told the fix it was to bring is not in. |
| `relayed` | Programs reach the compositor through the relay (ADR 61). Two descriptors are handed, not one: first the compositor's end of its connection to the relay, which it serves in place of the socket, then the socket, of which it takes the name alone. |
| `updated` | The compositor before stepped down for this new version though the session was in use, having waited as long as it may for a moment it was not: the user is told so, once. Told to the next compositor alone. |
| `showing` | The screens show what the compositor before drew (ADR 62). One descriptor more is handed, after the socket: its graphics card, open. The compositor takes the screens as they are and keeps the card open until each shows what it draws; closed, it takes what it shows with it. |
| `seat NAME` | The holder keeps the seat called NAME (ADR 63). One descriptor more is handed, last: the compositor's end of a connection to ask for the seat's devices over, as below. The compositor takes the seat from it, not from libseat, which would refuse it, the holder having it. |

Back along the same connection the compositor says, a line each, as each
changes:

| Line | Means |
|---|---|
| `up` | It is serving the socket. One that ends before it said so did not come up. |
| `locked`, `unlocked` | The session is locked, or no longer. |
| `display N` | The session's X server has the number N. |
| `layout N` | The keyboard's layout in place N, counted from 0, is typed with. Not said of the first until another has been. |
| `stepping down` | It is about to end, to be started again with the newest version installed; or, relayed, the relay has ended, and the programs with it. One that ends without having said so, and without failing, has ended the session. |
| `updated` | It is stepping down for its new version though the session is in use: the next is to say so. Said just before `stepping down`, which a holder that does not know this line still acts on. |
| `shown` | The session is shown: at once, or, started anew under a relay, once what the relay kept is back (ADR 62). Said once. The holder says on its log how long the session stood still, from when the compositor before stepped down, or ended, until this, and how much of that went to the one before ending (closing its connection to the holder), to closing what was opened for it, to its process being gone, to starting the next, to its coming up (until it says `up`), and to its showing the session. |
| `showing` | Said as it ends, stepping down, with its graphics card handed with the line (`SCM_RIGHTS`), on which what the screens show was drawn: the holder keeps it open and hands it to the next compositor, telling it `showing`. A holder that does not know this line closes the card, and the screens go dark, as they did before. |

`omorfos_ipc::hold` has both, and what hands a socket over.

Over the connection for the seat, the compositor asks, a line each:

| Line | Means |
|---|---|
| `open PATH` | Open the device at PATH, a path from the root, as libseat would. |
| `close N` | Close the device opened as N. |
| `switch N` | Show the virtual terminal N. |

and the holder says, a line each:

| Line | Means |
|---|---|
| `opened N` | The device asked for is open, as N, and handed with this line (`SCM_RIGHTS`). Each `open` is answered, in turn, with this or `refused`. |
| `refused E` | The device asked for could not be opened, for the error number E. |
| `paused` | The seat is not the session's to use, as the user is at another virtual terminal: what was opened is not to be used until `active`. |
| `active` | The seat is the session's to use. The first line the holder says is this or `paused`, and the compositor opens nothing until it is active. |

As the compositor ends, the holder closes everything it opened for it.
`omorfos_ipc::seat` has both.

## Between `omorfos-relay`, the holder and the compositor

The relay stands between programs and the compositor (ADR 61). The holder
starts it with one end of a connection as its standard input, and the
relay is joined to each compositor by a connection the holder makes and
hands an end of to each. Neither can be reached by programs. Both carry
records (`SOCK_SEQPACKET`) rather than a stream: each is one line, without
its end, and the descriptors with it, and arrives whole and alone. A record
not known is passed over, with its descriptors closed.

| Record | From | With | Means |
|---|---|---|---|
| `socket` | the holder | the socket programs connect to | Serve it. |
| `compositor` | the holder | the relay's end of a connection to a compositor started anew | Hand that compositor the programs that connect from now on. The programs of the one before are let go. |
| `going` | the compositor | nothing | It is ending, to be started again, and closes every program's connection to it as it does: each is the compositor going, however long its own connection to the relay stays open after, and the program is kept for the next. |
| `program PID UID GID NUMBER` | the relay | the compositor's end of a program's connection | A program has connected, which is the process PID of the user UID and group GID, as its socket said. The compositor takes this as who the program is, and does not ask the connection, which is the relay's own. NUMBER, which a relay before it did not give, is the relay's for the program, and stays the same when the program is handed to a compositor started anew. |
| `sandboxed PID UID GID NUMBER` | the relay | the compositor's end of the connection of a program that connected through a sandbox | As `program`, and the program is inside the sandbox, as one that connected there to the compositor would be. |
| `started PID ROLES` | the compositor | the relay's end of the connection of a part of the session it started | Keep the part as programs are kept, with ROLES, which the relay hands back as it was given without reading its bits; a part handed with none would be handed back as a `program`, so ROLES is never 0. |
| `part PID UID GID ROLES NUMBER` | the relay | the compositor's end of a part's connection | A part of the session that a compositor started, as `program` says who, with the ROLES that compositor gave it in `started`. Handed at once to the compositor that started it, which gave the relay its own end in `started` and has the part's connection only so, and to each compositor after; each gives the part those roles. |
| `kept` | the relay | nothing | Every program it kept for this compositor has been handed over. |
| `ready` | the relay | nothing | Every program it kept for this compositor has had all it had made again there, and the relay has sent all of it: the session may be shown as it was (ADR 62). |
| `placed NUMBER TOPLEVEL PLACE` | the compositor, and the relay | nothing | Where a window is: that of the program the relay numbered NUMBER whose toplevel is the program's object TOPLEVEL. PLACE, to the end of the line, is the compositor's own words, which the relay keeps as they are while the toplevel lives and hands back to the next compositor after the program. |
| `desk DESK` | the compositor, and the relay | nothing | Where the session is as a whole: DESK, to the end of the line, is the compositor's own words, which the relay keeps and hands back to the next compositor first. |
| `listed IDENTIFIER NUMBER TOPLEVEL` | the compositor | nothing | A window is listed to the programs that may see the list of windows, by IDENTIFIER, which has no space in it; NUMBER and TOPLEVEL, left out for a window not relayed, are as in `placed`. Handed before the programs are told of it, so that one that listed it under the compositor before is told of it once. |
| `unlisted IDENTIFIER` | the compositor | nothing | The window listed by IDENTIFIER is listed no longer. |

ROLES is a byte, a bit for each role and one more, laid out by
`omorfos_ipc::relay::roles`: 1 panel, 2 overlay, 4 lock, 8 capture, 16
clipboard, 32 input, 64 ask, and 128, which is no role, that the part is
the user's, started by the configuration, which the next compositor is not
to take for one of those that come with omorfos, such as the keeper of the
clipboard. A part written without it, as each was before there was this,
is one of those. A bit keeps its meaning across versions: each compositor
reads what the one before wrote.

When the relay's connection to the compositor closes, the compositor steps
down. When its connection to the holder closes, the relay ends.

Taking up its own new version, the holder hands it the relay too: the
relay's connection among the descriptors, after the version held, and a
line `relayed by PID` with what it hands.
`omorfos_ipc::relay` has the records, and what hands and takes them.
