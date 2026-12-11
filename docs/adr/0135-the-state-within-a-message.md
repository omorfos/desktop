# 135. The state within a message

- Status: accepted
- Date: 2026-12-11
- Builds on: [127. The locker covered as the machine sleeps](0127-the-locker-covered-as-the-machine-sleeps.md),
  whose watcher now follows the lock alone (#387)
- Takes up: the maintainer's decisions of 11 December 2026 on
  [#388](https://github.com/omorfos/desktop/issues/388)

## Context

Every message of the protocol is one line of at most 64 KiB
(`MAX_MESSAGE`), and `omorfos-ipc` reads no more: a longer one is an
error. The state had no bound. A window's title is kept to 1024
characters, which JSON can make some 6 KiB; a program may have 256
windows, and there may be any number of programs; a workspace made for
windows is called what they are, and there may be one for each window.
Some 64 windows of long titles were enough to make the state unreadable
by the panel, the notifications, `omorfosctl` and the screenshot tool.
The notifications then stopped showing problems, and before #387 the
watcher that locks the session before sleep ended.

Two of the state's lists were filled by what any program may say, too.
`"radios"` was kept whole, so one request could fill the state alone. A
program that asked the compositor, through `"perform"`, to start what
could not be started added a problem each time, its path in it, and
nothing ever took the repeats away.

## Decision

The compositor keeps the state it sends within a message, measured on
the line as it is sent. Under the limit nothing changes. Over it, the
state is cut in steps, each only as far as it must go:

1. Titles, `app_id`s and workspaces' names, which programs choose, are
   cut to 128 characters, as much as any panel or list shows of one.
2. Windows are left out, those least likely looked for first: the
   focused one is kept longest, then those on a workspace shown on its
   screen, on one made for them and shown, or on every workspace, then
   the rest in the state's order. A workspace made only for windows left
   out goes with them, and the rest name only the windows kept.
   `left_out` says how many windows were left out.
3. Should what is left be too long still, with room kept for the
   window kept longest, the focused one or else the first of the rest, whole lists are left out, the least needed first:
   events, advice, `capturing`, `radios`, problems, screens, and last
   the workspaces.

What the state says of the lock is never cut. Nor is anything the
compositor says, a problem, advice or an event: cut only when windows
made the state long, its text would change as windows come and go, and
the notifications, which know what was said and dismissed by its text,
would show it again.

What is kept is counted from each part's own length, not by writing the
state over and over, so cutting a state made huge costs one pass. It is
done for `"state"` and for every follower alike.

Where the compositor takes in what a program says, it is bounded there:

- `"radios"` saying more than 16 kinds (`MOST_RADIOS`), or naming one in
  more than 32 bytes (`LONGEST_RADIO_KIND`), is refused with an error;
  the kernel names fewer than ten.
- Each problem is cut to 512 bytes as JSON writes it, as a character
  JSON escapes is six, and is said once. What the configuration and the
  screens say is wrong stays until it is put right. Of what goes wrong
  while running, which a program may bring about as often as it likes,
  only the newest 32 are kept, and one said again becomes the newest:
  32 problems are at most 16 KiB. That includes what is said once and
  holds on, as that the locker keeps stopping: 32 programs that cannot
  be started push it out. Each is kept so as it is said, so a
  state asked for in the same turn says it so too.

## Consequences

No program can make the state unreadable, and the panel, the
notifications and scripts read it whatever is open. Nothing that reads
it changes: a client too old to know `left_out` reads the windows sent.

A panel shows only the windows sent. Where windows were left out, it
does not show them, and nothing yet says so to the user: the panel could
show `left_out` later. A program with many windows on a workspace not
shown can no longer push out those on the one shown.

A problem said again after it was dismissed is not shown again by the
notifications, as it was not before. The compositor's own notice, shown
where nothing shows the problems, compares the whole list: it no longer
comes back for a repeat of the newest, but does still for a repeat of an
older one, which becomes the newest.

The state as it was before it was cut is kept beside the state sent, so
that a turn in which nothing changed is still known to be one.

## Alternatives

- **Titles cut shorter and a longer limit.** Neither is a bound: a
  program with windows enough passes any limit, and the 64 KiB a third
  party's client reads is said in `docs/IPC.md`.
- **Programs' windows counted against a bound of all of them.** Each
  program already has one (256); the number of programs is what has
  none, and a bound on that is a bound on what the user may run.
- **The state sent in parts.** Every client would have to put it
  together again, where each now reads a whole state at once.
- **The newest 32 problems, whatever said them.** As first decided; a
  program asking to start 32 that are not there would push out every
  mistake in the configuration until it was read again.
