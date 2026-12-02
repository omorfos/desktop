# 130. Wi-Fi: connections of one's own, their secrets asked by omorfos-ask

- Status: accepted
- Date: 2026-12-02
- Amends: [ADR 35](0035-meeting-the-rest-of-the-system.md), its table of
  who speaks to what: NetworkManager's secrets go to `omorfos-ask` as
  its secret agent, and are kept in the user's keyring
- Takes up: findings 8 and 12 of the
  [review of the notifications and quick settings](../reviews/2026-12-02-notifications-and-quick-settings.md),
  and the maintainer's decisions 5 and 6 of 2 December 2026

A review of security is to read this before it is built, and what it
finds is taken up before the first network is joined.

## Context

The maintainer's mock of the quick settings has a list of the networks
in reach, joined by a click. ADR 35 gave NetworkManager to the bar, and
a network's password to `omorfos-ask`, and said no more: not whose a
connection made is, nor where its password is kept, nor what a network
with no password costs.

- **Whose a connection is.** NetworkManager makes a connection for
  everyone on the machine unless it is made for one user: one for
  everyone is listed and joined by every user, and polkit asks more of
  making it than of making one's own. Either is written to
  `/etc/NetworkManager/system-connections`, by root, with its password
  unless an agent keeps it.
- **Where the secret is.** A secret marked as kept by an agent is not
  written by NetworkManager at all; it asks the agents registered for
  the session when it needs it.
- **An open network** is joined in the mock by a click and remembered,
  so that it is joined again wherever a network of that name is, which
  anyone can make. What is sent on it can be read by those nearby
  (finding 12).
- **A network's name** is up to 32 bytes, not text: control characters,
  a sign that turns text round, and names cut to look like others
  (finding 12).

## Decision

**A network joined from omorfos is the user's own, its secret kept in
the user's keyring by `omorfos-ask` and asked for in its sealed box; an
open network is warned of, and not joined again by itself.**

- **Connections are made for this user only**, by NetworkManager's
  permissions for a connection (`user:` and the user's name), never for
  the machine: none is made machine-wide, so there is no network before
  login unless an administrator made one elsewhere. This is the
  maintainer's choice, confirmed on 2 December 2026. NetworkManager asks polkit whether the user may, as it
  does for anything.
- **`omorfos-ask` is omorfos's secret agent for NetworkManager**,
  registered for the session. A secret it is given is marked as the
  agent's, so that NetworkManager writes none of it; it keeps it in the
  user's keyring, by the Secret Service, and gives it to NetworkManager
  when asked. A password not yet kept is asked for in the box ADR 48 and
  ADR 119 describe, sealed, saying the network's name as it is shown in
  the list. With no keyring on the bus, a secret is asked for each time
  and kept nowhere, and the box says so.
- **Everything runs as the user.** Nothing of ours is root;
  NetworkManager decides, and asks polkit, as ADR 35 has every service
  do.
- **The list**, in the bar, is as ADR 129 has every list: the row the
  button, the signal's sign, the name, a lock beside the signal where a
  password is asked, the state at the right, "Connected" in the accent,
  "Saved" in `--text-dim`. The row that is connected opens for its
  details, the address, the gateway, the DNS and the rate, in mono at
  the right, and Disconnect. Neither the channel nor the strength in
  decibels is on a row, nor any address of the access point.
- **An open network** is joined only after a warning, "Open: others
  nearby can see what is sent", and Join pressed. Once joined it is not
  joined again by itself: its connection is kept with joining by itself
  off, unless the user turns it on.
- **A name is shown as it is**, with what cannot be printed and the
  characters of Unicode's categories Cc and Cf escaped, and whole where
  it is cut, in its tooltip and to a screen reader.

## Consequences

- `omorfos-ask` speaks to NetworkManager, as its agent, and to the
  Secret Service: two more of ADR 35's services, for the program that
  asks for secrets and holds none but for the moment of passing them on.
- The bar speaks to NetworkManager for the list, the state and joining;
  never for a secret, which it never holds.
- Connections made elsewhere for the machine are listed and joined as
  NetworkManager allows; omorfos makes none.
- Another user at the machine does not see the user's networks among
  their own, nor their passwords.

## Risks

- A keyring with no password of its own, or one opened at login and
  left open, gives the network's password to any program of the user's
  on the bus; that is the keyring's, and the same for every secret in it.
- A network the machine must join before anyone logs in, for a login
  over the network, is not one omorfos makes; an administrator makes it
  for the machine.
- Networks with names that look alike: escaping makes a
  difference seen, not understood.

## How it is shown, once built

- A stand-in NetworkManager asks the agent for a secret of a connection
  of the user's with none kept: the sealed box asks, and the secret
  given is in a stand-in Secret Service and in no file NetworkManager
  writes.
- A connection made by joining is the user's alone in its permissions.
- An open network: Join shows the warning first; once joined, its
  connection joins by itself only when turned on.
- A network whose name has U+202E and a control character is listed
  with both escaped.

## Alternatives

- **Connections for the machine,** as NetworkManager makes by default
  from a tool run by root. The password then lies in a file of root's,
  and polkit asks the administrator to make it.
- **NetworkManager keeping the secret** in the connection's file. It is
  written in the clear under `/etc`, the user's connection's too, where
  every administrator reads it.
- **The bar as the secret agent.** The program most exposed to the rest
  of the system would hold the secret, and its box could be drawn by
  anything; `omorfos-ask`'s is sealed.
- **No keyring: always asked.** Safe, and every network asked for again
  at every login. It is what happens where there is no keyring.
- **Open networks joined at a click, as the mock has it.** Anyone can
  name a network as a café does.
