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

## Addendum, 8 December 2026: an unlock as the machine sleeps (#355)

Told that the machine is about to sleep, and until told it has woken,
the compositor does not let the locker unlock the session. Once
`omorfos-session` has let the sleep go, logind no longer waits, and the
machine could sleep before anything locked it again, and wake showing
the session. So an unlock then leaves the session locked, held by
nobody, as a locker that died leaves it, with nothing of it shown or
reached, and the locker the configuration names is started to take the
lock. What the locker that takes it draws is covered as the one before
was, and shown once it draws after waking. With no locker named, nothing
could unlock the session again, and it is unlocked as before.

Only the word that the machine woke ends this, and not the machine
having slept by the clock that counts sleep, as the veil is ended: an
unlock made as the lid closed may be handled only once it is open again,
and a machine that sleeps in two steps, to memory and then to disk, runs
between them. So the word is not to be lost. `omorfos-session` says it
each time it starts, unless logind says the machine is about to sleep
(`PreparingForSleep`), for one before it that ended while the machine
slept, and before it holds sleep back, which may fail; and one that
cannot say it on waking ends, to be started again and say it then. Once
the compositor has given up starting it again, or could not start it, as
when an update has moved it, nothing is left to say it, and the machine
is taken to be awake.

logind documents `PreparingForSleep` as true from its first
`PrepareForSleep` to its second, which is what this counts on. A review
recalled logind's code clearing it once nothing holds the sleep back,
before the machine has slept; if so, one started again after the one
before ended while holding the sleep, in the seconds before the machine
sleeps, says the machine woke, and an unlock made then is let through.
It is on the roadmap, to be checked against logind's code.

An unlock between the machine waking and the word that it woke, as by a
finger as the lid opens, is refused like one before the sleep, and the
locker asks again.

Asked to lock a session a live locker holds, the compositor starts no
other: `omorfos-session` asks whenever it sees a lock go before a sleep,
and a locker that took over from one that died is said to be unlocked
until it has been told it holds the lock.

The user who unlocked just as the machine went to sleep unlocks again
on waking. It is the cost of a machine that never wakes unlocked. Any
program that can reach the compositor's socket can, by saying the
machine is about to sleep when it is not, have each unlock lead to the
locker again until it is said to have woken; it could lock the session
as easily.

## Addendum, 9 December 2026: shown again only once the locker has answered (#353)

Lifting the cover on the first commit handled after waking was not
enough: a commit written to the Wayland socket just before the machine
went to sleep, with the time then or a password shown, could be read and
handled only after waking, and lift the cover onto a frame from before
the sleep.

So on waking, when `omorfos-session` says so or on the first commit once
the clock that counts sleep has moved by a second, the compositor sends
each lock surface a configure, with a serial of its own though the size
has not changed, and shows each again only once the locker has
acknowledged that configure and then committed that lock surface. A
commit handled before the acknowledgement, an acknowledgement alone, a
commit of a surface under the lock surface, and an acknowledgement from
before a second sleep do not lift it. The commit may keep the buffer the
lock surface had: what is asked is that the locker has heard of the
wake and answered it, not that it drew anew, and `omorfos-lock` draws
anew on every configure once locked, whatever its size.

A locker that acknowledges nothing is sent 64 configures at most. None
sent is forgotten, as the protocol lets a locker acknowledge any of them;
what is asked for beyond is sent, as last asked, once it acknowledges
one, and a wake meanwhile keeps its lock surface covered until that
configure has been sent and answered.

A locker that takes the lock after the machine has woken, while what
the one before drew is still covered, answers its first configure.

`omorfos-session` tells the compositor of every sleep with the session
locked, whatever it last heard of the cover, and lets the sleep go only
on what the compositor answers when asked after being told. What the
compositor says of itself may have been sent before the machine last
woke and read only after; let go on that, a sleep straight after a wake
would be neither covered nor refused an unlock as #355 refuses it.

## Addendum, 9 December 2026: an unlock only once the locker has heard it woke (#375)

An unlock refused from the word that the machine is to sleep until the
word that it woke left a gap: a password, finger or security key whose
right answer was being taken in as the machine went to sleep, its
unlock written before and handled after the word that it woke, unlocked
the session as it woke.

So an unlock is refused, as one as the machine goes to sleep is, until
the locker has acknowledged one of the configures sent on waking. What
a client asks is handled in the order it asked it: an unlock handled
after that acknowledgement was asked by a locker that had heard the
machine woke, and one before it may have been asked before the sleep.
One acknowledgement is enough, on any screen, and drawing is not asked
for: a locker kept from unlocking by a screen that lags would ask for a
password twice for nothing. An acknowledgement of a configure sent
before the sleep does not count. With nothing set to lock with, an
unlock is let through, as before.

The cost is that a right answer given just as the lid closes is asked
for again on waking, by a locker started anew.

What this cannot stop is an answer whose check the machine slept
through: a password handed to PAM, or a finger to its reader, as the
lid closed, whose verdict the locker reads after the wake configure,
and whose unlock it sends after acknowledging it. Nothing the
compositor sees tells a check begun before the sleep from one begun
after; that is the locker's to tell, and `omorfos-lock` drops such an
answer by the clock that counts sleep (#350). A locker named in the
configuration that does not is left as open there as before. Nor does
it cover a session locked only after `omorfos-session` said the
machine was to sleep, whose cover goes on only when that is said again
once it is locked; nor a compositor that came up anew, as it comes up
taking the machine to be awake.

When what says the machine woke is given up on, the compositor takes
it as a wake, and sends the configures of one: refusing every unlock
until one acknowledged a configure never sent would keep the session
locked for good.

## Addendum, 11 December 2026: the lock followed alone (#387)

`omorfos-session` heard whether the session was locked, and its locker
covered, in the compositor's whole state, which an ordinary program can
make longer than a message may be with enough windows of long titles.
The watcher then ended as if it meant to, and was never started again,
and the machine slept without being locked first.

It now follows only those two, as `"follow_lock"` sends them, and asks
them once by `"lock_state"`: a line no program can make long. What it
reads that is not that, and anything but the compositor closing the
connection, is a failure, and the watcher is started again. A
compositor too old to know the requests is followed by its state, as
before, since a watcher may be newer than the compositor that starts
it, as one started again after an upgrade is. Under such a compositor a
state too long to read is still a failure, and the watcher is given up
on after three, until the session is started anew; where it had ended
without fault before, and the machine slept unlocked either way.

When the watcher is given up on, the compositor still takes the machine
to be awake, as above. Holding the fence instead would keep the session
locked until the compositor was started anew; and with the lock
followed alone, nothing an ordinary program puts in the state makes the
watcher fail. A program of the user's own that holds every connection
the compositor takes still can, and the user is told it keeps stopping.
