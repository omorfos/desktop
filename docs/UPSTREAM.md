# Upstream

What is to be taken back to the projects omorfos is built on: faults in
them that omorfos works around, and what it waits on them for. Each says
what is wrong, what omorfos does meanwhile, and how to find out whether
it is still so, so that a workaround goes as soon as it can and a report
is not made of something already fixed.

Nothing here has been reported yet unless it says so. Reporting is done
by the maintainer, or by an agent the maintainer has asked to.

When a dependency is updated, run through the checks of what it is in.
When one shows the fault gone, take the workaround out, tick the roadmap
item it names if there is one, and remove the entry.

## Smithay

The checks read the source of the version in `Cargo.lock`:

```sh
S=$(ls -d ~/.cargo/registry/src/*/smithay-$(awk '/^name = "smithay"/{getline; print $3}' Cargo.lock | tr -d '"'))
```

### What is added to an object is kept without end

- **Wrong:** Smithay keeps every rectangle added to a `wl_region`
  (`RegionAttributes::rects`) and every kind a clipboard source offers,
  with no most: a program that adds a million costs the compositor a
  million. The protocols set no most, but a compositor may end a program
  that asks for more than it will keep, with `no_memory`. And a region
  is copied whole into each surface it is set on, as what is opaque of
  it or what takes input, and again as the surface is committed
  (`RegionAttributes` is a `Vec`, cloned), so one region of 4096
  rectangles set on a thousand surfaces is kept a few thousand times
  over. Held in an `Arc`, a region set on many surfaces would be kept
  once.
- **Meanwhile:** the relay ends a program that adds more than 4096 to one
  object (`journal::MOST_ADDED`, finding 5 of
  `docs/reviews/2026-11-15-what-a-client-can-cost.md`), or more than
  65,536 to all of its objects together (`journal::MOST_ADDED_IN_ALL`,
  finding 1 of `docs/reviews/2026-11-22-the-whole-tree-again.md`). What
  is added to an object is counted against the second once more for each
  thing kept that names the object, a surface its region is set on among
  them (finding 1 of
  `docs/reviews/2026-11-24-the-pull-requests-merged-on-23-november.md`),
  so that the copies are counted too. A program connected through the
  relay reaches Smithay with no more than that, which is some megabytes.
  One connected without the relay, as in the nested backend or once the
  relay has been given up, is not held to it.
- **Check:** `grep -n 'rects.push\|fn add' "$S"/src/wayland/compositor/handlers.rs "$S"/src/wayland/selection/*/source.rs`
  shows whether anything counts them first, and
  `grep -n 'region.*clone\|attributes_mutex.lock().unwrap().clone()' "$S"/src/wayland/compositor/handlers.rs`
  whether a region is still copied into each surface.

### Every kind a program offers is sent on, however many and however long

- **Wrong:** every kind a source of the clipboard, of the selection or of
  a drag is given, when it is made or at any time after, is sent to the
  program next given the keyboard or dragged over, and to every program
  that may read the clipboard at any time. A few hundred kinds of four
  thousand bytes are more than a socket holds beside what the compositor
  keeps for a program that is not reading (ADR 45), so that program is
  ended, with whatever was not saved in it (finding 3 of
  `docs/reviews/2026-11-19-after-the-redesign-of-windows.md`). A
  compositor is told of a selection only before it is set
  (`SelectionHandler::new_selection`), cannot refuse it there, and is not
  told of a kind at all.
- **Meanwhile:** the relay ends a program that offers more than 256 kinds
  from one source, or one longer than 255 bytes (`journal::MOST_KINDS`,
  `LONGEST_KIND`), whatever the source is for. For a program connected
  without the relay, the compositor takes off the clipboard, and out of
  the selection, what is offered in more or longer, just before another
  program is given the keyboard (`Compositor::hold_what_is_offered`);
  such a program can still end the keeper of the clipboard, which is told
  as soon as it is set, and a program it drags over.
- **Check:** `grep -n 'mime_types.push' -B8 "$S"/src/wayland/selection/*/source.rs`
  shows whether a kind is counted or measured before it is kept.

### Nothing holds a program to a number of descriptors

- **Wrong:** every pool of shared memory a program makes keeps its
  descriptor in the compositor for as long as the pool lasts
  (`wl_shm.create_pool`, Smithay's `Pool`), and every buffer of the
  graphics card one for each plane (`zwp_linux_buffer_params_v1.add`);
  Smithay counts neither by program. A program that makes a thousand
  small pools has taken a thousand of the compositor's descriptors. A
  way to say the most a client may keep, or a count of what each client
  holds, ended with `no_memory` past it, would let a compositor hold
  each program to its share.
- **Meanwhile:** the compositor raises its limit to the hard one
  (ADR 93) and, out of descriptors, takes no new program on until one is
  free rather than ending; and the relay holds each program that
  connects through it to 4096 descriptors (`link::MOST_DESCRIPTORS`,
  finding 4 of `docs/reviews/2026-11-15-what-a-client-can-cost.md`). A
  program connected without the relay, as in the nested backend or once
  the relay has been given up, is held only by the limit.
- **Check:** `grep -rn 'OwnedFd\|RawFd' "$S"/src/wayland/shm/ "$S"/src/wayland/dmabuf/ | grep -i 'count\|most\|limit'`
  shows whether anything counts them.

### A sandbox's socket is taken from as though it could not wait

- **Wrong:** `SecurityContextListenerSource` sets the socket a program
  hands over not to wait, once, and takes from it until it would
  (`listener_source.rs`). Whether a socket waits belongs to every
  descriptor of it, and the program that made the sandbox holds one: it
  sets it to wait again, connects once, and the compositor's loop waits
  in `accept` for good. Taking from it on a thread, or asking `poll` each
  time with the program unable to change the answer, would not rest on
  the flag.
- **Meanwhile:** the relay answers for every sandbox made through it and
  listens on each from a thread of its own (finding 1 of
  `docs/reviews/2026-11-16-what-the-first-review-did-not-look-at.md`), so
  the compositor is never handed one. One made by a program connected
  without the relay, as in the nested backend or once the relay has been
  given up, still is.
- **Check:** `grep -n 'set_nonblocking\|accept' "$S"/src/wayland/security_context/listener_source.rs`
  shows whether it still rests on the flag.

### A second input method puts out the first

- **Wrong:** asked for a second input method while there is one,
  `InputMethodHandle::add_instance` (`src/wayland/input_method/input_method_handle.rs`)
  sends `unavailable` to the one there already and leaves the second
  untold. The protocol has the second told and the first kept. The fix is
  a line: send `unavailable` to the new object, not the one held.
- **Meanwhile:** `crates/omorfos/src/typing.rs` answers for the input
  method manager itself and refuses a second while there is one, handing
  the rest to Smithay.
- **Check:** `grep -n -A10 'fn add_instance' "$S"/src/wayland/input_method/input_method_handle.rs`
  shows which object is told. To be sure, put `delegate_input_method_manager!`
  back in place of the compositor's own `Dispatch` for the manager and the
  input method, and run
  `cargo test -p omorfos --test integration typing::a_second_input_method_is_refused_and_the_first_stays_the_one`.

### A lock that was never granted unlocks the session

- **Wrong:** `unlock_and_destroy` on an `ext_session_lock_v1` that was
  never told `locked` (`src/wayland/session_lock/lock.rs`, the arm for
  `Request::UnlockAndDestroy`) posts `invalid_unlock`, and then calls
  `SessionLockHandler::unlock` all the same, which is not told which
  lock asked. So any program whose request to lock was refused, by the
  compositor or because another holds the session, can unlock the
  session with the object it was left. The fix is to `return` after the
  error, and to say to `unlock` which lock it is.
- **Meanwhile:** omorfos serves `ext-session-lock-v1` itself, in
  `crates/omorfos/src/lock.rs`, refusing with `invalid_unlock` an unlock
  from any lock but the one holding the session, and from that one until
  it has been told `locked`.
- **Check:** `grep -n -A8 'Request::UnlockAndDestroy' "$S"/src/wayland/session_lock/lock.rs`
  shows whether it still unlocks after the error.

### Every screen a lock surface is asked on is kept until an unlock

- **Wrong:** `get_lock_surface` (`src/wayland/session_lock/lock.rs`)
  pushes the `wl_output` it names on `SessionLockManagerState`'s
  `locked_outputs`, for any lock, a refused one too, and only the
  `unlock_and_destroy` Smithay is handed empties it. A program binds
  `wl_output` as often as it likes, and each binding is another entry,
  kept after the program and the binding have gone; and the list is
  searched in full at each request. It should be kept for each lock, and
  emptied as the lock goes.
- **Meanwhile:** omorfos serves `ext-session-lock-v1` itself in
  `crates/omorfos/src/lock.rs`, tracking live surfaces per active lock
  and discarding them on unlock or takeover.
- **Check:** `grep -n 'locked_outputs' "$S"/src/wayland/session_lock/*.rs`
  shows where it is added to and emptied.

### A lock surface cannot be sent a fresh configure at the same size

- **Wrong:** `LockSurface::send_configure` (`src/wayland/session_lock/surface.rs`)
  drops the configure whenever `last_state == &server_pending`, and
  neither `LockSurfaceAttributes` nor an unconditional configure method
  is exposed. A compositor cannot send a fresh configure serial on wake
  to fence pre-sleep commits (#353).
- **Meanwhile:** omorfos serves `ext-session-lock-v1` itself in
  `crates/omorfos/src/lock.rs`, sending a fresh configure serial on wake
  even when the output size has not changed.
- **Check:** `grep -n -A12 'fn get_pending_state\|fn send_configure' "$S"/src/wayland/session_lock/surface.rs`
  shows whether an unconditional configure method exists.

### A window icon whose buffer is destroyed ends its program

- **Wrong:** `xdg-toplevel-icon` raises `no_buffer` when a buffer given as
  an icon is destroyed before the icon, which ends the program's
  connection. Programs built on Chromium and Electron, Visual Studio Code
  among them, destroy the buffer once the icon is set, and other desktops
  let it go.
- **Meanwhile:** omorfos serves the protocol itself, in
  `crates/omorfos/src/icons.rs`, and lets the destroyed buffer go
  (ADR 54).
- **Check:** `grep -n 'no_buffer\|NoBuffer' "$S"/src/wayland/xdg_toplevel_icon.rs`.
  If it is no longer raised for a buffer destroyed after the icon was set,
  serve the protocol by Smithay's again and run
  `cargo test -p omorfos --test integration switcher::a_program_that_destroys_its_icons_pixels_keeps_its_window_with_its_applications_icon`.

### Buffers in shared memory kept until the next is attached

- **Wrong:** a buffer in shared memory is kept until the program attaches
  another, with no way to let it go once its pixels have been copied to
  the card. foot says so: "compositor is not releasing buffers
  immediately".
- **Meanwhile:** nothing; it costs foot a copy of what changed. The
  roadmap item "Buffers in shared memory released as soon as they are
  drawn" says why it is not done in omorfos.
- **Check:** run `foot` in omorfos and look in the journal for that line;
  and look in Smithay's changelog, or in
  `"$S"/src/backend/renderer/utils/wayland.rs`, for a buffer released
  once imported.

### What the X11 window manager asks is left unsent

- **Wrong:** `X11Wm` leaves some of what it asks of the X server, such as
  that a selection is now held, unsent until it next asks something with
  an answer, which may be a long time. Until then no program written for
  X11 can paste what was just copied.
- **Meanwhile:** `sent()` in `crates/omorfos/src/x11.rs` asks something
  short with an answer after each, which sends everything (ADR 27).
- **Check:** take the calls to `sent()` out and run
  `cargo test -p omorfos --test integration x11::what_any_other_program_copies_or_selects_can_be_pasted_by_one_written_for_x11`.
  If it passes as often as it does with them, Smithay flushes for itself.

### Each kind offered to programs written for X11 is a wait on the X server

- **Wrong:** when a program written for X11 asks which kinds what was
  copied comes in (`TARGETS`), `X11Wm` asks the X server for an atom for
  each kind, one at a time, waiting for each answer
  (`intern_atom(false, …).reply_unchecked()` in `src/xwayland/xwm/mod.rs`).
  The X server can be waiting on the compositor meanwhile, as above.
- **Meanwhile:** the compositor hands on at most 32 kinds, each written as
  a kind is (`for_x11` in `crates/omorfos/src/x11.rs`, finding 6 of
  `docs/reviews/2026-11-15-what-a-client-can-cost.md`), so the waits are
  few.
- **Check:** `grep -n 'intern_atom' "$S"/src/xwayland/xwm/mod.rs` shows
  whether they are still asked one by one and waited on; asked all at
  once and the answers read after, the most could go.

### The primary screen can only be asked by waiting

- **Wrong:** the X server's primary screen is asked by
  `X11Wm::get_randr_primary_output`, which waits for the X server's
  answer; the X server can be waiting on the compositor at the time, which
  froze the tests when it was tried.
- **Meanwhile:** programs written for X11 are not told which screen is
  primary (the roadmap item that "Waits on: Smithay").
- **Check:** `grep -n 'randr\|primary' "$S"/src/xwayland/xwm/mod.rs` for
  a request that does not wait for its answer.

### A screen changed while the X server goes ends the compositor

- **Wrong:** on a RandR `OUTPUT_CHANGE`, `handle_event`
  (`src/xwayland/xwm/mod.rs`) asks the X server for its primary screen,
  and where it changed calls `xwm.get_randr_primary_output().unwrap()`,
  which asks twice more and waits for each answer. A connection that
  fails between the first answer and the last, as one to an X server
  that has just ended does, panics in the compositor's turn, and the
  compositor ends with its programs written for X11. Every other failed
  answer there is handed back as an error, which Smithay logs. Handing
  this one back with `?` too would mend it.
- **Meanwhile:** nothing: the window is three answers wide, and the
  session starts the compositor again (ADR 60). The watch on the turn
  (#349, ADR 140) cuts off an X server the turn is stuck waiting on, and
  so may cut it in just this wait: the compositor is then started again
  rather than frozen, as the maintainer chose.
- **Check:** `grep -n 'get_randr_primary_output()' "$S"/src/xwayland/xwm/mod.rs`
  shows whether it is still `unwrap`ped.

### A window manager dropped leaves its transfers in the event loop

- **Wrong:** each copy or paste between a program written for X11 and one
  written for Wayland puts the Wayland program's pipe in the event loop,
  with a callback that asks the handler for the window manager
  (`xwm_state`) by its id. When the `X11Wm` is dropped, its transfers
  only log that they were "freed before being removed from EventLoop"
  (`impl Drop for IncomingTransfer` and `OutgoingTransfer` in
  `src/xwayland/xwm/mod.rs`), and the callbacks stay. An incoming
  transfer still waiting, its source disabled, holds the pipe open, so
  the Wayland program reading the paste waits for an end that does not
  come; and nothing in `X11Wm` says whether a transfer is under way, so
  a compositor cannot tell when a manager it let go of may be dropped.
- **Meanwhile:** the compositor keeps the manager it let go of, and
  answers `xwm_state` by id from it, until another is let go of; a paste
  cut short by its X server ending is left to the program reading it.
- **Check:** `grep -n -A10 'impl Drop for IncomingTransfer' "$S"/src/xwayland/xwm/mod.rs`
  shows whether a dropped transfer takes its source out of the loop and
  closes its pipe.

### The X11 window manager keeps its event loop, and with it the X server

- **Wrong:** `X11Wm::start_wm` (`src/xwayland/xwm/mod.rs`) puts in the
  event loop a source whose callback holds a `LoopHandle` of that loop,
  and keeps no token to take it out again. calloop 0.14 does not let go
  of its sources when the `EventLoop` is dropped, so the loop holds
  itself, and nothing in it is ever dropped: a compositor's display,
  with every program's connection, the X server's among them. The X
  server runs on until the process ends, and Smithay's thread that
  reads its events and the one that waits for it with it. A compositor
  runs once a process, but the tests start hundreds: each X server kept
  a display number of the 33 Smithay tries, and the tests ran out.
- **Meanwhile:** `Session`'s `Drop` (`crates/omorfos/src/session.rs`)
  takes the display's own source out of the loop, which drops it, so
  the X server's connection closes and it ends. The loop itself, with
  the window manager's source, is still never dropped: an event loop and
  a thread a session with an X server, in the tests.
- **Check:** `grep -n -B2 -A8 'let event_handle = handle.clone()' "$S"/src/xwayland/xwm/mod.rs`
  shows the callback holding the handle; and calloop's `EventLoop`
  having a `Drop` that clears its sources would mend it as well. To be
  sure, take the `Drop` out and run
  `cargo test -p omorfos --test integration x11::an_x_server_ends_with_its_session`.

### The surfaces of an X server that stopped are kept, and taken for the next one's

- **Wrong:** `XWaylandShellState` keeps the surface of each window of a
  program written for X11 by the number the X server gave it
  (`by_serial` in `src/wayland/xwayland_shell.rs`), to pair the two
  whichever is heard of first, and never lets go of one: not once they
  are paired, as each later commit puts it back, nor once the surface or
  the X server has gone. An X server started again in the same
  compositor numbers its windows from one again. A window of its that
  says its number over X11 before its surface does over Wayland is then
  paired with the surface of a window of the X server before, which is
  gone, and is never shown. It failed
  `x11::an_x_server_that_dies_is_started_again_where_programs_expect_to_find_it`
  in four runs of sixty in the nightly stress of 19 November 2026, on
  both architectures. A session can lose the same race: it takes hearing
  of the window over X11 first. It also keeps a little for every such
  window there has ever been, menus and tooltips among them, for as long
  as the compositor runs.
- **Meanwhile:** `recover_x11` in `crates/omorfos/src/x11.rs` takes the
  protocol's global away and makes the state anew whenever an X server
  has stopped, so the next starts with nothing kept. What is kept while
  one X server runs is left as it is.
- **Check:** mended in Smithay by `253c154` of 28 April 2026 ("xwm: clean
  up by_serial hash map when surface is destroyed"), which was in no
  release on 19 November 2026, 0.7.0 being the last.
  `grep -n 'add_destruction_hook' "$S"/src/wayland/xwayland_shell.rs`
  shows a surface taken out again as it is destroyed. Then take the two
  lines out of `recover_x11`; the count in
  `x11::an_x_server_that_dies_is_started_again_where_programs_expect_to_find_it`
  stays, and says whether it still holds.

### The X11 window manager is asked for after it has gone

- **Wrong:** a window manager's `XwmId` is written into its X server's
  client data as it starts (`insert_if_missing` in `X11Wm::start_wm`,
  `src/xwayland/xwm/mod.rs`) and never taken out, and the commit hook
  (`serial_commit_hook`, `src/wayland/xwayland_shell.rs`) asks the
  handler for that manager on every commit of a surface that ever had a
  serial, which `Cacheable::commit` keeps. A compositor that drops its
  manager when the X connection closes, as a program can make it do,
  is then asked for one it no longer has; cosmic-comp's `unwrap`s it too.
- **Meanwhile:** `disconnected` in `crates/omorfos/src/x11.rs` keeps the
  manager let go of, `xwm_state` answers by id, and an X server whose
  manager has gone is ended by cutting its connection, which the session
  lets go of by name in the same turn, as wayland-backend would not
  while the X server says nothing ("A connection cut is let go of only
  once some client speaks", below), and the X server is dropped only
  once its connection is gone ("Xwayland's connection cut twice ends the
  compositor"). One that is not ready in time is dropped, which is its
  cut, and let go of in the next turn (ADR 140).
- **Check:** `grep -n -A20 'fn serial_commit_hook' "$S"/src/wayland/xwayland_shell.rs`
  shows whether the hook still asks for a manager whose id it has not
  checked; `xwm_state` returning an `Option`, or `X11Wm`'s `Drop` taking
  the id out of the client data, would mend it.

### Xwayland's connection cut twice ends the compositor

- **Wrong:** `XWaylandClientData::disconnected`
  (`src/xwayland/xserver.rs`) takes the process it waits for with
  `take().unwrap()`, so it panics if told a second time; and
  `XWayland`'s `Drop` cuts the X server's connection whether or not it
  was cut already. wayland-backend tells it again where the connection
  was cut and not yet let go of ("A connection cut is let go of only
  once some client speaks", under wayland-rs), and as the panic is in a
  drop, a session that ends meanwhile, as one whose test failed does,
  aborts the process (#347). Doing nothing where there is no process
  left to wait for would mend it.
- **Meanwhile:** where `disconnected` in `crates/omorfos/src/x11.rs`
  cuts the X server's connection, the session lets go of it in the same
  turn, before anything can drop the `XWayland`. Where `manage_x11`
  drops the `XWayland` of an X server not ready in time, which cuts it,
  the session lets go of that in the next turn, before clients are read
  from (ADR 140); a connection wayland-backend had cut already, as
  below, would be cut a second time there. That is not all that
  cuts it: wayland-backend cuts it itself where it cannot write to it, as
  once it keeps 1 MiB for an X server that is not reading
  (`KEPT_FOR_A_PROGRAM`, `crates/omorfos/src/session.rs`), and lets go
  of that cut only as of any other. Until then, `disconnected` cuts it
  again, as does the `XWayland` dropped, and wayland-backend can itself
  cut it twice in one send ("A connection cut is let go of only once
  some client speaks", under wayland-rs). Letting go of that cut too, in
  omorfos, is on the roadmap; it was so before #347.
- **Check:** `grep -n -A10 'fn disconnected' "$S"/src/xwayland/xserver.rs`
  shows whether the process is still `unwrap`ped.

### What Xwayland's process is waited on with may not start

- **Wrong:** `XWaylandClientData::disconnected`
  (`src/xwayland/xserver.rs`) waits for the X server's process on a
  thread it starts with `std::thread::spawn`, which panics where no
  thread can be started, as where a session's limit of processes has
  been reached (ADR 95). The compositor ends, where its X server alone
  has. Starting it with `std::thread::Builder::spawn`, and waiting where
  it cannot, or not at all, would mend it.
- **Meanwhile:** nothing; it is on the roadmap.
- **Check:** `grep -n -A12 'fn disconnected' "$S"/src/xwayland/xserver.rs | grep -n 'thread::spawn'`
  shows whether it is still started so.

### Xwayland cannot be started when first asked for

- **Wrong:** Smithay makes the X sockets itself, privately, as it starts
  `Xwayland`, so the compositor cannot listen on them first and start the
  X server only when a program connects.
- **Meanwhile:** `Xwayland` is started with the session (ADR 27).
- **Check:** `grep -n 'pub fn spawn\|listen\|socket' "$S"/src/xwayland/xserver.rs`
  for a way to hand it sockets already listened on.

### An X server cannot be started where `/tmp/.X11-unix` is read-only

- **Wrong:** Smithay makes both of an X server's sockets, the one in
  `/tmp/.X11-unix` and the abstract one, and gives up when the first
  cannot be made. Under WSL, whose own X server keeps that directory
  read-only, no X server can be started, though the abstract socket alone
  would reach every program there.
- **Meanwhile:** omorfos says that programs written for X11 cannot run,
  and the guide says to start it under `bwrap` with a directory of its
  own there (`docs/guide/wsl.md`).
- **Check:** `grep -n 'fn open_x11_sockets_for_display' -A25 "$S"/src/xwayland/x11_sockets.rs`
  for the abstract socket being kept where the one in the directory
  cannot be made.

### A window manager started against a running X server takes up none of its windows

- **Wrong:** `X11Wm::start_wm` manages the windows it hears of from then
  on. It does not ask the X server for those already there
  (`QueryTree`), nor read which surface each one is. A compositor
  started again under a running X server (ADR 60) would find its
  windows unmanaged.
- **Meanwhile:** the X server is started again with the compositor, and
  its programs close (ADR 27).
- **Check:** `grep -n -i 'query_tree' "$S"/src/xwayland/xwm/mod.rs` for
  the windows already there being taken up when the window manager
  starts.

### No safe way to write into a buffer a program shares

- **Wrong:** a program's buffer in shared memory is handed over only as a
  pointer, so writing a picture into it, as a screenshot does, needs
  `unsafe`, or a roundabout way to its file.
- **Reported:** <https://github.com/Smithay/smithay/issues/2288>, on
  14 November 2026, asking for a function that copies bytes into the
  buffer, checked to lie inside it, or else for the pool's descriptor.
- **Meanwhile:** `omorfos-shm` finds the file by where it is mapped, in
  `/proc/self/maps`, and opens again the descriptor of it that Smithay
  keeps (ADR 115). Its pictures fail if Smithay stops keeping one.
- **Check:** `grep -n -A3 'pub fn with_buffer_contents_mut' "$S"/src/wayland/shm/mod.rs`.
  In 0.7 its closure is given `*mut u8`, a pointer; it is fixed when there
  is a safe way to copy bytes into the buffer, or to be given its file.
  Not a `&mut [u8]`: the program can change the memory at any time, so a
  reference into it would be unsound. Meanwhile,
  `grep -n -A3 'struct InnerPool' "$S"/src/wayland/shm/pool.rs` must still
  show `fd: OwnedFd`; the capture tests fail if it does not.

### Tearing control is not there

- **Wrong:** no `wp_tearing_control_v1`, which games ask for to show a
  frame as soon as it is drawn.
- **Meanwhile:** not offered (the roadmap's "Smaller protocols").
- **Check:** `ls "$S"/src/wayland | grep -i tearing`.

### A screen that went is forgotten by a clock, not by an answer

- **Wrong:** no `wl_fixes`, in the core protocol from Wayland 1.26, whose
  second version's `ack_global_remove` lets a program say it has been
  told a global went, and a compositor forget the global once every
  program told has answered. Nor can a compositor count the answers
  itself: the registries a program has are known to `wayland-backend`
  alone (`known_registries`, in `src/rs/server_impl/registry.rs`).
- **Meanwhile:** what was told of a screen that went is kept for five
  seconds (ADR 15), and a program that binds it later is ended (#323,
  ADR 134).
- **Check:** `grep -rln 'wl_fixes\|WlFixes\|ack_global_remove' "$S"/src`
  shows whether Smithay offers it, and at which version. Once it does,
  take up ADR 134 and the roadmap's item for #323.

### Importing a buffer with no damage uploads all of it

- **Wrong:** the documentation of `ImportMemWl::import_shm_buffer` says
  that empty damage lets the renderer skip the upload; with no surface
  given, the GLES renderer uploads the whole buffer each time instead,
  and keeps no texture between calls.
- **Meanwhile:** the textures of window icons are kept by omorfos, per
  buffer, in `crates/omorfos/src/icons.rs`. Nothing else here imports
  without a surface.
- **Check:** `grep -n -A40 'fn import_shm_buffer' "$S"/src/backend/renderer/gles/mod.rs`
  for what is done when `surface` is `None` and `damage` is empty. Either
  the documentation or the code is to change; the cache is worth keeping
  whichever does.

### The version a protocol is offered at cannot be chosen

- **Wrong:** each protocol's state, as `XdgShellState::new`, makes its
  global at a version written into Smithay, so a compositor offers
  whatever version its Smithay has. Only `CompositorState` lets one be
  chosen, by `new` or `new_v6`. A compositor that is to raise a version
  on purpose, as omorfos is to with its relay (ADR 60), cannot: an
  update of Smithay raises it.
- **Meanwhile:** the test of what the compositor offers,
  `protocols::a_program_is_offered_what_is_listed_at_the_version_listed_and_nothing_else`,
  fails when an update raises a version, and the update brings the list
  in `crates/omorfos-ipc/src/protocols.rs` up to date, as the
  `dependencies` routine says, rather than be held back.
- **Check:** `grep -rn 'pub fn new[a-z_0-9]*' "$S"/src/wayland | grep -i version`
  for constructors that take one. As each protocol's does, offer it at
  the version in the list, and take this entry out once all do.

### What has changed can hold empty rectangles

- **Wrong:** `OutputDamageTracker::damage_output` can give rectangles of
  no width or height. A program may add an empty rectangle to its opaque
  region, as Firefox 153 does under its toolbars; it is kept as opaque,
  and each time the regions are compared it is given back as damage, since
  `Rectangle::overlaps`, and so `intersection`, take an empty rectangle
  inside another to overlap it. The pixman renderer's `map_texture` then
  builds a slice from a null pointer when asked to read such a part, which
  is undefined behaviour.
- **Meanwhile:** `Capture::due` in `crates/omorfos/src/capture.rs` drops
  empty rectangles from what has changed before a program is told or
  anything is read, and takes a change of nothing but them for none.
- **Check:** `grep -n -A10 'pub fn overlaps' "$S"/src/utils/geometry.rs`
  for whether an empty rectangle can overlap, and
  `grep -n 'opaque_regions' "$S"/src/backend/renderer/element/surface.rs`
  for whether empty opaque rectangles are dropped. Once neither lets one
  through, take the filter out and run
  `cargo test -p omorfos --test integration sharing::a_shared_window_that_says_an_empty_part_of_it_is_opaque_goes_on_being_shared`.

### A picture stretched in software fades at its edges

- **Wrong:** the pixman renderer draws a texture with
  `set_repeat(Repeat::None)`, so its bilinear filter blends what is beyond
  the texture's edge in as nothing, and a texture stretched fades toward
  its edges; one a pixel across, stretched, fades along all of its length.
  The GLES renderer clamps to the edge, and draws it whole. `Repeat::Pad`
  is what GLES does.
- **Meanwhile:** each piece of a shadow is cut, in
  `crates/omorfos-ui/src/shadow.rs`, with a border of one pixel copied from
  its edge, and drawn from within it (ADR 33). Other pictures it stretches
  are left as they are.
- **Check:** `grep -n 'set_repeat' "$S"/src/backend/renderer/pixman/mod.rs`.
  Once it pads, the border may go: cut the pieces without it and run
  `cargo test -p omorfos --test integration shadows::a_side_of_a_shadow_is_as_dark_to_its_ends_as_in_its_middle`.

### A texture made to draw into samples round to its other side

- **Wrong:** `Offscreen<GlesTexture>::create_buffer` makes a texture
  without setting how it is sampled beyond its edges, so it is OpenGL's
  default, `GL_REPEAT`: a texture drawn into and then sampled near its
  edge, as a blur does, takes in pixels from the opposite edge. The
  textures it imports are set to `GL_CLAMP_TO_EDGE`.
- **Meanwhile:** the blur's shader, `crates/omorfos/src/shader.rs`, folds
  each sample back over the edge, as the software blur mirrors, and then
  keeps it within the middles of the pixels at the edge, which is what
  clamping to the edge gives (ADR 33).
- **Check:** `grep -n -A30 'impl Offscreen<GlesTexture> for GlesRenderer' "$S"/src/backend/renderer/gles/mod.rs | grep -n WRAP`.
  Once it clamps, the shader's `clamp` may go: take it out and run
  `cargo test -p omorfos --all-features --test integration -- --include-ignored gpu::the_cards_shader`.

### Reading back a picture of no pixels in software is undefined

- **Wrong:** `ExportMem::map_texture` of the pixman renderer
  (`src/backend/renderer/pixman/mod.rs`) makes its slice with
  `slice::from_raw_parts` from the image's data, which for an image of
  no pixels is a null pointer: undefined behaviour even for an empty
  slice, and a build with debug assertions aborts there. It should give
  an empty slice for an empty mapping.
- **Meanwhile:** glass makes no picture of an area with nothing in it
  (`Picture::new` in `crates/omorfos/src/glass.rs`), as on a screen that
  has gone, so nothing of no size is read back.
- **Check:** `grep -n -B2 -A8 'fn map_texture' "$S"/src/backend/renderer/pixman/mod.rs`.
  Once it handles an empty mapping, the guard may stay: it also saves
  making a picture of nothing.

### Each pass drawn into a texture makes a framebuffer and a fence

- **Wrong:** binding a `GlesTexture` (`bind_texture` in
  `src/backend/renderer/gles/mod.rs`) makes a framebuffer, checks it is
  complete and deletes it when let go of, every time; and finishing a
  frame (`finish_internal`) makes an EGL fence and flushes, every time,
  though the next draw is into another texture of the same renderer. A
  blur is ten passes, each a bind and a frame: on a UHD 620 a pass was
  measured at about 350 µs, of which 40 µs in the framebuffer and 90 µs
  in the fence and flush (ADR 33). A framebuffer kept with its texture,
  and a way to finish a frame with no fence for what is drawn next by
  the same renderer, would leave the drawing.
- **Meanwhile:** fewer passes are made: what is behind glass is blurred
  from a picture half as large, which leaves out the two largest, and a
  sheet is not drawn again while nothing under it changes. Reaching GL
  directly would need `unsafe`, which omorfos does not add.
- **Check:** `grep -n -A12 'fn bind_texture' "$S"/src/backend/renderer/gles/mod.rs | grep -n GenFramebuffers`
  and `grep -n -A25 'fn finish_internal' "$S"/src/backend/renderer/gles/mod.rs | grep -n EGLFence`.
  If either is gone, measure a blur's passes again as ADR 33 did.

### A layer surface's size is cast to a number that may be below nothing

- **Wrong:** `set_size` on a `zwlr_layer_surface_v1`
  (`src/wayland/shell/wlr_layer/handlers.rs`) takes the program's two
  `u32`s `as i32` into a `Size`, whose making asserts while debugging
  that neither is below nothing: `set_size(2147483648, 1)` stops the
  compositor in a build with debug assertions. It is handled for a layer
  surface that was refused, too, as omorfos refuses one with `closed`
  and leaves the object, so any program that is not in a sandbox, with
  no role, reaches it (a security review of 12 December 2026). In a
  release the size is kept below nothing, which only a program with a
  role carries further. Taken with a bound, or refused with the
  protocol's `invalid_size`, it would be neither.
- **Meanwhile:** nothing. omorfos's releases and nightly builds have no
  debug assertions, so they do not stop; its tests do, as does a build
  for debugging.
- **Check:** `grep -n -A3 'Request::SetSize' "$S"/src/wayland/shell/wlr_layer/handlers.rs`
  shows whether the size is still cast with `as i32`.

### Panels are laid out in sums that can overflow

- **Wrong:** `LayerMap::arrange` (`src/desktop/wayland/layer.rs`) lays
  layer surfaces out in plain `i32` sums of what their programs choose:
  each margin, any `i32`, taken from the screen's size, and each
  exclusive zone, a `u32` taken `as i32`, added to its margin and to the
  area left for windows. A panel keeping the most an `i32` holds with a
  margin of 1, two keeping that much along one edge, or a margin of the
  least an `i32` holds overflow them: in a build with overflow checks the
  compositor stops, and in a release they wrap, so that the panels may
  be laid out as keeping nothing. Only a program with the role of a
  panel, an overlay or a box that asks reaches it. And what is left for
  windows is not held to the screen: panels keeping more than it leave
  a size below nothing, which Smithay's own `Rectangle::intersection`
  asserts against while debugging. Sums that stop at the ends of their
  numbers, and an area held to the screen, would mend both.
- **Meanwhile:** omorfos holds what the panels leave to the screen
  itself, without `intersection` (`outputs::left_free`), for the area
  given windows and for the mark that says the screen is captured; the
  sums inside `arrange` are as Smithay makes them. omorfos's releases
  and nightly builds have no overflow checks, so they wrap rather than
  stop; its tests stop, as does a build for debugging.
- **Check:** `grep -n 'amount as i32\|-= data.margin' "$S"/src/desktop/wayland/layer.rs`
  shows whether the sums are still plain, and
  `grep -n -B3 'self.zone = zone' "$S"/src/desktop/wayland/layer.rs`
  whether the zone is held to the screen before it is kept; if the sums
  saturate and it is held, `left_free` can go.

## wayland-rs (`wayland-backend`)

The checks read the source of the version in `Cargo.lock`:

```sh
W=$(ls -d ~/.cargo/registry/src/*/wayland-backend-$(awk '/^name = "wayland-backend"/{getline; print $3}' Cargo.lock | tr -d '"'))
```

### A connection cut is let go of only once some client speaks

- **Wrong:** `kill_client` only marks a client cut (`Client::kill`,
  `src/rs/server_impl/client.rs`): its socket stays open, and what it is
  asked, as its credentials, is still answered. It is let go of by
  `cleanup`, which `dispatch_all_clients`
  (`src/rs/server_impl/common_poll.rs`) runs only after a wait in which
  some client had something to read; while every client is quiet, one
  cut is never let go of. And `kill` is not idempotent: called on a
  client cut and not yet let go of, it tells the client's `ClientData`
  a second time that it was disconnected, which Smithay's for Xwayland
  does not survive ("Xwayland's connection cut twice ends the
  compositor", under Smithay). wayland-backend cuts a client itself too,
  where a write to it fails, as once as much is kept for it as it may
  be (`send_event`, `client.rs`; `attempt_write_message`,
  `src/rs/socket.rs`), and then, where the event ends the object it is
  sent to, writes again in `send_delete_id`, which does not look first
  at whether the client is cut, fails again, and cuts it a second time
  in the same send. `cleanup` run whatever the wait found, and `kill`
  doing nothing to a client already cut, would mend them.
- **Meanwhile:** `disconnected` in `crates/omorfos/src/x11.rs` says
  which connection it cut, and the session reads that one by name in
  the same turn (`let_go_of_cut` in `crates/omorfos/src/session.rs`),
  as `manage_x11` does of one not ready in time, read in the next:
  `dispatch_single_client` runs `cleanup` whatever it reads, and reads
  nothing from a client cut, saying only that the pipe is broken.
- **Check:** `grep -n -B2 -A14 'fn dispatch_all_clients' "$W"/src/rs/server_impl/common_poll.rs`
  shows whether `cleanup` is still reached only past a wait that found
  something, and `grep -n -A4 'fn kill(' "$W"/src/rs/server_impl/client.rs`
  whether `kill` looks first at whether the client is cut already;
  `grep -n -B3 'self.kill(DisconnectReason::ConnectionClosed)' "$W"/src/rs/server_impl/client.rs`
  shows where it cuts a client itself, `send_event`'s and
  `send_delete_id`'s writes that fail among them, and
  `grep -n -A9 'fn send_delete_id' "$W"/src/rs/server_impl/client.rs`
  whether it still writes to a client cut. With the first mended,
  `let_go_of_cut` and what `disconnected` says can go.

## wayland-rs (`wayland-scanner`)

### A one-event interface's events are matched as though there could be more

- **Wrong:** wayland-scanner (`src/common.rs`) marks every enum of
  messages `#[non_exhaustive]`, those of events a program receives among
  them. Where an interface has one event, as `xdg_wm_base` has `ping`,
  the one way to take its arguments out is a pattern that is not
  irrefutable, and its else runs for nothing a compositor can send: a
  region the coverage gate cannot count. Either of two would do: no
  `#[non_exhaustive]` on the enum of events a program receives where the
  interface has one event, or a way to have each event's arguments
  without a pattern, so that a ping's serial is had with nothing that
  can fail.
- **Meanwhile:** the answer to a ping is a file of its own,
  `crates/omorfos-shell/src/window/ping.rs`, and so is hearing what
  `ext_background_effect_manager_v1`, which has one event,
  `capabilities`, says, `crates/omorfos-shell/src/window/effects.rs`:
  the coverage gate leaves both out (ADR 2); a test still pings and
  reads the pong back, and others say blur may be had, and then not.
- **Check:** with the version in `Cargo.lock`, write the `if let` in
  `crates/omorfos-shell/src/window/ping.rs` as a plain
  `let xdg_wm_base::Event::Ping { serial } = event;`, and the one in
  `effects.rs` as a plain `let` too, and run
  `cargo check -p omorfos-shell`: it builds once the enums are whole.
  Then the files go back into `window.rs`, and out of the gate's list
  and ADR 2.

## GTK

### A second feedback of the buffers it may make ends a program

- **Wrong:** GTK before 4.24, told a second time what buffers of the
  graphics card it may make (`linux-dmabuf`'s feedback), unmaps the wrong
  pointer in `linux_dmabuf_format_table` (`gdk/wayland/gdkdmabuf-wayland.c`):
  what it was told the first time, on its heap, in place of the table.
  Where that lies on a page of its own the page goes, and the program
  ends as the `done` after frees it. A program kept through a change of
  compositor is told its feedback again by the next. Seen on 23 November
  2026: thirteen windows of Ghostty, one process on GTK 4.18.6, ended
  four seconds after a change. Fixed by GTK's a8a5692c ("wayland: Fix
  munmap() of the wrong pointer in the dmabuf format table", 26 July
  2026), first in 4.23.3 and 4.24.0; 4.18 and 4.20 have it still, and
  Debian 13 ships 4.18.6.
- **Meanwhile:** the relay holds back what the next compositor tells a
  kept program's feedback, and passes it on only where it is not as the
  program was told (`fed_back` in `crates/omorfos-relay/src/keep.rs`).
  A feedback that changed, as after the driver is updated, still reaches
  the program, and a GTK older than the fix may end on it.
- **Check:** the GTK of each distribution omorfos is packaged for, as
  `apt-cache policy libgtk-4-1` says on Debian and Ubuntu. Once it is
  4.24 or later everywhere, this entry goes; the holding back stays, as a
  feedback told again the same says nothing new to any program. Debian
  could be asked to take the fix, a line, into 13's package.

## Firefox and Mesa

### Firefox ends sharing the screen again after a change of compositor

- **Wrong:** Firefox, having shared the screen and stopped, then kept
  through a change of compositor by the relay (ADR 60), ends with
  SIGBUS as it shares again: every time on the laptop, Firefox
  153.7.0esr from Debian 13 on Mesa's `iris` 25.0.7 (#263, 29 November
  2026). It is WebRender uploading a texture
  (`TextureUploader::update_impl`, `tex_sub_image_2d_pbo`) and Mesa
  faulting in its own table of formats (`hash_table_search` under
  `_mesa_format_from_array_format`), at address 0 with `SI_KERNEL`, a
  pointer that is not one, not a file of ours shortened under a
  mapping. Mozilla's server has six crashes of that signature
  (`entry_is_free | hash_table_search`) since August 2026, five of them
  others', on Firefox 140 ESR to the 160 beta and kernels of Ubuntu
  24.04 and Debian 13: rare, and not ours alone. What omorfos has that
  nobody else does is a sequence that brings it about every time: share,
  stop, the compositor started anew beneath Firefox, share again. Firefox
  opened and the compositor started anew before its first share does not
  end. Once, after such a change, it ended the same way as its own prompt
  for the microphone was closed with Escape, with no second share: that
  is the crash its reporter sent, so the trigger may be any drawing
  after the change, not sharing alone.
- **The other thread:** [on 15 December](reviews/2026-12-15-firefox-and-resizing.md#firefox-loses-x-when-it-shares-again),
  Firefox 153.9.0esr on Mesa 26.2.8 held two X connections after
  stopping a window share, neither on a blank page. Replacing Xwayland
  broke both. On sharing again `XCloseDisplay` called `XSync`, which
  led to `_XDefaultIOError` calling `exit` while another thread faulted
  in Mesa. Three dumps of 29 November show both stacks too. Whether
  exit handlers freed the table under the drawing thread is not known.
  Software WebRender still ended with XIO. Replacing the portal still
  gave XIO and SIGBUS. No new request reached it in either trial.
- **Meanwhile:** with `DISPLAY` unset for Firefox alone, both shares
  worked with the same portal and BGRx buffers in graphics memory,
  modifier zero. See [updating](guide/updating.md) for the precaution
  taken on starting Firefox and before replacing Xwayland.
- **To report:** to Mozilla, with the sequence, the six crashes and
  `bp-7b4bbc0a-5f41-44eb-a1b7-13b040261129`, the one Firefox's own
  reporter sent. Include both stacks, the two connections and the
  control without `DISPLAY`. Reproduce with a fresh profile and
  `DISPLAY` set explicitly, replacing Xwayland under the browser.
- **Check:** the sequence, on each new Firefox and Mesa the laptop is
  given; and Mozilla's crash statistics for the signature.

## cosmic-text

The checks read the source of the version in `Cargo.lock`:

```sh
C=$(ls -d ~/.cargo/registry/src/*/cosmic-text-$(awk '/^name = "cosmic-text"/{getline; print $3}' Cargo.lock | tr -d '"'))
```

### Paragraphs of two directions in one line end the process

- **Wrong:** `ShapeLine::build` asserts that every paragraph
  `unicode-bidi` finds in a line has the direction of the first
  (`assert_eq!(line_rtl, rtl)`), and `Buffer::set_text` breaks lines
  only at line feeds and carriage returns. So text with another
  character that ends a paragraph (U+001C to U+001E, U+0085, U+2029)
  between a word set left to right and one set right to left, as
  `"a\u{2029}\u{5d0}"`, panics as it is shaped.
- **Fixed, not released:** on its `main` since 8 August 2026
  (<https://github.com/pop-os/cosmic-text/pull/508>), which lays the
  whole line out in the first paragraph's direction. 0.19.0, of 22 April
  2026 and the newest release on 5 December 2026, has the assertion.
  There is nothing to report.
- **Meanwhile:** `omorfos_ui::Text` makes every character that ends a
  paragraph a space before the text reaches the library
  (`shapeable` in `crates/omorfos-ui/src/canvas.rs`), a line feed
  and a carriage return among them, as what it sets is one line.
- **Check:** `grep -n 'assert_eq!(line_rtl, rtl)' "$C"/src/shape.rs`
  finds nothing once it is fixed. The replacement stays even then, for
  the one line; only its reason changes.

### Embeddings as deep as levels go end the process where a line is reordered

- **Wrong:** a line is reordered by raising its lowest odd level until
  it passes the highest (`new_lowest_ge_rtl().expect("Level error")` in
  `ShapeLine`'s reordering, `src/shape.rs:1537` in 0.19.0), which fails
  where every range left of the line is at 126, the deepest `unicode-bidi`
  allows: 127 is past it. A line of a number inside 62 embeddings of
  right to left (U+202B), `"1" + "\u{202B}"×62 + "1"×300 + "\u{5D0}"`,
  laid out with an ellipsis at the end, has that: the ellipsis takes the
  level of the range before it, and the first run, at a lower level, is
  left out (the next entry). It panics as it is drawn into 200 pixels.
  Measured without an ellipsis it does not.
- **To report:** `main` still has the `expect` (`src/shape.rs:1565`, as
  read on 5 December 2026). It keeps the first run there, so this text
  may no longer reach it, but a line wrapped so that it holds only text
  at level 126 would, as read and not run. The reordering could stop
  raising at the deepest level instead of failing.
- **Meanwhile:** `omorfos_ui::Text` leaves out every character that
  embeds or overrides a direction (U+202A to U+202E) before the text
  reaches the library (`shapeable`); an isolate (U+2066 to U+2069)
  leaves the text before and after it at the level outside, so no line
  is left wholly at 126: as read, and as tried with 726 texts of
  isolates 61 to 130 deep, of each kind and by turns, at three widths.
- **Check:** `grep -n 'expect("Level error")' "$C"/src/shape.rs` finds
  nothing once it is fixed. The embeddings stay left out even then: an
  override drawn as given reverses what a program's words seem to say.

### The first run of a line set right to left is left out when it is left to right

- **Wrong:** with no wrapping (`Wrap::None`), the run a line set right
  to left begins with is left out of the line when that run is set left
  to right (`src/shape.rs:1945-1946` in 0.19.0): `"123 \u{5D0}\u{5D1}"`
  draws without `123`. Seen in passing, by the security review of the
  fix for the entries above.
- **Fixed, not released:** `main` keeps that run (`src/shape.rs`, near
  1971, as read on 5 December 2026). There is nothing to report.
- **Meanwhile:** nothing: such a line is drawn without its first run,
  in a title, a notification or the launcher.
- **Check:** `grep -n 'span_index == start.span && (start.word, start.glyph) != (0, 0)' "$C"/src/shape.rs`
  finds it once it is fixed.

## The PipeWire bindings (`pipewire`)

### A listener let go of after what it listens to writes freed memory

- **Wrong:** a listener (`StreamListener`, `NodeListener`,
  `ClientListener`, the registry's `Listener`) unhooks itself from what it
  listens to when it is dropped (`spa::utils::hook::remove`), but holds
  nothing that keeps that alive. Dropped after its stream or proxy, which
  frees the list it is hooked into, it writes into freed memory, from
  code with no `unsafe` of its own: unsound. A struct with the stream
  written before its listener does it, as Rust drops fields in order.
  AddressSanitizer catches it on every run; glibc only now and then, as
  `corrupted size vs. prev_size` (issue #33).
- **Reported:** <https://gitlab.freedesktop.org/pipewire/pipewire-rs/-/work_items/123>,
  on 14 November 2026, with a fix for streams offered as merge request
  !280 (<https://gitlab.freedesktop.org/pipewire/pipewire-rs/-/merge_requests/280>);
  for proxies the maintainers are asked which way they would have it.
- **Meanwhile:** each listener is written before what it listens to, with
  why: the portal's `Share`, the recording watcher's `Followed`, and the
  tests' own. A listener made into a local variable after what it
  listens to is dropped first already.
- **Check:** in the version in `Cargo.lock`,
  `grep -n -B2 -A3 'impl<D> std::ops::Drop for StreamListener' $(ls -d ~/.cargo/registry/src/*/pipewire-*)/src/stream/mod.rs`
  and the structs it names: fixed when a listener keeps what it listens
  to alive, or its drop does nothing once that is gone. Then the order no
  longer matters, but it does no harm.

### No safe way to hold a stream's buffer or give one memory

- **Wrong:** a buffer of a stream is held, and one is made, only through
  raw pointers (`dequeue_raw_buffer`, `queue_raw_buffer`, `add_buffer`,
  `remove_buffer`), so sharing the screen without copying needs `unsafe`.
- **Reported:** <https://gitlab.freedesktop.org/pipewire/pipewire-rs/-/work_items/124>,
  on 15 November 2026, as five changes that together take every
  `unsafe` block out: a buffer that keeps its stream and can be queued
  later, `Data::fd` as a `BorrowedFd`, a setter for a chunk's flags,
  writable cursor metadata with its bitmap, and a safe `add_buffer` that
  takes the memory's descriptor. The maintainers are asked how they
  would have the first shaped before it is written.
- **Meanwhile:** `omorfos-pipewire`, the one place `unsafe` is
  allowed (ADR 41). Wanted soon.
- **Check:** in the version in `Cargo.lock`,
  `grep -n -A3 'pub fn dequeue_buffer\|pub fn add_buffer' $(ls -d ~/.cargo/registry/src/*/pipewire-*)/src/stream/mod.rs`.
  In 0.10 `dequeue_buffer` gives a `Buffer<'_>` borrowed from the stream,
  which cannot be held past the callback, and `add_buffer`'s callback is
  given `*mut pw_buffer`. It is fixed when a dequeued buffer can be held
  and queued later without a raw pointer, and a buffer can be given
  memory of the caller's own safely.
