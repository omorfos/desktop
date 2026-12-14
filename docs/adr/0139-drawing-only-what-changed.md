# 139. Drawing only what changed

- Status: accepted
- Date: 2026-12-12
- Amends: [ADR 138](0138-the-task-managers-window.md), whose window was
  to reuse its buffers and draw only what changed
- Takes up: the maintainer's ask of 11 December 2026, after trying the
  task manager's window: that it uses too much of the machine, and lags
  as its graphs are hovered and its lists scrolled; and their choice of
  12 December 2026, of the ways it could use less, to redraw only what
  changes; and their asks of 14 December 2026, after trying it: that
  every share of the processor said 0% for the first two seconds, that
  the machine be read every second unless another pace is chosen, and
  that the pace be chosen in the view of the processes too

## Context

Sampled once a second on the maintainer's laptop, 3840 by 2160 pixels at
a scale of 2, the task manager's window took about 60% of a core while
its table was scrolled, 45% while its graphs were hovered and 95% while
they were hovered maximised, and the compositor 13 to 19% meanwhile.
Each frame cost three times over:

1. **The whole window was painted**, 41 to 51 ms at that scale once
   `omorfos-ui` drew faster (filling a row at once, a stroke measured
   only near each line, each text's width kept), and nearer 64 ms on
   glass seen through, where every pixel of the ground is mixed.
2. **The whole picture was handed over**: a file of shared memory made,
   33 MB written into it, a pool and a buffer made over it, and all of
   it said to have changed.
3. **The compositor took all of it in again**: Smithay keeps a texture
   for each surface, and takes in only what a commit says changed, so
   it would have taken in less had it been told less.

Moving the pointer along a graph changes nothing but the moment marked:
a fine line on each graph in sight, and the figure each graph's head
says then. Scrolling changes nothing but the table, or the list of
graphs.

## Decision

- **A window of `omorfos-shell` keeps the buffers it draws in**, up to
  three, each with its file of shared memory, released by the
  compositor before it is used again. `Window::draw` is told where the
  picture changed: it writes there, and wherever else that buffer is
  behind, row by row through the file (`FileExt::write_all_at`), never
  mapping it, as `omorfos-shm` writes on the compositor's side
  (ADR 115); and says only that as damage. Told nothing, it takes the
  whole as changed, as before. More than 16 areas behind are taken as
  the rectangle round them: writing the 39 small areas a hover makes, at
  that scale, took 8.7 ms on tmpfs, the rows of the list round them
  6.5 ms, the whole picture 10.6 ms. A buffer of another size is
  destroyed once it is released.
- **A canvas of `omorfos-ui` may be kept to areas** (`clip_to`): drawn
  on only there, each pixel there as it is drawn without them. Three
  things write a canvas's pixels, a pixel, a run of a row and a row of
  another canvas, and each keeps to the areas; so whatever draws on it,
  box, stroke, text or picture, is kept to them without knowing.
  Overlapping areas are kept to the rectangle round them, so that no
  pixel is drawn twice. What works a pixel at a time, a box's corners
  and shadow, a stroke's nearness, a graph's fill, goes through a
  rectangle of the areas at a time; text, and a picture drawn over,
  that reach none of them are not set or drawn at all; and a canvas
  drawn over one kept to areas, as a graph is over the list, is kept
  (`clip_as`) to as much of them as it lands on.
- **The task manager keeps its picture**, and paints it again in part
  where only these changed:

  | What changed | Where it is painted again |
  |---|---|
  | The moment, as the pointer moves over the list of graphs | Each tile's head, and where the moment was and is marked on each graph in sight, with a margin of two units for the rounding of each canvas it is drawn through |
  | The table, scrolled by the wheel | The table |
  | The list of graphs, scrolled by the wheel | The list |
  | A reading, every second unless another pace is chosen | In the view of the processes, the head of figures and its notes, the foot, and of the table, where it has as many rows as before and is as far down, only the rows whose look changed, as far round as a row's outline reaches, or else all of it; in the other, inside each tile in sight, from its head to its graph's foot, and what the list says between them |

  Anything else, or one of these while a menu, a question, a tooltip or
  the sidebar over the content is shown, or the sidebar moves, paints
  all of it, as before. So does the moment moved by a key, which moves
  the keyboard's ring with it. A reading that lays it out otherwise, as
  by bringing a graph or taking one away, even out of sight, where the
  list's bar says it is longer, is painted again whole straight after
  being painted in part, as what was painted is then found to stand
  elsewhere.
- **How wide each line is, and how it was drawn, is kept only where
  nothing drawn is secret.** The task manager draws the same words each
  time it is painted, and keeps their widths and, for each line, each
  pixel its drawing blended and how (`Text::keeping`), drawing it again
  by blending the same; no more than 4096 widths, of no more than
  256 KB, and some 4 MB of lines drawn since the older were let go of,
  and as much of those older, until each is drawn again or let go of,
  each counted with its font's name and some 256 bytes for keeping it,
  so that lines that draw nothing, or a theme's long name of a font, are
  held to it too; none of a line longer than 512 bytes. Every other
  `Text` keeps none, nor even gathers how a line was drawn: the boxes
  that ask for a password measure and draw what is typed, which the eye
  shows as it is, and one kept would stay in memory after the field is
  wiped, as long as the program, which for omorfos-ask is the session (ADR 48; found by the security review of this change).
- **A row's look is what it says, whether what it is of has ended, and
  its states** (`table::looks`), kept for each row in sight as it was
  last painted, hashed with keys of the window's own, so that no process
  can be named to look as another row did. A row whose look changed and
  yet hashes as before, by a chance of one in 2^64 for each row and
  reading, is left as it was until it changes again or the window is
  painted whole: the price of keeping 8 bytes for each row rather than
  what it says. Where more than half of them
  changed, the table is painted again as one part, which costs less to
  keep to than a part for each run of rows. What a table with no rows
  says instead changes only with the first reading, which lays the
  window out anew, and so is painted whole.
- **What would not be seen is not worked out.** A line whose rows
  reach none of the areas kept to is not measured, nor a row of a
  table's words; the shades at a list's edges are not made where
  neither is in sight, and are kept once made (`scrolling::Shades`), as
  working one out takes each of its pixels; a table is kept to the
  areas of the canvas it is drawn on, as a graph is; and a run of eight
  pixels of nothing, drawn over a canvas, is left as it is, as each of
  them would be.
- **A part is painted straight onto what holds it** (`painting_at`):
  the table, the list of graphs, and each graph on the list, each of
  which was painted on a canvas of its own as large as itself, made
  clear, and drawn over what is under it. Each is given the canvas it
  stands on as one of its own size, counted from its own corner, the
  pixels it begins at as far in as that canvas was drawn over at, and
  kept to as much of itself as that canvas would have landed on. What
  is drawn wholly opaque, or over nothing, comes out as it did to the
  byte; what is drawn partly opaque over something is mixed into it at
  once rather than into nothing first, and may differ by one in a
  channel. The room under a graph's line is filled a run of a row at a
  time, not a pixel at a time down each column; a column under two
  pieces of the line, as where readings were not in order, is filled
  once, from the higher, where it was filled twice.
- **The machine is read every second**, unless the View menu chooses
  every two or every five (the maintainer's choice of 12 December 2026,
  of the ways a reading could cost less, at first every two seconds; and
  every second since their ask of 14 December 2026): in the view of the
  resources in rows apart from those of how the graphs are shown, and
  in that of the processes, which has no graphs to show otherwise, the
  menu's only rows, so that the pace is chosen in either view; the one
  chosen ticked, kept while the window is open, as the rest are. The
  reading thread is told a pace as it waits, and keeps it from the start
  of the last reading. A graph still spans the last two minutes, its
  readings standing at the times they were read, so fewer of them stand
  in it. The terminal reads every second, as before.
- **The second reading follows the first a quarter of a second after
  it** (`readings::WARM_UP`), in the window and in the terminal, each
  counted from when its processes were begun, or as soon as the pace
  where that is sooner: what is counted between two readings,
  as a process's share of the processor, is not there at the first, and
  a share of none was shown for a whole pace, as 0%. A process's ticks
  are hundredths of a second, so a share counted over a quarter of one
  goes in steps of 4% until the next reading counts it again, a second
  later; half a second would give steps of 2% for twice as long a wait.
  Where reading the processes took longer than half the warm-up, the
  second waits twice as long as that took, so that one taking as long is not
  late, which would leave every share out again. A share worked out
  over the time each process has run, as `ps` says it, would be there at
  once, but would show a process busy long ago as busy now.
- **Painting in part is painting whole, kept to the parts.** All of the
  painting is done as before, on the kept picture kept to the parts and
  made clear there first; nothing is drawn by a second way that could
  come to differ. The tests hold each partial path to this: the picture
  painted in part, and then the same painted whole, are the same to the
  byte, at a scale of 1, 1½ and 2, on glass seen through, where a part
  painted over what was there and not over nothing would show; and each
  pixel that changed lies in what the window was told changed, which is
  all it writes and says.

## Consequences

- At 1920 by 1050 units at a scale of 2, on glass, moving the moment
  paints in 12 ms where the whole took 64 ms, as filling with a colour
  seen through mixes a run of like pixels once. With 300 processes, at
  the quickest of three runs, a reading painted again takes 16 ms in
  the view of the resources and 15 ms in that of the processes, where
  each took some 35 ms, and the whole 25 ms and 17 ms. That is some
  1.5% of a core while it is only looked at, without reading the
  machine, or writing and showing the picture.
- Measured as a mean over 200 readings, not the quickest, at that size
  and scale with 300 processes: 23 ms in the view of the resources, and
  in that of the processes 15 to 19 ms where the order of the rows
  changes, as sorted by the processor, a few busier processes moving
  every row under them, and 8.7 ms where it holds, as sorted by name.
  Each part painted straight onto what holds it, and the fill by runs,
  a reading takes 17 to 21 ms where it took 33 in the view of the
  resources, with its figures changing, and in that of the processes 5
  to 6 ms where it took 7, or 7 to 10 where it took 11 with rows moving,
  over runs of the same tree. What is left of the resources is writing
  most of the picture's pixels some five times: made clear, the ground,
  each tile, each graph's box and its fill, each solid or over solid;
  20 ms a reading is some 1% of a core at a reading every two seconds,
  and some 2% at one every second, as the window reads as it opens
  since 14 December 2026; in the view of the processes some 0.3% and
  0.6%.
- For a quarter of a second or so after the first reading, longer where
  the processes are slow to read, every process's share of the
  processor still says 0%, as one not yet counted does.
- Lines kept as drawn take up to some 8 MB of the task manager's
  memory, and the shades of its lists a few more, made once.
- The window keeps its picture as well as its buffers: at that size and
  scale 33 MB for the picture, and up to three files of 33 MB of shared
  memory, which are not mapped and so are not counted in its resident
  memory, as the picture made anew each frame was.
- Something new shown, that changes on its own, is painted whole until
  it says where it changed. A path that says too little is caught only
  by a test that paints it both ways; one is written for each.
- Fling-scrolling a long table is not yet measured with ten thousand
  rows (ADR 34, ADR 138).

## Alternatives considered

- **A kept picture of each graph without its moment's line**, the line
  and the heads drawn over copies of them: the ground, each tile's box
  and the list drawn over the window are still paid each frame, some
  10 ms at that scale, besides 17 MB of pictures, and a second way of
  drawing a graph that could come to differ from the first.
- **Mapping the shared memory**, to write the picture where it lies:
  needs `unsafe`, refused but for PipeWire's buffers (ADR 41).
- **Damage said without buffers kept**: the compositor takes in less,
  but the window still writes all of a new buffer each frame.
