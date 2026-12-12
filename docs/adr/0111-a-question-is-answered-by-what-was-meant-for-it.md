# 111. A question is answered only by what was meant for it

- Status: accepted
- Date: 2026-11-27
- Takes up: [ADR 92](0092-one-button-and-one-box-that-asks.md), for how a
  box that asks is answered

## Context

A review of the design for accessibility
(`docs/reviews/2026-11-26-accessibility-design-wcag.md`, #180) found, at
its highest rank, that a key meant for another program says yes to
sharing the screen (finding 3). The portal's question takes the keyboard
as it comes up, nothing on it shows where the keyboard is, Enter is
"Share" and every other key but Escape is dropped: a program being typed
into, as one in a sandbox may be, asks to share the screen, and the next
Enter the user types for it is the answer. A press is the same: the
buttons act as the pointer's button goes down (finding 5), so a box that
comes up under a pointer about to press is answered by that press. And
the boxes that ask answer each its own way (finding 14): which button the
keyboard starts on, whether Tab moves it, whether a ring shows it.

ADR 92 made one button and one box that asks, drawn and laid out once;
what a key or a press does to one was left to each program that asks.

What others do, as found on 26 November 2026, from their sources:

- **Chromium** keeps what is pressed from a prompt for about half a
  second after it is shown, the double-click interval in its code, longer
  while presses keep coming, and takes no key that repeats, "held when the
  dialog pops up". Its design notes ask that saying yes take an explicit
  choice.
- **Firefox** keeps a permission prompt from being answered for 500 ms,
  and a dialog for 1000 ms; a press too soon starts the wait again, up to
  twenty times it; what refuses works at once.
- **GNOME**: the portal's question of access starts on Deny, and its
  question of sharing has Share off until a screen is chosen; the shell
  takes a button's key as it is let go, and only if it saw it go down, so
  a key held as the dialog comes is nothing to it.
- **KDE**'s portal takes Enter as it goes down, as omorfos does.

## Decision

**A box that asks, every one, is answered only by what was meant for it:
the keyboard starts on the button that refuses, and is shown there; the
button that gives answers nothing until the box has been on the screen
for half a second; a key counts as it is let go, and only if it went down
while the box was up; and a press counts as it is let go, on the button
it went down on.** It is made once, in `omorfos_ui`, as the box is
(ADR 92), and every box that asks takes it up.

- **Where the keyboard starts.** On the button that leaves things as they
  are: Cancel, Keep, Don't, whatever refuses. It is `:focus`, which the
  theme rings. Tab and Shift+Tab, Left and Right move it among the
  buttons, which are side by side, and not round from the last to the
  first, nor by Up and Down: one arrow meant for a list in the program
  under the box would otherwise take it from refusing to giving. Enter
  and space press the one it is on; Escape refuses, from anywhere. Saying
  yes takes a move and Enter, or a press.
- **Half a second.** For half a second after the box is first drawn,
  not after it is made, which a busy compositor may make a while sooner,
  the button that gives answers nothing, by key or by press; one pressed
  too soon starts the half second again, to two seconds at most, so that
  a burst of presses meant for what was under it does not get through.
  What went down too soon gives nothing however late it is let go, as a
  press held across the half second would otherwise. And the keyboard
  moved to the button that gives has it give by Enter only half a second
  after it came there, so that Tab and Enter meant for a form in the
  program, however long after the box came, do not say yes. What refuses
  works at once, as in Firefox: there is no harm in refusing too soon.
- **Keys.** A key counts as it is let go, and only if it went down while
  the box was up, as in GNOME's shell; a key that repeats counts for
  nothing, as in Chromium: either was held as the box came, for something
  else.
- **Presses.** A press counts as the pointer's button is let go over the
  button it went down on; let go elsewhere, it is nothing.
- **A box with a field**, as the one that asks for a password, starts with
  the keyboard in its field, where Enter hands over what is typed: that
  is typing, not saying yes, and what is typed there is what was meant
  for it. Its buttons are as above by the pointer; by Enter they are
  pressed at once, as the field is, since a wait on Authenticate would
  guard nothing that Enter in the field does not give at once.
- **Taken up by** the portal's question, the question before leaving and
  the box that asks for a password; and by the question whether to keep
  the screens as they are, which has no buttons, for the half second and
  for keys: Enter keeps them, Escape puts them back. A box added later
  that asks takes it up as it takes up the box.

## What is left apart

- **The welcome card**, whose Back and Next step through a tour and give
  nothing away, keeps its own keys and its own order of what has the
  keyboard.

## Alternatives

- **The delay alone, Enter still giving.** The least change, and what
  Chromium and Firefox have; but a user who waits, or cannot see the box,
  still says yes with the next Enter meant for something else.
- **The keyboard on refusing alone, no delay.** What GNOME's question of
  access has; but a press, which is not the keyboard's, is still taken as
  the box comes up under it.
- **Each program its own.** As now: seven boxes answering four ways,
  which finding 14 counts against.
- **A longer delay**, Firefox's 1000 ms for its dialogs: safer against a
  slow press, and in the way of everyone who reads quickly; half a second
  is what both browsers keep their permission prompts to.

## Consequences

- Enter on a box that asks refuses unless the keyboard has been moved to
  the button that gives: a change to what people who have used these
  boxes are used to, which the guide says, and the reason it is an ADR.
- Every box that asks looks and answers alike, its keyboard shown.
- Its tests press as the box comes up, and too soon, and with a key held
  from before, and see nothing given.
- The question before leaving still says yes by itself after a minute;
  that is finding 7's, and a decision of its own.

## Addendum, 27 November 2026: the screens' question has buttons

The question whether to keep the screens as they are, which had no
buttons and took only this ADR's half second and its rule for keys, has
Put back and Keep since [ADR 112](0112-a-time-limit-can-be-turned-off-set-or-put-off.md),
and is answered as every other box that asks is: the keyboard starts on
Put back, so Enter puts them back, and Keep takes a move and Enter, or a
press. Escape puts them back at once, as it refuses everywhere. Space
alone is left to programs while it is asked, as the maintainer decided:
it is what goes on with a slide on a screen just mirrored to a
projector, and would otherwise put the screens back.

## Addendum, 2 December 2026: any other key takes the keyboard back

A review of what #180's fixes left found that the keyboard moved to the
button that gives stayed there whatever was typed next: Tab meant for a
form in the program under the box, a few letters, and Enter, more than
half a second after the Tab, said yes, as the half second after a move
had gone by. Nothing in this ADR kept it from that, and no other desktop
was found to: the maintainer decided it.

**Any key that is not the box's, but a modifier, takes the keyboard back
to the button that refuses as it goes down, and the half second after a
move starts again from the next move.** A key that is not the box's was
meant for something else, and so may be what follows it; Shift, Control,
Alt, Super and the rest are held with another key, Shift with Tab to go
back among them, and move nothing. It is made once, in `omorfos_ui`'s
`Answering`, and every box that asks takes it up: the portal's question,
the question before leaving, and the screens' question, where space,
left to programs, is such a key. In the compositor's questions the key
still goes on to the program or the binding it was meant for, as before.

## Addendum, 2 December 2026: what a security audit found left

A security audit of the work above found four ways the keyboard or the
pointer still said yes for something else.

- **A run of Tabs and Enter said yes.** The half second after a move
  started again only when the keyboard went somewhere new, so Tabs
  through a form, each under half a second after the last, and Enter
  gave once the first had rested; an Enter that went down too soon after
  the move counted if it was let go late; and a Tab that went down
  before the box could be seen still moved the keyboard. Now every move
  key starts the half second again, whether or not it can move; Enter is
  judged as it goes down as well as when it is let go; a move key gone
  down before the box had been up half a second moves nothing; and a key
  let go is what it was as it went down, so Shift+Tab with Shift let go
  first still goes back. **Left by design:** one Tab or Right, half a
  second, and Enter still give. That is how the button that gives is
  reached by the keyboard at all.
- **Shift+Tab went forward in the compositor's own questions**, the
  question before leaving and the screens', which read a key without
  its modifiers; Tab with Shift held now goes back there too.
- **The portal's question counted its half second from when it put the
  box up**, so behind a lock, or with the screens off, it had long passed
  when the box was first seen, and the first press as it came into view
  said yes. It now counts from the first frame the compositor says the
  box was drawn in, by `wp_presentation`: presented, or drawn and then
  not shown, as a frame dropped for the next is; a box behind a lock is
  in no frame. And it starts the half second again whenever the box has
  the keyboard after not having it, as once the session it was asked
  behind is unlocked. Not the pointer coming onto it: it comes onto the
  box on its way to every button, and a click soon after would be
  nothing; a lock takes the keyboard from the box as well. It starts
  again too when the box is laid out anew with its buttons moved, as
  when the theme changes while it is up (#383): a click aimed at the
  picture from before would land on another button. A change of colour
  alone moves nothing, and the wait goes on as it was.
- **Waking the screens shows every question anew** (decided by the
  maintainer, 2 December 2026). A question already up as the screens
  went off had been seen and waited for, and the press that woke them,
  on the button that gives, said yes to what the user could not yet see.
  The waking press or key still reaches programs as ever; only questions
  take it as too soon. The compositor's own, the question before leaving
  and the screens', wait their half second again as the first input
  comes while the screens are off. The portal's cannot be told so by
  anything that reaches it first: nothing is drawn while the screens are
  off, and the first frame after, and what `wp_presentation` says of it,
  comes after the input that woke them. So the compositor gives the
  keyboard anew, `wl_keyboard.leave` and then `enter`, to the question
  that has it, before handing on that input, in the same turn; the portal
  already waits again once it has the keyboard after not having it. It
  is done for a surface on the overlay layer drawn as the `question`
  part, of a program with the role to be over everything, and for
  nothing else: never a window. Nothing new goes over the wire, at the
  cost of the question being told for an instant that it lost the
  keyboard; the enter says no key is held, the waking key not yet having
  gone down. The other ways weighed were the portal watching for the
  user being idle as long as the screens take to go off
  (`ext-idle-notify`), which tracks the user rather than the screens,
  and a new event saying the screens woke, which would be new on the
  wire.

## Addendum, 2 December 2026: a question is timed by when input came

A security re-audit found that the compositor's own questions, the one
before leaving and the screens', were timed by the compositor's clock as
of its last turn, which on a quiet desktop may be long before the input:
waking the screens started their half second again from that old time,
already over, so a second press 150 ms after the waking one went on; and
Enter judged as it went down, against the turn after Tab, did nothing
however long after Tab it came. **The compositor is told the time each
input comes, before it handles it** (`Compositor::time_is`, by the
backend), and what the input does is timed by that; the clock never goes
back.

## Addendum, 2 December 2026: what is held from before, and what counts as seen

The verification and re-audit of the work above found four more ways.

- **A press held from before** the screens went off, let go to wake them,
  answered: seen anew, a question forgot the half second but not the
  press. Now it forgets what was held down before: the press, and the
  keys, which as it had lost the keyboard it would never hear come up,
  and which, eight of them, kept any key from counting.
- **A press meant for a prompt for a secret** over the portal's question,
  landing as the prompt was withdrawn, said yes to the question: the
  question had not the keyboard back yet, and judged the press by when it
  was first seen. A press going down while the question has not the
  keyboard is now on nothing. Whether it has the keyboard is whether one of the
  faces up now has it: a question taken down is not told the keyboard
  left it, and the next one asked, under a prompt, took itself to have it
  already; the portal forgets it as it takes a face down.
- **A frame dropped counted as the question seen.** A relay changing
  compositor says every request it holds was dropped, and a frame with
  nothing new in it drops what it took. Now only `presented` counts; told
  its newest request was dropped, the portal draws the question again,
  and asks again, a quarter of a second later at the soonest.

## Addendum, 11 December 2026: Escape waits in a box put up in place of one unanswered

In `omorfos-ask`, a box put up in place of one that went unanswered
takes no key, Escape included, until the keyboard has been quiet for
half a second (ADR 48, addendum of 11 December). Escape pressed for the
box that went would otherwise give up on the one that came. Cancel can
still be clicked at once.

## Addendum, 12 December 2026: the lock screen's question before leaving

Going through every box that asks against the rest of finding 14 (#399)
found them all answering alike but one, which this ADR did not name: the
lock screen asks before restarting, turning off or logging out, as the
session does. It starts on Cancel, shown, and Enter there refuses; Tab and
Shift+Tab move among its buttons; Escape refuses; a press counts as it is
let go on what it went down on; and left alone it is forgotten, as the
lock screen goes back to showing only the time, with nothing done. So
"Restart?" is answered no by Enter in the session and on the lock screen
alike, as the review found it was not.

**It keeps its own keys, without the half second: once the keyboard is on
the button that gives, Enter there gives at once.** The half second is
against what was meant for something else, and on a locked screen there is
nothing else: the lock screen has the keyboard and the pointer to itself,
no program can put a question up over it, and the question comes only as
the user presses Restart, Turn off or Log out on it. Taking up
`Answering` there would make the user wait, and guard against nothing.
