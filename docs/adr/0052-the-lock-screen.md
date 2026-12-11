# 52. The lock screen asks PAM, through `nonstick`, in a helper for each way of unlocking

- Status: accepted
- Date: 2026-10-23
- Amends: [14. Idle and session lock](0014-idle-and-session-lock.md),
  [35. Where omorfos meets the rest of the system](0035-meeting-the-rest-of-the-system.md)

## Context

The session is locked by whatever program `locker` names, `swaylock` most
often, which the compositor starts with the role to lock (ADR 37). ADR 35
gave omorfos a lock screen of its own, `omorfos-lock`, that asks PAM, so
that whatever the system knows its user by unlocks: a password, a finger,
a security key. After the compositor it is the program here that most
needs to be right: a mistake in it either lets anyone in, or keeps the
user out of their own session.

Three things were to be decided: how PAM is reached without `unsafe` of
our own, how ways of unlocking other than a password are offered, and
what happens when something goes wrong.

## Decision

### PAM through `nonstick`, pinned and read

PAM is a C library, and no `unsafe` is written here (ADR 40), so it is
reached through a crate. Of those whose licence `deny.toml` allows, two
were read in full where it matters, the conversation through which the
secret passes:

- **`pam` 0.8** (MIT or Apache-2.0), the most used, was turned down. Its
  conversation callback is marked `FIXME: verify this`. It ends the whole
  conversation when PAM sends an error message, which PAM does while it
  goes on: a fingerprint module says "Failed to match fingerprint" that
  way, so one wrong finger would end the try. When it ends a conversation
  so, it frees the array of answers without the answers in it, leaking
  copies of the secret, and nothing it holds of the secret is ever
  cleared. It brings `bindgen` 0.69 and `syn` 1 besides the versions
  already in the tree.
- **`nonstick` 0.1.2** (MIT) was taken. Its callback checks every pointer
  it is given, turns every failure into PAM's error code rather than a
  panic across the C boundary, passes error and information messages on
  without ending anything, knows every kind of message Linux-PAM sends,
  and clears every string it frees with volatile writes. It depends on
  `libc`, `bitflags` and three small crates of its own, all MIT, and no
  generator of bindings.

It is pinned to the exact version (`=0.1.2`), and every update is read
before it is taken, as the `dependencies` routine says for any crate.

### Each way of unlocking is a PAM service, asked in a process of its own

What can unlock is what PAM is set up to accept, and nothing in omorfos
knows of fingerprints or keys: `pam_fprintd` reads a finger, `pam_u2f` a
FIDO2 or U2F key (a YubiKey among them), `pam_yubico` a YubiKey's one-time
code, `pam_pkcs11` or `pam_sss` a smart card. But PAM asks the modules of
one service one after another, so a service that tried a finger before a
password would make the user wait for the finger to time out before they
could type.

So, as GDM does, each way is a service of its own, and they are asked at
once, each in a process of its own:

| Way | Service | Shipped as |
|---|---|---|
| `password` | `omorfos-lock` | `auth include login`, as `swaylock`'s is |
| `fingerprint` | `omorfos-lock-fingerprint` | `auth required pam_fprintd.so` |
| `key` | `omorfos-lock-key` | `auth required pam_u2f.so cue` |

`lock.fingerprint` and `lock.key` in `config.yaml` say whether those two
are offered, as they are unless told otherwise. The password always is,
and cannot be turned off: a list of ways that could leave it out would let
a reader that breaks, or a key that is lost, keep the user out of their
own session. Whichever says the user is who they say first unlocks the
session, and the others are stopped. A way whose module is not installed,
or for which the user has nothing enrolled, says so at once and is left
off the screen without a word.

The password is the only way the user types into. Another that asks for
something to be typed, as `pam_u2f` does for a key's PIN, is stopped and
said to be one the lock screen does not ask for there; a PIN-protected
key goes in the password's service instead, where its questions come in
turn.

**A process for each, not a thread,** because PAM does not promise that
two transactions may run at once in one process, and modules hold state
of their own; and so that a module that crashes or hangs takes its own
process with it, not the lock screen. The process is `omorfos-lock`
itself, started again with `check` and the service. It speaks the line
protocol polkit's helper speaks, which `omorfos-ask` already reads: what
PAM asks or says, a line each, and `SUCCESS` or `FAILURE`; what is typed
is written back a line for each question. It asks `pam_authenticate`
only, as `swaylock` does: `pam_acct_mgmt` would keep a user whose
password has just expired out of the session they are already in.

### What is shown, and when

Until a key or a mouse button is pressed, only the time is shown, in the
middle. Then it moves up, and under it come, rising into place and out of
nothing as the theme's `question` transition has things move, the user's
face and name, the field, and what each way says. Left alone for 30
seconds, the screen shows only the time again and the field is emptied, so
that half a password is not left waiting. The ways are asked all along: a
finger unlocks without a key pressed first, and a finger that does not
match shows the rest, to say so.

- **The key that wakes the screen types nothing.** One pressed to see the
  screen, or to wake it from dark, would otherwise start the password with
  a stray character, which shows only as one dot too many. Whoever starts
  typing at once loses the first character, and finds out from a wrong
  password; the stray key is the commoner case.
- **The name** is the user's full name, the first part of the GECOS field
  of `/etc/passwd` before any comma, as other login screens show it, or
  else the name they log in with. **The face** is the first of
  AccountsService's icon for the user, `~/.face` and `~/.face.icon` that
  reads as a PNG or a JPEG, read by the wallpaper's reader, which treats a
  file as untrusted, and cut to a circle. Without one, the user's
  initials are drawn in a disc as the prompt for a secret looks, so that
  the screen is not bare where a face would be. The name is not limited to
  a number of characters, which says nothing of how wide it is drawn: it
  is shown whole, measured at the scale it is drawn at, and cut short only
  where it is wider than the screen less its margins.
- **A way other than the password is shown only once it has said
  something,** and no longer than the try it said it in. `pam_u2f` fails
  at once and says nothing when no key is plugged in, and says its `cue`
  only once it has found one, so a key is shown only while it is plugged
  in. `pam_fprintd` asks for a finger once it has a reader. So a screen
  left locked does not tell whoever is at it what else would unlock it.
  No device is looked for by the lock screen itself: what the module says
  is what is shown.

### When something goes wrong

- **The lock screen ends without unlocking:** the session stays locked
  (ADR 14), and the compositor starts the locker again, at most three
  times in a minute; after that the screen stays black and locked, and
  the user can unlock from another virtual terminal with
  `omorfosctl action lock`, which starts a new locker that takes over.
- **A helper ends without an answer:** that way failed; the others go
  on, and the password can be tried again.
- **A secret that holds a NUL byte** is never handed to PAM: what is typed
  is text from the keyboard and holds none, and what reaches the helper
  is cut at the first, since `nonstick` panics on one inside a string it
  is to give PAM.

## Risks

Kept here so that they are looked at again when any of this is reviewed.

- **`nonstick` is young and has one maintainer.** 0.1.x may change its API
  at any release, fixes may be slow to come, and fewer eyes have been on
  it than on `pam`. Mitigations: the exact pin; reading every update; the
  helper's use of it is one small file, so that moving to another crate
  is a small change. To be looked at again if `pam` is fixed, or another
  wrapper under a licence `deny.toml` allows matures.
- **`nonstick` carries code we do not use:** the half for writing PAM
  modules, and a stray `handle.rs.orig` in its package. Neither is
  reached from the helper; both are more to read at each update.
- **`nonstick` can panic** on a NUL inside a string it hands PAM, and in
  two `unwrap`s in its environment code, which the helper does not use.
  The NUL is stripped first. A panic in the helper ends only that way's
  try.
- **Any one way unlocks.** Ways asked at once mean the session is as hard
  to get into as the weakest of them: a fingerprint can be lifted, a key
  taken. That is the user's choice, made with `lock.fingerprint` and
  `lock.key`; two factors
  together are had by putting both in one service, `omorfos-lock`, and
  the guide says so, so that nobody thinks they have two by listing two.
- **Each service counts failures for itself.** `pam_faillock`, where it
  is used, may lock the user out of one way and not another, or count a
  wrong finger against the password; how is the system's PAM set-up's.
- **What is typed lives in the lock screen's memory** as an ordinary
  string until it is cleared, and passes through a pipe to the helper,
  which is the same user's. It is not cleared with volatile writes;
  `zeroize` would, and is the next thing to weigh if this is tightened.
- **PAM modules run as the user,** in the helper, and `pam_unix` checks the
  password through `unix_chkpwd`, which is set-uid, as it does for every
  locker. A module that misbehaves can do whatever the user can.
- **What is tested is the program, not the system's set-up.** The tests
  use `pam_wrapper`, which loads services from a directory of the test's
  own, with `pam_matrix` holding made-up users and `pam_chatty` saying
  what PAM would; the real modules, `pam_unix`, `pam_fprintd` and
  `pam_u2f`, are only tried on real hardware.
- **The lock screen says who it is for.** The full name and the face are
  shown to whoever is at the screen, as the login screen shows them. A user
  who would rather not has them kept from it: an empty GECOS field shows
  the login name, and no face file shows initials.
- **The face is a file the user, or anyone who can write their home, puts
  there.** It is read with the limits the wallpaper's pictures are: no
  larger than 256 MiB, no more than 16384 pixels along a side, and the
  decoders of `png` and `zune-jpeg`, which are safe Rust. One that cannot
  be read is passed over.
- **The service files are the system's once installed.** A distribution or
  an administrator may change them, for better or worse, and should; the
  packages ship them as configuration files.

## Consequences

- A new crate, `omorfos-lock`, a new dependency (`nonstick`), and three
  PAM service files in the packages. Building needs PAM's development
  files (`libpam0g-dev`), and the tests need `pam_wrapper`
  (`libpam-wrapper`); CI installs both.
- `locker` still names the locker. Until `omorfos-lock` has been used for
  a while, it is not the default; `locker: [omorfos-lock]` chooses it.
- The on-screen keyboard (stage 7) is to be usable on the lock screen.

## Addendum, 2 December 2026: after any unlock, the keyboard is held back

A finger or a security key says yes as readily while the password is
being typed as at any other time (#307). The session unlocked so, the
rest of the password and Enter went to the window that had had the
keyboard before the lock: the compositor held the keyboard back after a
prompt that asks for a secret went (ADR 48), and not after the lock
screen.

**After any unlock the keyboard is held back, as after a prompt
withdrawn**, by the same rules (ADR 48, addenda of 2 December 2026):
from everything until every key is up and half a second has gone by
with none pressed, or until the pointer is pressed; keys let go of
meanwhile reach nothing, and keys down five seconds are let go of, to
nothing. So it is whether the session was unlocked by a finger, a key,
or the password and Enter: the lock screen is never taken as answered. The
hold, and the five seconds, count from the unlock, whatever was left of
a hold from before the lock: a key down in a prompt as the session
locked over it is the lock screen's from then on.

Decided by the maintainer on 3 December 2026, after the work first
handed the keyboard back at once on an unlock that came just after
Enter, as a prompt answered does. The compositor cannot see the lock
screen's field, and every way tried of guessing from the keys whether
Enter was the user's answer let some of a password through, as
security audits of each showed: Enter pressed with nothing typed, as
one pressed only to wake the screen; a character typed long before,
the field emptied meanwhile as `omorfos-lock` does after thirty seconds
alone; a character typed at a locker that died, the next starting
empty; and a field emptied by Backspace, on another screen, or while
the machine slept. Holding the keyboard back after every unlock needs
no guess, and costs half a second.

The compositor knows nothing of how the locker was satisfied, only that
it unlocked, so this holds for whatever `locker` names, `swaylock` as
much as `omorfos-lock`, and nothing is added to any protocol. A prompt
that asks for a secret, up under the lock, is held back from as well,
by the same rule, and has the keyboard after: the rest of the password
is not its secret either, and given to a passphrase's prompt it would go
to `gpg-agent` and to whichever program asked. So is one put up while
the keyboard is held back, or in place of one withdrawn meanwhile: only
the lock screen, come again, ends the wait early, its own unlock holding
the keyboard back anew. One that only waited, given nothing, holds the
keyboard back no longer as it goes, so prompts coming and going do not
keep it from everything, nor keep a key lying down from being let go of
in five seconds. A prompt put up after a prompt withdrawn still has the
keyboard at once (ADR 48), unless a key typed elsewhere is still down,
when it waits until every key is up.

Since 3 December 2026 who has the keyboard is decided in one step, by
one machine, for a prompt as for the lock screen (ADR 48, addendum of
that day). The lock coming always frees the keyboard, the lock screen
having it, whatever was held back before; the lock going holds it back
from everything, a prompt too, counted from that step.

What it costs: half a second after every unlock before the first key
reaches the window, or a click; and typing begun within half a second
of the unlock goes nowhere, all of it, until there is a pause of half a
second or a click, as a security audit measured (ten keys, one every
fifth of a second from a tenth of a second after, none reached the
window).

## Addendum, 5 December 2026: a sleep is a rest, found before anything waiting behind it

The half minute the lock screen waits before it shows only the time is
waited for by a clock that stops while the machine sleeps (#350). A
machine put to sleep with half a password typed woke to it as it was,
field and all, for whoever opened it; and a key pressed as it went to
sleep, Enter among them, was taken in when it woke, so that what was
typed was handed to PAM then.

**When the machine has slept, the lock screen forgets what was typed,
stops any unlock already in flight, and shows only the time at once**,
and it knows so before taking in anything read or any helper answer.

- **Detecting sleep without false rests or skew loss.** `omorfos_config::SleepWatch`
  measures `CLOCK_BOOTTIME - CLOCK_MONOTONIC` with a three-read bracket
  (`MONOTONIC`, `BOOTTIME`, `MONOTONIC`), retrying up to 8 times if the
  two monotonic reads are more than 5 ms apart and taking `boottime - after`
  (the lower bound). A scheduler pause between reads never inflates into a
  false sleep, and the baseline never advances upward on sub-second
  readings so clock skew cannot hide a real sleep. Where every bracket is
  wider than 5 ms, the tightest is taken (11 December 2026; until then
  the check said no sleep): its lower bound is never more than the truth,
  so grown by a second over the baseline it is a sleep, but it never sets
  the first baseline. Once it has said a sleep the baseline is moved to
  it, short of the truth by as long as the thread was held, and each check
  after may say the same sleep again until one is tight: the field
  wiped and the helpers started again once more, and the compositor
  dropping a press made since, never letting one through; as each
  repeat moves the baseline up by at least 995 ms and never past the
  truth, they are as few as the seconds the thread was held.
  Each tight sample may fall short of the truth by up to 5 ms, so a
  growth of `SLEPT` (a second) less 5 ms is taken for a sleep: every
  sleep of a second or more read through a tight bracket is found, and
  awake nothing grows by more than 5 ms. A
  sleep shorter than that may not be found. The compositor and the lock
  screen share this implementation.
- **Resting at once, and discarding pre-sleep input and answers.** At
  the start of each turn, after reading the Wayland socket and before
  `dispatch_pending`, the lock screen checks `SleepWatch`. Finding a
  sleep, it snaps straight to showing only the time with no fade-out
  (even on themes with transitions), wipes and empties the field,
  forgets any held pointer button (so letting go of a power button after
  waking presses nothing, ADR 113), and drops any key or button press
  read in that turn. After `dispatch_pending` and before `after()`, if
  that check or a second check saw a sleep, it stops every unlock helper,
  replaces the channel they speak on so nothing from before the sleep can
  arrive afterwards, and starts every available way again. A reader or
  key that the first helper asked after waking finds missing, as one may
  be before its device is back, is asked again a second later, and not
  left off until the next lock as one not set up is. A password,
  finger or security key submitted or touched as the lid shut, whose
  answer the lock screen has not yet taken in when the machine sleeps,
  does not unlock after waking.
- **Dropping pre-sleep presses in the compositor.** Keys still waiting in
  evdev across suspend can reach the lock screen in a turn *after* its
  own alarm woke it. The compositor therefore checks `SleepWatch` on each
  turn, and again on each key or button press while locked; when a sleep
  is found it records `CLOCK_MONOTONIC` in milliseconds and drops any key
  or pointer button press whose timestamp (rebuilt as a full `u64`
  relative to now from the 32-bit input stamp) is at or before that wake
  timestamp — before `Withholding`, XKB state, or idle tracking sees it —
  holding back as many releases of it as presses were dropped, even
  across unlock or over a sealed prompt. The compositor does not tell
  devices apart, so two keyboards each holding a key as the machine
  slept count as two presses, and both releases are held back. A fresh
  post-sleep press of the same key or button clears any stale drop so
  its own release is not swallowed. The drop rests on a stamp taken when
  the key was pressed, as libinput's is; nested in another compositor,
  a stamp is taken as omorfos handles the event, and the drop does little.

What this does not close yet, each a window as wide as one turn of the
program that is frozen in it, but the first:

- **A sleep read only through a wide bracket.** A bracket whose thread
  was held between its reads falls short of the truth by as long as it
  was held, so where every bracket of both the lock screen's checks in
  its first turn awake is wide, a sleep is missed if that hold is longer
  than the sleep less 995 ms, and an answer from before it taken in. A
  sleep before the first tight check ever made is missed as well.

- **An answer already being taken in.** If the machine sleeps in the
  turn in which the lock screen hands a password to PAM, or takes in a
  helper's answer that it was right (a password's, a finger's or a
  security key's), after the turn's second check,
  the unlock it sends then reaches the compositor after waking. Before
  `omorfos-session` has said the machine woke, it is refused and the
  locker started again (#355, ADR 127); after, it is let through. The
  password was right, and was given before the sleep.
  The compositor can tell such an unlock apart only by a configure sent
  after waking that the locker has acknowledged before it unlocks. That
  needs lock surfaces the compositor configures itself, not through
  Smithay, which sends no configure that changes nothing (#353). It
  follows that work.
- **A press handled, not yet sent.** A key or button the compositor took
  in before the machine froze, but had not yet flushed to the lock
  screen, reaches it after waking. If the lock screen has already had
  its first turn awake by then, it is taken in. That is a key or two,
  not a password.

A sleep is found by the clocks, and not by being told, as logind's
`PrepareForSleep` would tell: that needs a connection to D-Bus, which
the lock screen does not otherwise have, and is a signal sent once,
which a lock screen not yet started never hears; the clocks say it
however late they are asked.

What it costs: the first key or click after waking may come in the same
turn as the lock screen finds the sleep (for instance without an alarm),
or be what wakes the compositor (or arrive in the millisecond it wakes);
it then does nothing and has to be pressed again. A finger or security
key touched as the lid shuts has to be touched again after opening it.

## Addendum, 5 December 2026: why a password failed

A wrong password said only "That was not right", in the colour of all
else, whatever the reason ([finding 9](../reviews/2026-11-26-accessibility-design-wcag.md#9-the-lock-screen-does-not-say-why-a-password-failed)
of the review for accessibility, #180). The lock screen now says what
the boxes that ask say ([ADR 119](0119-what-the-box-that-asks-for-a-secret-says.md)),
in the way they say it, the signs drawn by the one code:

- **What went wrong** under the field in the theme's `--danger`, after a
  ringed exclamation mark. What PAM said went wrong with the password
  typed is kept until the next try: what it only tells after, in the
  same conversation, does not write over it, nor does "That was not
  right", which is said where PAM gave no reason, nor an error with no
  words to it. What PAM tells as the next conversation begins, before
  it asks, is shown over it: that is how `pam_faillock` tells of an
  account locked, as information and not as an error, in two lines,
  which are shown as one, once both are told: when it asks, or ends;
  whether lines are held back is decided by the first of them, so an
  error told first is kept with what follows it. What a module tells
  is kept to 1 KiB, however many lines it tells, as no more fits on the
  one line it is said on.
  What is said does not change line by line, nor lose its colour, each
  time it is told again. Where it is `requisite` and fails without
  asking, what it told is why, and is said as what went wrong; it is no
  wrong try, as no password was handed over (#351), so the field does
  not shake, and the password is asked again a second later, not at
  once, so that a locked account does not keep the lock screen
  starting helpers. What
  PAM says is cleaned of Unicode's control and format characters, as
  the boxes that ask clean it, by the same code. Caps Lock is said on a
  line of its own in `--warning`, after its sign, so that both are said
  at once.
- **An eye at the end of the field** shows what is typed and hides it
  again, pressed as a button is (ADR 113), by the pointer's first
  button alone, saying which it would do while the pointer or the
  keyboard is on it: under the end of the field, below all that is said
  there, or above the field where there is no room below. It opens on
  one screen, the one it was pressed on, and the others keep their
  dots: another screen may be a projector's, or turned to someone else.
  With one screen it is reached with Tab as well and pressed with
  Enter. **With more than one, Tab does not reach it**, and it is opened
  only by a press of the pointer on the screen it is on: the keyboard
  is on the screen the pointer was left on, which may be the
  projector's, and nothing shows which that is. This is decided for
  now, pending the maintainer's word: someone
  with several screens who uses only the keyboard cannot open the eye;
  the other way is to show which screen has the keyboard, and open it
  there. It closes by itself after every try handed to PAM, at Escape,
  whatever Escape says no to, when the screen is left alone and shows
  only the time, when Sleep is pressed on the lock screen, when the
  machine has slept (by the clock that counts sleep against the one
  that does not, as the compositor knows it, since the half minute the
  screen is left alone for is not counted asleep), when a screen is
  unplugged, and when the screen is woken from showing only the time;
  a press held on it as the screen goes to rest presses nothing. Every
  lock screen starts with it closed: a screen left locked is never found
  showing a password. Open, what is typed is in the lock screen's own
  picture and nowhere else on screen: nothing that takes pictures of
  the screen is given anything while the session is locked (ADR 37),
  and the lock screen tells no assistive technology anything yet; when
  it does, the field carries no value, the eye open or not (ADR 119).
  **In memory it is not only in the field:** what is typed is wiped from
  the field as it goes, but shown as it is, it is handed to what draws
  text (cosmic-text), which keeps what it shaped in buffers of its own
  and frees them without wiping them. An eye opened leaves copies of
  the password in the lock screen's memory, which go when it ends, as
  it does at the unlock. Each picture of it the lock screen draws also
  passes through the compositor, to be shown, which does not end at the
  unlock: what the compositor kept of it, freed and not wiped, may be in
  its memory after. Dots leave none: they are all that is drawn.
- **The layout typed with** is named beside the field where the
  keyboard has more than one, as the keymap names it; on a screen too
  narrow to have it whole there, on a line of its own under the field.
  It tells whoever is at the screen which layouts the user has, which is
  little, and nothing where there is one.
- **The key bound to `next_layout` is acted on behind the lock**, by the
  compositor, for whatever `locker` names: the one binding that is. A
  password in another layout than the one typed with cannot be typed
  without it. It is read as a binding is, one key or chord and not a
  chain, which would have to swallow keys that may be the password's;
  the key reaches neither the lock screen nor the session, and the
  action changes nothing but which layout is typed with. Under a box
  that asks for a secret it is not acted on: that Super does nothing
  there is how the box is told from a fake (ADR 119), and the usual
  key for it is a chord with Super.

Not changed: **the key that wakes the screen still types nothing**, as
decided above. The finding asks for it to be typed as well as waking,
or for the field to be said to be asleep; that is the maintainer's to
decide against the stray key this ADR weighed, and is left on the
roadmap. Nor is the layout's name pressed to change it: the lock screen
has no way to ask the compositor for an action, and is given none for
this.

## Addendum, 9 December 2026: laid out in the height it is given

What was asked, in the words of the accessibility review of 26 November
2026 (finding 10, #180): "the card and the lock screen laid out in the
height they are given". At a scale of 2 on a screen of 1366 by 768,
which is 683 by 384 units, the lock screen needed 324 units above the
power buttons' 60, and what a way of unlocking says under the field was
drawn over the buttons; on the 480 units the tests use, two lines did
it (#379).

What is needed to unlock never gives way: the field, the line under it
for each way, Caps Lock and the layout's name. Room is kept under the
field for the password's line and for Caps Lock whether or not either
is said, so that nothing moves as Caps Lock is pressed. The power
buttons count with what is said above them, and a line is kept there
for a button's question or why it failed, whether or not either is
said, so that the field does not move as one is asked about. That line
costs room on every screen with the buttons: all above them is 22
units higher than before, and the face gives way on a screen under
about 492 units tall, and under about 448 without them. Who keeps the
machine awake is said there too, a line each, and any program may make
many of those lines: as many are said as leave room for the field and
all under it, and no more (the review of this change). Where the field
centred with what is above it leaves too little room under it, all of
it moves up. Where that is not enough, what is there to be looked at
goes, in this order, the first that leaves room being kept: the face;
then the time drawn at half its size, with less room under it; then the
time and the name, which fade and shrink away as the rest comes into
view. Asleep, the time alone is drawn as large as ever, in the middle.
On a screen too short even for the field and its lines above the power
buttons, the lines that do not fit above them are not drawn, the last
first, so that nothing is drawn over anything else; the buttons are
kept, as a way to turn off a machine whose screen is that small, and on
one shorter still, where the field is under them, a press there is the
button's, as what is seen is. This
is decided for now, pending the maintainer's word.
