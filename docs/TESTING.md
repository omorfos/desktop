# Testing

How omorfos is tested, and how to write code that the coverage gate will
accept. The rules themselves are in [AGENTS.md](../AGENTS.md) and the
reasons in [ADR 2](adr/0002-coverage-policy.md).

## Where tests go

| What is tested | Where | How |
|---|---|---|
| The model: desktop, menus, keys, placement, decoration | `crates/omorfos-core/src/*.rs`, in `mod tests` | Plain values in, plain values out. No Smithay, no files, no clock. |
| Configuration | `crates/omorfos-config/src/*.rs`, in `mod tests` | Parse YAML or CSS text; assert on the value or on the message. |
| The compositor | `crates/omorfos/tests/integration/*.rs` | A real compositor and a real Wayland client on one thread, drawn in software. |
| The panel, launcher and notifications | Their own crates, and through the compositor in `integration/` | |
| The schemas and the guide | `crates/omorfos-config/tests/` | The schemas in `schemas/` and the examples in the guide, `docs/guide/`, are compared with the code. |

Put a behaviour in the model if it can live there: it is then tested
without a compositor, and the compositor's test only has to show that it
is wired up. The compositor only has a Smithay handler if a test makes a
client call it.

Test names are sentences about behaviour:
`a_submenu_closes_when_the_pointer_moves_to_another_row_of_its_parent`.

## Tiers

Running every test takes about five minutes under the coverage gate;
one module of tests takes a second.
So the gates come in tiers, each stopping at the first failure, and the
slowest are run while the maintainer tries a change rather than before.
`tools/gates.sh` runs each.

Each tier runs the tools at the versions `tools/versions` names, which CI
installs too, and refuses to run with one missing or at another version,
saying how to have it: `tools/versions.sh check` (#218). A tool is moved
to another version in that file first, and then in the workflows, where
`tools/versions.sh workflows`, which CI runs, says.

| Tier | When | What | About |
|---|---|---|---|
| `area <filter>...` | While writing a change, after each step | The tests of what is being changed: a crate (`-p omorfos-core`) or tests of the integration binary by name (`tiles::`) | 1–2 s, and the build |
| `commit` | Before every commit | `typos`, the commit hook's check, `cargo fmt`, clippy with all features, the links between documents, and once without the coverage gate the tests of what the change can reach: each crate, or the one test that reads a file outside the crates, by the list in `affected.sh` that every tier asks ([ADR 94](adr/0094-the-commit-tier-tests-what-a-change-can-reach.md)) | seconds to a minute and a half |
| `handover` | Before a build is handed over to be tried by hand | `typos`, `cargo fmt`, clippy with all features, every test once under the coverage gate as CI runs it, those that need a graphics card without it where there is one, the nightly build | 6 min |
| `rest` | Started as the build is handed over, while it is tried | Clippy without features, the coverage gate if `handover` did not run it on the same tree, the doctests, `cargo deny`, `zizmor`, `actionlint` and the actions' lockfile, `cargo doc` | 20 s, or 5 min |
| `all` | Where both are wanted at once, on the working copy | `handover`, then `rest` | what the two take |
| `commits [base [tip]]` | Before merging more than one commit | Each commit after `base` (`main`) alone, up to `tip` (`HEAD`), in a worktree of its own: formatting, clippy, and without the coverage gate the tests of each crate it reaches, as `commit` runs them; one whose tree has passed already, `commit` included, is not checked again, and one that reaches no crate (ADR 94) has its spelling and links checked only | seconds to a minute and a half a commit |
| `push` | Before every push | `handover` but the build, and `rest`, on the last commit, checked out in a worktree of its own, so the working copy may change while it runs; and `commits` for each other commit not yet pushed, on neither the branch's upstream nor `origin/main` (`tools/unpushed.sh`). Where the last commit has built nothing new since one on which everything passed, only what it reaches is run, without the coverage gate ([ADR 96](adr/0096-the-coverage-gate-is-the-last-commits.md)) | 6 min, or two where nothing is built, and what `commits` takes |
| `uncovered` | When the coverage gate has failed | Each line of the last run's regions not reached, by file, line and column | seconds |
| `stress <runs> [-p <crate>]... [<filter>]...` | After a test that starts a process, watches a file or starts an X server is added or changed | The test binaries of each crate named, or the integration binary, each `runs` times over with the filters given, as "Stress" says | what a run takes, times `runs` |

Where a change reaches the scripts, of the gates, the hooks or the
packaging, they are checked by `shellcheck`, and by `shfmt` against
`.editorconfig`, which says shell is indented by four; a tier says so
where either is not installed, and CI runs both, with the gates' own
test and a search for a line left in from debugging, for a change made
without the hooks.

[The survey of what scale other systems choose](reviews/2026-11-19-what-scale-other-systems-choose.md)
and [ADR 100](adr/0100-a-screens-scale-by-how-near-it-is-read.md) reach
the scripts as well: `tools/scale-survey.sh` worked their tables out,
and its `check` holds both to it there, by the machine's awk. CI holds
them by `mawk` and by `gawk`.

A failed coverage gate lists what it did not reach in the tier itself.
`handover` also refuses a line of Rust with the word `DBG` in it, which
is how a line put in only to find something out is marked, as does the
commit hook in `.githooks/` once `git config core.hooksPath .githooks`
has told git where it is.

Every commit passes `commit`. Nothing is pushed until the last commit
of it has passed every gate, and each commit before it `commit` or
`commits`: `push` runs them, the tiers write down in
`target/gates/passed` the tree each passed on, and `.githooks/pre-push`
refuses a commit whose tree is not written down. A commit changed after
it passed, as one amended to put right what the gates found, has another
tree and is checked again. The one branch it lets go unchecked is
`mocks`, the maintainer's pictures of parts not yet built, and only while
it shares no history with `main`: it holds no code, CI does not run on
it, and it cannot be merged into `main`. The coverage gate is the last commit's alone
([ADR 96](adr/0096-the-coverage-gate-is-the-last-commits.md)): each
commit before it builds and passes the tests of what it reaches, which
is what a bisect or a revert needs. CI runs every gate again on every
push, and the nightly stress run (see "Flaky tests") runs the suite many
times over.

Two runs of the coverage gate never run at once: a tier that runs it
waits for one already going. `area` and `commit` may run beside it.

The tests run on the machine itself. Where the directory X servers keep
their sockets in cannot be written to, as under WSL, the tiers give the
tests one of their own through bubblewrap (`bwrap`), which they then
need installed. This includes `tools/gates.sh area -p omorfos`, which
also builds `omorfos-pinentry` before running the compositor's tests,
just as `tools/gates.sh area ask::` does. The container of
`tools/reproduce-ci.sh` is for what CI
does differently, not for every run. `rest` does not run the coverage
gate again where `handover` ran it on the same tree, as the two runs
would be the same.

The failing test comes first, in `area`, and so does what a change is
likeliest to break: its own module, then those beside it. A whole run
finds what the area missed; it is not where a failure should first be
seen.

## The integration harness

`crates/omorfos/tests/integration/common.rs` has a `Session` (the
compositor, a 640 by 480 screen drawn with the software renderer, and its
own configuration directory) and a `Client` (a scriptable Wayland client).

```rust
let mut session = Session::with_config(&[("menu.yaml", MENU)]);
let mut client = session.connect();
session.open(&mut client, "app", (200, 100), RED);   // a window, on screen

session.compositor_mut().input(Input::Motion { x: 300.0, y: 200.0 }, 0);
session.step();

assert_eq!(session.draw().at(510, 218), PANEL);       // a pixel, 0xAARRGGBB
let events = client.take_events();                    // what the client was told
```

| To | Use |
|---|---|
| Run the compositor's side once | `session.step()` |
| Exchange everything with a client | `session.roundtrip(&mut client)` |
| Open a window, a decorated one, a layer surface | `session.open`, `open_decorated`, `open_layer` |
| Send input | `session.compositor_mut().input(Input::…, time)` |
| Do what a key binding would | `session.compositor_mut().perform(&action)` |
| Look at the screen | `session.draw().at(x, y)`; `draw_on(index)` for another output |
| Change the configuration while running | `session.write_config(name, contents)`, then `eventually` |
| Ask over IPC | `session.listen()`, `session.ask(…)` |
| Prove the event loop wakes by itself | `session.run_until(…)` |

### A session with nothing changing

`quiet::` is the third priority as a test: a session with a window open,
in a frame of ours, and nothing changing draws nothing, has no deadline to wake for, and
keeps nothing it allocates, turn after turn. What a turn allocates is
counted on the test's own thread by `allocation-counter`, which is the
allocator of the integration tests, and is held under a ceiling that only
comes down: a change that makes an idle turn allocate more fails it, and
one that takes allocations out lowers it in the same commit.

On a graphics card a frame that reaches the screen says when the next
may be drawn; where nothing was drawn, the hardware backend says so a
frame later, and only while `Compositor::awaits_frame` says something on
that screen waits to be told. The tests hold it to what
`Compositor::send_frames` tells, a window, a panel and a picture given
for the pointer among them, since a frame awaited that is never told
would wake the session at the screen's rate for good.

### Time

The session's clock is `session.now`, and it stands still. Nothing takes
time unless the test says so.

- `session.advance(by)` moves the clock and steps.
- The compositor's own clock, which what moves goes by, begins at the
  session's first step. Something started before any step (an action
  performed on a fresh session) is timed from before that, and seems not
  to move. Step once first.
- What the compositor paints, the switcher, the overview, is painted
  again as it refreshes, before it draws. A draw straight after a key or
  an action, with no step between, shows what was painted before it.
- `session.settle()` steps, then moves the clock on a second: enough for
  anything the built-in theme fades in or changes the colour of.
- A test's client reads only when the test has it read (`roundtrip`,
  `Client::receive`, or what calls them), however far the clock is moved
  meanwhile. What it was told of a screen is gone five seconds after the
  screen is (ADR 15): one that reads of a screen only after that binds
  what is gone, and the compositor ends it (#323). In a test that is
  not about that, have it read as the screen comes, with `roundtrip`
  twice: a turn to be told of it, and one for the compositor to take
  what it bound.
- A client the compositor ends for naming, on `wl_display`, an object
  that is not there, as binding what is gone is, fails its read with
  `EINVAL`, "Invalid argument", and not with what the compositor said:
  the tests' client is built on libwayland wherever every feature is
  on, as in every tier, and libwayland makes that errno of
  `invalid_object`, and of `invalid_method`, on `wl_display`, so the
  errno alone does not say which. What was said is in
  `session.compositor_mut().take_logged()`, and, with the test run alone
  with `WAYLAND_DEBUG=client` and `--nocapture`, in the last
  `wl_display#1.error`.
- A theme written by a test (`with_config`, `write_config`) has
  `* { transition: none; }` added, so things are there at once, and what
  goes is gone at once too, as nothing of it is kept to fade. A test of
  a transition, or of what is drawn while something fades out, names the
  part's transition in its theme, says how long it is and uses `advance`,
  and `half_way` and `between` to say what a pixel on its way looks like.

### Waiting

Some effects come late, and not because of the clock: a client's socket
closing, a file having been written, a process having exited. Each waits
for the last copy of a file descriptor to close, and another test that is
starting a program at that moment holds copies of every descriptor for an
instant.

- Use `session.eventually(|session| …)` for these. It steps, moves the
  clock 200 milliseconds and sleeps a millisecond, until the condition
  holds.
- Do not assert straight after the cause. It will pass here and fail on a
  slower machine.
- Write a script a test runs with `runnable`, not `std::fs::write`. A
  file cannot be run while any copy of a descriptor writing it is open,
  so one written by the tests' own process sometimes fails to start with
  "Text file busy".
- Where the clock must not move while waiting (how often something may be
  restarted goes by it), wait with real time only, as `wait` in `x11.rs`
  does.
- Give input once, before waiting, not on every turn of the wait. A
  surface that comes up under the pointer is told it is there without the
  pointer moving again. Every move, click or key is sent to the window it
  lands on, and a test's own client reads nothing while it waits: a few
  hundred turns fill its socket on a slow machine, and the compositor
  disconnects it, taking its windows with it.
- The one exception is a box that asks (ADR 111), whose buttons that give
  answer nothing until it has been seen half a second by its program's
  own clock, which a test cannot move, and which on a busy machine runs
  on well past anything the test could wait for. What gives is done again
  every so many turns of the wait until its effect is seen, and only
  while the box is on the screen, so that one too soon, or one after it
  gave, reaches the box and nothing else: `tabbed` and `until_taken` in
  `portal.rs`.
- A press that a test means to come too soon after what a turn changes
  (the question shown, or given the keyboard back) is given in that turn,
  with `step_then`, so that the program takes both in together: given
  after the turn, it reaches the program as late as the test is slow, and
  may rightly count.
- Before making a test more patient, ask whether the compositor could
  lose the same race in a real session. If it could, that is a bug in the
  compositor, and the test should force the race, not wait it out.

### Nothing waits for good

A test that waits for something that never comes must fail, soon, and say
where; it must not hold the run up, which says nothing until someone
notices it has not ended.

- Every wait has a bound: `eventually`, `wait`, `roundtrip` and the waits
  of each file give up after so many turns and fail. A new one does the
  same, never `loop` or `while` on a condition alone.
- A helper that fails a test is marked `#[track_caller]`, so that its
  failure names the line of the test that called it, not the helper's.
  `roundtrip` is called a dozen times in some tests; without it, which one
  went unanswered cannot be told.
- What is written to a pipe is read with `read_all` or `read_text`, which
  give up after thirty seconds. What writes to it is often the
  compositor, which only the test's own thread steps, so a plain
  `read_to_string` waiting on it would wait for good. A program a test
  runs on a thread of its own is waited for with `eventually` (or
  `eventually_within` for real-time startup waits, scaled by
  `OMORFOS_TEST_TIME_SCALE` for heavy stress runs) and `is_finished`
  before it is joined, as `x11.rs` and `ask.rs` do.
- Behind these, every run has a time it may take: each job of CI has a
  `timeout-minutes`, which `tools/timeouts.sh` holds every workflow to; the
  tests of CI are stopped after forty minutes, of the stress run after
  twenty, and of the gates' tiers after an hour and a half
  (`OMORFOS_TESTS_WITHIN`). A run stopped so fails and names the tests it
  was still waiting on, from what the test harness says of each still
  running after a minute.

### Pixels and text

- Windows are filled with one colour, so a pixel says which window, or
  which part of a frame, is there.
- One colour also hides blur: a window blurred and a window shown sharp
  look the same inside. A test of blur, a private window's above all,
  gives the window an edge (a subsurface of another colour over half of
  it) and measures how far apart the two sides of the edge are, near it,
  in every place the window is drawn: at rest, on its way, faint.
- Two parts of the built-in theme can share a colour, as `capture`'s
  blank and the desktop do: a pixel that is that colour then proves
  nothing. Give one a colour of its own in the test's theme.
- The software renderer the tests draw with blurs slowly, seconds a frame
  at the size of the screen, and nearly everything the built-in theme
  draws is glass. So the tests' screen is one that cannot blur, as a
  driver's may be: glass is then solid in its colour, which is the
  colour a test of anything else expects. A test about blur asks for it
  with `Session::blurring`, and gives the theme `backdrop-filter: none`
  for what it is not about; one test that a thing is blurred, counted
  with `compositor().blurs()`, is enough.
- The software renderer draws nothing of a window's picture made larger
  than the window is; pictures are never made larger, which is the rule
  anyway. Give a window drawn small in a test a size larger than its
  place.
- The software renderer cannot draw a picture stretched more than some
  sixty-five thousand times, and then draws nothing of the screen at
  all: the frame fails, `Unsupported`. No surface that large reaches it
  (ADR 91). One pixel of a colour (`fill_plain`) it draws however large
  it is said to be, so a test that something enormous is left out fills
  with that, and sees the colour missing, where a test that the screen
  is still drawn fills with pixels (`fill_scaled`).
- Text depends on the fonts installed. Assert where ink may and may not
  be, never on exact pixels. CI has DejaVu only; `AGENTS.md` says how to
  have the same.

### Programs written for X11

`x11.rs` starts a real `Xwayland` and talks to it with `x11rb`.

- Each test gives its X server a number of its own, from 1000 (`start`,
  `session`), far from the 33 from 0 that an X server told no number
  takes the first free of, which runs side by side used up (#321). A
  number is a test's by a lock on a file in `/tmp`, taken as the file
  is opened and let go of as the test's process ends however it ends,
  in `/tmp` so that runs told of other temporary directories see each
  other's. A number whose socket the kernel still lists is passed over;
  one whose X server left only its lock, Smithay takes over. A number
  is let go of only
  once its X server's socket is gone: a program another test starts is
  a copy of the test process, every descriptor and all, until it runs,
  a moment that is long in a process this large, so a socket can outlast
  its X server; and whether a number is free is read from
  `/proc/net/unix`, never found out by binding its socket, which such a
  copy would then hold in the way of the X server started there. A
  test whose session has no X server fails saying why (`connect`).
- The few tests of the first free number itself start their X server
  with none, holding a lock on a file in `/tmp` shared, or alone where
  one is started again (`shared`, `alone`), so that they keep from each
  other, here and in another run.
- The tests' X servers draw in software, and open no graphics card
  through Mesa (`XWAYLAND_NO_GLAMOR` and `LIBGL_ALWAYS_SOFTWARE`, given
  by `Session` through `Compositor::x11_environment`): WSL's driver,
  stuck under load, once held an X server and its test for good (#321).
  That hook is for what embeds the compositor alone; nothing the
  compositor reads reaches it.
- A call to the X server that waits for an answer is made inside
  `meanwhile`, which keeps the compositor running until it returns.
- An X server draws no window more than 32767 pixels a side, though a
  program may say one is up to 65535: a window said to be larger never
  has anything to show, and so never joins the desktop.
- An X server hands over a window's next picture only once it has been
  told that a frame was shown, and the harness says so only when a test
  asks it to (`Session::send_frames`). A test that waits for a window to
  be drawn again, as after it was made another size, asks first.
- Where the directory X servers keep their sockets in cannot be written
  to, as under WSL, every test here fails as it looks for the display.
  The tests' binary can be given a directory of its own:

  ```sh
  bin=$(cargo test -p omorfos --all-features --locked --test integration --no-run 2>&1 \
    | grep -o 'target/debug/deps/integration-[0-9a-f]*')
  (cd crates/omorfos && bwrap --dev-bind / / --tmpfs /tmp/.X11-unix -- "../../$bin" x11::)
  ```

### The graphics card

What depends on the memory of a graphics card is tested where there is
one, in the same files as everything else, through the `gbm` crate Smithay
re-exports: `gpu.rs` makes a buffer on the card and hands it over, and the
software renderer draws it. One draws with the card itself: the shader
that blurs glass is tried against the software blur through Smithay's
manager of several cards, as the hardware backend draws. A test that
needs a card is
`#[ignore]`d, with that as the reason, so that where it is not asked for,
as in CI, whose runners have none, it is reported as ignored and not as
passed. Asked for where the chosen node cannot be opened, it fails.
The tests use `/dev/dri/renderD128`, or its primary node on vgem.
Set `OMORFOS_TEST_CARD` to name a different node.
The coverage gate is measured in CI, so what only a card reaches is kept
out of decisions, as the hardware backend is.

Run them on a machine with a card, as the user logged in to it, whenever
a change touches buffers of the card, pictures of the screen, or sharing
it:

```sh
cargo test -p omorfos --all-features --locked --test integration -- --include-ignored --nocapture gpu:: sharing:: relayed::
```

`handover` and `push` run them where there is one, without the coverage
gate ([ADR 96](adr/0096-the-coverage-gate-is-the-last-commits.md)).
They are run with `--nocapture`: what a test says is otherwise held until
it ends, and a test that fails and whose card's driver then crashes, as
what it held of the card is let go, would die without saying why (#372).

Where there is no card, a virtual one does for all but the screens: the
kernel's vgem, drawn on in software by Mesa's llvmpipe (`kms_swrast`). It
makes the memory of a picture only on its primary node. Its render node
opens but refuses to make a dumb buffer (#371). The gates and the tests
find the matching primary node through sysfs. The user needs access to
that node, usually through the `video` group. WSL2's kernel has vgem
built in. Elsewhere `modprobe vgem` makes one.

On WSL2 the nine card tests passed with llvmpipe on Mesa 26.1.6 and
26.2.7. Left to choose on 26.2.7, Mesa loaded D3D12 and failed to make
a linear buffer even on the primary node (#370). The gates set
`GALLIUM_DRIVER` to `llvmpipe` on vgem unless already set. To run the
same tests by hand on vgem, use

```sh
GALLIUM_DRIVER=llvmpipe \
  cargo test -p omorfos --all-features --locked --test integration -- --ignored --nocapture gpu:: sharing:: relayed::
```

A card's driver may set each row of a picture further from the last than
the picture is wide, as vgem does for one 200 pixels across: what reads
the pictures in the tests reads each row as far apart as it is told.
vgem has no screens, so nothing of the hardware backend is tried on it,
and it waits for nothing, so neither is what waits on a card.

The `handover` and `push` tiers run the coverage gate as CI does, without
the card's tests, and then ask for the card's tests separately where this
user may use a card, saying so where they may not ([ADR 96](adr/0096-the-coverage-gate-is-the-last-commits.md)):

```sh
cargo coverage --locked
```

### Real programs

`real.rs` starts real programs through the relay, as a user would, and
starts the compositor anew under each three times, checking each time that
the relay kept it, that it is still running, and that it draws again: as
the next compositor makes its window as large as the screen, a corner the
window did not reach shows the program's own pixels, which only a program
that drew again at the new size can put there. The scripted client cannot
show what these do, as each program speaks the protocol in its own way.
They run foot, Firefox ESR, a GTK program (`zenity`) and a Qt program in a
Flatpak (Telegram), each on a D-Bus of its own and drawing in memory, and
pass over one that is not installed, saying so. Each compositor has an X
server, the first given a number of the test's own and each after told
it by its holder, as one started anew in a session is, and each program
is given it as `DISPLAY`, as in a session; each change waits for the new
X server to be running, so that a check that passes had one for its
programs to lose. So one on Wayland that
connects to it all the same loses it as the compositor goes, as Firefox
ESR did in a session (#124). Firefox on a blank page need not connect.
The ordinary tests also open a real X connection beside a Wayland
window. A requested restart and a pending update must leave it answering;
after a simulated crash the Wayland window draws again but only a new
X connection answers, even with the same `DISPLAY` (#139, #263).
The tests of installed programs are `#[ignore]`d, as
they need the programs and depend on how each behaves; run them by hand
after a change to the relay or to how the compositor is started anew:

```sh
cargo build --workspace --all-features --locked
cargo test -p omorfos --all-features --locked --test integration -- --ignored real::
```

Where `/tmp/.X11-unix` cannot be written to, as under WSL, run the last
as `tools/gates.sh area --ignored real::`, which gives the X servers a
directory of their own.

One more runs the components, as built beside the tests: the panel, the
wallpaper, the notifier and the clipboard's keeper, which the compositor
starts with their roles and the relay keeps. Each change of compositor
has to leave each running as the same process, and the panel has to say
the session is kept awake, and then that it is not, as it is told by the
next compositor over IPC, which it connects to again. Building the
workspace first matters: testing `omorfos` alone does not build the
components, and the test would run whatever was built last. Each starts
on a D-Bus of its own, with its configuration, cache and data in a
directory of the test's, so that the notifier does not take the name of
the user's own and the wallpaper does not write to their cache; and with
a theme that changes colours at once, so that the panel draws each state
once, not on its way from one to the next.

CI runs foot and the GTK program on every push, from Ubuntu's own
archive, and all four every night, Firefox ESR from Mozilla's repository,
its key checked against the fingerprint Mozilla publishes, and Telegram
from Flathub. There `OMORFOS_REAL` is `required`, and a program that is
not installed fails its test rather than being passed over.

Each program writes what it says to a file of the test's, which a failure
shows. Telegram is given a place of its own inside its own data, which is
all of the user's its sandbox lets it have, so that the user's account is
not touched, and the test removes it after. Every process started with the
test's socket is stopped at the end, whatever started it.

### A change of compositor on real hardware

What a change of compositor looks like on the screens, and how the seat
is kept through it, only real hardware shows (ADR 62, ADR 63). Go through
this after a change to the hardware backend, the holder, the relay, or how
the compositor steps down and comes up, and on a machine that is new to
it. Each step says what to do and what is to be seen; the session's log
says the rest.

To begin, install the build, log out and in again, as the holder and the
relay start with the login, and watch the log in a terminal:

```sh
make nightly && sudo make install PROFILE=nightly
tail -f ~/.local/state/omorfos/session.log
```

The compositor is started anew with `omorfosctl action
restart_compositor`, or a key bound to `restart_compositor`. After each
change the log says how long the session stood still, and where the time
went:

```text
omorfos-hold: the session stood still for 700 ms between one compositor and the next: …
```

It says nothing else. A line `omorfos-relay: … was let go, …` says a
program was not kept, and why; `omorfos: … was disconnected for asking …`
says the compositor refused it something; a program gone with neither said
closed by itself, which `coredumpctl list` may say more of, once its core
size is not limited (`prlimit --pid PID --core=unlimited`).

1. **One screen**, with a few programs open, among them a terminal with
   the keyboard. The screen goes on showing the desktop through the
   change, with no black and no text of the console, then the session
   gives way to it as the picture before fades, in a quarter of a second.
   Every program is back, its windows where they were, the same desktop
   shown, and the same window with the keyboard. Nothing typed goes on by
   itself: a key held as the compositor went is let go of.
2. **A window fullscreen on another workspace.** Make a window fullscreen
   (Super+F), go back to the desktop it came from (Super+Left), give
   another window there the keyboard, and change the compositor. The
   desktop is shown again, with that window with the keyboard; the
   fullscreen window is on its own workspace beside it. Doing the same
   from the fullscreen window's workspace comes back to that workspace.
3. **Two screens.** Each goes on showing what it showed, and comes back
   showing the workspace it did, its windows on it.
4. **A screen on a cable** (HDMI or DisplayPort). The screen does not lose
   its picture: it shows no "no signal", nor that its mode changed. A
   screen whose mode is changed in `config.yaml` meanwhile is set anew,
   and only that one.
5. **Another virtual terminal.** Leave for a text console (Ctrl+Alt+F3)
   and come back, before and after a change. The session takes the
   keyboard, the mouse and the screens back each time; the console is
   shown only while it is the console's turn.
6. **Locked.** Start a change for a little later, then lock, and wait:

   ```sh
   (sleep 10 && omorfosctl action restart_compositor) & omorfosctl action lock
   ```

   The session comes back locked, the lock screen as it was, and unlocks.
   Nothing of the session is seen meanwhile.
7. **A video playing**, in Firefox or mpv. It plays on after the change,
   its sound without a break; its picture stands still only for the
   moment the session does.
8. **A window of a program written for X11** open, such as `xterm`. It
   closes with the change, as the X server is started anew with the
   compositor (ADR 60); the rest is kept. Installing a new version with
   one open, the compositor waits to change until it is closed, and says
   so.
9. **Installing anew**, `sudo make install PROFILE=nightly`, with the
   session in use. The compositor steps down for its new version at a
   quiet moment, by itself, and says so after. Where the holder itself
   changed, it takes up its new version between the two compositors, and
   the console shows for that moment, once (ADR 63).

## A test that passes at once

A test written beside the code it tests, that passes the first time it
runs, has not yet shown that it tests anything. Put the fault in for one
run, the line it is about taken out or made wrong, and see it fail; then
put the line back. Say in the handover which faults were tried.
`tools/mutate.sh` does it, and puts the file back whatever happens, also
on an interrupt: `tools/mutate.sh FILE 'OLD' 'NEW' -- COMMAND` says
`CAUGHT` if the command fails with the fault in, and `MISSED` if it does
not, when the test does not test what it is named for. Never while a tier
runs, as it changes the tree.

Where the fault is one that takes memory, as an allocation as large as a
program says something is, run it with memory held down, or it may take
the machine's before it fails:

```sh
(ulimit -v 8000000; cargo test -p omorfos --all-features --test integration enormous)
```

A test of what happens when a process has no descriptor left runs as a
process of its own, as the limit is the process's and every other test
runs in this one: `common::starved` runs the test so, with a lowered
limit, and `common::take_descriptors` takes what is left; and
`common::turns_within` counts the turns it takes in a while, a few for a
session that waits and thousands for one that spins.

## Stress

After adding a test that starts a process, watches a file or starts an X
server, run it many times, and the whole binary some dozens:

```sh
tools/gates.sh stress 100 x11::            # the integration binary's x11:: tests
tools/gates.sh stress 25                   # the whole integration binary
tools/gates.sh stress 300 -p omorfos-lock  # each test binary of a crate
```

Each binary is run from its crate's directory, as cargo runs it, and as
every tier runs tests: with a directory of its own for X servers'
sockets where the machine's cannot be written to, as under WSL, without
which every `x11::` test fails. Of each run that fails, it names the tests
that failed, or says how the run ended where it names none, and keeps its
whole output as `target/gates/stress/<binary>/run-<n>.log`; it says how
many runs passed, and fails if one did not (#374). A run not over in
twenty minutes, as in the nightly stress run, or in `STRESS_WITHIN`
seconds, is stopped and fails alone, naming the tests it was still
waiting on; the runs after it go on, until a second is not over in time:
the runs of that binary still to come are then not made, and count as
failed, as a test that waits for good every time would otherwise hold
the gates for hours. Every binary after one whose runs failed is still
run, so that one flake does not hide another. There is no limit on the
tier as a whole. It waits for a run of the coverage gate, as the two
at once would share the machine and a test that waits on a clock could
time out for that alone.

## Fuzzing

What reads untrusted input is fuzzed, each by a target of its own:

- `messages`: the relay's reader, which reads what programs send before
  the compositor does (ADR 61), message by message;
- `link`: the relay's link for a program, which reads it from the
  socket: what the program and the compositor send, in pieces of any
  size with descriptors beside them, read and written as the relay does,
  the compositor going now and then and the next joined;
- `desktop`: what can be done to windows, workspaces and screens, done
  to the desktop of `omorfos-core` in any order, the desktop checked to
  be whole after each: each window in one frame, on a workspace and a
  screen there are, and at most one with the keyboard;
- `configuration`: the configuration's files, a byte choosing which, read
  as the compositor reads them, and read again over what that made, as a
  reload is;
- `ipc`: what crosses omorfos's own sockets: a request on the compositor's
  socket, with the action it may carry, which any program may send; a
  reply, as `omorfosctl` reads it; and what the holder, the relay and the
  compositor say to each other, each of which reads as it did once written
  again.

The fuzzer is a crate of its own in `fuzz/`, outside the workspace, as
`cargo-fuzz` needs a nightly toolchain and the project is built with a
stable one. CI runs each target for two minutes on each change to what it
reads with, and for an hour each night (`.github/workflows/fuzz.yml`).
Each run restores that target's corpus from the cache; runs on `main` and
nightly schedules minimise the corpus (`cargo fuzz cmin`) and save it
back so the next run picks up where the last stopped, while pull requests
only read from the cache. To
run one by hand, with the nightly CI pins and `cargo-fuzz` installed:

```sh
cd fuzz
cargo +nightly-2026-10-01 fuzz run --target x86_64-unknown-linux-gnu ipc -- -max_total_time=60
```

What makes one fail is kept in `fuzz/artifacts/<target>/`. Turn each into
a test of what failed before mending it. `configuration` is slow, some
thirty runs a second: a load works out every part of the theme in every
state, under 1 ms built as the compositor is, and many times that under
the fuzzer's sanitizer.

## Flaky tests

A test that fails only sometimes, or a gate that falls short only
sometimes, is a bug: in the test, or in what it tests if a session could
lose the same race. It is never run again until it passes, by hand or by a
tool that retries.

- **Covered every time, not most times.** A path a test is meant to reach
  is reached because the test waits for something only that path does
  before it goes on, not because threads happened to run in that order.
  Coverage that falls short only sometimes is a test reaching something by
  luck. Where nothing can be waited for, shape the code so that the path
  does not depend on the order.
- **Covered by one build, not only by all together.** A crate is built
  once for its own unit tests and once again for its tests in `tests/`
  and for the crates that depend on it, and the coverage gate counts a
  function as covered as far as its best-covered build covers it, not as
  far as the builds do together. So a path reached only by an
  integration test, in a function whose other paths are reached only by
  unit tests, is a shortfall the report of lines does not show: every
  line has run, yet the file is short of 100%. Reach it from the unit
  tests too. `cargo llvm-cov report --json` lists each build's copy of a
  function (`.data[0].functions[]`, by its name's crate hash) with the
  regions that copy never ran.
- **Ready is when it answers.** A program a test starts, as PipeWire, is
  ready once it takes a connection, not once its socket is there: the
  file is made a moment before it is listened on, and a connection in
  that moment is refused. Wait by connecting.
- **Stressed before it is handed over.** A change to anything that runs on
  a thread of its own, starts a process, uses a socket or watches a file
  is stressed as above, and the report says how many runs passed.
- **Every night**, `.github/workflows/stress.yml` runs the whole suite 30
  times and the coverage gate 3 times, on both architectures, and the
  tests of what touches memory of C's, PipeWire's and that of the crates
  allowed `unsafe`, 10 times built with AddressSanitizer. A failure
  opens an issue labelled `flaky` for that architecture, or adds to the one
  that is open, and the logs of each run that failed are kept with it for
  30 days. The issue says which tests failed and what each said, so that
  it can be read without the logs; a run that does not end in twenty
  minutes is stopped and counted as failed, with the tests it was waiting
  on; and a job cut short, as one out of time is, is said there too. One
  seen on a push gets an issue of its own, with the run.
- **Fixed, then closed.** The commit that fixes a flake says `Fixes #N` in
  its body, which closes the issue once it is on `main`.
- **Memory spoilt shows late.** A run ended by the C library, as
  `corrupted size vs. prev_size`, or by a signal, is memory written where
  it should not be, in a library of C or in `omorfos-pipewire`; it is
  noticed at a later allocation, in whatever test is running then. Build
  the tests with AddressSanitizer, which stops at the write itself and
  says where the memory was freed:

  ```sh
  RUSTFLAGS="-Zsanitizer=address" CARGO_TARGET_DIR=target/asan \
    cargo +nightly-2026-10-01 test -p omorfos --all-features --test integration \
    --target x86_64-unknown-linux-gnu --no-run
  ASAN_OPTIONS=detect_leaks=0 ASAN_SYMBOLIZER_PATH=/usr/lib/llvm-19/bin/llvm-symbolizer \
    target/asan/x86_64-unknown-linux-gnu/debug/build/omorfos/*/out/integration-* sharing::
  ```

  Leaks are left out: PipeWire keeps what it sets up for good. A test
  that starts one of our programs with the environment cleared fails
  under it for the leaks alone.

## Writing code the gate accepts

`cargo coverage` fails under 100% of lines, functions and regions. A
region is any piece of code that can run or not run by itself, so these
count as uncovered if no test goes that way:

| Uncovered | Do instead |
|---|---|
| A `?` whose error no test produces | Make a test produce the error, a real one. |
| The `else` of a `let … else` that is never taken | The same; or, if it cannot happen, see below. |
| The implicit else of an `if let` that always matches | The same. |
| A closure that is never called | Call it from a test, or do without it. |
| A match arm that cannot be reached | Remove it, by making the case not exist. |

**Where it cannot happen, model the data so that it does not exist.** Do
not hide the branch, and do not write a test that fakes it.

- Two options that are always both there or both absent are one option of
  a pair: `a.zip(b)`.
- A value that is always present after a certain point is not an `Option`
  after it: pass it in.
- Combinators (`map`, `and_then`, `filter`, `then_some`, `is_some_and`,
  `unwrap_or_default`) have no branch of their own to cover, where
  `if let` and `match` do. `(!hidden).then_some(&window)` and not
  `Some(&window).filter(|_| !hidden)`, which clippy refuses.
- A wildcard arm is covered by any case that reaches it. An arm for one
  case that never comes is not.

To see what is not covered:

```sh
cargo coverage --locked 2>&1 | awk '$1 ~ /\.rs$/ && ($4 != "100.00%" || $7 != "100.00%" || $10 != "100.00%")'
cargo llvm-cov --workspace --all-features --show-missing-lines \
  --ignore-filename-regex='crates/omorfos/src/backend/(winit|hardware)\.rs'
```

Only the two backends that need a real screen are left out, and they are
kept free of decisions: what they need decided is decided in code that is
covered.

## Lints that shape the code

Clippy's pedantic lints are errors. The ones met most often, and what is
done about them, which is never to allow them:

| Lint | What is done |
|---|---|
| `too_many_lines` (100) | Take a part out into a function that has a name worth reading. |
| `too_many_arguments` (7) | Group what belongs together into a struct or a pair. |
| `struct_excessive_bools` (3) | Group the booleans that are one idea into a struct of their own. |
| `unwrap_used`, `expect_used`, `panic` | Return the error. In test support files: `#![expect(clippy::unwrap_used, reason = "test support code fails the test on any error")]`. |
| `similar_names` | Other names. |
| `disallowed_methods` | What a program shows is drawn, and a window asked how large it is, through `surfaces` in the compositor, which holds both to what a frame may be (ADR 91). `clippy.toml` lists what it stands in front of. |
| `missing_docs` | Document it. |

## After changing configuration types

```sh
OMORFOS_BLESS=1 cargo test -p omorfos-config --all-features --test schemas
```

and update the example in `docs/guide/config.yaml.md`, which a test compares
with the defaults.
