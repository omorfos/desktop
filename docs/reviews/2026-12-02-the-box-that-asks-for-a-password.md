# The mock of the box that asks for a password

A review of 2 December 2026, of a mock the maintainer brought of the box
that asks for the administrator's password, the sealed prompt
`omorfos-ask` puts up for polkit (ADR 48), before any of it is built: a
page of HTML and two screenshots of it, at rest and with its field
focused, kept on the branch `mocks` under `password-prompt/`, outside
this tree. It asks what of the mock omorfos already has, what it would
change, what it would make less safe or harder to use, and what of it
should be taken up.

The mock is an influence and an inspiration, not the way, as the mocks
of the day before were
([their review](2026-12-01-the-mocks-and-the-components-proposal.md)):
it gives a rough idea of how the box could look, and what is built from
it is to be better, made as omorfos needs it. So the findings below are
not faults of the mock to be mended in it, but what a box made from it
is to answer: where a finding says "the mock does", read "a box built as
drawn would".

Each finding is written so that it can be taken up on its own: where it
is, how it was shown, what to change, and the test to write first where
there is code to test. Nothing was built or heard through a screen
reader, and nothing in the repository was changed by the review. The
maintainer decided six questions it raised the same day, and
[ADR 119](../adr/0119-what-the-box-that-asks-for-a-secret-says.md)
records them; the findings they settle say so.

## What was asked, and of whom

One reviewer, read-only:

- **Experience**
  ([`.agents/agents/review-experience.md`](../../.agents/agents/review-experience.md)),
  for the box's safety as the user sees it and its accessibility, WCAG
  2.2 at AA as DESIGN.md reads it: what it says and whether it can be
  known, whether it can be told from a fake, what a screen being shared
  shows of it, contrast in both schemes, its size at larger text, what
  goes wrong and how it is said, the keyboard, and the screen reader.
  Contrast was computed from the mock's own colours, over `--sealed` at
  95% on the 45% dim, over navy, white and black, the worst of the three
  taken.

Already known, and not found again: the open findings of the earlier
reviews in this folder, among them findings 8, 9 and 10 of the
[review for accessibility](2026-11-26-accessibility-design-wcag.md),
which this one takes further; and the roadmap's open items.

Every place in the code and the documents the findings name was checked
against `main` at `dbeb1448` before it was written here, and corrected
where it had moved.

## In short

Most of the mock is what the box is or is to be: its words, the
keyboard starting in the field, Authenticate the default, Escape giving
up, the eye, the shake stopped under `reduce_motion`, solid under
`reduce_transparency`. What it adds that is worth taking is the command
shown in a font of fixed width, who is asked on a row apart from the
field, Caps Lock said in words under the field, the field ringed 2 px
out, and a note the user can check.

Three findings are high, and are of security: the mock names a program
and its version that nothing tells the agent, and lets what polkit says
through uncleaned and cut (1); its note says the box is real in words a
fake can copy, while a fake can today be given Super and so pass the one
check a user could make (2); and a screen being shared shows the box,
and with the eye open, the password (3). The maintainer decided each
(ADR 119).

The rest is medium and low: text too faint to read in both schemes (4);
a box too tall for a small screen already, which the mock makes taller
(5); an error and Caps Lock that cannot both be said, a lockout of its
own and a reassurance that is not always true (6); what the screen
reader would be told, and that the field must never tell it the secret
(8); paste (9); and smaller things of the ring, the foot and the eye.

## Findings

### 1. The box names who asked by what cannot be known, and shows what polkit says uncleaned and cut

Rank: high. Shown: by reading. Decided by
[ADR 119](../adr/0119-what-the-box-that-asks-for-a-secret-says.md), the
same day.

The mock says the password is "needed to run `/usr/bin/true` as the
super user, for **omorfos 0.1.1**". The agent cannot know the second
half. polkit's `BeginAuthentication` gives the action's id, its message,
taken from a `.policy` file root installed, an icon, details, a cookie
and who may answer; no program's name or version. A process's name can
be changed by the process (`prctl`), and with `pkexec` the subject is
the shell it was run from. What is real is the command: what `pkexec`
runs as root, chosen by the caller, and put into the message through
the `program` and `command_line` details.

Today the agent shows polkit's message alone and drops the details
(`crates/omorfos-ask/src/agent.rs:243`). The message is not cleaned:
it is wrapped to four lines and the rest cut
(`crates/omorfos-ask/src/prompt.rs:251-261`), so a long path can push
"as the super user" past the cut; and a sign that turns text round, as
U+202E, of Unicode's category Cf, passes even the filter the pinentry
puts a key's name through (`crates/omorfos-ask/src/pinentry.rs:314`,
`is_control`, which is Cc alone), so a path can be shown backwards.

To change: show polkit's message, and the `program` detail under it in
the font of fixed width, broken anywhere; never a name or a version;
take what is of Cc and Cf out of everything polkit, PAM or GnuPG
supply; never cut what is asked. Test first: a message with U+202E and
a path of 600 characters: every character of the path is drawn, and no
format character.

### 2. The note that says the box is real can be copied, and a fake can be given Super

Rank: high. Shown: by reading. Decided by
[ADR 119](../adr/0119-what-the-box-that-asks-for-a-secret-says.md), the
same day.

The mock says, under what is asked, that "this box is drawn by the
compositor itself, over everything any program can draw". A fake can
copy that word for word, and the user cannot check it; it is not quite
true either, as `omorfos-ask` draws the box and the compositor the dim
and the seal (ADR 48). What tells the real box from a fake is what it
does: every screen is dimmed, the bar too; the pointer reaches nothing
else; and no binding does anything while it is up
(`crates/omorfos/src/sealed.rs:4-9`).

The last of those can be passed. The compositor offers
`zwp_keyboard_shortcuts_inhibit_manager_v1`
(`crates/omorfos-ipc/src/protocols.rs:265`), and a program that asks for
every key is given them at once, Super among them, until Super+Escape
(`crates/omorfos/src/input.rs:856-879`, `1951-1963`; ADR 125). A fake
at full screen, holding the inhibitor, takes Super and does nothing with
it, as the real box would. A notice says the keys were given, but it
comes when they are asked for, which may be long before. There is no
key the desktop alone hears, as Windows has in Ctrl+Alt+Delete.

To change: a line naming what the user can check, in `--text-dim`; and
Super never taken by an inhibitor, so that the check holds. Test first:
a client holding a shortcuts inhibitor, at full screen, presses Super:
the launcher still opens.

### 3. A screen being shared shows the box, and with the eye open, the password

Rank: high. Shown: by reading. Decided by
[ADR 119](../adr/0119-what-the-box-that-asks-for-a-secret-says.md), the
same day.

ADR 48 has the capture mark still drawn over the prompt, and nothing
leaves the prompt out of what is captured: a window a rule makes private
is drawn blank in pictures of the screen
(`crates/omorfos/src/capture.rs:648-650`; ADR 84), but the overlay the
box is on is drawn as it is. Whoever is sharing a screen in a call shows
who is asked and what for, and, with the eye open, the password.

To change: in captured pictures, the dim where the sealed box is, as a
private window is blank; the share carries on, and the capture mark
still shows. Test first: a capture client given the screen, the box up
and its eye open: the captured frame has none of the box's pixels.

### 4. Much of what the mock writes is too faint to read, in both schemes

Rank: medium. Shown: by computing.

Dark scheme, then light, against what is needed:

| What | Dark | Light | Needs |
|---|---|---|---|
| `--text-faint` text: the note, the foot's hint, "Nothing was typed", "Rest over" | 3.84 to 4.15 | 2.77 to 2.95 | 4.5 |
| The eye, faint on the field | 4.24 | 2.63 | 3 |
| Authenticate's words, its ring, the lock's sign, `#22d3ee` kept in the light | 10.3, 8.9 | 1.77, 1.58 | 4.5, 3 |
| The error, `#f8616d` | 5.29 | 2.80 | 4.5 |
| Caps Lock, `#fde047` | 12.2 | 1.22 | 4.5 |

DESIGN.md's light colours mend the last three: the accent `#0e7490` is
4.95, the text on it 5.26, `--danger` 5.06 and `--warning` 5.47. The
first two are the mock's `--text-faint`, which DESIGN.md keeps for what
is never read.

To change: every word at least `--text-dim`; the eye in the field's text
colour, as today (`crates/omorfos-ask/src/prompt.rs:378`); the light
scheme's colours as DESIGN.md has them. Test: each new part in the
theme's test of contrast.

### 5. The box is too tall for a small screen, and the mock taller still

Rank: medium. Shown: by reading and computing. With finding 10 of the
[review for accessibility](2026-11-26-accessibility-design-wcag.md#10-larger-text-is-cut-and-a-larger-scale-runs-off-the-screen).

The box is 440 by 216 today, its field and buttons at fixed places
(`crates/omorfos-ask/src/prompt.rs:40-58`), and what is asked is cut at
12pt already. The mock is about 400 by 400: on a screen of 1366 by 768
at scale 2, 384 units tall, it does not fit. ADR 92 left the box's
layout apart, to take up `question::lay_out` with its field in the
band, as a change of its own.

To change: take that up, rows as tall as their text. On a short screen
the note goes first; if still too tall, the box scrolls as one; what is
asked and the command are never cut (ADR 119). Test: at 22pt on a
screen 384 tall, the box is wholly on the screen and no line of what is
asked is cut.

### 6. An error and Caps Lock cannot both be said, and the mock invents a lockout

Rank: medium. Shown: by reading. The rest of finding 9 of the
[review for accessibility](2026-11-26-accessibility-design-wcag.md#9-the-lock-screen-does-not-say-why-a-password-failed).

- The mock has one line under the field for one state at a time, with
  no sign: Caps Lock is hidden while an error shows, which is when it
  matters.
- After three misses it rests the box for four seconds and says so. That
  is a time limit (ADR 112), and against ADR 48's "asked for again,
  afresh, until the user gives up".
- "Nothing is locked" is not so where `pam_faillock` counts tries.
- Two typings of a new passphrase that differ are given up on in
  silence today: GnuPG is told nothing was given
  (`crates/omorfos-ask/src/pinentry.rs:239-241`).

What PAM says is already put under the field
(`crates/omorfos-ask/src/lib.rs:529`, `prompt.rs:391`), and a wrong
password writes over it.

To change: the error and Caps Lock under the field at once, each with
its sign, the error in `--danger`; what PAM says shown, not written
over; no lockout of omorfos's own, and no word on whether anything is
locked; "The two were not the same", and asked again. Tests: Caps Lock
on, then a wrong password: both are drawn; two different new
passphrases: the box asks again and says so, and GnuPG is not told it
was cancelled.

### 7. The field's label is the question as PAM asks it

Rank: medium. Shown: by reading.

The mock labels the field "Password" and puts "Password for me" on a
row above it. Today the label is what PAM asks, "Password for" the user
only where PAM asks for a "Password:"
(`crates/omorfos-ask/src/prompt.rs:172`, `label`): PAM may ask for a
code, a PIN or a finger. To change: keep `label`; who is asked on a row
apart, as the mock has it.

### 8. What a screen reader would be told, and that the field must never tell it the secret

Rank: medium. Shown: by reading.

The mock's dialog is labelled by its heading and described by what is
asked; who is asked and the note are not in its description. Its eye has
both a pressed state and a label that changes, so a screen reader says
it twice over. Its errors are said politely as they happen, which is
right (DESIGN.md, "A wrong answer is said until the person acts on it").

Of security: an AT-SPI tree can be read by any client of the session's
bus. A field that tells it its value tells every program the password,
the eye open or not.

To change, when AccessKit reaches the sealed prompt (the roadmap's item
on screen readers): the dialog described by what is asked, who is asked
and the note; the eye either pressed or relabelled, not both; errors
said once, as they happen; and a field for a secret that never carries
its value (ADR 119).

### 9. Paste

Rank: medium. Shown: by reading. Finding 8 of the
[review for accessibility](2026-11-26-accessibility-design-wcag.md#8-a-passphrase-cannot-be-pasted-nor-anything-looked-up-while-it-is-asked),
decided by [ADR 119](../adr/0119-what-the-box-that-asks-for-a-secret-says.md).

Paste is refused in the box (`crates/omorfos-ask/src/prompt.rs:689`)
and on the lock screen (`crates/omorfos-lock/src/screen.rs:892`), as
[ADR 82](../adr/0082-the-compositor-copies-for-the-launcher.md) has it
(`:43-44`). The mock leaves it to the browser. To change: paste taken,
its first line only, in both; nothing copied or cut out. Test first:
text of two lines on the clipboard, the box up, a paste: the field holds
as many dots as the first line has characters.

### 10. The field's ring

Rank: low. Shown: by reading.

The mock rings the focused field 2 px out, as DESIGN.md rings what the
keyboard is on (Focus); the theme only turns the field's border the
accent (`crates/omorfos-config/src/default.css:706`). The eye's ring is
close round it, as it must be inside the field
(`crates/omorfos-ask/src/prompt.rs:379-380`). To change: the field
ringed 2 px out, as the mock has it.

### 11. The keyboard

Rank: low. Shown: by reading.

What the box does today is right, and is kept: a key that types, on a
button, goes back to the field (`crates/omorfos-ask/src/prompt.rs:637`);
Tab goes field, eye, Cancel, Authenticate (`:697`, `:714`); Enter in the
field gives at once, as ADR 111 has for a box with a field, and a click
on Authenticate waits half a second. Escape is ignored while a password
is checked (`:596-603`), which is a question for a slow PAM check, not
settled here.

### 12. The foot's hint is an instruction, and its flash goes by itself

Rank: low. Shown: by reading.

"Touch nothing: nothing else answers until this is settled" tells the
user what to do, where a hint says what a key does; and a click outside
the box flashes it, a change of colour alone that goes by itself. To
change: "Esc cancels", the key drawn as a key, in `--text-dim`, as the
cards' feet are; no flash.

### 13. Sizes, and glass, against DESIGN.md

Rank: low. Shown: by reading.

The mock's text at 11.5 and 12 px is no size of DESIGN.md's. And
DESIGN.md has the box on sealed glass (`docs/DESIGN.md:194`), where the
theme draws `dialog.password` solid in `--surface`
(`crates/omorfos-config/src/default.css:620-627`): one of the two is to
be made to say what the other does.

### 14. Who is asked, and when there are several

Rank: low. Shown: by reading. Decided by
[ADR 119](../adr/0119-what-the-box-that-asks-for-a-secret-says.md).

The mock draws a letter for who is asked. A picture, as `~/.face`, would
mean reading an image a user can write in the sealed program, and is
not wanted. Today the user at the keyboard is asked if polkit lists
them, else the first it lists (`crates/omorfos-ask/src/people.rs`): the
user cannot choose another, and nothing marks that the password asked
for is someone else's. To change: a choice among those polkit lists, the
one at the keyboard first if among them; the name unmistakably someone
else's when it is not the user's.

### 15. The eye

Rank: low. Shown: by reading.

The mock's eye agrees with what is built, which is kept: shut again when
the box goes (`crates/omorfos-ask/src/prompt.rs:960`), and left open
after a wrong try.

## Looked at and sound

- The words, already the box's (`crates/omorfos-i18n/i18n/en/ask.ftl`):
  "Authentication is required", Authenticate, Cancel, "Show the
  password".
- The keyboard starts in the field, Authenticate is the default, Escape
  gives up.
- The shake is stopped under `reduce_motion`
  (`crates/omorfos-ask/src/prompt.rs:945`), and the mock's spinner
  stops too; the box is solid under `reduce_transparency`.
- Targets: the eye 26, the buttons 32.

What to keep of the mock: the command in the font of fixed width,
broken anywhere; who is asked on a row apart from the field's label;
Caps Lock in words under the field; the field's ring 2 px out; a note
the user can check; the spinner that stops under `reduce_motion`.

## Not looked at

- The mock in a browser at 200% or 400%, in a real screen reader, or
  right to left.
- What polkit's own messages say in each language, and how long they
  run.
- The pinentry's box against the mock, beyond the passphrase asked
  twice: it is the same box, in other words.
- Escape while a slow PAM check runs (finding 11), left as a question.
