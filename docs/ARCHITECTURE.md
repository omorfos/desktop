# Architecture

omorfos follows a hexagonal (ports and adapters) layout. Dependencies point
inwards: adapters depend on the domain, never the reverse.

```text
            Wayland clients          omorfosctl / components
                   |                          |
        +----------v--------------------------v----------+
        |  omorfos (binary): Smithay adapters            |
        |  backends, protocol handlers, renderer, IPC    |
        +----------+----------------+-----------+--------+
                   |                |           |
           +-------v------+  +------v-----+  +--v----------+
           | omorfos-core |  | omorfos-   |  | omorfos-ipc |
           | pure domain  |  | config     |  | wire types  |
           +--------------+  +------------+  +-------------+
```

Beside these stands `omorfos-ui`, which draws: the compositor uses it for
decorations and menus, and each shell component for its own surface. A
component such as `omorfos-panel` is a client like any other. It depends
on `omorfos-ipc`, `omorfos-config` and `omorfos-ui`, and never on the
compositor; of the domain, only on its signs, as `omorfos-icons` draws
them for the components that draw a sign, the panel's bell among them.

## Crates

| Crate | Status | Responsibility |
|---|---|---|
| `omorfos-core` | done | Pure domain: `Desktop` (windows, tab groups, workspaces, stacking, focus), `Decoration` (frame layout and hit testing), `Menu` (pop-up menu layout and behaviour), placement, per-app rules, key-chain state machine, geometry. No I/O, no dependencies. |
| `omorfos-config` | done | YAML schema, defaults, validation with file, line and column diagnostics, directory watcher, debouncer, last-known-good store, JSON Schema generation and the files' manual pages (`schema` feature), and `edit`, which changes a value in `config.yaml` as a person would, the rest of the file kept as it is written (ADR 81). The theme is a stylesheet in a small part of CSS, laid over a built-in one and worked out when loaded; it answers how a `Part` looks in its `States` with a `Style` and a `Font`, which is all that anything drawing asks of it. Depends on no other workspace crate, but on `omorfos-ipc` for the roff of the manual pages, with the `schema` feature only. |
| `omorfos-ipc` | done | The IPC protocol's message types (one line of JSON each), where to find the socket, a small blocking client, and a connection made again once the compositor is back from being started anew; the words between `omorfos-hold` and the compositor, and the records the relay is handed and hands the compositor; and the list of Wayland protocols the compositor offers, each with how a program's state in it is made again, which the relay is built from (ADR 60); and what each program says of itself, as `--help` and as its manual page (ADR 77), and every action as `omorfosctl action` lists it; and `handing`, which hands bytes to a program through a pipe it gave without ever waiting on it, as what was copied is handed to a program that pastes, for the compositor, `omorfos-clipboard` and `omorfos-screenshot` (ADR 90). Depends on no other workspace crate. |
| `omorfos-i18n` | started | The words of the programs in the user's language (ADR 79): each program's Fluent messages in English and in each language they are translated into, from `i18n/`, built in; the language the environment asks for, with English beneath it a message at a time; and the tests that hold every language to the English. Depends on no other workspace crate. The panel, the lock screen, the boxes that ask for passwords, `omorfos-session`'s notices and the compositor's menus and questions say what they say through it. |
| `omorfos-ui` | done | Drawing on the CPU, independent of where the pixels go: `Canvas` (fills, a part drawn as a box with its borders and rounded corners, in units of layout at any `Scale`, and pictures drawn as they are or stretched to any size, smoothed; never more pixels than `Canvas::MOST_PIXELS`, whatever size it is asked to be, ADR 91), `Text` (measuring and drawing a line), `Scale`, and `Motion` (the looks of parts on their way from one state's to another's, by a time it is told); and the widgets the applications are made of (ADR 34), each its layout, what a point falls on, its painting and what a screen reader is to be told, as a value: `question`, `table`, `chart` (with fine lines to its axes and the details of the reading pointed at) and `chips`. Depends only on `omorfos-config`, for colours and fonts. |
| `omorfos-panel` | started | The panel. `Bar` decides what is on one screen's bar from an IPC `State`, where, how it is drawn and what a click asks for. `Panel` is the Wayland client around it: a layer-shell surface per screen, pictures handed over as shared memory, clicks sent back over the socket. |
| `omorfos-wallpaper` | started | The wallpaper (ADR 49). `Slides` picks the picture of a file or a directory to show and when the next is due; `lay` lays it on a screen as the configuration says; `Wallpaper` is the Wayland client around them: a surface behind everything on each screen with something to show, a picture handed over as shared memory or a plain colour as a single pixel. It reads the configuration itself, PNG through the decoder icons use and JPEG through `zune-jpeg`; that reader, `picture`, also reads the lock screen's face. |
| `omorfos-lock` | started | The lock screen (ADR 52). `check` is the helper it starts again for each way of unlocking, the one file that asks PAM, through `nonstick`, in the line protocol polkit's helper speaks; `Ways` runs a helper for the password and for each other way the configuration offers, at once, and hears what they say; `Lock` is the Wayland client around them: the session locked, a surface on every screen with the time, and once a key or a button is pressed the user's face and name, the password field and what the ways say, with the power buttons along the bottom, asked of `omorfos-session` (ADR 53); and unlocked when a way says yes. |
| `omorfos-icons` | done | Finds the icon a program names among those installed, in the size that suits, and reads it, PNG or SVG; and draws the signs, Lucide's, built in, at any size and colour. For the components that show icons or signs. |
| `omorfos-entries` | done | Reads the desktop entries programs install, bounded as other people's files are, for the launcher and the session. |
| `omorfos-sums` | done | Works out a sum as it is typed, by code of its own that runs nothing, for the launcher and the calculator to come (ADR 86). |
| `omorfos-brand` | done | Draws the mark, the icon at each size and the wallpapers from the rules of the brand, as SVG drawn with resvg, the same every time. Run as omorfos is built, by the Makefile and the packages; not installed. |
| `omorfos-journal` | done | Hands what a program the session starts writes to the systemd journal, under the program's name: the stream the journal takes, with its header. For the compositor and `omorfos-session`, which start programs. |
| `omorfos-shell` | done | What the components share as Wayland clients: handing a canvas or pixels to the compositor as a buffer, connecting over what the compositor handed over, what a helper that asks PAM says (`said`), what keys type into a field for a secret (`typing`), the time of day for clocks (`clock`), the session ending told from a failure, for a component to end quietly (`ended`), an ordinary application window (`window`, ADR 138): asked of the compositor with its frame, configured, drawn when the compositor is ready for it, standing on its titlebar's glass with focus as the compositor says it is `activated`, and its pointer and keys handed over as values; the configuration followed while such a window is open (`theming`), as the panel follows it; and `clean`, which takes Unicode's control and format characters out of untrusted text before it is shown, for `omorfos-ask`, `omorfos-lock` and `omorfos-tasks`. |
| `omorfos-notifications` | started | Notifications. `Bus` is the desktop notification service on D-Bus, answering each message by name; `Stack` decides what is showing, for how long and how it is drawn; `Notifier` is the Wayland client that carries between them and the screen. |
| `omorfos-launcher` | started | The launcher. `apps` reads the desktop entries installed; `Picker` decides what matches what was typed, what a key does and how it is drawn; `Launcher` is the Wayland client around it, with the keyboard to itself, and asks the compositor over the socket to start what is picked. |
| `omorfos` | started | The compositor. `Compositor` holds the Smithay protocol state and the `Desktop`, translates client requests and `Input` into domain commands, and mirrors domain state back into Smithay (`sync`). `Session` is the event loop around it. `bridge` maps configuration onto the domain. `backend::winit` runs it in a window and `backend::hardware` on the screen itself. Programs written for X11 run through `Xwayland`, for which it is the window manager; a window is told things through its `Role`, which is the one place that knows whether it is a Wayland or an X11 one. Its cards, "About", the card of the keys and the welcome card (ADR 126), are its own, in `card`: the welcome card finds the keys that matter in `keys.yaml` and the wallpapers that come with omorfos, saves each choice to `config.yaml` through `omorfos_config::edit` (ADR 81), and is marked closed in the session's state directory. |
| `omorfos-screenshot` | started | Takes a picture of every screen and saves each as a PNG among the user's pictures. A Wayland client of the capture protocol, which the compositor gives pictures to only when it started it with the `capture` role. |
| `omorfos-clipboard` | done | Keeps what is copied after the program it was copied from closes: reads it, in every form, through `ext-data-control-v1`, which the compositor offers it for having the `clipboard` role, and offers it in that program's place. Leaves alone what a password manager marks as secret (ADR 42). |
| `omorfos-tasks` | started | The task manager (ADR 137). `parse` reads what each file of `/proc` says from its text, and cleans every word a process chose; `Reader` reads those files under a root it is given, leaving out a process that ended meanwhile; `Tasks` is the model, knowing nothing of files or the clock: each process's share of the processor and its memory between two readings, the rows in the order chosen and found by what is typed, and the chosen row kept on its process; `Question` ends a process only once asked and answered yes, holding it by a `pidfd` from when it is asked. The face in a terminal is plain functions over those: the keys from the bytes a terminal sends, the lines shown from the face's state, cut to the terminal's width, and the escape sequences that write them; `terminal` alone touches the terminal, holding it raw through `termios` and giving it back as it was found. `Watch` is what both faces share (the readings shown or held, asking and answering, what has just happened) and `Readings` the thread that reads the system and wakes a face through a pipe; `window` is the face in a window (ADR 138), a `Pane` over `Watch` with two views, chosen by chips: the processes, under a head of figures, as a table, and the resources as graphs, or as tables of their readings, drawn with `omorfos-ui`'s widgets, and its client, the only part that speaks Wayland, through `omorfos-shell`'s window. `start` chooses the face. Depends on `omorfos-ipc`, for `--help`; on `omorfos-shell`, for `clean` and, with `omorfos-config` and `omorfos-ui`, for the window; and on `omorfos-i18n`, for its words. |
| `omorfos-picker` | done | Lets the user pick a screen, a window or a region of a screen over still pictures of the screens, for the screenshot tool and the portal (ADR 44). |
| `omorfos-recording` | done | Watches PipeWire's graph for what records from a microphone, the sound that plays or a camera, and what a screen shared through the portal goes to, and which processes have a camera open themselves, and tells the compositor over a pipe of their own, a line each (ADR 43). |
| `omorfos-hold` | started | Holds the session while the compositor is started again (ADR 60). The login screen's `omorfos` becomes it; it binds the socket programs connect to, starts the compositor as `omorfos --held` with it, hears from it whether the session is locked and which number its X server has, and starts it again when it ends, telling the next. `Policy` decides what comes next when a compositor ends, with nothing but what it was told; `Socket` holds the name; `renew` is how it takes up its own new version in its place, checking it first, and gives back to the old one what a new one cannot take. It starts the relay installed beside it, hands it the socket, and joins each compositor to it; it starts it again when it ends, three times a minute, and then gives it up. |
| `omorfos-relay` | started | Stands between programs and the compositor (ADR 60 and 61). The holder hands it the socket; for each program that connects it hands the compositor a connection with who the program is, and passes every message on both ways, each read against the list of protocols on the way. `wire` reads a message against its description, `objects` keeps what each program has made, `link` passes a program's messages within fixed bounds, `journal` writes down what each program makes as it makes it, `keep` makes that again for a compositor started anew and sifts what the new one says until it has caught up, `serials` keeps the serials a program holds to their meaning through it, `sandbox` keeps the sockets of the sandboxes programs make, which the relay listens on itself and the compositor is never told of, and `Relay` waits on them all. What lasts only a moment, a popup, a token or word of a picture shown, is ended as the compositor goes, as it would have ended it, and the relay answers for it after. The parts of the session the compositor starts with roles, the keeper of the clipboard, the panel, the wallpaper, the notifications, the portal and the user's programs with roles, which it hands the relay with their roles, are kept as programs are and handed back to each compositor with them; so is where each window was, with the tiles and tab groups it shared, and where the session was, as the compositor tells it. A program holding what cannot yet be made again is let go when the compositor ends, and the log says what it held (ADR 61, steps 2 and 3). Its reader is fuzzed, in `fuzz/`, outside the workspace, beside the configuration and what crosses omorfos's own sockets. Depends on `omorfos-ipc`. |
| `omorfos-session` | started | What a session does besides draw (ADR 35). Started by the compositor with the session, it locks the screen when logind asks and before the machine sleeps, holding sleep back until the compositor says it is locked. Once at login, as `autostart`, it starts what the desktop entries in `~/.config/autostart` and the system's say. As a command, it does what the keys for the volume, the brightness and what is playing ask: the volume set by WirePlumber's `wpctl`, the brightness by logind, players told over D-Bus (MPRIS), and the level then shown as a notification that takes the place of the one before; and sleep, restart and shut down, asked of logind; and for the lock screen, `offered`, what logind lets be done without a password and what holds the machine, `--locked` to ask so, and `log-out` (ADR 53). |
| `omorfos-ask` | started | What asks the user for a secret (ADR 48): for now polkit's agent for the session. Started by the compositor with the `ask` role, it puts up the sealed prompt, chooses whose password to ask for, and has polkit's own helper check it. |
| `xdg-desktop-portal-omorfos` | started | What applications ask the desktop through the portals, answered for omorfos, over D-Bus: how the desktop looks, light or dark and in what colour, read from the theme and told again when it changes; pictures of the screen; and sharing the screen as a PipeWire stream, the compositor putting each picture straight into the stream's memory. |
| `omorfos-shm` | done | Writes pixels into memory a client shares with the compositor, every row checked to lie inside it, through the file behind the memory, without `unsafe` (ADR 115). |
| `omorfos-pipewire` | done | Holds a PipeWire stream's buffers while a picture is put in them, and makes the memory of each as a file of its own, which the compositor can be given. The one crate that may use `unsafe`, until the PipeWire bindings offer this safely (ADR 41). |
| `omorfosctl` | done | Command-line client for the IPC socket: state, actions, configuration check and reload. |

Crates are created when their first task starts, not before.

## Principles

- **The domain is a state machine.** Adapters call `Desktop` methods as
  things happen (a window was mapped, a titlebar was clicked) and read back
  what to show with `frames()` and `focused()`. This keeps window management
  deterministic and testable without a display. The frame (a tab group of
  one or more windows) is the unit of position, stacking and state. See
  [adr/0004-domain-model.md](adr/0004-domain-model.md).
- **Hardware sits behind the session.** DRM/KMS, libinput and the seat are
  a backend that feeds `Input` in and draws with `render`, so every policy
  decision is tested without them. See
  [adr/0010-hardware-backend.md](adr/0010-hardware-backend.md).
- **Configuration is a value.** Reload builds a whole new validated value
  and swaps it in. Each file stands alone: one that fails to load keeps the
  value it had, the others still apply, and the problem is kept as a
  diagnostic to show the user. See
  [adr/0003-configuration-loading.md](adr/0003-configuration-loading.md).
- **The compositor maps configuration to the domain.** `omorfos-config` and
  `omorfos-core` do not depend on each other; the binary translates config
  values into domain commands.
- **Components are processes, not plugins.** Panels, launchers and
  notification daemons are ordinary Wayland clients. They integrate through
  standard protocols (layer-shell, foreign-toplevel) and the
  IPC socket. Nothing third-party runs inside the compositor.
- **IPC is least-privilege.** The socket lives in `$XDG_RUNTIME_DIR` with
  mode `0600`, and the peer's credentials are checked. Peers may act as the
  user they are, but cannot make the compositor wait or grow: I/O is
  non-blocking and sizes are capped. See [IPC.md](IPC.md) and
  [adr/0008-ipc-and-components.md](adr/0008-ipc-and-components.md).
- **A program is not waited on, nor taken at its word for a size.** What
  a program is handed through a descriptor it gave is written without
  waiting on it, in one place for every program of ours that hands
  anything over. See
  [adr/0090-what-a-program-is-handed-is-written-without-waiting-on-it.md](adr/0090-what-a-program-is-handed-is-written-without-waiting-on-it.md).
  How large a program says something is is held to a most where it
  comes in: a frame in the domain, a canvas where it is allocated, and
  a surface where it becomes something to draw. See
  [adr/0091-nothing-a-program-shows-is-larger-than-a-frame-may-be.md](adr/0091-nothing-a-program-shows-is-larger-than-a-frame-may-be.md)
  and the reviews in [reviews/](reviews/).

## How the compositor is put together

A `Session` owns the event loop, the Wayland display and the `Compositor`.
A backend owns the screen and the input devices, and adds both to the
session. The loop sleeps until something happens. Each turn:

1. the backend's input sources feed `Compositor::input` with `Input`
   values, a small enum that hides where input comes from;
2. client requests are dispatched, reach the handlers in `handlers.rs` and
   become `Desktop` method calls;
3. `Compositor::refresh` reloads configuration if it changed, answers IPC
   peers, and then makes Smithay's view match the `Desktop`: which windows
   are mapped, where, in what order and state, and which has keyboard
   focus;
4. clients are sent what they are owed, and the backend draws with
   `Compositor::render`, generic over the renderer.

Nothing is polled. The compositor registers what it waits for besides its
clients (the configuration directory, IPC peers, programs it started) with
the loop, and reports through `Compositor::deadline` when it next needs a
turn regardless. See
[adr/0009-session-and-event-loop.md](adr/0009-session-and-event-loop.md).

The compositor draws, from its own scene rather than Smithay's `Space` so
that decorations interleave with windows correctly: client surfaces, frame
decorations, layer-shell surfaces (panels, wallpapers), the root menu, and
a notice listing configuration problems. The stacking order, top to bottom,
is: notice, menu, overlay layer, fullscreen windows, top layer, ordinary
windows, bottom layer, background layer. Pointer input follows the same
order.
Decorations and the menu are painted on the CPU by `paint` into a `Canvas`
and uploaded as textures, repainted only when their appearance changes. See
[adr/0007-decorations-and-menu.md](adr/0007-decorations-and-menu.md). A
frame's bottom corners are rounded by drawing its window in strips under a
painted border, which any renderer can do; see
[adr/0016-rounded-corners.md](adr/0016-rounded-corners.md).
What a program shows, a window, a pop-up, a panel or a pointer, becomes
what is drawn in one module, `surfaces`, which leaves out a surface said
to be larger than a frame may be and takes a window to be no larger;
`clippy.toml` refuses the functions of Smithay's it stands in front of
anywhere else. See
[adr/0091-nothing-a-program-shows-is-larger-than-a-frame-may-be.md](adr/0091-nothing-a-program-shows-is-larger-than-a-frame-may-be.md).

Everything above is in units of layout, not pixels, in one space that
all the outputs show a part of. Each output has a position in it and a
scale, automatic or configured, that turns units into pixels when drawing;
applications are told the scale so that they draw sharply. Outputs come
and go as screens are plugged in. See
[adr/0011-scaling.md](adr/0011-scaling.md) and
[adr/0015-several-outputs.md](adr/0015-several-outputs.md).

Because the renderer and the input source are both parameters, the tests in
`crates/omorfos/tests/integration` run the whole compositor against a real
Wayland client with the pixman software renderer and assert on pixels. See
[adr/0005-compositor-adapter.md](adr/0005-compositor-adapter.md).

## Configuration

Files live in `$XDG_CONFIG_HOME/omorfos/` (default `~/.config/omorfos/`):
`config.yaml`, `keys.yaml`, `rules.yaml`, `theme.css`, `menu.yaml`. All are
optional; built-in defaults apply when a file is absent. The format is
described in [the guide](guide/README.md).

Live reload is three small pieces the compositor wires together:
`Following` (a `Watcher`, an inotify descriptor that wakes the event loop,
where one can be made), `Debouncer` (a pure timer state machine) and
`Store` (the configuration in effect). Where a `Watcher` cannot be made,
as when the user's inotify instances have run out, or one cannot be read,
`Following` has the files looked at at least each second instead,
watching tried again before each, and says why for the program to tell
(#309, #322). The shell's programs and the portal follow it the same
way, without the wait after a change that the compositor's `Debouncer`
gives.
