# The task manager

`omorfos-tasks` shows what is running and what the machine is doing, and
ends what has to end. Typed in a terminal, it runs in that terminal;
started anywhere else in the session, as from the launcher, where it is
"Task manager", it opens a window of its own ([below](#in-its-window)). `omorfos-tasks --window`
opens the window from a terminal too. In a terminal, it needs nothing
else of omorfos, so when a program has made the
session too slow to use, it still works from a virtual terminal:
`Ctrl+Alt+F3` goes to one, where you log in and type `omorfos-tasks`;
the key of the one the session is on, often `Ctrl+Alt+F1` or
`Ctrl+Alt+F2`, goes back. Those keys are the compositor's to answer, so
they go nowhere while it does not answer at all; another machine,
through `ssh`, reaches it then. Started with neither a terminal nor a
Wayland display, as from a service, it says that it needs one or the
other and does nothing else. No key starts it yet.

At the top it shows, quietly, what gets you out of trouble: a line each
for how busy the processor is, how much memory is in use of all there
is, and the share of the last ten seconds in which tasks waited, for
whichever they waited for most (the processor, memory, or input and
output, `i/o`). Each says its figure first, then draws a bar of it
across the width, green, turning yellow and then red as it fills: from
60% and from 85% of the processor or of memory, and from 10% and from
30% of the time waited, which hurts sooner. Beside them are the load
over the last minute and the swap in use, and under them a line names
what else the machine says, as `Tab shows cores, disks, network, heat,
battery`, and where they do not all fit, how many more there are, as
`Tab shows cores, disks, network, 3 more`. On a narrow terminal the bars
go first, and then what is beside them; the figures stay.

`Tab` shows the whole of the machine, and `Tab` again puts it away, as
one table: a row for each figure, in words: how busy the processor
is, and each of its cores; the load, the
tasks running or waiting to over the last minute, five and fifteen;
memory and swap in use, of all there is; the share of the last ten
seconds in which tasks waited for the processor, for memory, and for
input and output, as a disk; and where the machine says them, what each
disk reads and writes and each network interface receives and sends a
second, but an interface that has moved nothing in the last two minutes,
as one that is down, the three hottest sensors, the battery's charge, what it is doing
and the power going into it or out of it, and how busy each graphics card
is and how much of its memory is in use. What the machine does not say
is named on a line of its own, as a graphics card whose driver says
nothing of how busy it is, as Intel's do. Until the machine has been read
once, which on one that has stopped answering can take a while, the top
says only that it is being read; the keys work meanwhile.

Every row stands on one grid: the part's name, as `Heat`, in a column of
its own; then what the row is of, as a disk, a sensor or what tasks
waited for; then its figure, set to the right, so that every figure ends
in the same column; and then a graph of its last readings, the latest at
the right, across the rest of the width, from the same column on every
row, so that every graph shows as many readings as the others. A disk is
two rows, what it read and what it wrote, its name on the first, as are
an interface and a graphics card; a battery is its charge, and on the
next row what it is doing and the power through it. The load alone has
no graph. A share of the time, as how busy the processor or a card is,
or how long tasks waited, is drawn as a share of the whole; memory and
swap, a card's memory and a battery's charge, as a share of all there
is; heat as a share of 100 °C; and what has no most of its own, a disk's
or an interface's bytes a second and a battery's power, as a share of
the most among the readings the graph shows. No graph is narrower than 8
readings: where the width leaves the grid's rows less than that, they
have none, and a part on one line has its small graphs only where they
fit, the figures in words kept either way. The grid is drawn only where
the terminal is wide enough for every name and figure whole; narrower,
each part stands on columns of its own, without graphs, and a part too
wide even for those has each row's name and figure broken into words
over as many lines as it takes, so that no figure is cut where its words
fit; the cores then stand side by side. Each row keeps the most lines it
has taken: once broken over lines, it keeps them though its figure
narrows again, as a disk's does when it is still after reading, its name
and its figure on lines of their own and any line they no longer fill
left empty, and nothing stands beside the last of them, so that a row
does not make the top gain and lose a line from one reading to the next.
A row is kept by its place among its part's rows, not by its device: a
sensor that moves to another place as the sensors are sorted by heat, or
a device added, can take a line more there, once. Each part keeps the
most lines it has needed too: where `1 more` fits beside a disk's `read
0 B/s` but not beside its `read 4.0 KiB/s`, the line the count took while
the disk read stays the disk's while it is still, and shows its second
row; and where the sensors, sorted by heat, fit fewer lines side by side
in one order than in another, the part keeps the most, any line it does
not fill left empty. So once every row and part has taken its most, the
top keeps its length, whatever the readings do, until a part or a device
is shown that was not. The one exception is a part of more than 256
rows, as of a machine of 129 disks or more, each of which takes two: it
can grow, once, by a line for each row past the 255th. Making the
terminal wider or narrower, or `Tab` putting the top away, lays it out
anew, and the rows and the parts take only the lines they need again.
What is shortened is only
what nothing else can be done with, cut at the edge: a word wider than
the width after the parts' names, of a name or of a figure, as a
device's long name; a word of what the machine does not say wider than
the terminal; and a core, or a count, wider than that width.

The top takes up to half of the terminal's rows, or more where half has
not the lines each part takes with none of its figures left unsaid (all
of them, or its first and how many more there are, beside it or on the
line after it) and those of what the machine does not say, as long as
the processes keep their heading and a row. Those rows are given as any
are, in the order below, so that a line taken for the cores' count goes
first to a device that has not its first row. It gives them to the
devices before the cores, in this order: a line to each part, its first
figure on it, the cores' one line among them, and to what the machine
does not say, which is broken into words over as many lines as it takes;
a line more to each part but the cores, part by part, whose count of
figures not shown does not fit beside its first, which then holds as
many of them as fit before the count; a row to each device, or as many
as a part's figures take side by side where that is fewer; a line more
to the cores where their count does not fit beside the first of them, so
that every device has its first row before the cores more than their
line; all its rows to each part, part by part, where it has them; to the
cores, as many rows as they take side by side, and then as many as give
each a graph of 8 readings; a line between the processor and its cores,
memory, swap and what tasks waited for, and the devices, both or
neither, so that a line never takes a device's row; and what is left to
the cores, up to a row each, when they stand on the grid with the rest.

A part with fewer lines than rows has its figures one beside the other,
with small graphs where all of them fit with theirs: all of them where
they fit, and otherwise as many as fit, its first always, as the
processor's share or a battery's charge, and how many more figures there
are, as `2 more not shown`, or `2 more` where only that fits, beside
them or on a line of its own; where not even the first fits with a count
beside it, or what is before the count stands over several lines, beside
whose last nothing stands, the count is on the line after it, and where
the top has no row for that line, the count is left out, as one cut at
the edge would read as a figure. The cores, where the top has not the
rows they take side by side, stand side by side in the rows it has in
the same way, as many as fit and how many more. Only on a terminal with
fewer rows than the lines each part's first figure takes (one, or, where
its first row has been broken over lines since the top was last laid
out, the most lines it has taken) and those of what the machine does not
say, the processes' heading and a row and the keys need is the top cut
at its foot. A line parts the top from the processes too. With `g` there
are no lines, as a screen reader would read a row of them aloud, and an
empty line parts the top from the processes. The grid's columns stay
where they were as a figure narrows, so that nothing moves, until `Tab`
puts the top away or the terminal is made wider or narrower; shown
again, or at the new width, it is laid out anew.

Every figure has one decimal below 10 and none from 10 up,
as 9.5% and 10%, but bytes below a KiB, which are whole, as 512 B. Each
part's name is in bold; a figure that is nothing, as `0 B/s`, is faint,
so that what is happening stands out, and nothing else is but the
lines, which say nothing; but on a virtual terminal, which draws faint
text too faint to read, nothing is faint. On a virtual terminal, and
wherever the locale's characters are not UTF-8, the bars, graphs and
lines are drawn in plain letters, the lines in `-`, as the font may have
no blocks to draw them with; where the
characters are not UTF-8, the degree is left out, as in `68 C`, and any
other character, as a letter of a name, is written as `?`.

Under that, every process: its number, the user it acts as, its share of
the processor (more than 100% where it uses several cores at once), the
memory it holds, its name and its command line. A name the kernel has
cut to its first 15 bytes is shown whole where the command line starts with
the program it was cut from. The rows are read again
every second and sorted again by what you chose, so that what is busiest
now rises to the top. A reading of the processes held up for longer than
the time since the one before, as by a process stuck in the kernel,
gives no process its share of the processor, as the first reading does
not, rather than shares many times too high; the next gives them again.
The arrow on the head of a column, down or up,
says which it is sorted by and which way (on a virtual terminal, `v` or
`^`). The heads of the columns are
in bold, the figures set to the right, and the chosen row is shown in
reverse. Where the terminal is too narrow for every column, the user
is left out first, and then the number, so that the name is shown; a
figure is shown whole, with its unit, or not at all. At the foot, each
key is in bold and in the terminal's cyan, then what it does, plain; on
a terminal 110 columns wide they fit one line, and where they do not,
the next line starts with a key, never inside what one does.

`Space` holds the screen still, so that the rows can be read one by one,
as with a screen reader's review or a braille display, without moving:
the system is still read every second, and nothing of it is shown until
`Space` is pressed again, which shows the newest reading, its figures
counted over the whole time since the one shown before. A line above
the foot says that it is held. The keys work meanwhile, on what is
held: a process can be chosen, searched for, sorted and ended.

The task manager is made to be read by the console's screen readers, as
Speakup and Fenrir, which follow the terminal's cursor: it stands at the
start of the chosen row, or at the question or the search when one is
up, and at the start of what has just happened, as a process asked to
end, until the next key. Only the lines that changed are written again,
so that what did not is not read out again each second. A question, and
what has just happened, are broken into words over as many lines as they
take, so that the key that answers is always on the screen, however
narrow the terminal. Each figure comes before its bar, so that it is
heard first, and `g` leaves out every bar and graph, for a screen reader
or a braille display. Colours are the terminal's own, so its theme
holds, and none are used where `NO_COLOR` is set to anything; nothing is
told by colour alone.

| Keys | What they do |
|---|---|
| `Up`, `Down`, or `k`, `j` | Choose a process; it stays chosen as its row moves |
| `Page Up`, `Page Down`, `Home`, `End` | Choose a page of rows away, or the first or the last |
| `/` | Search the names, command lines and users as you type; `Enter` keeps the search, `Escape` lets it go, and chooses again the process chosen before a search that found nothing |
| `c`, `m`, `n`, `p`, `u` | Sort by the processor, memory, name, number or user; the same key again sorts the other way |
| `t` | Show the kernel's own threads, or hide them again |
| `Tab` | Show the whole top, every part of the machine, or the quiet one again |
| `g` | Leave out every bar and graph, keeping their figures, or bring them back |
| `Space` | Hold the screen still, or show the newest reading again |
| `e` or `Delete` | End the chosen process, asking first |
| `q` or `Ctrl+C` | Quit |

A capital letter does what its small one does, so that Caps Lock left on
changes nothing, but in a search, where it is typed as it is.

Ending a process asks first, at the foot, naming it, and only `y` ends
it: `n`, `Enter` or `Escape` keep it running, so that a key pressed
twice cannot end it. `y` counts only once the question has been on the
screen half a second with nothing typed or pasted: every key typed
sooner starts the half second again, however long keys have kept it
waiting, and so does anything pasted while the question is up, so press
`y` after a moment's pause. `n`, `Enter` and `Escape` count at once.
Keys typed before the question is shown, as when they piled up while the
machine was slow, are let go of, and what is pasted is not taken for
keys: it is typed into a search, and otherwise does nothing. A search
takes 256 characters, in either face, and what is typed or pasted past
them is let go, so that a log pasted by mistake does not keep `q`
waiting. A paste
that holds what a terminal ends a paste with is ended there, and what
follows is taken as typed, which is why `y` waits. The process asked
about is the one ended, even where it ended meanwhile and its number was
given to another, which is left alone. It is asked to end, as closing a
program asks it, and may tidy up first. One still running at the next
reading is said to be, and `e` on it again asks whether to kill it,
which it cannot refuse. A process of another user's is not yours to end,
and it says so; nor is one that has ended and whose parent has not yet
collected it, which stays among the rows until it does; nor is the task
manager itself, which `q` quits instead.

If the terminal is left odd after the task manager was ended from
outside, with keys not shown as typed, or no cursor, the `reset` command
mends it.

## In its window

The window is an ordinary one, framed by the compositor and titled
"Task manager", and kept no smaller than what it shows needs beside the
sidebar folded to its signs: 609 wide with omorfos's own theme, and
tall enough for the head of figures, three
rows of processes and the foot, or a graph. Along its top are a button with a sign of a panel,
which folds the sidebar or opens it, and says `Hide sidebar` or `Show
sidebar`, by what a press on it does, in a tooltip and to a screen
reader; the search, with a magnifier and `Search by name, command or
user` in it while it is empty, which stays where it is as the sidebar
folds and opens; `Hold`, with two bars before its
word, which, while everything is held, is filled and in heavier letters,
its word the same; and `View`, which opens a menu of how often the
machine is read, and, in `Resources`, of how the graphs are shown.

The window is one sheet of glass with its titlebar: what is behind it
is blurred as far as behind the titlebar, under the titlebar's own tint,
which is dimmer while another window has focus, as the titlebar's is;
the launcher, a menu or the panel taking the keyboard leaves both as
they are. Where the compositor blurs nothing behind programs, the window
is solid in the same colour: with `reduce_transparency` on, the titlebar
is solid too; with a theme whose `window` has `backdrop-filter: none`,
the titlebar keeps its own blur over it. A theme's `window > titlebar`
colours the window too, and the window follows the theme, the scheme
and the accent while it is open, as the titlebar does: `theme.css`
edited, or the scheme or `appearance.accent` changed in `config.yaml`,
or the scheme turning by the sun. With `appearance.reduce_motion`
changed while it is open, what changes colour does so at once, but the
sidebar folds and opens as it did until the window is opened again;
`idle.screen_off` is read as it opens.

At the left, under that row, is the sidebar, with `Processes` and
`Resources`, each with its sign, which choose what the window shows: the
one shown is tinted, in heavier letters, and marked at its start with a
bar of the accent. Its button folds it to a strip of its signs, and
opens it again, what the window shows following it as it goes; and
where the window is narrower than the sidebar and what it shows can be,
720 wide with omorfos's own theme, it is its strip by itself, and opens
again as the window widens. Whether you folded it is kept while the
window is open. Folded, its signs are pressed, and reached by `Tab`, as
open, and each says its view's name in a tooltip once the pointer has
rested on it half a second, or at once where the keyboard is on it;
`Escape` puts a tooltip away, as does a press. Where there is no room
for it open beside what the window shows, its button opens it over the
window, nothing under it moving, until a view is chosen, the keyboard
leaves it, a press lands off it, or `Escape`, which gives the keyboard
back to where it was. With `reduce_motion` it folds and opens at once.

The keyboard starts on the list of processes, and what you type there
searches, the keyboard staying on the list. The search is ringed in the
accent whenever it has the keyboard, by a click or by `Tab`, so that you
can see where what you type goes. Anything else the keyboard
is on, a button, a view in the sidebar, a row or a graph, is ringed once
a key has been pressed, and the ring goes when the pointer is pressed,
until a key is pressed again. The pointer is the text beam over the
search and the arrow over everything else, pressed or not.

`Processes` shows, at the top, a tile each for the processor, memory,
the busiest disk and the network: its name, small, its figure, large, as
`4.0 GiB`, and under it what goes with it (the load over the last minute
for the processor; all there is of memory and the swap in use, as
`of 16 GiB, swap 1.0 GiB`, or `of 16 GiB` alone where there is no swap;
the disk's name; and, under all the network moved a second, what came in
and went out, as `in 1.0 MiB/s, out 512 KiB/s`); and across the tile
under them, a small graph of the last two minutes. What tasks waited
for is graphed in `Resources`. Where the window is too narrow for every figure
whole, the last tiles are left out; none is ever cut. Under them, at
their right, a small line says how many programs the kernel has just
ended for want of memory, while it does, and what the machine does not
say, as `Not reported by this machine: network`. Under that is every
process, by its name, the user it acts as, its share of the processor,
the memory it holds and its number, read again every second, as
`View` can change, and sorted busiest first; where there are more than are in sight, a faint shade
under the headings, or along the foot, says there are more past it. Its
share of the processor is the share of one core, as
`top` says it, so that a process busy on two cores at once says 200%.
Where the window is narrow, the user is left out first, and then the
number; the name always stays, and no heading is ever cut. Along the
foot, under a line, is what has just happened, or, while nothing that
can be ended is chosen, `Choose a process to end it`, and at the right
`End task`, which is dim then.

`Resources` shows the machine's graphs, each in a tile with its name at
the left and what it says now at the right, in a list that the wheel
scrolls a whole row at a time, a bar at its right saying where in it
you are and a faint shade at its top or foot where there is more past
it. `View`, at the end of the row along the top, opens a menu titled
`View` under it: `List` and `Grid` lay the graphs out one to a row, or as
many side by side as the width holds, the one shown ticked and its sign
in the accent; `Show as tables`, ticked while it is on; and, apart, how
often the machine is read, in either view: `Every second`, `Every 2
seconds` or `Every 5 seconds`, the one chosen ticked; in `Processes`,
its menu holds these alone. The graphs are a grid as the window opens,
read every second; each still spans the last two minutes, with fewer
readings in them the less often it reads. As it opens, the machine is
read a second time a quarter of a second after the first, so that each
share of the processor, and whatever else is counted between two
readings, is there almost at once. A press on
one chooses it and closes the menu; a press anywhere off it, or `Escape`,
closes it and does nothing else. The choice is kept while the window is
open. Where two graphs cannot stand side by side, they are a list
whichever is chosen, and the menu says so: `List` is ticked, and `Grid`
is dim and takes nothing, saying why after its word, `needs a wider
window`, the keyboard passing over it, until the window is wide enough
again, when the grid comes back. First the
processor; memory; swap; what tasks waited for, the processor, memory,
and input and output each a line of its own dashes; each disk's share of
the time it was busy; what the network received and sent; the hottest
sensor; each battery's charge, with the time it has left; the graphics
card's load, or its speed where its driver says only that; and the
tasks running and blocked. Then, under `More`, the processes started
each second, the memory still to be written to disk, each core's speed,
and in words, the switches between tasks and the interrupts each
second, each interface's errors and drops, each fan, the files open,
each compressed RAM disk, and how long the machine has been up. A graph
the machine has nothing for is left out and named on the last line, as
`Not reported by this machine: a battery`. Each graph reaches back two minutes.

With the pointer over a graph, it points at a moment, the reading
nearest it, and every graph shown marks that moment with a fine line
down it, and its head says its figure then in place of its newest, with
when that was before it, small, as `40 s ago` or `1 min 5 s ago`: the
processor's share, memory and swap in use, how long tasks waited, the
busiest disk, all the network received and sent, the hottest sensor,
each battery's charge, and so on, so that every graph can be read at the
same moment and nothing covers any of them. The graphs in sight share
the room for the figures along their axes, so that the line stands in
one column down them. A graph that read nothing then says when alone.
The line goes, and the newest figures come back, as the pointer leaves
the graphs, and while it rests on one the moment is the reading under
it, as new readings move the graphs along, until a key moves it or puts
it away: then it is the keyboard's until the pointer moves again. A
moment pointed at from the keyboard, or a reading chosen in a table,
stays that reading as new ones arrive, its `s ago` growing, until it is
older than the graphs show, and then nothing is pointed at or chosen; a
table left on its newest reading keeps the newest. A graph that comes or
goes before another moves neither what is chosen in its table nor the
keyboard. What else goes with a reading, as each core's share, what
memory was cached or dirty, or what each disk read and wrote, is no
longer drawn: it is what a screen reader is to be told of the graph the
keyboard is on, and the graphs' tables have each of their lines'
readings. `Show as tables`, or `g` anywhere in
`Resources` but in the search, the menu open or not, puts each graph's
readings in its place as a table, the newest first, a column for when
each was read and one for each line; `Show as tables` again, or `g`
again, puts the graphs back.

`Tab` goes round what can be pressed as it is read: the button that
folds the sidebar, the search, `Hold`, `View` and the sidebar; then, in
`Processes`, the list and `End task`, and in `Resources` each graph, in
a grid along each row in turn; and
`Shift+Tab` back;
`End task` is passed by while there is nothing chosen to end.
`Ctrl+Q` or `Ctrl+W` closes the window, wherever the keyboard is, and
with a question up ends nothing.

| Keys, in the sidebar | What they do |
|---|---|
| `Up`, `Down`, `Home`, `End` | Move along the views |
| `Enter`, `Space` | Show the view the keyboard is on |
| `Escape` | Put its tooltip away; or fold it back, where its button opened it over the window, the keyboard back where it was |

| Keys, on `View` and in its menu | What they do |
|---|---|
| `Enter`, `Space`, `Down`, on `View` | Open the menu, the keyboard on the layout shown, or in `Processes` on the pace chosen |
| `Up`, `Down`, `Home`, `End` | Move along the menu, passing over a row that takes nothing |
| `Enter`, `Space` | Choose what the keyboard is on, and close the menu |
| `Escape` | Close the menu, the keyboard back on `View` |
| `Tab`, `Shift+Tab` | Close the menu, and go on from `View` |

| Keys, on the button that folds the sidebar | What they do |
|---|---|
| `Enter`, `Space` | Fold the sidebar to its signs, or open it again; where there is no room for it open beside, open it over the window with the keyboard in it |

| Keys, on a graph | What they do |
|---|---|
| `Left`, `Right` | Point every graph at the moment before or after, from the newest, as the pointer does |
| `Home`, `End` | Point at the oldest moment, or the newest |
| `Escape` | Put the moment away, the newest figures back |
| `Up`, `Down`, `Page Up`, `Page Down`, `Home`, `End`, shown as a table | Choose a reading; with none chosen, the newest |

| Keys, on the list | What they do |
|---|---|
| `Up`, `Down`, `Page Up`, `Page Down`, `Home`, `End` | Choose a process; it stays chosen as its row moves |
| `Up` from the first row, then `Left`, `Right` and `Enter` | Reach the headings, and sort by one; again, the other way |
| Letters | Search the names, command lines and users, the keyboard kept on the list; `Backspace` takes a letter back, and `Escape` lets the search go |
| `Space` | Hold everything still, or let it go on, as `Hold` does |
| `Delete` | End the chosen process, asking first, as `End task` does |

In the search, `Enter` or `Down` goes on to the list, and `Escape` empties
it. With the pointer, a press on a row chooses the process you saw
there, even where a reading has just moved the rows, and on a heading
sorts by it. While the pointer is over the rows, a reading changes the
figures and not the places of the rows, so that what you aim at does not
move under it; a process that ends meanwhile keeps its row, marked as
ended, and a new one joins at the bottom, up to a hundred rows kept so;
past that the rows are sorted again once, and held again. Moving the
pointer off the list sorts them again.

`End task`, or `Delete` on the list, asks in the window whether to end
the chosen process. The keyboard starts on `Keep running`, which
`Enter`, like `Escape`, answers at once. `End` answers only once the
question has been on the screen for half a second, and once the keyboard
has rested on it as long, so that a double click on `End task`, or keys
typed ahead before the question was shown, cannot end anything. The
same half second starts again when the window gets the keyboard back,
and when you come back after the screens went off with the question up:
the click or key that wakes them answers nothing. `End`
asks the process to end, as closing a program does; one still running at
the next reading is said to be at the foot, and `End task` on it again
offers `Force end`, which it cannot refuse.

The window does not yet speak to a screen reader; the task manager in a
terminal is read by one.
