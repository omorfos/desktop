# 48. Asking for a secret

- Status: accepted
- Date: 2026-10-21
- Amended by: [ADR 119](0119-what-the-box-that-asks-for-a-secret-says.md), for what the box shows,
  what a picture of the screen shows of it, paste, and how it is told
  from a fake; [ADR 130](0130-wi-fi-connections-of-ones-own.md) and
  [ADR 131](0131-bluetooth-paired-only-by-the-users-word.md), which make
  it NetworkManager's secret agent, with the user's keyring, and BlueZ's
  pairing agent

## Context

A program that wants to do what needs the administrator, installing
software or setting the clock, asks polkit, which asks the session's
authentication agent to ask the user. Without an agent the program fails
without saying why. ADR 35 gave asking to `omorfos-ask`, and ADR 37 said
the prompt is sealed: the rest of the screen dimmed and blurred by the
compositor, which no program can do to the screen, and the keyboard the
prompt's alone, so that a window drawing a password box cannot pass for
it.

## Decision

**The sealed prompt is a surface on the overlay layer of a program with
the `ask` role.** While one is up, the compositor dims every screen
behind it with the theme's `sealed` part and draws the prompt over the
dim; gives it the keyboard, past every binding, with any input method's
grab let go of, as while the session is locked; points the pointer at it
and at nothing else; and closes the switcher, the menu and any drag,
which would not see the keys or the button that end them. The capture
mark is still over it (amended by ADR 119: and a picture of the screen
shows the dim where the prompt is). A lock is over everything, the
prompt too. The role is given to `omorfos-ask` by the compositor, and to
a program the configuration names, as every role is: what makes the
prompt the desktop's own is that no other program can have it.

**Dimmed now, blurred with Glass.** The blur ADR 33 decided on is not
built yet. The dim alone already does what the seal is for, as nothing
else can dim the screen; the blur is added when Glass brings it.

**`omorfos-ask` is polkit's agent.** It registers with polkit for the
session (`XDG_SESSION_ID`), and is asked by polkit alone: a call from any
other program is refused, so that no other program can put the prompt up
(amended by ADRs 130 and 131: NetworkManager and BlueZ ask it too, each
alone for its own questions, and it keeps a network's secret in the
user's keyring).
Of those polkit says may say yes, users and the members of groups, it
asks the user at the keyboard if they are one, and the first otherwise
(amended by ADR 119: and offers a choice among the others).
It never checks the password: polkit's own helper,
`polkit-agent-helper-1`, which is setuid, is started for each try, told
the request, and asks PAM; what PAM asks is shown, what is typed is
handed to the helper, and the helper says whether that was right. A wrong
password is asked for again, afresh, until the user gives up. Each try
has a channel of its own, so that what a helper given up on says last is
heard by nobody.

**The box says what went wrong as a head does.** A password that was
not right shakes it, three times and less each time, for no longer than
anything moves (ADR 32); a theme turns movement off as it turns colours'
changes off, by `transition: none` on the `question` part. The eye at the
end of the field shows what is typed or hides it, and says which when the
pointer rests on it. It is drawn, not taken from an icon theme, so that it
is the same everywhere.

**What is typed is not kept.** It is handed to the helper as it is
written and the bytes wiped, and the field is wiped when the prompt goes
(amended by ADR 119: a paste is taken into it, its first line only;
nothing is copied out of it, nor told to assistive technology).
Copies the allocator left behind as the field grew cannot be promised
gone; nothing reads them, and the program holds no other secret.

## Alternatives

- **Another desktop's agent**, `polkit-gnome` or `lxpolkit`: what users
  of omorfos run today. Each is a window like any other, which a program
  can imitate, and looks like another desktop.
- **The compositor as the agent.** It would put the prompt up itself and
  need no role, but it would speak D-Bus, which ADR 35 keeps it from.
- **A prompt that is a window.** Anything can draw a window.

## Consequences

- `omorfos-ask` is started on hardware with the session, as the portal
  is; nested, the outer desktop's agent asks.
- The compositor gains the `ask` role and the `sealed` and
  `question-input` parts of the theme.
- One request at a time; another waits until the first is answered or
  given up on, and polkit may give up on either meanwhile.
- `omorfos-pinentry`, for GnuPG and SSH passphrases, is to use the same
  prompt, in words of omorfos's alone (ADR 58).

## Addendum, 27 November 2026: a prompt withdrawn keeps the keyboard

A review of the design for accessibility (`docs/reviews/2026-11-26-accessibility-design-wcag.md`,
finding 26, #180) found that a prompt taken down unanswered handed the
keyboard straight back: polkit withdraws a request the program that made
it has ended, and gpg-agent's goes with it, and the rest of a password
and Enter were typed into the window under it, which a program could
bring about to read part of the administrator's password, and which
types the end of one into a terminal where nothing ill is meant.

**A prompt that goes other than by an answer leaves the keyboard to
nothing until every key is up and half a second has gone by with none
pressed, or until the pointer is pressed; what is typed meanwhile goes
nowhere, no binding and no program seeing it.** An answer is the last
thing done to the prompt being Enter, Escape or a press of the pointer,
no more than a second before it goes (amended 2 December 2026, below);
the compositor sees only the prompt go, and takes it as answered by that.
A withdrawal that comes just after Enter leaks nothing, the whole secret
having gone with it. A prompt put up meanwhile has the keyboard, and ends
the wait. Half a second is what browsers keep a question from being
answered by what was meant for something else (Chromium, Firefox); no
desktop was found to hold the keyboard back in this case, GNOME's polkit
agent and KDE's handing it back as the prompt goes.


**Amended, 2 December 2026: an answer counts for a second.** Taken
as it was, an answer counted however long before the prompt went: a
prompt asking again after a wrong password stays up, the last thing done
to it Enter, and a withdrawal while the user had yet to type the next
handed the keyboard back at once (#180). A press of the pointer on the
prompt, to put the caret in its field, was the same. And Enter at a lock
screen over a prompt counted as the prompt's answer. Now the compositor
keeps when the answer was given, at the turn it took after it, by its
own clock, and a prompt that goes more than a second after it goes
unanswered; Enter and Escape behind a lock are the lock screen's and
answer nothing under it. A second is longer than a password takes to be
checked as a rule, and short enough that the next is not yet typed; a
right password whose check is slower than that, as one asked of a
server may be, costs half a second of held keys once the prompt goes,
or a press of the pointer: the maintainer chose that over handing the
keyboard back.

## Addendum, 2 December 2026: a compositor that takes a session over holds the keyboard back

A compositor started again on a session in use, by `restart_compositor`,
to take up its new version, or after the one before it ended unasked,
gave the keyboard to the window the session had last given it to as soon
as it came up (#180). Whoever was typing a password into the prompt as
the compositor before ended goes on, and the prompt, its program's
connection kept by the relay (ADR 61), may come back later or not at
all: the rest of the password and Enter went to the window under it.

**A compositor told by the holder that it is started again starts with
the keyboard held back, as after a prompt withdrawn:** until every key is
up and half a second has gone by with none pressed, counted from the
turn in which the session is first shown, or until the pointer is
pressed. Under a relay the session is kept from the screens for up to a
second while what the relay kept is made again, and what typing would
reach is not seen until then. A prompt put up meanwhile
has the keyboard, and a session that comes up locked gives it to the lock
screen, as ever. Nothing new is said to the holder or the relay: the
compositor knows it is started again, and that is all it needs. The
first compositor of a login holds nothing back, as no session was in use
before it.

## Addendum, 2 December 2026: the half second is counted by the turn

A security audit of the work above found that the time a key went down
or up while the keyboard was held back was taken from the compositor's
clock as the key was handled, which is that of its last turn, and that
may be long before: on a quiet desktop, one turn taken late ended the
hold at once, and the next key went to the window. And a key held down
past the half second left the compositor woken at once for a moment
already past, over and over.

**What stirs the hold is timed at the compositor's next turn**, as an
answer is (above): a key, and the session being taken over, mark it, and
the turn after takes the time. While a key is down nothing is due: its
going up is a turn of its own.

## Addendum, 2 December 2026: no key of a secret outlives the prompt

The same audit found four ways a key of a secret reached past the prompt.

- **A key down as a prompt went was said to be held** to the window that
  had the keyboard after it, in `wl_keyboard.enter`, and to every one
  that had it later: the keyboard never heard the key go up, as nothing
  was handed it while it was held back. A key let go while it is held
  back is now handed on, to nothing, and forgotten, and an input
  method's grab let go of first, as it would be handed it.
- **A prompt answered with a key still down**, the last of a passphrase
  rolled into Enter, handed the keyboard back with it held. A prompt
  that goes with any key down, answered or not, now leaves the keyboard
  to nothing until every key is up; answered, it needs no half second
  after.
- **An answer was taken for the next request's**, where the program that
  asks put the next up on the same surface: the compositor saw one prompt
  throughout. An answer now counts for the surface it was given to, and
  `omorfos-ask` puts each request up on a surface of its own.
- **Switching virtual terminal** was swallowed while the keyboard was
  held back; it is done, as behind a lock, as it leads to a login prompt
  and not into the session.

**Amended, 2 December 2026.** Under a relay, the session first shown in a
turn that came long after the last ended the hold at once, it having been
held back from that last turn's time. It is held back once more as the
relay says it is ready, so the half second counts from the turn the
session is first shown, however late that comes. And input is now timed
by when it came (ADR 111, addendum of the same day), not by the last
turn.

## Addendum, 2 December 2026: keys down across prompts, and keys that stay down

A verification and a security re-audit of the work above found three
more ways a key reached past the prompt it was typed into, or held the
keyboard for good.

- **A prompt put up in place of another**, in the same turn, with a key
  of the first's secret still down, was given the keyboard at once, told
  that key was held and then of its going up. Now the keyboard is held
  back from everything, the new prompt too, until every key is up; then
  the new prompt has it, told of no key. So it is for a prompt put up a turn
  or more later, while the keyboard is still held back with such a key
  down (#307, amended 2 December 2026).
- **A press of the pointer during the hold, with a key still down,**
  handed the keyboard back with that key said to be held. A press ends
  the half second only; with a key down, the keyboard is held back until
  every key is up.
- **A key that never goes up**, something lying on it, held the keyboard
  back for good. Decided by the maintainer: once the same keys have been
  down for five seconds while the keyboard is held back, they are let go
  of, to nothing, no program told they are held, and the keyboard is
  handed back; their going up, when it comes, is nobody's. A key that
  repeats, as a nested backend may say it does, is no change in which
  keys are down, and puts nothing off; another key going down is. The
  five seconds count only while the keyboard is held back from
  everything: behind a lock the keys are the lock screen's, and Shift
  held there is not let go of for it.

## Addendum, 3 December 2026: who has the keyboard, decided in one step

Three audits of the work above, and of the lock screen's (ADR 52), each
found another way a key of a secret reached past what it was typed
into. The cause was the same each time: holding the keyboard back was
seven fields and four things outside them, decided at five points in a
turn, each inferring from fields an earlier point had changed. A click
and a key with no turn between left the key to nothing; a prompt that
only waited, withdrawn in the turn the hold ended, began another; the
last key up and the next down in one turn sent the next to nothing.

**It is one machine** (`crates/omorfos/src/withheld.rs`): what has the
keyboard to itself (the lock screen, or a prompt, whether it was given
the keyboard, and when it was last answered), a phase (free; the half
second, from everything or from all but a prompt; or until every key is
up), the keys down and those let go of, and whether a session taken
over is coming up. Each key, press of the pointer and turn is taken in
by a step of its own, in a fixed order: the takeover, what has the
keyboard if that changed, then the event. Who has the keyboard is a function of
that state alone, given out after every step that changes it, and the
one deadline comes from one place. A turn's step is taken last in it,
after everything in the turn that can put a prompt up or take one down,
lock the session or unlock it, the screens going back as they were from
a way tried among it: taken before, a prompt about to go would be given
the keyboard, and its going taken for one unanswered.

Decided by the maintainer on 3 December 2026:

- **Only a turn ends the half second.** A key handled before the turn
  that would end it is within the hold, and puts its end off; the tests
  of a turn taken late (sealed.rs, hold.rs) stand.
- **Taken as they now are:** a hold until every key is up ends with the
  last key up, not at the turn after it; a prompt put up never puts the
  five seconds off; while a session taken over is not yet shown nothing
  is due and a press ends nothing;
  and the lock coming always frees the keyboard, the lock screen having
  it.
- **Kept:** a prompt put up after one withdrawn, or as a session is taken
  over, has the keyboard at once unless a key typed elsewhere is down,
  and then once every key is up, a session taken over never held back
  less than it was;
  and the five seconds count from the later of the hold's start and the
  last change in which keys are down.

Settled while it was built, 4 December 2026:

- **A hold begins at whatever step first sees a prompt gone.** It was
  first taken, earlier the same day, that only a turn could see one go,
  every change to what has the keyboard to itself being made where a
  turn follows before the next input. A screen unplugged is not: the
  backend takes it away as the loop wakes for it, and libinput may hand
  over a key in the same pass, before the turn; that key was given to
  the session, its bindings among them, the prompt gone. So every step
  takes in what is up, a key's and a press's as a turn's, and the key
  that first sees a prompt it was typing into gone begins the hold and
  reaches nothing. It is decided so in the one step, rather than by each
  place that can take a prompt away outside a turn remembering to step
  the machine, which is how the hold came to be decided at five points
  before. A key let go of already takes in nothing: it is nobody's, and
  the next step sees what it did not.
- **A prompt up beside one typed into waits as that one goes.** With
  prompts on two screens, the screen of the one being typed into may be
  unplugged; the other, picked at once, would be given the rest of the
  secret. The compositor cannot tell it from a prompt put up in place of
  one withdrawn, which has the keyboard at once, by what is up alone: a
  program may put its next prompt up a moment before its last is gone.
  What tells them apart is a key typed into the one that went while the
  other was up: then the other waits by the hold, as one put up as the
  lock screen goes does, and the key that saw the first gone reaches
  nothing. That is forgotten once no other is up: a prompt put up in
  the first's place after the other has gone was not up as it was typed
  into, and has the keyboard at once.
- **Accepted by the maintainer: a prompt put up beside one typed into,
  with nothing typed after it, is taken as put up in its place.** Part
  of a secret typed while the first prompt is alone, a second put up,
  nothing more typed, and the first's screen unplugged: the rest of the
  secret goes to the second at once. The rule kept on 3 December, that a
  prompt put up in place of one withdrawn has the keyboard at once, and
  its test (sealed.rs, a prompt put up in place of another is not told
  of a key typed into that one) stay: a program may put its next prompt
  up a moment before its last is gone, and what is up tells the two
  apart no better than this.
- **A press never takes the keyboard from what has it.** The half second
  ends at a press; keys down hold the keyboard back until they are up
  only where nothing has it. A prompt typed into, as a session taken
  over is shown, keeps it with a key of the secret down.
- **Only a change in which keys are down puts the end off.** A key said
  to go up that was not down, or one repeating, changes nothing, so a
  key lying on the keyboard is still let go of in five seconds.

Every test of the work above was kept unchanged, as the proof that what
it promised still holds. The machine has a table of every event in
every state, and every sequence of six of two keys, two prompts, the
lock, a press, an answer and time is run against what it promises. A
turn with a key held allocates nothing more than one with none.

Known gaps, taken in with the change by the maintainer's word on 4
December 2026, neither of which gives a secret away:

- An unbound Super with an arrow, pressed before the session locks and
  let go while it is still locked, leaves its stand-in Home or End held
  in the window that has the keyboard after the unlock (#332).
- A box put up in place of another, in the step the other box closes or
  with a third box still up, waits the half second it should not (#333).
