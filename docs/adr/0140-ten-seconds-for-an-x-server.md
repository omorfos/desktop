# 140. Ten seconds for an X server

- Status: accepted for an X server that is never ready and for
  `set_resources`; proposed for the window manager's waits in the turn
- Date: 2026-12-14
- Issue: [#349](https://github.com/omorfos/desktop/issues/349)

## Context

The compositor waits on its X server, Xwayland, in three places, and
none of them has a bound (#349, found with #321):

1. **Until it says it is ready.** Xwayland writes its number to a pipe
   once programs may use it. `manage_x11` (`crates/omorfos/src/x11.rs`)
   looks each turn, and blocks on nothing, but waited for that for good:
   an Xwayland stuck as it started, as one WSL's driver held under load
   was (#321), was never replaced, and every program written for X11 the
   session started hung on it.
2. **For what it answers, once ready.** Smithay's `X11Wm::start_wm` and
   its window manager ask the X server things and wait for each answer
   (`.reply()`) on the compositor's thread, in the turn. An X server that
   says it is ready and then answers nothing freezes the whole desktop.
3. **For `set_resources`**, which connects to the X server and waits for
   its answers on a thread of its own. It freezes nothing, but a thread
   is left for good on an X server that answers nothing, one more each
   time what it says changes.

The issue was opened on 5 December 2026 saying it was decided: the
compositor cuts or ends an X server that has not answered within 10
seconds and starts it again, recorded in an ADR.

## Decision

**An X server is given ten seconds to answer, from when the compositor
first waits on it, and one that has not is ended and started again in
its place, as one that stops is.** Starting it again goes by what is
there for one that stops: the same number, so that programs told where
it is find it; the user told, as of something that happened; and given
up on, said as a problem, where it happens a fourth time in a minute
(`Restarts`).

**Built: an X server that is never ready** (case 1).

- Its time begins in the first turn that sees it, by the compositor's
  clock, so that tests can let it pass. One started outside a turn, as
  the session's first is, wakes the loop at once so that a turn sees it.
- The loop wakes when its time is up (`X11::deadline`). A turn hears
  what the X server said before it judges it: one that became ready in
  that turn is ready, and is not ended.
- It is ended by its connection to the compositor being cut, once, as
  it is let go of in the turn its time is up, and the session lets go of
  the cut in the next before anything else can cut it again
  (`docs/UPSTREAM.md`, "Xwayland's connection cut twice ends the
  compositor"). Never ready, it had no window manager to hear the last
  of it, so it is not kept until one has, as one that stopped is. An
  Xwayland that reads that connection ends as it closes; one stuck where
  it reads nothing does not (Consequences).
- The user is told that the X server did not get ready within ten
  seconds and has been started again (`x11-not-ready`).

**Built: `set_resources`** (case 3). Its thread gives up on what it
still waits for ten seconds after it began to connect (`Bounded`, in
`x11.rs`), and ends, rather than being kept for good on an X server that
answers nothing.

- x11rb heeds no time limit set on a socket: it makes its own stream
  wait for nothing, and waits on it with `poll` and no timeout. So
  omorfos connects the socket itself and hands x11rb a stream of its own,
  which reads and writes through x11rb's but waits with `poll` for the
  time that is left, through `rustix`, which Smithay offers already.
  Waiting past it is then failing, and x11rb's call fails with it. A
  wait a signal breaks into is waited again, for the time left, as
  x11rb's own stream does.
- The ten seconds are for every wait together, not for each: an X
  server, or what holds its socket, that answers a byte at a time would
  otherwise keep the thread as long as it went on. What is there to read
  is read without a wait, as x11rb reads until there is nothing, so
  something that keeps the socket always full to read is not bounded by
  them; only what holds the socket in place of the X server could, and
  it is left with what such a holder can do already.
- Connecting is bounded too. Smithay's sockets keep a queue of one, so an
  X server that has stopped taking what connects to it would keep a
  thread waiting to connect, once the queue is full. A connection waits
  for room in the queue no longer than the time it is given to send
  (`SO_SNDTIMEO`).
- What it connects to is as x11rb's own: the abstract socket, then the
  one in `/tmp/.X11-unix`, never TCP; but not the second where the
  first's queue stayed full, as waiting for room in the same X server's
  other queue would wait as long again. It
  sends no authorisation, as the session's X server is started with no
  `-auth` (Smithay's `XWayland::spawn`), and asks for none of what
  connects through its sockets.
- Tried through stand-in X servers: one that takes the connection and
  never answers, one whose queue is full, and one that answers a byte at
  a time. Each test fails with its bound taken out. That the second
  socket is not tried after the first's queue stayed full is shown by no
  test, as the tests have no socket in `/tmp/.X11-unix` of their own.

**To come: the window manager's waits**, by the plan the issue's item
on the roadmap asks for, with its own test.

- **Case 2** cannot be bounded inside the turn: the turn is what is
  blocked. The plan is a watchdog on a thread of its own, which marks
  when the turn began to wait on the X server and, past ten seconds,
  shuts down a copy of the window manager's connection, so that the
  blocked read returns an error and the turn goes on to the way a cut X
  server is dealt with already. What has still to be settled before it
  is built: which of Smithay's waits happen inside its own source of
  events, where omorfos cannot mark them; whether Smithay, failing a
  read there, ends the compositor (`unwrap`); and how a test stops an X
  server's answers without stopping the whole run.

## Alternatives

- **Ending the process as well.** A signal would end an Xwayland that
  loops, or waits on something other than its connection, without
  reading it; one in an uninterruptible wait in the kernel, as in a
  driver's call, takes none until it leaves it. Smithay keeps Xwayland's
  process to itself (`XWaylandClientData`), and the credentials of the
  connection, a pair of sockets the compositor made, are the
  compositor's own, not Xwayland's: the process could be found only by
  its name and its parent in `/proc`. Not done in this step: cutting
  the connection is what the issue decided, and what to do with the
  number of one that does not end is left for later (Consequences).
- **Starting the clock as the X server is started.** The session's first
  is started before any turn, with no time of the compositor's to go by,
  and the real clock would have tests wait ten real seconds.
- **No bound, as before.** A stuck Xwayland is the session without
  programs written for X11 until the user logs in again, and nothing
  says why.

## Consequences

- A machine on which Xwayland takes more than ten seconds to start, as
  one very busy at login might, has it started again, and given up on
  after four tries in a minute, where it waited before. How long it
  takes on the laptop under load is to be measured
  ("To be tried by hand", `docs/ROADMAP.md`).
- An Xwayland stuck where it reads nothing keeps its number, and with
  it the socket programs reach it by. The next X server is tried on that
  number for five seconds, as one that stopped is, and the user is then
  told it could not be started, after being told it had been started
  again. Should the stuck one end later, its number is free for any
  program to take, as a program that pretends to be the session's X
  server to those told to find it there. Holding the number until
  another X server has it is left for later.
- The ten seconds are counted on the compositor's clock, so a turn that
  itself takes ten seconds, as a stalled graphics card can make one,
  counts against an X server waiting on the compositor's answers. Giving
  back the time of so long a turn is left for later.
- An X server that is alive but slower than ten seconds to take the
  resources, as one under load may be, is not given them until what they
  say changes again, as the compositor counts them told when the thread
  starts and is not told that it gave up; before, it was given them late.
  Programs started meanwhile that read them once draw small. Asking again
  is left for later.
- Tests that let the compositor's clock run past ten seconds while an X
  server is starting see it ended. `kill_and_recover`, in the tests of
  `x11.rs`, now waits until the new one is ready.
