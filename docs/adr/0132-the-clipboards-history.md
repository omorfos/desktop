# 132. The clipboard's history: the launcher's, never secrets, kept for the session

- Status: proposed
- Date: 2026-12-04
- Would amend: [ADR 109](0109-the-launcher-is-spotlights-with-modes-and-providers.md)
  §4, the clipboard's history as a source, for what is kept, for how
  long, how it is shown and who may ask for it; and
  [ADR 42](0042-keeping-the-clipboard.md), for the keeper's history, a
  private window's copies, and the clipboard emptied by Forget all
- Takes up: findings 1 to 14 of the
  [review of the clipboard's history](../reviews/2026-12-04-the-clipboards-history.md),
  and 15 to 19 as the look, and the maintainer's six decisions of 4
  December 2026

## Context

ADR 109 §4 made the clipboard's history a mode of the launcher: what
`omorfos-clipboard` has kept, asked for over omorfos's socket by the
launcher alone, text first, a bounded number of entries, in memory only,
never what a password manager marks as secret, forgotten as
`clipboard.forget` says, and an entry picked put on the clipboard for the
user to paste. None of it is built: the keeper holds what was copied
last (ADR 42), and nothing more.

The maintainer brought a mock of a history, and its
[review](../reviews/2026-12-04-the-clipboards-history.md) found what a
history built from it would get wrong and what ADR 109 left open:

- The mock keeps secrets, tags them, reveals them and counts down to
  them, where ADRs 42 and 109 keep none (finding 1).
- It is a popover of the bar, a second reader of the history (finding
  2), and it shows who copied, which only the compositor knows and which
  says what ran (finding 3).
- Nothing gives the launcher alone the right ADR 109 promises: the
  socket knows its peers by their user, the roles fill the byte the
  relay carries them in, the keeper does not speak the socket, and the
  launcher's `copy` (ADR 82) takes 4096 bytes of text and no other form
  (finding 4).
- The history would be in the picture of a screen shared (finding 5),
  told whole to a screen reader (finding 12), and shown while locked
  (finding 11).
- Its rows hold buttons of their own, Forget all arms itself, undo is
  in a toast, and kept is a bar of the accent that says nothing of what
  keeping does (findings 6, 7 and 13).
- A countdown, thumbnails of untrusted pictures, and a label that is
  not what is pasted (findings 8, 9 and 10).

What others do with secrets bore on it. KDE's Klipper has left out of
its history, since 2018, what is marked `x-kde-passwordManagerHint:
secret`, and its bug 516403 was "Clear History" leaving a secret that
was still the current clip, never having been in the history. macOS
leaves out of Spotlight's history what is marked
`org.nspasteboard.ConcealedType`, and its first release showed the
history whole while the screen was recorded.

## Decision

The six questions below the mock raised were decided by the maintainer
on 4 December 2026: where the history is, that it never holds a secret
and that Forget all empties the clipboard too, that entries can be kept
for the session, how its rows are used and forgotten, that a private
window's copies stay out of it, and what it holds and when it is shown.
They stand. The rest of how it is built is proposed, and what is open
of it is listed under "Open, to be settled when it is built", as the
maintainer asked on the same day that it wait for the work itself.

**The history is the launcher's, a mode as ADR 109 has it, kept by
`omorfos-clipboard` in memory for the session, and never holds a
secret.**

### Where

**A mode of the launcher, and nowhere else.** The launcher alone reads
the history. A sign in the bar, if there is one, opens the launcher in
that mode; nothing holds a second list. With `launcher.clipboard: false`
there is no mode, and the keeper keeps no history.

### What is never in it

- **A secret.** What a password manager copies, marked
  `x-kde-passwordManagerHint`, is neither read nor kept, as now
  (ADR 42), and so is never in the history: as KDE's Klipper and macOS
  leave out what is marked so. Nothing of a secret is shown, tagged,
  revealed or counted down to. A password copied from where nothing
  marks it is ordinary text, which `clipboard.forget` is for.
- **A private window's copy.** What is copied from a window a rule makes
  private (ADRs 38 and 84) is the current clip, kept by the keeper as
  any copy is, so that it can be pasted after the window closes; it
  never enters the history. The compositor tells the keeper, as only it
  knows whose a copy is: the shape is the builder's, a form the
  compositor adds to what it offers the keeper being one. A program that
  offers that form itself keeps its own copy out of the history, which
  costs nothing.
- **What is only selected**, for the middle button, as now.
- **Who copied.** No source line: `ext-data-control-v1` does not say,
  and a window's title says what was open.

### What is kept, and for how long

- **Text first.** An entry is a copy that has a text form, kept in
  every form it came in, so that put back it pastes as it was. A copy
  with no text form is the current clip as now; pictures enter the
  history once thumbnails do.
- **At most 50 entries**, and a cap on the memory they take together,
  set when built and said in the guide. Past either, the oldest entry
  not kept goes first, and the history says that the oldest go as new
  ones come.
- **`clipboard.forget`** forgets an entry not kept when it is due, as it
  empties the clipboard; with it at 0, entries stay until the limit or
  the session's end takes them.
- **Kept entries** outlive the limit and `clipboard.forget`, until the
  session ends. The history says that they last for the session.
- **In memory, never on disk**, kept or not, as the keeper keeps what
  it holds now. The history goes with the keeper: at a logout, and if
  it is started again after a crash.

### How it is shown

- **The row is the button**, the whole of it, as DESIGN.md has a list's
  row, holding no button of its own: its sign, its label, and at its
  right "Kept" in words where it is kept, in `--text-dim`, never a bar
  of the accent (ADR 123). The lit row is the accent's tint and its
  ring, as the launcher's are.
- **The label is the first line**, cleaned of every character of
  Unicode's categories Cc and Cf, as ADR 119 cleans what it shows; and
  the row says what was taken out and how many lines there are, "3
  lines", "holds hidden characters", so that a label never stands for
  more than it shows without saying so.
- **No × to close it**, as the launcher has none, and **rows that wrap**
  at a larger text, never running out of the launcher.
- **Sections by time**, "Kept" first, then "Today" and earlier, their
  headings captions in sentence case; one count of what is shown, in
  mono.
- **The current clip**, where the keeper has set a time to empty it
  (`clipboard.forget` set, and the clip one the keeper kept), says when
  it is emptied, "Emptied at 10:26", the time in mono, never a count that
  ticks.

### The keys

- **Enter copies** the lit entry: the keeper puts it on the clipboard,
  and the user pastes it (ADR 109).
- **Del forgets** the lit entry at once, with nothing to undo.
- **A key keeps** the lit entry, and unkeeps one kept; which key is
  settled with the launcher's keys when built.
- **A menu on the row**, by the pointer's second button or the menu
  key, holds the same three.
- **Down from the field** goes into the list, which is one stop of Tab,
  walked by the arrows. Escape takes away what is typed, then goes back
  to everything, as in every mode.
- The foot says the keys, drawn as keys, by a legend of several keys
  that `omorfos-ui` holds for the launcher and the cards alike.

### Forget all

**Forget all asks first**, by `omorfos_ui::question`, the keyboard on
Cancel (ADRs 88 and 111), and, answered, **forgets every entry, kept or
not, and empties the clipboard**, whoever's the current clip is, a
secret's or a private window's: what KDE's bug 516403 taught.

### Who may ask, and when

- **One request on omorfos's socket**, of the launcher alone: list the
  entries (their labels and what the row says, never a source nor a
  secret), put one back on the clipboard, forget one, forget all, and
  keep or unkeep one. The compositor carries it to the keeper and its
  answer back; the keeper puts an entry back itself, in every form it
  holds, not through the launcher's `copy`, which takes 4096 bytes of
  text alone (ADR 82).
- **The right is given as roles are**: by a connection the compositor
  made as it started the launcher, never by a name, the user or a
  process's number (ADR 37). Every other peer of the socket is refused.
  How it is carried is the builder's: the byte of roles the relay
  carries is full, so it is not a bit to be added to it.
- **Nothing while locked**: every request of the history is refused,
  whoever asks, while the session is locked, not the list alone.
- **Blank in a shared picture**: while the launcher shows anything of
  the history, in its mode or among the generic mode's sections, its
  surface is blank in any picture of the screen, as a private window is
  (ADR 84), and whole on the screen.
- **The screen reader is told the lit row alone**, as the keyboard comes
  to it, and the count; never the whole list, as what is told to
  assistive technology can be read by any program on the session's bus
  (ADR 119).

### Thumbnails, later

Pictures come into the history after text, as an item of their own,
decoded outside the compositor, in the program that shows them, with
limits on the picture's size and the memory decoding may take, the size
read from a header checked first. One that fails is shown as its kind's
sign and words.

## Open, to be settled when it is built

What follows was raised by the check of this ADR, and is left to the
work itself, as the maintainer asked on 4 December 2026. Each is a
question to answer, with what is known, not a decision.

1. **Kept entries and the cap on memory.** The maintainer had kept
   entries outlive the limit of 50 and `clipboard.forget`, and said
   nothing of the cap on memory. Whether they count towards it, and
   what happens when keeping one more would pass it (refused and said
   so, or the oldest unkept going), is open; a copy may be up to 64 MiB
   (`crates/omorfos-clipboard/src/lib.rs:89-94`, `Limits::default`).
2. **Nothing while locked, for every request.** The roadmap's item says
   the request is refused while locked (`docs/ROADMAP.md`, the
   clipboard's history under the launcher), and this ADR now says
   every request; what the launcher shows if a request is refused
   meanwhile is open.
3. **A copy whose window cannot be told.** The compositor is told of a
   selection's source, not of a window
   (`crates/omorfos/src/handlers.rs:734`, `new_selection`), and what a
   program written for X11 copies is offered again with no window at
   all (`crates/omorfos/src/x11.rs:1127`). Where it cannot say whether a
   copy is a private window's, keeping it out of the history, failing
   closed, is the likely answer.
4. **Labels within the socket's messages.** A message on omorfos's
   socket is at most 64 KiB (`crates/omorfos-ipc/src/message.rs:13`,
   `MAX_MESSAGE`; read so at `crates/omorfos-ipc/src/client.rs:119`),
   where a copy may be 64 MiB: the list says each entry's label bounded,
   and that it was cut, and how the list of 50 fits, or is sent in
   parts, is open.
5. **Core dumps, and never on disk.** What the keeper holds for the
   session would be written to disk by a core dump of it after a crash.
   Whether the keeper is kept out of core dumps, so that "never on
   disk" holds then too, is open.
6. **No ×, and rows that wrap.** Above, and in the roadmap's item for
   the mode
   ([finding 18 of the review](../reviews/2026-12-04-the-clipboards-history.md#18-targets-sizes-and-lines-that-never-wrap)):
   how a row of two lines and its column at the right are laid out at
   twice the text is settled with the list's row.
7. **"Emptied at", only where something is to empty it.** The keeper
   sets a time to empty the clipboard only for a copy it has itself
   kept, as it puts it on the clipboard
   (`crates/omorfos-clipboard/src/lib.rs:215-229`), counted from then
   (`:245-247`): not for a secret, which it never reads, nor where
   `clipboard.forget` is 0. The time is shown only where one is set;
   how the launcher learns it is part of the request.

## Consequences

- `omorfos-clipboard` holds up to 50 entries and those kept, in
  memory, beside the copy it holds now; it speaks omorfos's socket, or
  is spoken to through the compositor, for the first time.
- The compositor learns to tell the keeper of a private window's copy,
  to carry the history's request, and to give the launcher the right to
  it.
- More of what was copied stays in the session than does today: what is
  kept, until the session ends. The guide says so, and how to turn the
  history off.
- Forget all empties the clipboard, so that what was about to be pasted
  is gone too.
- The history goes at a logout and with a crash of the keeper, kept
  entries too.
- A copy from a program that marks nothing secret, as Bitwarden is said
  not to on Linux, is ordinary text in the history until
  `clipboard.forget` forgets it, or the user does.
- New keys of the launcher, new messages to translate, and the list's
  row and the legend of several keys built in `omorfos-ui` before the
  mode.

## Risks

- A password manager that marks nothing leaves its passwords in the
  history; `clipboard.forget` and Del are the user's answer, and the
  guide says so.
- A private window's copy is known by what the compositor knows when it
  is copied; a window made private by a rule after it copied has its
  copy in the history already. Forgetting such copies when the rule
  begins to match is for the builder to weigh.
- The cap on memory may push out entries the user wanted; keeping is the
  answer, and kept entries count towards no limit.
- What is kept for the session is in the keeper's memory until logout,
  where a crash's core dump could hold it (open, 5).

## Alternatives

- **The bar's popover, as the mock draws it.** One click from the bar,
  but a second reader of the history, in the program most exposed to
  the rest of the system (ADR 35).
- **The keeper's own popover.** The keeper the only reader, with no
  request at all; but it has no window today, and would draw a second
  list, a search and keys of its own beside the launcher's, which ADR
  109 made the one place things are found.
- **Secrets kept, masked**, shown as dots and revealed on asking. Every
  password copied that day in one place, for whatever reads the history
  or the screen; KDE and macOS leave them out.
- **The history on disk**, to outlive a logout. A file of everything
  copied, read by anything of the user's and left behind on the disk,
  for what is pinned in memory already for the session.
- **Undo in place of asking**, a toast after Forget all. It goes by
  itself, which the keyboard cannot reach in time (ADR 112), and a
  question is what omorfos asks before what cannot be undone.
- **A countdown to the clipboard being emptied.** Something that changes
  by itself every second, for nothing the time it is emptied at does
  not say.
