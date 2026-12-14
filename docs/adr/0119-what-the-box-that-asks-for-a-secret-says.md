# 119. What the box that asks for a secret says, and what it keeps to itself

- Status: accepted
- Date: 2026-12-02
- Amends: [ADR 48](0048-asking-for-a-secret.md), for what the box shows,
  what a picture of the screen shows of it, and how it is told from a
  fake; [ADR 82](0082-the-compositor-copies-for-the-launcher.md), for a
  paste into a field that asks for a secret;
  [ADR 92](0092-one-button-and-one-box-that-asks.md), whose layout of the
  box it left apart it takes up; and
  [ADR 125](0125-super-is-the-desktops-alone.md), for a program that asks
  for every key
- Takes up: findings 1, 2, 3, 5, 8, 9 and 14 of the
  [review of the box that asks](../reviews/2026-12-02-the-box-that-asks-for-a-password.md)

It takes the number 119, which was never used: ADR 120 followed 118.

## Context

The maintainer brought a mock of the box `omorfos-ask` puts up for
polkit, the mock of the box that asks, on the branch `mocks`. Its
[review](../reviews/2026-12-02-the-box-that-asks-for-a-password.md)
found what a box built from it would get wrong, and six questions that
needed the maintainer, decided on 2 December 2026:

- The mock names the program that asked and its version. polkit tells
  the agent neither: it gives the action's message, from a `.policy`
  file root installed, and details, among them the command `pkexec`
  runs. What it says is shown today uncleaned, a sign that turns text
  round passing, and cut after four lines (finding 1).
- Its note says in words that the box is real; a fake can say the same.
  What a user can check is what the box does, and one of those checks,
  that Super does nothing while it is up, a fake passes by asking for
  every key, which ADR 125 gives it at once (finding 2).
- A screen being shared shows the box, and with the eye open, the
  password (finding 3).
- Paste is refused, by ADR 82 and so by ADR 48's box, though what is
  asked for a key is often long and kept in a password manager
  (finding 9; finding 8 of the
  [review for accessibility](../reviews/2026-11-26-accessibility-design-wcag.md#8-a-passphrase-cannot-be-pasted-nor-anything-looked-up-while-it-is-asked)).
- Who is asked is the user at the keyboard, or else the first polkit
  lists, with no choice among several (finding 14).
- The box is a fixed 440 by 216, and the mock's 400 by 400 does not fit
  a screen of 384 units (finding 5).

## Decision

**The box says only what it can know, cleaned and in full; it keeps the
secret out of every picture, tree and clipboard; and it is told from a
fake by what it does, which no program can do.**

- **Who asked.** polkit's message, and under it the `program` detail,
  the command, in the font of fixed width, broken anywhere. Both are
  cleaned of every character of Unicode's categories Cc and Cf, as is
  everything else polkit, PAM or GnuPG supplies, and neither is ever
  cut. Never a program's name or version: nothing tells the agent them,
  and a process names itself.
- **Real or fake.** A note, in `--text-dim`, naming what the user can
  check: everything else is dimmed, and Super does nothing while it is
  up. **Super is never taken by a shortcuts inhibitor:** a program that
  asks for every key is given every key but those with Super, so that
  the check holds against a fake at full screen. No key the desktop
  alone hears, as Ctrl+Alt+Delete is on Windows, is added now.
- **A picture of the screen.** Where the sealed box is, a capture shows
  the dim behind it, as a private window is blank in it (ADR 84). The
  share carries on, and the capture mark still shows over the box on the
  screen, as ADR 48 has it.
- **Paste.** A field that asks for a secret, in the box and on the lock
  screen, takes a paste, its first line only, as the launcher's field
  does. Nothing can ever be copied or cut out of it.
- **Several who may answer.** Where polkit lists more than one, the box
  offers a choice among them, the one at the keyboard first if among
  them. When the person asked is not the user at the keyboard, the name
  is shown so that it cannot be taken for the user's own.
- **A short screen.** The box is laid out as every box that asks is
  (ADR 92), its field in the band, every row as tall as its text. Where
  the screen is too short, the note goes first; if it is still too tall,
  the box scrolls as one. What is asked and the command are never cut.
- **The screen reader.** A field for a secret, told to assistive
  technology, carries no value, the eye open or not: an AT-SPI tree can
  be read by any program on the session's bus.

## Alternatives

- **The program's name and version, as the mock has them.** What the
  user would most like to know, and what cannot be known: a name a
  process gives itself would be a fake's to choose.
- **The message alone, as today.** It hides the command `pkexec` runs,
  which is the one thing of the request the caller cannot dress up.
- **A note saying the box is real.** Words a fake copies word for word.
- **A key only the desktop hears, at every box.** Sound, but one more
  thing to learn before typing a password, and not asked for now; Super
  doing nothing is a check the user can make with the key they know.
- **Super left to a program that asks for every key, as ADR 125 has
  it.** A virtual machine or a remote desktop keeps Super; but a fake at
  full screen keeps it too, and passes the check. Super+Escape already
  takes the keys back, so Super was never quite the program's.
- **The box blank in a capture, or the share stopped while it is up.**
  Blank says less than the dim does of what is on the screen; stopping
  a call's share for a password is more than is needed to keep it.
- **No paste, as ADR 82 had it.** Its reason was copying out, which
  stays refused; pasting in gives nothing away, and refusing it sends a
  long passphrase onto paper (WCAG 3.3.8).
- **Paste whole.** A clipboard's second line would be typed as Enter
  would be: the first line is what the launcher takes too.
- **The box cut where it does not fit,** as today. What is asked, or
  the command, can then be what is cut.

## Consequences

- `omorfos-ask` reads polkit's details, and one cleaning, of Cc and Cf,
  serves polkit, PAM and GnuPG; the pinentry's filter of a key's name
  becomes it. The cleaning is `omorfos_shell::clean`, which the lock
  screen and the task manager (ADR 137) use too.
- The compositor leaves out the sealed surface in every capture, and
  draws the dim in its place.
- A virtual machine or remote desktop given every key no longer has
  Super; a notice already says when every key is given, and says it.
- The box and the lock screen read the clipboard as the launcher does,
  and as ADR 82 says of it, no more than 4096 bytes of it.
- The box's size, field and buttons stop being fixed and public: the
  compositor's tests size its surface and press in it by the layout.
  As built: the box has a layout of its own, `omorfos_ask::Layout`, in
  the order ADR 92's has, rather than `question::lay_out` itself, whose
  rows are of fixed height and which has no place for the command, the
  label beside the button that switches, the line under the field or
  the hint at the foot. The box always asks the compositor for its
  whole height, its note with it, and what the compositor answers,
  which is no more than the screen has room for, is what it is laid out
  against: so it learns of a screen that has grown as well as of one too
  short. Its width is learnt the same way: where the compositor answers
  with less than the box and the room it shakes in, the box is as much
  narrower and what it says is wrapped to that, so that a screen
  narrower than the box, as 1366 pixels at a scale of four, cuts
  nothing across. Each part is as large as the largest of the states it
  is drawn in, as a theme may write a focused field or a dim button
  larger. Scrolled, it starts at its top, where what is asked is, and
  goes to the field, and the line under it, at the first key typed and
  when what was typed was not right; a screen made shorter keeps what
  the keyboard is on in sight if it was; and a place past either end of
  its window is on no button. The bar and the shade are drawn as the
  theme's `dialog.about > list > scrollbar` and `shade` say, there
  being no parts of the box's own for them, the bar held to the box's
  padding however wide the theme has it.
  The note goes for the screen's sake alone: whether it does is decided
  from the box laid out without the command, so that a command long
  enough to make the box scroll, which is the caller's to choose, does
  not take the note with it. This is the first of three answers to a
  long command, taken for now; the others, open on the roadmap, are to
  keep what the box says it is and what is asked at the top and scroll
  the command alone, and to draw a space in the command as a sign.
- The note is a new line of words in `ask.ftl`, translated as every
  message is (ADR 79).
- When AccessKit reaches the sealed prompt, a field for a secret is
  told as one, with no value.

## Risks

- A user who never reads the note learns nothing from it; the dim and a
  dead Super are still what a fake cannot do.
- A program's pasted text is typed into the secret: whatever the user
  last copied, if they paste by mistake. It goes nowhere but the box.
- A message of polkit's that is very long makes the box scroll: it is
  root's, from a `.policy` file, and shown whole on purpose.
- The command is not root's but the caller's: `pkexec` sends the path it
  was given whole, as long as a path may be, and any program may run
  `pkexec` on one of its choosing. A long one makes the box scroll, and
  at the first key typed what the box says it is and what polkit asks
  leave its window, rows of the caller's path over the field in their
  place. The note stays in the box then, and the dim and a dead Super
  are what they were; but what is over the field is the caller's words.

## How it is shown, once built

- A message with U+202E and a path of 600 characters: every character
  of the path is drawn, and no format character.
- A client holding a shortcuts inhibitor, at full screen, presses Super:
  the launcher opens.
- A capture client given the screen, the box up and its eye open: the
  captured frame has none of the box's pixels.
- Two lines on the clipboard, the box up, a paste: the field holds as
  many dots as the first line has characters; the same on the lock
  screen; a copy in the field puts nothing on the clipboard.
- polkit lists two administrators, the user at the keyboard the second:
  the box asks the user, and offers the other.
- At 22pt on a screen 384 tall: the box is wholly on the screen, and no
  line of what is asked or of the command is cut.

## Addendum, 5 December 2026: the eye is shut for each try and each person

The eye, opened to see what was typed, stayed open after Switch user and
after a wrong password: only a box taken down shut it (#348). The person
picked next types their own password in the clear without having chosen
to, and so does a user trying again, perhaps with someone now beside
them. **Whenever what is typed is asked for afresh, the eye is shut**, as
the field is emptied: for another person, after a wrong try, and for each
new request. While one try is being checked, or PAM asks something more
of the same try, the eye stays as it is.
