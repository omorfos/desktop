# 137. The task manager reads the system, and shows it twice

- Status: accepted
- Date: 2026-12-06
- Takes up: the roadmap's task manager (stage 7, wish 8), with
  [ADR 34](0034-what-applications-are-written-with.md), which has its
  logic apart from how it is shown, and
  [ADR 98](0098-which-programs-stand-alone.md), which has it stand
  alone; and findings 2, 3 and 12 of the
  [review of the mocks](../reviews/2026-12-01-the-mocks-and-the-components-proposal.md)

## Context

The task manager is what gets a user out of trouble: a program that
has taken the processor or the memory, found and ended. It is one
program with two faces, one in a terminal and one in a window, and the
terminal's is the one that matters most, because it is what is left
when the session is hung and the user has gone to a virtual terminal.
So the terminal's face must need nothing of omorfos: no compositor, no
Wayland, no theme, no fonts but the console's.

Everything it shows comes from the kernel, in `/proc` and `/sys`, and
every word of it is untrusted: any program on the machine chooses its
own name and command line, and a name is drawn in the user's terminal,
where a control character is an instruction to the terminal.

The review of the mocks found three things a task manager is to answer:
ending a task armed by a first press and fired by a second, which a
double click fires (finding 2); rows that cannot be reached from the
keyboard (finding 3); and rows sorted again every second, so that a
row moves between aiming at it and pressing (finding 12).

Of the terminal's face as it was first built, the maintainer asked, on
8 December 2026: "the TUI, whilst the processes page looks good - I
like the colours and the bar, when I hit Tab, the top piece seems very
squashed together. Can we make that clearer, more eye candy friendly?
I'd also draw some table lines in there to distinguish different parts.
And maybe add highlights to the keys legend so that's clear?" What was
seen then: each part's small graph started at a column of its own and
was three to five cells wide; the cores were packed four to a line where
rows were free; nothing parted one part from the next; and the keys
wrapped onto a second line on a terminal 110 columns wide.

## Decision

**One crate, `omorfos-tasks`, and one program of that name: a core that
reads the system, and two faces over it.** It is a crate of this
workspace, released with the session until it is packaged by itself,
as ADR 102 has every program that stands alone.

### The core

- **Reading is apart from what is read.** What each file of `/proc` and
  `/sys` says is parsed by plain functions from its text, and the files
  are read under a root given to the reader, `/` but in the tests, which
  give it a tree of their own. The time of each reading is given to it,
  not taken from a clock.
- **What is shown**: each process, its number, its user, its name and
  command line, its share of the processor since the last reading and
  the memory it holds; and of the system, the processor as a whole and
  each of its cores, memory, swap, the pressure the kernel reports for
  the processor, memory and input and output, each disk's reading and
  writing, each network interface's receiving and sending, the heat of
  what reports it, the battery's charge and rate, and the graphics card's
  load and memory where its driver says them.
- **What is not there is absent, not an error.** A machine with no
  battery, no pressure (a kernel built without it) or a graphics card
  whose driver says nothing (Intel's i915 gives its frequency in `/sys`
  and nothing of its load) shows nothing of it and says so in words.
  A process that ends between being listed and being read is left out.
  What the kernel writes in a form not understood is left out as well,
  and is a test's business, not the user's.
- **Every word from a process is cleaned as it is read**, of control and
  format characters (Unicode's `Cc` and `Cf`), the same cleaning the box
  that asks for a secret gives what polkit says (ADR 119), so that
  neither face can be handed an escape sequence or a reordering of the
  text.
- **A history of each figure**, the last two minutes of readings, kept in
  rings of a fixed size made once, which the graphs of both faces draw
  from.
- **Ending a task asks first**, in both faces, with No the answer given
  by Enter alone and by Escape; a double click or a key pressed twice
  does not answer it. Ending is asked of the process the question named
  and no other: the process is held by a descriptor of its own (a
  `pidfd`) from when the question is asked, and once held, the number
  is checked to still name the process the row showed (by the time it
  started), so that a number given to another process meanwhile is not
  the one ended, and the process held to be the one `/proc` numbers so,
  as in another namespace of processes a number names another. It is
  ended with `SIGTERM`; one that has not gone after that can be ended
  with `SIGKILL`, asked again. A process the user may not end says so,
  in words, as does one that has ended and not yet been waited for, and
  the task manager's own row, which is quit rather than ended, so that a
  terminal it has is given back as it was (found by the review of
  reliability, 11 December 2026: ended, it was left raw).
  Keys typed ahead of the question, and what is pasted, do not answer
  it; nor does a key typed too soon after it. The terminal waits as the
  window does (ADR 111), with the box that asks of `omorfos-ui`: `y` ends
  the process only once the question has been on the screen half a
  second; and the half second is over only once it has been seen to pass
  with nothing typed, and what was typed and not yet read as it passes
  is let go of. Until then every key starts the half second again, with
  no bound of two seconds as in the window, whose keys come from a
  keyboard: a terminal's can come from a program, as a paste does, for as
  long as it likes. A paste, from its start, starts it again even once
  it has been seen out. `n`, Enter and Escape keep the process at once,
  as the button that refuses does. Letting go of what was typed by the
  time the question was asked was not enough (a security review's
  finding, 9 December 2026): the bytes that end a paste, pasted, end it
  early, and what follows them is read as typed, so that a paste of the
  end of a paste, `j`, Delete, more keys that do nothing than the
  terminal holds, and `y` ended a process, the `y` read once the question
  was up. The recheck of that fix found two more ways through: the bound
  of two seconds, after which a moment with nothing yet read was enough,
  and a paste ended at once with `y` after it, once the question could be
  answered. What remains is a paste that stops for half a second or more
  while it is given, as where what gives it is held up that long, and
  goes on with `y`; and a terminal that does not mark what is pasted, as
  the Linux console, where a paste made once the question can be
  answered says yes with its first `y`, though one made sooner is still
  held off by the half second.

### The order of the rows

The rows are sorted by what the user chose, as the processor, the
memory, the name or the number, and sorted again at each reading, so
that what is busiest now is where it is looked for. Two things are kept
still: **the chosen row is the process, not the place**, so the keyboard
follows it as it moves; and in the window, **the order is held while
the pointer is over the rows**, and taken up again when it leaves, so
that nothing moves between aiming and pressing. On a heading it is not
held: what is aimed at there is the order, which is kept as asked (the
maintainer's finding, 8 December 2026, of rows that stopped being sorted
once a heading had been pressed and a search typed).

In the terminal, **Space holds the screen still**: readings go on being
taken, and none is shown until Space is pressed again, which a line
says in words while it lasts. Whoever reads the rows one by one, with a
screen reader's review, a braille display or slowly, has them stay put
(WCAG 2.2.2).

### The terminal's face

- **Ours, written over the terminal, not a second toolkit** (ADR 34):
  what is on the screen is made from the state by a plain function, as a
  list of lines, and written with the escape sequences every terminal
  since the VT100 knows, with no line wrapped, so that a row a terminal
  draws wider than its characters were counted, as an emoji asked for by
  the character after it, is cut at the edge and does not spill over the
  start of the next (the review of security, 11 December 2026); the keys
  are read raw, through `termios`, and
  the terminal is given back as it was on every way out that a program
  can see. A search takes 256 characters, in either face, and what is
  pasted is searched for once it is in, not for each of its characters,
  so that a log pasted by mistake does not keep `q` waiting behind it
  (both reviews, 11 December 2026: 80 KB pasted kept it 49 seconds). A `SIGTERM` or `SIGKILL` from outside cannot be seen without
  `unsafe` or a new dependency, and leaves the terminal raw; `reset`
  mends it. A terminal that goes away, as when the shell it was started
  from is ended or its window closed, ends it quietly, with status 0,
  whether that is seen as it waits or as it draws: nothing is said, as
  there is nobody left to say it to (the maintainer's choice, 6 December
  2026).
- **A reading never holds up the keys.** The system is read on a thread
  of its own, which hands each reading over and waits until it is taken
  before it reads again; a read that is held up, as of a process that
  holds the lock of its memory, holds up only that thread, and quitting
  does not wait for it.
- **What the Linux console can show.** On a virtual terminal (`TERM` is
  `linux`) the graphs are drawn in ASCII, as its font has no eighths of
  a block; elsewhere in blocks. Where the locale's characters are not
  UTF-8, everything is written in ASCII, any other character as `?`,
  but for the degree of `°C`, which is left out, so that it reads `63
  C` and not `63 ?C`.
  Every graph has its figure beside it in words, and nothing is told
  apart by colour alone.
- **Started from a terminal, it is shown in that terminal**; started
  otherwise, as from the launcher or a key, it opens its window
  (ADR 138); with neither a terminal nor a display, it says that it
  needs one, and ends.
- **Quiet, unless asked for more** (the maintainer's choice, 6 December
  2026, of four drawn for them). The head shows only what gets a user
  out of trouble, a line each: the processor, memory and what is
  waiting, each its figure and then a bar across the width filled to
  its share, and beside them the load and the swap in use. The mock
  chosen had the figure inside the bar, at its end; it comes first, so
  that a screen reader says it before the bar (below). A
  line under them names what else there is (the cores, the disks, the
  network, the heat, the battery) and the key, Tab, that shows the whole
  head with its graphs; Tab again puts it away. The rows the quiet head
  leaves are the processes'. A bar is coloured by how full it is, in the
  terminal's own green, yellow and red, its figure always beside it;
  the Linux console gets its eight colours, and a bar in ASCII.
- **Laid out to be read** (asked the same day). The processes are a
  table: a header in bold, the column sorted by bold and marked with its
  arrow, columns on a fixed grid with numbers set to the right, and the
  chosen row in reverse. The head's labels are bold and its figures not;
  a figure that is nothing (a 0) is dim, and nothing that matters ever
  is, as dim is faint. Colours are the terminal's own, so its theme and
  contrast hold, and none at all where `NO_COLOR` is set.
- **Tab's whole head is one table** (the maintainer's ask of 8 December
  2026, above). Every row stands on one grid: the part's name in a
  column of its own, then what the row is of (a device, a sensor, what
  was waited for), then its figure, whole with its unit and set to the
  right, and then its graph, across the width that is left, starting at
  the same column on every row, so that the figure is heard before its
  graph and every graph shows as many readings as every other. A device
  of two figures, as a disk's reading and writing, is two rows, its name
  on the first; a battery is its charge, and on the next row what it is
  doing and the power through it. No graph is narrower than eight
  readings: where the width leaves the grid's rows less, they have none,
  and a part on one line has its small graphs only where they fit. The
  grid is drawn only where the width holds every name and every figure
  whole: narrower, each part stands on columns of its own, as wide as
  its own names and figures, without graphs, as the head did before it
  was one table; a part too wide even for those has each row broken into
  words over as many lines as it takes, its name and then its figure, so
  that a figure may be broken between its words; and the cores stand
  side by side, as below, never on the grid. What is shortened is only
  what nothing else can be done with, each cut at the edge of the width
  it has: a word wider than the columns after the parts' names, of a
  name or of a figure, as a device's long name; a word of what the
  machine does not say wider than the terminal; and a core's number and
  figure, or a count, wider than those columns. The rows the head may
  take are half of the screen's; or, where half has not the lines each
  part takes with none of its figures left unsaid (all of them, or its
  first and how many more there are, beside it or on the line after it)
  and those of what the machine does not say, as many more as those
  take, so long as the table keeps its head and a row and the foot is
  shown; those are given as any rows are, in the order below, so that a
  line taken for the cores' count goes first to a device that has not
  its first row. They are given in this order, the devices before the
  cores (the maintainer's choice, 8 December 2026): a line for each
  part, its first figure on it, the cores' one line among them, and what
  the machine does not say, broken into words over as many lines as it
  takes; to each part but the cores, part by part, a line more where how
  many of its figures are not shown does not fit beside its first, which
  then holds as many of them as fit before the count; each device its
  first row, part by part, or as many rows as its part's figures take
  side by side where that is fewer; to the cores, the line more their
  count takes where it does not fit beside the first of them, so that
  the devices have their first rows before the cores have more than
  their line (the maintainer's rule, 8 December 2026); each part all its
  rows, part by part, where it has them; the cores as many rows as they
  take without graphs, and then as many as give each a graph of eight
  readings; a line between each group of parts (the processor and its
  cores; memory, swap and what is waiting; and the disks, the network,
  the heat, the battery and the graphics card), both or neither, so that
  a line never costs a device its row; and what is left to the cores, up
  to a row each, which then stand on the grid with the rest. A part
  given fewer lines than its rows has its figures one beside the other,
  with their small graphs where all of them fit with theirs: all of them
  where they fit; otherwise as many as fit, its first always, and how
  many more figures there are, `2 more not shown`, or `2 more` where
  only that fits, beside them or on a line of its own, as a figure shown
  matters more than the words; where not even the first fits with a
  count beside it, or what is before the count stands over several
  lines, beside whose last nothing stands, the count is on the line
  after it; and where the rows have no line for that, the count is left
  out, as one cut at the edge would read as a figure. A part's first
  figure, as the processor's share or a battery's charge, is never given
  up for a count. Where the cores have fewer rows than there are of
  them, they stand side by side, as few to a row as the rows allow, each
  with a graph as wide as that leaves, and without graphs, with `g`, as
  few to a row as well; where they have not even the rows they take
  without graphs, they stand side by side in the rows they have, as many
  as fit and how many more, as any part's figures are, so that every
  other part keeps its line. On the machine it was first drawn on, an
  example and no more, as what fits turns on how many cores, disks and
  sensors a machine has (eight cores, a disk, three sensors and a
  battery), they stood in two rows of four on a terminal 110 columns by
  40 rows and in two columns of four rows on one 160 by 50. Three
  groups, not a line between every two parts, as the lines are the last
  to be given rows: on that machine at 110 columns by 40 rows two fitted
  where four would not. A line is drawn under the head too, the quiet
  one's as well, where an empty line parted it from the table. The lines
  are of box-drawing characters, of `-` on the Linux console and in
  ASCII, and faint; with `g` there are none, as a row of them is read
  aloud as noise, and an empty line parts the head from the table again.
  A line that stays where it was is not written again, as no line that
  has not changed is; and the columns of the grid are kept as wide as
  they have been while the whole head is shown, so that it does not move
  as a figure narrows, and the rows are not all written again for it. So
  too each row keeps the most lines it has taken since the head was last
  laid out anew (the maintainer's rule, 8 December 2026): a row once
  broken over lines, its name on one and its figure on the next, or a
  name or a figure broken over more, keeps them though its figure
  narrows again, its name and its figure each on lines of their own and
  the lines they no longer fill left empty; nothing stands beside the
  last of them, so that its part takes as many lines whether the row
  fills them or not; and its part stays off columns of its own while a
  row at a place it still has keeps more than a line. What a row has
  taken is kept by its place among its part's rows, whatever device
  stands there: a device that comes to another place, as a sensor does
  as the sensors are sorted by their heat, or one added, can take a line
  more there, once, which the place then keeps. So a row does not make
  the head gain and lose a line from one reading to the next (asked of a
  disk whose first row, on a terminal 30 columns by 17 rows, took one
  line while it was still and two while it read, so that the head took a
  line more and the note's last line went and came back each second; and
  then of the rows without a name, as swap's, which wrapped by the width
  of their figure at each reading). So too each part keeps the most
  lines it has needed since then (the maintainer's choice, 9 December
  2026, after the head was found at 40 columns by 20 rows to take 12
  lines while a disk and an interface moved and 10 while they were
  still, as `1 more` fitted beside `read 0 B/s` and not beside `read
  4.0 KiB/s`): the lines it takes with every figure it does not show
  counted, its count's line with them, and those its devices' first
  rows take side by side, which turn on how wide the figures are, and
  for the sensors on the order their heat sorts them in. At every
  height it is given the lines it was when it needed most, as far as
  that height reaches, and those it does not fill are left empty. So,
  once each row and each part has taken its most, the head keeps its
  length, reading after reading, while the parts and devices shown stay
  the same; the tests hold it at every width from 20 to 120 columns and
  every height from 10 to 40 rows. The one exception is a part of more
  than 256 rows, whose rows from the 256th on keep their lines together:
  each of them is laid before those after it have taken theirs, and the
  head can grow, once, by as many lines as the part has rows from the
  256th on. Tab, putting the head away, lets go of the widths and of the
  lines the rows have taken and the parts needed, and so does the
  terminal made wider or narrower (not taller or shorter, which leaves
  the width the rows were broken in), as what the user does changes the
  room, so that a figure once wide does not keep every graph narrower,
  nor a row its lines, for the rest of the session.
- **The keys stand out from what they do.** The foot names each key in
  bold and in the terminal's cyan, then what it does, plain, as does the
  line under the quiet head; where there is no colour, bold says it
  alone, and reverse is the chosen row's and nothing else's. The keys are
  two spaces apart, so that they fit one line of a terminal 110 columns
  wide, and where they do not, they are broken between one key and the
  next, never inside one.
- **Read by a screen reader as it is seen.** The console's screen
  readers, as Speakup and Fenrir, follow the cursor: it stands at the
  start of the chosen row, or of the question when one is asked, not
  hidden; and where something has just happened, as a process asked to
  end or refusing, at the start of the line that says so, until the
  next key. A figure comes before its bar, so it is heard before the
  bar's characters are; and a key, `g`, leaves out every bar and graph,
  for a screen reader or a braille display, and brings them back. Only
  the lines that changed are written again, so that a reader that says
  what is written is not set talking each second by what did not.
- **Nothing that matters is cut.** A question and what has happened are
  broken into words over as many lines as they take, so that the key
  that answers is always on the screen. Where the width cannot hold
  every column of the table, the least needed go first (the user, then
  the number) so that the name is shown; a figure is shown whole with
  its unit, or not at all. In the head a figure is shown whole, or
  counted, but where a part's count would need a line the rows have not,
  which leaves the count out and the part's first figure in; a word is
  shortened only where it is wider than the width it has, as said above;
  and only where the terminal has fewer rows than the lines each part's
  first figure takes (one, or, where its first row has been broken over
  lines since the head was last laid out, the most lines it has taken),
  and those of what the machine does not say, the table's head and a row
  and the foot need is the head cut at its foot. The keys a question
  names are put into its words, not written in them, so that a
  translation names the keys the program takes; and a capital letter is
  taken as its small one, so that Caps Lock left on does not leave every
  key doing nothing. On the console, where dim is drawn too faint to
  read, nothing is dim.

### The window's face

Comes after, with a table that sorts and a chart in `omorfos-ui`, as
ADR 34 lists them, and with the first long list of the toolkit, the
trial of scrolling ADR 34 asks for. The graphs say their figure in
words and keep a table of what they have shown, for a screen reader and
for whoever does not tell the colours apart.

### The key

The compositor answers one action, `tasks`, which starts the task
manager or raises it, even where a program has taken the keyboard (the
shortcuts a program may inhibit are not this one). It has no key by
default until the review of the defaults gives it one.

## Alternatives

- **A terminal toolkit that exists, with `crossterm` beneath it.** Less to write, and
  well made; but a second way of drawing, which ADR 34 refuses, and more
  crates for what is a screen of lines.
- **Ending by the process's number, with `kill`.** What most task
  managers do. Between the row being read and the question being
  answered, the process can end and its number be given to another, and
  the wrong one is ended.
- **Arming End task for a second press.** Refused by finding 2.
- **Sorting only when asked.** Rows that never move are easy to aim at,
  but what is taking the processor now is the reason the program is
  opened, and has to rise to the top by itself.

## Consequences

- The terminal's face works where nothing else of omorfos does, and is
  tried on a virtual terminal before it is said to.
- A terminal left raw by a `SIGTERM` from outside is mended by `reset`.
- Intel's graphics cards show no load until there is a way to read it
  that needs neither `perf` nor root.
- The window's face waits on two widgets of `omorfos-ui`, and the key on
  a change to the compositor; each is a step of its own on the roadmap.
