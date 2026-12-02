# 131. Bluetooth, paired only by the user's word

- Status: accepted
- Date: 2026-12-02
- Amends: [ADR 35](0035-meeting-the-rest-of-the-system.md), whose table
  of who speaks to what gains BlueZ
- Takes up: findings 5 and 8 of the
  [review of the notifications and quick settings](../reviews/2026-12-02-notifications-and-quick-settings.md),
  and the maintainer's decision 7 of 2 December 2026

A review of security is to read this before it is built, and what it
finds is taken up before the first device is paired.

## Context

The maintainer's mock of the quick settings lists Bluetooth devices,
and connects a new one by a click. Nothing of omorfos speaks to BlueZ,
and no ADR says who would (finding 19 of the review).

Pairing is where Bluetooth is made safe or not. Two devices pairing
agree a key; a code shown on both, or typed on one, is how the person
knows the device in their hand is the one being paired, and not another
in reach that answered first. With no agent registered to ask, BlueZ
pairs by "Just Works", with no code: a keyboard paired so may be anyone's
keyboard, and every key typed after it is theirs to read or send
(finding 5).

What comes over the air is untrusted as nothing else on the machine is:
a device's name is chosen by whoever is in reach, and so is when a
request to pair arrives.

## Decision

**The bar lists and connects devices through BlueZ; omorfos's own agent
answers BlueZ's every question by asking the user in a box like the one
for a secret, and says no by itself to anything the user has not
answered.**

- **The bar** speaks to BlueZ for the adapter, its devices, and
  connecting and disconnecting, as it speaks to NetworkManager
  (ADR 35). Its list is as ADR 129 has every list: the row the button,
  the device's sign and name, the state at the right, a battery as a
  figure in mono with low said in words or by a sign as well. No
  address on a row.
- **`omorfos-ask` is the pairing agent**, `org.bluez.Agent1`, registered
  for the session as the default, able to show a code and to have one
  typed (KeyboardDisplay). It answers BlueZ alone, as it answers polkit
  alone (ADR 48).
- **A code is compared or typed, in a box like ADR 119's**: sealed,
  saying the device's name, the code in mono, large, and what to do with
  it, "Check that the keyboard shows this code", or "Type this code on
  the keyboard, then Enter". The device is paired only by the user's
  Pair, never by a box left alone.
- **Nothing is accepted by itself.** A request to pair or to connect
  from a device nearby, not one the user chose in the list, is asked
  about as any is, and says where it came from; it is refused at once
  while the session is locked, and refused when it is not answered in
  time.
- **Names are cleaned**: every character of Unicode's categories Cc and
  Cf taken out, as ADR 119 cleans what polkit says, and where two
  devices in the list have the same name, each is shown with its
  address beside it, in mono.
- **The machine is seen by others only by a switch of its own**,
  "Visible to devices nearby", apart from Bluetooth's being on, which
  turns itself off after a few minutes, and says until when.
- **BlueZ decides, and asks polkit**, as every service does (ADR 35).
  Nothing of ours is root.

## Consequences

- `omorfos-ask` speaks to BlueZ, as its agent; the bar speaks to it for
  everything else. ADR 35's table gains BlueZ, spoken to by the bar,
  and by `omorfos-ask` for pairing.
- A machine without BlueZ has no Bluetooth in the bar, as ADR 35 has
  every service optional.
- Pairing a device with no screen and no keys, as most headphones,
  shows a box with nothing to compare, which asks whether to pair the
  device named; the user's word is still what pairs it.
- The box's words are messages in `ask.ftl`, translated as every message
  is (ADR 79).

## Risks

- A device with no screen and no keys pairs with no code to compare: a
  device nearby that answers to the same name first is paired instead.
  The address shown where names collide, and the request asked about
  only once the user has chosen the device, narrow it; nothing can close
  it.
- Another agent registered as the default by another program of the
  user's would be asked before ours. `omorfos-ask` registers itself
  again whenever BlueZ comes back, and says so in the session's log if
  it is not the default.
- Visible to others for a few minutes is time enough to be asked by a
  stranger; every such request is asked about, and none accepted alone.

## How it is shown, once built

- A stand-in BlueZ asks the agent to confirm a code: the sealed box
  shows the code, and the answer is what was pressed.
- Asked while the session is locked: refused at once, and no box.
- Asked and not answered: refused when its time is up.
- A device named with U+202E and a newline is listed with neither, and
  two devices of one name are each listed with their addresses.
- Visible to others, turned on: off by itself after its minutes.

## Alternatives

- **No agent, as the mock would pair.** "Just Works" for every device;
  a keyboard anyone's.
- **The bar as the agent.** It is where the list is; but its box could
  be drawn by any program, the code shown by a fake to a user who then
  types it, and the bar is the program most exposed to the rest of the
  system.
- **Requests from devices nearby accepted when they say they need no
  code.** What a device that wants to be paired unasked says.
- **Visible while Bluetooth is on**, as some systems are. The machine
  is then seen by everyone in reach for as long as the radio is on.
- **Bluetooth left to another desktop's tools**, `blueman` or `bluetoothctl`.
  Possible still; but the list would look like something else, and
  pairing is where omorfos's sealed box is wanted.
