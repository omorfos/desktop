# Firefox across a change of compositor, and a window resized by hand

## What was asked, and of whom

The laptop checks of [#139](https://github.com/omorfos/desktop/issues/139),
[#373](https://github.com/omorfos/desktop/issues/373) and
[#263](https://github.com/omorfos/desktop/issues/263), on 15 December 2026.
The reviewers for reliability, tests and experience read the relevant
changes from `bdfb75a2` to `ae5d7059`. The maintainer installed the
nightly build and tried the shares. The running compositor matched that
build byte for byte. The session was held through the install, with the
holder and relay from before it. The trials used Firefox 153.9.0esr,
Mesa 26.2.8-2, an Intel UHD 620 on i915, and foot 1.28.0.

## Findings

### Firefox loses X when it shares again

**Medium. Shown in the session.** A Wayland window can outlive the X
server and its program still end much later. This is the gap of #124.
The new evidence connects it to the crash in Mesa in #263.

The Firefox already running, with `DISPLAY=:0`, had no X connection
and kept its process and its connection to the relay through three
changes of compositor, five seconds apart. The check in
`crates/omorfos/tests/integration/real.rs:212` also passed: four
Xwayland processes in turn, no Firefox connection to any seen in 31
samples with both running. It starts Firefox on `about:blank` and
checks that the window comes back and draws. It never starts a share.

In a fresh profile, open a local page that calls `getDisplayMedia` on a
click and shows the stream in a video. Share a window, wait for the
preview and stop all its tracks. Match the two ends of each connection
by socket number in `ss -xnp`: the X socket's name can be on Xwayland's
line alone. With `DISPLAY=:0`, in both the software and fresh portal
trials below, Firefox went from no connection to X before sharing to
two after stopping. Start the compositor again. Firefox stays open.
In the first trial both descriptors were still open with no peer.
Start sharing again in the same tab.

| What was tried | What happened on the second share |
| --- | --- |
| Usual settings | Firefox closed. No new core dump. |
| `DISPLAY` unset for Firefox alone | The preview worked again. The same portal sent pictures both times. |
| `gfx.webrender.software=true`, confirmed in `about:support` | Xlib reported a fatal I/O error on `:0`. Firefox exited with status 11. |
| Usual rendering, the omorfos portal ended after the change and its replacement confirmed | The same Xlib error, then SIGBUS in Mesa. |

The portal agreed BGRx in graphics memory, modifier zero, on the
successful shares, including both without X. None of the three failed
attempts logged a new request to the omorfos portal. The crash with a
fresh portal does not need a pool kept by the old one.

Two threads in **the same dump** (`coredumpctl info 98146`, 02:23:32
GMT) explain why looking at the faulting thread alone was misleading:

- Thread 98843 was in `exit`, called by `_XDefaultIOError`, through
  `_XIOError`, `_XSend`, `_XReply`, `XSync` and `XCloseDisplay` from
  `libxul`. Xlib was already ending Firefox.
- Thread 98267 took SIGBUS (`SI_KERNEL`) in `hash_table_search` at
  `src/util/hash_table.c:353`, from `_mesa_format_from_array_format`
  at `formats.c:520`, under `_mesa_TexSubImage2D`. The offsets
  `0x6e5b78`, `0x20795f` and `0x23130c` were named with Debian's symbols
  for build ID `d29c0b3a3d5b1433acda9433f097a90419c63052`.

The three dumps of 29 November at 16:56, 16:58 and 16:59 also show
`XCloseDisplay` and `_XDefaultIOError` calling `exit` on another thread.
The two earlier dumps do not show that path in the 64 threads listed.
Drawing while exit handlers run could explain the fault; which memory
was freed or changed was not shown. Include both stacks in the
[report to Mozilla](../UPSTREAM.md#firefox-ends-sharing-the-screen-again-after-a-change-of-compositor).

**Test first.** Keep the check on a blank page. Beside it, have a
Wayland client open an X connection, check that it works, keep it
through the change and ask the server for a reply on that same
connection afterwards. Checking a replacement server's number or the
client's survival alone misses this. Keep the X server through the
change (#124), then try the second share again with `DISPLAY` set.

### The far edge moves when foot draws

**Low. Shown by a test.** A temporary test on `ae5d7059` ran a real
foot through the relay under CPU load, with the software renderer and
a 180 ms window transition. It stopped just that client while moving
the pointer, then let it draw after release. On each of the right
edge, left edge and top left corner it grew the frame by 83 units,
shrank it by 61 from the original, then grew it by 83 and let go.
All nine comparisons kept the overlapping text pixels in place, with
the theme's surface in the gap or the picture cut to the smaller frame.

When foot caught up, the frame grew by 78 rather than 83. For the
left edge, the right edge went from 1036 to 1031. For the top left
corner the bottom right went from (1031, 698) to (1026, 693).
`crates/omorfos/src/handlers.rs:107` accepts the size a client commits
once it has acknowledged the request. `set_client_size` in
`crates/omorfos-core/src/desktop.rs:2644` changes the size alone, keeping
the top left. Both predate the fix for stretching.

**Test first.** In `dragging.rs`, release the top left corner, then
have the client acknowledge the configure and commit five units less
in each direction. Check the bottom right before and after that commit.
Keep the opposite edges fixed when applying that reply, without
moving a window that resizes itself independently.

### The foot check passes with an invalid option

**Low. Shown on the laptop.** The existing foot check in `real.rs:269` passes
`--override=colors.alpha=1.0`. With foot 1.28.0,
`foot -C -c /dev/null --override=colors.alpha=1.0` exits 230:
`invalid section name: colors`. Running normally, foot still opens and
the check passes. It shows the program's errors only on failure.

**Test first.** Check the invocation with `foot -C` on the versions
used here and in CI. Use an empty configuration with the opaque default
if sufficient. The temporary pixel test used `colors-dark` and
`colors-light`, both accepted here.

## What else was checked

All 48 `dragging::` tests and both `real::foot` and `real::firefox`
passed. A claim that the test releases the X number without waiting on
success was dropped: `Claim::drop` in `x11.rs:179` waits for the socket.
The known cleanup gap on a failed assertion is separate.

The task manager's `Pane::draw` was timed in a temporary nightly build
with 250 sample processes, at scale two, on all eight logical CPUs
under load. Each draw followed a size one unit smaller in each
direction. After five warm-ups, all 30 draws at each size took longer
than one refresh at 60 Hz.

| Size in units | Median | 95th percentile |
| --- | ---: | ---: |
| 900 by 650 | 29.84 ms | 60.64 ms |
| 1920 by 1080 | 52.51 ms | 63.49 ms |

This measures painting, excluding submission and presentation. No one
judged a drag by eye on the physical screen. The trial did not cover a
whole-screen share, every Firefox profile, or a new run in CI.
