# The mock of the notifications and the quick settings

A review of 2 December 2026, of a mock the maintainer brought of what
hangs from the bar and what comes to the corner of the screen, before
any of it is built: a page of HTML of eight panels, kept on the branch
`mocks` under `notifications/`, outside this tree. The panels are the
month redrawn; notifications, one of them critical with "Plug in" and
"Dismiss"; a notification centre with Do not disturb for 30 minutes, an
hour or until morning; Sound, with the output, a slider for the volume
and a switch for the microphone, "Allowed for every program that asks";
Display, with the brightness and Night light, "Warmer after sundown ·
appearance.night_light"; Connections, with Wi-Fi, Bluetooth and
Aeroplane mode; and a list each of networks and of Bluetooth devices. It
asks what of the mock omorfos already has, what it would change, what
it would make less safe or harder to use, and what of it should be taken
up.

The mock is an influence and an inspiration, not the way, as the mocks
before it were
([the mocks of 1 December](2026-12-01-the-mocks-and-the-components-proposal.md),
[the box that asks](2026-12-02-the-box-that-asks-for-a-password.md)): it
gives a rough idea of how these parts could look, and what is built from
it is to be better, made as omorfos needs it. So the findings below are
not faults of the mock to be mended in it, but what a part made from it
is to answer: where a finding says "the mock does", read "a part built
as drawn would".

Each finding is written so that it can be taken up on its own: where it
is, how it was shown, what to change, and the test to write first where
there is code to test. Nothing was built, run or heard through a screen
reader, and nothing in the repository was changed by the review. The
maintainer decided ten questions it raised the same day, among them one
it did not, what a screen being shared shows of these parts;
[ADR 129](../adr/0129-quick-settings-and-the-notification-centre.md), [ADR 130](../adr/0130-wi-fi-connections-of-ones-own.md) and
[ADR 131](../adr/0131-bluetooth-paired-only-by-the-users-word.md) record them, and the findings they settle say so.
The calendar's events were put off until a source is chosen.

## What was asked, and of whom

Two reviewers, at once, each read-only:

- **Experience**
  ([`.agents/agents/review-experience.md`](../../.agents/agents/review-experience.md)),
  for safety as the user sees it and accessibility, WCAG 2.2 at AA as
  DESIGN.md reads it: contrast in both schemes, what says a state
  without words, the keyboard and the screen reader, what can be faked,
  and what a program nearby or a network can make the desktop show or
  do. Contrast was computed from the mock's own colours over its glass.
- **Components**
  ([`.agents/agents/review-components.md`](../../.agents/agents/review-components.md)),
  for how the mock fits what is built, decided and planned: for each
  panel, what exists, what an ADR has settled, what the roadmap has, and
  what parts would be made twice.

Already known, and not found again: the open findings of the earlier
reviews in this folder, among them findings 10, 11, 13, 16 and 18 of the
[review for accessibility](2026-11-26-accessibility-design-wcag.md) and
finding 17 of the
[review of the mocks](2026-12-01-the-mocks-and-the-components-proposal.md#17-what-the-dock-and-the-apps-need-is-built-twice-or-held-where-they-cannot-reach-it),
which this one takes further; and the roadmap's open items.

Every place in the code and the documents the findings name was checked
against `main` at `4b68f7ee` before it was written here, and corrected
where it had moved.

## In short

What is built of the mock is little. The month is
(`crates/omorfos-shell/src/month.rs`, opened from the panel's clock,
`crates/omorfos-panel/src/panel.rs:297`), without events. Notifications
are, with a picture, a title, a body, up to three buttons, a critical
state and a level (`crates/omorfos-notifications/src/note.rs:80-112`;
ADRs 23, 29 and 112), but not who sent them nor when. The volume, the
microphone and the brightness are stepped by `omorfos-session`'s
commands (ADR 46), and the radios are read from `/dev/rfkill` and never
written. There is no centre, no Do not disturb, no Bluetooth, and
nothing in the bar for the network or sound.

Eight findings are high. Three are of colour: the light scheme keeps the
dark one's accent and red (1), much that is read is in the faint colour
(2), and a switch that is off cannot be seen (3). Two are of safety: the
microphone's switch promises a permission there is none of (4), and a
Bluetooth device would be paired by a click with no code compared (5).
One is of reach: no notification can be reached by the keyboard by
default, nor by a screen reader at all (6). And two are of fit: Night
light is labelled with a key of the configuration, the wrong one (7),
and the lists of networks and devices break the rules of lists (8).

The rest is medium and low: who sent a notification, and that any
program can look like the system (9); critical notifications through Do
not disturb at no cost (10), and told by colour alone (11); open
networks and their names (12); Escape and focus (13); a countdown that
ticks (14); sliders (15); the heads of popovers (16); mute said by
colour (17); and what the popovers would need that is not there, parts
and services both (18, 19). Then smaller things: targets, sizes and
words, the calendar's events and what the mock leaves out.

## Findings

### 1. The light scheme keeps the dark scheme's accent, red and green

Rank: high. Shown: by computing.

The mock's light scheme draws the accent, `--danger` and `--success` in
their dark values, `#22d3ee`, `#f8616d` and `#a3e635`, on cream: 1.4 to
1.8 to 1, where text needs 4.5 and a sign 3. DESIGN.md's light values,
`#0e7490`, `#c4303a` and `#2f7a35`, pass; it is the mock's own sheet
that does not take them, as in
[finding 18 of the review of the mocks](2026-12-01-the-mocks-and-the-components-proposal.md#18-in-the-apps-light-scheme-red-stays-the-dark-schemes).

To change: every colour from the theme, never from the mock. Test: each
new part in the theme's test of contrast
(`crates/omorfos-config/src/theme.rs:2787`, `meets_contrast`), in both
schemes and with each accent.

### 2. Much that is read is in the faint colour

Rank: high. Shown: by computing. With finding 16 of the
[review for accessibility](2026-11-26-accessibility-design-wcag.md#16-the-faint-colour-is-used-for-text).

The mock writes in `--text-faint`, at 2.3 to 3.3 to 1 over its glass:
the state under each row of the quick settings, "Files · 22:28" over a
notification, the kinds of events, what is said of a network, "remembered",
the devices' battery levels, the letters over the month's columns, the
words of an empty centre, and the × and the chevrons. DESIGN.md keeps
the faint colour for what is never read.

To change: all of these in `--text-dim`. Test: each new part named in
`meets_contrast`, which fails while one of them is under 4.5 to 1.

### 3. A switch that is off cannot be seen

Rank: high. Shown: by computing.

The mock's switch, off, is a track 1.07 to 1.15 to 1 on its glass: it
cannot be told from no switch. On, it differs from off by its colour and
the knob's place. DESIGN.md asks 3 to 1 of anything that says a state
without words, and that colour is never the only sign.

To change: the track off edged in `--border-strong`, 3.8 to 1 and more;
on, the track the accent, the knob at the right, and the row's sign in
the accent too, so that the knob's place is not the only sign. Test
first: in `meets_contrast`, the switch off against the glass at 3 to 1,
and on against off at 3 to 1.

### 4. The microphone's switch promises a permission there is none of

Rank: high. Shown: by reading. Decided by
[ADR 129](../adr/0129-quick-settings-and-the-notification-centre.md), the same day.

The mock's microphone row says "Allowed for every program that asks",
as if a program had to ask. None does. The portal answers Settings,
Screenshot, ScreenCast and Inhibit
(`packaging/omorfos.portal:3`), not the camera's or the microphone's
own; and PipeWire lets any program outside a sandbox, and any Flatpak
given the PulseAudio socket, record without asking. A switch worded as
leave would turn nothing off.

What there is, is a mute: `omorfos-session microphone mute`
(`crates/omorfos-session/src/lib.rs:230`), which toggles the default
source by `wpctl` (`crates/omorfos-session/src/volume.rs:48`). And what
shows that something records is the mark (ADRs 43 and 114).

To change: the row is a mute, and says so: "Microphone: On" or
"Muted". The mark is the safeguard. A permission for each program is
its own decision, with a review of security, later.

### 5. A Bluetooth device would be paired by a click, with no code compared

Rank: high. Shown: by reading. Decided by
[ADR 131](../adr/0131-bluetooth-paired-only-by-the-users-word.md), the same day.

The mock's "Connect" on a device never paired pairs it, with nothing
asked. With no agent registered, BlueZ pairs by "Just Works": a device
nearby, a keyboard above all, is paired without its code being seen,
and whatever is in reach can pose as it. Nothing of omorfos speaks to
BlueZ today, and no ADR says who would.

To change: an agent of omorfos's own, `org.bluez.Agent1`, able to show
and to type (KeyboardDisplay); a code to compare or to type in a box as
ADR 119's is; a request from a device nearby never accepted by itself,
never while the session is locked, and refused when it is not answered
in time. Names that come from the air cleaned of control and
direction characters, with the address shown where two names are the
same. Seen by others only on purpose. Test first, once there is code:
a stand-in BlueZ asks the agent to confirm a code with nobody at the
keyboard: it is refused when its time is up, and while locked at once.

### 6. No notification can be reached by the keyboard by default, nor by a screen reader

Rank: high. Shown: by reading. With finding 13 of the
[review for accessibility](2026-11-26-accessibility-design-wcag.md#13-assistive-technology-has-no-place-in-the-model-of-roles-yet).

`focus_notifications` gives the newest notification the keyboard
(`crates/omorfos-ipc/src/actions.rs:267`), but no key is bound to it by
default (`crates/omorfos-config/src/keys.rs`), so its buttons are the
pointer's alone (WCAG 2.1.1); and nothing of a notification is told to
assistive technology. The mock adds buttons and a centre, more of the
same.

To change: a key bound by default that reaches the newest pop-up and its
buttons; a critical notification said at once, others politely; the
centre's list one stop of Tab, walked by the arrows, as DESIGN.md has a
list. Test first: with the defaults, the key gives the newest
notification the keyboard, and Tab reaches its first button.

### 7. Night light is labelled with a key of the configuration, and the wrong one

Rank: high. Shown: by reading. Decided by
[ADR 129](../adr/0129-quick-settings-and-the-notification-centre.md), the same day.

The mock's Night light says "Warmer after sundown ·
appearance.night_light". A key of the configuration is not what a person
wants to read there, and that one is not a key: `night_light` stands at
the top of the configuration
(`crates/omorfos-config/src/general.rs:62`), and is an action too
(ADR 74), which switches it by hand until the schedule next turns.

To change: the state and until when, "On until 07:12", "Off until
sunset", the time in the font of fixed width; the switch is ADR 74's
action.

### 8. The lists of networks and devices break the rules of lists and of focus

Rank: high. Shown: by reading. Decided by
[ADR 129](../adr/0129-quick-settings-and-the-notification-centre.md), [ADR 130](../adr/0130-wi-fi-connections-of-ones-own.md) and
[ADR 131](../adr/0131-bluetooth-paired-only-by-the-users-word.md), the same day.

In the mock a row of the Wi-Fi list holds buttons of its own, puts the
channel and the strength in decibels on it, and a rescan moves rows; the
Bluetooth list writes battery levels in faint text; and a list's head is
a back link that is the only way out but ×. DESIGN.md has a list's
labels at the left, its figures at the right in JetBrains Mono, one stop
of Tab walked by the arrows, and a list that changes as it is looked at
never moving a row from under the pointer or the keyboard.

To change:

- The row is the button. One line: the signal's sign, the name, a lock
  beside the signal where the network asks for a password, and the
  state at the right, "Connected" in the accent, "Saved" in
  `--text-dim`.
- The row that is connected opens, for its details, the address, the
  gateway, the DNS and the rate, figures in mono at the right, and
  Disconnect at the right of that box. The channel and the strength are
  not on the row.
- A device's battery as a figure in mono, low said in words or by a
  sign as well.
- "‹ Wi-Fi" in the popover's head; the radio's switch at the head's
  right or as the first row; "5 networks in reach" a caption heading,
  the count in mono.
- Escape goes back, then closes.
- A rescan never moves a row from under the pointer or the keyboard.

Test first, once the list row is built: a rescan that brings a stronger
network while the keyboard is on the third row leaves it on the same
network.

### 9. Who sent a notification is not shown, and any program can look like the system

Rank: medium. Shown: by reading.

The program's name a notification is sent with, `app_name`, is dropped
as it arrives (`crates/omorfos-notifications/src/bus.rs:258`), and
`Note` has no place for it nor for when it came
(`crates/omorfos-notifications/src/note.rs:80-112`). The mock draws
"Files · 22:28" over each, which is right; but `app_name` is what the
sender says of itself. The mock also draws a critical notification on
sealed glass with a red title, which DESIGN.md keeps for the notice of
what is wrong, omorfos's own (ADR 29): any program can send one
critical.

To change: keep the sender's name in `Note` and draw it and the time
as a caption, 9pt, over the title; take the name from what the session
knows of the sender, its connection on the bus and so its process and
desktop entry, not from `app_name` alone. Sealed glass for omorfos's own
notices only; a sender's buttons never drawn as the system's are. Test
first, in `note.rs`: a notification sent with a name is drawn with that
name and the time over its title.

### 10. A critical notification would come through Do not disturb at no cost

Rank: medium. Shown: by reading. Decided by
[ADR 129](../adr/0129-quick-settings-and-the-notification-centre.md), the same day.

The mock lets anything marked critical through Do not disturb. Any
program can mark one so, and one that does so to every notification
makes Do not disturb nothing.

To change: through Do not disturb, omorfos's own always; another
program's critical one only where the user has let that program; the
rest kept in the centre, silently, marked critical.

### 11. A critical notification is told by colour alone

Rank: medium. Shown: by reading.

The built-in theme gives a critical notification a red edge
(`crates/omorfos-config/src/default.css:599`) and nothing else; the mock
gives it a red title and no red edge. DESIGN.md has "what is urgent has a
mark as well as a red edge" (`docs/DESIGN.md:168`).

To change: the red edge, at 3 to 1 on the glass, and a sign of warning
before the word, so that it is told without colour. Test first: a
critical notification is drawn with the sign, and one that is not,
without.

### 12. An open network would be joined and kept by a click, and a network's name is raw bytes

Rank: medium. Shown: by reading. Decided by
[ADR 130](../adr/0130-wi-fi-connections-of-ones-own.md), the same day.

The mock joins an open network at a click and remembers it, so that it
is joined again wherever a network of that name is in reach, which
anyone can make one. And a network's name is up to 32 bytes, not text:
it can hold control characters and a sign that turns text round, and a
name cut short can be made to look like another.

To change: before an open network is joined, a warning, "Open: others
nearby can see what is sent"; once joined, it is not joined again by
itself unless the user chooses that. A name shown with what cannot be
printed escaped, and in full where it is cut, in its tooltip and to a
screen reader.

### 13. Escape, focus, the month's stops of Tab and the switches' names

Rank: medium. Shown: by reading.

- Escape in the mock closes the whole popover from a list two deep,
  where DESIGN.md has it undo the innermost thing first.
- Focus is not put into a popover as it opens, nor given back to what
  opened it as it closes.
- The mock's month is 42 stops of Tab, a day each. The month built
  gives its days none: Escape closes it and the arrows turn it a month
  at a time (`crates/omorfos-panel/src/panel.rs:801`).
- The switches have no names a screen reader could say.

To change: Escape back, then close; the keyboard into a popover as it
opens and back to its button as it closes; the month's days one stop,
walked by the arrows, today said as today; every switch named by its
row. Test first: Escape in the Wi-Fi list shows Connections, and a
second Escape closes the popover and leaves the keyboard on the bar's
button.

### 14. Do not disturb counts down every second

Rank: medium. Shown: by reading.

The mock shows the time left of Do not disturb, ticking every second: a
part that changes by itself, drawn again sixty times a minute for
nothing, and said again and again to a screen reader. "Until morning"
does not say when morning is.

To change: the end, "until 23:58", in mono; "until morning" as the
scheme's dawn, by `appearance.scheme: auto`'s sunrise or its hour of
light (ADRs 65 and 74); ADR 112's rules for what goes by itself. What is
wrong (ADR 29) is still shown while Do not disturb is on.

### 15. The sliders

Rank: medium. Shown: by reading.

The mock's sliders have a track and a thumb under 3 to 1, take no keys,
and say nothing of their value but by where the thumb is.

To change: track and thumb at 3 to 1 on the glass; the value in mono at
the right; the arrows a step of 5, Home and End the ends; said as "65 percent", and "muted" where it is; the
brightness never taken to nothing, as `omorfos-session` already keeps it
(ADR 46). Test first, once the slider is built: Right on a slider at 65
makes it 70 and End 100; the brightness slider at Home is not 0.

### 16. Popovers with ×, and the month's date too large

Rank: medium. Shown: by reading. Decided by
[ADR 129](../adr/0129-quick-settings-and-the-notification-centre.md), the same day.

The mock closes each popover with a ×. DESIGN.md gives the red bead that
closes only to a card; a popover closes by a click elsewhere and by
Escape. The month's date is set at 22pt, the display size kept for the
lock screen's clock, where a pane's heading is the title, 14pt; and
"tomorrow" is in the font of fixed width, which is for figures.

To change: no ×; the date at the title's size; words in Inter.

### 17. Mute is said by colour alone

Rank: medium. Shown: by reading.

The mock greys the volume's sign to say it is muted. `omorfos-session`
already shows a muted volume by its own sign
(`crates/omorfos-session/src/volume.rs:32`, `audio-volume-muted`).

To change: the speaker with a slash, and the word "Muted" in the row.

### 18. What the popovers are drawn with is not there yet

Rank: medium. Shown: by reading. Finding 17 of the
[review of the mocks](2026-12-01-the-mocks-and-the-components-proposal.md#17-what-the-dock-and-the-apps-need-is-built-twice-or-held-where-they-cannot-reach-it),
taken further.

`omorfos-ui` has a button, a field, scrolling, a tooltip, a legend and a
question (`crates/omorfos-ui/src/`); `omorfos-shell` places a popover and
has no rows nor views within it (`crates/omorfos-shell/src/popover.rs`);
the theme's parts stop at `Popover`, `PopoverItem` and the month's days
(`crates/omorfos-config/src/style.rs:12`). A menu's row is drawn by the
compositor alone (`crates/omorfos/src/paint.rs:259-262`). Built from the
mock as things are, each popover would draw its own switch, slider and
row.

To change, in `omorfos-ui` before the first program that uses each: a
switch; a slider, its value in mono at the right; chips to choose one
of a few; a list row, its sign, label, caption and a column at the
right, to which the compositor's menu row moves; a row that opens for
its details; and in `omorfos_shell::popover`, views stacked one on
another, back in the head and Escape taking the top one off first. Each
with a test of its pixels in each state, and a part of the theme named
in the walk of contrast.

### 19. What the popovers would drive is not there yet

Rank: medium. Shown: by reading.

- The volume and the brightness are stepped, up and down
  (`crates/omorfos-session/src/lib.rs:227-232`), not set to a level, and
  nothing tells anyone when they change.
- The radios are read from `/dev/rfkill`
  (`crates/omorfos-session/src/radios.rs`) and nothing writes it.
- ADR 35 gives NetworkManager to the bar and a network's password to
  `omorfos-ask`; it says nothing of where the password is kept. BlueZ
  is in no ADR.
- There is no history of notifications, nor Do not disturb, anywhere.

To change: `volume set` and `brightness set` to a level; a way for the
bar to learn of changes; aeroplane mode written to `/dev/rfkill`; where
the centre and Do not disturb live; and an ADR for Bluetooth.

### 20. Targets under 24

Rank: low. Shown: by measuring the mock. With finding 18 of the
[review for accessibility](2026-11-26-accessibility-design-wcag.md#18-four-things-are-smaller-than-24-by-24).

The chips are about 23 tall, a notification's × 22, "Clear all" and
"‹ Connections" about 21, and the mock's bar draws its buttons 22. To change:
each hit in 24 at least, however it is drawn.

### 21. Text under 9pt, and boxes of fixed size

Rank: low. Shown: by reading. With finding 10 of the
[review for accessibility](2026-11-26-accessibility-design-wcag.md#10-larger-text-is-cut-and-a-larger-scale-runs-off-the-screen).

The mock has text smaller than the caption's 9pt, popovers 340 wide
whatever the text, lines that never wrap, and lists 300 tall. To change:
sizes from DESIGN.md's five; popovers as wide as their text needs up to
the screen's, rows that wrap, and lists that scroll within what the
screen leaves.

### 22. "Plug in" is not something the computer can do

Rank: low. Shown: by reading.

The critical notification of a low battery offers "Plug in" as a button.
The computer cannot plug itself in. To change: say it in words, and offer
what can be done, the power settings, if anything.

### 23. The calendar's events have no source

Rank: low. Shown: by reading. Decided by the maintainer the same day:
put off until a source is chosen.

The mock lists events under the month, with kinds by colour. Nothing
reads a calendar, and nothing has chosen what would be read: a file, a
service of the desktop, an account online. To change: an ADR that
chooses the source, before any events are shown; the month's new look
built now without them; and, when they come, each calendar told by a
word or a sign beside its colour.

### 24. What the mock leaves out

Rank: low. Shown: by reading.

The mock has no wired network, no VPN, and no choice of the output or
the input of sound. The roadmap has each, in one line apiece in its
items for the network and for sound; it is the mock that leaves them
out. To change: keep them in what is built, each its own item, so that
building from the mock does not drop them.

## Looked at and sound

- Words beside colour: the kinds of events, "Connected", a battery as a
  figure.
- No BSSID and no device's address on a row.
- The spinner that stops under `reduce_motion`, with "Joining…" in
  words.
- Aeroplane mode saying what it does.
- Clear all, each notification dismissed alone, an empty centre said in
  words.
- A critical notification staying until it is dismissed (ADR 112).
- Controls that are labelled, and the bell's name carrying the count.

## Not looked at

- The mock in a browser at 200% or 400%, in a real screen reader, or
  right to left.
- What NetworkManager and BlueZ do on real hardware: the review read
  their interfaces, and ran neither.
- The contrast of each new part over the worst ground behind its glass,
  beyond the pairs of colours computed.
- The month's redrawn look against the month built, beyond its date and
  its stops of Tab.
