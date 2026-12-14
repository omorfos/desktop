### The task manager's words, in English, which every other language falls
### back on a message at a time (ADR 79). Its face in a terminal draws them
### in the terminal's own font, which on a virtual terminal has few
### characters beyond the Latin letters: in English, ASCII and the degree
### alone, as a test holds them to.

## The head: what the machine is doing. Quiet, as it is first shown, it
## has a line each for the processor, memory and what is waiting, each
## starting with the part's name, then its figure and a bar of it; Tab
## shows it whole, as a table: the part's name, what a row is of, as a
## device, and a figure on each row, said in words before its graph; or,
## where there are not the rows, a part on one line, its figures parted
## by spaces.

processor = Processor
cores = Cores
memory = Memory
swap = Swap
# The share of the last ten seconds in which some task was held up
# waiting for the processor, for memory, or for input and output.
waiting = Waiting
disks = Disks
network = Network
heat = Heat
battery = Battery
graphics = Graphics

# How many tasks were running or waiting to, on average, over the last
# minute, five and fifteen; on the row under the processor's figure, or
# after it on its line.
load = load { $one }, { $five }, { $fifteen }
# Over the last minute alone, beside the processor's bar in the quiet
# head.
load-now = load { $one }

# Of memory or swap: how much is in use, of all there is.
used-of = { $used } of { $total }
# Beside memory's bar in the quiet head: how much swap is in use, $used.
swap-used = swap { $used }

# What tasks were held up waiting for, each before the share of the time
# they were, in a row of its own.
waiting-processor = processor
waiting-memory = memory
waiting-io = input and output
# In the quiet head, before the share, which waiting is the most, where
# that is for input and output; for the processor and memory, it is said
# as above.
waiting-io-short = i/o

# Under the quiet head: what else there is, $parts, by the names below,
# parted by commas, after the key that shows it, Tab.
more = shows { $parts }
more-cores = cores
more-disks = disks
more-network = network
more-heat = heat
more-battery = battery
more-graphics = graphics
# Last among them where they do not all fit: how many more there are,
# $count. In the whole head, too, after the figures of a part that has
# not the room for them all, where `not-shown` does not fit beside them.
more-unnamed = { $count } more

# Of a disk, on its row and the next: how much it read, and wrote, a
# second, $rate.
read = read { $rate }
written = wrote { $rate }
# Of a network interface, on its row and the next: how much it received,
# and sent, a second, $rate.
received = received { $rate }
sent = sent { $rate }
# After the figures of a part, as a disk's, an interface's or the cores',
# where there are more than the head has room for: how many figures are
# not shown, $count.
not-shown = { $count } more not shown
# Of a graphics card, as card0, on its row and the next: how busy it was,
# and its own memory in use, of all it has.
card-busy = busy { $busy }
card-memory = memory { $used } of { $total }

# What a battery is doing, on the row after its name and its charge,
# before the power through it.
charging = charging
discharging = discharging
not-charging = not charging
full = full

# Of a figure counted between two readings, before the second.
measuring = measuring...
# The whole of the head before the system has been read once, which on a
# machine that has stopped answering can take a while.
reading = Reading the system...

# What the machine does not say, at the foot of the head: $parts lists
# each, by the names below, parted by commas.
not-reported = Not said here: { $parts }
absent-processor = the processor
absent-load = load
absent-memory = memory
absent-swap = swap
absent-pressure = waiting
absent-disks = disks
absent-network = network
absent-heat = heat
absent-battery = a battery
absent-graphics = the graphics card
absent-tasks = tasks running and blocked
absent-forks = processes started
absent-dirty = memory to be written
absent-frequency = core speeds

## Units. $value is a number, written as the task manager writes it.

percent = { $value }%
bytes = { $value } B
kibibytes = { $value } KiB
mebibytes = { $value } MiB
gibibytes = { $value } GiB
tebibytes = { $value } TiB
pebibytes = { $value } PiB
# An amount, as `mebibytes` says it, each second.
per-second = { $amount }/s
celsius = { $value } °C
watts = { $value } W

## The table of processes: the head of each column.

column-number = Number
column-user = User
column-processor = Processor
column-memory = Memory
column-name = Name
column-command = Command

# In place of the rows, when no process matches what is searched for,
# $typed.
nothing-matches = Nothing matches "{ $typed }"

## The foot: what the keys do, each after its key, in as many lines as
## they take.

# The keys named in words.
key-enter = Enter
key-escape = Escape
key-tab = Tab
key-space = Space
# What each key does, after it: the arrows up and down, or j and k; /; e;
# c, m, n, p and u; t; Tab; g; Space; and q.
foot-choose = choose
foot-search = search
foot-end = end
foot-sort = sort
foot-kernel = kernel threads
foot-details = details
foot-graphs = graphs
foot-hold = hold still
foot-quit = quit
# Over the foot while the screen is held still, as Space holds it: the
# readings go on being taken, and are shown once $space, the key, as
# key-space names it, is pressed again.
held = Held still: { $space } goes on
# While a search is typed, $typed; then what Enter and Escape do to it.
searching = Search: { $typed }
search-keep = keeps it
search-clear = clears it
# After it was kept with Enter, before what Escape does to it and what
# the other keys do.
searched = Search: "{ $typed }"
# Asked before a process is ended, by its $name and $number. Only the key
# $yes ends it; any other answer, $no, $enter and $escape among them,
# leaves it running. The keys are given, as y and n, and Enter and Escape
# as key-enter and key-escape name them: written here, a translation would
# name keys the program does not take.
ask-end = End { $name } ({ $number })? { $yes } ends it; { $no }, { $enter } or { $escape } keeps it running
# Asked of a process asked to end that has not, before it is killed.
ask-kill = { $name } ({ $number }) has not ended. Kill it, which it cannot refuse? { $yes } kills it; { $no }, { $enter } or { $escape } keeps it running

## A line above the foot, of what has just happened.

nothing-chosen = Choose a process first, with { $arrows }
asked-to-end = { $name } ({ $number }) was asked to end
killed = { $name } ({ $number }) was killed
# $end is the key that asks, e.
still-running = { $name } ({ $number }) has not ended: { $end } asks to kill it
ended = { $name } ({ $number }) has ended
# The process's number now names another process, which was left alone.
replaced = { $number } is no longer { $name }: nothing was ended
gone = { $name } ({ $number }) had ended already
# It has ended, and the process that started it has not yet collected
# what it left: there is nothing left to end.
zombie = { $name } ({ $number }) has ended; its parent has not yet collected it
not-allowed = { $name } ({ $number }) is not yours to end
# The process chosen is the task manager itself, which is quit, not ended.
itself = { $name } ({ $number }) is this task manager: quit it instead
# The kernel refused otherwise; $error says why, in English.
failed = { $name } ({ $number }) could not be ended: { $error }
# The processes could not be read at all; $error says why, in English.
unreadable = The processes cannot be read: { $error }

## The window (ADR 138).

# Its title, which the compositor puts in its titlebar.
window-title = Task manager
# In the search, while nothing is typed in it: what it searches, as a
# process's name, its command line and its user are.
window-search = Search by name, command or user
# The button that holds every reading still, and lets them go on.
window-hold = Hold
# The button at the start of the row that folds the sidebar away, drawn as
# a sign alone and named by what a press does: while the sidebar is shown,
# and while it is folded away.
window-fold = Hide sidebar
window-unfold = Show sidebar
# The button that asks whether the chosen process is to be ended.
window-end = End task
# Beside the name of a process that has ended while its row is kept.
window-ended = ended
# Asked before a process is ended, by its $name and $number, with what
# ending it does under it, and the buttons that answer: the first keeps it
# running, the second ends it.
window-ask-end = End { $name } ({ $number })?
window-ask-end-detail = It is asked to end, and may first save what it was doing.
window-keep = Keep running
window-end-now = End
# Asked of a process asked to end that has not, before it is killed.
window-ask-kill = { $name } ({ $number }) has not ended. Force it to end?
window-ask-kill-detail = It cannot refuse, and what it was doing is lost.
window-force = Force end
# At the foot, while no process that can be ended is chosen.
window-hint = Choose a process to end it
# At the foot, where End task was pressed with no process chosen.
window-nothing-chosen = Choose a process first
# At the foot, of a process asked to end that had not at the reading
# after.
window-still-running = { $name } ({ $number }) has not ended: End task forces it to

## The window's views: the entries of its sidebar that choose one; the
## head of figures over the processes; and the graphs of the machine, each
## of which says what was read at the reading pointed at, a line at a time.

window-processes = Processes
window-resources = Resources
# Over the processes, a tile each: the busiest disk, by its name under
# its share of the time busy.
tile-disk = Busiest disk
# Under what is used of memory, all there is of it, $total, as mebibytes
# says it, where the machine has no swap.
tile-of = of { $total }
# The same, where it has swap: all there is of memory, $total, and the
# swap in use, $swap, each as mebibytes says it.
tile-of-swap = of { $total }, swap { $swap }
# What the machine does not say, as a footnote under the tiles, and under
# More among the graphs: $parts lists each, as not-reported does.
window-not-reported = Not reported by this machine: { $parts }
# Under all the network moved a second, in its tile over the processes:
# what it received, $received, and sent, $sent, each as per-second says
# it; as short as swap-moved, for four tiles to fit a window 900 wide.
tile-moved = in { $received }, out { $sent }
# Of swap, at a reading of its graph: what went in and out of it, $in
# and $out, each as per-second says it.
swap-moved = in { $in }, out { $out }
# Under the head, while the kernel has just ended programs for want of
# memory: how many since the reading before, $count.
window-oom = { $count ->
    [one] { $count } program ended for want of memory
   *[other] { $count } programs ended for want of memory
}
# The menu of how the graphs are shown, in the view of the resources: the
# button that opens it, after its sign, and its heading.
window-view = View
# Its two rows, of which one is chosen, each after its sign, that lay out
# the graphs one to a row, or as many side by side as the window is wide
# enough for.
window-list = List
window-grid = Grid
# After Grid, dim, while it takes nothing, as two graphs cannot stand side
# by side in a window so narrow: why, so that it is not said by colour
# alone; told to a screen reader with it.
window-grid-narrow = needs a wider window
# The menu's rows, apart from those, of how often the machine is read, of
# which one is chosen, each after its sign.
window-every = { $seconds ->
    [one] Every second
   *[other] Every { $seconds } seconds
}
# Its row that puts each graph's readings as a table in its place while it
# is on, and the graphs back while it is off; ticked while it is on, its
# words the same either way.
window-show-tables = Show as tables
# Over the graphs and figures that matter less.
window-more = More
# The graphs named as the head's parts are, and these.
chart-tasks = Tasks running and blocked
chart-forks = Processes started
chart-dirty = Memory to be written
chart-frequency = Core speed
# Each line of a graph, where it has several.
series-received = received
series-sent = sent
series-running = running
series-blocked = blocked
series-dirty = dirty
series-writeback = being written
series-core = core { $number }
# A line's $label and its $value at the reading pointed at.
series-value = { $label } { $value }
# After the largest of the lines' values, or of the cores', said of the
# reading pointed at, where there are more than are said: how many more,
# $count.
readout-more = { $count } more
# The column of a graph's table that says when each reading was taken.
column-when = When
# When the reading pointed at was taken: the newest, or $seconds before,
# under a minute; or $minutes before, from a minute, on the minute, and
# $minutes and $seconds before otherwise.
readout-now = now
readout-ago = { $seconds } s ago
readout-ago-minutes = { $minutes } min ago
readout-ago-minutes-seconds = { $minutes } min { $seconds } s ago
# Under each graph, at the ends of the axis of time.
chart-oldest = 2 minutes ago
# What memory was in use for at the reading pointed at, each $bytes.
part-cached = cached { $bytes }
part-buffers = buffers { $bytes }
part-dirty = dirty { $bytes }
part-writeback = being written { $bytes }
part-shared = shared { $bytes }
part-reclaimable = kernel, reclaimable { $bytes }
# Pages read from a disk as they were wanted, at $rate a second.
major-faults = major faults { $rate }
# What a $disk read and wrote at that reading, and how long, $latency, a
# request took on average.
disk-moved = { $disk }: read { $read }, wrote { $written }
disk-took = { $disk }: { $latency } a request
# What an $interface received and sent.
interface-moved = { $interface }: received { $in }, sent { $out }
# How long a battery has left, $time, as it discharges, or to be full.
left-empty = { $time } left
left-full = full in { $time }
# Of a figure, a count each second.
each-second = { $count }/s
gigahertz = { $value } GHz
megahertz = { $value } MHz
milliseconds = { $value } ms
days-hours = { $days } d { $hours } h
hours-minutes = { $hours } h { $minutes } min
# Under More, in words, where there is no graph.
switches = { $switches } switches between tasks and { $interrupts } interrupts a second
interface-faults = { $interface }: { $errors } errors and { $drops } drops a second
fan = { $fan }: { $rpm } turns a minute
files-open = { $open } files open, of { $most }
compressed = { $name }: { $original } held in { $compressed }
uptime = Up for { $time }

## Said where it cannot be shown.

# Started with neither a terminal nor a Wayland display, as from a
# service. After the program's name and a colon.
needs-terminal = it needs a terminal, or a Wayland display to open its window on, as WAYLAND_DISPLAY names one
# Asked for its window, with --window, where no Wayland display is named.
needs-display = its window needs a Wayland display, as WAYLAND_DISPLAY names one
