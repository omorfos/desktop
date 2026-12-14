# 138. The task manager's window

- Status: accepted
- Date: 2026-12-06
- Amends: [ADR 137](0137-the-task-manager-reads-the-system-and-shows-it-twice.md),
  whose window's face this settles
- Takes up: the maintainer's asks of 6 December 2026, that the mocks'
  three graphs are only mocks and that other figures worth having be
  found, and that a graph under the pointer draw fine lines from it to
  its axes and say the details of what is pointed at; that of 8
  December 2026, on its look (below); the four of the same day, after
  trying it again: the search ringed when clicked, a shade at the edges
  of what scrolls, four tiles over the processes, and the graphs as a
  grid (below); the three of the same day, a sidebar, a View menu
  and the pointer's shapes (below); and the seven of the same day, the
  window's ground, a grid that is a grid, the graphs' moment, the fold
  button's name and the pointer's shapes elsewhere (below); and their
  choice of the same day, of the ways the window's ground could be glass,
  with why Grid takes nothing said in words (below)

## Context

Asked by the maintainer on 8 December 2026, after installing a nightly
build, in their words: "the desktop app is available, but it doesn't
look good/pretty at all - and I'm comparing it with the mocks. We should
make it at least as good as the mock and improve on it, for a11y as well
as 'vibe'". What the mocks show is to be taken for its hierarchy and its
calm, and bettered where this decision had already chosen otherwise: the
views by chips and not a sidebar, no New task, Hold, and the graphs'
fine lines and tables. Asked again the same day, of the first steps
built: that the tiles' spark lines run across the tile, not stretched
where the history is short; that a graph's name be its tile's title,
read as a pair with its figure; that Show as tables leave its row of its
own for the row of controls; that the graphs' tiles be tight enough for
a third to be seen; and that the hairlines be measured in the light
scheme and kept visible. What was seen wanting in the window as built is
said under [The look](#the-look-decided-8-december-2026), each with what
was done.

Asked again by the maintainer on 8 December 2026, after trying the
window again, in their words: "The Searchbar on click, doesn't get
highlight - that may be an a11y concern?"; "Can we apply the edge
shadow, when the thing is scrolled one way or another - see Keys card or
About card, as I think that has been established there."; and "Would be
cool to get an option to display a grid view of the graphs on the
Resources." Decided with them the same day: the search is ringed
whenever it has the keyboard; four tiles, the processor, memory, the
busiest disk and the network, swap said beside memory and what tasks
waited for left to the resources; and List or Grid as one control of
two ways, its signs Lucide's and its words beside them, kept while the
window is open. Each is said under
[The look](#the-look-decided-8-december-2026).

The terminal's face of the task manager is built (ADR 137). Its window
is the first application of omorfos to be an ordinary window: no
program of ours opens an `xdg_toplevel` today, `omorfos-ui` has no
table and no chart, and nothing of omorfos speaks to a screen reader
yet. The mocks (`origin/mocks`, `apps/`) show a sidebar of two views,
three tiles of a figure with a small graph, a table of programs, End
task and New task at its foot, and a view of three large graphs; they
are an influence, not the way (the review of 1 December 2026).

## Decision

### Decided now, and easily undone

What of these is built so far, and what is still to come, is on the
roadmap under the task manager.


- **A window is opened by `omorfos-shell`**, beside its sheet and its
  popover: `xdg_surface` and `xdg_toplevel`, configured and
  acknowledged, its frame asked of the compositor through
  `zxdg_decoration_manager_v1`, at fractional scale. A crate of its own
  for applications waits until Settings is the second to need one.
- **The widgets are `omorfos-ui`'s**: a table that sorts and a chart,
  each its layout, what a point falls on, its painting, and what a
  screen reader is to be told, as a plain value, tested as data and on
  pixels; each a part of the theme.
- **The table**, as built: four parts, `table`, `table > heading`,
  `table > row` and `table > scrollbar`, a figure written in the
  theme's monospace face and set to the right. The chosen row is
  marked by a tint and an edge inside it, so that it is not told by a
  tint alone, and the edge is the accent, ADR 123's ring, while the
  table has the keyboard. Up from the first row reaches the headings,
  as a grid has it; Left and Right walk them and Enter sorts by one.
  It scrolls by whole rows. A column that does not fit goes, by the
  order its caller gives, and a figure is drawn whole or not at all.
  Its scrollbar shows where the rows are and is not yet taken hold of.
- **One core under both faces.** What the terminal's face does that is
  not about the terminal (the time between readings, holding them,
  asking, answering, going from `SIGTERM` to `SIGKILL`, what has just
  happened) is lifted out of it into a type both faces wrap.
- **Its controls in a row under the titlebar**: the search, the views
  and Hold, as ADR 128 builds first; they move into the titlebar's strip
  when its protocol is built, with no change to the program. Amended on
  8 December 2026 (below): the button that folds the sidebar, the search,
  Hold and View; the views are a sidebar's.
- **Which face**: both standard input and output a terminal, the
  terminal's; otherwise, a Wayland display named, the window;
  otherwise, as now, it says it needs one. `--window` asks for the
  window from a terminal.
- **Ending asks in the window itself**, with `omorfos_ui::question` and
  its guard (ADR 111): the keyboard starts on No, nothing answers for
  the first half second, Escape and Enter are No. End sends `SIGTERM`;
  a process that outlives the next reading is offered Force end, asked
  again. A double click on End task leaves the process running. What
  it asks, and the line under it, are wrapped whole, the box as tall as
  they make it, as every box that asks is (ADR 92's addendum of 12
  December 2026, #400).
- **The order held under the pointer** (ADR 137): while the pointer is
  over the rows, a reading changes the figures and not the places; a
  process that ends keeps its row, marked as ended in words, and a new
  one joins at the bottom; the pointer leaving the rows, as for a
  heading, sorts them again. Hold, or
  Space on the list, holds everything, as in the terminal.
- **No New task.** There is one launcher (ADR 109).
- **The figures.** Featured, at the head and first among the graphs:
  the processor, with each core in its details; memory, with what it is
  made of (cached, dirty, shared) and the major faults in its details;
  swap, with what goes in and out of it; what is waiting (the pressure);
  how busy each disk is, with its bytes and how long it takes in its
  details; the network; the heat; the battery, with the time it has
  left; the graphics card, its load, or its frequency where its driver
  gives only that; how many processes run and how many are blocked;
  and, in words while it grows, how many programs the kernel has ended
  for want of memory. Under More: interrupts and context switches,
  forks, dirty and written-back memory, errors and drops of the network,
  fans, open files, compressed memory, each core's frequency, the time
  since start. Each is what the machine says and absent where it says
  nothing, as ADR 137 has it. Left out: power read through RAPL, which
  only root may read; the entropy pool, meaningless since Linux 5.18;
  and the space left on each disk, which can hang on a network mount,
  until it is read on a thread of its own.
- **A graph under the pointer.** Fine lines, a device pixel wide, from
  the reading under the pointer to the axis of time and to the axis of
  the figure, and beside it the details of that reading: its value, when
  it was taken, and the figures that go with it. Drawn in the window's
  own picture, at once, not as a tooltip, which waits. The keyboard has
  the same: a graph is a stop of Tab, Left and Right move the same lines
  a reading at a time, Home and End to the oldest and the newest,
  Escape puts them away; and what they point at is the graph's value
  for a screen reader. Show as tables puts each graph's readings as a
  table in its place. Nothing on a graph moves but the readings.
  Amended on 8 December 2026 (below): one moment for every graph, a line
  down each and its figure then in each graph's head; no box beside it.
- **A reading that took too long gives no shares.** The system's
  figures are read first, when a reading begins, and timed then; a
  reading of the processes that took longer than the time between
  readings, as one held up by a process stuck in the kernel, gives no
  process its share of the processor, as the first reading does not,
  rather than shares many times too high.
- **What the held order keeps is bounded.** While the order is held,
  ended processes keep their rows and new ones join at the bottom, up
  to a hundred rows so kept; past that the hold lets go once, and the
  rows are sorted again.
- **A question left up when the screens sleep is asked anew.** The
  click or key that wakes the screens reaches the window as any input
  does; told by the compositor that the user is back
  (`ext-idle-notify`'s resumed), the window's question takes no answer
  for its first half second again, as when it gets the keyboard back
  (ADR 111). Where the compositor does not tell, the gap is left.
- **A row is chosen by the process painted there**, not by its place,
  so a reading that arrives with the press cannot change what is
  chosen.
- **It draws when the compositor is ready for it**, after the last
  picture's frame, and a compositor slow to read is waited for, not
  taken for gone.
- **It has a desktop entry**, `omorfos-tasks.desktop`, by which the
  launcher finds it, and Ctrl+Q and Ctrl+W close the window, as where
  no titlebar is drawn for it there is no other way.
- **A reading pointed at stays that reading.** Pointed at from the
  keyboard, or chosen in a graph's table, it is followed as readings
  arrive, and points at nothing once it is older than the graph shows;
  the pointer's lines follow whatever reading is under the pointer, as
  readings move beneath it. A graph is known by what it shows, not by
  its place, so one coming or going before it moves neither the
  keyboard nor what is chosen in its table. Since 8 December 2026 the
  moment pointed at is one for every graph (below), and so this holds of
  it: the keyboard's stays that reading on every graph, and the
  pointer's is the reading under it.
- **The views, as built.** In the sidebar (8 December 2026, below), Up,
  Down, Home and End move the keyboard and Enter or Space shows the view
  it is on, so that walking them shows nothing by itself; a screen reader
  is to be told them as a list of which one is chosen, the same whether
  the sidebar is folded or not. Over the processes, the tiles share the width,
  and those that would cut a figure go from the last; a line under them
  says what the machine does not say. Each graph is drawn under its
  name and what it says now, which the chart itself does not write;
  the list of graphs scrolls by whole graphs. `g`, as in the terminal,
  is Show as tables wherever in the view of the resources the keyboard
  is but the search. A battery's charge is kept as a history of its
  own, for its graph.
- **The terminal's face takes no mouse.** Reporting the mouse takes the
  terminal's own selection, by which a number is copied; it is one more
  parser of untrusted bytes in the face meant for a hung session; and
  the console has no pointer without `gpm`. Its keys reach everything.

### Decided by the maintainer, 7 December 2026

- **A screen reader in the window, through AccessKit, comes after the
  window's views**, as a step of its own. It adds about fourteen
  crates, all MIT or Apache-2.0, among them a second version of
  `quick-xml`, which `cargo deny` refuses until it is listed under
  `skip` with what holds it back, and a thread of its own outside
  `omorfos_ipc::threads::start` (ADR 95), each to be justified then.
  Until it is, each widget says what a screen reader is to be told as
  a value, tested, and the window says in its About that a screen
  reader is served by the terminal's face.
- **The two views by chips** in the row under the titlebar: two views
  do not need a sidebar, and a folded one hides a stop of Tab (finding
  12 of the review). A sidebar comes with Settings. Amended on 8
  December 2026 (below): the views are a sidebar's, and the second reason
  was a misreading of finding 12, which is a rule for how a folded
  sidebar behaves, not a case against sidebars.
- **A process that ends while the order is held keeps its row**,
  marked as ended in words, until the order is let go or a hundred are
  kept.
- **The window re-arms its own question** when the screens wake, as
  above; the compositor is not asked to give a window the keyboard
  anew.
- **The launcher finds the task manager by its name.** Its desktop
  entry lists keywords, as the standard has them, for the launchers
  that read them; omorfos's launcher reading them is a step of its
  own.

### The look, decided 8 December 2026

The mocks' hierarchy and calm, in the theme's own sizes and colours, and
in parts of the window's own, `tasks` and what is in it, rather than the
password box's field and the question's buttons, which it had borrowed.
Each is a part of the theme, so a theme can change it from the first.

- **One gutter.** The window's ground is `tasks`, and its padding is the
  room at every side, from the theme: the search, the tiles, the table,
  the graphs and the foot all stand on it, the table's box at the same
  edge as the tiles', and the words in a heading within a pixel of the
  words in a tile, the tile's hairline being the pixel.
- **The search is quiet** (`tasks > input`): as tall as a control, no
  wider than the theme's `max-width`, a hairline round it, a magnifier
  before its words, and words that say what it
  searches, "Search by name, command or user", in
  `tasks > input::placeholder`, dim. The signs are Lucide's, drawn by
  `omorfos-icons` as every sign of omorfos is. The window opened with the
  keyboard in it, its caret shown and its ring, until 11 December 2026
  (below), since when it opens with the keyboard on the list: a field that takes
  typing is ringed whenever it has the keyboard, however it got it, by a
  click or as the window opened, as a browser's `:focus-visible` rings a
  text field, so that where the next key goes is seen before it is
  pressed. Asked by the maintainer on 8 December 2026, in their words:
  "The Searchbar on click, doesn't get highlight - that may be an a11y
  concern?"; it was ringed then only once a key had been pressed, as
  everything else is. A button, a chip, a row or a graph is still ringed
  only while the keyboard is used, as DESIGN.md has it: a key pressed
  brings the ring to it, and a press of the pointer puts it away, in
  every part of the window but the question: there the ring says where
  Enter goes, which is to be seen however the question was reached
  (ADR 111). At rest the search has no ground of its own, to be quiet,
  its edge and its magnifier saying it is a field; under the pointer it
  is raised, `--surface-raised`, the ground DESIGN.md gives a field.
- **Hold is a toggle** (`tasks > button`, `:checked` while held), drawn
  as the chips beside it are, a pill edged as what takes input is, with
  Lucide's `pause` 4 before its word, as an icon is from its label (and
  the magnifier from the search's words), the word the same either way,
  and as wide as its heavier word needs, so that nothing moves or is
  cut; held, it is filled with the accent and heavier, as the chip
  chosen is, so that it is told by more than its colour. Under the
  pointer the window's buttons, and the chips with them, are a step
  darker, not raised: End task's red on the raised surface of the dark
  scheme is 4.0 to 1, under the 4.5 text needs, and on the darker step
  5.8, and 4.8 in the light. DESIGN.md has this as the rule for an
  application's buttons and chips; the buttons of the compositor's own
  cards and boxes stay raised, as none of them is written in `--danger`.
- **The figures are tiles** (`tasks > tile`), each a card a step darker
  than the window, with a hairline, `--border`: its name small and dim,
  its figure large in the monospaced face (`tasks > tile > figure`), what
  goes with it small and dim under it, and its spark line across the
  tile's width under them. Four, decided with the maintainer on 8
  December 2026: the processor, memory, the busiest disk and the network,
  where the machine says it. Swap is no tile of its own: memory's second
  line says it beside all there is, "of 15 GiB, swap 4.5 GiB", or "of
  15 GiB" alone where there is no swap, and no swap is then nothing the
  head says is missing. What tasks waited for is left to its graph among
  the resources. The network's figure is all it moved a second, as its
  graph's head says it, and under it what went in and out, "in 1.0 MiB/s,
  out 512 KiB/s", so that four tiles are whole in a window 900 wide.
  Tiles that would cut a figure still go from the last.
- **What the machine does not say** is a footnote under the tiles, at
  their right, small and dim: "Not reported by this machine: network".
- **The table's headings** are captions, small, heavy and dim over a
  hairline, and a heading is never cut: each column is at least as wide
  as its heading and the sign of its order, measured, in whatever
  language. "Processor" is the share of one core, as `top` says it, so
  a process using two says 200%.
- **Its rows** are as tall as a control, raised under the pointer, the
  one chosen as above.
- **The foot is a bar** (`tasks > footer`), a hairline over it: what has
  just happened, or else "Choose a process to end it" while none is,
  at its left, and End task at its right, which, while it can end
  nothing, is dim, says so in the words beside it, and is passed by
  Tab. What the foot says is told to a screen reader too, as a value
  until one is served. Under a short list, the foot is still at the
  window's foot.
- **Each graph is a tile** too, titled (`tasks > tile > heading`): its
  name at the size of the rest, heavier and in the text's colour, at the
  left of its head, and what it says now in the tile's figure at the
  right, so that the two are read as a pair; then the graph, straight
  under them, 124 tall where featured and 88 under More, so that three
  featured graphs are in sight in a window 620 tall. What is written
  along its axes stays small and dim. Its line is the chart's own, 2
  wide, and the chart's padding is 4, 2 with the ring, so that the
  graph fills its tile. A tile's spark line, as a graph's, begins where
  its history does and is not stretched: over the first two minutes it
  fills from the right.
- **Show as tables** (amended on 8 December 2026, below: it is a row of
  the View menu) stands in the row of controls in the view of the
  resources, before the views: the views and Hold are where they are in
  the other view, so nothing moves under the pointer as a view is
  chosen, and it is as wide as the wider of what it says, so nothing
  moves as it is pressed. Tab goes as the row is read, the search, List
  and Grid, Show as tables, the views, Hold, then the graphs; where the
  window is narrow, the search gives them the room.
- **List or Grid** (amended on 8 December 2026, below: two rows of the
  View menu) (`chips > chip`, as the views are): two chips, one
  stop of Tab walked by Left, Right, Home and End, Enter or Space laying
  the graphs out as the one the keyboard is on says, each its word after
  Lucide's `rows-3` or `grid-2x2`, a matched pair of one frame, drawn 4
  before the word as an icon is from its label; `layout-grid`, already
  drawn, is the Super key's sign, and a sign stands for one thing. As a
  grid, as many graphs stand side by side in a row as the width holds,
  each as wide as the theme's `chart` `min-width` at the least, 320 with
  its tile's padding round it, in reading order, so that Tab reaches
  them as they are read; the featured and those under More in rows of
  their own, the list scrolled a row at a time; and where only one fits,
  it is the list, the choice kept. The choice is kept while the window
  is open, whichever view is shown. The chips stand in the row of
  controls before Show as tables, and only where the window is wide
  enough for two graphs side by side, 740 in the built-in theme: where
  they could do nothing and the row has no room for them, they go, as a
  tile or a column that does not fit goes, and are no stop of Tab; the
  keyboard on them as the window narrows goes on to Show as tables
  (since 8 December 2026 Grid is a row of the View menu, always there;
  where only one graph fits, it is the list, the choice kept, and, from
  the round after, Grid takes nothing there and List is ticked, below). Not
  in a row of the view's own, which would leave two featured graphs and
  not three whole in a window 620 tall; the search gives the room, 253
  wide in a window 900 wide in this view, its words cut short, and 320
  in the other.
- **A shade at an edge past which there is more** (`table > shade`), as
  ADR 123's cards have it: under the table's headings once its rows are
  scrolled, and at its foot while more are below; at the top and the
  foot of the list of graphs the same; each a glow round the middle of
  the edge, 24 deep, whole once scrolled as far, in `--shade`, the cards'
  colour. A part of the table's own, rather than the cards'
  `dialog.about > list > shade`, as the list of graphs already takes its
  bar from `table > scrollbar`: a theme that changes the cards' shade
  does not change every table's. On the solid ground of the window it is
  faint, as on a card: at its deepest 1.05 to 1 against the rows in the
  dark scheme and 1.16 in the light; it carries no state, which the bar
  says too.
- **Hairlines.** A tile's edge is `--border`, the design's hairline: in
  the light scheme `--border-faint` was 1.06 to 1 against the tile and
  1.18 against the window, and could not be seen; `--border` is 1.19 and
  1.33 there, and 1.62 and 1.53 in the dark. The axes of a graph are
  `--border` too, 1.19 against the tile in the light scheme, faint, as
  hairlines are meant to be; they carry no state, which 3 to 1 is asked
  of.
- **Not built:** the mocks' kind of a process beside its name, as
  "browser" or "terminal", which nothing the machine says supplies; and
  faint lines across a graph at half its height, which would be drawn
  in the colour the fine lines from the pointer are, and be taken for
  them.

### A sidebar, a View menu and the pointer, decided 8 December 2026

Asked by the maintainer on 8 December 2026, in their words: "I'd like to
revisit sidebar for this app, and fix the a11y bug identified. For
instance, Tab to a hidden button, should open up sidebar - temporarily,
until tabbed out maybe?"; "The choice between list and grid view - can
we move that to a 'sub menu' like the Files mock has? consistency."; and
"Should the cursor change when hovering over a button, clicking the
button, hovering over the text field, or hovering over graphs and
clickable list items? Should these cursor rules be made global, so that
we don't have to remember them?" Decided with them the same day, and
built so:

- **The views are a sidebar's**, `omorfos_ui::sidebar`, built once, for
  Settings and Files to use as they come: a column at the window's left
  under the row of controls, `sidebar` and `sidebar > item`, 160 wide in
  the built-in theme, as the mocks have it (`tasks-1-processes`,
  `tasks-2-resources`). The view shown is the accent's tint, heavier, and
  marked at its start by a bar of the accent, so that it is told by more
  than a tint. Its entries are one stop of Tab, after the row of
  controls, walked by Up, Down, Home and End, Enter or Space showing the
  view the keyboard is on, as the chips were.
- **What finding 12 asks of a folded sidebar.** The finding is a rule for
  how a folded sidebar behaves, not a case against sidebars: its entries
  stay stops of Tab, and where the keyboard comes to them the sidebar
  slides open over the content, nothing under it moving, and stays while
  the keyboard is in it; it slides away again as the keyboard leaves, by
  Tab or Shift+Tab or a press off it, and at Escape, which gives the
  keyboard back to where it was before. A press on an entry while it is
  open so shows its view and folds it away. A screen reader is told the
  entries as always, and whether the sidebar is folded. Under
  `reduce_motion` it is there and gone at once; otherwise it slides
  over the theme's `sidebar` transition, 180 ms, and away over the
  quicker one it has `:state(closing)`, 120 ms, as what leaves is quicker
  than what comes, drawn a frame at a time.
  DESIGN.md has this as the rule for any folded sidebar. Replaced on 11
  December 2026 (below): folded, it is a strip of its entries' signs,
  which never go out of sight, and only its button opens it over the
  content.
- **Its button stays in sight**, at the start of the row of controls,
  over the sidebar, as the mock's ≡ at the top left of the content does
  (`tasks-3-processes-with-the-sidebar-folded`): Lucide's
  `panel-left-close` while the sidebar is shown, `panel-left-open` while
  it is folded, so that its sign says what a press does, and ≡ is left to
  the View menu, as the Files mock has it. It folds the sidebar away or
  back, kept while the window is open (not across restarts, which was not
  asked); where the window has no room for the sidebar beside the
  content, it opens it over the content with the keyboard in it, as Tab
  did until 11 December 2026 (below). It is a sign alone, as on other desktops, and had no tooltip
  until 11 December 2026 (below), as no window of omorfos's own drew one;
  a screen reader is to be told
  its name, which says what a press does, "Hide sidebar" while the
  sidebar is shown or "Show sidebar" while it is folded (since 8 December
  2026, below: until then it had no words), and whether the sidebar is
  folded.
- **The sidebar folds by itself where the window is narrow**: where the
  window is narrower than the sidebar and the content's least width, the
  theme's `tasks` `min-width`, 560, so 720 in the built-in theme; it comes
  back as the window widens, unless it was folded by its button. Folded,
  it is its strip since 11 December 2026 (below).
- **The search stays in the row under the titlebar**, as ADR 128's
  protocol is not built, across the content's width to Hold, no longer
  held to a `max-width` by the built-in theme, which a theme may still
  set: the room the chips took is the search's.
- **What the sidebar costs.** Beside it, the content of a window 900
  wide is 740: two graphs still stand side by side in a grid there, as
  they did at 740 before; and of the four tiles over the processes three
  are whole, the network's going first, as a tile that would cut its
  figure goes, as the mock shows three; folded, all four are back.
- **List, Grid and Show as tables are a View menu**, `omorfos_ui::menu`,
  as the Files mock has it (`files-4-the-view-menu`): a button at the end
  of the row, Lucide's `menu` before its word View, opens a menu under it
  titled View, with List and Grid, the one chosen ticked at its end and
  its sign in the accent, so that the tick is never the only sign, and,
  after a line, Show as tables, ticked while it is on, its words the same
  either way. It is drawn with the theme's `menu`, as the compositor's
  menus are, with a heading, `menu > heading`, new: a menu of a program
  is the menu of a titlebar. Enter, Space or Down on the button open it
  with the keyboard on the layout chosen; Up, Down, Home and End walk it;
  Enter or Space choose and close it; Escape closes it and gives the
  keyboard back to the button; a press off it closes it and does nothing
  else; Tab closes it and goes on. `g` still shows the tables, the menu
  open or not. In the view of the processes it has nothing to offer, and
  is not there. Amended on 14 December 2026
  ([ADR 139](0139-drawing-only-what-changed.md)): it is there too,
  holding how often the machine is read, alone.
- **The menu is drawn in the window's own picture**, as the question is,
  and not as an `xdg_popup` through `omorfos_shell::popover`: that hangs a
  popover from a layer surface only, a window's events carry no serial to
  grab with, and the pointer's events over a second surface would reach
  the window as if over its own. Drawn in the window it is there at
  once, can be tested on pixels, and needs nothing of the compositor. So
  it cannot reach past the window's edge, and is held within it; a press
  outside the window, which the window is not told of, does not close it,
  but the keyboard leaving the window does; and as nothing is behind it
  to blur, it is solid, as glass is where it cannot be blurred. Neither it
  nor the sidebar over the content casts a shadow yet, as a canvas cannot
  draw one; each has its edge.
- **Hold stays in the row**, before View in the view of the resources and
  at the end of the row in the other: so it moves by View's width between
  the views, which are chosen in the sidebar, under no pointer resting on
  Hold. View at the end of the row is where the Files mock and other
  desktops put a window's menu. Amended on 14 December 2026
  ([ADR 139](0139-drawing-only-what-changed.md)): View is in both views,
  and Hold stays where it is between them.
- **The chips and Show as tables' button are no longer the window's.**
  `omorfos_ui::chips` and the theme's `chips > chip` stay, for what
  chooses one of a few, as dark, light or auto in quick settings; and
  `tasks > button` is still Hold's, View's, End task's and the sidebar's
  button's. Nothing promised is taken away.
- **The pointer's shapes are the desktop's rules**, in DESIGN.md: the text
  beam over a field, the arrow over a button, a chip, an entry of a
  sidebar or a menu, a row, a heading and a graph, the hand over a link
  alone, the arrows of resizing where something drags to resize, the
  closed hand while dragging; pressing changes nothing. They are kept by
  how the parts are built: each widget of `omorfos-ui` says the shape
  over it (`omorfos_ui::Pointing`, as `field::POINTING`), the window says
  which part the pointer is over, every part named in one place so that
  none can be left without one, and after every turn has
  `omorfos_shell::window::Window::point_as` take it, which asks the
  compositor only when it changes. In this window that is the text beam
  over the search and the arrow everywhere else. The launcher, the boxes
  that ask and the lock screen draw on surfaces of their own, not a
  `Window`, and set no shape: they get none of this for free.

### The window's ground, a grid that is a grid, and one moment for the graphs, asked 8 December 2026

Asked by the maintainer on 8 December 2026, after trying the window
again, in their words: "The window titlebar seems a shade darker than
the body background - ideally we should make them unified for omorfos
own apps."; "the grid is a lie if the window is small enough. should we
set min size for that app? and not lie about grid being grid?"; "Set
grid by default."; "Hovering over a graph causes the tooltip cover the
graph - not good. Can we draw that tooltip somewhere else? like below
or side of the graph - even if it's outside of the window?"; and "when
hovering a graph, all graphs get the lines drawn at the same timepoint
so that it's easier to compare each graph". With them, that the button
that folds the sidebar have words for a screen reader, and that the
pointer's shapes be had by the launcher, the boxes that ask and the
lock screen too. Decided with them the same day, and built so, but the
first, which is measured below and left to them:

- **The window's ground stays solid, for now: glass under it fails the
  contrast DESIGN.md asks.** (The first of the ways below was chosen the
  same day, and is built: below.) What was preferred: omorfos's own windows
  paint their ground as the titlebar's glass, `--glass-thick` with the
  keyboard and `--glass-thick-dim` without, and ask for what is behind
  them blurred as any program may, so that titlebar and body are one
  sheet. Nothing of the compositor is in the way: it offers
  `ext-background-effect-v1`, the standard, beside KDE's (ADR 64), and
  tells a program through it whether it may have blur at all, as where
  `reduce_transparency` is on, so that the window could be solid then;
  the shell's buffers have alpha, and the window is told when it has the
  keyboard. What is in the way is what is written on the ground itself,
  measured as the theme's test does, over an ordinary grey behind it and
  over the worst, a white window in the dark scheme and a black one in
  the light, with the test of the window's marks made to do so (it took
  the ground's colour as it is, which glass would have passed without
  being measured): on `--glass-thick` the edge of the search and of every
  button, `--border-strong`, is 2.73 to 1 at worst in the dark scheme and
  2.98 in the light, under the 3 asked of what takes input; End task, in
  `--danger`, is 3.38 and 4.19, under 4.5; on `--glass-thick-dim` the
  edge is 2.91 in the dark scheme (3.18 in the light, which passes), and
  End task 3.61 and 4.47. Text and dim text pass (8.5 and 4.5 at
  worst in the dark). So glass under them would have to be 93% thick in
  the dark scheme and 92% in the light, thicker than the titlebar's 84%
  and 89%, and the two would still not be one sheet. What could be done,
  each the maintainer's to choose: a thicker glass for windows, the
  titlebar's and omorfos's grounds alike, 93% and 92%, which makes every
  program's titlebar less of glass; the controls and End task on solid
  grounds of their own on a ground of glass, which changes how they look
  and still asks 3 to 1 of their edges against the glass beside them; a
  brighter `--border-strong` and `--danger`, which changes every part
  edged or written in them; or the titlebar of omorfos's own windows made
  solid, which needs the compositor to know which windows are omorfos's,
  a case of its own refused here. Whichever is chosen, the search and the
  buttons are to stand on the titlebar's glass anyway once ADR 128's
  strip is built, and meet the same numbers then. Not built: the window
  paints `tasks` solid, as before. The blur a program asks for is the
  `window` part's, 24 px, and the titlebar's is `--blur`, 32 px: one sheet
  would want the two the same too.
- **The window is kept no smaller than it works**, as the compositor is
  asked through `xdg_toplevel.set_min_size`: as narrow as the content's
  least, the theme's `tasks` `min-width`, the sidebar then folded away by
  itself; and as tall as the taller of the views needs there, the row of
  controls, the head of figures, the table's headings and three rows,
  and the foot, or the row of controls and a featured graph; 560 by 382
  in the built-in theme, worked out from the theme's sizes as the window
  opens, where it was 400 by 300 written in the code. Since 11 December
  2026 (below) the content's least stands beside the folded sidebar's
  strip: 609 by 382.
- **A grid that is a grid.** The graphs are a grid as the window opens.
  Where two cannot stand side by side, they are the list, whatever was
  chosen, and the View menu says so: List is ticked, as what is shown,
  and Grid is disabled, `menu > item:disabled`, new, as the compositor's
  menus had no row that takes nothing: dim, its sign too, never lit, the
  arrows passing over it and the pointer on no row over it, and told to a
  screen reader as taking nothing. The menu opened from the keyboard
  starts on what is shown. The choice is kept: once the window is wide
  enough again, the grid is back, ticked. The menu never ticks what is
  not shown.
- **One moment for every graph, and nothing over any.** The pointer over
  a graph points at the reading it is nearest, as before, but that is a
  moment of all of them, as every graph's readings are taken together:
  every graph shown marks it with a fine line, `chart > crosshair`, a
  device pixel wide, down from the top of its readings to its axis of
  time, and its head says its figure then in place of its newest, with
  when that was before it, small and dim, "40 s ago" or "1 min 5 s ago",
  so that all can be compared at once and nothing covers a line. A graph
  that read nothing then says when alone. Memory and swap say what was
  in use alone, all there is being the top of their axes, so that when
  fits beside it in a tile of a grid. The graphs in sight take the room
  of the widest figures written along their axes, so that their axes,
  and the moment's line, stand in one column down them. The pointer
  leaving the graphs, as onto the room between two, or Escape, puts the
  moment away and the newest figures back. The keys that moved a graph's
  reading, Left, Right, Home and End, move the one moment on whichever
  graph has the keyboard; it is the keyboard's until the pointer moves,
  whichever graph the pointer rests on. As readings come, the keyboard's
  moment stays that reading on every graph, its "s ago" growing, until it
  is older than the graphs show; the pointer's is the reading under it,
  found again as each reading is drawn, so that the line stays under the
  pointer and its time is the same. The box beside the reading is gone,
  and with it what it said besides the value: each core's share, what
  memory was cached or dirty, what each disk read and wrote and the like,
  which a screen reader is still to be told of the graph the keyboard is
  on, after its value and when, and which each graph's table has line by
  line. `chart > readout` is drawn by nothing now; it stays a part of the
  theme, as one a theme may name. Nothing of it moves by itself, so under
  `reduce_motion` there is nothing to still.
- **The button that folds the sidebar has words**: "Hide sidebar" while
  the sidebar is shown, "Show sidebar" while it is folded away, as its
  sign says what a press does, to be told to a screen reader with whether
  the sidebar is folded.
- **The pointer's shapes for the launcher, the boxes that ask and the lock
  screen** are a step of their own on the roadmap: what has the pointer
  take a shape is lifted out of `omorfos_shell::window::Window` into a
  piece of the shell they use too, with `omorfos_ui::Pointing`.

### The window's glass, chosen 8 December 2026

Chosen by the maintainer on 8 December 2026, of the ways above: the
first, titlebar and the window of omorfos's own one sheet, the glass of
every titlebar made as thick as the window's marks need, the least that
passes the contrast tests over the worst ground, measured; the window
asking for what is behind it blurred through the protocol the compositor
offers, as far as behind the titlebar, and solid where blur is off;
built in `omorfos-shell` and `omorfos-ui`, so that Settings and Files
have it by using the window. With it, that the row of the View menu that
takes nothing say why, in words, and be told so. Built so:

- **A window's glass**, `--glass-window` with focus and
  `--glass-window-dim` without, used by every titlebar,
  `window > titlebar` and `window:focus-within > titlebar`, in place of
  `--glass-thick` and `--glass-thick-dim`, which stay, at 84%, for what
  floats and for themes that name them. Measured as the theme's test
  measures, the least whole percent at which every mark of the task
  manager's window is seen on it over the worst behind it, each a step
  less failing it: 93% (237 of 255) with focus and 91% (232) without in
  the dark scheme, 92% (235) and 98% (250) in the light. End task's
  `--danger` sets each: 4.54, 4.61, 4.51 and 4.59 to 1 over the worst.
  The edges of the search and the buttons, `--border-strong`, are 3.67,
  3.72, 3.21 and 3.27 there; dim text 6.06, 6.15, 4.92 and 5.01. The
  light scheme's titlebar without focus was 97% for dim text, and is
  98% for End task on the dimmer cream. The dark one without focus could
  be 93% as with it, for a pair; it is the least that passes, 91%.
- **The ground is the titlebar's glass, read by the window.**
  `omorfos_shell::window::Window` binds nothing itself but is handed
  `ext_background_effect_manager_v1` with the rest of what it is made
  with; it asks for what is behind the whole window blurred, the region
  made again only as the window's size changes, and the compositor keeps
  it to the window proper and its rounded corners (ADR 64). It knows
  whether it has focus, as below, and whether the compositor says a
  program may have blur, as the Blur bit says whatever else a newer
  compositor says beside it, and says what the program is to paint under everything,
  `Window::ground`, a `Ground` whose colour is the theme's
  `window > titlebar` with focus or without, as it is, or solid where
  nothing behind is blurred; and it is drawn again, `Event::Draw`, as
  that changes. A theme that changes the titlebar changes the window's
  ground with it. KDE's protocol is not asked through: it never says
  whether blur may be had, so the ground would be solid all the same.
- **Focus is the desktop's, as the titlebar's is.** The ground was
  first made to follow the keyboard, `wl_keyboard`'s enter and leave,
  while the titlebar follows the desktop's focus; and the compositor
  gives the keyboard to the launcher, a menu held open or a panel that
  was clicked without the desktop's focus moving, so that with the
  launcher open over the task manager its body dimmed under a titlebar
  that did not: a seam, found by the review of the round. The window
  goes by xdg-shell's `activated` instead, which the compositor already
  told every window written for Wayland, set where the desktop has
  focus on it (`Role::arrange`), its states waiting with its size until
  the program has drawn what it was told last (ADR 72): the ground is
  taken from what a configure says once the surface is configured,
  with its size. The titlebar dims at once and the body as the program
  draws, a frame or two after; a program that is stuck dims no more than
  it draws. The keyboard's enter and leave are still told the program,
  `Event::Focused`, which what it rings and the menus it opens go by.
  Nothing relied on `activated` not being sent: the tests of windows
  already asked for it.
- **The window follows the theme while it is open.** A theme edited, or
  the scheme turning by the sun, is drawn by the compositor in the
  titlebar at once; the window read it once, as it opened, and its
  ground stayed in the scheme it opened in under the titlebar in the
  other. Asked by the maintainer on 8 December 2026, it follows the
  configuration as the panel and the notifications do, `Store` and
  `Following` and the scheme's steps, `Store::at`, built once in
  `omorfos_shell::theming::Theming` for Settings and Files to have: it
  sleeps until the directory changes, or the scheme's next step, and
  draws itself in the theme in effect. What was measured in the theme it
  opened in, the least widths of its headings, is measured again; the
  sidebar slides as far and as long as it did, and the least size it
  asked the compositor for is kept, until it is opened again.
- **Solid, and where the titlebar is solid too.** Where the compositor
  says no program may have blur, the ground is its glass solid. With
  `reduce_transparency` the compositor draws every glass solid, the
  titlebar's among them, and the two are one sheet still; where only the
  theme gives programs no blur, `window { backdrop-filter: none }`, the
  titlebar keeps its own blur over the solid window, as the theme takes
  no more than that.
- **The row chosen's solid tint follows the surface.**
  `--accent-tint-solid` is not written in the built-in theme but worked
  out as a theme is read, `--accent-tint` laid on `--surface`, so that a
  theme that changes the surface has the row chosen laid on its own, as
  long as it does not name the variable itself.
- **One blur.** What is behind a program that asks is blurred as far as
  `--blur`, 32 px, the titlebar's: the `window` part's `backdrop-filter`
  was 24 px, and is `blur(var(--blur))`, for every program that asks,
  Ghostty and KDE's among them.
- **The task manager stands on it.** `tasks` and `table` have no ground
  of their own in the built-in theme; a theme may give them one, painted
  over the glass. The tiles, the sidebar, a row under the pointer and the
  View menu stay solid. Measured on the glass, the edge of the row chosen,
  `--border-strong` on `--accent-tint` seen through, was 2.91 to 1 over
  a white window in the dark scheme at 93%, and 2.83 over a black one in
  the light scheme without focus at 99%, under 3 at any thickness: that
  mark was seen only because the table had been solid. The row chosen
  is on the accent's tint laid on the surface, solid, a variable made
  with the accent's others, `--accent-tint-solid`, so that the rest of
  the table is the window's glass. `--accent-tint` stays for what is
  tinted on solid ground.
- **The disabled Grid says why**: "needs a wider window", after its
  word, in its dim colour, so that it is not told by its colour alone, and
  told to a screen reader with the row (`MenuRow::disabled`), as
  `omorfos_ui::menu::Entry::disabled` is now why a row takes nothing, not
  whether: a row cannot take nothing without saying why.

### The sidebar's signs, folded to a strip, and the search quiet at open, asked 11 December 2026

Asked by the maintainer on 11 December 2026, after trying the window,
in their words: "search shouldn't be targeted/focused by default - or
should it?"; "sidebar hiding and expanding - let's animate that please";
"sidebar toggle, also toggles the search bar - probably no reason for
that..."; "shouldn't buttons have the 'pointer' coursor?"; "can we add
icons to the options in the sidebar? and can collapsing the sidebar
leave the icons and allow for them to be clickable, but also have
tooltip when hovered over?" Of the search, they had asked on 8 December
"for the focus and ring whenever it's active - a11y reasons, but I am
unsure if it should be active by default. I'm leaning towards it not
being focused by default"; of where it stands, "I'm leaning towards
staying put". Decided with them the same day, and built so:

- **Each entry has its sign**, Lucide's `list` before Processes and its
  `activity` before Resources (`Sign::Tasks`, `Sign::Activity`), drawn as
  far from the entry's start as from its top, 8 in an entry of 32, as a
  menu's are, and its words as far after it; the widget draws them
  through what its caller hands it, as `omorfos-ui` cannot read the
  signs.
- **Folded, the sidebar is a strip of its signs**, beside the content and
  never out of sight: each entry square, as tall as `sidebar > item`, the
  strip as wide as that within the sidebar's padding and edge, 49 in the
  built-in theme, with no part of the theme of its own. Its entries are
  pressed, and walked by the keyboard, as open, so that finding 12's
  rule is kept by their being seen: the keyboard coming to them opens
  nothing, and the slide over the content of 8 December goes. Where the
  window has no room for the sidebar open beside the content, it is its
  strip by itself, and its button opens it over the content, nothing
  under it moving, until an entry is chosen, the keyboard leaves it, a
  press lands off it, or Escape, which gives the keyboard back to where
  it was.
- **Its words in a tooltip**, `omorfos_ui::tooltip`, the panel's, drawn
  on the window's own picture: against the strip, level with the entry,
  once the pointer has rested on it half a second, and at once on the
  entry the keyboard rings, by `omorfos_shell::tooltip::Resting`, as ADR
  117 has a tooltip; it stays while the pointer is on it, as on what it
  is of, and goes at a press, until the pointer leaves, and at Escape,
  which does nothing else then. The button that folds the sidebar has
  one too, under it, of what a press does, "Hide sidebar" or "Show
  sidebar", as DESIGN.md has a sign alone have. The window wakes when a
  tooltip is due, though nothing else happens.
- **It folds and opens as it moves**, over the theme's `sidebar`
  transition, 180 ms, opening, and the quicker one it has
  `:state(closing)`, 120 ms, folding, and at once under `reduce_motion`:
  the content beside it is laid out again a frame at a time, as wide as
  is left, and the signs stay where they are, so that only the words
  come and go, cut at the entry's edge while it moves rather than ended
  with an ellipsis. A window opened too narrow for it open shows its
  strip at once rather than folding as it opens.
- **The search stays put**, after the button that folds the sidebar,
  across to Hold, as the sidebar folds and opens: no longer over the
  content's start, which it lined up with only while the sidebar was
  open.
- **The window opens with the keyboard on the list**, nothing ringed
  until a key is pressed, and what is typed there searches, the keyboard
  staying on the list, as it did already; the search, brought the
  keyboard by a click or Tab, is ringed as before.
- **The pointer over a button stays the arrow**, as decided on 8
  December 2026 and as GNOME, macOS and Windows have it; the hand stays a
  link's.

## Alternatives

- **A toolkit that exists for the window.** Refused by ADR 34.
- **The details of a graph as a popover.** A popover hangs from a layer
  surface, and following the pointer would ask the compositor for every
  move; drawn in the window it is at once, and can be tested on pixels.
- **Mouse in the terminal.** Above.
- **The View menu as an `xdg_popup`.** Above: `omorfos_shell::popover`
  hangs from layer surfaces alone, and the window would need serials and
  its events told apart by surface first.
- **The sidebar's place kept, pushing the content aside, as Tab opens
  it.** The content would reflow under the keyboard and the pointer at
  every Tab through it; over the content, nothing moves.
- **What is said of a reading in a box below the graph or beside it,
  even outside the window**, as asked. Below or beside, in a list or a
  grid, it covers the graph next to it, the line the maintainer wanted
  to compare it with; outside the window it is an `xdg_popup`, which
  `omorfos_shell::popover` does not make for a window (the View menu, as
  above), and which would follow the pointer by asking the compositor at
  every move. The heads say it where nothing is covered.
- **A moment of each graph's own**, as before. Comparing two graphs at a
  time then takes the pointer to each in turn, and the readings move
  meanwhile.
- **The line kept under the pointer's x as readings come, the moment
  moving off it**, or the moment kept and the line sliding left from under
  a resting pointer. The pointer's moment is the reading under it, as it
  was the reading under it before; the keyboard's is a reading, which
  stays.
- **Glass under the window at the titlebar's 84%**: above, it fails the
  contrast of the window's own marks.
- **The window's glass thick enough for the row chosen on its tint**:
  95% with focus in the dark scheme, 97% in the light, and never, at any
  thickness, without focus in the light scheme. Glass that thick is not
  glass, and it would still fail.
- **The table kept solid on the glass**: a box of `--surface` with no
  edge within the window, over a white window behind as different from
  the glass round it as the titlebar was from the body, the seam this
  was to take away.

## Consequences

- `omorfos-tasks` links what draws a window, though its terminal's face
  loads none of it.
- Since 12 December 2026 the window reuses its buffers and paints again
  only what changed where it is scrolled or the moment moves
  ([ADR 139](0139-drawing-only-what-changed.md)); the trial of
  scrolling of ADR 34, with ten thousand rows, is still to be made, and
  its numbers written here.
- Until AccessKit is added, Orca reads nothing of the window.
- Since 8 December 2026 what goes with a reading besides its value is
  not drawn: the graphs' heads have room for a figure and when, not for
  each core.
- Since 8 December 2026 the window's ground and its titlebar are one
  sheet, and every program's titlebar is thicker glass, 93% and 92%,
  than what floats; every program that asks for blur has 32 px of it.
- Since 8 December 2026 the window follows the theme while it is open,
  with the scheme and the accent, its ground with its titlebar, and its
  transitions shortened at once where `appearance.reduce_motion` is
  turned on; the sizes it asked the compositor for as it opened, how far
  and how its sidebar slides, motion reduced or not, and how long the
  user is to do nothing to be taken to be away (`idle.screen_off`) are
  as it opened until it is opened again. While its configuration cannot
  be watched, as where there is none, it is read again at most once a
  second, however often the window turns, and a watcher that can no
  longer be read is let go, said once, and the configuration looked at
  each second instead, watched again where it can be; the
  panel's is read again at every turn, which is on the roadmap to be
  looked at.
- Since 11 December 2026 the content is laid out again a frame at a time
  while the sidebar folds and opens, about a dozen times in each.
- Since 11 December 2026 the window is 49 wider at the least, for the
  sidebar's strip beside the content.
- Since 8 December 2026 the window's ground follows `activated`, and so
  dims a frame or two after its titlebar, as its program draws.
