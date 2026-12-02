# 129. Quick settings and the notification centre

- Status: accepted
- Date: 2026-12-02
- Amends: [ADR 35](0035-meeting-the-rest-of-the-system.md),
  for who speaks to what: `omorfos-notifications` keeps the history and
  Do not disturb, and `omorfos-session` writes `/dev/rfkill`;
  [ADR 46](0046-the-volume-the-brightness-and-what-is-playing.md), for
  setting the volume and the brightness to a level, and how the bar
  learns of them; [ADR 29](0029-problems-among-notifications.md),
  for what is wrong while Do not disturb is on; and
  [ADR 112](0112-a-time-limit-can-be-turned-off-set-or-put-off.md), for a
  critical notification under Do not disturb
- Takes up: findings 3, 4, 7, 8, 10, 13, 14, 15, 16, 17, 18, 19 and 23
  of the
  [review of the notifications and quick settings](../reviews/2026-12-02-notifications-and-quick-settings.md)

## Context

The maintainer brought a mock of what hangs from the bar and what comes
to the corner of the screen: a notification centre with Do not disturb,
and popovers for sound, the display and connections. Its
[review](../reviews/2026-12-02-notifications-and-quick-settings.md)
found what parts built from it would get wrong, and questions that
needed the maintainer, decided on 2 December 2026. Those of networks and
Bluetooth are [ADR 130](0130-wi-fi-connections-of-ones-own.md) and
[ADR 131](0131-bluetooth-paired-only-by-the-users-word.md); the rest are
here.

- The microphone's row says "Allowed for every program that asks", where
  no program has to ask: the portal answers no request for the
  microphone, and PipeWire lets any program outside a sandbox record
  (finding 4). What there is, is a mute, and the mark that says what
  records (ADRs 43 and 114).
- A notification on the screen while it is shared is read by everyone
  in the call. ADR 114 put who captures what in the compositor's state,
  so that whoever draws can know.
- Anything marked critical would come through Do not disturb, and any
  program can mark anything so (finding 10).
- Nothing holds a history of notifications or a state of Do not
  disturb, and the mock does not say which program would.
- Night light is labelled with a key of the configuration, and the wrong
  one (finding 7).
- A popover closes by a ×, where DESIGN.md gives that to a card; its
  lists hold buttons in their rows; and Escape closes everything at once
  (findings 8, 13 and 16).
- The switch, the slider and the rows the popovers are drawn with are
  not in `omorfos-ui`, and the volume and the brightness can only be
  stepped, never set (findings 18 and 19).
- The mock lists events under the month, and nothing has chosen where
  they would be read from (finding 23).

## Decision

**The bar draws the quick settings, `omorfos-notifications` the centre;
each says only what it knows, and nothing it does is said by colour
alone.**

### Who draws what

- **The bar**, `omorfos-bar`, draws the popovers of sound, the display,
  connections and the month, each an `xdg_popup` hanging from its item,
  as the month hangs from the panel's clock today.
- **`omorfos-notifications`** draws the centre, as a surface of its own,
  and keeps the history and Do not disturb. The bar's bell asks the
  compositor to show the centre, by an action, and the compositor tells
  the notifications so over its socket, as it tells them of problems
  (ADR 29). The bell shows a count and whether Do not disturb is on,
  which the notifications tell the compositor's state: no title nor any
  word of a notification leaves the program that was sent it.
- **The history** is what has come since the session began, until it is
  cleared, one at a time or all at once. It is kept in memory and never
  written down.

### Sound

- **The volume**: a slider, its value in mono at the right, and a mute
  drawn as the speaker with a slash and said as "Muted", never by colour
  alone. `omorfos-session volume set N` sets it to `N` out of 100, by
  `wpctl`, as ADR 46 sets every volume.
- **The microphone is a mute**, said as it is: "Microphone", and "On" or
  "Muted" at the right, run by `omorfos-session microphone mute`. It
  promises no permission. What records is said by the mark (ADRs 43 and
  114), which is the safeguard. A permission for each program to use
  the microphone is a decision of its own, with a review of security,
  later.
- Choosing the output and the input are items of their own, not in the
  first popover.

### Display

- **The brightness**: a slider, by `omorfos-session brightness set N`,
  through logind as ADR 46 has it, never down to nothing.
- **Night light** as its state and until when, "On until 07:12", "Off
  until sunset", the time in mono; its switch is ADR 74's `night_light`
  action, by hand until the schedule next turns.
- **The scheme**, dark, light or auto, as chips.
- **The screen's scale**, and **mirror or extend**, as chips.
- **Arranging screens** stays in Settings.

The scheme, the scale and mirror or extend are asked of the compositor
over its IPC, which today offers none of them as a choice: no action
touches the scheme, `guess_scale` guesses a screen's scale anew, and only
`next_screens` steps, through the ways of showing the screens. An action
to choose each is added, and the compositor writes what is chosen to
`config.yaml` as it does for the welcome card (ADRs 81 and 126).

### How the bar learns of a level

**It looks while its popover is open, and not otherwise.** While the
popover of sound or of the display is open, the bar reads the volume by
`wpctl` and the brightness from `/sys/class/backlight`, as
`omorfos-session` does, once a second and at once after it has set one;
nothing is read while they are shut. `volume set` and `brightness set`
show no notification of the level, as what set it shows it already;
the keys still do (ADR 46).

### Connections and aeroplane mode

The popover of connections has Wi-Fi and Bluetooth, each opening its
list ([ADR 130](0130-wi-fi-connections-of-ones-own.md),
[ADR 131](0131-bluetooth-paired-only-by-the-users-word.md)), and
aeroplane mode. **Aeroplane mode is a write to `/dev/rfkill`** by
`omorfos-session`, which already reads it and tells the compositor's
state of the radios (`radios.rs`): on blocks every radio; off returns
each radio to how it was before, so that Bluetooth that was off stays
off, as the maintainer decided on 2 December 2026. What each was is kept
by `omorfos-session` while aeroplane mode is on. A radio held by a
switch of the machine is said to be held, as it cannot be changed. udev gives `/dev/rfkill` to the user at the
seat, so nothing asks for more.

### Do not disturb

- **For 30 minutes, an hour, or until morning**, morning being the
  scheme's dawn, by `appearance.scheme: auto`'s sunrise or its first hour
  of light (ADRs 65 and 74), or until turned off. It shows its end,
  "until 23:58", in mono, never a count that ticks; it ends by itself as
  it says, which is what was chosen and so not a limit on the user
  (ADR 112).
- **What comes through:** omorfos's own, always: the power, the
  session, and what is wrong (ADR 29), which is shown while Do not
  disturb is on as at any other time. Another program's critical
  notification comes through only where the user has let that program.
  The rest go, silently, to the centre, a critical one marked as such
  there, where it stays until dismissed, as ADR 112 has it stay on the
  screen.
- **What is omorfos's own is known by where it comes from**, never by
  what it says: the compositor's socket (ADR 29), and omorfos's programs
  known by their connection on the bus, as the line that says who sent a
  notification is to be (finding 9 of the review). A program that calls
  itself `omorfos` in its `app_name` is another program.

### While the screen is shared or recorded

While the compositor's state says a screen is captured (`capturing`,
`"what": "screen"`, ADR 114):

- **A pop-up shows its source only**: the sender's name and sign and the
  time, nothing the sender wrote, no picture and no buttons, on the
  screen as in the picture, so for the user too. Its text waits in the
  centre, where it is whole. This is the maintainer's choice, confirmed
  on 2 December 2026.
- **The bar hides** the calendar's event titles, once there are events,
  and a network's details: its address, gateway, DNS and rate.
- **The user may hide more**, by settings: notifications not shown at
  all while sharing; and the centre, the calendar's events and the
  networks, each either hidden completely or blurred in the picture as a
  private window is (ADR 84), the user still seeing them on the screen.
- **Or show what is hidden**, by settings too, off by default: the
  calendar's event titles and a network's details shown while sharing,
  for whoever chooses so, as the maintainer decided on 2 December 2026.
- The keys are settled with the schema when this is built; a shape to
  start from is `notifications.while_shared` (`source` or `off`) and a
  `while_shared` under each of the centre, the events and the networks
  (`shown`, `blurred` or `hidden`, the events and the networks `hidden`
  unless chosen otherwise).

### Lists and popovers' heads

- **A row is a button**, the whole of it: its sign, its label, a caption
  under, and a column at the right for its state or figure.
- **A popover has no ×.** It closes by a click elsewhere and by Escape.
  Its head is a title, at the title's size, 14pt. On a view opened from
  another, the back sign stands before the view's own name, in the
  title's place: the list of networks reads "‹ Wi-Fi", and a press on
  it, or Escape, goes back to Connections.
- **Escape goes back, then closes.** The keyboard goes into a popover as
  it opens, and back to the bar's item as it closes.
- **A list is one stop of Tab**, walked by the arrows, and changes as
  DESIGN.md has a list change while it is looked at. The month's days
  are one stop, walked by the arrows, today said as today.

### The calendar

The month is built now in its new look, without events. Events are put
off until an ADR chooses where they are read from, as the maintainer
decided on 2 December 2026 (finding 23). When they come, each calendar
is told by a word or a sign beside its colour, never by its colour
alone, and their titles are hidden while a screen is shared, as above.

### What is built first

Into `omorfos-ui`, before the first program that uses each, and as
DESIGN.md describes them: a **switch**; a **slider**, its value in mono
at the right; **chips**, to choose one of a few; a **list row**, to which
the compositor's menu row moves; a **row that opens** for its details;
and, in `omorfos_shell::popover`, **views stacked** one on another, with
back in the head and Escape taking the top one off first. Each comes
with a test of its pixels in each state and a part of the theme named in
the test of contrast.

## Consequences

- `omorfos-session` gains `volume set`, `brightness set`, and a command
  for aeroplane mode, which keeps what each radio was until it is turned
  off; the part of it that runs all session keeps following
  `/dev/rfkill`, and so says what aeroplane mode did.
- The compositor's state gains the notifications' count and Do not
  disturb, told by the notifications; and actions to show the centre and
  to choose a scheme, a scale, and mirror or extend.
- `omorfos-notifications` draws a second kind of surface, the centre,
  and follows `capturing` in the state it already subscribes to.
- New settings: who may come through Do not disturb, and what is hidden
  while sharing; each a line added to what the schemas promise, not a
  breaking change (ADR 73).
- New parts of the theme, promised as every part is: the switch, the
  slider, the chips, the list row and the popover's head.
- While a screen is shared, the user does not read a notification's text
  in its pop-up either; it is in the centre.
- The history is lost when `omorfos-notifications` is started again
  after a crash (ADR 28), as what was dismissed is (ADR 29).

## Risks

- A key pressed while the popover is shut is not seen by the bar until
  it next opens: its item may show the sound unmuted after a key has
  muted it. The level's pop-up says what the key did meanwhile.
- A level read once a second can be a second behind a change made
  elsewhere while the popover is open.
- Telling omorfos's own programs from others by their connection is only
  as strong as the way it is done, which is settled with finding 9 and
  tested against a program that names itself omorfos.
- A setting that hides the centre completely while sharing can hide a
  notification the user was waiting for; it is the user's to choose.
- What each radio was before aeroplane mode can be lost, if
  `omorfos-session` is started again meanwhile; how it is then turned
  off, and said, is settled when it is built.

## How it is shown, once built

- `omorfos-session volume set 65` on a stand-in `wpctl`: the volume asked
  is 0.65, and no notification is sent.
- With Do not disturb on: a problem in the configuration is shown; a
  critical notification of a program not let through is not shown, and
  is in the centre marked critical; one of a program let through is
  shown.
- A notification sent while the state says a screen is captured is drawn
  with its sender's name and no word of its title or body.
- The bar's state carries the count, and no title.
- Escape in the Wi-Fi list shows Connections; a second closes the
  popover, and the keyboard is on the bar's item.
- A switch off is 3 to 1 against its glass, and on 3 to 1 against off.

## Alternatives

- **A switch for the microphone's leave, as the mock has it.** It would
  turn nothing off: no program asks.
- **The bar drawing the centre.** One program fewer, but every
  notification's text in the bar too, the program most exposed to the
  rest of the system (ADR 35).
- **Following PipeWire and the backlight for changes all session.** The
  bar always right, but a program of PipeWire's kept for a figure seen
  a few times a day, which ADR 46 turned from.
- **Every critical notification through Do not disturb.** The simplest;
  the Desktop Notifications specification says only that a critical
  notification should not expire by itself, and nothing of Do not
  disturb; and any program can say critical.
- **A countdown, as the mock has it.** Something that changes by itself
  every second, for nothing the end time does not say.
- **The text of a notification shown while sharing, as other desktops
  do.** It is read by everyone in the call.
- **A × on each popover.** A second way to do what a click elsewhere and
  Escape do, in a target smaller than 24.
- **Aeroplane mode by NetworkManager and BlueZ each.** Two services
  asked where the kernel answers one write, and nothing for a radio
  neither knows.
