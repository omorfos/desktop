# The mock of the clipboard's history

A review of 4 December 2026, of a mock the maintainer brought of a
history of what was copied, before any of it is built: a page of HTML,
kept on the branch `mocks` under `clipboard/`, outside this tree, with
two pictures of it, one of the keyboard in its search and one of the
pointer on "Forget". It is a popover titled "Clipboard" with a ×; a
search, "secrets by label only"; "8 items"; sections headed CURRENT,
KEPT and TODAY in capitals; rows, each with a sign or a small picture, a
title, "time · source" and what was copied in the font of fixed width,
and four buttons of its own, copy, keep, reveal and forget; a secret,
"Bank password", with a yellow "password" tag and "10 min left"; a cyan
bar at the left of what is kept; a foot, "↑↓ move · ⏎ copy · Del
forget", and "Forget all", which arms itself for 4 seconds; and a toast
that offers undo for 5. It asks what of the mock omorfos already has,
what is decided already, what it would make less safe or harder to use,
and what of it should be taken up.

The mock is an influence and an inspiration, not the way, as the mocks
before it were
([the mocks of 1 December](2026-12-01-the-mocks-and-the-components-proposal.md),
[the notifications and quick settings](2026-12-02-notifications-and-quick-settings.md)):
it gives a rough idea of how the history could look, and what is built
from it is to be better, made as omorfos needs it. So the findings below
are not faults of the mock to be mended in it, but what a history made
from it is to answer: where a finding says "the mock does", read "a
history built as drawn would".

Each finding is written so that it can be taken up on its own: where it
is, how it was shown, what to change, and the test to write first where
there is code to test. Nothing was built, run or heard through a screen
reader, and nothing in the repository was changed by the review. The
maintainer decided six questions it raised the same day;
[ADR 132](../adr/0132-the-clipboards-history.md) records them, and the
findings they settle say so.

## What was asked, and of whom

Two reviewers, at once, each read-only:

- **Components**
  ([`.agents/agents/review-components.md`](../../.agents/agents/review-components.md)),
  for how the mock fits what is built, decided and planned: what exists
  of a history, what an ADR has settled of it, what the roadmap has, and
  what parts would be made twice.
- **Experience**
  ([`.agents/agents/review-experience.md`](../../.agents/agents/review-experience.md)),
  for safety as the user sees it and accessibility, WCAG 2.2 at AA as
  DESIGN.md reads it: what a history keeps and shows of secrets, who can
  read it, what a screen shared shows of it, contrast in both schemes,
  the keyboard and the screen reader. Contrast was computed from the
  mock's own colours over its glass.

Already known, and not found again: the open findings of the earlier
reviews in this folder, among them findings 1, 2, 18 and 21 of the
[review of the notifications and quick settings](2026-12-02-notifications-and-quick-settings.md),
of the light scheme, the faint colour, the parts not yet built and text
under 9pt, which this one meets again in a new place; and the roadmap's
open items.

Every place in the code and the documents the findings name was checked
against `main` at `79571e56` before it was written here, and corrected
where it had moved. Three things the reviewers said were found to be
otherwise, and are written here as they are: the launcher's own foot
already draws several keys, where the reviewers had it hold one; the
roles a program is started with fill the byte that carries them; and
the socket knows its peers by their user alone.

## In short

Little of the mock is built, and much of it is decided.
`omorfos-clipboard` keeps what was copied last, not a history
([ADR 42](../adr/0042-keeping-the-clipboard.md)), and empties the
clipboard `clipboard.forget` seconds after it
(`crates/omorfos-clipboard/src/lib.rs:262`).
[ADR 109](../adr/0109-the-launcher-is-spotlights-with-modes-and-providers.md)
§4 makes the history a mode of the launcher, read over omorfos's socket
by the launcher alone, text first, bounded, in memory only, and never
what a password manager marks as secret. The launcher has the mode's
name (`crates/omorfos-config/src/general.rs:487`) and shows no mode
whose source is missing.

Five findings are high. The mock keeps secrets and reveals them (1),
which ADRs 42 and 109 forbid. It is a popover of the bar (2), a second
reader of the history where ADR 109 has one. It shows a source no one
can know without leaking what ran (3). Nothing yet lets the launcher
alone read the history, and the launcher's own request to copy cannot
put an entry back (4). And the history would be read by everyone in a
call while the screen is shared (5).

The rest is medium and low: the rows and the keyboard (6); forgetting,
Forget all and undo (7); the countdown (8); thumbnails of untrusted
pictures (9); the label against what is pasted (10); the lock (11); the
screen reader (12); what kept means and how it is shown (13); the foot
(14); colours (15); and capitals, the ×, the font of fixed width,
targets, the count and the light scheme (16 to 19).

## Findings

### 1. The mock keeps secrets, and reveals them

Rank: high. Shown: by reading. Decided by
[ADR 132](../adr/0132-the-clipboards-history.md), the same day.

The mock lists "Bank password" with a "password" tag, a reveal button,
"10 min left", and a search that finds "secrets by label only". The
keeper does not so much as read what a password manager copies: a copy
offered as `x-kde-passwordManagerHint` is left with the program that
copied it (`crates/omorfos-clipboard/src/lib.rs:206`, the form named at
`:67`), and a test holds it to that
(`crates/omorfos/tests/integration/keeper.rs:180`,
`what_a_password_manager_copies_is_not_kept`, which asserts that the
copy is "not even read"). ADR 42 says a secret is not kept, and ADR 109
§4 that the history never holds one. A history with secrets in it would
be the one place in the session where every password copied that day
is written down, for whatever reads the history.

A password copied from where nothing marks it is ordinary text to the
keeper, and `clipboard.forget` is what empties it.

To change: no secret in the history, as now none is kept; no tag,
reveal or countdown on a secret; the search finds what it finds by its
text. Test first, in the keeper's tests: after a copy marked secret and
three ordinary copies, the history lists the three and nothing of the
secret.

### 2. A popover of the bar would be a second reader of the history

Rank: high. Shown: by reading. Decided by
[ADR 132](../adr/0132-the-clipboards-history.md), the same day: a mode
of the launcher, as ADR 109 has it.

The mock draws the history as a popover, with a title and a × of its
own. ADR 109 §4 makes it a mode of the launcher, the one program that
may read it. Drawn by the bar, the bar would read it too: the program
ADR 35 plans to speak to NetworkManager and to the system tray's
watcher, so the one most exposed to the rest of the system, and one the
user may replace with one of their own.

To change: the history is the launcher's mode, reached by its digit; a
sign in the bar, if there is one, opens the launcher in that mode, and
holds no list of its own.

### 3. Who copied cannot be known without leaking what ran

Rank: high. Shown: by reading. Decided by
[ADR 132](../adr/0132-the-clipboards-history.md), the same day: no
source line.

The mock writes "time · source" under each row, as "Password vault,
Firefox". `ext-data-control-v1`, by which the keeper reads every copy,
says nothing of who copied; only the compositor knows the client whose
source it is. Given out, a window's title says what was open, and "the
source" of a copy is a history of what ran and what was looked at, kept
beside the copies.

To change: no source line. Should one ever be wanted, it is told by the
compositor, by the `Name` of the program's desktop entry as ADR 114
names programs ([ADR 114](../adr/0114-who-is-capturing-is-said-and-can-be-stopped.md),
"Named as installed"), never a window's title, and nothing for a private
window's copy.

### 4. Nothing yet lets the launcher alone read the history, nor put an entry back

Rank: high. Shown: by reading.

ADR 109 §4 has the history asked for over omorfos's socket by the
launcher alone, "which the compositor gives the right to when it starts
it, as it gives `clipboard`". Three things stand in the way today:

- **The socket knows its peers by their user alone.** A peer is let in
  if it is the user's (`crates/omorfos/src/ipc.rs:179-183`, `same_user`,
  from `socket_peercred` at `:160`); every program of the user's may ask
  what any other may. Nothing on the socket says that a peer is the
  launcher.
- **The roles fill their byte.** A role is a bit of the byte the relay
  carries (`crates/omorfos-ipc/src/relay.rs:56-77`): seven roles and the
  mark of the user's own take all eight bits, and the byte is what the
  next compositor reads back (ADR 61). A role for the history is not a
  bit to be added.
- **The keeper does not speak the socket**, only Wayland
  (`crates/omorfos-clipboard/src/lib.rs`), so nothing yet carries a
  request to it or its answer back.

And the launcher's request to copy, `copy` (ADR 82), takes text of at
most 4096 bytes (`crates/omorfos/src/ipc.rs:505`), makes the compositor
the owner of what it copies, and drops every other form: an entry put
back that way would lose its rich text and anything longer.

To change: a right to the history given as roles are given, by a
connection the compositor made as it started the launcher, never by a
name, a user or a process's number (`crates/omorfos/src/roles.rs:1-6`);
and one request, answered by the keeper, for listing, putting an entry
back, forgetting one, forgetting all, and keeping and unkeeping one,
the keeper putting an entry back itself, in every form it holds. Tests
first: a peer of the socket that is not the launcher asks for the list
and is refused; the launcher puts the third entry back and a paste gives
its bytes, in each of its forms.

### 5. The history would be read by everyone in a call

Rank: high. Shown: by reading. Decided by
[ADR 132](../adr/0132-the-clipboards-history.md), the same day.

The mock says nothing of a screen being shared. While it is, whatever
the launcher shows of the history is in the picture: every line copied
that session, to everyone watching. ADR 84 has a private window blank in
any picture of the screen, and ADR 129 the centre's text kept from it.

To change: while the launcher shows anything of the history, its
surface is blank in any picture of the screen, as a private window is,
and shown whole on the screen. Test first: a screen captured while the
history is shown, with a known line in it, has no ink of that line in
the picture, and the screen has.

### 6. The rows hold buttons of their own, and the keyboard walks them badly

Rank: medium. Shown: by reading. Decided by
[ADR 132](../adr/0132-the-clipboards-history.md), the same day.

Each row in the mock holds buttons of its own, copy, keep and forget,
and reveal as well on a secret's row, each a stop of Tab; the rows
themselves are not buttons, and which is lit is a class alone; Down from
the search does not go into the list; Enter and Del act on the lit row
even while another button has the keyboard; and nothing gives the
keyboard back where it was. DESIGN.md has a list's row a button, the
whole of it, holding no button of its own (`docs/DESIGN.md:374-377`), a
list one stop of Tab walked by the arrows (`:290`), and the launcher's
results walked so already, Down from the field going into them.

To change: the row is the button; Enter copies the lit entry; Del
forgets it; a key keeps it; a menu on the row, by the pointer's second
button or the menu key, holds the same three. Down from the field goes
into the list. Test first: one press of Tab from the field reaches the
list; Down twice and Del forget the second row and nothing else.

### 7. Forget all arms itself, and undo is in a toast

Rank: medium. Shown: by reading. Decided by
[ADR 132](../adr/0132-the-clipboards-history.md), the same day.

"Forget all" in the mock arms itself for 4 seconds, so that a second
press clears everything, with nothing between the two presses to stop a
double click, and nothing for the keyboard to refuse with. Undo is in a
toast that goes after 5 seconds and cannot be reached by the keyboard.
omorfos asks before what cannot be undone by a box that asks, the
keyboard on refusing
([ADR 88](../adr/0088-restart-and-shut-down-ask-first.md),
[ADR 111](../adr/0111-a-question-is-answered-by-what-was-meant-for-it.md),
`omorfos_ui::question`).

And what Forget all empties matters: in KDE, "Clear History" left a
secret that was still the current clip, as it had never been in the
history (KDE's bug 516403).

To change: Del forgets one entry at once, with no toast; Forget all asks
first through `omorfos_ui::question`, the keyboard on Cancel, and
empties the current clipboard as well, whoever's it is, secret or not.
Test first: with a secret the current clip, Forget all answered leaves
nothing to paste.

### 8. "10 min left" is a countdown, in colour alone

Rank: medium. Shown: by reading. Decided by
[ADR 132](../adr/0132-the-clipboards-history.md), the same day.

The mock shows "10 min left" in the warning colour, which does not tick
and is not the keeper's model: the keeper does not count down to
anything of a secret's, which it never holds, and `clipboard.forget`
empties the clipboard at a time, after the last copy. A count that did
tick would be drawn again and said again for nothing, as ADR 129 found
of Do not disturb.

To change: on the current entry, where `clipboard.forget` is set,
"Emptied at 10:26", the time in mono, never ticking; nothing where it is
0.

### 9. Thumbnails would decode untrusted pictures

Rank: medium. Shown: by reading. Decided by
[ADR 132](../adr/0132-the-clipboards-history.md), the same day: text
first, thumbnails later.

The mock draws a small picture of what was copied. What is copied is any
program's, up to 64 MiB of it (ADR 42), and a picture's decoder is where
untrusted bytes are most often turned into a fault. ADR 109 §4 has text
first.

To change: text first. Thumbnails later, decoded outside the compositor,
in the program that shows them, with limits on the picture's size and
the memory decoding may take, the size read from a header checked first;
a picture that fails is shown as its kind's sign and words; and, as all
of the history, blank in a shared picture.

### 10. The label is not what is pasted, and says not what it leaves out

Rank: medium. Shown: by reading. Decided by
[ADR 132](../adr/0132-the-clipboards-history.md), the same day.

The mock gives each entry a title, which nothing could have given it,
and shows its content cut to a line. What is pasted is all of it: lines
the row does not show, and characters that show nothing, or turn text
round, which can make a line look like another.

To change: the label is the first line, cleaned of every character of
Unicode's categories Cc and Cf, as
[ADR 119](../adr/0119-what-the-box-that-asks-for-a-secret-says.md)
cleans what it shows; and the row says what was taken out and how many
lines there are, "3 lines", "holds hidden characters", never cutting the
label without saying so. Test first: a copy of two lines, the first with
a character that turns text round, is listed by its first line without
it, with "2 lines" and "holds hidden characters".

### 11. Nothing says what the history does while the session is locked

Rank: medium. Shown: by reading. Decided by
[ADR 132](../adr/0132-the-clipboards-history.md), the same day.

To change: nothing of the history is listed while the session is locked,
whoever asks. Test first: the list asked for while locked is refused.

### 12. A screen reader is told of the whole list

Rank: medium. Shown: by reading. Decided by
[ADR 132](../adr/0132-the-clipboards-history.md), the same day.

What is told to assistive technology can be read by any program on the
session's bus
([ADR 119](../adr/0119-what-the-box-that-asks-for-a-secret-says.md),
"The screen reader"): a history told whole is a history any of them
reads.

To change: the screen reader is told the lit row alone, as the keyboard
comes to it, and the count; never the whole list at once.

### 13. Kept is a cyan bar, and what it keeps for is not said

Rank: medium. Shown: by reading. Decided by
[ADR 132](../adr/0132-the-clipboards-history.md), the same day.

The mock marks what is kept by a bar of the accent at the row's left.
ADR 123 turned from that bar for the lit row
([ADR 123](../adr/0123-the-launcher-and-the-cards-drawn-anew.md),
its alternatives): beside the lit row's ring and tint it reads as lit.
And the mock does not say what keeping does: against the limit of
entries, against `clipboard.forget`, and across a logout.

To change: "Kept" in words at the row's right, in `--text-dim`; kept
entries outliving the limit and `clipboard.forget` until the session
ends, and the history saying so.

### 14. The foot's legend and its keys

Rank: medium. Shown: by reading.

The mock's foot, "↑↓ move · ⏎ copy · Del forget", draws its keys as
characters. The launcher already draws a line of several keys at its
foot, each drawn as a key, which changes with what the keyboard is on
(`crates/omorfos-launcher/src/picker.rs:855`, `legend`); the cards'
legend in `omorfos-ui` holds one key, Escape
(`crates/omorfos-ui/src/legend.rs:1-13`). The history adds Del and the
key that keeps, and the cards and the launcher draw the same line in two
ways.

To change: one legend of several keys in `omorfos-ui`, which the
launcher's moves to and the cards take up, before the history's foot is
drawn with it.

### 15. Captions in the faint colour, and the light scheme's colours

Rank: medium. Shown: by computing. With findings 1 and 2 of the
[review of the notifications and quick settings](2026-12-02-notifications-and-quick-settings.md#1-the-light-scheme-keeps-the-dark-schemes-accent-red-and-green).

The mock writes its times and sizes in `--text-faint`, at 2.45 to 4.1 to
1 over its glass, and keeps the dark scheme's accent, warning and red in
the light one, at 1.28 to 2.98 to 1. DESIGN.md's light values pass
(`docs/DESIGN.md:120-137`).

To change: captions in `--text-dim`, at the caption's 9pt; every colour
from the theme. Test: each new part named in the theme's test of
contrast (`crates/omorfos-config/src/theme.rs:2787`, `meets_contrast`),
in both schemes.

### 16. Headings in capitals, a ×, and prose in the font of fixed width

Rank: low. Shown: by reading. With
[ADR 129](../adr/0129-quick-settings-and-the-notification-centre.md).

The mock heads its sections CURRENT, KEPT and TODAY; DESIGN.md sets
nothing in capitals (`docs/DESIGN.md:62`), and a heading over a part of
a list is a caption, in sentence case (`:310-312`). It has a × and a
title at 13px, where the launcher has neither. And it writes what was
copied in JetBrains Mono, which is for code, figures in columns and a
key drawn as a key (`:43`).

To change: "Kept", "Today"; no ×; labels in Inter, and only sizes and
times in mono.

### 17. The lit row

Rank: low. Shown: by reading.

The mock lights a row by the ground of a row under the pointer and a
border of 1 pixel of the accent: the same ground as the pointer's, and
a border thinner than the ring. DESIGN.md has the lit row of a list the
accent's tint with a ring of 2 pixels of the accent inside its edge
(`docs/DESIGN.md:283-288`), which the launcher draws already.

To change: as the launcher's lit row.

### 18. Targets, sizes and lines that never wrap

Rank: low. Shown: by measuring the mock. With finding 21 of the
[review of the notifications and quick settings](2026-12-02-notifications-and-quick-settings.md#21-text-under-9pt-and-boxes-of-fixed-size).

The mock's buttons are exactly 24, with nothing to spare, its captions
are under 9pt, and its rows never wrap, so that at twice the text size
they run out of the popover. To change: no buttons in rows (finding 6);
sizes from DESIGN.md's five; rows that wrap.

### 19. Two counts, one of them not following the search

Rank: low. Shown: by reading.

The mock counts twice: "8 items" in its head, which stays whatever is
typed, and "N found" over the list while something is typed, which
follows it. To change: one count, of what is shown, in mono at the
right of the heading, said to a screen reader.

## Looked at and sound

- A search, with the keyboard in it as the history opens.
- Escape taking away what is typed first, then closing.
- Sections by time, with what is kept at the top.
- An empty history, and nothing found, said in words.
- Signs beside words, never alone.
- `aria-pressed` on keeping, which a row with a state carries over.
- `reduce_motion` and reduced transparency followed.
- Sizes and times in mono.
- Enter copying again what is lit.
- The name "Forget" with the entry's label, for the screen reader.

## Not looked at

- The mock in a browser at 200% or 400%, in a real screen reader, or
  right to left.
- Which password managers on Linux mark what they copy: KeePassXC and
  KWallet are said to, Bitwarden is said not to, and none was run.
- How thumbnails would be decoded, and with what: left until they are
  taken up.
- The memory a history of 50 entries takes in practice, which is
  measured when it is built.

## What others do

Checked on 4 December 2026, as what others found, not as what omorfos
must do:

- **KDE's Klipper** has not put a copy marked
  `x-kde-passwordManagerHint: secret` in its history since 2018;
  KeePassXC and KWallet mark what they copy. Its bug 516403 was "Clear
  History" leaving a secret that was the current clip, never having been
  in the history, which finding 7 takes up.
- **macOS**, in Tahoe's Spotlight, keeps a history of the clipboard that
  leaves out what is marked `org.nspasteboard.ConcealedType`, as Apple's
  Passwords and the password managers that follow the convention mark
  it. Its first release showed the history whole while the screen was
  recorded, which finding 5 takes up.
- **GNOME** has no history of its own; extensions such as Clipboard
  Indicator give one. Nothing was found of what they do with a secret.
