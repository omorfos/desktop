# 127. The locker covered as the machine sleeps

- Status: accepted
- Date: 2026-12-01
- Takes up: [ADR 14](0014-idle-and-session-lock.md), for what a locked
  screen shows, and [ADR 53](0053-power-from-the-lock-screen.md), for
  sleep from a locked session

## Context

Tried by hand on 1 December 2026 (#289): the session locked, the machine
put to sleep and woken, the lock screen's clock showed the time it went
to sleep at for under a second, and then the right time.

What the screen shows on waking is, as far as can be told, what it
showed as the machine went to sleep: the card's last picture is put back
on the screen as it wakes, before anything is drawn anew. The lock screen draws the time
again as soon as it is woken (its alarm is told the clock moved), but
that is after the screen is back. Nothing drawn after waking can be on
the screen first; only what is shown before sleep can be put right.

`omorfos-session` holds logind's delay on sleep (ADR 14). Before this,
with the session locked already, it let the machine sleep at once, and
with it locked only as sleep came, as soon as it was. Either way the
last picture on the screen was the locker's, the time in it.

## Decision

**As the machine is about to sleep with the session locked,
`omorfos-session` asks the compositor to cover what the locker shows,
and lets the machine sleep only once a frame of black has been shown on
every screen. The compositor shows the locker again once the machine has
woken and the locker has drawn anew.**

- **Asked over the IPC socket**, by `{"sleeping": {"sleeping": true}}`
  as the machine is about to sleep and `false` once it has woken, as
  logind's `PrepareForSleep` says. Locked as the machine is about to
  sleep, the compositor draws black where the locker's surfaces were,
  and says `"veiled": true` in its state once that frame has been shown
  on every screen, as it says `locked` once a frame with nothing of the
  session has been (ADR 14). The locker's surfaces are still the
  locker's: they have the keyboard and the pointer, and are told of each
  frame, so that it can draw while it is covered.
- **Let go once covered**, or once logind would wait no longer, as for
  locking; the machine slept locked, and nothing is said of it. Locked
  only as sleep came, the session is locked and then covered within the
  same wait.
- **Shown again once the locker draws after waking.** What the locker
  draws while it is covered and before the machine sleeps, as its
  cursor blinks, has the time it goes to sleep at, and stays covered. So
  the compositor tells what was drawn after waking by how long the
  machine has slept, which is how far the clock that counts sleep
  (`CLOCK_BOOTTIME`) has run ahead of the one that does not
  (`CLOCK_MONOTONIC`): the locker is shown at the first thing it draws
  once that has grown by a second or more since it was covered. That
  holds whichever comes first on waking, the locker drawing, woken by
  its own alarm, or `omorfos-session` saying the machine woke; and once
  it has said so, at the first thing the locker draws, as when logind
  put off a sleep it had said was coming. A locker that draws nothing
  after waking stays covered until it does: `omorfos-lock` draws as it
  wakes, and other lockers as a key is pressed. Put to sleep again
  before then, it is let sleep at once if the black was shown; if
  logind put sleep off before it was, it is covered anew.
- **For any locker**, not only omorfos's own, and without the locker
  knowing anything of sleep.

## Alternatives

- **The lock screen hearing logind itself**, holding its own delay and
  drawing its clock blank before sleep. It would keep the change in
  `omorfos-lock`, but put a connection to the system's bus in the one
  program that holds the user's password, and mend only omorfos's own
  locker.
- **`omorfos-session` telling the lock screen**, over a channel of their
  own, beside the one it asks for power on (ADR 53). No bus in the
  locker, but a second way between the two, again for omorfos's own
  locker only.
- **Any input showing the locker again.** A key pressed to wake the
  machine is let go just after it wakes, and would show the old time as
  surely as before.
- **The compositor finding out by itself that the machine slept**, from
  the boot clock alone, with nothing said by `omorfos-session`. It
  cannot know before sleep, which is when the black has to be shown; it
  is how the compositor knows what was drawn after.
- **Showing the locker at whatever it draws once covered, or once the
  session says the machine woke.** What it draws in the moment before
  sleep, as its cursor blinks for ten seconds after it starts and after
  each key, would be shown at once on waking, the old time in it.

## Consequences

- The screen is black for a moment on waking, before the locker is
  shown, rather than showing a wrong time.
- Sleep from a locked session waits for one frame to be shown: a
  sixtieth of a second or so, where before it waited for nothing.
- Any program that can reach the compositor's socket can have a locked
  screen covered until the locker draws again. It can show nothing by
  it, and could lock the session as easily.
- With the screens off, as they often are by the time an idle machine
  sleeps, the locker is said to be covered at once: nothing is drawn on
  them, and the first frame as they come on again is drawn covered.
- A compositor older than this answers the request with an error, and
  `omorfos-session` lets the machine sleep at once, as before.
