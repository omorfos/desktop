# 121. Workspaces put in another order

- Status: accepted
- Date: 2026-11-29

## Context

What was asked, by the maintainer on 29 November 2026 (#242): "in the
overview, a workspace can be dragged to another place in the row, and the
workspaces are put in that order, as Mission Control lets spaces be
dragged." And what is to be settled first: "how a drag of a workspace is
told from a drag of a window in it (by its strip, or a press held), what
keys do the same for those who do not drag (ADR 116 moves windows by
keys; a workspace by Super+Ctrl+Shift and an arrow?), what the bar and
`omorfosctl state` say once they are moved, and whether a workspace named
in `config.yaml` keeps its place."

What exists. Each screen has a row of workspaces, the named ones first,
those made as wanted after them, named by their number, and gone once
empty and left (ADR 36). The overview shows the screen's desktops in a
strip along its top, a click going to one, and after it a plus that makes
another (ADR 76); a window laid out below is carried onto one of the strip
by dragging it there (ADR 76). Windows are moved by keys as well as by
dragging (ADR 116). `Super+Ctrl+Left` and `Right` go to the workspace
before and after; `Super+Ctrl+Shift+Left` and `Right` are bound to
nothing.

What others do. macOS: in Mission Control a space is dragged along the
row of spaces at the top, and the others move aside; there is no key for
it; with "Automatically rearrange Spaces based on most recent use" on, it
puts them in another order itself. GNOME: workspaces are dynamic and not
put in order by hand, but for a window moved onto a new one at the end.
None has keys for it. Nothing is agreed across them
(ADR 99); `ext-workspace-v1`, which omorfos speaks to the bar, has no
request to put workspaces in another order, only one to make or remove
them.

## Decision

**A workspace of the strip is dragged along it to another place; and
`move_workspace: left` or `right`, `Super+Ctrl+Shift+Left` and `Right`,
moves the workspace shown one place along the row. The order is the
session's: the bar, `omorfosctl state` and the keys by number go by it;
a named workspace keeps its name but not its place; and the next login
starts from the configuration's order again.**

- **A drag of a workspace is one that begins on it in the strip**, and
  goes a few units, as a menu's row is told dragged from pressed (the
  same 8). A press let go on it without going so far goes to it, as
  now. A window is dragged from below the strip, where it is laid out
  large, as now: the two cannot be mistaken, and nothing need be held.
  *Not chosen:* a press held, which costs everyone a wait to learn and is
  invisible until it works; and dragging a window in the small picture of
  a workspace, which is too small to aim at (#180, finding 18).
- **While one is dragged** it follows the pointer along the strip, a
  little larger and above the others, and the others move aside to show
  where it would go, gliding as the theme's motion says, or at once with
  reduced motion. Let go, it takes that place; let go off the strip, or
  at Escape, it goes back to where it was. The plus that makes a new one
  stays after the last.
- **Keys.** `move_workspace: left` and `move_workspace: right`, bound to
  `Super+Ctrl+Shift+Left` and `Right` in the Mac's way as in the ordinary
  one: the shown workspace changes places with the one before or after
  it, and stays shown; in the overview, the one picked in the strip. At
  either end it does nothing. As `Super+Ctrl+Left` goes along the row,
  Shift with it carries the workspace along, as Shift carries a window in
  ADR 116. It is in the guide's table of actions and the card of keys
  (ADR 120) among the workspaces.
- **Numbers are places.** `workspace: 2`, `Super+2`, `move_to_workspace`
  and the bar go by where a workspace now is: the second is whichever is
  second. A workspace made as wanted is named by its number, so it is
  named again by its new place, as it is now when one before it goes. A
  named one keeps its name wherever it is put. A name in `workspaces`
  that is only its own number, as the built-in `["1"]` is, is a number,
  not a name: it goes by place as a made one does, so that two are never
  called "1".
- **A configuration read again keeps the order.** `config.yaml` is read
  again whenever it is saved, for whatever was changed. The order stays
  as it was put; each name stays with the workspace that had its place in
  `workspaces`, and changes with it there; a name added makes a workspace
  at the end; one taken away leaves its workspace unnamed where it is,
  to go once it is empty, as a made one does.
- **Named or made, any may go anywhere.** ADR 36 has the named ones come
  first; this lets that be undone by hand, for the session. A solo is not
  moved by itself: it stays directly after the workspace it came from,
  wherever that goes. (It is in the strip since the addendum of 1
  December 2026 to ADR 76, carried with its desktop.)
- **The bar and the state.** The bar is told the workspaces again, in
  their new order, as when one is made or goes; each keeps its identity,
  so a bar that follows them by it sees them move. `omorfosctl state`
  lists them in order, as now. (As built: omorfos does not speak
  `ext-workspace-v1`, which this first said the bar was told through; its
  panel reads the state over the IPC socket, and shows the workspaces in
  the order it lists them, so it follows the new order with nothing more.
  A bar of another's learns of it once `ext-workspace-v1` is spoken, by
  the coordinates of each workspace, which is the only order it has.)
- **For the session, kept through a restart.** The order lasts until
  logging out, and is kept when the compositor is started anew (ADR 60),
  with what is kept of the desk now; it is not written to `config.yaml`.
  The next login starts as the configuration says. *Not chosen:* writing
  the order into `workspaces` in `config.yaml`, as the welcome card writes
  choices, which would make the named ones' order last but rewrite the
  user's file at every drag, and has nothing to say of those made as
  wanted.

## Consequences

- The keys by number stop meaning a name: one who moved "web" to the
  third place reaches it by `Super+3` until the next login.
- omorfos's own bar follows the order, as it shows the workspaces as
  the state lists them. One of another's has no way to learn of the
  workspaces until `ext-workspace-v1` is spoken, and then of their order
  only by the coordinates it says, which are to be said again as they
  move.
- Nothing in `config.yaml` changes. `move_workspace` is a new action, so
  the schemas of `keys.yaml` and `menu.yaml` and `promised.txt` gain a
  line for it.

## Settled

The maintainer settled the four questions on 29 November 2026, each as
proposed: a workspace's drag is one that begins on it in the strip, with
nothing held; `move_workspace` is on `Super+Ctrl+Shift+Left` and `Right`
in both ways; numbers are places, a named workspace keeping its name;
and the order is the session's, kept through a restart, not written to
`config.yaml`. And two that the proposal had left open: a name that is
only its own number is a number, and a configuration read again keeps
the order, each name staying with its workspace.

## As built

- A name is with its workspace by where it is among the configuration's
  names, found again by its text as they are read again, a name changed
  where it was being the same name changed. The same names read again
  change nothing, as `config.yaml` is read again for any file saved and
  at sunset, which would otherwise bring back a named workspace closed.
- A screen unplugged gives the windows of a named workspace to the one of
  its name on the screen that is left, and they go back to it by name,
  falling back to the number for those with none: by number alone, a
  named workspace moved first would give its windows to another name.
- Through a restart, each window says its desktop's name as well as its
  number, and the session the order of each screen's desktops (ADR 61),
  so that a window finds its desktop even if the order is lost.
- Tried on real hardware, a workspace dragged over the windows laid out
  below the strip went under them, and the window under it was picked,
  its border lit as if letting go there would do something to it (#268).
  Being "above the others" means above everything the overview draws:
  the one dragged is drawn before the windows, and while it is dragged
  the pointer picks no window, so that nothing but the strip answers it.
