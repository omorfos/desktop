# Roadmap

What omorfos is to become, in the order it is to be built. Stages are
worked top to bottom and one at a time; within a stage the order is a
suggestion. Tick items as they land and keep the "Next" pointer current.

**Next:** what closes stage 4. What was decided on 24 November 2026 is
built: the gestures of ADR 101 as accepted, its keys as ADR 125 has them
since, and the redesign of windows (ADR 97, ADR 107). Left of it are the theme's elements in a tree
(ADR 110, its later steps), the findings of the review of 26 November
2026 that are of the look (#180). Stage 5, the bar and the dock,
follows, wearing that look.
What else is left of stages 3 and 4 is known gaps, taken as the code
beside them is touched. Of what is taken from stage 8 ahead of its turn,
the first release waits, there being no hurry for it, as do packages
beyond `.deb` and the AUR.

Items that came from the wishlist kept outside this repository carry its
number, as (wish 3), so that nothing asked for is lost track of.

## To be tried by hand

What has passed the tests but has not yet been tried on real hardware by
the maintainer. An agent starting work reminds them of what is here, and
an item goes once it has been tried: what was wrong goes to its stage as
a known gap.

- **An X server is given ten seconds to be ready (ADR 140).** Log in
  while the machine is busy, as with `stress-ng --cpu 0 --io 4` started
  just before, and run `xterm` a minute on: it opens, and no notice said
  that the X server did not get ready. Under the same load, in a
  terminal, `time Xwayland :9 -rootless -displayfd 1` writes 9 once it
  is ready, and Ctrl+C then says how long that took: ten seconds is
  meant to be well above it. Without the load, nothing is different
  from before.
- **An X server that stops answering is cut off (ADR 140, #349).** With
  `xterm` open, in one `foot` window run `pid=$(pgrep Xwayland)` and
  type `kill -CONT $pid` without pressing Enter; in another, run
  `kill -STOP $(pgrep Xwayland)`, then copy some text in `foot`. The
  desktop is stuck for at most half a minute, then goes on, with a
  notice that the X server did not answer for 10 seconds, and `xterm`
  gone. Press Enter on the waiting `kill -CONT` at once: a new X server
  starts on the same number, and `xterm` runs again when started again.
  Let go on more than five seconds after the notice, the stopped X
  server keeps its number, and the next is said not to start (ADR 140,
  Consequences). Without the stop, nothing is different from before,
  and an idle desktop does no more than before but for a thread that
  wakes every ten seconds.
- **A window resized by hand drawn as it was until it draws (#373).**
  Under load (`stress-ng --cpu 0` in a terminal), drag the right edge of
  a `foot` window larger and then smaller, then its left edge and its
  top left corner. Its picture is never stretched or squeezed: it stays
  the size it was, kept to the corner opposite the edge held (the top
  left for the right edge, the bottom right for the top left corner),
  with the theme's `--surface` round it where the frame has grown, and
  cut at the frame where it has shrunk, until the program draws the new
  size, which shows at once, with no fade. Maximizing and tiling still
  ease the window there, its picture stretched to the frame on the way,
  though maximized straight after a drag. A GTK program that draws its
  own shadow is stretched as before.
  With foot, also drag the top left corner a little less than a whole
  cell and let go. The bottom right should stay still even when foot
  draws its window a little smaller than asked. While it catches up,
  clicks should land where the text is, never on what was cut off.
- **Buttons, a menu's rows, the bar, the calendar and the titlebar as
  tall as their words (ADR 136).** In
  `~/.config/omorfos/theme.css` write `* { font-size: 30pt; }`. Lock the
  session: the power buttons at the foot are taller, their words whole,
  and the field and what is said under it stand clear above them. Send
  a notification with buttons (`notify-send -A Jog -A Quit Mail Hello`):
  its buttons are as tall as their words, under its body. Choose
  Restart from the menu, and cancel: the box's buttons are as tall as
  their words too, though at this size they run past the box's left
  edge, which is known (item 10's "Left"). Right-click the desktop: the
  menu's rows are as tall as their words, and the arrows, the wheel and
  a click reach each of them. The bar is as tall as its words, the time
  whole, and a window made to fill the screen stops at the bar's top.
  Click the clock: the month's days are as tall as their numbers, and
  the arrows turn it; the days of the week and the month's name may be
  cut short across, which is known (item 10's "Left"). Open a window:
  its titlebar is as tall as its title, which is whole, its buttons
  round and as large as before, in its middle, and the window under
  it; maximized, it fills what the bar leaves, its foot on the screen;
  and with a game or a video shown on the whole screen, resting the
  pointer against the top brings back the bar and the titlebar, which
  stay while the pointer is anywhere on them. Without the line, all
  seven are as before.
- **The session locked before a sleep, however many windows (#387).**
  Log in anew after installing, so that the watcher and the compositor
  are both new. Open some 70 windows with titles of 1024 characters
  (`for i in $(seq 70); do foot --title "$(printf 'x%.0s' $(seq 1024))"
  & done`), and shut the lid: the screen locks before the machine
  sleeps, and on waking the lock screen is shown, not the desktop. No
  notice says that something keeps stopping. Without the windows, as
  before.
- **A box put up in place of one unanswered waits for the keyboard
  (#389).** Run `pkexec true` in one terminal and, while its box is up,
  `gpg --clearsign` of a file, with a key that has a passphrase, in
  another: GnuPG's box waits behind polkit's. Start typing into
  polkit's box and keep typing while, from a third terminal,
  `pkill pkexec` takes polkit's request away. GnuPG's box comes up and
  shows no dots while the typing goes on, and Escape pressed in it then
  does nothing; stop for a moment and type its passphrase: it takes it.
  Again, but click Cancel as soon as GnuPG's box is up: it gives up at
  once. After a box answered, the next takes keys at once, as before.
- **A bell on the tab of a window that wants attention (#396).** Start
  `xterm`, then from a terminal of your own run
  `sleep 5; xdotool search --class xterm set_window --urgency 1 %@` and
  click the terminal before the five seconds are up: focus stays there,
  and a bell stands before xterm's title, in the title's colour, the
  title and bell together in the middle. Click xterm: the bell goes, and
  does not come back as focus leaves it. With xterm and another window
  as tabs of one frame, the bell is on xterm's tab while it is hidden,
  until it is shown. A program written for Wayland gets the bell where
  it asks to come forward without your having clicked or typed in it.
  In the panel, xterm's button has the bell before its title too, and
  its workspace's button has one; move xterm to another workspace
  first, and only that workspace's button has it.
- **A token is good for a minute, where it is used (#397).** With the
  launcher, start a program on a workspace of its own: it comes forward
  as before. Make a fullscreen window, then from a terminal run
  `sleep 120; omorfosctl action spawn foot` and touch nothing for the
  two minutes: foot comes forward over it, as before. That a token is
  no good after its minute cannot be seen by hand without a program
  that keeps one; the tests show it.
- **A tick at the end of a menu row that is on (#395).** Open a
  window's menu and turn "Keep above" on: next time the menu opens, the
  row has a tick at its right end, in the label's colour, besides its
  pin in the accent; the other rows' keys stand in one column before
  where the tick goes. Turn it off: no tick. Again with an accent of
  your own and with the light scheme.
- **GnuPG's box for a new passphrase stays up until asked again
  (#391).** Run `gpg --passwd` of a key that has a passphrase, give the
  one it has, and type a new one; before pressing Enter, run `pkexec
  true` in another terminal. Press Enter: the box stays up for a moment,
  its dots gone, taking nothing, and the box asking for the new
  passphrase again comes next, before polkit's. Type it there. Again, but press
  Escape as soon as the first new one is given: the box goes, nothing
  is asked again within a second, and the passphrase is not changed.
- **The panel and the notifications under many windows (#388).** With
  the same 70 windows open, the panel still shows its clock, workspaces
  and windows, their titles cut to some 128 characters, and
  `omorfosctl state` prints the state. Start a program that is not
  there from a key binding a few times: the notifications show its
  problem once. With some 400 such windows, the focused one is still in
  the panel's list, and `omorfosctl state` lists fewer windows than
  are open.

- **A sleep found on a machine busy as it wakes.** Lock the screen,
  type the password without pressing Enter, and with the machine
  as busy as it can be made (`stress-ng --cpu 0`, or a build), shut
  the lid, wait some seconds and open it: the lock screen shows the
  time only, what was typed is gone, and nothing unlocks without the
  password typed again. Without the load, as before.
- **The root menu on a short screen (#380).** Set `output.scale: 2` on
  a screen of 1366 by 768, and right-click the desktop: the menu is as
  tall as the screen and no taller, with a thin bar at its right and a
  shade at its foot. Press Up: the last row, Shut down…, is brought onto
  the screen at its foot, the shade now at the top. Turn the wheel, and
  two fingers on a touchpad, over it: it scrolls, no further than its
  ends, and a click chooses the row under the pointer. Open a submenu and
  scroll the menu under it: the submenu closes. At a scale of 1 the menu
  is as it was, with neither shade nor bar.
- **A portal's question when the theme changes (#383).** Share the
  screen from a browser (a call in a meeting, or a page that asks to
  share it), and while the question is up, write `dialog.question {
  font-size: 24pt; }` into `theme.css` from another screen or over
  ssh: the box grows at once, in the middle of the screen, its words
  whole. Click Cancel where it is drawn now: nothing is shared. Ask
  again, and with `dialog.question > button { font-size: 24pt; }`
  written, click Share the instant the box changes: nothing happens
  until half a second after, and then it does.
- **The lock screen's rows as tall as larger text.** Put `lock >
  dialog, lock > dialog > input, tooltip { font-size: 24pt; }` in
  `theme.css` and lock (`Super+l`), then press a key. The field is
  taller, the dots and the eye in its middle; turn Caps Lock on: its
  line under the field is whole, not cut at top and foot. Tab to the
  eye: what it says is whole in its box. With a download or another
  program keeping the machine from turning off, its lines above the
  power buttons are whole and clear of each other. With the built-in
  theme, all of it is as it was.
- **Rows as tall as larger text (#382).** Put `tooltip, notice,
  dialog.question, dialog.question > detail, menu > item { font-size:
  24pt; }` in `theme.css`. A mistake in `config.yaml` brings the notice:
  each line whole, none cut at its foot. Rest on a titlebar's third
  button: the words under the pictures whole. Hover the mark that the
  screen is captured, or a panel's clock: the tooltip's lines whole.
  Choose Log out… from the menu: the question and its line whole. Take a
  screenshot of an area (Print): the line of help at the foot whole.
  Take the theme's lines out: each as it was before.
- **The grid of every program on a narrow screen (#381).** At the same
  scale of 2 on 1366 by 768, open every program (`show_programs`, or
  Super and 1 in the launcher): five to a line, the launcher clear of
  both edges of the screen, where six ran 15 units off its right. The
  arrows walk across five, and Down goes to the program five on, under
  it. At a scale of 1, six to a line, as before.
- **The lock screen on a short screen (#379).** Set
  `output.scale: 2` on a screen of 1366 by 768 (or 1920 by 1080 at 2.8),
  and lock with the power buttons offered. Type a wrong password with
  Caps Lock on: "That was not right" and "Caps Lock is on" are both said
  under the field, above the buttons and clear of them, and your face is
  not shown; the field does not move as Caps Lock is pressed. Press a
  power button that asks first: its question is above the buttons and
  clear of those lines, and the field does not move for it (the lines
  saying who keeps the machine awake move up one). At a scale of 1 on a
  screen 768 or more tall the face is shown, and with the power buttons
  offered all is 22 units higher than it was, for the line kept for a
  question; without them all is where it was.
- **Unlocking just as a locked machine goes to sleep (#355).** Lock
  the session, and put the machine to sleep from the lock screen, or by
  closing the lid; as the screen goes black, unlock (with a finger, or
  the password typed ahead and Enter). On waking, the lock screen is
  shown, not the session, and asks again; nothing typed reaches a
  window. Woken first and then unlocked, it unlocks at once as before;
  unlocked with a finger the moment the lid opens, before the session
  has heard the machine woke, the lock screen may ask once more.

- **A security key that asks for its PIN on the lock screen (#363).**
  With `pam_u2f` set to ask for a PIN, lock the session and wait a
  minute: the key is not offered, the password unlocks, and
  what PAM says in `journalctl -t omorfos-lock-key` is from one start,
  not from one a second.

- **Two boxes for a secret come and go while a key is held (#354).**
  Run `pkexec true` and start typing the password; hold a key down, and
  meanwhile end the request (`pkill -f 'pkexec true'` from another
  terminal or over ssh) and start it again and end it once more, so that
  a second box comes and goes while the key is still down. Let the key
  go: the window underneath has no key until half a second after it
  went up, and nothing typed in that half second reaches it.

- **An X server whose window manager's connection is cut, with nothing
  open (#347).** With no program written for X11 open, cut the window
  manager's connection as any X11 program may:
  `xkill -id $(xprop -root _NET_SUPPORTING_WM_CHECK | awk '{print $NF}')`.
  Within a second the notice says the X server has been started again,
  `echo $DISPLAY` in a new terminal says what it said before, and
  `xterm` opens there in a frame like any other window. Before, nothing
  was said, no X server was started in its place, and `xterm` came up
  without a frame or did not come up. Restarting the compositor
  afterwards (`omorfosctl action restart_compositor`) brings the session
  back as usual, and `coredumpctl list` shows no new core of `omorfos`:
  the compositor stepping down had panicked in a drop and aborted where
  the connection was cut and not let go of.

- **The lock screen after a sleep shows the time it is (#353, ADR 127).**
  With two screens, lock the session and let the clock show a minute,
  then suspend and wake the machine some minutes later. Each screen stays
  black until the lock screen has drawn on it again, and then shows the
  time it is now, never the minute it went to sleep at, not even for a
  frame. Put it to sleep again as soon as it wakes, before both screens
  have come back: on waking the second time, both are black again until
  the lock screen draws, and it then unlocks as ever.

- **A password typed as the lid closes does not unlock on waking (#375,
  ADR 127).** At the lock screen, type the password, and close the lid
  at once as Enter is pressed. On opening it, the session is still
  locked: the lock screen comes back, maybe after a moment's black, and
  asks for the password again, which then unlocks as ever. A finger
  laid on the reader after the lid is open unlocks at once.

- **The lock screen says why a password failed (#180, finding 9; ADR 52,
  addendum of 5 December 2026).** With `locker` left as it is, lock
  (`Super+l`) and press a key.
  - *What went wrong.* Type a wrong password and Enter: under the field,
    a ringed exclamation mark and "That was not right" in red
    (`--danger`), the field shaking. It stays while the next is typed and
    goes at Enter. Turn Caps Lock on: "Caps Lock is on" in yellow
    (`--warning`) after an arrow over a bar, on the line under it, both
    at once. With `pam_faillock` set up (`deny=3`), three wrong tries:
    "The account is locked due to 3 failed logins. (10 minutes left to
    unlock)" or as your version words it, not "That was not right", and
    the right password then fails with it still said. Where `pam_faillock
    preauth` is `requisite`, the line is said in red, with no shake, as
    no password was handed over (#351), and no password is asked; `top`
    shows the helper started again about once a second, not over and
    over.
  - *The eye.* Type a few letters: dots. Click the eye at the end of the
    field: the letters, and the eye no longer struck through; again:
    dots. A right or middle click on it does nothing. Rest the pointer
    on it: "Show the password" under the end of the field, below
    anything said there, and "Hide the password" while it is open; with
    an error and Caps Lock both said, above the field instead. Tab from
    the field: the eye is ringed and says the same; Enter opens it; Tab
    again goes on to Sleep. With it open: a wrong password and Enter,
    then type: dots. Open it, press Escape, press a key, type: dots. Open
    it, press Log Out and at the question Escape: dots. Open it and leave
    the screen 30 seconds, press a key, type: dots. Hold the button down
    on it, press Escape, let go, press a key and type: dots. Open it and
    press Sleep; wake the machine: only the time, and typing shows dots.
    Open it and shut the lid; open it: only the time. With two screens,
    open it on one: the other keeps its dots; open it on the other: the
    first has its dots again; Tab goes from the field straight to Sleep,
    not to the eye. Unplug the screen it is open on: dots on the one
    left. Share the screen in a call before locking, and open the eye:
    whoever watches is shown nothing of the lock screen.
  - *The layout.* With `keyboard: { layout: 'us,pl' }` and the built-in
    `XF86Keyboard`, or `Super+space` bound to `next_layout`: "English
    (US)" is beside the field, to its right; the key changes it to
    "Polish" and back, typing nothing in the field, and what is typed
    after is typed with the one named. With one layout nothing is
    beside the field. On a narrow or scaled screen (about 560 units wide
    or less, as a laptop's at 2x, a phone or a screen at 4x), the name is
    on a line of its own under the field instead.
    Under a `pkexec` box the same key does nothing, as Super does
    nothing there.
  - *Not changed:* the key that wakes the screen still types nothing.

- **The task manager in a terminal (ADR 137, #360).** In a terminal of
  the session, run `omorfos-tasks`. The head is quiet: the processor,
  memory and what is waiting, each a figure and then a bar, green,
  yellow or red as it fills, with the load and the swap beside them;
  below, the processes, busiest first, the header in bold and the
  chosen row reversed, a faint line between the head and the rows. Tab
  shows the whole head as one table: each part's name, then what a row
  is of, then its figure set to the right, every figure ending in one
  column, and its graph from the same column on every row; the cores
  side by side, each with a graph, or a row each where the terminal is
  tall; faint lines between the processor, memory and what waits, and
  the devices, where there are rows for both. Tab hides it again. At the
  foot each key is in bold and cyan and what it does plain, on one line
  of a terminal 110 columns wide; with `NO_COLOR=1`, bold alone. `g`
  leaves out every bar, graph and line, and brings them back; Space
  holds the screen still, which a line says, and Space again goes on. `c m n p u` sort, the
  same key again reverses, and the row chosen stays with its process as
  rows move. `/` searches as typed; Escape clears and the row chosen
  before is chosen again. Start `sleep 1000` in another terminal, find
  it, press `e`: a question, which `n`, Enter or Escape answers no; `y`
  ends it, and Caps Lock on changes nothing. Paste "they" while a row
  is chosen: nothing is asked or ended. Make the terminal 40 columns
  wide: the name still shows, a figure is never cut from its unit, and
  the question wraps with its keys on screen; with Tab, each part of the
  head stands on columns of its own. At 40 by 24 and at 30 by 20, the
  devices have their rows before the cores (the maintainer's choice of
  8 December 2026): each part's first figure is there, as the
  processor's share and the battery's charge, and what does not fit is
  counted, `2 more` or `2 more not shown`, never cut; the cores are one
  line, as many as fit and how many more; "Not said here" is broken over
  lines; and the head may then take more than half, the processes
  keeping their heading and a row: at 30 by 20, a single row. The cores'
  count, where it needs a line of its own, comes only after each
  device's first row. At 30 by 17, `cat` a large file not read lately to
  `/dev/null`, so that the disk reads: its first row breaks over two
  lines, its name and then `read 4.0 KiB/s` or so, and stays on two as
  the disk goes still, with no count beside it. Look for the head not
  jumping: it does not gain and lose a line from one second to the
  next, and what is cut at its foot (on the laptop it was first drawn
  on, the last line of "Not said here") stays cut, reading after
  reading. Making the terminal wider or narrower, or Tab twice, puts the
  row back on one line. On a terminal 25 columns wide and tall enough
  for the disk's second row, write a large file, so that the disk
  writes: `wrote` and its figure break over two lines too, and keep the
  two, the second empty, as the disk goes still. At 40 by 20, read a
  large file again: the disk's `1 more`, beside `read 0 B/s` while it is
  still, has no room beside `read 4.0 KiB/s`, and the disk takes a line
  more, showing `wrote` under `read`; it keeps that line as the disk goes
  still, `read 0 B/s` and `wrote 0 B/s` under each other, so that the
  head keeps the length it had while the disk read, where it lost that
  line each second the disk was still. Look at the table's heading: it
  does not move as the disk reads and stops. Tab twice, or the terminal
  made wider or narrower, gives the line back.
  `q`
  leaves the terminal
  as it was. Then from a virtual terminal (Ctrl+Alt+F3, log in): the
  same, bars and graphs in ASCII, the lines of `-`, nothing dim, no
  character drawn as a box; where no locale is set there, as without `LANG`, all is ASCII
  and heat reads `63 C`. With a screen reader on the console (Speakup
  or Fenrir), the chosen row is read as the arrows move it, the
  question when `e` is pressed, what happened after `y`, and each
  figure before its bar; say whether it talks while nothing changes.
  Started from the launcher it opens its window (below).
- **The task manager's window (ADR 138, #360).** From the launcher, or
  `omorfos-tasks --window` in a terminal: a window framed by the
  compositor, titled Task manager, with a search and Hold along its top,
  the processes as a table, and End task at its foot. Rest the pointer
  over the table: the rows keep their places while their figures
  change; move it away and they sort again. Click a heading to sort by
  it, again to reverse. It opens with the keyboard on the list, nothing
  ringed, and letters typed there search; Tab walks End task once
  something is chosen, the button that folds the sidebar, the search,
  Hold, the sidebar and the list. Choose `sleep 1000`, press End
  task: a question, on Keep running from the keyboard, answering
  nothing for half a second; double-clicking End task leaves it
  running; End ends it, and Force end is offered if it lasts. Escape
  answers no. Nothing in it speaks to a screen reader yet. Installed,
  the launcher finds it as Task manager; Ctrl+W and
  Ctrl+Q close it. With `idle: { screen_off: 30 }`, leave a question up
  until the screens go off, and wake them with a click on its End:
  nothing ends, and a click half a second later does.
- **The task manager's views (ADR 138, #360).** In its window, the
  sidebar's Processes and Resources stand at the left, the one shown
  tinted, heavier and marked by a bar of the accent; Tab reaches them as
  one stop, Up and Down move along them and Enter shows a view. Processes has a tile each for the
  processor, memory, swap, waiting, the busiest disk and the network,
  each a figure in words and a small graph; narrow the window: tiles
  go from the right, and no figure is ever cut. Resources: each graph
  under its name and what it says now; scroll to More and its words
  (switches, fans, files open, uptime). Rest the pointer on the
  processor's graph: since 8 December 2026, a line down every graph at
  that moment and each head's figure then, with "N s ago" (the next
  entry); move off, they go. Tab to a graph, Left, Home, End and Escape
  do the same from the keyboard. Show as tables, in the View menu, and
  `g`, put a table in each graph's place and back. Say whether the graphs
  read well on a large screen. Point at a reading from the keyboard, or
  choose one in a table, and wait: its "N s ago" grows and its value
  stays; after two minutes it is let go. A table left on "now" stays on
  "now" as readings arrive. Rest the pointer on a graph without moving
  it: the line stays under it as the graph moves along; Tab to a graph
  and press Left twice: the line walks back two readings on every graph
  and stays there until the pointer moves.
- **The task manager's moment, grid and least size (ADR 138, asked 8
  December 2026, #360).** Open it from the launcher at about 900 by 650
  and show Resources: the graphs are two to a row as it opens, and View's
  menu ticks Grid. Rest the pointer half way across any graph: a thin
  line down that graph and every other in sight at the same moment, in
  one column down each column of graphs, and no box over any; each
  graph's head says, at its right, small and dim "N s ago" (or "1 min N s
  ago") before its figure then, memory and swap their use alone. Move
  along: the line moves on all of them; move into the gap between two
  graphs, or off the window: the line goes and every head says its
  newest figure again. Tab to a graph and press Left: the line on every
  graph, the heads "1 s ago"; Escape: gone. Narrow the window until one
  graph stands to a row: open View, List is ticked and Grid is dim; click
  Grid: nothing happens and the menu stays; Down from List goes over
  Grid to Show as tables. Widen it: two to a row again, Grid ticked.
  Narrow the window as far as it goes: it stops at 560 wide and about 382
  tall, the sidebar folded, the head of figures, three rows and End task
  still in sight. Then the same with `appearance: { scheme: light }`.
  Say whether the small "N s ago" can be read, and whether the line can be
  seen on each scheme.
- **The task manager's glass and the reason Grid takes nothing (ADR 138,
  chosen 8 December 2026, #360).** Over a busy wallpaper and a white
  window, open it from the launcher at about 900 by 650: its titlebar and
  its body are one sheet of glass, the same tint either side of the line
  where the titlebar ends, what is behind blurred alike under both, no
  letter behind readable. Click another window: titlebar and body dim
  together, still one sheet; click back: both lighter again. Over the
  white window in the dark scheme, and a black one with `appearance: {
  scheme: light }`, read End task in red, the search's edge and the
  buttons' edges, the dim hint at the foot, and the row chosen with its
  edge (on a solid tint, the rest of the table glass). Turn on
  `appearance: { reduce_transparency: true }` and open it again: titlebar
  and body solid in one colour. Any other program's titlebar is a little
  thicker than before (93%, 92% in light), and a program that asks for
  blur, as Ghostty with `background-blur`, is blurred as far as the
  titlebar now: say whether either looks wrong. Show Resources, narrow
  the window until one graph stands to a row and open View: Grid, dim,
  says "needs a wider window" after its word. Say whether the glass reads
  as glass at 93%, and whether the window reads as one sheet in both
  schemes.
- **The task manager under the launcher, and a scheme changed while it is
  open (ADR 138, "Focus is the desktop's", "The window follows the
  theme", #360).** With the task manager focused, open the launcher over
  it: its titlebar and its body stay lighter together, one sheet, with no
  line where the titlebar ends; open a menu of the panel, or click the
  panel's clock, and the same. Close the launcher and click another
  window: both dim, a frame or so apart at most. With it open, change
  `appearance.scheme` from `dark` to `light` in `config.yaml`, and back:
  the body turns with the titlebar, no seam. With `scheme: auto` and
  `day: { from: ..., to: ... }` set a minute or two ahead, leave it open
  as day turns into night: body and titlebar turn together over the
  minute. Edit `theme.css` to give `--glass-window` another colour while
  it is open: the body takes it as the titlebar does. With
  `window { backdrop-filter: none; }` in `theme.css` the body is solid
  and the titlebar still glass over it, as DESIGN.md now says.

- **The task manager painting only what changed (ADR 139, #360).** Run
  the sampler as before, at the laptop's own scale of 2, with nothing
  else open, and do what was done then: hover along the graphs in
  Resources, scroll the processes, fold and open the sidebar a few
  times, and the same with the window maximised. The graphs' fine lines
  follow the pointer at once, with no lag, maximised too; scrolling is
  smooth. Nothing is left behind of a line or a figure as the pointer
  moves, nor of a row as the table scrolls, nor at the edges of what
  was painted again; on the glass, nothing darker or lighter where it
  was. The task manager should take well under the 45% and 95% of a
  core it took hovering, and the compositor less than its 13 to 19%;
  each is for the maintainer to say, with the sampler's numbers. Then
  leave it alone, on each view, for half a minute each: its figures,
  graphs and rows change every second, with nothing left of what they
  said, and it takes less of a core than the sampler showed before.
  Close it and open it again: within about a quarter of a second of the
  rows showing, the busy processes have shares of the processor above 0%.
  Unplug the charger while the resources are in sight: the battery's
  tile says it is discharging, with nothing left of the words it had.
  Open View: under Show as tables, apart, Every second, ticked, Every 2
  seconds and Every 5 seconds. Choose Every 5 seconds: the figures and
  graphs move every five seconds, each graph still spanning two
  minutes. Show Processes: View is at the end of the row there too,
  Hold where it was; open it: the three paces alone, Every 5 seconds
  ticked. Choose Every 2 seconds, and the rows move every two seconds;
  back in Resources, its View ticks Every 2 seconds.

- **The task manager's look (ADR 138, "The look", #360).** Open it from
  the launcher, at about 900 by 620. Nothing is ringed as it opens; the
  search shows a magnifier and "Search by name, command or user" in dim
  words, after the button that folds the sidebar, across to Hold. Press
  Tab twice: the search is ringed, showing its caret; Tab: the ring goes
  round Hold; click anywhere but the search: the ring goes; click the
  search: it is ringed again. Hold has two bars before its word; click it: filled with the
  accent and heavier, the word the same; again, as it was. Over the
  processes, the figures are tiles a step darker than the window, each
  its name small and dim, its figure large in the monospaced face, four
  of them: Processor, Memory with "of 15 GiB, swap 4.5 GiB" under it,
  Busiest disk, and Network with its total and "in …, out …" under it,
  three whole at 900 wide beside the sidebar and four with it folded,
  and a small graph across the tile's
  foot, which fills from the right over two minutes; narrow the window:
  tiles go from the right, no figure cut. What the machine does not
  report is a small dim line at the right under them. The table's left
  edge is at the tiles' left edge, its headings small, dim and whole,
  "Processor" whole and never cut short, at any width. Along the foot, under a
  line from edge to edge, "Choose a process to end it" at the left and
  End task, dim, at the right; choose a row: the hint goes and End task
  is red. With a short list, the foot stays at the window's foot. In
  Resources, each graph is in a tile, titled at the left in the text's
  size and colour and what it says now large at the right, three
  featured graphs in sight at 620 tall; View stands at the end of the
  top row; Tab from the search goes to Hold, View, the sidebar, then the
  graphs. The tiles' small graphs fill from the right over the first two
  minutes. Then the same with
  `appearance: { scheme: light }`: the tiles a step darker than the
  cream, every word read easily. Say whether the tiles' darker step and
  their hairline can be seen on your screen in each scheme.
- **The task manager's shades, grid and order (ADR 138, #360).** Sort by
  Processor, leave the pointer on its heading and type a search: the rows
  go on being sorted as readings come; put the pointer on a row: they
  hold still. Scroll the table: a soft shade under the headings, and at
  the foot while more rows are below; the same on Resources' list. In
  Resources, at 900 wide, the graphs two to a row (a grid as it opens,
  since 8 December 2026), Tab going through them in reading order; at
  1280 wide, three to a row; narrow the window: one to a row, List ticked
  and Grid dim (the entry above). Say whether the shades can be seen on
  your screen.
- **The task manager's sidebar, View menu and pointer (ADR 138, 8
  December 2026, #360).** At about 900 by 650: the sidebar at the left,
  Processes and Resources, the one shown tinted, heavier and marked at
  its start by a bar of the accent; the button with a panel's sign at
  the top left. Click it: the sidebar folds away, the content takes the
  window's width, four tiles over the processes, the sign's arrow now
  pointing out; click it again: back. (Since 11 December 2026 folding is
  as the next entry says.)
  With `appearance: { reduce_motion: true }` it is there and
  gone at once. In Resources, View at the end of the top
  row, after Hold: click it, and a menu titled View hangs under it, its
  right edge under the button's, Grid ticked with its sign in the accent
  (a grid as it opens, since 8 December 2026), List, a line, Show as
  tables; click List: the menu closes and the graphs are one to a row. Open it from the keyboard: Tab to View, Down: the
  menu opens on the layout chosen, the row in the accent; Up, Down, End
  walk it; Enter chooses and closes it; Escape closes it, the ring back on
  View; `g` with it open shows the tables and ticks Show as tables. Click
  off the menu, on Hold: the menu closes and nothing is held. The
  pointer is the text beam over the search, and the arrow over the
  buttons, the sidebar, the menu, the rows, the headings and the graphs,
  pressed or not. Say whether the sidebar and the menu read as over the
  content without a shadow, in both schemes, and whether the fold
  button's sign alone is clear.
- **The task manager's sidebar folded to its signs, its tooltips, and the
  search quiet at open (ADR 138, 11 December 2026, #360).** At about 900
  by 650: Processes has a list's sign before its word, Resources a
  pulse's. Click the button at the top left: the sidebar narrows to a
  strip of the two signs in about an eighth of a second, the content
  widening with it a frame at a time, the signs not moving, the words
  cut at the edge as they go rather than ending in "…"; the search does
  not move. Click it again: it opens over about a fifth of a second.
  Folded, rest the pointer on a sign: after half a second its view's name
  in a tooltip against the strip, level with it; move onto the tooltip:
  it stays; click: Resources shown, the tooltip gone until the pointer
  leaves the sign. Escape with a tooltip up puts it away and does nothing
  else. Tab to the strip: the tooltip of the sign the ring is on at once,
  moving with Up and Down. Rest the pointer on the button: "Show sidebar"
  or "Hide sidebar" under it. Narrow the window under 720: the strip by
  itself; the button then opens the sidebar over the content, nothing
  under it moving; choosing a view, Tab, a click off it or Escape folds it
  back, Escape giving the ring back to where it was. With
  `appearance: { reduce_motion: true }` it folds and opens at once. Open
  the window afresh: nothing ringed, the keyboard on the list; type a
  name: the search fills and the rows narrow, the keyboard still on the
  list. Say whether the tooltip reads as over the content in both
  schemes, as the menu does without a shadow.
- **The task manager in a terminal, three repairs (ADR 137, reviews of
  11 December 2026, #360).** Run `omorfos-tasks` in a terminal, press
  `/` and paste a long log (100 KB or more): `q` or Ctrl+C after it are
  taken at once, and the search holds 256 characters. Search for
  `omorfos-tasks`, choose its own row and press `e`: it says it is this
  task manager and to quit it instead, and nothing is ended. Start
  `bash -c 'exec -a "$(printf "☺️%.0s" $(seq 60))x" sleep 1000'` and look
  at its row and the one under it: the row is cut at the terminal's
  edge, and the next row's number and user are whole; quit with `q`:
  the terminal wraps long lines again.
- **Secret prompts: cleaned polkit command, real-or-fake note, focus ring,
  Esc hint, multi-admin switcher, Caps Lock + error, and GnuPG mismatch
  retry (ADR 119, #180 finding 9).** Run `pkexec /usr/bin/true`: the
  command `/usr/bin/true` appears under the polkit message in JetBrains
  Mono, wrapped without truncation; the dim note ("Everything else is
  dimmed; Super does nothing.") sits beneath it; the focused password
  field has a 2 px accent ring outside its border; and `Esc cancels`
  (with `Esc` as a keycap) sits beside Cancel and Authenticate under a
  hairline. When multiple administrators exist (e.g. your user and
  `root`), your user is asked first and **Switch user** switches to
  another account, highlighting its label in `--warning` with
  "(another account)". Turn Caps Lock on and enter a wrong password: the
  error in `--danger` after its sign and "Caps Lock is on" in
  `--warning` after its sign appear together on the line under the field,
  and turning Caps Lock off clears only the warning. Change a GnuPG key's
  passphrase (`gpg --passwd`) and enter two differing new passphrases:
  the box shakes, says "The two were not the same." in `--danger`, and
  asks again without cancelling GnuPG.
- **The lock screen after a sleep (#350, ADR 52).** With `locker:
  [omorfos-lock]`, lock, press a key, and type part of the password
  without Enter; shut the lid (or `systemctl suspend`) and open it
  again: only the time shows at once, without fading. Press Enter (and a
  second key if the first press fell in the wake turn): nothing is tried
  (no wrong password is said, and the field does not shake), and the
  field comes into view empty; the password then unlocks at its first
  try. Typing and waiting under thirty seconds without a sleep leaves
  the field as it was. With two keyboards or two mice, hold the same key
  or button on both as the lid shuts, unlock after opening it, then let
  go of both: nothing reaches the window under them. With a fingerprint
  reader, lock, sleep and wake: the finger is asked for again within a
  second or two, though the reader is slow to come back, and unlocks.
- **Secret prompts: large text and a short screen (ADR 119, #180
  finding 10).** With the built-in theme, run `pkexec /usr/bin/true`: the
  box looks as it did but for its buttons, now as wide as their words
  and 36 tall, and nothing in it is cut. Put `* { font-size: 22pt; }` in
  `theme.css` and ask again: every row is as tall as its text, the
  message, the command and the label whole, and `Esc cancels` on a line
  of its own over the buttons. Then on a short screen (1366 by 768 at
  `output: { scale: 2 }`, or any screen at a scale that leaves about 384
  units of height): the box is no taller than the screen, the note
  ("Everything else is dimmed; Super does nothing.") is gone, a thin bar
  stands at the box's right and a shade at its foot, and Authenticate is
  past the foot. The wheel and Page Down bring Authenticate into sight,
  Page Up goes back; Tab to the eye, Cancel and Authenticate scrolls to
  each, and typing brings the field back, with the line under it; what
  is typed goes to the field throughout, and a click on Authenticate
  once scrolled to it answers. A wrong password leaves the box where
  what went wrong, under the field, is seen, not at its top. With
  Authenticate tabbed to, make the screen shorter (a lower mode, or a
  larger scale): Authenticate is still in sight. At `output: { scale: 4 }`
  on 1366 by 768 the box is as narrow as the screen, its words wrapped
  and Authenticate whole. And `pkexec` on a path a thousand characters
  long, at scale 1: the box scrolls, and the note is still in it, over
  the label. Worth judging by eye: the box's top and foot cut flat at the
  screen's edges while there is more past them, and whether starting at
  the top (what is asked in sight, the field perhaps not, on a screen
  shorter still) is right.
- **Secret prompts: Super, captures and pasting (ADR 119, #340).**
  In a virtual machine or remote desktop that asks for every key, the
  notice says every key but Super goes to it, Super still opens the
  launcher, and Super+Escape takes the keys back. While a polkit or
  `omorfos-pinentry` prompt is up with the eye open, a screenshot or
  screen share shows the dim over the session without the box, while
  the capture mark still shows on screen. With two lines on the
  clipboard, Ctrl+V in `omorfos-ask` and on `omorfos-lock` pastes only
  the first line, and Ctrl+C or Ctrl+X in the field leaves both the
  field and the clipboard as they were.
- **Secret prompts: a box takes only what was sent to it once the
  compositor had its picture (#348, ADR 48 and 119, addenda of 5
  December).** What #348 is about, keys reaching a box before the
  compositor has its picture, comes and goes far quicker than a key can
  be timed by hand; the tests drive it, and here only that nothing else
  changed is tried. Change a GnuPG key's passphrase (`gpg --passwd`): the box asking
  for it again comes up empty, and GnuPG takes the same passphrase typed
  into each. Run `pkexec true`, type a wrong password and Enter, and
  press Escape as soon as the box says it was wrong: the box goes at
  once. With two administrators, open the eye, type, and press Switch
  user: the field is empty and the eye shut. Type a wrong password, then
  Enter: the eye is shut for the next try too.
- **Programs told the rate the screen refreshes at (#328).** On a
  screen that is not 60 Hz (an external screen at 75 or 144 Hz; the
  laptop's own may say 60.0 or 59.9-something), `wayland-info` (or
  `weston-info`) shows `wl_output`'s mode at its real rate, in
  millihertz, as `xrandr` in an X11 program shows it, not 60 Hz; after
  choosing another mode in `config.yaml` (`mode` under `outputs`) it
  follows. Windows, the pointer and animations move as smoothly as
  before, and a game or video at the screen's rate keeps to it.
- **The portal's question in the session's language, and its button
  lit under the pointer (#320).** With `LANG=pl_PL.UTF-8` for the
  session, share the screen from a browser: the question, its buttons
  and the line at the foot of each screen while the screen is picked
  are in Polish (machine-translated: say what reads wrongly). In any
  language, the pointer on Cancel or Share lights it, and lights
  nothing once it is off the box; picking a colour (a colour picker in
  a browser or GIMP) is as it was, its loupe following the pointer.
- **A glass titlebar drawn as before, for less (#319).** Nothing about
  windows' titlebars looks other than it did: glass, its top corners
  round, over a moving and a still wallpaper, with two screens; and a
  window ruled `private: blur`, shared or in a screenshot, blurred
  whole, titlebar and all.
- **The shell following a configuration it cannot watch (#309).** Hard
  to bring about by hand: with `fs.inotify.max_user_instances` set low
  (`sudo sysctl fs.inotify.max_user_instances=16`, then restart the
  session), `~/.local/state/omorfos/session.log` says the panel, the
  notifications or the wallpaper cannot watch the configuration, and a
  change to `theme.css` still shows within a second or so. Set it back
  afterwards.
- **The compositor following a configuration it cannot watch (#322).**
  As for #309, with `fs.inotify.max_user_instances` set low enough that
  the compositor itself cannot watch: the notice of problems says the
  configuration is looked at each second, as it cannot be watched; a
  change to `config.yaml` (a workspace added) still takes effect within
  a second or so. Set it back afterwards.

- **The number of how loud or bright (#398).** Press the keys for the
  volume and the brightness: after the bar, at the right, its number, as
  `40%`, in the colour of a notification's title; the bar is as long at
  `5%` as at `100%`, and ends just short of the number.
- **The volume's bar outlined (#180, finding 11).** Press the keys for
  the volume and the brightness, in the dark scheme and the light, over
  a white window and a black one: the bar under the words has a line of
  dim text's colour round its whole, so that where full would be is
  seen past the part that is full, which is in the accent as before and
  ends in the same line; nothing else in the notification looks other
  than it did.
- **Colour and font inherited, and a dialog for each (#305, ADR 110,
  step 3).** With no `theme.css`, nothing looks other than it did; look
  at five: a portal's question (share the screen from a browser), the
  box that asks for a password (`pkexec true`), the lock screen
  (`omorfosctl action lock`, then a key), the welcome card
  (`omorfosctl action show_welcome`) and a notification with buttons
  (`notify-send -A ok=OK hello`). Then write, in `theme.css`:
  `:root { color: #e0af68; font-family: serif; }`: menus, the panel, the
  launcher's rows, notifications and the cards are written in it, but
  what is meant to differ, as what a program in the launcher says of
  itself, dim, and the button that goes on, on the accent, keeps its
  own colour. `::selection { background: red; }`, and Ctrl+A
  in the launcher, the password box and the lock screen: what is
  chosen is on red in each. `notification > button { background: red;
  }`, and `notify-send -A ok=OK hello`: its button red, and a portal's
  question's buttons as they were. `lock { background: #301010; } lock
  > dialog > button { border-radius: 18px; }`, and the lock screen: its
  ground dark red and its buttons, with a power button offered, rounder,
  the desktop and every other question as they were. `dialog.question
  > input { color: red; }` is refused, saying to write `dialog.password
  > input` or `lock > dialog > input`, and the session goes on with the
  theme before.

- **Unlocked by a finger while typing (#307, ADR 52, addendum of 2
  December 2026).** With `locker: [omorfos-lock]` and a finger enrolled,
  lock (`omorfosctl action lock`), start typing the password, and put
  the finger on the reader before Enter, typing on: nothing reaches the
  window under it until half a second has gone by with no key, or a
  click. Lock again and unlock with the password and Enter, keeping the
  last letter down a moment and typing on at once: nothing reaches the
  window until every key is up and half a second has gone by, and it is
  told of no key held. A security key, where there is
  one, does as the finger does. With `pkexec true` asking, lock over it,
  type, and unlock by the finger typing on: the box is not typed into
  until half a second with no key, and then has the keyboard.

- **What the two high findings of #180 left (ADR 48 and 111, addenda of
  2 December 2026).** In a terminal, run
  `(sleep 10; pkill -x pkexec) & pkexec true`, type a wrong password and
  Enter, and wait without typing; as the prompt goes, type into the
  terminal: nothing reaches it until half a second has gone by with no
  key, or a click. Run `pkexec true` and answer with the right password:
  the terminal has the keyboard at once. Run `omorfosctl action
  restart_compositor` and type at once as it comes up: nothing reaches a
  window until half a second has gone by with no key. Ask for a
  screenshot from a browser in a sandbox: Tab to Take picture, Shift+Tab
  brings the ring back to Cancel; Tab, then a letter, brings it back to
  Cancel too, and Enter refuses; Tab, Shift alone, and Enter a moment
  after takes the picture. The question before leaving (`shut_down`) and
  the screens' question (the display key) do the same with a letter,
  the letter still reaching the window. Tab through the question at once as it comes
  up: nothing moves for half a second; Tab four times quickly and Enter:
  nothing is given. Lock the screen, have a browser ask for a picture
  meanwhile, unlock and click Take picture at once: nothing is given
  until it has been seen half a second. Type a passphrase into
  `gpg --sign`'s box with the last letter still down as Enter goes down,
  then let go: the window under it is not told of the letter. With
  `idle: { screen_off: 10 }`, leave a question up (a browser asking for
  a picture, or `shut_down`), the pointer on its button that gives, let
  the screens go off, and click to wake them: nothing is given; a click
  half a second later gives. In a program that draws its own pointer large (a game,
  or a drawing program's brush), the pointer is no larger than 256 pixels
  across. Run `(sleep 5; pkill -x pkexec) & pkexec true`, type into the
  box and keep a key held down as it goes: the window under it has the
  keyboard back five seconds later, and the key typed nothing into it.

- **Super the desktop's alone, Ctrl the programs' (#291, ADR 125).** In
  a terminal, `Ctrl+C` stops a command and `Ctrl+Shift+C` copies, as the
  terminal has it; `Super+C` does nothing anywhere, in `xterm` too
  (#290). `Alt+Tab` switches programs, held to choose; `Alt+\`` goes
  through the windows of the program in front; `Super+Tab` does nothing.
  `Super+W` closes the window, `Super+Q` the program. With no `locker`
  written in `config.yaml`, `Super+L` locks with `omorfos-lock`; with
  `locker: null`, it says there is nothing to lock with. In a text
  field of a program, `Super+Left` and `Right` go to the ends of the
  line and `Super+Up` and `Down` to those of the text, with Shift
  choosing; the same in the launcher's field. In the launcher, the lock
  screen and the box that asks for a password, `Ctrl+A`, `C`, `X`, `V`
  and `Z` choose all, copy, cut, paste and undo, and `Super+A` does
  nothing; `Super+1` still goes to the launcher's first mode. A
  `config.yaml` with `keyboard: { super_as_ctrl: true }`, or a `keys.yaml`
  with `defaults: ordinary`, is refused as a mistake, and said to be.
  The card of the keys and the welcome card say
  `Ctrl+C, X, V, Z` for copying, and `Alt+Tab` for switching.

- **The modes coming out of the launcher (#302, ADR 123).** Open the
  launcher and press Up: All, then Programs 70 ms on, each a button of
  glass of its own, 8 apart and 8 over the launcher's top, each fading
  in, growing a little and rising 8 to its place; no bar behind them.
  The ring is 2 wide just inside the edge of the mode the keyboard is
  on, in the accent, and on the mode shown, filled with the accent, in
  the colour written on it. Left and Right move it; Enter goes to the
  one ringed. Escape, or the pointer away from them for a moment: they
  fold back, Programs first, All 40 ms on, each fading and shrinking a
  little, without sinking. Hover a mode: its tint fills its glass. Click
  Programs: the grid. Click where a mode is folding back, or between the
  two: the launcher closes. With `appearance.reduce_motion: true` they
  appear at once in place and go together, only fading. With
  `launcher > modes > button { font-size: 22pt; }` in `theme.css`,
  nothing is cut. In both schemes the glass reads as the launcher's.

- **A state of any element further out (#301, ADR 110, step 2).** With
  no `theme.css`, nothing looks other than it did. Then write, in
  `theme.css`, `window:fullscreen titlebar tab { color: red; }`, and tile
  two windows side by side: their titles red; float one, and its title
  is as it was. `notification:hover > title { color: red; }`, and
  `notify-send hello`: the title red while the pointer is on it. `menu >
  item:checked > kbd { color: red; }`, and a window's menu: the keys of
  "Keep above" red only while it is on. `launcher > modes > button:hover
  > kbd { background: red; }`, and the launcher's modes under the
  pointer: the key of the mode pointed at, red. `dialog.about > list:focus
  > shade { color: red; }`, and "About", Shift+Tab: the shade at the foot
  of its list red. `menu:state(closing) item { color: red; }` is refused,
  with what to write instead, and the session goes on with the theme
  before.

- **"About", keys and the welcome card's heading (#277).** Build with
  `make nightly` and open "About": the pill beside omorfos says
  `nightly-` and the commit, where it said "Version 0.1.0"; a package
  built from a release's tag says the version alone. Its credits: each
  name whole, its licence wrapped in the column at its right, and whose
  it is wrapped under them, nothing cut. The card of the keys, the
  welcome card's keys and the launcher's foot: every key of one letter,
  digit or sign as wide as any other, what is on it in its middle; the
  key that switches a program's windows shows `` ` ``, not "Grave". The
  welcome card: as much room over each step's heading as under it.
  "About"'s credits in even columns, each name in the left half and its
  licence in the right, both wrapped from their left, a little room
  between one credit and the next; scroll the box: its
  thin bar clear of the words, inside the box. On a short screen the card
  of the keys' list runs down to the line at its foot, with no bare band
  over it. On the welcome card press Next: the wide dot slides on, the
  one left narrowing and dimming as the next widens into the accent; with
  `reduce_motion` it moves at once.

- **`omorfosctl` on Tab (#248, ADR 124).** After `sudo make install`, in a
  new bash, zsh and fish each: `omorfosctl ` and Tab offers its commands
  and options, zsh and fish each with what it does;
  `omorfosctl config set appearance.sch` and Tab completes the key, and
  Tab again offers `dark`, `light` and `auto`, in zsh and fish each with
  what it means; `omorfosctl config set ` and Tab lists the keys, in zsh
  and fish each with what it is;
  `omorfosctl action ti` and Tab gives `tile`, then `left`, `right`, `top`
  and `bottom`; `omorfosctl action spawn ` and Tab offers programs, as
  `foot`; `omorfosctl --socket /tm` and Tab completes a path, then
  `omorfosctl --socket /tmp/x st` and Tab gives `state`.

- **Lines only between windows (#269).** Put a window in the top left
  quarter of a workspace (drag it to the corner), and choose another
  for the top right from those offered: the line between the two is
  drawn, down to the middle of the screen and no further, and none runs
  across the empty half below. Rest the pointer on where the line across
  would be: the pointer shows it can be dragged, and nothing is drawn;
  drag it, and the window above grows or shrinks with it. Fill all four
  parts: every line is drawn whole, as before.

- **Workspaces put in another order (#242, ADR 121).** With
  `workspaces: [web, code, chat]` and a window on each, open the
  overview and drag "web" in the strip a little way: it grows a little,
  above the others, and follows the pointer; over the third place, the
  others glide left. Let go: "web" is third, the panel shows it third,
  `Super+3` reaches it and `Super+1` reaches "code". Drag one below the
  strip and let go, or press Escape while dragging: it glides back.
  Close the overview and press `Super+Ctrl+Shift+Left` and `Right`: the
  workspace shown changes places with its neighbour and stays shown;
  at either end nothing.
  With `appearance: { reduce_motion: true }` nothing glides. Then
  `omorfosctl action restart_compositor`: the order and each window are
  as they were. Log out and in: the order is `config.yaml`'s again.

- **A workspace dragged over the windows (#268).** In the overview, with
  two windows on the workspace shown, drag a workspace from the strip
  down over one of the windows: it is drawn over the window, not under
  it, and that window does not take the lit border of the one picked;
  the one that had it keeps it. Let go there: it glides back to its place
  in the strip, and the pointer picks windows again.

- **A still pointer in the launcher (#180, finding 20).** Open the
  launcher, rest the pointer just below its field, and type a letter so
  that the list grows under the pointer: no row is lit, and Enter starts
  the first that matches. Move the pointer a little: the row under it is
  lit, and Enter starts that one.

- **Where a dragged window would land (#180, finding 11).** Drag a
  window by its titlebar to the left edge of the screen: the half it
  would take is washed over, as before, and now has a line round it in
  the colour of a focused window's border, plain even over a window of
  the same colour.

- **Reduced motion (#180, finding 19).** With
  `appearance: { reduce_motion: true }`, lock the screen and press a key:
  the time is already where it stays, and the name and the field fade in
  under it without rising. Show the desktop, go to another workspace and
  back: the windows are where they were, not gliding in.

- **Caps Lock on the lock screen (#180, finding 9).** Lock the screen,
  press a key, then Caps Lock: "Caps Lock is on" is under the field, and
  goes when it is pressed again. In Polish, "Caps Lock jest włączony",
  and the eye says "Pokaż hasło" and "Ukryj hasło".

- **Setting a value without the file (#180, finding 12).** In a
  terminal, `omorfosctl config set appearance.reduce_motion true`: the
  desktop stops moving at once, and `config.yaml` has the line, the rest
  of it as it was. `omorfosctl config set appearance.reduce_motion often`
  is refused, saying why, and the file is left alone.

- **Keys as signs or as words (#272).** Open the root menu: Terminal ends
  with the signs of Super and Enter, Run… with Super and the space
  bar's sign. `omorfosctl action show_keys`: Enter, Tab, Backspace and
  the space bar are signs on the card as well. Then
  `omorfosctl config set appearance.key_names words`: the menu, opened
  again, says "Super+Enter", and the card, at once if it is shown, names
  every key, "Super" and "Enter" each in its box; in Polish the space bar is "Spacja" and the
  arrows "Lewo", "Prawo", "Góra" and "Dół". A window's menu does the
  same.

- **`Super+?` shows the keys.** Press Super, Shift and `/` together: the
  card of the keys comes up; again, or Escape, and it goes.

## Where this is going

omorfos is small, fast and driven by text files, but what is being asked
of it now is a whole desktop: a bar, a dock, a way to switch windows,
settings, and programs to start with. It should look modern, in
the frosted-glass manner, and stay simple, clean, accessible and above all
secure (wish 10).

The priorities in [AGENTS.md](../AGENTS.md) do not change, and they
settle what comes first here: security, then correctness, then
performance, then everything else. Three things follow from them.

- **The compositor stays small.** What can be a program of its own is one
  (ADR 18), so that a fault in a dock is not a fault in the session.
- **Nothing is required that can be optional.** The applications in stage
  7 come with omorfos and are not needed by it. Someone who prefers
  another file manager, panel or notification program can have it.
- **Looks are built once.** The design language and how effects are drawn
  are decided before the bar and the dock are written, not after.

And one thing beside them, which is what omorfos is for as much as being
small and safe is (ADR 99): **the standards there are, before any of its
own.** It speaks what desktops have agreed; where they have agreed
nothing it says so ([STANDARDS.md](STANDARDS.md)) and takes it to those
who could, so that the desktops are easier to be beside, for its users
and for theirs. It is not to be one more way of doing what there are
already too many of.

## How the stages were ordered

1. What takes a day and is felt every day comes first.
2. Decisions that many later things rest on are made before those things,
   each as an ADR, and cost little.
3. What stops omorfos being used all day comes before what makes it
   pleasant: sharing a screen in a call matters more than a dock.
4. The look comes before the shell that is to wear it.
5. Applications come last, because they are the most work, the least
   bound to omorfos, and need the toolkit decision of stage 2.

Five things change that order where it would have cost more than it
saves: four found by a review of the roadmap on 2026-10-25, and a fifth
decided the day after:

- **A known gap does not hold its stage open.** An item that begins
  "Known gaps" is written down so that it is not forgotten, and is taken
  when the code beside it is touched. None stops omorfos being used all
  day.
- **Some of stage 8 comes straight after stage 3**, being cheap and of
  use at once: `omorfosctl report`, which every report from real
  hardware has wanted; the parsers fuzzed, for security; the links
  between documents checked; what a version promises, and CI that finds
  a breaking change not marked as one; and the first release, which is
  the first real run of the release pipeline. Each stays in stage 8,
  where it is described, and is taken first.
- **In stage 4, `appearance` and the redrawn theme come before glass**:
  more waits on them (the portal's settings, `reduce_motion`, `scheme:
  auto`) than on the blur.
- **What waits on another project says so** ("Waits on"), and is not
  started until that has changed.
- **What lets the compositor be started again comes early** (ADR 60):
  the holder at the end of stage 3, since it ends what ADR 59 began and
  makes trying each later change on real hardware a matter of installing
  it; and the relay straight after it, ahead of the rest of stage 3, since
  until it is there a compositor started again closes every window but
  Qt 6's, and nothing else asked for spares the user as much.

## 1. Quick wins

Small, independent, and each an improvement the day it lands.

- [x] The launcher on `Super+Space` (wish 2). The root menu, which had
      that key, is on `Super+Escape` until the bar has its menu.
- [x] Mouse and touchpad set apart (wish 4): the touchpad scrolls the
      natural way by default and the mouse does not, each with its own
      setting.
- [x] Pointer speed and acceleration, for the mouse and for the touchpad.
- [x] Titlebar buttons: close, minimize, maximize, coloured, each a part
      of the theme (wish 3), at the right since ADR 68 and at the left
      since ADR 97. Double-click on a titlebar maximizes.
- [x] A menu on a right click of the titlebar (wish 3): the same three,
      and shade (roll the window up into its titlebar), keep above the
      others, show on every workspace, send to a workspace (ADR 31). The
      first three of those are also actions, to bind keys to: `shade`,
      `keep_above` and `stick`.
- [x] What a window is kept as, told to panels and taskbars over IPC and
      set by rules: shaded, above, on every workspace.
- [x] The root menu, and the titlebar's, driven from the keyboard:
      arrows, Enter, Escape.
- [x] The work pushed and seen to pass in CI, on amd64 and arm64, the
      XWayland tests with it.

## 2. Decisions

Each is an ADR, written and agreed before the code that depends on it.
Most are a day of thought and no code.

- [x] **The design language** (wish 10), in `docs/DESIGN.md` (ADR 32):
      Inter and JetBrains Mono, sizes and spacing, radii, a dark and a
      light palette with one accent and the contrast measured, glass with
      a floor to how see-through it may be, what moves and how, signs
      from Lucide, and reduced motion, reduced transparency and high
      contrast as settings from the start. What is someone else's is
      credited in `CREDITS.md`.
- [x] **How effects are drawn** (ADR 33): blur is a shader, in one file
      left out of coverage, checked at every start against a software
      blur that is tested and is its specification; everything that is a
      decision is outside that file. Shadows are pictures made on the
      CPU. Nothing is blurred again until what is under it changes.
- [x] **What components and applications are written with** (ADR 34):
      one toolkit, ours, `omorfos-ui` grown by need into one, for the
      shell and for the applications. Text editing comes from the text
      library already used, and speaking to screen readers from
      AccessKit. Two trials guard it: a long list scrolling on a dense
      screen, tried with the first list written, and the file manager,
      which comes last and may fall back to a toolkit that exists.
- [x] **Where omorfos meets the rest of the system** (ADR 35): the
      compositor speaks to no service. `omorfos-session` speaks to
      logind and systemd, `omorfos-lock` to PAM, `omorfos-ask` to polkit
      and for pinentry, `xdg-desktop-portal-omorfos` for the portals,
      and the bar to UPower, NetworkManager and the tray. Every one is
      optional, none runs as root, and a locked session is opened only
      by its user's secret.
- [x] **Workspaces that come and go** (wish 1, ADR 36): desktops made
      when wanted and removed when empty and left, one by default; and a
      solo workspace for each fullscreen window, as macOS has it, gone
      when the window closes or leaves fullscreen. The titlebar's second
      button means fullscreen. In a solo, pushing the pointer against
      the top brings down the bar and the titlebar, and against the
      bottom the dock.
- [x] **Who may do what** (ADR 37): a privilege is given to a program
      the compositor started itself, for a role the configuration names
      (`may: [panel]`), never by a name a program can choose. A program
      in a sandbox gets none and asks the portals, which ask the user.
      A mark while the screen is captured, one locker, and a prompt for
      secrets that cannot be imitated are the compositor's and no role
      alters them.
- [x] **Pictures of windows** (ADR 38): they never leave the
      compositor. It draws the switcher and the overview itself, and
      lends the dock a window's picture by drawing it in a rectangle the
      dock leaves empty, live and made small by halves. A rule can mark
      a window `private`, shown as its icon and left blank in captures.

## 3. What a day's use needs

Without these, omorfos is put aside for something else when the day
calls for them.

- [x] Workspaces as ADR 36 has them, in the model first: identities,
      desktops made and removed, `new_workspace`, the number keys making
      the next one, one by default, and what the IPC says of them.
- [x] Fullscreen on a workspace of its own: the solo, the window going
      back where it was, and the titlebar's button meaning fullscreen.
- [x] In a fullscreen workspace, the panels and the titlebar brought
      back by resting the pointer against an edge (ADR 36).
- [x] The same by pushing against the edge, without the wait, on a real
      mouse or touchpad.
- [x] Not at all while a program holds the pointer (ADR 57).
- [x] Tiled workspaces (ADR 39): a workspace made for up to four
      windows that fill the screen between them. First the model, with
      two windows side by side made from the titlebar's menu and by a
      key, each told it is tiled, and a window that leaves giving its
      room up.
- [x] What is brought back at an edge staying while the pointer moves,
      so that a titlebar away from the edge can be reached.
- [x] The lines between tiles drawn and dragged.
- [x] A line that stops where a window says it can be no smaller, and a
      part of the theme for the line.
- [x] A window that says it can be no smaller than its part, when the
      part is made or the window says so later, given more room without
      the line being dragged.
- [x] Three and four windows, changing places and focus by direction.
- [x] A window changed over with another by dragging its titlebar onto
      the other's part.
- [x] Windows that share a workspace keep their titlebars; only the
      panels hide (ADR 39, "Titlebars after all").
- [x] A tile's titlebar without the rim and the edge of glass that
      floats, which doubled the lines between tiles: windows that fill
      the screen or a part of it are `:fullscreen` to the theme, and
      have no edge (#276, ADR 110).
- [x] An empty part of a tiled workspace filled by the next window to
      open there.
- [x] A window that is open already put beside one that is tiled or
      fullscreen, without opening it there.
- [x] Pictures of the arrangements at the titlebar's second button,
      when the pointer rests on it.
- [x] A window dragged to an edge of the screen put in a tiled
      workspace, with the half it would take shown before it is let go.
- [x] Choosing a window for an empty part from those on the desktop,
      shown small (ADR 38), made small in one step for now.
- [x] Titles under the windows offered in an empty part, which a
      private one, shown blank, needs most.
- [x] A window offered in an empty part as one box, its picture and its
      title: washed over whole, chosen by a click on either, with a faint
      border, which shows where a private window's blank is, and a state
      of the `offer` part for the title under the pointer; the wash shown
      over a private window's blank, under which it is hidden now; and the
      titles of a row on one line, under the tallest of its pictures.
- [x] Icons beside the titles of windows offered in an empty part, and
      large in the middle of a private window's blank (ADR 38): the one
      its program gives, or its application's, as the switcher has them.
- [ ] Windows made small by halves (ADR 38), once the renderer for
      real hardware can draw from what it drew: before the switcher.
- [ ] A window dragged out of its part to float again, at the size it
      had before it was put there, as the maintainer asked on 29 November
      2026 ([#247](https://github.com/omorfos/desktop/issues/247)), so
      that leaving a split is as easy as making one. An ADR first, for the
      maintainer: how far from the part, or from every edge, it is let go
      to float rather than be offered a part; where it floats, at its old
      place or under the pointer where its titlebar was taken; what becomes
      of the part it leaves and of the windows left in the split; and
      whether an action does the same from the keyboard.
- [ ] A workspace's arrangement of parts changed after it is made, as the
      maintainer asked on 30 November 2026
      ([#270](https://github.com/omorfos/desktop/issues/270)): between two
      by two, two side by side or one above the other, and two on one side
      or end with one on the other, the windows in it going to the new
      arrangement's parts. To settle first: how it is chosen (a key, the
      arrangements' pictures, or dragging), which window goes to which
      part, and what becomes of a window left with no part.
- [ ] The windows offered in an empty part put away, and brought back,
      as the maintainer asked on 30 November 2026
      ([#275](https://github.com/omorfos/desktop/issues/275)): Escape puts
      the offer away and leaves the part empty, the wallpaper showing,
      and the part can be filled later, as Snap Assist lets a window be
      snapped into the gap. To settle first: what Escape is bound to,
      the offer having no keyboard today, and whether a click on the
      wallpaper of that part, or anywhere else, puts it away too; how it
      comes back (a click in the part, a key, the arrangements' button,
      or "Send to workspace"); and whether a put away offer is
      remembered, through a switch of workspace or a restart of the
      compositor (ADR 60).
- [x] A window that nobody asked for, opening while a fullscreen
      workspace is shown, left on the desktop unseen (activation
      tokens).
- [ ] A link clicked in VS Code opened its page in Firefox without
      Firefox coming in front, found by hand on 17 November 2026, where
      links in other programs and files from a file manager do bring
      theirs in front. VS Code was running as a Wayland program. Whether
      it asked for a token, handed it on, or was refused is not known:
      what it says to the compositor (`WAYLAND_DEBUG=1`) is to be read.
- [x] Roles (ADR 37): components started by being handed their
      connection, `may` on what `autostart` and `spawn` start, panels,
      taking the keyboard and locking each behind a check of the role,
      the `lock` action and `locker`, and the user told what was refused
      and how to allow it.
- [x] Programs in a sandbox recognised (`security-context-v1`) and shown
      nothing they may not have: not panels, locking, the list of
      windows, or the way a sandbox is made.
- [x] Pictures of a screen (`ext-image-copy-capture-v1`), for a program
      with the `capture` role, with a mark on the screen while they are
      taken that is not in them. `omorfos-screenshot` saves one of every
      screen, and `Print` starts it. It is written through the file
      behind the program's buffer, without `unsafe` (ADR 115).
- [x] Nothing of the pointer told while locked: a program following it
      (`ext-image-copy-capture-cursor-session-v1`) is told it has left,
      and where it is again only once unlocked (#362, ADR 37).
- [x] A picture put on the clipboard instead of, or as well as, saved:
      `screenshots.destination`, `--to`, and `Shift+Print`. With it the
      `clipboard` role and `ext-data-control-v1`, since a program
      without a window cannot otherwise set the clipboard.
- [x] A clipboard that outlives the program that copied: a manager of
      our own with the `clipboard` role, which would also let
      `omorfos-screenshot` stop at once (ADR 42).
- [ ] What `omorfos-clipboard` keeps, offered as a history to choose
      from: the clipboard with a history of stage 6, which is the same
      work and is taken there.
- [x] Forgetting what was copied after a while, for passwords copied
      from where nothing says they are secret: Proton Pass in Firefox
      clears what it copied only while its popup stays open.
      `clipboard.forget` empties the clipboard that many seconds after
      what the keeper kept, unless something else was copied since.
- [x] The `private` rule, which leaves a window blank in any picture
      taken of the screen, for as long as it matches (ADR 38).
- [x] Pictures of one window (`ext-foreign-toplevel-image-capture-source`),
      and the screenshot tool taking one of the window with focus, with
      `--window` and `Alt+Print`.
- [x] Pictures of a window as large as it is, and see-through where it
      is, saved so by `omorfos-screenshot --window`.
- [ ] Known gaps in pictures of a window: it is given in the frame
      omorfos draws, with no way to ask for it without; one taken in
      the memory of the graphics card is solid, see-through only in
      shared memory; and a titlebar of glass is in it as its tint alone,
      with nothing of what is behind it, which is not in the picture.
- [x] A private window blurred in pictures in place of blank, as a
      choice of the rule (`private: blur`): the whole frame under glass
      that blurs it, blank where glass is solid. A blur hides less than a
      blank does, which the guide says (ADR 38).
- [ ] Known gaps in a blurred private window: a picture of it by itself
      is blank, being drawn without glass; and how far it is blurred is
      not the theme's to say.
- [x] A private window's last moment, as it fades when closed, left out
      of pictures as the window was.
- [x] The menus of a program written for X11 with a private window left
      out of pictures with it, the program known by the process it says
      each window is of (`_NET_WM_PID`).
- [x] A coverage gap that comes by timing, seen once on 15 November 2026
      in the gates without a graphics card and not on the run after: a
      picture PipeWire has taken away while it was held
      (`omorfos-pipewire`'s `Held::drop`, and the portal's `held.gone()`
      in `xdg-desktop-portal-omorfos`), which only some runs reach. The
      tests are to bring it about for certain. Done: the test waits for
      PipeWire to take the memory back (#191).
- [x] The portal's question said in the user's language, and what it
      says while the screen to share is picked, as messages of its own
      (ADR 79, #320), in English and Polish.
- [x] The portal's question lights the button under the pointer, as
      the theme's `dialog.question > button:hover` says, drawn again as
      the pointer comes onto a button or leaves it, or the box (#320).
- [x] The portal's question laid out again when the theme changes while
      it is up: the box takes the size the new theme makes it, a press is
      taken where its buttons are drawn now, and, where they moved, the
      half second before it gives starts again (#383).
- [ ] The button the portal's question lights under a pointer that has
      not moved, when a theme change moves its buttons but not the box's
      size, is the one by the layout before, until the pointer moves or
      something else draws it again: how it looks only, as a press goes by
      the new layout (found by verify on #383).
- [ ] Known gaps in what is private: a notification about a private
      window is in a picture, as is a menu of a program written for X11
      that does not say what process it is of; a program cannot yet say
      of its own window that it is private; and the panel lists every
      window by its title, a private one's too, with a title cut short
      whole in its tooltip, all of it in pictures, as the panel is not
      told which windows are private (ADR 84); and so a bell on its
      button when it wants attention, and on its workspace's, though that
      workspace is not shown (#396).
- [ ] Sharing the screen in Firefox froze once, on real hardware, just
      after a private window opened, and not again with every picture
      logged: what failed, if anything, is not known. Waits on: its
      happening again.
- [x] The stream that sharing a screen in a browser or a call needs
      (PipeWire), in buffers of the GPU so that nothing is copied, with
      the user asked each time.
- [x] What is under a pointer that does not move found again when a
      window comes, goes or moves under it: that window is told, and the
      pointer looks as it ordinarily does until it says otherwise.
- [x] The mark that says the screen is captured under a panel along the
      top, in the corner the panels leave, and not over its end.
- [x] The mark on the screen whatever the panels keep: a program with the
      role of a panel keeping all of the screen, or all but a line, had
      put the mark below the screen or past its left, so that pictures
      were taken with none showing (security review, 12 December 2026;
      ADR 37). It is as near the corner the panels leave as it fits, and
      in the screen's own corner where they leave none.
- [x] Resting the pointer on the mark says which programs take pictures,
      of the screen or of a window on it (`tooltip` in the theme).
- [x] The program a screen is shared with named, not the portal that
      shares it: found from where its stream goes in PipeWire (ADR 43).
- [x] The mark shown while a microphone or a camera is being recorded
      from, through PipeWire, with what records named the same way.
- [x] A camera a program opens itself, not through PipeWire, seen as well:
      by which processes have the camera device open.
- [ ] Known gaps in what records: a program whose open files cannot be
      looked into, as in some sandboxes, has a camera open unseen; one
      that keeps a camera open without taking pictures is said to
      record; and with PipeWire 1.0, which does not say its own process,
      what records sound through PulseAudio is named as `pipewire`.
- [x] A pointer an application draws itself, as programs written for X11
      do, given to programs following the pointer as it is drawn, not as
      the ordinary one.
- [x] Known gaps in pictures of the screen: a screen that is turned is
      given as it is stored, not as it is seen. There is no turning a
      screen yet; it comes with arranging the screens, below. Done with
      `rotate`: pictures of a turned screen are drawn the right way up.
- [x] The portals answered by a program of our own,
      `xdg-desktop-portal-omorfos`, started with the session: so far
      the settings that tell applications light from dark and the
      accent, read from the theme and told again when it changes.
- [x] The Screenshot portal, with the user asked each time by a
      question of the backend's own, over everything, which is not in the
      picture.
- [x] The portals' question drawn as parts of the theme of its own,
      `question`, `question-detail` and `question-button`, not the
      launcher's.
- [x] An application that asks the portals named by its desktop entry,
      not by the identifier its sandbox gives it.
- [x] Colours picked for applications through the Screenshot portal,
      from a still picture of the screen, the picking being the consent,
      under a crosshair and beside a round loupe.
- [x] A screen or a region of one picked over still pictures of the
      screens, with `Shift+Print` and `omorfos-screenshot --pick` (ADR
      44).
- [x] The portal picking the same way, after the user has said yes.
- [x] Windows in the picker: the compositor saying where each is, the one
      under the pointer outlined, and a click taking it whole.
- [x] Colours picked from any screen, each shown still over its own.
- [x] Sharing the screen through the portal, as a PipeWire stream, with
      the user asked each time, and the mark on the screen while it is
      shared. The compositor puts each picture straight into memory the
      reader maps, nothing copied on the way; only while something reads
      the stream, only as the screen changes, and no more than sixty times
      a second. A reader that comes anew, as a call's preview and then the
      call, is shown the screen at once, and sharing carries on through
      the session being locked, showing nothing of it.
- [x] The screen to share picked, where there is more than one, as a
      picture is picked: the one under the pointer, by a click or Enter.
      The picker says what to do at the bottom of each screen, and a line
      round a screen that is shared or recorded says so, in nothing that
      is shared.
- [x] A layer surface with a subsurface that reaches out past it, left
      or up, drawn and pointed at where it is: it was put out of place by
      as much, which took the picker off its screen when its line of what
      to do was wider than the screen. The line is still kept within it,
      as text cut off at the edge reads better than text running off.
- [x] A screen that changes size goes on being shared at its new size:
      the stream offers it, what reads it agrees on it again, and is given
      memory made to it, of the card or shared.
- [ ] A screen changing size while it is shared has only been tried by
      the tests, which resize a screen of their own, and a shared window
      changing size by hand in Firefox. A laptop's own screen driven at
      another rate while it was shared went on being shared, by hand on
      17 November 2026; its modes are all of one size, so a change of
      size is still to be tried, with a screen that has more than one.
- [x] A window shared by itself, when the application can take one: the
      user picks it over the still screens, or the screen from beside
      every window, and it is shared whatever covers it, at its size as
      that changes. Found as it was made, and put right for screens too:
      a picture of the old size given as one of the new, and memory of
      the old size used for the new, each when the size changed just as
      a picture was asked for.
- [x] A window covered by others reached in the picker, to share or take
      a picture of: Tab outlines the next window down under the pointer,
      and round again, where before the user had to cancel, move it and
      ask again.
- [x] The window Tab reaches drawn over the rest from a picture of it
      alone, taken as the picker goes up of each window another covers,
      so that what is to be shared or taken can be seen first.
- [ ] Known gaps in reaching a covered window: its title is not said
      beside it; a window partly off its screen is shown squeezed into
      the part on it, and one whose picture holds a shadow of its own a
      little smaller; and there is no row of the windows there are, each
      with its title and picture, for one under nothing the pointer is on.
- [x] The pointer over a window that is shared, drawn into its pictures or
      sent beside them as a call asks, where it is in the window's picture:
      a program may follow it over a window as over a screen.
- [x] A line round a window while it is shared, as there is round a screen:
      over its frame and under the windows over it, and in no picture.
- [x] A region of a screen shared, drawn by a drag in the picker, cut from
      pictures of all of the screen in memory of the portal's own.
- [ ] Known gaps in sharing a region: not in memory of the card, which
      would need the GPU to cut it; a screen that changes size ends it;
      and with one screen, an application that can take only a screen is
      given it at once, with no picker to draw a region in.
- [ ] Known gaps in sharing the screen: the size the application is told
      is in pixels, not in units of layout; a choice cannot be remembered
      for next time; and a program in a sandbox, a Flatpak's, sharing
      through the portals is named as the portals' frontend, its own
      process numbered as its sandbox numbers it, where one from the
      distribution is named for itself, by its desktop entry's name
      (#229); entries are read once, so a program installed during the
      session is named by its file until the next. (The user stops sharing
      from the desktop since ADR 114: the mark's menu, the root menu and
      `stop_capturing`.) A reader that cannot take buffers of the GPU is
      still given pictures read back and turned on the CPU.
- [x] The pointer sent beside the pictures when a call asks, as
      PipeWire's cursor metadata, so that moving it makes no new picture of
      the screen: where it is with every buffer, its picture with it, and a
      buffer of that alone when only the pointer has changed, no more than
      sixty times a second. The compositor lets a program that may take
      pictures follow the pointer by itself.
- [x] Only what has changed copied while the screen is shared: the
      backend says, for each of the stream's buffers, what has changed
      since a picture was last put in it, and the compositor reads back
      from the GPU and writes only that, and what changes. The backend
      says in the log how the pointer was asked for, and how many pictures
      and buffers of the pointer alone it sent.
- [x] Programs hand over pictures in the memory of the graphics card
      (`linux-dmabuf`), in what the card can draw, which are drawn without
      being copied. Without, a program that draws with the card, as a
      browser does, drew everything without it: Firefox was at 95% of a
      core while a screen was shared. Tested on a card where there is one,
      and skipped in CI.
- [x] Sharing the screen in the memory of the graphics card: the stream
      offers memory of the card in each layout the compositor can draw
      into and the card can make, and shared memory last; what reads it
      takes the first it can. The compositor draws each picture straight
      into that memory, and nothing reads a pixel back or turns it. Where
      the card cannot be had, or what reads the stream cannot take its
      memory, pictures go through shared memory as before. Tested on a card
      where there is one, and skipped in CI. Tried by hand, sharing a 4K
      screen with a video playing took omorfos from 60% of a core to 18%,
      about what the screen costs it with nothing shared, without stutter.
- [ ] Known gaps in sharing in the memory of the card: the compositor
      waits for the card to finish each picture in its loop, which a fence
      the backend waits on would spare it; only layouts of one part are
      offered; and what reads the stream is not asked which layouts it
      prefers, only offered those that can be made, each in turn.
- [x] The portal's settings read from `appearance` once there is one
      (stage 4): the scheme, the accent and reduced motion. High contrast
      is told as off until there is a setting for it (stage 8).
- [x] A screen's resolution and refresh rate, as `mode` under `outputs`:
      that size at that rate, or at the fastest, and what the screen says
      suits it best if it cannot be had, which the user is told. A change
      is followed as soon as the file is saved. It is chosen in the
      configuration crate and only applied by the hardware backend, which
      no test runs: tried by hand only.
- [x] Screens above and below one another as well as side by side, as a
      listed screen's `place` says, next to the one listed before it.
- [x] A screen's place nudged along the edge it shares with the one
      before it: lined up at the start, the middle or the end of it
      (`align`), and moved along by an offset in units or as a share of
      its length (`offset`), as a laptop below a monitor and a little to
      its left is; and the user told when the first listed is given a
      place, which says nothing.
- [x] The screens and the modes each offers, in the IPC state and by
      `omorfosctl screens`, written as `mode` takes them.
- [x] A screen turned on its stand (`rotate`), drawn turned and given in
      pictures the right way up; in a window inside another desktop it is
      not used, and pictures there are the right way up too.
- [x] One screen made primary (`primary: true`): the notice is shown on
      it, the windows of a screen unplugged go to it, and it stands in for
      the first wherever there is no better screen to choose.
- [ ] Programs written for X11 told which screen is primary, as RandR
      has it, for games that go fullscreen there. Smithay asks it only by
      waiting for the X server's answer, and the X server can be waiting
      on the compositor at the time: tried, it froze the tests as the
      server started and as it was started again. Waits on: Smithay, for
      a request that does not wait.
- [x] An arrangement of the screens for each set that may be plugged in
      (`arrangements`), followed as screens come and go.
- [ ] A screen once plugged in remembered, and a scale that suits it
      chosen for it (asked on 18 November 2026). Today a screen is told
      from another by the socket it is on (`name: HDMI-A-1`), so that
      another monitor on the same socket has the last one's settings;
      and nothing chosen while running is kept. `output.scale: auto`
      took how dense a screen is, over 120 to the inch, whatever kind
      of screen it is, until ADR 100. On the maintainer's laptop, 3840
      by 2160 and some 280 to the inch, that chose 2.5, which is too large: 1.75
      is what suits, and 2 will do, which is some 150 to the inch; and
      a scale of 2 set for every screen, to put that right, is far too
      large on the monitor then plugged in. A screen read from nearer
      can have things smaller on it. To do, in this order:
  - [x] What the market chooses, found out before a rule is settled:
        the scale other systems give by default to the panels there
        are, laptops by size and resolution, monitors on a desk,
        televisions; written up, with the laptop above as one point:
        done on 19 November 2026, by Fable 5.2, from the other
        systems' code and documents and with nothing run, and written
        up in
        [reviews/2026-11-19-what-scale-other-systems-choose.md](reviews/2026-11-19-what-scale-other-systems-choose.md).
        The market gives that laptop 2 to 2.5, and 1.75 is nobody's
        default; and every system that aims at a density aims a laptop
        denser than a monitor, where omorfos has 120 for both. It says
        what that leaves to decide for the guess.
  - [ ] What the survey could not find out, found on the machines
        themselves: what the laptop's panel says its size is, which
        for the old rule's 2.5 is 342 mm wide or less where 15.6 inches is
        345; and what Windows and macOS choose where the survey has
        only users' word for it, over 250% and on a television. The
        panel, read from its EDID on 23 November 2026, is a BOE
        NV140QUM-N53 of 14 inches, 309 by 174 mm, 316 to the inch, for
        which ADR 100's rule gave 2.5: 2 is now taken up to 0.35 over
        it, which gives it 2 and changes no screen of the survey's. It
        names no model in its name and no serial, which a screen known
        by what it is has to allow for. What Windows and macOS choose is
        still to be found.
  - [x] A screen known by what it is: its maker, model and serial, as
        it says them, and the socket only where it says none. What is
        set for a screen by its socket's name goes on working. Done
        through names of the user's in `screens` (ADR 103), which
        `outputs`, `arrangements` and `mirror` take in place of a
        socket's; read from the EDID's first block by `omorfos-core`,
        and shown by `omorfosctl screens`. Not yet seen on hardware, as
        the backend that reads the EDID is run by no test. Known gap:
        `wallpaper.screens` in `config.yaml` names screens by their
        sockets still.
  - [x] A better guess: from how dense a screen is and how far it is
        read from, by the kind it is (a laptop's own, a monitor, a
        television, told by its size), rounded to a
        whole scale where one is near, those being the sharpest. A
        screen that says nothing of its size, or what cannot be so, as
        televisions and projectors do, is guessed from its resolution
        alone, and never so small or so large that it cannot be used.
        The rule is settled, in
        [ADR 100](adr/0100-a-screens-scale-by-how-near-it-is-read.md),
        from what the survey found: 135 to the inch under 20 inches
        and 110 from there, told by size and not by socket; quarters
        up to 2 and halves beyond; a television, and a screen that
        says nothing true, by resolution alone. It gives the laptop
        above 2. Built in `Scale::for_screen`, with what it gives each of
        the survey's screens as its tests, and guessed again when a
        screen is driven in another mode; not yet seen on a screen, as
        the hardware backend that asks it is run by no test. Known gap:
        when this rule is first taken up by a change of compositor
        under the relay, a screen beside one whose scale changed moves,
        and windows come back at their places in the old layout, on
        the next screen or off every screen, as they would with any
        change of layout between compositors
        (finding 2 of the review of pull requests 44 to 48):
        a kept window not on its screen is to be put back on it.
  - [x] Everything of a screen remembered once it has been plugged in:
        its mode and how often it is drawn, its scale, where it stands
        among the others, which way up it is, and whether it shows what
        another shows; and plugged in again, at any socket, it is as it
        was. In three layers, each over the one before, as the rest of
        what is settled is to be: what omorfos guesses; what the
        session has kept for that screen; and the user's own files. A
        guess is made once, when a screen is first seen, and kept: one
        made later never takes the place of what is kept, through a
        screen pulled out and plugged in, sleep, and the compositor
        started again. Done for the scale guessed at each size, and the way the display
        key keeps, in `$XDG_STATE_HOME/omorfos/screens.yaml` (ADR 104);
        the mode is what the screen says each time. Left for Settings:
        its place and rotation chosen while running.
  - [x] Guessing again when asked: `omorfosctl`, and Settings when
        there is one, has omorfos guess anew for a screen and keep
        that in place of what it kept; the user's own files are changed
        only where the user says so. Done as the `guess_scales` and
        `guess_scale` actions, which `omorfosctl action` and keys
        reach; Settings, when there is one, is to offer them.
  - [x] Known gap to close with it: `omorfosctl state` says how large a
        screen is in units of layout, after its scale, which reads as
        its resolution and is not: both are to be said. The state and
        `omorfosctl screens` say its scale and its size in pixels beside
        its size in units.
- [x] The windows of a screen that was unplugged put back on it when it
      is plugged in again (asked on 17 November 2026): today they go to
      the primary screen and stay there. Each window is to go back to
      the screen and the workspace it was on, at the size it had, unless
      the user has moved or resized it since, which is taken as its
      being where they want it. A screen is known again by its own name
      (EDID) where it has one, and by its socket otherwise. Done in the
      desktop model (`remove_output_known`, `bring_back`), by what the
      screen says it is, with its socket where it says no serial, as its
      kept scale is; a screen turned off and on again brings its windows
      back too. Known gap: what is
      kept lasts while the compositor does, and is lost if it is started
      again while the screen is unplugged.

What is left of this stage that is new, in the order it is to be done,
as decided on 2026-10-21: what is felt every day first, the lock screen
late so that it is written and reviewed with the care it needs, and
what only games and touchpads need last.

- [x] Keys for volume, brightness and media, with a small display of the
      level over the screen that goes by itself: `omorfos-session`, run
      once a key, sets the volume by `wpctl`, the brightness by logind,
      and tells players over D-Bus, and the level shows as a
      notification with a bar that the next press changes (ADR 46).
- [ ] Known gaps in those keys: a key held down changes the level once,
      as bindings do not repeat; none of them works while the screen is
      locked, which only our own lock screen should change; the
      keyboard's backlight has no keys; and the brightness of a screen
      outside the laptop, which only speaks DDC, is not set.
- [ ] More of a keyboard's own keys. Before any is bound, what each
      sends is checked on a real keyboard (`wev`), since makers differ.
      The touchpad switched off and on by its key (`XF86TouchpadToggle`),
      as an action of the compositor's, which has the touchpad already.
      The key marked with a star (`XF86Favorites`), which is made to be
      the user's, left unbound and written down as one to bind; what it
      does by default, a browser perhaps, is for the review of the
      defaults. Search and the calculator (`XF86Search`,
      `XF86Calculator`) open the launcher, the second once it does sums.
- [x] A switcher for `Alt+Tab` (wish 5): the windows in the order they
      were last used, each with its picture and title, walked through
      while Alt is held and chosen when it is let go. Flat first. The
      windows standing one behind another on a diagonal, turned through
      as a queue, is the same thing drawn another way and comes with
      stage 4.
      The order is that of use, most recent first, and is remembered
      between one use of the switcher and the next. While Alt is held,
      Tab goes through all of the windows and the order stands still:
      a window passed over on the way has not been used. When Alt is
      let go, the window chosen goes to the front of the order and the
      rest keep their places, so that one Alt+Tab goes back to the
      window before and another goes back again.
      Drawn by the compositor, each window small in its place over its
      title, as ADR 38 has it.
- [x] The switcher's icons: each window with the icon its program gives
      it (`xdg-toplevel-icon`), or its application's otherwise, and a
      private window shown by its icon as well as its title.
- [ ] The icons of windows elsewhere: the panel's list of windows, and a
      program written for X11, which gives its icon as `_NET_WM_ICON`.
      The icon theme is `hicolor` and then Adwaita, as for the shell's
      components; the user's own theme comes with the look.
- [ ] Known gaps in the switcher: windows are made small in one step,
      not by halves, so text in them is rough, and rougher still at the
      back of the queue; and the pointer moving over a window does not
      pick it.
- [x] Sleep, restart and shut down, by logind, and what the lid and the
      power button do. Sleep, by the lid or asked for, locks the screen
      first, with the locker in use until `omorfos-lock` takes its place,
      and waits for it to be locked, so that the machine never wakes
      unlocked. `omorfos-session` runs all session to do it, and
      `loginctl lock-session` locks too. The lid and the keys for sleep
      and for turning off are logind's, which already acts on them, so
      they are not bound (ADR 35).
- [x] Locking and sleeping when the user is away, after the times the
      configuration gives (`idle.lock`, `idle.sleep`), with no idle daemon:
      each once a time away, and held off by what is being watched.
- [x] Staying awake as the user asks (`stay_awake`, `stay_awake_for`, and
      in the root menu): nothing locks, goes dark or sleeps until it is
      asked again, its time is up or the session is locked by hand; the
      panel says so, until when, and a click there lets it go.
- [x] Programs that ask to be kept awake other than by Wayland heard too:
      by `org.freedesktop.ScreenSaver`, as Chromium, Electron, VLC and
      programs written for X11 ask, and by the portal's `Inhibit`, as
      programs in Flatpak do; each held only while the program that asked
      is there, and keeping the machine from sleeping also while the
      session is locked, so that music behind the lock screen plays on.
- [x] Keys and passphrases forgotten when the session is locked, as a
      choice (`lock.forget`): what `ssh-agent` holds (`ssh-add -D`), what
      `gpg-agent` has kept, and the PIN a smartcard was given, its daemon
      ended, so that a locked machine left behind has no key to use. Off
      unless chosen, since every key is to be given again after (ADR 14).
- [x] The radios, wireless, Bluetooth and the rest, known to omorfos
      whatever turned them off or on: a key the kernel handles itself (on
      a ThinkPad, `thinkpad_acpi`), a switch on the side, or another
      program. Each change is shown as the volume is, "Bluetooth off",
      with an icon for it; and the panel shows which are off, aeroplane
      mode when all are, from the compositor's IPC state, which gains the
      radios and says when they change. The keys are not bound: the
      kernel has already acted on them, and a binding as well would undo
      it. The radios are read from `/dev/rfkill`, which tells of each
      change as it happens, by `omorfos-session watch`, whose logind half
      is now its optional part, and which tells the compositor. The
      panel says "Aeroplane mode", or which are off.
- [x] Writing in languages that need an input method
      (`text-input-v3`, `input-method-v2`, `virtual-keyboard-v1`), for a
      program given the `input` role, its popup under the text and no key
      shown it while locked (ADR 47); and switching keyboard layout by
      the `next_layout` action, which no key is bound to.
- [ ] The layout shown: which one is being typed with, on the panel, and
      a key for `next_layout` decided with the other default keys.
- [x] A second input method refused, not the first: Smithay told the one
      there already that it may no longer be one and left the second
      untold, so the compositor answers for the input method itself and
      hands the first to Smithay. The fix is to be offered to Smithay, and
      this let go of once it has it.
- [x] Programs listed in `~/.config/autostart` started with the session,
      and the session's environment told to D-Bus and systemd, without
      which portals and much else do not find it. The environment was
      told already; the entries are started once at login by
      `omorfos-session autostart`, the system's too, as the specification
      has it.
- [x] A polkit agent, so that a program can ask for the administrator's
      password (wish 9): `omorfos-ask`, in the sealed prompt, the session
      dimmed behind it and the keyboard and pointer its alone, what is
      typed hidden unless asked to be shown (ADR 48).
- [x] `omorfos-pinentry` for keys and passphrases, GnuPG's and the SSH
      keys `gpg-agent` holds, in the same sealed prompt, in words of
      omorfos's alone, the key named by what GnuPG lists of it (ADR 58).
- [x] What `gpg-agent` asks to be confirmed, as a key added with `ssh-add
      -c` is each time it is used: decided to be said no to still, and
      `SSH_ASKPASS` not offered, as neither says what is asked, or of
      which key, but in a program's words (ADR 58).
- [x] The session blurred as well as dimmed behind the sealed prompt,
      once Glass has brought the blur: `sealed`'s `backdrop-filter`
      (stage 4).
- [ ] Screen readers: what the shell's components draw, the sealed prompt
      first, told to them over AT-SPI, as GTK and Qt programs are. Our
      components draw themselves, so each has to say what is on it and
      what it does; AccessKit, which speaks AT-SPI over D-Bus with zbus,
      is the likely way. Until then the eye's tooltip says what it does to
      those who can see it, and nothing tells one who cannot. A field for
      a secret is told with no value, the eye open or not, as any program
      on the session's bus can read the tree; the box described by what is
      asked, who is asked and the note; the eye pressed or relabelled, not
      both ([ADR 119](adr/0119-what-the-box-that-asks-for-a-secret-says.md); [review of the box that
      asks](reviews/2026-12-02-the-box-that-asks-for-a-password.md#8-what-a-screen-reader-would-be-told-and-that-the-field-must-never-tell-it-the-secret),
      finding 8).
- [x] Wallpaper (wish 6, ADR 49): `omorfos-wallpaper`, a colour or a
      picture per screen, filled, fitted, stretched, centred or tiled; a
      directory shown in turn, by name or shuffled, at an interval. PNG
      and JPEG, a photograph turned as the camera was held, a large PNG
      read a row at a time and no larger than the screen needs. What each
      screen was given is kept, and shown at once at the next login; a
      directory starts where it was kept, and its next picture is read
      before it is due. With nothing named it puts nothing up, and the
      theme's `desktop` shows.
- [x] Wallpaper, a fade from one picture to the next, done by the
      compositor's renderer through `wp_alpha_modifier_v1` (ADR 49).
- [x] The brand (ADR 55): the mark, the name, the icon and the
      wallpapers, drawn by `omorfos-brand` as omorfos is built and
      installed with it; the design language's grounds and accent taken
      from it. With nothing named, the wallpaper shows the one that came
      with omorfos, and a picture may be a pair, one for a dark desktop
      and one for a light one, shown as the theme is.
- [x] A directory of pictures that keeps pairs by their names (`-dark`
      and `-light`), so that a directory shown in turn follows the theme
      too.
- [x] More wallpapers that come with omorfos, drawn by `omorfos-brand`
      beside Prism, each a dark one and a light one: Spill, Horizon,
      Facets and Ground.
- [x] A choice of the wallpapers offered the first time the desktop is
      set up, with the rest of what is chosen then: on the welcome card.
- [ ] The lock screen's picture of the brand, drawn by `omorfos-brand`
      as the wallpapers are, its mark small in the bottom right, once the
      lock screen has a picture of its own (below).
- [x] Wallpaper, a directory watched, so that a picture put there or
      changed shows at once and not at the next turn; and a picture named
      read again when it changes.
- [ ] Wallpaper, what is left: other formats (WebP, AVIF, SVG) as they
      are asked for, each another decoder of untrusted input.
- [x] A screen that mirrors another (ADR 15): `mirror` in `outputs` and
      `arrangements`, the other's picture as large as fits, out of the
      space and unknown to programs, and hidden when the session locks.
- [x] Key bindings made beside the built-in ones (ADR 50): one written
      on keys a built-in binding uses takes its place, `unbind` does
      without one, and `defaults: false` has only what is written.
- [x] A screen turned off (ADR 15): `enabled: false` in `outputs` and
      `arrangements`, out of the space and unknown to programs, turned off
      by the backend; never every screen plugged in.
- [x] The display key (`XF86Display`, ADR 51) goes through the screens
      as configured, mirrored, and each alone, each kept only if Enter is
      pressed within 15 seconds and put back otherwise, since it is the
      key pressed when a screen has gone dark.
- [ ] A change to the screens made from Settings (stage 7) kept only if
      the user says so in time, and put back by the compositor itself
      otherwise, so that a screen left dark comes back on its own.
- [x] A lock screen of our own, `omorfos-lock` (ADR 52): the time and the
      password on every screen, PAM asked through `nonstick` by a helper
      for each way, the password, a finger and a security key at once,
      whichever is first unlocking; the locker started again if it ends
      with the session locked. Chosen with `locker: [omorfos-lock]`.
- [x] Only the time on the lock screen until a key or a button is
      pressed, and then the user's face, or their initials, and full name,
      the field and the ways rising into view; the time alone again after
      30 seconds left alone; a way other than the password shown only once
      it speaks, so that a key is shown only while it is plugged in
      (ADR 52).
- [x] The time alone again at once (with no fade-out), what was typed
      forgotten, and every helper stopped and the ways asked again once
      the machine has slept a second or more (`SleepWatch` in
      `omorfos-config`); the compositor also drops key and button presses
      stamped at or before the sleep was noticed while locked, and holds
      back as many of their releases, so Enter, a power button held, or a
      finger or key touched as the lid shut takes no effect after waking,
      unless its answer was already being taken in, which the lock
      screen drops by its clock that counts sleep (#350, ADR 52,
      addendum of 5 December 2026; what is left is the Medium item on
      its clock brackets below).
- [x] A frame a locker sent before a sleep and handled after it is not
      shown: on waking each lock surface is sent a configure of its own,
      and shown again only once the locker has acknowledged it and
      committed the lock surface after; `omorfos-lock` draws anew on
      every configure once locked. The compositor serves
      `ext-session-lock-v1` itself, as Smithay's cannot send a configure
      of an unchanged size (UPSTREAM.md), posts each of its protocol
      errors, and sends a locker that acknowledges nothing 64 configures
      at most (#353, ADR 127, addendum of 9 December 2026).
- [ ] Low, reliability (left by #353): the cover is said lifted by the
      clock that counts sleep at a full second, where the watch that
      drops presses from before a sleep counts 995 ms. Either alone is
      safe, as the cover lifts only once the locker has answered; to
      tidy, have both ask `SleepWatch`.
- [x] `omorfos-session` tells the compositor of every sleep with the
      session locked and lets it go only on what the compositor answers
      when asked after: what it said of itself before a wake, read after
      it, let a sleep straight after go uncovered (#353, ADR 127).
- [ ] Low, security (found by the security review of #353): a locker
      the relay kept across a compositor restart before it ever drew is
      ended with `null_buffer`, as the relay replays its lock surface
      with a commit and nothing attached, which Smithay let through and
      the compositor now refuses as wlroots does. The session stays
      locked and a locker is started again. To change, in the relay's
      `configured` (`omorfos-relay/src/keep.rs`): a lock surface with
      nothing attached passes the configure on to the locker to draw.
      Also to trace: a restart while the machine sleeps, where the relay
      would answer the wake configure itself with the frame from before,
      and the compositor come up anew takes the machine to be awake, so
      that an unlock from before the sleep the relay passes on after is
      let through (seen by the security review of #375).
- [ ] Low, reliability (found by the reliability review of #353): a
      `wl_output` whose global was withdrawn names the same screen when
      it stands again, so a locker asking for a lock surface on the old
      and then on the new one is ended with `duplicate_output`; Smithay
      told them apart by the object. To change: a lock surface asked on
      a withdrawn global is inert.
- [x] Medium, security (seen by the security review of #353, older
      than it): an ordinary program can make the compositor's state
      larger than `omorfos-ipc` reads in one message (`MAX_MESSAGE`, 64
      KiB), as some 64 windows with titles of 1024 characters do. The
      thread of `omorfos-session` that followed the state then ended, and
      with it the watcher, which lets go of sleep. It ends with status 0,
      as if it meant to, and the compositor starts again only a program
      that failed: that compositor never starts it again, not even as a
      new version of it, as taking that up waits for the process to end,
      which it has; and until a compositor is started anew the machine
      sleeps without the session being locked first, nor is it locked
      when logind asks, and nothing says so (reviews of #375; traced on
      11 December 2026).
      Asked directly, as it now is before a locked sleep is let go, the
      state cannot be read either, and each such sleep is held for
      logind's whole delay. To change: a state for the watcher without
      the windows, or the state the compositor says kept within the
      bound; a test first through a client with that many windows.
      Tried on 11 December 2026 and not merged, as its reviews found it
      trades one fault for another: the watcher failing, so that it is
      started again, where what the compositor says cannot be read. With
      the windows still there it fails three times in a second and is
      given up on, and the compositor takes the machine to be awake (ADR
      127, addendum of 9 December 2026): timed while a locked sleep is
      held, that lifts the fence on an unlock sent before the wake. The
      "keeps stopping" it would be told by reaches the user only in the
      same state, too long to read, so is likely never seen; without
      logind, where the watcher needs nothing of the state, it would fail
      for nothing. An end of the connection is not proof the compositor
      ended, either: it drops a follower whose backlog passes 1 MiB, and
      the watcher then ends as if meant to, and is not started again.
      Done on 11 December 2026 (#387), as the maintainer decided: the
      watcher follows only whether the session is locked and its locker
      covered, by `"follow_lock"`, and asks it by `"lock_state"`, each a
      short line; anything but the compositor closing the connection is
      a failure, and it is started again. A compositor too old to know
      them is followed by its state. A watcher given up on still takes
      the machine to be awake (ADR 127, addendum of 11 December 2026).
      The whole state, for the rest that read it, is #388. Left: a
      follower whose backlog passes 1 MiB is still dropped, and the
      watcher would then end as if meant to; at some 45 bytes a change,
      read as they come, that is beyond what anything can make.
- [x] Medium, security (#388): the state had no bound, and some 64
      windows of long titles made it longer than a message may be, so
      that the panel, the notifications and scripts could not read it.
      Done on 11 December 2026, as the maintainer decided (ADR 135): the
      compositor cuts a state that would be longer, names first, then
      windows, the focused and those on a workspace shown kept longest,
      with any workspace made only for them, saying how many in
      `left_out`; `"radios"` past 16 kinds or 32 bytes a name is
      refused; each problem is said once and cut to 512 bytes as JSON,
      what the configuration and the screens say kept until put right
      and of what goes wrong while running the newest 32. Left: the
      panel shows nothing of windows left out.
- [ ] Low, reliability (found by the reviews of #388): the problems
      the configuration says are kept however many there are; a
      `keys.yaml` with some 700 bindings to keys that do not exist makes
      the state leave the problems out whole, and near that size they
      come and go as the focused window's title changes length. Keep the
      first of them and say how many more (a new message): to decide.
- [ ] Low, reliability (found by the reliability review of #388): what
      is said once and holds on, that the locker or a part keeps
      stopping, `log-in-again`, `waits-for-x11`, is counted among the 32
      found while running, and 32 programs that cannot be started push
      it out for good. Say each as lasting, taken back when its cause
      ends: to decide.
- [ ] Low, experience (found by the reliability review of #388): the
      compositor's own notice compares the whole list of problems with
      the one dismissed, so a repeat of an older problem, which becomes
      the newest, brings it back. Show it only for a problem not
      dismissed, as the notifications do.
- [ ] Low, security (found by the security review of #388): where the
      windows are (`"placed"`, about 150 bytes a window that can be
      seen) has no bound either, so some 430 windows that can be seen
      make it longer than a message, and the screenshot tool can no
      longer pick a window. Bound it as the state is (ADR 135).
- [ ] Low, performance (found by the security review of #388): the
      state is made with a search through the windows for each window's
      handle (`handle_of`), so making it again takes time as the square
      of how many windows there are.
- [ ] Low, reliability (found by the reliability review of #387): a
      watcher newer than the compositor that started it, as after an
      upgrade, learns the compositor is too old only once its thread
      that follows it starts, after it has spoken to logind; should that
      compositor end meanwhile, the watcher subscribes to the next one,
      whose holder keeps the socket (ADR 60), and two watchers then hold
      sleep and ask for the lock. To change: before subscribing, read
      the first connection without waiting, and end if it has closed; a
      stand-in that keeps the connection open, as the compositor does,
      and one that ends after its error, to show it.
- [ ] Low, security (seen by the security review of #353, older than
      it): with the session held by a locker the configuration does not
      name and no `locker` set, a sleep heard before the watcher knows
      the session is locked asks for a lock, is refused, and is let go
      without the compositor being told of the sleep.
- [ ] Low (seen in the reviews of #353): a lock surface still covered
      after a wake is still given the pointer, the keyboard and
      presentation feedback, so a click on the black may press one of the
      locker's buttons before it has answered; and `sleeping()` counts
      screens turned off in the configuration among those to be black,
      so a sleep straight after a wake waits a frame it need not.
- [x] An unlock a locker sent before it knew the machine had woken no
      longer unlocks as it wakes: one that comes before the locker has
      acknowledged a configure sent on waking is refused as one as the
      machine goes to sleep is (#355), and a locker started again. When
      what says the machine woke is given up on, it is taken as a wake,
      with the configure sent (#375, ADR 127, addendum of 9 December
      2026).
- [ ] Medium, security (left by #375, found by its security review): a
      right answer whose check the machine slept through (PAM, a
      finger, a key), read by the locker after it has acknowledged the
      wake configure, still unlocks: the compositor cannot tell it from
      one begun after waking. `omorfos-lock` drops it by its clock that
      counts sleep (#350), the one defence there now; a locker named in
      the configuration that does not is as open as before. To decide:
      whether to say so where `locker` is described, or refuse lockers
      other than `omorfos-lock` this.
- [ ] Low, reliability (found by the reliability review of #375): that
      the locker has heard the machine woke is kept on each lock
      surface, so if the one screen it acknowledged on goes before it
      unlocks, the unlock is refused and a locker started again, and the
      answer asked for twice. To change: keep it on the lock, set by an
      acknowledgement of a wake configure and cleared as it is covered
      again; a test first, with two screens and the first withdrawn.
- [ ] Low, security (found by the review of #375): a session locked
      after `omorfos-session` said the machine was to sleep is covered,
      and so fenced on waking, only once it says so again as it hears
      the session locked; were that lost, an unlock sent before the
      sleep would be let through on waking.
- [ ] Low, reliability (found by the reviews of #375): with no screen
      at all as the machine wakes, every lock surface gone, an unlock is
      refused and a locker started on each try until a screen comes
      back, whose lock surface is then sent the wake configure. A finger
      or a key could unlock with no screen, but letting that through
      would let an unlock sent before the sleep through as well: to
      decide.
- [ ] Low, reliability (seen by the reliability review of #375, older
      than it): `omorfos-session` ending with status 0 while the machine
      is said to be about to sleep is neither started again nor given up
      on, so the machine is never said to have woken and every unlock is
      refused, a locker started each time.
- [ ] Medium, security (found by the security review of #350, raised
      by that of #375, as the compositor's fence stands behind it only
      for an unlock sent before the wake was heard): when all
      eight clock brackets in one check are wider than 5 ms, the check
      may say no sleep; if that is so of both the lock screen's checks in
      its first turn awake, a right answer from before the sleep is taken
      in. Narrowed on 11 December 2026: where every bracket was wide the
      check said no sleep at all; now the tightest is taken, whose lower
      bound never makes a sleep up, and grown over a tight baseline by a
      second less 5 ms it is a sleep. A wide one never sets the first
      baseline, nor moves it but on a sleep, after which each check may
      say the same sleep again until one is tight, the lesser harm (ADR
      52). Left: a wide bracket falls short of the truth by as long as
      its thread was held after reading the clock that counts sleep, so a
      sleep is still missed where that is more than the sleep less
      995 ms: one of a second through a thread held more than 5 ms, one of
      three through one held more than 2 s; and a sleep before any tight
      check was ever made. To change: what holds the
      thread between the reads is not known; a check that waits for a
      tight bracket, at the cost of a turn, would close it.
- [ ] Low, reliability (found by the reviews of #350, older than it):
      `Helper::stop` waits for the helper it kills on the lock screen's
      own thread, now on every sleep; one stuck in the kernel on a device
      coming back after waking would hold the lock screen still.
- [ ] Low, security (found by the reliability review of #350, to be
      shown): a password helper stopped on a sleep while PAM checks may
      end before `pam_faillock` counts the try, so that a password tried
      and the lid shut within PAM's delay is not counted; each such try
      costs a sleep of a second or more.
- [ ] Low, security (found by the security review of #350, to be shown):
      a keyboard remapper (keyd, kanata) that sends keys held before the
      sleep again through uinput after waking stamps them after it, and
      they pass the compositor's drop if they come after it noticed the
      sleep.
- [ ] Low, security (left by #350): a key or button the compositor took
      in before the machine froze, but had not sent, reaches the lock
      screen after waking, and is taken in if the lock screen has already
      had a turn awake: a key or two, not a password.
- [x] Sleep, Restart, Shut Down and Log Out from the lock screen, without
      unlocking (ADR 53): asked of `omorfos-session`, each offered only
      where logind lets it be done without a password; all but sleep
      asked about first; who keeps the machine on said; `lock.power` to
      have none of them.
- [ ] The lock screen's Sleep, Restart, Shut Down and Log Out each with the
      sign the root menu gives it (a moon, a door, an arrow turning back,
      a switch's), drawn through `omorfos-icons`, as the maintainer asked
      on 15 November 2026.
- [ ] The lock screen anew, from its mock, as the maintainer asked on 1
      December 2026 ([review of the mocks](reviews/2026-12-01-the-mocks-and-the-components-proposal.md), finding 10), decided in an ADR that amends ADR
      52 and 53 before it is built:
      - Asleep: the time and the date under it, and how to wake it said
        in other words than "any key or click, and it wakes", with the
        mock's pulse on a sign beside the words and not on the words, so
        that they stay at 4.5 to 1: a few slow breaths as the screen is
        shown or woken, done within five seconds, then still, so that
        nothing loops (WCAG 2.2.2) and a screen locked for hours draws
        nothing; none under `reduce_motion`. Proposed, for the maintainer
        to confirm.
      - Rather than a notification's words, a count of what came while it
        was locked: one bell and a number, which says the least, as the
        maintainer chose on 1 December 2026; never one per program.
      - Every action of leaving the session has, each its own button, as
        ADR 53 offers them now, Log Out among them.
      - Switches for accessibility within reach before unlocking, the
        fewest that help: larger text, the screen reader, the on-screen
        keyboard, high contrast. Each is for that screen only and writes
        nothing; nothing else of the settings is there. Where each starts
        is the person's to set, in `config.yaml` and in Settings, so that
        the lock screen opens as they need it every time. The greeter's,
        before anyone is logged in, start as the system's configuration
        says, which Settings changes only with an administrator's
        password.
      - The battery, read from the kernel (`/sys/class/power_supply`)
        without the D-Bus ADR 53 keeps from the locker; not the network.
      - What is behind it, a setting: the wallpaper, a colour, or the
        screen blurred. Blurred, it is one picture made by the compositor
        as it locks, never what is drawn after, blurred strongly enough
        and dimmed so that words and faces cannot be read through it, made
        once (about a millisecond's work) and never live; where it cannot
        be made, a colour, never the screen unblurred. The lock program is
        never given the screen. The maintainer agreed this on 1 December
        2026; which is the default is the ADR's to say.
      - Unlocking chooses no user; choosing one is the greeter's alone.
      - A fingerprint and a security key, which the locker already asks
        for through PAM, each said by a pill with its sign, Lucide's
        Fingerprint and Key, side by side in the middle under the field,
        well apart; each shown only while its way is waiting, as the
        locker already knows from what PAM says, so a machine with no
        reader shows none.
      - Every failure said in words, to the screen reader as well, as
        DESIGN.md's "Lists, fields and cards" has it, and the on-screen
        keyboard the session's own.
- [x] A quieter log, begun (as found in the log of a session on
      2026-10-23): a program disconnected for breaking the protocol is
      said, by name and process, and why; the components end quietly when
      the session does, telling that from being sent away; what the
      Wayland library would print of it, unsigned, it no longer does; and a
      setting named as the guide names it, `lock.power`, is said how to
      write.
- [x] Visual Studio Code, which was disconnected seconds after it
      started for destroying its icon's buffer before the icon, made to
      work: window icons served by omorfos, an icon's lost pixels let go
      (ADR 54).
- [x] The programs the session started asked to close before it ends, and
      given two seconds, so that they end as on any desktop and not with
      the compositor gone from under them; asked again, it ends at once.
- [x] What the programs the session starts write kept in the journal, each
      under its name, and not in omorfos's log: those the compositor
      starts, and those the autostart entries list.
- [x] New versions taken up without logging in again (ADR 59). The
      programs that come with omorfos started again when their files are
      installed: the clipboard keeper handing what it holds to the new
      one first, the portal waiting for a screen being shared to stop,
      the agent for its prompt to go. The compositor itself cannot be
      swapped under its windows; its new version is said, to be used at
      the next login.
- [ ] Buffers in shared memory released as soon as they are drawn,
      which foot asks for ("compositor is not releasing buffers
      immediately"). Waits on: Smithay, where it is to be done, not here. Smithay keeps a
      buffer until the next is attached, and has no way to let it go
      sooner; niri, on Smithay too, does the same. Sending the release
      from omorfos would release it twice, and is right only where the
      pixels were copied: the card's renderer copies them, but the
      software renderer of the tests reads them in place, and a second
      card copies them only when it draws, perhaps after the program has
      drawn into them again. What it costs is small: foot copies what
      changed from one buffer into the other, and since 1.25.0 off its
      main thread. foot 1.21.0 also says window icons are not offered,
      which they are: it looks for the wrong name, fixed in foot since.
- [x] The lock screen's buttons reached with Tab and Shift+Tab and
      pressed with Enter, the one the keyboard is on drawn
      `question-button:focus`, and Cancel the one it is on when asked
      whether to go ahead. Escape, unless it says no to that, shows only
      the time again, as being left alone does; either way the rest goes
      as it came, and turns back from where it is if woken meanwhile.
- [ ] What logind's inhibitors say shown whole on the lock screen, which
      ADR 53 weighs.
- [x] The administrator's prompt's buttons, the eye, Cancel and
      Authenticate, reached with Tab and Shift+Tab and pressed with Enter,
      as the lock screen's are.
- [x] The fields a secret is typed into, on the lock screen and in the
      administrator's prompt, behaving as other fields do: Backspace held
      down taking out one character after another, as keys repeat
      (`wl_keyboard.repeat_info`); Ctrl+A choosing all that is typed, to
      take it out or type over it at once, with Super+A as on a Mac,
      marked `question-input:active`; and a text cursor in the lock
      screen's field, where the prompt has one. Only what types and
      Backspace repeat, so that Escape or Enter held does one thing once.
- [x] Ctrl+A in a layout that is not Latin, as Greek or Russian, where
      the key types another letter: the fields take the Latin letter the
      key has in the first of the layouts where it has one, as programs
      do. With no Latin layout beside it there is none to take.
- [ ] `omorfos-lock` the default locker, once it has been used for a
      while; its own parts in the theme; a field that shows what it asks
      as PAM says it; the on-screen keyboard (stage 7) usable on it; and
      what is typed cleared from memory with `zeroize`, weighed as ADR 52
      says.
- [x] A dialog of one program belonging to a window of another
      (`xdg-foreign`), as a portal's file chooser does, which opens where
      that window is, over it if it is fullscreen.
- [x] Programs told when what they drew reached the screen
      (`presentation-time`), by the card's own clock and count of
      refreshes, for a video to keep time with its sound. A nested
      compositor's host says nothing of it, so there it is the time it is
      heard of.
- [ ] Smaller protocols that programs complain of lacking, each waiting
      on something different, gone through on 20 November 2026 against
      what the others offer ([the review](reviews/2026-11-20-the-protocols-programs-lack.md)),
      with an order: `xdg-dialog`, `xdg-system-bell` and
      `xdg-toplevel-tag` first, then `xwayland-keyboard-grab`, then
      `fifo` and `commit-timing` once a held commit can be let go, then
      `linux-drm-syncobj` and `tablet-v2`, which need the relay and real
      hardware. A pen gets nothing today, not even a pointer. `keyboard-shortcuts-inhibit` is offered, by
      ADR 78's rule. Content type, which Smithay has: it says what a window
      shows, for a screen to be driven to suit it or its refresh to
      follow a game's, and waits on omorfos doing one of those, rather
      than being offered to quiet a program's log. Tearing control waits
      on Smithay, which does not have it yet.
- [ ] A commit held until its buffer is drawn
      ([#327](https://github.com/omorfos/desktop/issues/327)), the held
      commit the line above waits for: a program drawing with the card
      commits a buffer whose implicit fence has not signalled, and omorfos
      draws with it at once, so one program slow on the card makes every
      screen miss frames, the pointer with them. Smithay 0.7 has
      `Dmabuf::generate_blocker`, added in a pre-commit hook, the surface's
      last state drawn until `blocker_cleared`; Vela, on wlroots, measured
      47 missed frames going to none. To settle first, for the
      maintainer: how it is tested under the coverage gate (a `udmabuf`
      with a fence a test advances, through
      `DMA_BUF_IOCTL_IMPORT_SYNC_FILE`, or decisions kept out of code that
      joins ADR 2's list); what a held commit does to frame callbacks,
      presentation feedback, a synchronised subsurface, a resize and a
      capture of the window; and that a fence that never signals leaves
      the last state shown and holds up nothing else.
- [x] What games and remote desktops need of the pointer: locked,
      confined, and moved without a position (`pointer-constraints`,
      `relative-pointer`), held only while the window has the keyboard
      (ADR 57).
- [x] Gestures on the touchpad: workspaces by a swipe of three fingers,
      and every other gesture the program's under the pointer
      (`pointer-gestures`).
- [x] The swipe following the fingers: the workspaces slide with them
      and settle over 320 ms once they lift, onto the next if they went
      past half way or were flicked, and back otherwise. Half way is of a
      fixed way of the fingers, not of the screen, which asked a long
      swipe and a fast one at once on a wide screen; either is now
      enough, but for a twitch.
- [x] The same slide when the keys go between workspaces: the one they
      bring in from the side it lies on, with the one they left beside it
      however far apart the two are, and a key pressed again taking them
      on from where they are. What slides in or off with its workspace
      does not fade.
- [x] The row of workspaces not going round: nothing before the first,
      and after the last only a new one, empty, made when the last has a
      window on it.
- [x] Two workspaces sliding side by side told apart: the wallpaper goes
      with them, drawn for each, where the windows of one ran on into the
      other's over a wallpaper that stayed still.
- [x] A workspace sliding kept to its own screen (seen by the maintainer
      on 22 November 2026): with a laptop's screen and another beside
      it, going to the next workspace or the one before showed the
      windows sliding in, or out, on the other screen too, as they
      crossed the edge between the two. Every screen draws from the one
      space all share, and a sliding workspace's windows are moved
      across in it. While its workspace slides, a frame now says the
      area of its own output (`Frame::within`), and a window is drawn
      on that output alone; one that is still is drawn wherever it
      reaches, as one across two screens is.
- [x] A window flashing on the screen beside, as three fingers carried
      a workspace the whole way across and lifted (seen by the
      maintainer on 23 November 2026, and found with a build that logged
      each frame): the slide then ends at once, its windows were taken
      for windows that had gone, and a copy of each fading where it was
      last drawn, a whole screen across, was drawn on the screen beside.
      A window that had slid wholly off its screen has slid away, and
      leaves no copy.
- [ ] Known gaps in a workspace sliding beside another screen, found
      with the fix and not looked at further: a window moved across into
      the screen beside is still there in the space, so a click on that
      screen while the slide lasts may reach it, and its program may be
      told it has entered that screen, at that screen's scale.
- [x] Nothing sliding with `appearance.reduce_motion`: the keys change
      the workspace at once, and three fingers carry nothing, changing it
      as they lift if they went far enough or fast enough (ADR 71).
- [ ] Four fingers as well as three, decided with ADR 101 on 24 November
      2026: three or four, as a Mac, with down for the program's
      windows, a pinch for every program and a spread for the desktop,
      and a page of settings that shows each gesture and changes it;
      built with the keys of stage 4.
      - [x] Four fingers swiped as three (#160).
      - [x] Four fingers spread carry every window of the workspace
            shown straight out from the middle of the screen, a sliver of
            each left at an edge, and pinched carry them back
            (`show_desktop`, #158), as do Escape, a sliver clicked, a
            window chosen or opening, and leaving the workspace, as it
            slides away; nothing of a workspace is drawn over the one
            sliding in beside it. The
            workspaces, the overview and the windows aside follow the
            fingers by one rule, `fingers.rs`.
      - [x] Down, with nothing open, the program in front's windows
            alone, and up closing them (`show_program_windows`).
      - [x] Four fingers pinched, with nothing set aside, the
            launcher's every program (#157), as they lift, far or fast
            enough by the rule of `fingers.rs`; nothing moves while they
            pinch. Spread while the launcher, or anything that demands
            the keyboard, is open, they close it, as a click beside it
            does, and set nothing aside, so that a gesture does one thing
            at a time.
      - [ ] The page of settings.
- [x] The session outliving the compositor (ADR 60), the holder first,
      `omorfos-hold`: a small program that binds the socket and starts
      the compositor with it, and again when it ends, with a new version
      installed meanwhile, or the old one it holds open when the new does
      not come up; a locked session coming back locked, the X display
      keeping its number, and what starts with the session started once
      a login; `omorfos` on the hardware becoming the holder when there
      is none above it; the holder's own new version taken up in its
      place, checked first; and an action asking the compositor to step
      down, for trying a build on real hardware without logging out.
      Programs close with the compositor, Qt 6's apart, until the relay
      (below), so nothing asks for a swap but the user, and ADR 59's
      word about the next login stands.
- [ ] Known gaps in the holder: on real hardware it has been tried by
      hand, started from a console and by a login screen, GDM, but
      the backend's part of it, taking the connection and becoming the
      holder, is run by no test; a compositor that hangs without ending is
      waited for for ever; and `restart_compositor` has neither a key
      nor an entry in a menu. The keyboard layout chosen by `next_layout`
      is now told to the next compositor, which types with it.
- [ ] The compositor ending when its virtual terminal is left: on real
      hardware, switched to another, it drew to screens it no longer held
      ("cannot draw on eDP-1 … Permission denied") and then ended as
      failed, saying nothing more, so the holder started it again; it is
      to wait until the terminal is shown again. The holder now says how
      a compositor that failed ended, the signal or the exit status, so
      the next time it happens the log says whether it crashed or gave up.
      On 11 November it outlived a switch to another terminal and back,
      saying only that it could not draw meanwhile.
- [x] Every protocol the compositor offers listed in code, each with how
      a program's state in it would be replayed, or that there is none,
      and a test that what is offered is the list; from then on a
      protocol is offered by being added to it with its note, for the
      relay to be built from.
- [x] Known gaps in the list of protocols: its notes were written before
      the relay, from what each protocol says, and are a first word that
      building the relay will correct; nothing reads the list yet but
      its tests. Done: the relay reads it, and building it corrected the
      notes protocol by protocol.
- [x] The relay, `omorfos-relay` (ADR 60), in the path (ADR 61, step 1):
      started and kept by the holder, handed the socket and joined to
      each compositor by a connection only the holder makes; reading
      every message both ways against the list of protocols, with a
      table of each program's objects, and dropping a program that
      breaks a bound; telling the compositor who each program is, which
      it takes in place of asking the socket; fuzzed by `cargo-fuzz` in
      a nightly CI job of its own. A restart still closes every window.
- [ ] Known gaps in the relay: it makes its list of what to wait on anew
      each turn, where epoll would keep one; and one that hangs without
      ending is not noticed. One that ends is: the compositor sees its
      connection to the relay close and steps down at once, and the holder
      starts a relay anew with the next.
- [x] Programs kept by the relay, the means (ADR 61, step 2a): a
      program's connection outliving the compositor; what it has made
      written down as it is made, and made again for the next compositor
      under the same numbers; what that one says sifted until it has
      caught up; the pointer and the keyboard leaving and entering again;
      the relay handed over when the holder takes up its own new version.
      For the protocols the tests' client speaks, and tested with two
      compositors one after the other.
- [x] Programs kept by the relay, `foot` (ADR 61, step 2b): what `foot`
      makes of the protocols the compositor offers made again, so that a
      terminal and what runs in it outlive a restart: decorations,
      viewports, single-pixel buffers, fractional scales, the shape of
      the pointer, screens' sizes (`zxdg_output_v1`), fields typed into,
      told what is typed by their own count of commits, and a surface's
      parts, stacked and committed as they were. What says how something
      is is not told again as it was. A program let go is named, with
      everything it held that cannot be made again.
- [x] Programs kept by the relay, GTK's and the browsers' (ADR 61, step
      3a): buffers on the graphics card made again from the descriptors
      held, touchpad gestures, idle inhibitors, window icons and exported
      windows; popups, tokens to hand focus on and word of a picture shown
      ended as the compositor goes, as it would have ended them, and the
      relay answering for each after; a gesture under way told it was
      cancelled.
- [x] Serials kept to their meaning through a change of compositor (ADR
      61, step 3b): the next compositor's told past every serial the
      program has, and taken back as they are asked with, one before's
      asked with as the next's that stands for it; the pointer and the
      keyboard, back where they were, not said to have left, but where a
      menu ends with the compositor; what the next first says of a window
      answered by the relay alone; a buffer the compositor held released
      as it goes, unless the next is shown it.
- [x] What was on the clipboard there again after a change of compositor
      (ADR 61, step 3b): the keeper kept as programs are, with its role,
      and not started again; its selection set again at once through
      `ext-data-control-v1`; what a program selected set again as it next
      has the keyboard, unless something else is selected by then.
- [x] A window back where and as it was after a change of compositor (ADR
      61, step 3c, the first part): each window's output, desktop, place,
      size and states, stacking and focus, and which desktop each output
      shows, which has the keyboard and where the pointer is, kept by the
      relay as the compositor tells it and handed back to the next; a
      window's icon given it again.
- [x] Tiles and tab groups as they were after a change of compositor
      (ADR 61, step 3c, the second part): a window that shared a frame
      joins it again among its tabs in their order, the one shown shown;
      one that shared a workspace has its part again, the workspace cut
      as it was and shown if it was.
- [x] Programs in a sandbox kept through a change of compositor (ADR
      61, step 3d, the first part): the socket a sandbox hands over is
      the relay's to listen on, and each program that connects there is
      kept as any other, and handed to each compositor as one inside a
      sandbox.
- [x] Layer surfaces made again after a change of compositor, and the
      programs the configuration starts with a role kept through it, so
      that a bar such as waybar stays (ADR 61, step 3d, the second part):
      each layer surface as it was, told its size again only where it
      changed; each such program handed to the relay with its roles,
      marked as the user's, so that none is taken for the keeper.
- [x] The components that come with omorfos kept through a change of
      compositor (ADR 61, step 3d, the third part): the panel, the
      wallpaper, the notifications and the portal kept as the keeper is,
      each known again by the next compositor by the process the desk
      record names, not started again, and watched over as if it had
      started it; each made to speak to the script socket again once the
      compositor is back, and the portal to ask again what it holds.
- [ ] Known gaps in keeping programs, after step 3d: a program holding a buffer
      on the graphics card the compositor made, by `create`, is let go, and
      so is one with a surface on a screen the next compositor does not
      have, where a layer surface on it would rather be closed, or one holding
      anything else no protocol above makes again; a handle exported before and passed on is the
      old compositor's to a program importing by it only after, and a window imported again
      belongs to no window for a moment first; what the next compositor
      says of a screen while the relay catches up is kept from the
      program even where it changed; what a program selected is selected
      again only once it next has the keyboard; a component kept from the
      compositor before that stops is taken to have failed, as how it
      ended cannot be known, and counted against how often it may; the
      prompt for a secret ends with the compositor, and is started again;
      the keeper is known by its role where the desk record names no
      parts, which is to go once no relay still holds one handed before
      they were named; the part of a window that did not come back, as one
      of a program written for X11, is left with nothing in it, and a
      workspace made for windows to share is shown only once the first
      of them is back; a field leaves and enters again; a part
      placed is taken to be stacked at once, where the compositor stacks
      it as its surface is next committed; touch is not made again, as
      the compositor offers none yet; a virtual keyboard's modifiers are
      not said again, as its keymap has to come first; a window in a list keeps the identifier the first
      compositor gave it, where one listing windows anew, and IPC, are given the next's; a window
      kept that the next compositor never lists leaves its handle open, and each window listed
      after it held back for a moment; what an input method was composing as the compositor
      goes is lost, as when the field loses the keyboard; pictures of a window stop as the
      compositor goes, as when the window closes, and a call sharing one stops sharing it, where
      pictures of a screen go on; a program a key starts with the role to lock that holds the
      lock is made again, but the next compositor, not knowing it for the locker, may start its
      own beside it, the second to lock being refused; if the compositor crashes, a Wayland
      program can still close when it next uses a connection to the old X server (#124),
      as [Firefox did when sharing again](reviews/2026-12-15-firefox-and-resizing.md#firefox-loses-x-when-it-shares-again).
      The check of real
      programs gives each the X server as `DISPLAY`, as in a session, and waits for each
      compositor's X server to be running
      ([#139](https://github.com/omorfos/desktop/issues/139), decided on 24 November 2026), and
      fails where a program is lost. On the machine for building, on 14 December 2026, Firefox
      ESR 153 opened no connection to it there, with `DISPLAY` set and without `GDK_BACKEND` and
      `MOZ_ENABLE_WAYLAND` alike, and was kept. On the laptop on 15 December, Firefox held
      two X connections after a share and none on a blank page. For the maintainer to choose, before
      #139 is closed: said decided on the issue on 5 December, with no name to it, the check
      fails until the X server is kept; the check of Firefox ESR is run only by the nightly
      stress run, with `OMORFOS_REAL=required` (each push runs `real::foot` and `real::a_gtk`
      alone), so where Firefox ESR connects in CI that is a red night each night until #124,
      each written into the open `flaky` issue or a new one, which was not weighed then; the
      other way is to assert the loss as it is, Firefox ESR closing and the others kept, and to
      turn it round with #124. Keeping the X server through a change of
      compositor is the first item under "Programs written for X11". A global the next compositor offers
      once the relay's registries are answered, while it makes the rest
      again, is not told to the program, and is taken for one of the
      compositor after's; and on real hardware only `foot`, ghostty and
      Firefox ESR have been seen kept.
- [x] The pointer held made again after a change of compositor (ADR 61,
      step 3e, the first part): each lock and confinement made again,
      one held let go of as the compositor goes and held again by the
      next, one held once only and held already over; and each relative
      pointer made again.
- [x] What tells a program the user is idle, and the keyboards programs
      type with, made again (3e, the second part): each notification of
      the user being away made again, one that had said so told the user
      is back as the compositor goes and away again once the next has
      counted its timeout; and each virtual keyboard made again with its
      keymap.
- [x] The list of windows made again (3e, the third part, first half):
      each window in a program's list (`ext-foreign-toplevel-list`)
      that is kept matched to the one the next compositor lists, by the
      window the compositor hands the relay each identifier is, and
      told only what changed of it; one not kept told it has closed.
- [x] A window imported made again (3e, the third part, second half,
      `xdg-foreign`): one imported by the handle of a window kept is
      imported again by the handle the next compositor shares it by,
      once the program sharing it is made again, with the window made to
      belong to it; one whose window was not kept told it is gone.
- [x] Input methods made again (3e, the fourth part), with their
      keyboard grab and popups, as fcitx5 and IBus make them: one typing
      in a field told it is not as the compositor goes, with a key held in
      its grab let go of, and typing in it again once the field is enabled
      again; what it commits counted as the next compositor counts; one
      told another is the input method not made again.
- [x] Capturing the screen made again (3e, the fifth part): each source
      of a screen, session and follower of the pointer made again, the
      follower told the pointer left as the compositor goes; a picture
      asked for told it failed, and one not yet asked for made again with
      its buffer; what a buffer has to be told again only if the next
      compositor says otherwise. What takes pictures of a window is told
      it stopped, as when the window closes. The portal asks again for a
      picture of the pointer that failed, which it did not, so that the
      pointer beside a screen shared stopped changing its look after the
      session was locked.
- [x] Pictures of a window made again after a change of compositor:
      the source, and what was made of it, held back as the compositor
      goes; once the next lists the window, the relay making, on the
      program's connection, a list of windows of its own while the program
      waits, finding the window by the identifier it is listed by, making
      the source of it, what was made of it and each picture asked for
      meanwhile, and letting the list go. Stopped where the window is not
      kept, its program goes or it closes; one hidden while it is awaited
      waits until it is shown again.
- [x] The lock made again (3e, the sixth part), with the holder's word
      on whether the session is locked: the locker kept by the relay as
      the components are, rather than one started anew, its lock and lock
      surfaces made again, and it not told again that the session is
      locked; the next compositor starts a locker only if none came back,
      or the one kept has not locked the session again within five
      seconds.
- [x] The compositor's own new version taken up at a quiet moment (ADR
      61, step 3f), as ADR 59 takes up the others', and its word about
      the next login said only where nothing keeps the programs: once the
      relay has handed over all it kept, with nothing fullscreen, nothing
      recording, playing or keeping the session awake, the sealed prompt
      and the launcher closed, and no input for five seconds; after an
      hour regardless (`update.wait`), the next compositor saying so; and
      never while a program written for X11 has a window, as it would
      close with its X server, which the user is told, nor while the
      screens are off, which the next would turn on.
- [ ] Known gaps in taking up the compositor's own new version: a program
      written for X11 with no window open, as one in the tray, still
      closes as it is taken up, until Smithay can take up a running X
      server (stage 8); so does any program the relay lets go (known gaps
      after step 3d), unasked. Tried on real hardware on 17 November
      2026: taken up ten seconds after it was installed. `wl_touch`
      is made again once the compositor offers touch.
- [ ] A new version of the compositor that waits said to, and what for:
      in `omorfosctl state` and in the report, that one is installed and
      not yet taken up, since when, and what holds it back, a window
      fullscreen, something recording or playing, the session kept awake,
      the launcher or the sealed prompt open, a program written for X11,
      the screens off, or input too lately. Nothing says so today, in the
      state or the log: on 17 November one installed fifty seconds into a
      login was not taken up in the eight minutes until the login ended,
      and why could not be found; installed again later, it was taken up
      ten seconds on.
- [x] The compositor's own new version checked before it is taken up:
      run, asked only for its version, and not taken up where it cannot be
      run or fails, which the user is told, rather than replaced by the
      version held as after a crash.
- [x] Sound playing holds the compositor's own new version back, as a
      film kept awake does, where the program playing asks for neither:
      the watcher of what records says what plays, from PipeWire, and it
      is on no mark.
- [x] A change of compositor unseen (ADR 62), the first step: nothing
      shown until what the relay kept is back, so that the wallpaper, the
      panel and the windows are in the first frame, rather than coming back
      one by one; the relay says `ready` once each program it kept has
      caught up, and a compositor not told within a second shows the
      session regardless.
- [x] A change of compositor unseen, the second step: the picture before
      kept on the screens through the change. The compositor stepping down
      to be started again hands the holder its card, open, and gives it up
      without letting go of what it drew, which would put the console back
      and take the picture off the screens; the holder hands the card to the
      next, which takes the screens as they are, each on what drives it
      already, sets a mode only where it is not the one a screen is in, and
      lets the card go once each shows what it draws. Tried on a laptop's
      own screen: no mode is set anew, but the console shows for about a
      fifth of a second, as logind, with no one in control of the session
      for that moment, puts the virtual terminal back into text (ADR 62).
      With a screen on a cable it is not so (below). Not yet tried with the
      holder taking up its own new version between the two compositors,
      which hands the card on as well.
- [x] A change of compositor unseen, the third step: the picture before,
      read from the card as each screen shows it, drawn over the session's
      first frames and faded out in a quarter of a second, once the
      session is shown. Tried on a laptop's own screen.
- [x] A change of compositor with a screen on a cable less than half
      as slow, found by hand on 17 November 2026 with one on HDMI beside
      a laptop's own: the session stood still for 2863 ms where it does
      for 811 ms without it. The next compositor asked every socket of
      the card anew what was in it, 1.2 s for the screen on HDMI and 0.8
      s for the empty socket beside it; no mode was set anew. Taking
      the screens as the one before left them, it now takes what the
      kernel last found, and asks only where the kernel does not know
      (ADR 62): the same change stands still for 1207 to 1272 ms. At
      login, and as a screen is plugged in or pulled out, it asks as it
      did, which is when the kernel says to.
- [ ] The same change, what is left: with the screen on HDMI the next
      compositor still takes 636 to 697 ms to come up, where it takes
      266 ms with the laptop's screen alone, and where those 400 ms go
      is not known. The backend is to say what it spent on each screen
      when it is slow to come up.
- [ ] The same change, what is not explained: the screen on the cable
      went black for about a second the first time, and in none of the
      five changes watched after, three with the sockets asked anew and
      two without; and a
      window of foot came back at another size, once. Asking a socket
      anew may make a screen flicker, the kernel says, so the first may
      be gone with it. Waits on: either happening again.
- [x] The session never out of anyone's control (ADR 63): `omorfos-hold`
      takes the seat once, through libseat, and keeps it while compositors
      come and go, opening the cards and input devices for each and closing
      them as it ends, keeping the first card open for its picture; the
      compositor takes its devices from the holder through Smithay's
      `Session` trait, and its own seat where the holder keeps none. With it
      the virtual terminal is not put back into text between two
      compositors. Tried on real hardware, logged in at the console.
- [x] The holder taking up its own new version only where it is another:
      installing always puts a new file in place of the old, and the holder,
      which lets the seat go to take up a new version, showed the console
      then, once each installation; it now takes up the file installed only
      where what is in it is not what it runs.
- [x] Blue and green, once the three steps are tried, decided against (ADR
      62, "Alternatives"): measured on real hardware, a change of
      compositor stands still for 600 to 850 ms, with the picture before on
      the screens and a fade after, which a compositor caught up beside the
      one going, the relay feeding both, would not be worth its cost to
      shorten. The holder's log says where the time goes, should it grow.
- [x] Changes of compositor tried with real programs, kept in the tree and
      run by hand (`real.rs`, `docs/TESTING.md`), where the probes so far
      were thrown away: foot, Firefox ESR, a GTK program and a Qt program in
      a Flatpak, through three changes one after another, each checked to
      be kept, running, and drawing again at a new size.
- [x] [Give foot options it accepts](reviews/2026-12-15-firefox-and-resizing.md#the-foot-check-passes-with-an-invalid-option)
      in the check of real programs. Have foot check the empty configuration first.
- [x] Start Firefox directly on Wayland under the relay. Keep the blank
      page check with `DISPLAY` set too. Beside it check a reply on the
      same X connection after asking for a restart and after an update
      has waited its hour (#139, #263).
- [ ] Once the X server is kept, ask for that reply through actual
      replacement too. Send Mozilla [both stacks](UPSTREAM.md#firefox-ends-sharing-the-screen-again-after-a-change-of-compositor).
- [x] Real programs in CI: foot and the GTK program on every push, from
      Ubuntu's archive, and Firefox ESR, from Mozilla's repository, and
      Telegram, from Flathub, with them every night.
- [x] The same for the components, which the compositor starts with their
      roles: the panel, the wallpaper, the notifier and the clipboard's
      keeper, kept as the same processes through each change, the panel
      hearing the next compositor over IPC (`docs/TESTING.md`, "Real
      programs").
- [x] A routine for real hardware in `docs/TESTING.md` ("A change of
      compositor on real hardware"): one screen, a window fullscreen on
      another workspace, two screens, one on a cable, another virtual
      terminal, locked, a video playing, a window of a program written for
      X11, and installing anew, with what is to be seen in each and what
      the log says.
- [x] Ghostty ended as the compositor changed, with thirteen windows
      open, on 23 November 2026: GTK before 4.24, told a second time what
      buffers of the graphics card it may make, lets go of what it should
      not, and ends (`docs/UPSTREAM.md`, under GTK). The next compositor
      tells each feedback a kept program asked for, made again, what the
      one before did. The relay now holds that back while it is as the
      program was told, comparing tables of formats by what they hold,
      and passes it on where it is not; a feedback that changed, as after
      the driver is updated, still reaches the program, and a GTK older
      than 4.24 may end on it.
- [ ] What is tried by hand, tried by an agent the user lets drive the
      desktop for a while (#412, ADR 141): the RemoteDesktop
      portal with libei, asked each time, held by the compositor. In
      steps, each a change of its own:
      - [ ] `reis` read first: what it buffers, whether what a program
            sends can make it panic, whether it can be held to a budget
            from outside, whether what it has read from the socket and
            not yet handed on can be asked about, so that a turn left
            with some asks for another, and whether its client end can
            be driven without blocking, as the integration tests need.
      - [ ] The keyboard and the pointer counted by who holds what: the
            physical devices' set apart from each grant's, a key passed
            on at the first press and the last release, a grant letting
            go only of its own, and a keyboard state of the physical
            keys alone to match `Super+Escape` against; in a small type
            tested alone.
      - [ ] The compositor's grants: `omorfos_grant_manager_v1`, for the
            portal backend alone, known again after a change of
            compositor by its name `portal` in the desk, with no falling
            back to roles; each grant an object
            with an `ended` event, which the relay lists among what ends
            with the compositor and sends itself, as for a menu, never
            asking the next compositor again; one grant at
            a time, made only while `portals.remote_desktop` is on and
            for no longer than its `minutes`; libei served on a socket
            made for each, within a budget; keys through the bindings,
            presses to what is under the pointer, the keyboard not moved
            while the user types, nothing of any kind to a private
            window, no change of virtual terminal, positions checked and
            held to the regions; what only the user's hands may answer
            known by whose connection a surface is on; `Super+Escape`
            matched first from the physical keys; a mark that says who
            and how long without the pointer, and stops the grant when
            the user presses it; ended by each
            condition ADR 141 lists, cancelled before what it held is let
            go; counted as use by updates and not as the user being
            there. Tested refused before it is given, and after each end,
            through a real client of libei.
      - [ ] The portal's RemoteDesktop, version 2: listed in
            `omorfos.portal` and `omorfos-portals.conf`; every interface
            but those open to all today (the settings, Inhibit, the
            screen saver, D-Bus's own), each tested from another caller,
            refused to any caller but `xdg-desktop-portal`; refused while
            off; the question, saying that a program in a sandbox is let
            out of it while the grant lasts, and naming a program outside
            a sandbox by its file, as it is, decided by `.flatpak-info`
            of the caller's process held by its descriptor (that the
            session's handle names the caller on the bus, and how
            `xdg-desktop-portal` decides, checked first); the grant
            asked for last, with
            an id of the backend's own; ScreenCast on the same session,
            in memory, with each stream's `mapping_id`; no clipboard; the
            older calls refused; every session with a grant closed as
            the compositor goes or the backend is replaced.
      - [ ] `omorfos-test`, a local MCP server over standard input and
            output with `screenshot`, `mouse` and `keyboard`, a client of
            the portal like any other, and how to register it with an
            agent, how to run it in a session of its own on the machine
            for building, and how to stop a run, in `docs/TESTING.md`.
      - [ ] The first thing it is for: from an agent, a `foot` window's
            top left corner dragged a fraction of a cell, pictures before
            and after with the coordinates measured, and the bottom right
            shown not to move (#373), a call that succeeds being no
            evidence by itself; shown with the real programs' tests and
            `crates/omorfos/tests/integration/{common,dragging,real}.rs`;
            coordinates checked against the pictures at more than one
            scale, the keyboard where it was meant to go, and nothing
            left held as the program goes. Then on real hardware, under
            load, with the task manager's menus and shortcuts, the stop
            and the ends; and with a profile of Firefox made for it, a
            window shared, the share stopped, the compositor started
            anew, and the window shared again, both previews looked at
            (#139, #263). Each trial recorded on #412 as passed or
            failed, with the build and what shows it; a pass in a
            session of its own does not clear a check on hardware. What
            only a person can do or judge stays under "To be tried by
            hand".
- [x] A screen shared for a session already closed: the portal backend's
      `Ended` withdrew what was being picked of that session, but not a
      question still up, so that the user's yes then shared a screen for
      a session nobody had (`xdg-desktop-portal-omorfos`, `heard`; found
      by the reliability review of ADR 141). The question now goes as the
      session ends, as one withdrawn does, and the call is refused
      (`sharing::a_session_closed_while_its_question_is_up_takes_it_down_and_shares_nothing`).

## 4. The look

Stage 2 says what it is to be; this builds it. The redrawn theme and
`appearance` come first, then the shadows, then glass, as more waits on
the first than on the last.

- [x] Shadows under windows, menus and panels (`box-shadow`), as
      pictures made on the CPU (ADR 33): each shadow made once, blurred,
      and cut into nine pieces, kept while it is in use; under windows,
      the compositor's menus and the components' panels, changing with a
      window's focus and fading with what goes.
- [x] The built-in theme's shadows, at the levels of `docs/DESIGN.md`
      ("Depth"), with the focused window's edge in `--border-strong` in
      place of the accent; the tests that take the space beside a window
      or a menu to be bare made to say what they mean: it is the
      background, or the background in a shadow.
- [x] Each notification a panel of its own, so that each casts a shadow
      round itself and comes and goes on its own, put in its place by
      the margins of its layer, all of them on the screen the first was
      put on; those showing make room for a new one only once it is
      drawn; the shadows of panels on one layer are drawn under all of
      them, so that one does not fall on the next; and the built-in
      theme gives `notification` the second level's.
- [x] A shadow under the questions `omorfos-ask` puts, as under a
      dialog: the prompt marks its box by the region it takes the pointer
      in, which moves with it as it shakes, and the compositor casts the
      `question` part's shadow round that, at the second level.
- [x] A shadow under what the portals ask, as under the prompt for a
      password: the box's panel is named after the `question` part, whose
      shadow it casts, and a question comes and goes at once, whatever
      the part's `transition`, so that it is not in the picture it leads
      to; the pictures a colour is picked from are named after no part.
- [x] Pictures of a window by itself in its frame, with the shadow it
      casts, as a program that draws its own titlebar has its own in its
      picture: shared and saved alike, as it would be shown wherever it
      is, the tab in front if it is behind another; one size whether it
      has focus or not; and the picker outlining the frame, and showing a
      covered window by itself as far beyond that as its picture reaches,
      which the socket for scripts says.
- [x] Shadows drawn in software whole to their ends: the software
      renderer stretches a piece of a shadow's picture with a bilinear
      filter and nothing beyond its edge, so a side of a shadow faded
      toward its corners, to about a third at the ends of the password
      prompt's sides. Each piece now carries a border copied from its
      edge, as GLES clamps to it; the fault in Smithay is in
      `docs/UPSTREAM.md`.
- [x] A shadow's picture made faster: it is made each time what casts
      it comes, in the frame it opens in, and its softening took nearly
      all of that, each pixel adding its taps one by one, down the
      columns across rows of memory. Each tap is now added to a whole run
      of pixels at a time, along rows, to the same sums in the same order,
      so the picture is the same to the bit: a menu's is made in 0.85ms
      at a scale of 1 where it took 9.2ms, and in 5ms at a scale of 2
      where it took 60ms, in an optimised build.
- [x] Shadows under the compositor's notice, tooltips and the palette of
      tiles, which are drawn by the compositor and are not a part's
      layer: the notice's fades with it, and the tooltip's falls under
      the mark it tells of, which nothing darkens.
- [x] A shadow under the switcher on Alt+Tab, at the second level with
      the launcher, which it floats over the windows as: cast round the
      whole of it, under the windows shown small in it as well as its
      own pixels, kept while it is not painted anew and gone with it.
- [x] Glass, drawn in software and tested (`backdrop-filter: blur()`):
      what is under each sheet, its blurred picture, when that is stale,
      and the software blur that is the shader's specification. The
      wallpaper is blurred once and used wherever nothing else is under
      the glass. The hardware backend draws solid until the next item.
      Under menus, the pictures of arrangements, the notice, the switcher
      and the components' panels; solid with
      `appearance.reduce_transparency`; how many blurs were made is kept,
      for the state published over IPC.
- [x] Known gaps in glass: a menu, the notice or a panel that has gone
      keeps its glass as it fades, told apart from one like it that has
      come since; the box that asks for a password is glass as the theme's
      `question` is, blurring the dim and the session under it, and the
      tooltip of the mark as `tooltip` is.
- [x] The blur shader, its check at startup, and the file left out of
      coverage, tried on real hardware: behind the bar, the dock, menus
      and notifications, for the compositor's parts and the components'.
- [ ] The theme's elements in a tree, as CSS names them (ADR 110,
      #183), before 0.1.0: every part an element at one path, `button`,
      `input` and the rest the same element wherever they are; types,
      classes, states on any element, `::backdrop`, `a b` and `a > b`,
      and CSS Nesting; matched once as the theme is loaded, a selector
      that reaches nothing an error; `color` and the font inherited;
      the built-in theme, the guide, the manual page and what is
      promised renamed at once.
      In three steps, the built-in theme the same, pixel for pixel,
      through them all (ADR 110, addendum):
      - [x] The syntax: the tree, selectors, nesting, specificity, the
            web's states, matched once as the theme is loaded, a
            selector that reaches nothing an error naming what is near,
            and every theme renamed (#192).
      - [x] States at any depth, as `window:focus-within titlebar
            controls button`, an element's looks capped at 4,096: every
            state of an element further out that what is in it is drawn
            in, but going and `::selection`, the cap held as the tree is
            built (ADR 110, addendum of 1 December, #301).
      - [x] `color` and the font inherited, `:root` an element above
            every surface, a `dialog` for each program that draws one,
            a notification's own `button`, and `::selection` an element
            of its own rather than a state of its field (ADR 110,
            addendum of 2 December, #305): the built-in theme says its
            colour and font once, on `:root`, and `dialog.question >
            input` is taken away.
- [ ] The key of Escape at the end of the launcher's field, `launcher >
      input > kbd`, left out by `display: none`, as a mode's key is, so
      that a theme can do without it; it is drawn whatever a theme says
      today, and the maintainer set aside leaving it out by default on
      2 December 2026 (#306).
- [ ] Known gaps in states further out, found in step 2 (#301): the
      launcher's modes are laid out as wide as each button and its key
      are in no state, so a theme that writes either wider while it is
      shown, pointed at or has the keyboard, as `button:checked > kbd`
      could before, has it run past the button's end.
- [ ] The launcher and the cards drawn anew, from the maintainer's
      mockups (ADR 123, #277), in steps that can each be seen:
      - [x] Rows, fields and buttons as tall as their text needs, and
            no less than the theme says, each in whichever state it is
            drawn in is largest: the launcher's, the welcome card's,
            "About"'s and the card of the keys'.
      - [x] One heading for a section: the launcher's, and "About"'s
            and the card of the keys' in a part of their own,
            `dialog.about > heading.section`.
      - [x] The lit row tinted and ringed, `--accent-tint` at 12%, and
            the key of Enter on what it takes, by its sign or by its
            name as `appearance.key_names` says.
      - [x] The line at the foot of the launcher, and a key in a
            sentence drawn as the setting says: in the launcher's line;
            the cards' line at their foot comes with their step.
      - [x] The modes on glass of their own over the launcher, and Up
            from the field.
      - [x] The cards: their heads centred, the button that closes,
            Copy on its heading, their foot, the welcome card's steps,
            and Tab.
      - [x] The addendum, from the steps as built: lists set apart and
            shaded at an edge with more, a thin bar while scrolled or
            pointed at; "About" with This computer still, a row for each
            kind, and its credits in a box that scrolls, the version in
            a pill; the keys card's keys at the right; the welcome
            card's dots in its body and its foot as the others'; every
            foot at the left under a hairline; one look for a key; the
            launcher's top hit larger, its foot's dots and count, and
            Esc pressable at the field's end.
      - [x] The modes as buttons of their own coming out of the
            launcher (#302): each a button of glass of its own in place
            of the bar, coming out one by one in reading order, 70 ms
            apart and the last by 170 ms, rising 8 as they fade in, and
            folding back the last out first, 40 ms apart; all at once, in
            place, with `reduce_motion` (ADR 123, the addenda on them).
      - [ ] The modes sinking 8 as they fold back, as the maintainer
            asked (ADR 123, the addendum of 2 December): needs the
            compositor to move a part in its `:state(closing)`, as it
            grows and fades one now, which the theme cannot say yet.
      - [x] The welcome card a card of the compositor's again, drawn and
            driven as "About" and the card of the keys are, what the three
            draw alike drawn once; and what the review of it found
            ([review of 1 December](reviews/2026-12-01-the-welcome-card.md)):
            - [x] Medium: hovering lights only Back ([finding
                  1](reviews/2026-12-01-the-welcome-card.md#1-hovering-lights-only-back)).
            - [x] Medium: a button stays lit after the pointer leaves the card
                  ([finding
                  2](reviews/2026-12-01-the-welcome-card.md#2-a-button-stays-lit-after-the-pointer-leaves-the-card)).
            - [x] Medium: the card has the launcher's corners, not a card's
                  ([finding
                  3](reviews/2026-12-01-the-welcome-card.md#3-the-card-has-the-launchers-corners-not-a-cards)).
            - [x] Medium: a picture's square corners cover its round ring ([finding
                  4](reviews/2026-12-01-the-welcome-card.md#4-a-pictures-square-corners-cover-its-round-ring)).
            - [x] Medium: at twice the size, the note under the applications and why
                  a choice was refused are cut ([finding
                  5](reviews/2026-12-01-the-welcome-card.md#5-at-twice-the-size-the-note-under-the-applications-and-why-a-choice-was-refused-are-cut)).
            - [x] Low: Tab reaches the bead last, and Up and Down do not go between
                  rows of wallpapers ([finding
                  6](reviews/2026-12-01-the-welcome-card.md#6-tab-reaches-the-bead-last-and-up-and-down-do-not-go-between-rows-of-wallpapers)).
            - [x] Low: the ring follows the pointer ([finding
                  7](reviews/2026-12-01-the-welcome-card.md#7-the-ring-follows-the-pointer)).
            - [x] Low: the pointer never becomes a hand over its buttons ([finding
                  8](reviews/2026-12-01-the-welcome-card.md#8-the-pointer-never-becomes-a-hand-over-its-buttons)).
            - [x] Low: the same keys are said otherwise than on the card of the
                  keys, and nothing says which key shows them all ([finding
                  9](reviews/2026-12-01-the-welcome-card.md#9-the-same-keys-are-said-otherwise-than-on-the-card-of-the-keys-and-nothing-says-which-key-shows-them-all)).
            - [x] Low: the wallpapers have no names ([finding
                  10](reviews/2026-12-01-the-welcome-card.md#10-the-wallpapers-have-no-names)).
- [x] What the [review of the three cards](reviews/2026-12-01-the-three-cards.md)
      found, once the welcome card is the compositor's:
      - [x] Medium: a row cut short on the card of the keys or the welcome card cannot be read whole ([finding
            1](reviews/2026-12-01-the-three-cards.md#1-a-row-cut-short-on-the-card-of-the-keys-or-the-welcome-card-cannot-be-read-whole-as-on-about-it-can)).
      - [x] Medium: at twice the size the line that says how a card is put away is cut, and Polish "Pomiń" too ([finding
            2](reviews/2026-12-01-the-three-cards.md#2-at-twice-the-size-the-line-that-says-how-a-card-is-put-away-is-cut-and-polish-pomiń-too)).
      - [x] Medium: at twice the size the welcome card's rows of applications are shorter than their text ([finding
            3](reviews/2026-12-01-the-three-cards.md#3-at-twice-the-size-the-welcome-cards-rows-of-applications-are-shorter-than-their-text)).
      - [x] Medium: the welcome card keeps the keyboard while the keys it teaches open what is to be typed into ([finding
            4](reviews/2026-12-01-the-three-cards.md#4-the-welcome-card-keeps-the-keyboard-while-the-keys-it-teaches-open-what-is-to-be-typed-into)).
      - [x] Low: with the card of the keys over the welcome card, the welcome card under it still answers ([finding
            5](reviews/2026-12-01-the-three-cards.md#5-with-the-card-of-the-keys-over-the-welcome-card-the-welcome-card-under-it-still-answers)).
      - [x] Low: on the pictures, the one in use and the one the keyboard is on look nearly alike ([finding
            6](reviews/2026-12-01-the-three-cards.md#6-on-the-pictures-the-one-in-use-and-the-one-the-keyboard-is-on-look-nearly-alike)).
      - [x] Low: Shift and Tab, as a step opens, goes to Back, not to the last stop as on "About" ([finding
            7](reviews/2026-12-01-the-three-cards.md#7-shift-and-tab-as-a-step-opens-goes-to-back-not-to-the-last-stop-as-on-about)).
      - [x] Low: why a choice was refused is said in English in a Polish sentence, and the mark is always dark ([finding
            8](reviews/2026-12-01-the-three-cards.md#8-why-a-choice-was-refused-is-said-in-english-in-a-polish-sentence-and-the-mark-is-always-dark)).
      - [x] Low: on a screen narrower or shorter than the welcome card, part of it is off the screen ([finding
            9](reviews/2026-12-01-the-three-cards.md#9-on-a-screen-narrower-or-shorter-than-the-welcome-card-part-of-it-is-off-the-screen)).
- [ ] What the [review of the mocks and the COMPONENTS.md proposal](reviews/2026-12-01-the-mocks-and-the-components-proposal.md)
      found, each to be answered where its stage, or the document, is
      taken up (#297):
      - [ ] High, stage 7: the apps put their own search and controls in the titlebar, which the frame does not allow ([finding
            1](reviews/2026-12-01-the-mocks-and-the-components-proposal.md#1-the-apps-put-their-own-search-and-controls-in-the-titlebar-which-the-frame-does-not-allow)).
      - [ ] High, stage 7: "End task" is armed for 4 seconds, and a double click ends the task ([finding
            2](reviews/2026-12-01-the-mocks-and-the-components-proposal.md#2-end-task-is-armed-for-4-seconds-and-a-double-click-ends-the-task)).
      - [ ] High, stage 7: in Files and Tasks nothing can be chosen from the keyboard, and the view menu does not take it ([finding
            3](reviews/2026-12-01-the-mocks-and-the-components-proposal.md#3-in-files-and-tasks-nothing-can-be-chosen-from-the-keyboard-and-the-view-menu-does-not-take-it)).
      - [ ] Low, stage 7: the greeter's on-screen keyboard cannot type most passwords ([finding
            4](reviews/2026-12-01-the-mocks-and-the-components-proposal.md#4-the-greeters-on-screen-keyboard-cannot-type-most-passwords)).
      - [ ] Medium, the proposal: the proposal names a setting and three colours that do not exist, and reverses a default ([finding
            5](reviews/2026-12-01-the-mocks-and-the-components-proposal.md#5-the-proposal-names-a-setting-and-three-colours-that-do-not-exist-and-reverses-a-default)).
      - [ ] Medium, the proposal: the proposal draws what is read, and what says a state, in colours too faint for it ([finding
            6](reviews/2026-12-01-the-mocks-and-the-components-proposal.md#6-the-proposal-draws-what-is-read-and-what-says-a-state-in-colours-too-faint-for-it)).
      - [ ] Medium, the proposal: the proposal's icons and motion are the mocks', not the design's ([finding
            7](reviews/2026-12-01-the-mocks-and-the-components-proposal.md#7-the-proposals-icons-and-motion-are-the-mocks-not-the-designs)).
      - [ ] Medium, the proposal: the proposal's cards and lists are those ADR 123 decided against ([finding
            8](reviews/2026-12-01-the-mocks-and-the-components-proposal.md#8-the-proposals-cards-and-lists-are-those-adr-123-decided-against)).
      - [ ] Low, the proposal: the proposal's two amendments of the accent and of ACCESSIBILITY.md misread what is there ([finding
            9](reviews/2026-12-01-the-mocks-and-the-components-proposal.md#9-the-proposals-two-amendments-of-the-accent-and-of-accessibilitymd-misread-what-is-there)).
      - [ ] Medium, the lock screen: the lock screen mock shows what a locked screen must not, and moves by itself ([finding
            10](reviews/2026-12-01-the-mocks-and-the-components-proposal.md#10-the-lock-screen-mock-shows-what-a-locked-screen-must-not-and-moves-by-itself)).
      - [ ] Medium, stage 7: the mocks teach keys the desktop does not bind ([finding
            11](reviews/2026-12-01-the-mocks-and-the-components-proposal.md#11-the-mocks-teach-keys-the-desktop-does-not-bind)).
      - [ ] Medium, stage 7: errors, live lists and folded sidebars in the mocks hide things from the keyboard and the screen reader ([finding
            12](reviews/2026-12-01-the-mocks-and-the-components-proposal.md#12-errors-live-lists-and-folded-sidebars-in-the-mocks-hide-things-from-the-keyboard-and-the-screen-reader)).
      - [ ] Medium, stage 7: the ghost search is hard to find at rest, and cut at twice the size ([finding
            13](reviews/2026-12-01-the-mocks-and-the-components-proposal.md#13-the-ghost-search-is-hard-to-find-at-rest-and-cut-at-twice-the-size)).
      - [ ] Low, stage 8: the greeter promises what it cannot do, and shows who uses the machine ([finding
            14](reviews/2026-12-01-the-mocks-and-the-components-proposal.md#14-the-greeter-promises-what-it-cannot-do-and-shows-who-uses-the-machine)).
      - [ ] Medium, stage 5: the dock names its programs by a letter, says their state to no one, bounces, and spends the accent on what is hidden ([finding
            15](reviews/2026-12-01-the-mocks-and-the-components-proposal.md#15-the-dock-names-its-programs-by-a-letter-says-their-state-to-no-one-bounces-and-spends-the-accent-on-what-is-hidden)).
      - [ ] Medium, stage 7: the on-screen keyboard is drawn as a window that takes the focus ([finding
            16](reviews/2026-12-01-the-mocks-and-the-components-proposal.md#16-the-on-screen-keyboard-is-drawn-as-a-window-that-takes-the-focus)).
      - [ ] Medium, before stages 5 and 7: what the dock and the apps need is built twice, or held where they cannot reach it ([finding
            17](reviews/2026-12-01-the-mocks-and-the-components-proposal.md#17-what-the-dock-and-the-apps-need-is-built-twice-or-held-where-they-cannot-reach-it)).
      - [ ] Low, the mocks: in the apps' light scheme, red stays the dark scheme's ([finding
            18](reviews/2026-12-01-the-mocks-and-the-components-proposal.md#18-in-the-apps-light-scheme-red-stays-the-dark-schemes)).
      - [x] Low, DESIGN.md: DESIGN.md still says a chosen row is the accent ([finding
            19](reviews/2026-12-01-the-mocks-and-the-components-proposal.md#19-designmd-still-says-a-chosen-row-is-the-accent)).
- [ ] Themes that carry their schemes, and Slate among them
      ([ADR 132](adr/0132-a-theme-carries-its-schemes.md), from the
      [review of two more schemes](reviews/2026-12-04-two-more-schemes.md)),
      in this order:
      - [ ] `@media` for `prefers-color-scheme`, `prefers-reduced-motion`,
            `prefers-reduced-transparency` and `prefers-contrast`, any other
            feature refused with its line and column; `light.css` made part
            of `default.css`, nothing a user sees changing; and
            `appearance.theme`, `omorfos` alone at first. With it, the
            built-in themes as one list, the tests of contrast run over
            every scheme of each ([finding
            7](reviews/2026-12-04-two-more-schemes.md#7-a-third-scheme-is-held-to-the-contrast-rules-only-if-fourteen-lists-remember-it)),
            and what programs are told read from a part of a window, not
            the menu ([finding
            1](reviews/2026-12-04-two-more-schemes.md#1-in-dusk-dark-or-light-is-asked-once-and-answered-twice)).
      - [ ] The accents the theme's: `--accent-<name>` and
            `--on-accent-<name>` for each of the six, in each scheme, and a
            colour of one's own checked against the grounds of the theme in
            use, worked out from it rather than written in the code.
      - [ ] Slate, in both schemes: its glass at 91% in the dark ([finding
            4](reviews/2026-12-04-two-more-schemes.md#4-slates-glass-at-86-is-under-the-floor-it-is-to-be-91)),
            a red that is read on its sealed glass ([finding
            5](reviews/2026-12-04-two-more-schemes.md#5-slates-red-cannot-be-read-as-the-notices-heading)),
            offered as a look and not for seeing ([finding
            10](reviews/2026-12-04-two-more-schemes.md#10-neither-scheme-is-high-contrast-and-dusk-keeps-the-glare-where-most-of-the-screen-is)),
            named with a line under it ([finding
            11](reviews/2026-12-04-two-more-schemes.md#11-picking-among-five-the-names-say-nothing-without-the-picture-and-the-welcome-card-is-made-for-three));
            and its light a cool neutral grey, with its values as ADR 132
            gives them, approved by the maintainer from the mock of 4
            December.
      - [ ] Themes installed by others, as files, and chosen by
            `appearance.theme` beside those that come with omorfos, which
            ADR 132 leaves out
            ([#186](https://github.com/omorfos/desktop/issues/186)). An ADR
            first, settling what the issue asks: what a theme is (a sheet
            alone, or a directory with a name, an author and a licence as
            fields, perhaps a wallpaper or icons, and a preview drawn by
            omorfos's own tests, not its author); whether it may take
            another theme as its base, and if so how deep, with no cycles;
            where it is found (the user's XDG data directory before the
            system's, by name); what a theme made for another version of the
            format, or naming an element this version's tree lacks (an error
            by ADR 110), is told; and that a theme is untrusted input: its
            size checked before it is read, read with `theme.css`'s parser
            and limits, nothing outside its own directory, nothing from the
            network, and the built-in theme with a notice when it cannot be
            read. With it, whether what accessibility asks (reduced
            transparency and motion, the accent's contrast) is laid last,
            over `theme.css`, or checked after the cascade; a setting the
            chosen theme decides (an accent it does not vary) said where it
            is set, with the reason, the problems list doing so until there
            are settings; choosing from `config.yaml` alone at first or from
            the settings too; and any way of packaging themes already agreed
            elsewhere, before one of our own (ADR 99).
      - [x] Gone with Dusk, which the maintainer dropped on 4 December: a
            second accent for its navy ([finding
            2](reviews/2026-12-04-two-more-schemes.md#2-in-dusk-no-one-accent-red-amber-or-green-reads-on-both-the-navy-and-the-cream)),
            each part over its own worst ground in the tests ([finding
            6](reviews/2026-12-04-two-more-schemes.md#6-the-contrast-tests-hold-one-worst-ground-for-a-theme-and-would-check-half-of-dusk)),
            and which parts are navy ([finding
            8](reviews/2026-12-04-two-more-schemes.md#8-which-parts-of-dusk-are-chrome-is-not-said-a-programs-own-titlebar-is-cream-and-a-titlebar-without-focus-is-not-told-apart)).
      - [x] Answered by ADR 132, the schemes staying two: the chrome's
            colours ([finding
            3](reviews/2026-12-04-two-more-schemes.md#3-the-theme-cannot-give-the-chrome-other-colours-than-a-windows)),
            `auto` ([finding
            9](reviews/2026-12-04-two-more-schemes.md#9-scheme-auto-has-no-room-for-four-schemes)),
            and the brand's pictures ([finding
            12](reviews/2026-12-04-two-more-schemes.md#12-the-brands-pictures-are-made-named-and-promised-in-twos));
            and left with the mocks, which the design will move under
            before the release ([finding
            13](reviews/2026-12-04-two-more-schemes.md#13-the-mock-has-values-the-design-language-does-not-and-its-light-is-not-lightcss)).
      - [x] Low, DESIGN.md: dim text's contrast as it was in October ([finding
            14](reviews/2026-12-04-two-more-schemes.md#14-designmd-gave-dim-texts-contrast-as-it-was-in-october)).
- [ ] A question's button as tall as its words everywhere, as the
      welcome card's is (ADR 123): the boxes that ask, the lock screen
      and the notifications each size theirs from the theme's `height`
      alone, so that text too large for it is cut; and each in every
      state it is drawn in, as the launcher's modes are.
- [ ] The looks of the built-in theme unified, once ADR 110's three
      steps are in: `button` one look wherever a button is, and the
      record of every look the steps kept the same let go.
- [ ] The tree of the theme's elements printed, each with its states,
      as a browser's inspector shows a page's (`omorfosctl theme tree`),
      for whoever writes a theme.
- [ ] The check's allowance, 4 in 255, measured on cards other than
      Intel's, where the shader is within 2: AMD's and NVIDIA's.
- [x] Glass at the edges of the screen: beyond them is what is inside,
      mirrored, as CSS has it, and no glass is blurred less than 16 px,
      so that a bright line along the bottom of a wallpaper is a glow
      under the bar, not a line.
- [x] How long a frame took to draw, and how many blurs it made, over
      IPC: not in the state, which would then be sent to every subscriber
      with every frame, but as a request of its own, `"frames"`, as
      `"placed"` is, and `omorfosctl frames`. The time is the compositor's
      own, until the frame is handed to the graphics card.
- [x] Blur behind titlebars, where the theme makes `titlebar` glass:
      under each, rounded above as its window is and square below, kept
      as the window rolls up into it and as it fades out. The built-in
      theme does not, so it costs nothing until a theme asks for it.
- [x] What glass behind titlebars costs, measured with `omorfosctl
      frames` on a modest laptop with a dozen windows, one dragged over
      the others, and written into ADR 33. It cost a frame, 17 in 447 on
      a UHD 620 at 3840 by 2160, until what is behind glass was blurred
      from a picture half as large and a sheet left alone while nothing
      under it changes; then none in about 1600, the slowest 14 ms, and
      glass stays. The built-in theme's titlebar
      is glass since ADR 97, ahead of that, as the maintainer asked, and
      is made solid again if it costs a frame. Everything that floats
      and the bar followed it the same day, as asked, so what is to be
      measured is a desktop of glass: the bar, which is always there,
      first. What the review of 19 November 2026 found glass doing more
      than once (findings 6, 7 and 13, in stage 8) is taken as these
      numbers say.
- [x] What a glass titlebar allocates where nothing changes, brought
      down from 7 times a turn to 1 (#319): the screen goes by its name's
      key, not a copy of its name; the strips a sheet is cut into, the
      list of the scene's sheets and each window's glass are kept or put
      in place rather than made anew. Counted by the tests of a quiet
      session, beside the 13 of a window in a solid frame.
- [ ] The last allocation of a glass titlebar where nothing changes: the
      frosting makes what is behind it, blurred, into an element anew each
      turn, which keeping from turn to turn would mean keeping a
      renderer's element between frames. And the 13 of a window in a
      solid frame. Both are to come down to nothing.
- [x] One hairline and one blur for every surface (ADR 97): `--edge`
      round a window and everything that floats, a hairline seen
      through by default, light in the dark scheme and navy in the
      light, and `--blur` wherever there is glass, each changed in one
      place and by a part's own rule for that part alone.
- [x] Glass by default on what else floats, in `--glass-thick` and
      `--blur` as titlebars have it (ADR 97): menus, tooltips, the
      notice, notifications, the launcher and the welcome card drawn as
      it is, the switcher, the bar and its popovers; asked for by the
      maintainer on 18 November 2026. Each held to 4.5 to 1 over an
      ordinary ground and 3 to 1 over the worst that can be behind it,
      the dark scheme's glass at 80 in a hundred and the light's at 85,
      thinner than the 90 and 94 a stricter rule first made them; the
      notice's is 95. The bar's glass keeps within
      the room its theme gives it. The tests' screen blurs only where a
      test asks.
- [x] Glass behind pop-ups (#119): the bar's popovers were drawn see
      through with nothing blurred behind them, as were the menus of
      programs that asked for blur. A pop-up of a component's panel is
      the `popover` part, with its glass, its shadow and its coming and
      going; any program's pop-up has what it asks for through
      `ext-background-effect` or KDE's protocol, cut to the pop-up
      proper. What is behind a pop-up is all that is under it, the window
      or panel it hangs from among it.
- [ ] Known gaps in a frame whose theme takes its edge away: the
      window's bottom corners are cut to the curve with nothing drawn
      along it, so they are not smoothed; and a frame at the edge of
      the screen cannot be held by that side to resize it, the room to
      hold it by being outside it.
- [x] A portal that starts says every setting, once, to the programs
      already running: one started again with other settings than the
      one before it had, as after an upgrade that changes the built-in
      theme, left them with what they had read, the side of a titlebar's
      buttons among it, until they were started again.
- [x] Blur for other programs that ask (`ext-background-effect`), under
      windows and panels, as far as `window`'s `backdrop-filter` says, cut
      to the surface, a window's to the window proper and not the shadow
      it draws round itself, and to the frame's rounded corners, one blur
      for all of a region; kept through a change of compositor by the
      relay.
- [x] The same through KDE's protocol (`org_kde_kwin_blur`), which
      Ghostty, KDE's programs and fcitx5 ask through rather than the
      standard (ADR 64).
- [ ] Take KDE's blur protocol out once Ghostty, KWindowSystem and fcitx5
      ask through `ext-background-effect`: ADR 64 says how to tell and
      what goes.
- [ ] Known gaps in blur for other programs: a pop-up's, or a part of a
      window drawn on a surface of its own, is not blurred behind; a
      window's goes as soon as it closes, rather than fading with it; and
      every program is blurred by as much, which a rule cannot change; a
      window that draws its own frame with rounded corners, as GTK's do,
      and asks for all of it, as Ghostty does, is blurred into the
      corners, as the compositor knows not how round they are.
- [x] A transition's delay, in `transition` and `transition-delay`, and
      `cubic-bezier()`: a part waits as long as its theme says before its
      colours change, and fades as it comes and goes after the same wait.
- [x] Gradients as a background, `linear-gradient()`, over the part's
      colour, wherever a part is a box, its titlebar among them; glass
      under one that can be seen through.
- A picture as a background (`url()`) is set aside, to be built only
  once a design needs one. It would be the first time a theme had omorfos
  read a file the theme names, and every process that draws parts would
  decode it: a JPEG decoder in the compositor, the panel, the
  notifications, the launcher and the prompts, where only the wallpaper
  and the lock screen have one now, and a table of pictures for each
  theme carried to every place a part is drawn, as a part's style, copied
  freely, cannot hold one. Were it built: only from the configuration's
  directory, covering its part, decoded by what the wallpaper decodes
  with and with its limits.
- [ ] Known gaps in gradients: `radial-gradient()`; a gradient on the
      desktop and the dims, which take its colour halfway; and a gradient
      that changes with the part's state, which changes at once rather
      than over its `transition`.
- [x] The built-in theme redrawn in the design language, in its dark
      scheme: its colours, the corners of each part, rows and fields as it
      has them, padding on its grid, a row under the pointer raised and
      one chosen in the accent, and its contrast tested; solid, until
      glass has been measured. Every window's edge is a hairline, with
      focus or without, as programs that draw their own have it; and the
      edge of a frame follows its top corners round, as it did its bottom
      ones.
- [x] The light scheme, and the accent a setting: `appearance.scheme`
      and `appearance.accent`, laid over the built-in theme as a few
      variables, under the user's own theme; each accent that comes with
      omorfos held to the contrast in both schemes, and programs told
      the scheme and the accent through the settings portal.
- [x] A theme that is wrong keeps the scheme and the accent it was last
      built with until it is mended, as the whole of it is kept: a new
      scheme in `config.yaml` meanwhile waits for it. Where nothing of the
      user's was kept, as at startup, it is the built-in theme in the
      scheme chosen.
- [x] The ring round what the keyboard is on, two pixels of the accent
      two pixels out from it (`outline`, `outline-offset`), on the
      prompts' buttons; close round the eye in the password field, which
      has no room round it.
- [x] The session blurred as well as dimmed under the prompt that asks
      for a password (`sealed`'s `backdrop-filter`), by default; the dim
      alone where blur cannot be drawn.
- [x] What arrives taking longer than what leaves: a part comes over
      its own `transition` and goes over the one it has `:closing`; the
      built-in theme brings windows, menus, the notice, tooltips, the
      components' panels and the lock screen's question in over 180 ms
      and takes them out over 120 ms, as DESIGN.md's "Movement" has it.
- [x] What arrives grown from 96% of its size and leaves shrunk to 98%,
      as DESIGN.md's "Movement" has it: `@starting-style` and `scale`,
      as CSS has them, and how see-through and how large a part is while
      it is `:closing`, drawn as a picture made larger or smaller, its
      shadow and glass with it (ADR 25).
- [ ] Known gaps in coming and going: a part's colours stay as they are
      while it is `:closing`; `scale` only as a part comes and goes, not
      at rest; the tooltip appears and goes at once, and the switcher
      goes at once; and
      the corners of a part's glass are as round at every size.
- [x] The inner hairline of light along the top of glass: a sharp
      `inset` shadow in `box-shadow`, beside the one cast, and
      `--glass-rim` for it in the built-in theme, white at 6% in the dark
      scheme and none in the light; on nothing until glass is.
- [x] `appearance.scheme: auto`: light from sunrise to sunset, worked
      out from a latitude and longitude the user gives, or fixed hours
      without one (ADR 65). Each program works it out, and wakes to load
      the configuration again when it may change.
- [x] `scheme: auto` where the user is without being told: a location
      may be a time zone by name, or `system`, the place of its principal
      city, and is the system's unless a location or hours are given.
- [ ] Known gaps in `scheme: auto`: the lock screen, the box that asks for
      a password and the launcher keep the scheme they were opened in; a
      change of time zone is only seen at the next midnight or the next
      change; the built-in table of time zones is tzdata 2026f's, to be
      brought up to date with tzdata; and the system's time zone as where
      the user is, and 07:00 to 19:00 where it has no place, are defaults
      to review.
- [x] Day turning to night as a transition: at sunrise and sunset the
      colours of what the compositor, the panel and the notifications draw
      change over a minute, a step a quarter of a second, rather than at
      once; programs that follow the desktop, through the portal, are told
      as it begins (ADR 65). A scheme changed by hand changes at once.
- [ ] Known gaps in day turning to night: what goes by the scheme rather
      than by a colour changes as it begins, the pointer and the mark in
      "About" among them; and a program that draws itself, as GTK's do,
      changes at once, as it is told.
- [x] A pointer that is the same size everywhere, including over
      programs written for X11: its theme and size in the X server's
      resources as well as in the settings toolkits follow, told again
      when the cursor changes and not only the scale; and through the
      settings portal's `org.gnome.desktop.interface`, for GTK in a
      sandbox. A cursor theme is a directory's name.
- [x] The default font: Inter in the built-in theme where it is
      installed, `font-family` taking a list of families as CSS does;
      told to programs in the settings toolkits follow under X11 and
      through the settings portal; and recommended by the packages, with
      JetBrains Mono.
- [x] The icon theme: `icons.theme`, Adwaita unless another is named,
      used for the icons omorfos looks up, then the themes it inherits
      from, then `hicolor`, as the icon theme specification has it; and
      told to programs as the font is.
- [x] Programs told the monospaced font, JetBrains Mono: the built-in
      theme's `--font-monospace`, told through the settings portal's
      `monospace-font-name`, which libadwaita and the editors and
      terminals built on it read. Programs written for X11 are not told,
      as no setting of theirs says it.
- [x] A pointer of our own, built in as shapes so that it is sharp at any
      size and there when no cursor theme is installed: `cursor.theme:
      omorfos`, the default, navy or cream as the scheme is, and
      installed as the cursor themes `omorfos-dark` and `omorfos-light`
      for programs that draw their own (ADR 66), which are told in
      `XCURSOR_PATH` where to find them.
- [ ] Known gaps in the pointer: the ring of waiting does not turn,
      neither drawn by the compositor nor in the themes on disk, which
      hold one picture of each shape; a program that read
      `XCURSOR_THEME` or `Xcursor.theme` as it started keeps the scheme
      it started in.
- [x] Packages carry the licence texts `CREDITS.md` names, Space
      Grotesk's OFL among them, and those of the crates omorfos is built
      from, gathered by cargo-about as it is packaged (ADR 67).
- [x] "About" shows `CREDITS.md`: `about`, in the root menu, shows a
      panel in the middle of the screen with the mark, the version and
      the licence, and each thing of someone else's with its licence and
      whose it is, as `CREDITS.md` was when omorfos was built; glass, and
      put away by Escape, a click beside it, or `about` again. It had a
      window's close button too, taken out on 19 November 2026 as the
      welcome card's was: neither is a window.
- [x] "About" on a screen too short for it: no taller than the screen
      within its margins, what it lists scrolled by the wheel, the
      touchpad, the arrows, the keys of a page, space, Home and End,
      without being painted again. It has the keyboard while it is
      shown: no window sees a key, a binding still works; and it is put
      away when the session is locked.
- [x] A card of the keys that matter (#147, ADR 120): `show_keys`, in the
      root menu as "Keyboard shortcuts" until 30 November 2026, when it
      was taken out as not needed there for now, and with no key of its own,
      shows "About"'s card with the keys of the guide's first page in four
      groups, as they are bound, painted again as they change while it is
      up; "About" and it take each other's place. It is drawn with
      "About"'s parts until it has its own (#180, finding 22). Given
      `Super+?` (`Super+Shift+slash`) in the Mac's way on 30 November
      2026; the ordinary way has no key for it.
- [ ] A chord bound by the character it types with its modifiers held,
      as `Super+?`, pressed wherever the layout puts `?`
      ([#274](https://github.com/omorfos/desktop/issues/274)), asked by the
      maintainer on 30 November 2026. A binding names a key by what it
      types without Shift in the first Latin layout
      (`raw_latin_sym_or_raw_current_sym`, `input.rs`), so
      `Super+Shift+slash` cannot be pressed on a German, French, Spanish
      or Nordic keyboard, where no key types `/` alone. To settle first:
      how `keys.yaml` tells a character from a keysym's name; whether Shift
      is then part of the chord or implied by the character; what the
      menus and the card of the keys show for it; and whether the built-in
      `Super+Shift+slash` becomes `Super+?`. Until then such a keyboard
      binds its own chord, as `Super+Shift+ssharp` on a German one.
- [x] What says the keys follows them while it is shown (#148): a menu
      open as `keys.yaml` changes shows the keys at its rows' ends as they
      are bound now, and the welcome card its step of the keys. A step of
      the keys the card had none for, nothing being bound as it opened,
      is not added while it is up.
- [x] Keys shown as signs or as words (#272): `appearance.key_names`,
      `signs` by default, Super, Ctrl, Alt, Shift, the arrows, Enter,
      Tab, Backspace and the space bar drawn as signs in the menus and
      the card of the keys; `words` names every key, a menu writing a
      chord as "Super+Shift+Enter", the space bar and the arrows in the
      user's language. The welcome card still writes its keys as
      `keys.yaml` does, until #249 is done.
- [x] Titlebar buttons at the right, close outermost, as most desktops
      have them; and programs that draw their own titlebars told the
      same: GNOME's `button-layout` through the settings portal, which
      GTK, libadwaita and Qt's Adwaita titlebars read, in Flatpak too,
      and `Gtk/DecorationLayout` in the settings programs written for
      X11 follow. A button the theme leaves out is left out of both
      (ADR 68).
- [ ] Known gaps in where titlebar buttons stand: programs that draw a
      titlebar of their own making, as Electron's do, are not told; nor,
      it is thought, GTK 3 under Wayland outside a sandbox, which reads
      GNOME's settings itself. freedesktop's own setting for it, a draft
      in xdg-desktop-portal (pull request 1821), is to be served too
      once it is agreed.
- [x] Icons in menus: a sign from Lucide before each entry of the
      titlebar's menu and of the root menu, a program's own icon before
      one that starts it, or one `menu.yaml` names; and the sign of what
      is on in the accent, on a faint square of it, in place of wording
      that changes; and a submenu lying a little over its menu (ADR 70).
- [x] The root menu's Terminal row as its others (#120): `open:
      terminal`, the first terminal an `xdg-terminals.list` names, as
      `xdg-terminal-exec` reads it, and `foot` where none is, with
      Lucide's `terminal` sign, where it showed foot's own icon in full
      colour beside the signs of the rows round it; and `Super+Return`
      with it, which the row shows again. A row of `menu.yaml` that
      starts a program keeps that program's icon.
- [ ] Known gaps in icons in menus: a program started from the menu is
      found by its file's name, not by the desktop entry whose `Exec`
      starts it, so that `flatpak run` and Ghostty need an `icon`; a
      change of icon theme is seen in an open menu only once it is drawn
      again. The root menu stays the user's to arrange in `menu.yaml`,
      `icon` with it, once the bar has a menu of its own, which is the
      system's, fixed (ADR 108, stage 5).
- Movement. Windows that open and close with a slight change of size as
  well as of opacity, and workspaces that slide, were there already
  (above, and in stage 3). The rest, in this order:
  - [x] All of it off with one setting: `appearance.reduce_motion`, a
        theme still whatever it says, nothing sliding or shaking, and
        programs told, through the settings portal and to those written
        for X11 (ADR 71).
  - [x] A notification that comes in and goes beside others that stay,
        and those below sliding up into the room one leaves, where they
        jumped: each glides to its new place over 240 ms, as DESIGN.md
        has something moving to where it was sent, unless the theme has
        notifications change at once or motion is to be reduced.
  - [x] The panels and the titlebar sliding in from the edge they are
        brought back at on a fullscreen workspace, and out again: as one,
        over the theme's `panel` transitions in and out, 180 ms and 120 ms
        in the built-in theme, and at once with motion reduced (ADR 36).
  - [ ] Known gaps in what slides in at an edge: with a screen above
        another, what slides in from the top of the lower one is seen for
        a moment at the bottom of the upper; and the titlebar on its way
        out can still be clicked, where the panels on theirs cannot.
  - A window that changes size, by its edge, by the line between
    parts, by being tiled, maximized or given the room of one that
    closed, changing it smoothly, in this order (ADR 72):
    - [x] A program told nothing new about its window until it has drawn
          what it was told last, and then the latest, so that a slow one
          is not asked every size an edge is dragged through.
    - [x] The window's last picture stretched to its frame until its
          program has drawn the new size, then faded into it over
          `window`'s transition, where windows change over a time.
    - [ ] Known gaps in a stretched picture: the pointer is in the window
          where it would be unstretched; a program written for X11 is not
          stretched, nor told in a way that is answered; and a window's
          pop-ups are stretched with it where its frame is square and not
          where its corners are round.
    - [x] A window resized by hand not stretched or squashed while its
          program catches up
          ([#373](https://github.com/omorfos/desktop/issues/373)), found
          on the laptop under load on 8 December 2026: its last picture
          drawn as it was, kept to the corner opposite the edge held, cut
          to the window in its frame and with `window`'s `background`
          round it where the frame is larger, while its edge is held and
          after, until its program has drawn; the stretch and the fade
          kept for what the compositor eases, for the line between
          windows and for a window that draws its own shadow. Decided in
          ADR 72 on 14 December 2026.
    - [x] After a drag, the opposite edges stay still when a terminal
          draws a size of its own. Until it does, the pointer follows
          the picture where it is drawn and cut (#373).
    - [ ] Decide how far a program replying with a much larger size
          than asked may take its titlebar off the screen after a top
          or left drag. It can still be moved with the keyboard.
    - [ ] What is left of #373: a window that draws its own shadow, as
          most GTK programs do, is still stretched while resized by hand,
          as cutting it to the window would lose the shadow.
    - [x] Timed on the laptop under load at scale two on 15 December:
          the task manager painted a frame in a median 29.84 ms at
          900 by 650, 52.51 ms at full screen (1920 by 1080 units).
    - [x] Tiling, maximizing and filling the room of a window that closed
          easing the frame there over 240 ms, its program told only where
          it goes, and what is dragged following the hand at once.
    - [ ] Known gaps in a frame easing: going fullscreen and back is not
          eased, nor is a window sent to another screen; a program that
          draws on the way is shown at once, not faded into; and a line
          is taken hold of where it is going, not where it is drawn.
    - [x] The line between parts easing when it moves by itself: put back
          in the middle, with the windows either side of it, or cutting
          more of the screen once a part has closed.
    - [ ] A program written for X11 told at once still: it could be asked
          to say when it has drawn (`_NET_WM_SYNC_REQUEST`) once Smithay's
          window manager offers it.
  - [ ] A window that goes to the dock when minimized, once there is a
        dock (stage 5).
- [ ] To be tried once there are effects: on a shared workspace, the
      windows without focus drawn a little fainter or blurred, so that
      the one with focus stands out. It has to be weighed against the
      design language, which keeps a window's content from being glass
      because it is there to be read.
- [x] The switcher as a queue on a diagonal (wish 5), unless
      `switcher.style: flat` (ADR 75): the one picked in front, its title
      under it, those after it smaller, fainter, up and to the right, and
      the queue turned over 240 ms as the next comes forward.
- [x] The switcher's screen dimmed and blurred behind it
      (`switcher-backdrop`), and on a diagonal each window's border round
      its picture rather than a box behind it (`switcher-window`).
- [x] The switcher shown only once Alt has been held 200 ms after Tab, so
      that a quick `Alt+Tab` goes back to the window before without it,
      and fading in over 120 ms, with its dim and blur.
- [x] A private window in the switcher as its rule has it in pictures:
      blurred with `private: blur`, and blank otherwise, in the `capture`
      part's colour.
- [x] A private window whole in the switcher and the overview on the
      screen, and in pictures of the screen blank or blurred without its
      title (ADR 84).
- [ ] A private window offered in a part of a workspace with nothing in
      it shown whole on the screen too, and without its title in a
      picture, as in the switcher (ADR 84): it is blank on the screen
      still, and its title is in pictures of the screen, which it should
      not be.
- [ ] Known gaps in the switcher on a diagonal: the borders further back
      are thinner, being drawn smaller; a theme's `box-shadow` on
      `switcher-window` is not drawn; the pictures are not rounded at the
      corners; and it goes at once, with the dim and blur behind it,
      rather than fading out as it fades in.
- [x] An overview of every window on a workspace, and of the workspaces
      (ADR 76): an `overview` action, the windows of the workspace laid
      out small, gliding there from where they are, the one picked by the
      pointer or the arrows, and a strip of the screen's desktops as live
      miniatures to go to, with a plus after them that makes another; and
      three fingers swiped up the touchpad carrying it open, down closed.
- [x] Dragging a window in the overview onto a workspace in its strip, to
      move it there; and onto the plus after the strip, to make a new
      workspace and move it there in one, the plus staying, the new
      workspace not being empty (asked for by the maintainer on 26
      November 2026; #212). Carried once it has gone the distance a press
      goes before it is a drag, as a menu's, it goes with the pointer
      over the others, its close button away, shrinking about the
      pointer to 80% of a workspace in the strip and seen at 70%; let
      go anywhere else it glides back where it was.
- [x] Workspaces put in another order by dragging one along the strip,
      and by `move_workspace` (asked for by the maintainer on 29 November
      2026; #242), as ADR 121 decides: a drag begun on a workspace in the
      strip, `Super+Ctrl+Shift+Left` and `Right`, numbers as places, and
      the order the session's, kept through a restart. A name is with its
      workspace, not its place, as `config.yaml` is read again and as a
      screen is unplugged and comes back; a window kept through a restart
      says its desktop's name as well as its number (`v3`), and the
      session the order of each screen's desktops (`d3`). The panel and
      `omorfosctl state` follow the order, as they list the workspaces as
      the desktop does.
- [ ] Known gaps in putting workspaces in order: a name added makes a
      workspace at the end even beside one made, and a name taken away and
      put back does not find its old workspace again, as ADR 121 has it; a
      name that is a number but not its own, as `["2"]`, can be called the
      same as one made called by its place; a screen unplugged comes back
      with its workspaces in the configuration's order, its windows going
      back to them by name; where the session is is kept by the relay in
      one record, which it drops without a word past 1024 bytes, as it
      always has, and the order makes it longer; a bar other than
      omorfos's own learns of the order only once `ext-workspace` is
      spoken (below); and the strip cannot be gone along by keys.
- [x] Every workspace in the overview's strip (#271, ADR 76, addendum of
      1 December 2026): those made for a window in full screen or for
      windows side by side, after the desktop each came from, gone to by
      a click, carried with that desktop and not alone, and taking a
      window let go on them where there is room, as the titlebar's "Send
      to workspace" does; no button closes one.
- [ ] Workspaces made for windows numbered (#300), as the maintainer
      asked on 1 December 2026: a key's number counting them, kept for the
      session and not written into the configuration, as the order is.
      It changes what `number` says over the IPC socket, which is 0 for
      them, and what a rule's and `move_to_workspace`'s number reach, so
      an ADR first, for the maintainer to accept.
- [ ] Known gaps in the overview: the windows of a workspace left in it
      go at once rather than glide out; which window is over which on a
      workspace not shown is the order they were made in; a window's
      titlebar is back only once it has glided home; the miniatures show
      windows without their frames; `Super+Right` while it is open goes
      along the row of the screen the pointer is on, not the overview's;
      three fingers
      swiped across do nothing while it is open; and a screenshot taken
      while it is open is of the window with focus, not of the overview,
      as the maintainer found on 15 November 2026.
- [x] Night light: the screens warmer after dark (ADR 74), by the day
      and night `scheme: auto` goes by, turning over twenty minutes either
      side, through each screen's gamma table; `night_light` in
      `config.yaml`, off unless set, and an action to switch it until it
      next turns.
- [ ] Known gaps in night light: it is set in the hardware backend,
      which no test runs, and tried by hand on a laptop's own screen; programs
      that set a screen's gamma themselves, through
      `wlr-gamma-control`, as `gammastep` and `wlsunset` do, are not
      offered it; nothing on the panel says it is on; and on an HDR
      screen (stage 8) it is to warm the picture as it is composed
      instead.
- [x] Windows redesigned (ADR 97): omorfos's own frame, on the windows
      that ask for one, at home beside what programs draw for
      themselves, which are told what every desktop tells them and
      neither themed nor framed by force. The titlebar 48 tall and thick
      glass; the buttons 16 across at the left, close, minimize,
      maximize, red, amber and green in both schemes, all three showing
      their signs while the pointer is on any; a title alone in the
      middle; a fainter hairline round the window. A program that says
      it draws its own titlebar is left to, and GTK 3 is told to read
      the portal. Settled by the maintainer in a mock and on real
      hardware, on 18 November 2026.
- [x] What is left of the redesign of windows, decided on 24 November
      2026; Google Chrome puts its buttons where it is told, as tried on
      18 November 2026:
      - [x] "About" says how it is put away, in a faint line of help at
            its foot, translated, as the screenshot picker's is: Escape
            or a click outside. The welcome card, which has Skip and
            Finish, stays as it is (#137). The line is in the middle, in
            `about-detail`, and stays where it is while what is listed
            above it scrolls. With it, once tried, the overview's button
            that closes, on the card's top left corner while the pointer
            is on the card, which no other card had when this was decided
            (ADR 69). It, and the overview's, fade in and out as a menu
            does, by `Motion::fade`.
      - [x] The switcher's pictures show a window in its frame, as it
            will be when chosen, every program alike; as a window alone
            is drawn for pictures of it. In rows and in the queue, the
            frame omorfos draws, titlebar, buttons and title, is made as
            small as the picture with the window, its glass with it; a
            program that draws its own frame is pictured as it draws
            itself. A private window in a picture of the screen keeps no
            frame, as its titlebar would say what it is (#140).
      - [x] The side of a titlebar's buttons a setting,
            `appearance.buttons`, `left` or `right` (ADR 107, #135): at
            the right, minimize, maximize, close, as Windows has them;
            programs told through the portal and X11's settings; the
            close buttons of the overview and "About" on that top corner.
- [x] A theme able to style the button under the pointer apart from the
      other two (ADR 105): the three are in `windowcontrols`, `:hover`
      while the pointer is on any of them, and each is `:hover` only
      under it; a rule names the controls before a button, as CSS writes a
      part within another, `windowcontrols:hover button-close`, and the
      built-in theme does, so that it looks as it did.
- [ ] Titlebars with controls in them, for omorfos's own programs (stage
      7), as GNOME Files and the Finder have: back and forward, a field to
      search in, a menu, and what is being looked at, where a plain window
      has its title ([ADR 128](adr/0128-a-programs-controls-stand-in-the-titlebar-the-compositor-draws.md)). Before Settings, in this order:
      - [ ] The row under the titlebar, in the toolkit, which a program
            stands its controls in when there is no strip: tabbed, at full
            screen, shaded, and under KDE or sway.
      - [ ] `omorfos-titlebar-v1` and the compositor's side of it: the
            strip told and drawn under, the buttons over, a press beside
            the controls the titlebar's, 48 of it always free, the frame
            waiting for the program's acknowledgement.
      - [ ] The strip in the toolkit, and what does not fit at twice the
            text gone into the row under.
      - [ ] A titlebar of its own, where no one draws one, as under GNOME,
            with the titlebar's buttons drawn by `omorfos-ui`.
      - [ ] The protocol given up for what wayland-protocols agrees, as
            soon as anything is (STANDARDS.md, "Controls in a titlebar").
- [ ] The window's menu where a program that draws its own titlebar asks
      for it (`show_window_menu`), which the compositor answers nothing
      to today.
- [x] The defaults reviewed together, keys and settings, rather than one
      at a time as each feature came. What has gathered for it: `Super+l`
      to lock; a key for the overview; `Super+c`, `x`, `v` and `z` to copy, cut, paste and undo,
      and with `Shift` too, which needs an action that gives the program
      with focus its own keys for them; keys to tile; whether
      `Shift+Print` keeps its picture as a file rather than on the
      clipboard; the star key (`XF86Favorites`); a key for
      `next_layout`; the keys for the volume, the brightness and what is
      playing; `XF86Display` for `next_screens`; one of `Ctrl+A` and
      `Super+A` to choose all that is typed in a field for a secret, not
      both, with the keys to copy and paste; whether `clipboard.forget`
      forgets by default, and after how long; the launcher's icons and
      descriptions, shown by default since 15 November 2026, as asked; and
      the theme's parts made along the way. Reviewed on 20 November 2026,
      against GNOME, KDE, macOS and Windows
      ([the review](reviews/2026-11-20-the-defaults.md)), with a proposal,
      the Mac's keys first with Super for Command, for what it went
      through in [ADR 101](adr/0101-super-drives-the-desktop-and-the-ordinary-way-is-a-setting.md),
      for the maintainer to decide; the theme's parts are left to the
      design review. Decided on 24 November 2026: ADR 101 accepted, but
      for the next layout and the root menu having no key by default, and
      reloading the configuration none; `Super+F1` beside the Display key
      for the screens; the question's minute and the tooltip's half
      second fixed, as they are; `Super+Return` and `Super+Ctrl+N` as
      they are. To build, as ADR 101's "As accepted" says, in the next
      item.
- [x] Super as the key omorfos is driven by, everywhere, and a way back to
      Ctrl and Alt as Windows, GNOME and KDE have them (asked on
      15 November 2026). ADR 78 gave Super to the desktop, and hands a
      chord with Super that nothing binds to the program as Ctrl, so that
      `Super+C` copies as Cmd+C does on macOS; but what the other desktops
      put on Ctrl and Alt is still there beside it. `Ctrl+C`, `Ctrl+V`
      and the rest reach programs as they are typed, and do in the shell's
      own fields too (the launcher's, the boxes that ask for a password);
      `Alt+Tab` switches windows as `Super+Tab` does; `Alt+Print` takes a
      picture of a window where `Print` takes one of the screen. To do:
      - every common chord gone through and found on Super, the built-in
        bindings and the shell's fields alike: switching windows, closing
        and quitting (`Super+Q` closes the window today), pictures of the
        screen and of a window, the launcher, locking, the overview,
        copying, cutting, pasting, undoing, choosing all, finding;
      - decided, for each, whether Ctrl or Alt keeps doing what it did as
        well, or is left to programs alone, which takes `Alt+Tab` from
        the desktop and gives the shell's fields `Ctrl+C` no more;
      - a setting between the two ways, omorfos's with Super and the
        ordinary one with Ctrl and Alt (`Alt+Tab`, `Alt+F4`, `Ctrl+C` as
        typed everywhere, Super left to the launcher and the overview),
        its name and place in `config.yaml` to be decided, taking effect
        at once, and perhaps asked on the welcome card;
      - decided with the review of the defaults above, as an ADR that
        takes up ADR 78, and tested chord by chord in both ways.

      Decided on 24 November 2026, in ADR 101 as accepted: the Mac's
      keys, Super for Command, and `defaults: ordinary` in `keys.yaml`
      for the other way. To build, each tested chord by chord in both
      ways:
      - [x] the seven new actions, `switch_programs`,
            `switch_programs_back`, `next_window`, `previous_window`,
            `close_program`, `hide_program` and `hide_others`, the
            switcher showing programs (#130, #131): a program is its
            windows that share an application's name, and one with none
            a program of its own; not bound yet;
      - [x] the built-in bindings moved as ADR 101 has them, and as it
            was accepted: no key for the next layout but `XF86Keyboard`,
            none for the root menu, none for reloading, `Super+F1` for
            the screens (#132); pictures of the screen as a Mac's,
            `Super+Shift+3` and `4` kept, and with Ctrl on the clipboard,
            `Super+Shift+5` the picker; Alt+Tab left for the ordinary way.
            the program's windows on `Super+Ctrl+Down` (#141);
      - [x] Super with the arrows for text, as a Mac's Cmd, handed to
            programs as Home, End, Ctrl+Home and Ctrl+End and read so by
            the shell's fields, Super+Backspace there taking out to the
            start; the desktop's arrows on Super+Ctrl, the overview on Up,
            the workspaces on Left and Right, between tiles on
            Super+Ctrl+Alt (#155). An arrow with a modifier held is a
            binding's while the overview is open, so Super+Ctrl+Up closes
            it. Super+Ctrl+Down shows the program's windows (#141);
      - [x] the overview with one program's windows alone, as App Exposé
            shows them: `show_program_windows`, on Super+Ctrl+Down in
            the Mac's way and on no key in the ordinary way, closing the
            overview while it is open whichever windows it shows (#141).
            The four-finger swipe down opens it too (#138);
      - [x] the shell's fields reading Super as Command, Ctrl left for
            the line (#133): the launcher, the boxes that ask and the lock
            screen copy, cut, paste, choose all and undo with Super, or
            with Ctrl in the ordinary way; the compositor hands them Super
            as it is, as it does no other program. What a Mac's fields do
            with Ctrl, as Ctrl+A to the start of the line, is to come;
      - [x] the touchpad's three or four fingers, a pinch for every
            program and a spread for the desktop (#138); the page of
            settings for the gestures waits for stage 7;
      - [x] `defaults: ordinary`, and the release that moves the keys
            saying which (#133): those ADR 101 names, and with Alt and
            Ctrl GNOME's where it names none, `Alt+F10` maximizing and
            `Ctrl+Alt+Delete` logging out; Super holding only what ADR
            101 names (#153), every other chord with it reaching the
            program as it is.
- [x] Super the desktop's alone and Ctrl the programs' (ADR 125, #291),
      in place of ADRs 78 and 101 as built above: a chord with Super no
      longer handed to a program as Ctrl, one way rather than two
      (`defaults: ordinary`, `keyboard.super_as_ctrl` and
      `keyboard.terminals` gone, a breaking change), `Super+L` locking
      with `omorfos-lock`, and the shell's fields reading Ctrl; Alt+Tab
      switching programs and Alt+\` a program's windows, as the
      maintainer settled on 2 December 2026.

The review of 26 November 2026, of the design, the brand and the shell
for accessibility, is written up in
[reviews/2026-11-26-accessibility-design-wcag.md](reviews/2026-11-26-accessibility-design-wcag.md),
and [#180](https://github.com/omorfos/desktop/issues/180) keeps its
findings as a list to tick. Those that are of the look are here, in the
order to take them, before the bar and the dock wear it; the decision
on assistive technology is at the head of stage 5, and the rest are in
stage 8, under "Accessibility":

- [x] Medium: the contrast test a list kept by hand, and DESIGN.md's questions
      of a new part not asking
      ([finding 15](reviews/2026-11-26-accessibility-design-wcag.md#15-the-contrast-test-is-a-list-kept-by-hand-and-the-checklist-does-not-ask)): each part saying what it is written on, the
      test walking `Part::ALL`, and six more questions (#214). It walks
      every combination of states, but `:closing`, in every scheme and
      accent; a sign is held to 3 to 1 as a mark, text to 4.5. Besides
      findings 16 and 17 it found a launcher mode's key, in its chip, at
      4.45 to 1, now in the text's colour, and a menu's sign that is on
      at 2.92 over glass at its worst in the light scheme, now with no
      square behind it.
- [x] Medium: dim text on glass under 4.5 to 1 at its worst
      ([finding 1](reviews/2026-11-26-accessibility-design-wcag.md#1-dim-text-on-glass-is-under-45-to-1-at-its-worst)): 3.6 to 1 over a
      white window in the dark scheme, 3.8 over a black one in the light
      (#226): now 4.5, the thick glass 84% and 89% where it was 80% and
      85%, and dim text a tenth and a sixteenth of the way towards the
      text, each a step; the contrast test holds text to 4.5 at worst.
- [x] Medium: an accent of one's own taking away the focus ring and every
      lit row
      ([finding 2](reviews/2026-11-26-accessibility-design-wcag.md#2-an-accent-of-ones-own-can-take-away-the-focus-ring-and-every-lit-row)):
      one under 3 to 1 against the scheme's background, surface or thick
      glass at its worst is used as asked, and a notice says how far short
      it is; what is written on one is black or white where neither of the
      scheme's two reads at 4.5 (ADR 32). A ring of two lines, which would
      keep the ring seen under any accent, is weighed there and left.
- [ ] Medium: states said by marks under 3 to 1, and a window that wants
      attention not marked at all
      ([finding 11](reviews/2026-11-26-accessibility-design-wcag.md#11-states-said-by-marks-under-3-to-1-and-one-not-said-at-all)).
      Done on 29 November 2026: the tab shown in a window without focus
      is underlined in dim text's colour, and the launcher's top hit
      outlined in the accent, where each was 1.0 to 1.5; and the theme's
      test holds those, and a notification's edges for the keyboard and
      for what is critical, to 3 to 1 on glass at its worst, each as it
      is seen, a tint laid over what is behind it; and the wash where a
      dragged window would land has a line round it in the colour of a
      focused window's border. Done on 2 December 2026: the track of a
      notification's level has an edge in dim text's colour, 3 to 1 on
      the glass at its worst where its faint ground was 1.1 to 1.6, and
      the theme's test holds every bar's edge and fill to 3 to 1 through
      `Part::ALL`. Done on 11 December 2026, as the maintainer chose that
      day: a row of a menu that is on has a tick at its end, in its
      label's colour (#395, ADR 70); and a window that wants attention,
      refused the keyboard or urgent by X11's hints, has a bell before
      its title on its tab until it has focus, and on its button in the
      panel, and on its workspace's there while any window on it wants
      attention (#396, ADR 37); and the bar of how loud or how bright
      says the number after it, as `40%`, in the body's font and the
      title's colour, as the maintainer chose that day, the bar as
      long at any level, and alone where a theme leaves no room for the
      number (#398).
- [ ] Low: the number after a level's bar is written `40%` in every
      language, as the notifications are not yet translated (ADR 79);
      some write `40 %` or `%40` (#398).
- [ ] Low: a window of a program written for Wayland that asks to be
      activated before it is first shown, without the right to move
      focus, opens as one nobody asked for, waiting unseen if a
      workspace made for windows is shown, without a bell; a program
      written for X11 that says it is urgent before its window is
      shown has one (#396). The refusal would be kept with the surface
      until the window is shown.
- [ ] Low: the first window of a process omorfos started is taken as
      asked for however late it opens (ADR 36), so a program started by
      a key or at login that opens its first window an hour on, as a
      chat client on a message, still takes the screen and the keyboard,
      once. Its ticket is good for a minute (#397); the process is not.
      To hold it to the same minute is a change to ADR 36's fallback for
      programs slow to start, for the maintainer.
- [ ] Low: a window activated before it opens is kept, with its token,
      until it is shown or its surface goes, not as its role goes: a
      program can activate a window, take its role away and keep the
      surface, and so keep one for each such surface it holds, each with
      a good token it had to have the user's press for (#397). Forgetting
      those as their window goes, or no longer good, would end it.
- [ ] Low: a token used before the turn it was made in ends, as one a
      program is started with over IPC and activates its window with
      before it opens, is never stamped by the compositor's clock, so
      only the real clock holds it to its minute; a test moving the
      compositor's clock would not see it kept past it (#397). Stamping
      those kept for windows not yet shown too, and stamping as the turn
      ends, after IPC and what is started again, would close it.
- [ ] Low: the real clock a token's minute is read by stops while the
      machine sleeps, so a token made just before keeps the rest of its
      minute on waking (#397).
- [ ] Low: the signs drawn are kept, each for its size and colour, and
      never forgotten: a tab with a bell, changing state over a
      transition, adds one for each colour it passes through, a few
      hundred at most for a theme (#396), as a menu's signs already do;
      the panel's bell too, drawn again on each step of such a
      transition, in a theme whose panel text changes colour with state.
      A bound, or forgetting those not drawn for a while, would end it.
- [ ] Low: a state too large for one message leaves windows out (ADR
      135), a window that wants attention as soon as any, and its
      workspace's bell with it: a flood of windows could hide one that
      wants attention. Leaving those out last would keep it (#396).
- [ ] Low: in the panel, a workspace made for windows that is shown has
      the windows of every such workspace of its screen listed beside
      it, and a click on any of their buttons asks for workspace 0, as
      they are told apart by number; their bells are told apart by each
      window's `workspace_id` (#396), which the list and the clicks could
      go by too.
- [ ] Low: a state too large for one message leaves out first the
      windows not on a workspace shown, and a dialog over the windows a
      shown workspace was made for is counted as not on it, as only
      those it was made for are; it can be kept while that workspace is
      left out, and its bell goes with it. Its `workspace_id` would tell
      (#396).
- [ ] Low: `_NET_WM_STATE_DEMANDS_ATTENTION`, which some programs
      written for X11 set instead of the urgency hint, is not read, as
      Smithay does not pass it on (#396): a change to go upstream, or
      the property read by omorfos's own X11 connection.
- [ ] Low: a submenu with room on neither side of its menu is moved onto
      the screen over it, and covers the row it opens from. Menus made
      264 wide for the tick (#395) bring that about on any screen under
      about 784 across, where it was 716: on one 640 across, up to 144
      of a window's menu is covered. Opened over the menu, a submenu
      could be put below the row it opens from instead, or the menu
      moved left to make room beside it.
- [x] Low: the faint colour used for the days of other months
      ([finding 16](reviews/2026-11-26-accessibility-design-wcag.md#16-the-faint-colour-is-used-for-text)).
- [x] Low: an offered window's title written straight onto the wallpaper
      ([finding 17](reviews/2026-11-26-accessibility-design-wcag.md#17-an-offered-windows-title-is-written-straight-onto-the-wallpaper)).
- [ ] Low: no look for disabled, pressed, chosen as against where the
      keyboard is, more below, or a chain of keys waiting
      ([finding 22](reviews/2026-11-26-accessibility-design-wcag.md#22-states-the-design-language-has-no-look-for)).
      Pressed has one since ADR 113. Disabled has one since 29 November
      2026: `:disabled`, dim and with nothing picked out, which the box
      that asks for a password is in while it checks. Left: chosen as
      against where the keyboard is, for when a list can have several
      chosen; more below, in the launcher's lists, as "About" and a tall
      menu say it already; a chain of keys waiting (finding 21); and the
      line where the next character goes, one unit wide with no setting.

## 5. The shell: a bar and a dock

The panel becomes two programs (wish 1). Each is a client of the
compositor as the panel is now, started and started again in the same
way (ADR 28). The panel that is there today goes when both are done.

What both need first:

- [ ] A decision on assistive technology, as an ADR, before how the bar
      is reached is fixed
      ([finding 13](reviews/2026-11-26-accessibility-design-wcag.md#13-assistive-technology-has-no-place-in-the-model-of-roles-yet)): a role for the tools that read and drive
      the session, what it may do while locked and while the prompt is
      sealed, and its three parts in their order: programs that speak
      AT-SPI read by Orca, what omorfos draws said aloud, and tools that
      drive the pointer and the keys. ADR 141 (#412) gives the last a way
      in, by the portal and for a while, and leaves the role, the lock and
      the sealed prompt to this.
- [ ] A decision, as an ADR, on the marks and the bar, before the bar
      lays out its items (asked by the maintainer on 29 November 2026):
      what the compositor draws over everything stays its own, as ADR 37
      has the mark for capture not depend on the bar, since the bar is a
      program that can stop, be started again or be replaced by one of
      the user's own, and a window in full screen covers it but not the
      mark. Where the bar is up, it shows capture, the microphone, the
      camera and sound as items among its others, with what a bar can do
      more of (the list, Stop, what was captured before), and the
      compositor draws its mark in that item's place, so that they read
      as one item and not two dots; with no bar, or one covered or
      gone, the mark is there alone, in the same corner. What carries no
      such promise, as the network, the battery or a program's own tray
      icon, is the bar's alone. What goes over the mark meanwhile is
      #235.
- [ ] The parts the bar's popovers are drawn with, in `omorfos-ui`,
      each before the first program that uses it, each with a test of
      its pixels in each state and a part of the theme named in the test
      of contrast, as [DESIGN.md](DESIGN.md#lists-fields-and-cards)
      describes them ([ADR 129](adr/0129-quick-settings-and-the-notification-centre.md); [finding 18](reviews/2026-12-02-notifications-and-quick-settings.md#18-what-the-popovers-are-drawn-with-is-not-there-yet)):
  - [ ] A switch: off, its track edged in `--border-strong`; on, the
        accent, the knob at the right and the row's sign in the accent;
        off 3 to 1 against the glass and on 3 to 1 against off
        ([finding 3](reviews/2026-12-02-notifications-and-quick-settings.md#3-a-switch-that-is-off-cannot-be-seen)).
  - [ ] A slider: track and thumb 3 to 1 on the glass, its value in mono
        at the right, the arrows a step of 5, Home and End its ends, said
        as a percentage, "Muted" in words
        ([finding 15](reviews/2026-12-02-notifications-and-quick-settings.md#15-the-sliders)).
  - [ ] Chips, to choose one of a few, one stop of Tab walked by the
        arrows.
  - [ ] A list's row, the whole of it the button, with a column at the
        right; the compositor's menu row moved to it
        ([finding 17 of the review of the mocks](reviews/2026-12-01-the-mocks-and-the-components-proposal.md#17-what-the-dock-and-the-apps-need-is-built-twice-or-held-where-they-cannot-reach-it)),
        its pixel tests unchanged; and a row that opens for its details.
  - [ ] Views stacked in a popover (`omorfos_shell::popover`): on a
        view opened from another, the back sign before the view's own
        name in the title's place, as the list of networks reads
        "‹ Wi-Fi", a press on it going back; no ×; Escape taking the top
        view off before it closes the popover, the keyboard put in as it
        opens and given back to the bar's item as it closes
        ([finding 13](reviews/2026-12-02-notifications-and-quick-settings.md#13-escape-focus-the-months-stops-of-tab-and-the-switches-names), [finding 16](reviews/2026-12-02-notifications-and-quick-settings.md#16-popovers-with--and-the-months-date-too-large)).
- [ ] Every new part of the bar and of the centre takes its colours from
      the theme in both schemes, never from a mock, and writes nothing
      that is read in `--text-faint`, each named in `meets_contrast`
      ([finding 1](reviews/2026-12-02-notifications-and-quick-settings.md#1-the-light-scheme-keeps-the-dark-schemes-accent-red-and-green), [finding 2](reviews/2026-12-02-notifications-and-quick-settings.md#2-much-that-is-read-is-in-the-faint-colour)); each hit in 24 at least however it is drawn
      ([finding 20](reviews/2026-12-02-notifications-and-quick-settings.md#20-targets-under-24)); and sizes from DESIGN.md's five, popovers as wide as
      their text, rows that wrap and lists that scroll within the screen
      ([finding 21](reviews/2026-12-02-notifications-and-quick-settings.md#21-text-under-9pt-and-boxes-of-fixed-size)).
- [x] Menus and small windows that hang from a bar: a popover with
      content, placed by the compositor, closed by a click elsewhere
      (`omorfos_shell::popover`, an `xdg_popup` on the bar's layer surface,
      which takes the click that opened it); drawn as the theme's
      `popover` and `popover-item` say; resized as what is in it changes.
      The compositor keeps every popup on its screen as far as it asks,
      turned over or slid, as a bar's along the bottom is turned to hang
      above it, and as a program's menu near an edge of the screen is.
- [x] Tooltips (ADR 87): a popup of the component's surface that takes
      no grab and lets the pointer through, beside the popover that may be
      open (`Popovers::tip`), shown once the pointer has rested half a
      second, at once on the next while one is showing, and not again on
      what was clicked until the pointer leaves it
      (`omorfos_shell::tooltip`); drawn as the compositor's own over the
      capture mark is (`omorfos_ui::tooltip`). On the panel: the date over
      the time, a label cut short whole, and what a click on what says the
      session is kept awake does.
- [ ] Known gaps in tooltips: a component's casts no shadow, though the
      theme gives `tooltip` one, as its surface is only as large as its
      box; how long the pointer rests before one shows is fixed, not a
      setting; and that the pointer goes through one is not tested by
      what the pointer does.
- [x] Icons from the icon theme in use, at any size and scale: a theme's
      folders as its `index.theme` lists them (`Directories` and
      `ScaledDirectories`), each with the sizes its `Size`, `Scale`,
      `Type`, `MinSize`, `MaxSize` and `Threshold` give it, as the icon
      theme specification has them, so that Breeze's `apps/48` is found
      as well as `48x48/apps`; and what is in each folder read once, as
      the theme is chosen.
- [ ] Known gaps in icons from a theme: an icon installed while a program
      runs is seen by it only once the configuration is next read or it
      starts again; a theme's `icon-theme.cache` is not used, nor are
      `.xpm` pictures; a folder's `Context` is not looked at; and where no
      folder takes in the size, the next larger is taken rather than the
      nearest, as the specification would.

`omorfos-bar`, along the top, see-through with enough of a tint to be
read over any wallpaper. What is on it is fixed; how each thing behaves is
a setting.

- [ ] The omorfos menu, at the left, its entries from `config.yaml`. By
      default: Run, About, Settings, Task Manager, Sleep, Restart, Shut
      Down, Lock Screen, each with its key beside it. Entries whose
      program is not there yet are left out, not shown and dead.
      The maintainer chose (15 November 2026) that the bar's button
      opens the compositor's root menu, `menu.yaml`'s, hanging from the
      bar, rather than a menu of the bar's own. Done for it: the keys
      beside each row, and Lock screen, Sleep, Restart and Shut down in
      the root menu, the last two asking first unless `power.ask` is
      false (ADR 88). To come: the menu hanging from a bar it is opened
      from, and `omorfos-bar` with its button.
- [ ] The clock, by default as "Wed Apr 1 9:41 AM", its format a setting.
      A click opens a month, walked a month at a time, its weeks from
      the day the locale of the time begins them on, by its territory
      as glibc's locales have it: done in the panel
      (`omorfos_shell::month`, in English and Polish), to move to the bar
      with the clock.
- [ ] Known gaps in the month: a locale whose first day differs from
      most of its territory's (`bo_IN`, `rif_MA`, `ug_CN@latin`) is
      taken as its territory; it has no week numbers, and no events; and a theme saved while it is open closes
      it, rather than its being drawn anew as the bar is.
- [ ] The month redrawn from the mock, without events ([ADR 129](adr/0129-quick-settings-and-the-notification-centre.md)): its date
      at the title's size, words in Inter and figures alone in mono, its
      days one stop of Tab walked by the arrows, today said as today
      ([finding 13](reviews/2026-12-02-notifications-and-quick-settings.md#13-escape-focus-the-months-stops-of-tab-and-the-switches-names), [finding 16](reviews/2026-12-02-notifications-and-quick-settings.md#16-popovers-with--and-the-months-date-too-large)).
- [ ] Events in the month: an ADR that chooses where they are read from
      comes first ([finding 23](reviews/2026-12-02-notifications-and-quick-settings.md#23-the-calendars-events-have-no-source)); then each calendar told by a word or a sign
      beside its colour, and their titles hidden while a screen is
      shared ([ADR 129](adr/0129-quick-settings-and-the-notification-centre.md)).
- [ ] The system tray (`StatusNotifierItem`), for the programs that put
      an icon there.
- [ ] The battery, if there is one: how full, and on a click how long to
      empty or to full and what state it is in (UPower).
- [ ] The warning of a low battery says what to do in words, and offers
      no button for what the computer cannot do, as "Plug in"
      ([finding 22](reviews/2026-12-02-notifications-and-quick-settings.md#22-plug-in-is-not-something-the-computer-can-do)).
- [ ] The network: wired or wireless and how strong; on a click the
      address, the speed, the networks in reach to choose from, and VPNs
      (NetworkManager). Joining a network needs its password asked for,
      which is the prompt of stage 3. It is built as the items under it
      have it:
  - [ ] Connections, a popover of Wi-Fi, Bluetooth and aeroplane mode
        ([ADR 129](adr/0129-quick-settings-and-the-notification-centre.md)): aeroplane mode a command of `omorfos-session` that writes
        `/dev/rfkill`, every radio blocked, and each turned back to how it was before
        when it is turned off, so that Bluetooth that was off stays off;
        one held by a switch of the machine said to be held
        ([finding 19](reviews/2026-12-02-notifications-and-quick-settings.md#19-what-the-popovers-would-drive-is-not-there-yet)).
  - [ ] A review of security of [ADR 130](adr/0130-wi-fi-connections-of-ones-own.md) and [ADR 131](adr/0131-bluetooth-paired-only-by-the-users-word.md), before either is built.
  - [ ] Wi-Fi as [ADR 130](adr/0130-wi-fi-connections-of-ones-own.md) has it, once reviewed: connections made for the user
        alone; `omorfos-ask` NetworkManager's secret agent, the secret kept
        in the keyring by the Secret Service and asked for in the sealed
        box; the list's rows as [ADR 129](adr/0129-quick-settings-and-the-notification-centre.md) has them, the lock beside the signal,
        the state at the right, the connected row opening for its details
        and Disconnect, a rescan moving no row from under the pointer or
        the keyboard ([finding 8](reviews/2026-12-02-notifications-and-quick-settings.md#8-the-lists-of-networks-and-devices-break-the-rules-of-lists-and-of-focus)); an open network joined only after a
        warning, and not again by itself; names with what cannot be
        printed escaped, and whole where they are cut ([finding 12](reviews/2026-12-02-notifications-and-quick-settings.md#12-an-open-network-would-be-joined-and-kept-by-a-click-and-a-networks-name-is-raw-bytes)).
  - [ ] Bluetooth as [ADR 131](adr/0131-bluetooth-paired-only-by-the-users-word.md) has it, once reviewed: the bar's list through
        BlueZ; `omorfos-ask` the pairing agent, a code compared or typed
        in its sealed box, nothing accepted by itself, nothing while
        locked, refused when not answered in time; names cleaned, the
        address shown where two are the same; seen by others only by a
        switch that turns itself off ([finding 5](reviews/2026-12-02-notifications-and-quick-settings.md#5-a-bluetooth-device-would-be-paired-by-a-click-with-no-code-compared), [finding 8](reviews/2026-12-02-notifications-and-quick-settings.md#8-the-lists-of-networks-and-devices-break-the-rules-of-lists-and-of-focus)).
  - [ ] Wired networks, as the item they are under has them, in the popover
        of connections, not left out as the mock leaves them ([finding 24](reviews/2026-12-02-notifications-and-quick-settings.md#24-what-the-mock-leaves-out)).
  - [ ] VPNs, in the popover of connections, likewise ([finding 24](reviews/2026-12-02-notifications-and-quick-settings.md#24-what-the-mock-leaves-out)).
- [ ] `omorfos-session volume set N` and `brightness set N`, to a level
      out of 100, showing no notification; the bar reading the volume by
      `wpctl` and the brightness from `/sys/class/backlight` only while
      its popover is open ([ADR 129](adr/0129-quick-settings-and-the-notification-centre.md); [finding 19](reviews/2026-12-02-notifications-and-quick-settings.md#19-what-the-popovers-would-drive-is-not-there-yet)).
- [ ] Sound: the level, the output and the input, on a click, as the
      items under it have it:
  - [ ] Sound, a popover ([ADR 129](adr/0129-quick-settings-and-the-notification-centre.md)): the volume as a slider, mute drawn as the
        speaker with a slash and said as "Muted" ([finding 17](reviews/2026-12-02-notifications-and-quick-settings.md#17-mute-is-said-by-colour-alone)); the microphone
        a mute, "Microphone", "On" or "Muted", run by
        `omorfos-session microphone mute`, promising no permission
        ([finding 4](reviews/2026-12-02-notifications-and-quick-settings.md#4-the-microphones-switch-promises-a-permission-there-is-none-of)).
  - [ ] Choosing the output of sound, and its input, each its own item,
        not left out as the mock leaves them ([finding 24](reviews/2026-12-02-notifications-and-quick-settings.md#24-what-the-mock-leaves-out)).
  - [ ] A permission for each program to use the microphone: an ADR of its
        own, with a review of security, later; until then the mark that
        says what records is the safeguard ([finding 4](reviews/2026-12-02-notifications-and-quick-settings.md#4-the-microphones-switch-promises-a-permission-there-is-none-of)).
- [ ] Display, a popover ([ADR 129](adr/0129-quick-settings-and-the-notification-centre.md)): the brightness as a slider, never to
      nothing; Night light as its state and until when, "On until 07:12",
      the time in mono, never a key of the configuration, its switch
      ADR 74's action ([finding 7](reviews/2026-12-02-notifications-and-quick-settings.md#7-night-light-is-labelled-with-a-key-of-the-configuration-and-the-wrong-one)); the scheme, the screen's scale and mirror
      or extend as chips, by actions added to the compositor's IPC that
      choose each, written to `config.yaml` as the welcome card's choices
      are; arranging screens left to Settings.
- [ ] The notification centre: everything that has been notified since
      the session began, until it is cleared, one at a time or all at
      once. This is the "way to see what has gone" that the
      notifications lacked, and with it come buttons for a
      notification's actions and pictures that are JPEGs. It is built
      as the items under it have it:
  - [ ] The centre as [ADR 129](adr/0129-quick-settings-and-the-notification-centre.md) has it: drawn by `omorfos-notifications` as a
        surface of its own, which keeps the history in memory, and shown
        when the bar's bell asks the compositor; the bell told the count
        and Do not disturb through the compositor's state, and never a
        notification's words; its list one stop of Tab walked by the
        arrows, an empty centre said in words.
  - [ ] Do not disturb, kept by `omorfos-notifications` ([ADR 129](adr/0129-quick-settings-and-the-notification-centre.md)): for 30
        minutes, an hour or until morning, the scheme's dawn, showing its
        end, "until 23:58", never a count that ticks ([finding 14](reviews/2026-12-02-notifications-and-quick-settings.md#14-do-not-disturb-counts-down-every-second)); omorfos's
        own always through it, known by where they come from, what is
        wrong (ADR 29) among them; another program's critical notification
        only where the user has let that program; the rest silently to the
        centre, a critical one marked ([finding 10](reviews/2026-12-02-notifications-and-quick-settings.md#10-a-critical-notification-would-come-through-do-not-disturb-at-no-cost)).
  - [ ] While a screen is shared or recorded (ADR 114), a pop-up shows its
        sender and nothing the sender wrote, to the user too, its text
        waiting in the centre, and the bar hides a network's
        details, as the maintainer chose; settings, settled with the
        schema, to show no notifications while sharing, to hide the
        centre, the calendar's events and the networks, completely or
        blurred in the picture as a private window is, and, off by
        default, to show the events and a network's details after all ([ADR 129](adr/0129-quick-settings-and-the-notification-centre.md)).
  - [ ] Who sent a notification and when, as a caption over its title: the
        name kept in `Note`, where `bus.rs` drops `app_name` today, and
        taken from what the session knows of the sender's connection, not
        from `app_name` alone; sealed glass for omorfos's own alone
        ([finding 9](reviews/2026-12-02-notifications-and-quick-settings.md#9-who-sent-a-notification-is-not-shown-and-any-program-can-look-like-the-system)).
  - [ ] A critical notification told by a sign of warning before its
        title as well as its red edge ([finding 11](reviews/2026-12-02-notifications-and-quick-settings.md#11-a-critical-notification-is-told-by-colour-alone)).
  - [ ] A notification reached by the keyboard by default: a key bound to
        `focus_notifications` that reaches the newest and its buttons; a
        critical one said at once to a screen reader
        ([finding 6](reviews/2026-12-02-notifications-and-quick-settings.md#6-no-notification-can-be-reached-by-the-keyboard-by-default-nor-by-a-screen-reader)).

`omorfos-dock`, along the bottom.

- [ ] Programs pinned to it and programs that are running, each as its
      icon; a dot under one that is running, and a line and a tint under
      the one with focus.
- [ ] Windows of one program under one icon.
- [ ] A tooltip with the program's name; for one that is running, a
      picture of each of its windows, to pick one by, drawn afresh each
      time it is shown (see the last decision of stage 2).
- [ ] A menu on a right click: pin or unpin, close, and what the program
      itself offers in its `.desktop` file, which for a browser is "New
      Window" and "New Private Window". What a program does not publish,
      such as its open tabs, cannot be listed.
- [ ] Workspaces: which there are and which is shown, and an icon with a
      menu to go to one, make one, or bring every window to the first.
- [ ] Trash: what has been thrown away, by the freedesktop specification,
      opened in whatever manages files and emptied from a menu.
- [ ] Hidden when a window needs the room, if asked.
- [ ] As the maintainer asked on 1 December 2026, from its mock ([review of the mocks](reviews/2026-12-01-the-mocks-and-the-components-proposal.md),
      finding 15), and to be bettered in the dock's ADR: icons that
      magnify under the pointer, a setting that can be turned off, and
      still under `reduce_motion`; a tile that opens the launcher, the
      one launcher (`ShowLauncher`), and the trash, each a setting; and
      where a program has more than one window, its pictures laid out to
      pick one at once by a press. Each tile names its program and its
      state to a screen reader, its marks are told by their shape, and
      nothing bounces.

## 6. More of the shell

What the launcher is given to do here comes with a key of its own under
`launcher` in `config.yaml`, on by default and turned off by setting it
to false, as `launcher.sums` is (ADR 83).

- [ ] Launchpad (wish 9): every installed program on a full screen, as a
      grid or a list, in pages, arranged by dragging, with folders that
      can be named.
- [ ] A clipboard with a history (wish 9): what has been copied, to pick
      from, each thing forgotten after a time that is a setting. It
      needs a privileged protocol (`ext-data-control`), honours what
      password managers mark as secret, and keeps nothing on disk: not
      even when asked, as the maintainer decided on 4 December 2026, an
      entry kept being kept in memory until logout. Built as the
      launcher's mode, under the launcher as Spotlight (#331).
- [ ] The launcher: looser matching, as the English name of a program
      named in the user's language, and windows to go to as well as
      programs to start. With it, what was weighed from Vela on 4 December
      2026 ([#170](https://github.com/omorfos/desktop/issues/170#issuecomment-7409166805)):
      case and accents ignored, initials matched, one typo forgiven, what
      was opened before ranked higher with that kept on the machine only;
      what is typed folded once as it is typed and the names once as they
      are loaded; 1 ms a key with 1,000 programs, measured in CI, nothing
      read from a file or D-Bus while typing; the keys as one pure
      function of the launcher's state; and keys left to an input method
      while it composes.
- [x] Sums in the launcher: what is typed is worked out as it is typed,
      and Enter copies the answer. Worked out by code of ours; nothing
      typed is ever run. The compositor copies for it (ADR 82), and
      `launcher.sums: false` turns it off (ADR 83).
- [x] What sums lacked: numbers read as the locale for numbers writes
      them, a comma for the decimals where it is Polish or German and
      what stands between thousands; percentages, `200+10%` being `220`
      as on a calculator; `sqrt` or `√`, and `pi` or `π`; and "Enter
      copies the answer" under the answer. Read in `omorfos-sums`, which
      the calculator is to share (ADR 86).
- [x] Sums with `sin`, `cos` and `tan` of angles in degrees, as a
      desktop's calculator has them, rounded so that what is nothing
      comes out as nothing; `ln` and `log`; and `e`.
- [ ] Known gaps in sums: angles only in degrees, with no way to ask for
      radians; a percentage in brackets, as `200+(10%)`, is a
      hundredth, not of what it is added to; which locales write a comma
      for the decimals is a table of omorfos's own, from the CLDR, and
      not what the C library says; and an answer is never written with
      anything between its thousands, which a long one would be easier
      to read with.
- [x] The launcher's text field as any text field is (ADR 85), as the
      maintainer found it wanting on 15 November 2026: the arrows, by a
      word with `Ctrl` or `Alt`, and Home and End to an end;
      Shift choosing; Backspace and Delete by a word; undo and redo; and
      copying and cutting what is chosen. One field, `omorfos_ui::Field`,
      for the other components to take up.
- [x] Pasting into the launcher, `Ctrl+V` or `Super+V`: the first line of
      what is on the clipboard, if it is text, in place of what is chosen.
      No request of its own was needed, as was thought: the clipboard is
      offered to whichever program has the keyboard, which is the launcher
      while it is open, and it pastes through Wayland's own, as any program
      does (ADR 82). Fields that ask for a secret, on the lock screen and
      in the boxes that ask for a password, take no paste, as they give
      nothing to copy.
- [x] The launcher's text field and the pointer: a click putting the
      cursor where it is, a drag from there choosing what it goes over,
      and text wider than the field shown from as far back as keeps the
      cursor in sight.
- [ ] Known gaps in the text field: a double click choosing a word; and
      text scrolled back to its start as soon as the cursor goes back
      within sight of it, rather than kept where it was, as a text field
      usually does.
- [x] Faults in the launcher found by hand on 17 November 2026:
      - its field seemed to take no more than 33 characters, where it
        takes 64 (`LONGEST`): it does take 64 of any kind, and what was
        seen is thought to be a line of one wide letter, of which 34 fill
        the field, scrolled and looking the same. Whether 64 is enough
        is for the commands and the files it is to take (below);
      - text of which a part is chosen was sometimes cut short with an
        ellipsis, as was a long line with the cursor before its end: what
        is typed is now cut at the field's edge, and what is chosen
        drawn with every letter where it stood;
      - scrolling anywhere on the screen scrolled its list, as its
        backdrop took the pointer everywhere: the backdrop takes none
        now, what is behind is pointed at and scrolled, and the
        compositor closes the launcher at a press beside it (ADR 22).
- [x] Every program as a grid (#157), as a Mac shows its Apps: the
      action `show_programs` starts the launcher with `--programs`, which
      opens onto every program installed as tiles, `launcher-tile` in the
      theme, each icon over its name, six to a line, alphabetically (as
      many as the screen has room for since #381), and
      scrolled by lines past half the screen. Typing narrows the grid; the
      arrows walk it, Left and Right only while nothing is typed, as they
      move the cursor once something is; a sum's answer has a line to
      itself above. No key is bound to it; four fingers pinched open it
      (#138). Still missing: a screen reader is told nothing of
      it, as of the rest of the launcher, which has no accessibility at
      all yet; the most columns, six, is fixed, not the theme's (the
      screen's has fewer where it is narrow, #381); a theme whose tile is
      no wider than its padding has no room for an icon, and none is
      drawn; and with `launcher.icons: false` a tile keeps the room its
      icon would have.
- [x] Down gives the launcher's programs the keyboard, as Spotlight does
      (#166): while the field has it, no program is lit and Enter starts
      the first that matches; Down, or the pointer over a program, lights
      the first or that one, the field's cursor goes, and every arrow
      walks the list or the grid, until something is typed, the field is
      clicked, or Up goes back past the first line.
- [x] The cursor blinks in every text field (#167): the launcher, the
      lock screen and the box that asks for a password, by one rule in
      `omorfos-ui`, `Blink`. Half a second shown and half hidden from
      each key, and steady ten seconds after the last, so that a field
      left alone wakes nothing; never with motion reduced, or where the
      theme has the box it is in move nothing, as it shakes only then.
- [ ] Known gaps in the launcher's size: the share of the screen it takes
      at most, half, is fixed, and is to be a setting of the theme once
      it is asked for; a launcher wider than its screen is put against the
      screen's left edge, not in the middle, as Smithay makes it as wide as
      the screen and puts it there, and the launcher draws itself as wide
      as it would be anyway: it is to lay itself out at the width it is
      given. Only a screen less than 480 units wide shows it; the grid of
      every program has fewer to a line on a narrower screen (#381), and
      down to one is no wider than the list.
- [ ] The launcher's look (asked on 17 November 2026): of glass by
      default, see-through and blurring what is behind it, as menus and
      notifications are; its text field with no background of its own;
      and a sign before the field that says what the launcher is doing
      with what is typed: a magnifying glass to begin with and while it
      searches (Lucide's `search`), a calculator while it works out a
      sum (`calculator`), a terminal while it is given a command
      (`terminal`), and a grid while a program is being picked
      (`layout-grid`, or `layout-grid-circles`, as was asked for, if
      Lucide has it).
- [ ] The launcher as Spotlight, and open to more than programs (asked
      on 25 November 2026, ADR 109, #170): one launcher on `Super+Space`,
      a generic mode of sections and a top hit, and modes on `Super+1` and
      on (programs, files, actions, the clipboard's history, commands),
      each turned off or ordered in `config.yaml`; other programs' results
      through GNOME's search providers and KDE's runners. In the ADR's
      order:
      - [x] the model: the sources, the sections and the top hit, the
            modes and Super with a digit, `launcher.order`: programs and
            sums the first two sources; the generic mode a top hit and
            the programs under their heading; `Super+1` and on the modes
            built, today the programs' grid, which finds programs alone,
            `Super+0` or Escape back; the compositor hands Super with a
            digit to the launcher while it is up. What the generic mode
            shows with nothing typed, and the top hit's own heading, are
            the look's;
      - [x] the look, from the mockups of 25 November 2026 and the
            prototype of its motion: a large field, the mode's sign before
            it and its words in it; nothing under it until something is
            typed, and one dim line when nothing matches; the top hit
            outlined under its heading; the row of modes at the bottom
            while the pointer is over the empty launcher; the size gliding,
            the lit row's ground sliding, the sign turning and what the
            next mode shows fading in, and the launcher's own times in and
            out; all of it still where motion is reduced. The other modes'
            signs and words come with them;
      - [ ] actions: omorfos's, programs' own from their desktop
            entries, the user's own (`launcher.shortcuts`);
      - [ ] commands, in their mode (taking in the item below);
      - [ ] GNOME's search providers, and the files mode with them;
      - [ ] KDE's runners;
      - [ ] MPRIS, among the actions;
      - [ ] the clipboard's history, as the maintainer decided it on 4
            December 2026 ([#331](https://github.com/omorfos/desktop/issues/331)):
            a mode of the launcher, read by it alone, a sign on the bar at
            most opening the launcher in that mode and never drawing a list
            of its own; no secret ever in it (ADR 42), and "Forget all"
            emptying the current clipboard too, secret or not; an entry
            kept, by a key, in memory for the session, outliving the length
            limit and `clipboard.forget` until logout, never on disk; the
            row the button, Enter copying, Del forgetting the lit entry at
            once, a menu on the row, "Forget all" asked first as a question
            with the keyboard on Cancel (ADR 111), and no countdowns; a
            private window's copies the current clip as now but never in it
            (ADR 84); text first, thumbnails later, decoded with limits and
            never in the compositor; at most 50 entries under a cap on
            memory, the oldest not kept going first, and said so; blank in a
            shared picture; nothing while locked; a screen reader told only
            the lit row. Left to settle as it is built: kept
            entries against the cap on memory; every request refused while
            locked, and what is already shown as the lock comes; a copy
            whose window cannot be told, as Wayland's and X11's sources are
            not always windows, or a new keeper takes the clip up again;
            labels within the socket's 64 KiB against copies of up to
            64 MiB; core dumps against "never on disk"; "Emptied at" only
            where an expiry is set; and the launcher alone given the right
            to read the history, which nothing can carry yet, the socket
            knowing peers only by user, the relay's byte of roles full and
            the keeper not speaking the socket. The draft ADR is on
            `docs/the-clipboards-history`, parked unmerged, as the
            maintainer chose to settle it as it is built;
      - [ ] the gap in `docs/STANDARDS.md`, and a proposal for
            `xdg-specs` once both kinds of provider are spoken.
- [ ] Commands in the launcher (asked on 17 November 2026): what is
      typed after `>` is run as a command in a new window of the
      terminal, by the user's shell, and the window stays open after
      it, so that what it says can be read and gone on from there. The
      `>` sets it apart from a program's name. `launcher.commands:
      false` turns it off (ADR 83). The launcher keeps nothing of what
      was run; nor does the shell's history, as the shell that runs it
      is not the one typed into. A command with nothing to say opens a
      window all the same: there is no way to run one unseen, until it
      is missed.
- [ ] The terminal, as a setting: which program it is and how it is
      given a command to run, `foot` unless said otherwise, for the
      built-in key, the menu, programs that ask for a terminal
      (`Terminal=true`) and commands in the launcher. Today each starts
      `foot`, and nothing says which the user prefers.
- [ ] Files in the launcher (asked again on 17 November 2026): those
      found by name and opened with the program for their kind. They
      are looked for in the home directory and hidden ones are passed
      over, unless the configuration says otherwise: which directories,
      and whether hidden files are among them. `launcher.files: false`
      turns it off (ADR 83). Nothing is kept on disk about them.
- [ ] Shortcuts in the launcher: a word, and what to do with the rest of
      what is typed. "google" with a question opens the default browser
      at a search for it; "ai" opens an assistant, in the browser or a
      program, with the question. Each is an entry in the configuration:
      an address with a place for the question, or a program and its
      arguments. The question is put into an address encoded and given
      to a program as one argument, never through a shell. A few come
      set up; the user adds their own.
- [ ] Hot corners and edges, if wanted.
- [ ] Widgets on the desktop, as a clock or a calendar (asked about on
      14 November 2026): first conky, whose Wayland output speaks
      layer-shell as waybar does, started from `autostart` with `may:
      [panel]` and `out_to_wayland = true`, tried on real hardware and
      written up in the guide; only if that is not enough, a clock and a
      calendar of omorfos's own, drawn with the crates and the theme the
      panel is. Not a necessity, and no API of its own: layer-shell, and
      stage 9's crates for whoever wants a widget that looks omorfos's.

## 7. Applications

Programs that come with omorfos so that it is usable on its own, and that
omorfos does not need (wish 9). Each is a crate of this workspace
apart from the compositor's, released with the session until it is
packaged by itself, and on its own from then (ADR 102). None begins
before the toolkit decision of stage 2.

- [ ] **Task manager** (wish 8), first of these because it is what gets a
      user out of trouble. One program with two faces over one core: in
      a terminal, where it needs nothing of omorfos and so works from a
      virtual terminal when the session is hung, and in a window.
      Processes, to sort, search and end; and graphs of processor,
      memory, swap, disk, network and GPU. A key the compositor always
      answers that brings it up, even when a program has taken the
      keyboard.
      As the maintainer asked on 1 December 2026 ([review of the
      mocks](reviews/2026-12-01-the-mocks-and-the-components-proposal.md)):
      more of what to watch on the graphs, such as each processor and its heat, the
      graphics card's memory, the battery's rate, and the pressure the
      kernel reports; and graphs that a screen reader and anyone who does
      not see colour can read, each with its figure in words, a table of
      what it has shown, and lines told apart by more than colour. Ending
      a task asks, as leaving does, and its list never moves a row under
      the pointer (findings 2 and 12).
      Decided in [ADR 137](adr/0137-the-task-manager-reads-the-system-and-shows-it-twice.md).
      - [x] The core, `omorfos-tasks`: processes and what the system
            reports, read from `/proc` and `/sys` under a root the tests
            give, every word of a process cleaned; sorted, searched, and
            ended through a `pidfd` held from the question, only on a
            Yes; two minutes of history for the graphs.
      - [x] Its face in a terminal, which needs nothing of omorfos and
            draws in ASCII on the Linux console.
      - [ ] Tried by hand on a virtual terminal with the session hung,
            and in a terminal of the session.
      - [ ] Its words in Polish, as the other programs' are.
      - [ ] A device's own columns in the terminal's head kept at their
            widest, as the grid's are: at 40x24 a disk's `read` moves
            sideways as its figure goes from `4.0 KiB/s` to `0 B/s`,
            as `Layout::own` sizes them from the figures of the moment.
      - [ ] The machine's figures read apart from the processes (low,
            the security review of 9 December 2026): `reading`
            (`crates/omorfos-tasks/src/readings.rs`) reads the system's
            figures and then the processes on one thread, so one
            process whose `/proc/<pid>/cmdline` cannot be read for a
            while holds every figure still, the machine's too, and
            nothing says they are old. Each to be read on a thread of
            its own, and a reading's age shown once it is older than a
            few of its intervals; ADR 137 and 138 to say so. Whether a
            program of the user's can hold that read on purpose on the
            kernels of today is to be shown first.
      - [x] The window's first view (ADR 138): a window of
            `omorfos-shell`, the table of `omorfos-ui`, the order held
            under the pointer, ending asked in the window with the
            question's guard, and the face chosen at start.
      - [x] What the review of the window found (ADR 138, decided 6
            December 2026): its desktop entry, in every package; a
            reading of the processes held up gives no shares; what the
            held order keeps is bounded; the question waits again as the
            screens wake (`ext-idle-notify`); a press chooses the process
            painted there; drawn once the compositor is ready, and one slow
            to read waited for; Ctrl+Q and Ctrl+W close it; a display named
            by a name alone is one only in a runtime directory.
      - [x] The window's head of figures and its view of graphs, each
            graph with fine lines from the pointer to its axes and the
            details of the reading under it, the same from the keyboard,
            and Show as tables (ADR 138): the two views by chips, a part
            of `omorfos-ui` and of the theme, `chips > chip`; a spark
            line of `omorfos_ui::chart`; and what a screen reader is to
            be told of the window, as a value.
      - [x] The window's look, as the maintainer asked on 8 December
            2026 (ADR 138, "The look"): its own parts of the theme,
            `tasks` and what is in it, for its search, its buttons, its
            tiles and its foot, which had borrowed the password box's
            and the question's; one gutter; a quiet search with a
            magnifier; Hold a toggle; the figures and the graphs in
            tiles; the table's headings captions, none ever cut; a foot
            bar with a hint; and no ring until a key is pressed.
      - [x] The maintainer's asks of 8 December 2026 after trying it
            again (ADR 138): the window kept no smaller than it works
            (`set_min_size`, from the theme's sizes); a grid as it
            opens, and the View menu ticking what is shown, its Grid
            disabled where two graphs cannot stand side by side
            (`menu > item:disabled`); one moment for every graph, a line
            down each and its figure then in each head, nothing over any
            graph, the axes of the graphs in sight in one line; and the
            button that folds the sidebar named "Hide sidebar" or "Show
            sidebar".
      - [x] The window's ground as the titlebar's glass, so that the two
            are one sheet, as the maintainer chose on 8 December 2026
            (ADR 138): a window's glass, `--glass-window`, thick enough
            for the window's marks over the worst behind it, 93% and 92%;
            `omorfos_shell::window` asking for what is behind it blurred
            through `ext-background-effect-v1` and saying the ground,
            solid where blur is off; one blur, 32 px, for titlebars and
            for programs; the row chosen on a solid tint; and the
            disabled Grid saying why, "needs a wider window".
      - [x] The maintainer's asks of 11 December 2026 after trying it
            (ADR 138): each entry of the sidebar its sign; folded, a
            strip of them beside the content, pressed and walked as open,
            telling their words in a tooltip, as the button that folds it
            does; folding and opening over the theme's times, the content
            following; the search where it is as the sidebar goes; and
            the window opening with the keyboard on the list.
      - [x] What the reviews of security and reliability of 11 December
            2026 found, before handing it over, each with a test first
            (ADR 137): a search held to 256 characters and searched once
            a paste is in, as 80 KB pasted kept `q` waiting 49 seconds;
            the task manager's own row refused, as ending it left the
            terminal raw; and no line wrapped in the terminal, as a row
            counted narrower than it was drawn spilled over the next.
      - [ ] Settings and Files on the same ground: each paints
            `Window::ground` under everything, as the task manager does,
            once they are built.
      - [ ] The compositor telling programs they may have blur only where
            it can draw it: on a graphics card whose blur failed as it
            started it still tells them they may, and a window of
            omorfos's own is then its glass seen through and not blurred.
      - [ ] The pointer's shapes for the launcher, the boxes that ask
            (`omorfos-ask`) and the lock screen, which set none: the text
            beam over their fields, the arrow elsewhere. What has the
            pointer take a shape, now in `omorfos_shell::window::Window`
            (`point_as`, the cursor-shape device, asking the compositor
            only when the shape changes), lifted into a piece of the
            shell they use too, with `omorfos_ui::Pointing` saying the
            shape over each widget (DESIGN.md, "The pointer").
      - [ ] Not built from the mocks: a process's kind beside its name,
            as "browser" or "terminal", which nothing the machine says
            supplies; and faint lines across a graph at half its height,
            which would be taken for the fine lines from the pointer.
      - [ ] The tables of a graph's readings with their headings never
            cut, as the table of processes now has them: their columns
            are of a fixed width.
      - [x] Buffers reused and only what changed drawn: the table or
            the list scrolled, and the moment moved on the graphs,
            painted again there alone, each pixel as painted whole
            (ADR 139).
      - [ ] The trial of scrolling (ADR 34), measured with ten
            thousand rows.
      - [x] A reading painted again only where readings are shown,
            text set once and kept as it was drawn, the shades of the
            lists made once, and the table kept to what is painted
            again (ADR 139).
      - [x] A reading painted again, of the table, only in each run of
            rows whose look changed, where no more than half did
            (ADR 139).
      - [x] Readings every 1, 2 or 5 seconds, chosen in the View menu
            of either view, 1 by default, as the maintainer asked on 14
            December 2026, and the second a quarter of a second after
            the first, so that no share of the processor says 0% for a
            whole pace as the window opens (ADR 139).
      - [x] The table, the list and each graph painted on the window
            itself, at an offset, and the room under a graph's line
            filled a run of a row at a time (ADR 139).
      - [ ] Under 1% of a core while the task manager is only looked
            at, at a scale of 2, as the maintainer asked on 11 December
            2026. Painting a reading takes 17 to 21 ms in the view of
            the resources, and in that of the processes 5 to 6 ms, or 7
            to 10 ms where rows move (means of 200 readings, 1920 by
            1050 units at a scale of 2, 300 processes): some 1% and
            0.3% of a core at a reading every two seconds, and 2% and
            0.6% at one every second, as it reads by default since 14
            December 2026, besides reading the machine and handing the
            picture over, which the sampler is to show apart. What is left of the resources is writing most of the
            picture's pixels some five times a reading: made clear, the
            ground, each tile, each graph's box and its fill. Not
            painting what a solid tile hides is the next to weigh.
      - [ ] A row that only moved copied, not painted again: chosen by
            the maintainer on 12 December 2026, and not built with the
            rest, as it saves at most the 3 to 4 ms by which a reading
            that moves rows takes longer than one that does not, and is
            exact only where a row is a whole number of pixels tall; to
            be weighed with the sampler's figures.
      - [ ] A part painted at a place (`Canvas::painting_at`) kept to
            where it lands even if it lets go of its clip or is kept to
            other areas, as nothing that paints one does today: let go,
            or made clear, it would write over the whole window, or past
            its right edge into the next row (the security review of
            ADR 139, ranked low).
      - [ ] A line kept as it was drawn found without its words and its
            font's name copied to look it up, as they are for each line
            each time it is painted; and more than four sizes of shades
            kept, as the list, the table of processes and each width of
            a graph's table may take more between them, and are then
            made again each time (the reviews of ADR 139).
      - [ ] A table of graphs' readings scrolled, and the moment moved
            by a key, painted again in part too: both still paint the
            whole window (ADR 139).
      - [ ] The damage a window of `omorfos-shell` says checked by a
            test, on the compositor's side: the integration tests draw
            with pixman, which takes in all of a buffer whatever damage
            is said, so damage left out would be seen only on a card,
            as stale pixels (the reliability review of ADR 139). It
            needs a way for a test to reach a window's surface in the
            compositor, which none has yet.
      - [ ] A screen reader in the window, through AccessKit, after its
            views (ADR 138).
      - [ ] The launcher matching desktop entries' `Keywords`, as the
            Desktop Entry specification has them, tested through what
            it finds for what is typed; then the task manager found by
            "kill", "processes" or "monitor".
      - [ ] The table's scrollbar taken hold of; a held arrow repeated;
            pasting into the search.
      - [ ] One region of `omorfos_shell::window` the coverage gate
            cannot reach: the else of answering `xdg_wm_base`'s ping,
            whose events are marked non-exhaustive though it has one.
      - [ ] A second such region, in `omorfos_shell::window::effects`:
            the else of hearing `ext_background_effect_manager_v1`'s
            `capabilities`, its one event, marked non-exhaustive too. The
            file decides nothing, as `ping.rs`; leaving it out of the gate
            as `ping.rs` is, a line in `.cargo/config.toml` and a row in
            ADR 2, is the maintainer's to allow.
      - [ ] The key: the `tasks` action, answered even where a program
            has taken the keyboard, with no default key until the review
            of the defaults gives it one.
      - [ ] The graphics card's load on Intel, which says nothing of it
            in `/sys`.
      - [ ] Users named by the system (NSS), as systemd-homed's and
            LDAP's, not only from `/etc/passwd`.
- [ ] **Settings** (wish 7), with the default applications among its
      choices: the editor, the web browser, the players of video and of
      music, the viewer of pictures, the manager of files, the terminal,
      the mail program, and whatever else the standards name (the
      desktop entries' `mimeapps.list`, and the schemes such as
      `x-scheme-handler/https`). The common choices of `config.yaml` and the
      theme, written to the files as they are made and taking effect at
      once, since the files are already watched. It writes what a person
      could have written, keeps what it does not understand (for
      `config.yaml`, through `omorfos_config::edit`, ADR 81), and offers
      presets. Few options, well chosen; everything else stays in the
      files. The keyboard's settings key (`XF86Tools`) opens it. What the
      configuration advises, the state's `advice`, an amber triangle
      beside what it is of, with a title and the words when pointed at or
      clicked; nothing of it as a notice (ADR 118).
      As the maintainer asked on 1 December 2026 ([review of the
      mocks](reviews/2026-12-01-the-mocks-and-the-components-proposal.md)):
      the mock's way, a page of sections each a setting with its key
      beside it, kept, with more of the sections and choices a person
      commonly needs than the mock has, each named as `config.yaml` names
      it, and the keys of `keys.yaml` as they are bound (findings 5 and
      11); its choosers the only ones, as the welcome card will have none
      (finding 17; [ADR 133](adr/0133-the-welcome-card-shows-and-settings-sets.md)).
      Beside those, a page of what else there is, made from the schemas,
      every remaining key with its description, so that nothing needs a
      file to reach. The files stay as small as they can be: only what
      the person set apart from omorfos's defaults is in them. To export,
      the person ticks which settings go into `config.yaml`, those already
      in it ticked at the start, and they are written in alphabetical
      order, so that dotfiles hold a small set of choices over defaults
      that can change. For its ADR: where a change made in Settings stays
      until it is exported, since ADR 81 has Settings write the file as a
      choice is made; and that writing in alphabetical order would reorder
      a file a person wrote, where ADR 81's `edit` keeps their order and
      comments.
      - [ ] In the same change, the welcome card shows and Settings sets
            ([ADR 133](adr/0133-the-welcome-card-shows-and-settings-sets.md)):
            its look, wallpaper and what-opens-what steps each a small
            desktop the compositor draws from the theme, moving once in
            under five seconds and resting, with Play again, and still,
            the first and last frames side by side, under
            `reduce_motion`; a gestures step where a touchpad is; each
            with a button that opens Settings at its page, the card
            stepping aside as for a binding; and the compositor writing
            `config.yaml` for the card no more.
- [ ] **Files** (wish 9), where Space shows what is chosen without
      opening it, as Quick Look does in macOS's Finder: a picture, a sound
      or a video playing, a document's pages, and text, a Markdown file
      drawn as the Markdown viewer draws it; Space again or
      Escape puts it away, and the arrows go to the next. Places and
      starred places at the side; volumes
      mounted when plugged in, and unmounted; list, details and
      thumbnails; make, rename, move, delete to the trash; archives
      opened; a quick look at a picture or a document on Space. Remote
      and cloud storage as plugins behind one interface that is designed
      at the start and filled in later. This is the largest single thing
      on this page. What is dragged out of it is shown as its icon,
      faded, with its name beside it, so that what is held is always
      said (asked on 17 November 2026): the picture of a drag is its
      program's to draw, and other file managers hand over a bare icon.
      As the maintainer asked on 1 December 2026 ([review of the mocks](reviews/2026-12-01-the-mocks-and-the-components-proposal.md)): its sidebar shut or
      open as it was left, kept across a restart of the program and of the
      computer; and what it lists, walked by the keyboard (finding 3).
- [ ] **Image viewer** (wish 9): one picture, zoomed and turned, with
      what is known about it in a panel that is out of the way until
      asked for.
- [ ] **Screenshot**: a picture of a region drawn with the pointer, of
      the window with focus, of a window picked with the pointer, of one
      screen, or of all of them at once; copied, saved, or both. It
      stands on screen capture (stage 3) and has the `capture` role
      (ADR 37), with the compositor's mark shown as for any capture.
- [ ] **Screen recording**, in the same program, of the same five
      things, to a file. Three sounds can be recorded with it, each a
      switch and each off unless turned on: the program's, everything
      the machine plays, and the microphone. Sound comes from PipeWire.
      What is being recorded, and which sounds, is shown the whole time.
- [x] What the computer is, in "About" (stage 4 made it): the
      processor, the memory, each graphics card and internal disk, the
      system and the kernel, and the screens, read once as it opens; and
      a button that copies it as text, which programs written for X11
      can paste too (ADR 69).
- [ ] "About" opened from the bar's menu as well as the root menu, once
      the bar has one.
- [ ] Known gaps in what "About" says of the computer: a graphics card
      is named as `pci.ids` names it, which is its chip and, for most,
      the family it is sold under, not the name on its box ("Radeon
      780M"), which only the graphics driver knows; screens are named
      by their connector, as no screen's own name (EDID) is read yet;
      and Ctrl+C does not copy it.
- [x] The button of "About" that copies says it has: green, the theme's
      `about-button:active`, with a tick drawn on it and "Copied", for a
      second and a half; and About's buttons are pointed at with a hand.
- [ ] **On-screen keyboard**, for accessibility, and for a touch screen
      with no keyboard, shown and hidden by the keyboard's own key for
      it where there is one. Above every window and panel by default, and
      never taking the keyboard's focus, so that what it types goes to
      the application that has it, whatever that is, a program written
      for X11 included. It types through the compositor
      (`virtual-keyboard-unstable-v1`, or `input-method-v2` so that it
      can come up when a text field is focused), with a role of its own
      (ADR 37), since a program that may type into every other is among
      the most trusted there are. It is to be there on the lock screen
      and on the login screen too (stage 8), where there is no other way
      to type a secret without a keyboard, so it is started by those as
      well as in the session, and wears the theme in each. As the
      maintainer asked on 1 December 2026 ([review of the mocks](reviews/2026-12-01-the-mocks-and-the-components-proposal.md), findings 4 and 16): one
      program in all three, with the layout in use and every key of it,
      Shift that can be held or locked, signs, space and Enter; for whoever has no
      keyboard and uses a pointer, so worked by presses rather than keys,
      and later by a switch, for whoever can press only one.

More of them, asked for on 15 November 2026. Each is optional: a package
of its own, recommended by omorfos's and never needed by it, so that
leaving one out leaves nothing broken. Those marked standalone need
nothing of omorfos's session, and are packaged to install on any
desktop, as stage 8 has it for Files, the task manager and the image
viewer.

- [ ] **Calculator**, standalone: the sums the launcher works out, with
      a history of them to go back to, and a memory. The same code as the
      launcher's, `omorfos-sums`, so that a sum comes out the same in
      each (ADR 86): a function or a constant the calculator wants is
      added there, and so to the launcher too, and the launcher never
      depends on the calculator. The keyboard's
      calculator key (`XF86Calculator`) opens it where it is installed,
      and the launcher where it is not.
- [ ] **Player**, standalone: one program for a sound or a video, opened
      on a file, as QuickTime Player is on macOS, rather than a player of
      music and a player of video apart; what Files' quick look plays,
      opened whole. It plays what it is given and a queue of what was
      given with it, and keeps no library: a program that gathers music
      into albums and playlists is another thing, to be decided only if
      asked for. Decoding is the largest part and the most dangerous,
      as every file it opens is someone else's: it is done by a library
      decided with it (GStreamer, or FFmpeg), in a process of its own
      allowed nothing but to decode. Settings offers it as the player of
      music and of video, among the others installed.
- [ ] **Camera**, standalone: a picture or a video from a camera,
      mirrored as a mirror is while it is looked at, saved where the
      user's pictures and videos are. The camera through the portal and
      PipeWire, as any program asks for it, so that it works on any
      desktop, and so that the camera's being on is shown as it is for
      every program (`omorfos-recording`'s cameras).
- [ ] **Sound recorder**, standalone: the microphone recorded to a file,
      with a level to see it is heard, a list of what was recorded,
      played back in the player and renamed or thrown away. Through
      PipeWire and the portal, as the camera; the microphone's being on
      shown as for any program.
- [ ] **Markdown viewer**, standalone (asked on 15 November 2026): a
      Markdown file drawn as it reads, with its headings, lists, tables,
      quotes, code and pictures, drawn again as the file changes on disk,
      and its links opened by the program for their kind. How a Markdown
      file is read and drawn is made once, in a crate the viewer, Files'
      quick look and the text editor's preview share, so that a file looks
      the same in each, as `omorfos-sums` is shared (ADR 86). Every file it
      opens is someone else's: it is read by a parser of CommonMark that
      is widely used, `pulldown-cmark` the likely one, decided with it;
      what is HTML in it is shown as text, not run; and nothing is fetched
      from elsewhere, a picture on another machine shown as its link
      until it is clicked, so that opening a file tells no one it was
      opened. Settings offers it for `text/markdown`.
- [ ] **Text editor**, standalone, last of these: plain text, with undo
      and redo, find and replace, lines
      numbered, and a file that changed on disk said so; a Markdown file
      previewed beside it as it is typed, drawn as the Markdown viewer
      draws it. Programs as
      good exist (GNOME's Text Editor, Kate), and Settings chooses
      among them; it is built only if the toolkit decided on makes it
      small, and it never becomes an editor of code.

## 8. Reach and hardening

Ongoing, and taken between the stages above as much as after them.

Security:

- [x] The configuration, theme and IPC parsers fuzzed, beside the relay's
      reader: `configuration` and `ipc` in `fuzz/`, each run by CI as a
      job of its own on a change and for an hour each night, as
      `cargo-fuzz` needs a nightly toolchain and the gates build with the
      stable one.
- [x] Whether to read the built-in theme once, rather than at each load
      of the configuration: not. Measured, a load takes 0.72 ms, of which
      0.44 ms is the theme, mostly working out every part in every state
      rather than reading the stylesheet (85 µs); the compositor loads only
      at startup and as a file changes, and turns between day and night by
      blending themes it has. A cache would spare under half a millisecond
      an edit, and could not be bounded, as an accent may be any colour.
      The `configuration` fuzzer's thirty runs a second are the
      sanitizer's cost on that work, which a stylesheet given has to do
      anyway.
- [x] Sandboxed programs recognised and held to less
      (`security-context-v1`): done in stage 3.
- [ ] What a sandbox says its program is (the application's name) kept
      with the connection, for the portals to ask the user by, and
      carried by the relay in its `sandboxed` hand, which keeps only
      that the program is inside one (ADR 61, 3d).
- [ ] A safe way to write into a buffer a program shares, so that it
      need not be found through `/proc` (ADR 115): asked of Smithay on
      14 November 2026, as Smithay#2288 ([UPSTREAM.md](UPSTREAM.md)).
      Waits on: Smithay's answer.
- [ ] A safe way to hold a stream's buffer and to give one memory of the
      caller's own, so that `omorfos-pipewire` can go (ADR 41): offered
      to the PipeWire bindings on 15 November 2026, as pipewire-rs#124,
      in five changes, their maintainers asked how they would have the
      first shaped ([UPSTREAM.md](UPSTREAM.md)). Wanted soon. Waits on:
      their answer.
- [x] A review of everything a client can make the compositor allocate or
      wait for: done on 15 November 2026, by Mythos 5.2, and written up in
      [reviews/2026-11-15-what-a-client-can-cost.md](reviews/2026-11-15-what-a-client-can-cost.md), with how each finding was shown, what to change and the
      test to write first. What it found is below, in the order to take
      it; each is a change of its own, and none waits on another. What it
      did not look at is at its end.
- [x] The compositor waiting for ever on a pipe a program hands it
      ([finding 1](reviews/2026-11-15-what-a-client-can-cost.md#1-the-compositor-waits-for-ever-on-a-pipe-a-program-hands-it)),
      high: a program with the keyboard that asked for the compositor's
      own text on the clipboard through a pipe already full froze the
      session. What a program is handed is now written without waiting
      on it, by one type, `omorfos_ipc::handing::Handing`, for the
      compositor, the keeper of the clipboard and the screenshot tool,
      which had the same write (ADR 90): through a pipe of our own and
      `splice`, on a thread for each, sixteen at most, for half a minute
      at most.
- [x] A window said to be enormous ending the compositor
      ([finding 2](reviews/2026-11-15-what-a-client-can-cost.md#2-a-window-said-to-be-enormous-ends-the-compositor)),
      high: a titlebar as wide as a window said to be two thousand million
      units across was 224 GB to allocate, and the process was aborted.
      A frame is now at most 16384 units a side, held in the domain; a
      canvas has a most number of pixels; and what a program shows
      becomes what is drawn in one module, which leaves out a surface
      said to be larger and takes a window to be no larger (ADR 91).
- [ ] What fixing the first two showed and left open, each small and
      none a way to stop or end the session as far as was read:
      - reading a paste is written twice, in the launcher and in the
        keeper, each bounded its own way: one reader, beside `Handing`
        in `omorfos-ipc`, for both
        ([finding 1](reviews/2026-11-15-what-a-client-can-cost.md#1-the-compositor-waits-for-ever-on-a-pipe-a-program-hands-it));
      - where a surface is, which its program says as it says how large,
        was thought to be added to in whole numbers that wrap: read
        through, it is not, as Smithay's points saturate and the
        compositor takes a program's positions only through them;
        tested at the ends of the numbers;
      - every window costs a titlebar painted as wide as its frame, and
        nothing held a program to a number of windows: now a program
        has at most 256 at once, one past them never configured (ADR 91).
- [x] Any program taking the keyboard with a serial it made up
      ([finding 3](reviews/2026-11-15-what-a-client-can-cost.md#3-any-program-can-take-the-keyboard-with-a-serial-it-made-up)),
      medium: an activation token was honoured for having a serial, not
      for having one the compositor gave. Now the last key or button
      pressed has to have gone to the program that made the token, and
      its serial be that press's or one since (ADR 36); and at most 32
      tokens are kept, none longer than a minute. That last was so only
      as another token was made: on a quiet desktop, one kept from a
      click was good for hours, as the security review of #396 found.
      Now each is good for a minute where it is used, by the real clock
      and by the compositor's, which the tests move, its stamp by that
      clock taken as the turn it was made in ends, so that a quiet
      desktop does not make it old at once; a window activated before it
      opens is asked for only if it opens while the token is still good,
      one kept for each window, the last it was activated with (#397). The real clock's check is shown by a unit test on a token
      made a minute before, as no test of a session can move that clock.
- [x] Descriptors running out, in the compositor and in the relay
      ([finding 4](reviews/2026-11-15-what-a-client-can-cost.md#4-descriptors-run-out-in-the-compositor-and-in-the-relay)):
      shown worse than written, as a program connecting with none left
      ended the compositor. A socket that cannot be accepted from is now
      listened to again a moment later, in the compositor, its IPC server
      and the relay; the three programs raise their limit to the hard one
      (ADR 93); and the relay holds a program to 4096 descriptors.
- [ ] What fixing descriptors left open: the compositor holds no program
      that connects without the relay to a most number of descriptors.
      The descriptors are Smithay's, kept for pools and buffers, with no
      one place in the compositor to count them; asked of Smithay in
      `docs/UPSTREAM.md`, as what is added to an object was. In a
      session under the holder with a relay that works, every program
      comes through the relay and is held to 4096 (ADR 61).
- [x] What is added to an object kept without end
      ([finding 5](reviews/2026-11-15-what-a-client-can-cost.md#5-what-is-added-to-an-object-is-kept-without-end)),
      medium: the relay now ends a program that adds more than 4096 to
      one object. The same is to be asked of Smithay, for a compositor
      with no relay (`docs/UPSTREAM.md`).
- [x] Each kind a program offers costing the X server an atom and the
      compositor a wait
      ([finding 6](reviews/2026-11-15-what-a-client-can-cost.md#6-each-kind-a-program-offers-costs-the-x-server-an-atom-and-the-compositor-a-wait)),
      medium: at most 32 kinds, each written as a kind is, are now handed
      on to programs written for X11; the wait itself is to be asked of
      Smithay (`docs/UPSTREAM.md`).
- [x] What was refused remembered without end, by a name the program chose
      ([finding 7](reviews/2026-11-15-what-a-client-can-cost.md#7-what-was-refused-is-remembered-without-end-by-a-name-the-program-chose)),
      low to medium: at most 64 remembered now, and a name shown without
      control characters.
- [x] A program refused is told of once for each connection, not each
      name it gives itself, so that one renaming itself as it asks again
      is not told of up to 64 times (finding 7): each connection notes
      what it was refused, and the user hears of each once for it.
- [x] Every notification of idleness set again at every key and every move
      ([finding 8](reviews/2026-11-15-what-a-client-can-cost.md#8-every-notification-of-idleness-is-set-again-at-every-key-and-every-move)),
      low to medium: a program is held to 16 at once.
- [ ] Coverage that falls short on a host run at full parallelism, seen
      on 16 November 2026 in `omorfos-pipewire` and the portal, a line
      each, in runs with all 32 threads and not with 8; and in the relay's
      `link.rs`, which was a shortfall of another kind (one build's copy of
      a function not covering what another's did, `docs/TESTING.md`,
      "Covered by one build") and is fixed. The two that come with load
      are to be found: each a path reached only when threads run in a
      certain order.
- [x] Gates for a repository of many programs: a commit of documents, or
      of a program nothing else uses, ran every test before it was made
      and the coverage gate before it was pushed. Now `commit` runs the
      tests of each crate a change can reach, from Cargo's graph, and
      `commits` passes one that reaches none as the commit before it; the
      coverage gate is not narrowed, as only a run of everything shows a
      line of one crate left unreached by a change to another
      ([ADR 94](adr/0094-the-commit-tier-tests-what-a-change-can-reach.md)).
- [ ] The coverage gate narrowed soundly, once the compositor's tests are
      no longer most of a run: each test binary's profile kept from run to
      run, keyed by its build and the files it reads, and only those built
      anew run again (ADR 94, "Alternatives").
- [x] A push in one coverage run: the gate ran on every commit not yet
      pushed, five minutes each, and twice on the last where there was a
      graphics card. Now it runs once, on the last commit, as CI runs it;
      each other passes `commit`, written down as it is made; the tests
      that need a card run without the gate; and `push` runs in a
      worktree of its own, so that work goes on while it runs
      ([ADR 96](adr/0096-the-coverage-gate-is-the-last-commits.md)).
- [ ] The tests quicker: the dependencies of a test build optimised,
      as the tests that draw spend their time in tiny-skia, unoptimised;
      the three tests that run for over a minute (the panel's clock, the
      notifications that slide up, the launcher's icons) found out, as
      each turns a clock that should cost nothing; and `cargo-nextest`
      tried, which runs each test in a process of its own, so that one
      that starts a program no longer lends it every other's descriptors.
- [x] A review, for security, of what the review of 15 November did not
      look at: done on 16 November 2026, and written up in
      [reviews/2026-11-16-what-the-first-review-did-not-look-at.md](reviews/2026-11-16-what-the-first-review-did-not-look-at.md).
      What it found is below, with what the review of the whole tree
      found, in the order to take it.
- [x] A review of the whole tree in every dimension: done on 16 November
      2026, and written up in [reviews/2026-11-16-the-whole-tree.md](reviews/2026-11-16-the-whole-tree.md).
- [x] High: any program takes the keyboard from the window typed in,
      with a pop-up grabbed with a serial it made up
      ([finding 1](reviews/2026-11-16-the-whole-tree.md#1-any-program-can-take-the-keyboard-from-the-window-being-typed-in-with-a-pop-up)):
      a menu grabs only with a press that went to its program, as
      activation is asked for; any other is closed at once.
- [x] High: a program that makes a sandbox stops the relay, and every
      program, for good
      ([finding 1 of what was not looked at](reviews/2026-11-16-what-the-first-review-did-not-look-at.md#1-a-program-that-makes-a-sandbox-can-stop-the-relay-for-good)):
      each sandbox is listened on by a thread of its own. Smithay's
      listener, which a compositor without the relay still uses, is in
      `UPSTREAM.md`.
- [x] A program inside a sandbox that makes another is ended, as the
      compositor would: the relay answers for every link, and the
      compositor cannot refuse a bind it does not see in time.
- [x] High: every other program stops for half a second whenever the
      compositor sends one away
      ([finding 2](reviews/2026-11-16-the-whole-tree.md#2-whenever-the-compositor-sends-one-program-away-every-other-stops-for-half-a-second)):
      the program is kept aside for the half second, and decided on in a
      later turn.
- [x] Medium: a window's `app_id` opened as a file on the compositor's
      thread
      ([finding 3](reviews/2026-11-16-the-whole-tree.md#3-a-windows-name-for-its-program-is-opened-as-a-file-on-the-compositors-thread)):
      an `app_id` with a `/` is looked up as no icon, and a picture is
      opened without waiting and read only if it is a plain file.
- [x] Medium: a program written for X11 ends programs written for
      Wayland through the clipboard's kinds
      ([finding 4](reviews/2026-11-16-the-whole-tree.md#4-a-program-written-for-x11-can-end-every-program-written-for-wayland-that-is-given-the-keyboard)):
      the kinds are held to the same few, each written as a kind is,
      both ways.
- [x] Medium: any program on the bus puts up the portal's sealed prompt
      under any name
      ([finding 2 of what was not looked at](reviews/2026-11-16-what-the-first-review-did-not-look-at.md#2-any-program-on-the-session-bus-can-put-up-the-portals-sealed-prompt-under-any-name)):
      only the portal is answered what asks the user; sessions are held
      to 64 and forgotten when the portal starts anew; an application is
      named only by an identifier.
- [x] Medium: a program has the one that holds the clipboard let go of
      by the relay
      ([finding 3 of what was not looked at](reviews/2026-11-16-what-the-first-review-did-not-look-at.md#3-another-program-can-have-the-program-that-holds-the-clipboard-let-go-of-by-the-relay)):
      towards a program, the relay stops reading short of the most
      descriptors kept, as it does short of the most bytes.
- [x] Medium: a thread that cannot be started ends the program, the
      compositor among them
      ([finding 6](reviews/2026-11-16-the-whole-tree.md#6-a-thread-that-cannot-be-started-ends-the-program-the-compositor-among-them)):
      every thread is started by `omorfos_ipc::threads::start`, and the
      lint refuses `std::thread::spawn` outside the tests (ADR 95).
- [ ] X's resources set one change at a time: the compositor's thread
      reads, changes and writes `RESOURCE_MANAGER` without a lock, so two
      changes of scale in quick succession can leave the older (the rest
      of
      [finding 6](reviews/2026-11-16-the-whole-tree.md#6-a-thread-that-cannot-be-started-ends-the-program-the-compositor-among-them)).
      It no longer waits on the X server without bound: it gives up after
      ten seconds ([ADR 140](adr/0140-ten-seconds-for-an-x-server.md),
      #349), so a newer change may now give up while an older one is
      set.
- [x] Medium: any program written for X11 could make the compositor end
      by making the X server's resources (`RESOURCE_MANAGER`) as long as
      it liked, as they were read whole and copied several times over at
      the next change of scale (seen by the security reviewer of the
      change for #349, 14 December 2026, not written up): no more than
      64 KiB of them is read, and longer ones are left as they are; of
      another kind than text, they are written over, as before.
- [ ] Low: what other programs put in X's resources is read as UTF-8 and
      written back so, so Latin-1, which X's text is, is changed, and
      grows as it is; resources just short of 64 KiB can so grow past it,
      and are then never changed again (seen by the security reviewer of
      the change for #349, 14 December 2026). Kept as bytes, as was tried,
      a blank line after a line continued by `\` was dropped and the two
      resources joined (shown with libX11): to be split keeping each
      line's end (`split_inclusive`), with a test of a blank line after a
      continued one and of a last line with no end.
- [x] Medium: the lock not waited for at sleep after one failed hold
      ([finding 8](reviews/2026-11-16-the-whole-tree.md#8-after-one-failed-hold-on-sleep-at-waking-the-lock-is-never-waited-for-again)):
      a hold that fails at waking ends the watcher, as one at the start
      does, and the compositor starts it again.
- [x] Medium: a configuration broken at a restart put aside for the
      defaults
      ([finding 7](reviews/2026-11-16-the-whole-tree.md#7-a-configuration-broken-when-the-compositor-starts-again-is-put-aside-for-the-defaults-not-the-last-that-loaded)):
      the compositor keeps a copy of each file that loads in
      `$XDG_RUNTIME_DIR/omorfos/last-good/` and starts from it (ADR 3).
- [x] The parts of the session started again (ADR 28) start from what
      the compositor keeps of the configuration too, and so do the portal,
      the clipboard's keeper and the password box; they read the copies
      and leave the keeping to the compositor.
- [ ] Medium: a buffer of the card not finished holds up drawing; with a
      card
      ([finding 4 of what was not looked at](reviews/2026-11-16-what-the-first-review-did-not-look-at.md#4-a-programs-buffer-of-the-graphics-card-that-is-not-finished-holds-up-drawing)).
- [x] Medium: on a card, an idle session wakes at the screen's rate
      ([finding 5](reviews/2026-11-16-the-whole-tree.md#5-on-a-graphics-card-a-session-with-nothing-changing-wakes-at-the-screens-rate-for-good)):
      the backend says a frame has gone, where none was drawn, only
      while something on that screen waits to be told
      (`Compositor::awaits_frame`), which looks at just what is told.
      Counted by hand on a laptop's own screen at 60 Hz, with nothing
      moving: one and two waits for something to happen in ten seconds
      (`perf stat -e syscalls:sys_enter_epoll_wait`), where there were
      600 and more.
- [x] The tests that need a card run on vgem, the virtual card built into
      WSL2's kernel. The gates pick its primary node and ask llvmpipe to
      draw on it (#370, #371, `docs/TESTING.md`). The portal opens the
      node the compositor names, primary or not.
- [x] The test of a shared window that grows and shrinks back reaches
      what lets go of a picture whose memory PipeWire takes away
      (`xdg-desktop-portal-omorfos/src/lib.rs`, `sharing.feed.abandon`,
      and what gives back a buffer still held in `omorfos-pipewire`) only
      while the portal is quick enough to have asked for the picture
      before the window changes size: in the slower build the coverage
      gate measures, a portal that did a little more as it was asked how
      the desktop looks missed it, each time. The picture is to be held
      by the test, not by timing, so that the gate cannot pass or fail by
      chance. It now waits until the compositor has the portal's request
      for a picture (`Compositor::pictures_asked`) before the window
      changes size, where it waited 200 ms. With the portal made 400 ms
      slower after each picture, the old test passed without reaching
      it; the new reaches it at each change of size.
- [x] The test of a shared screen changing size waits for the viewer to
      agree the size and the portal to ask for a picture. It then draws
      once, leaving the ten seconds for the stream even on a slow
      software renderer (#386).
- [ ] In CI too: a job that boots the generic kernel of Ubuntu 26.04
      under virtme-ng, as drmkit does, as the runners' Azure kernels have
      neither vgem nor vkms, with `libgl1-mesa-dri` and `libegl-mesa0`
      installed. Then `gpu.rs` is the first file to come off ADR 2's
      list; `shader.rs` and `card.rs` need their errors made reachable
      first. The hardware backend, on vkms, comes after.
- [x] Medium: the keyboard's row of a menu unseen in the light scheme
      ([finding 9](reviews/2026-11-16-the-whole-tree.md#9-in-the-light-scheme-which-row-of-a-menu-the-keyboard-is-on-cannot-be-seen)):
      the row the keyboard is on is `menu-item:focus`, the accent with
      `--on-accent`; `:hover` is the pointer's.
- [x] Medium: the screenshot's help and a program that cannot start said
      in English only
      ([finding 13](reviews/2026-11-16-the-whole-tree.md#13-two-things-the-user-is-told-come-only-in-english)):
      both are messages, and a program that is not installed is said to
      be, with what to do.
- [ ] The names of the screenshots' folder and files, and the portal's
      prompts and lines of help, in the user's language: still English,
      as the rest of finding 13 found.
- [x] Medium: the manual pages say restarting closes the windows
      ([finding 14](reviews/2026-11-16-the-whole-tree.md#14-the-manual-pages-and-the-schemas-say-that-starting-the-compositor-again-closes-the-windows)).
- [x] Medium: the test of the most windows reaches only those waiting
      ([finding 15](reviews/2026-11-16-the-whole-tree.md#15-a-program-can-map-any-number-of-windows-if-the-count-of-those-shown-were-lost-and-no-test-would-know)).
- [x] Medium: the IPC state built every turn
      ([finding 10](reviews/2026-11-16-the-whole-tree.md#10-every-turn-builds-what-is-told-to-ipc-peers-and-copies-it-though-none-listens)).
- [x] Medium: every window looked up again for the relay every turn
      ([finding 11](reviews/2026-11-16-the-whole-tree.md#11-under-the-relay-every-turn-looks-every-window-up-again-and-every-move-of-the-pointer-is-sent)).
- [x] Medium: the relay allocating for every message
      ([finding 12](reviews/2026-11-16-the-whole-tree.md#12-the-relay-allocates-for-every-message-it-passes)):
      a frame costs 9 allocations where it cost 21, and a step with
      nothing to pass one, what is polled. What is left is what is kept
      of each frame, made anew each time; the message it replaces could
      be written over instead.
- [x] Medium: putting a picture on a scaled surface written fifteen
      times
      ([finding 16](reviews/2026-11-16-the-whole-tree.md#16-putting-a-picture-on-a-scaled-surface-is-written-fifteen-times)):
      `Scale::from_numerator`, and `omorfos_shell::sheet::Sheet` for
      every surface that shows one picture at a time. The picker's
      surfaces, the portal's loupe and the wallpaper's fade are left as
      they are: they keep pictures to show again, take one off by
      attaching none, or wait for the commit of the surface under them.
      Each program still takes its scale's events itself.
- [x] Low to medium: one program takes every sandbox's place
      ([finding 5 of what was not looked at](reviews/2026-11-16-what-the-first-review-did-not-look-at.md#5-one-program-can-take-every-place-the-relay-keeps-for-sandboxes)):
      a program has at most 4 listened on, and one in a sandbox is let
      go if it makes one, as it was.
- [x] Low to medium: words of a program's own in the notice for every
      key
      ([finding 18](reviews/2026-11-16-the-whole-tree.md#18-a-program-can-put-words-of-its-own-in-the-compositors-notices-by-asking-for-every-key)):
      told once for each connection, the program named by its process as
      a refusal names it, not by its window's app id (#282).
- [x] Low to medium: the selector of tests not tested before a push
      ([finding 26](reviews/2026-11-16-the-whole-tree.md#26-the-selector-of-tests-is-not-tested-before-a-push)).
- [x] Low: an X11 window that says it is another program
      ([finding 19](reviews/2026-11-16-the-whole-tree.md#19-a-window-written-for-x11-can-say-it-is-another-program-and-be-activated-in-its-place)):
      a window is activated as the first of a process omorfos started by
      the process the X server says it is (X-Resource), not by its
      `_NET_WM_PID` (#281). The menus of a program with a private window
      are still known by `_NET_WM_PID` as pictures are drawn, where a
      question to the X server for each would cost a round trip a frame.
- [x] Low: the lock screen's clock after sleep
      ([finding 20](reviews/2026-11-16-the-whole-tree.md#20-the-lock-screen-shows-the-time-the-machine-went-to-sleep-for-up-to-a-minute-after-it-wakes)):
      it reads the time again when the clock on the wall comes to the
      next minute or is set, as after a sleep, by `omorfos_config::Alarm`,
      the timer the configuration's watcher wakes by (#283). What the
      screen showed as it went to sleep, shown again on waking before
      the lock screen has drawn, is covered with black before the
      machine sleeps (#289, ADR 127). Not yet: a
      change of the time zone alone, which sets no clock; and the panel's
      clock, which waits for its minute as the lock screen did.
- [x] Low: the relay takes a version not offered
      ([finding 21](reviews/2026-11-16-the-whole-tree.md#21-the-relay-takes-a-bind-at-a-version-the-compositor-does-not-offer)):
      a bind and a global told are bounded by the version
      `omorfos_ipc::protocols::OFFERED` lists, `known::offered` (#279).
- [x] Low: a drag below a window's least
      ([finding 22](reviews/2026-11-16-the-whole-tree.md#22-dragging-a-windows-edge-takes-it-below-what-its-program-says-is-its-least)):
      a frame is dragged, or resized by the keyboard, no smaller than the
      largest least its windows say with what decorates it round them, as
      well as the small window it was bounded by (#285). The bound is
      still the adapter's, and takes the largest least of a frame's tabs
      as the domain's `Group::least` does for a tile: the domain could
      resize a frame by its edges itself, bounded by one reckoning.
- [x] Low: the relay's records and the roles' byte
      ([finding 23](reviews/2026-11-16-the-whole-tree.md#23-what-the-relay-hands-the-compositor-is-mostly-written-only-in-the-code-and-a-roles-bit-can-be-taken-for-the-users)):
      the byte is laid out in `omorfos_ipc::relay::roles`, `Roles::ALL`
      is the roles alone, without the user's bit, and every record is in
      `docs/IPC.md` (#280).
- [ ] Low: four components reach the domain
      ([finding 24](reviews/2026-11-16-the-whole-tree.md#24-the-architecture-says-no-component-reaches-the-domain-and-four-do)).
- [x] Low: the password box drops a failed drawing
      ([finding 25](reviews/2026-11-16-the-whole-tree.md#25-the-password-box-drops-a-drawing-that-failed)):
      `Desk::turn` passes it up, as the portal's does, and the agent ends
      saying why, to be started again (#284).
- [ ] Low: tests that pass with less than they say
      ([finding 27](reviews/2026-11-16-the-whole-tree.md#27-tests-that-would-pass-with-less-than-they-say)).
- [ ] Low: smaller things the user meets
      ([finding 28](reviews/2026-11-16-the-whole-tree.md#28-smaller-things-the-user-meets)).
- [ ] Low: documents no longer so
      ([finding 29](reviews/2026-11-16-the-whole-tree.md#29-documents-that-say-what-is-no-longer-so)).
- [ ] Low: smaller things written more than once
      ([finding 17](reviews/2026-11-16-the-whole-tree.md#17-smaller-things-written-more-than-once)).
- [ ] Low: every window placed again each turn
      ([finding 30](reviews/2026-11-16-the-whole-tree.md#30-every-window-is-placed-in-smithays-space-again-on-every-turn)):
      the windows are mapped into the space again only when it does not
      hold them as shown (0991b79c). Left (#288): with tiles shown, the
      lines between them are collected each turn, twice, by
      `Desktop::lines`, which makes a list, and `cut` under it another;
      a quiet turn with two windows tiled made 30 allocations on
      1 December 2026, where two floating made 21. The lines to be kept
      with the layout, and a quiet test with tiles to hold the count.
- [ ] Low: smaller things in the helpers and services
      ([finding 6 of what was not looked at](reviews/2026-11-16-what-the-first-review-did-not-look-at.md#6-smaller-things)).
- [x] Whether a program in a sandbox is told when the user is away at all
      (finding 8): decided on 16 November 2026, it is, as chat programs
      set their users away, but no sooner than after a minute, so that it
      cannot learn when each key is typed (ADR 37).
- [x] Smaller things the review found
      ([finding 9](reviews/2026-11-15-what-a-client-can-cost.md#9-smaller-things)), low, all fixed: the icons of applications
      looked up never forgotten; titles and identifiers as long as they
      came; a peer of the IPC socket read from for as long as it writes;
      and what a notification's picture, named by its path, has the
      decoder read, which was any file a drawing names, `/dev/zero`
      among them, and is now none.
- [x] What the review did not look at, each a review of its own: the relay
      beyond what it keeps, the portal and the services on D-Bus, buffers
      of the graphics card, the hardware backend and what a graphics
      card's renderer does with what it is handed, and the helpers that
      check a secret.

The review of 19 November 2026, of the whole tree after the redesign of
windows, by eight reviewers at once, is written up in
[reviews/2026-11-19-after-the-redesign-of-windows.md](reviews/2026-11-19-after-the-redesign-of-windows.md).
What was fixed the same day is ticked. The rest is in the order agreed with
the maintainer that day, weighed against what else was open here: what
is unsafe first, then what glass costs, then screens remembered and
scaled (stage 3), then what closes stage 4, then stage 5; the first
release waits, there being no hurry for it.

Fixed with the review:

- [x] Medium: any program on the bus said what the bus says
      ([finding 1](reviews/2026-11-19-after-the-redesign-of-windows.md#1-any-program-on-the-bus-could-say-what-the-bus-says-and-so-become-the-portal-let-go-what-others-hold-or-end-the-portal-and-the-agent-that-asks-for-passwords)):
      the portal and the agent that asks for passwords believe only the
      bus that a name has changed hands or gone.
- [x] Medium: glass of two blurs made the screen draw for ever
      ([finding 2](reviews/2026-11-19-after-the-redesign-of-windows.md#2-a-window-that-asked-for-blur-behind-it-beside-glass-of-another-blur-made-the-screen-draw-for-ever)):
      the desktop is kept blurred once for each amount of blur.
- [x] Low: the wash under a dragged window faint twice
      ([finding 10](reviews/2026-11-19-after-the-redesign-of-windows.md#10-the-wash-that-shows-where-a-dragged-window-would-land-was-made-faint-twice)):
      made faint once. Its colour is left for the review of the defaults.
- [x] Low: two tests that failed by the order of things, and one that
      pressed beside where the button was (findings 14 and 15)
      ([finding 14](reviews/2026-11-19-after-the-redesign-of-windows.md#14-two-tests-failed-by-the-order-of-things-not-by-the-code)).

First, what is unsafe or gives away what is private:

- [x] Medium: a program that copies in very many kinds ends each program
      next given the keyboard, and the keeper of the clipboard
      ([finding 3](reviews/2026-11-19-after-the-redesign-of-windows.md#3-a-program-that-copies-in-very-many-kinds-ends-each-program-next-given-the-keyboard-and-the-keeper-of-the-clipboard)):
      the relay ends a program that offers more than 256 kinds from one
      source, or one longer than 255 bytes. Without the relay the
      compositor takes what is offered so off the clipboard before
      another program has the keyboard, kinds named after it was copied
      among them, which a test showed get past a count made as it is;
      the keeper of the clipboard, and a program dragged over, wait on
      Smithay there (`UPSTREAM.md`).
- [x] Medium: a portal started again leaves every screen it was sharing
      still shared
      ([finding 5](reviews/2026-11-19-after-the-redesign-of-windows.md#5-a-portal-started-again-leaves-every-screen-it-was-sharing-still-shared-with-nothing-left-that-can-end-it)):
      when the portal's name changes hands or goes, the backend is told,
      and takes down the question or picker the one before put up, as
      withdrawn, and ends every share of its sessions.
- [x] High, as shown: a private window to be blurred shows sharp
      what it draws outside its frame
      ([finding 12](reviews/2026-11-19-after-the-redesign-of-windows.md#12-a-private-window-that-is-to-be-blurred-shows-sharp-in-pictures-of-the-screen-whatever-it-draws-outside-its-frame)):
      a part of its own beyond its frame was in pictures sharp; in a
      picture, what it draws is cut to its frame where the frame does not
      cut it already, as the frame lands once stretched to a new size. A
      review of the fix found three more ways past the glass, each shown
      and closed: the picture it had before, fading after a new size, is
      left out, being noted as the screen has it; the glass grows with the
      window as it comes in, should the theme have it come in larger; and
      the glass over its picture made small reaches a pixel further, to
      the last that picture is drawn to. Stage 3's known gaps in a blurred
      private window remain.
- [x] Medium: the relay's limits hold a connection, not a program, and
      connections are not counted
      ([finding 4](reviews/2026-11-19-after-the-redesign-of-windows.md#4-what-the-relay-holds-a-program-to-it-holds-each-connection-to-and-connections-are-not-counted)):
      with "one program takes every sandbox's place" above, as one change.
      A program, known by its process, or by its sandbox if it is in one,
      is let in on at most 32 connections, and held to 4096 descriptors
      over all of them; what is added to objects stays each
      connection's, so bounded 32 times over (ADR 93). Left: a program
      outside a sandbox that starts processes is held to as much in
      each, and whether an honest program's descriptor is lost while the
      relay has none left is yet to be shown.
- [x] Low: part of a notice in English in the code
      ([finding 21](reviews/2026-11-19-after-the-redesign-of-windows.md#21-part-of-a-notice-the-user-reads-is-english-written-in-the-code)): why glass is solid, and a keyboard layout that cannot be had,
      are said in messages.
- [x] Low: "About"'s one button not pressed from the keyboard
      ([finding 22](reviews/2026-11-19-after-the-redesign-of-windows.md#22-about-has-the-keyboard-and-its-one-button-cannot-be-pressed-with-it)): Enter presses Copy, and the guide says so.
- [x] Low: a titlebar over a fullscreen window said to be square
      ([finding 23](reviews/2026-11-19-after-the-redesign-of-windows.md#23-a-titlebar-over-a-fullscreen-window-is-said-to-be-square-and-only-its-bottom-is)): it is square at the top as at the bottom, its glass with it.

Then what glass costs. Measured first, as stage 4's item says, with a
build that has the fix to finding 2, and each of these taken as the
numbers say:

- [x] Medium: glass made and blurred again on every drawing while a screen
      with a private window on it is recorded
      ([finding 6](reviews/2026-11-19-after-the-redesign-of-windows.md#6-while-a-screen-is-recorded-with-a-private-window-on-it-glass-is-made-and-blurred-again-on-every-drawing)):
      a picture of the screen keeps its glass apart from the screen's
      while a private window is shown, and shares it, blurring once for
      both, while none is. Left: a private window seen only in the
      overview's pictures of another workspace does not count, and the
      glass there is blurred for each while it is recorded.
- [x] Low, medium if measured so: every sheet of glass looks at everything
      under it on every drawing
      ([finding 13](reviews/2026-11-19-after-the-redesign-of-windows.md#13-every-sheet-of-glass-looks-at-everything-under-it-on-every-drawing-changed-or-not)):
      measured at 0.7 ms a frame with twelve covered sheets on a UHD 620
      (ADR 33). Each sheet keeps what was under it, element by element,
      and its tracker is not run, nor its framebuffer made, until that
      changes; what glass adds to a quiet turn grows no faster than the
      windows.
- [x] Medium: a sheet of glass with a window behind it has every texture
      made anew on each frame its size changes
      ([finding 7](reviews/2026-11-19-after-the-redesign-of-windows.md#7-a-sheet-of-glass-with-a-window-behind-it-has-every-texture-made-anew-on-each-frame-its-size-changes)):
      measured as more than a third of frames on a drag, and no time of
      a frame's (ADR 33). What is drawn behind glass is as large as it
      needs rounded up to steps of 64 pixels, and moved within the screen
      rather than cut by it, so a menu coming in makes its picture once
      in ten frames where it made eight, and a titlebar dragged along the
      screen's edge keeps its own.
- [ ] Low: what is written more than once in the compositor's drawing,
      which is the same code
      ([finding 26](reviews/2026-11-19-after-the-redesign-of-windows.md#26-what-is-written-more-than-once-in-the-compositors-drawing)):
      what of it is not drawing goes with stage 9's "made once". An area
      turned into pixels by hand is `View::pixels` in each place now; the
      rest is left.

Then, after screens remembered and scaled (stage 3), with what is left
of the redesign of windows and the review of the defaults (stage 4):

- [ ] Medium: the welcome card, the bar's popovers and a component's
      tooltips see-through with nothing blurred behind them, and
      `reduce_transparency` not making them solid
      ([finding 8](reviews/2026-11-19-after-the-redesign-of-windows.md#8-the-welcome-card-the-bars-popovers-and-a-components-tooltips-are-see-through-with-nothing-blurred-behind-them-and-reduce_transparency-does-not-make-them-solid)).
- [ ] Medium: a titlebar's buttons barely seen in the light scheme, and
      without focus in either scheme
      ([finding 9](reviews/2026-11-19-after-the-redesign-of-windows.md#9-in-the-light-scheme-two-of-a-titlebars-three-buttons-can-barely-be-seen-and-without-focus-none-can-in-either-scheme)):
      whether by a stronger rim or deeper fills is decided with the
      defaults, as is whether `--glass-thin` stays.
- [x] Low: who draws a titlebar said by one layer and done by another
      ([finding 11](reviews/2026-11-19-after-the-redesign-of-windows.md#11-a-program-is-told-who-draws-its-titlebar-by-one-layer-and-framed-or-not-by-another-under-a-rule-or-when-it-asks-late-the-two-disagree)):
      what a program is told is decided once, as the desktop has it: by a
      rule before its window is shown, and by its frame once it is.

Known gaps, each taken when the code beside it is touched:

- [x] Low: four more tests that say less than their names
      ([finding 16](reviews/2026-11-19-after-the-redesign-of-windows.md#16-four-more-tests-say-less-than-their-names)):
      the hairline is compared by channel with no shadow under it; the
      question after a withdrawn picture is asked until it goes up; what
      the service says is waited for ten seconds at most, and every
      setting counted from the list of them; and the question refused
      while another is up is joined, and seen to have failed for that.
- [x] Low: the portal's backend can wait for ever as it starts
      ([finding 17](reviews/2026-11-19-after-the-redesign-of-windows.md#17-the-portals-backend-can-wait-for-ever-as-it-starts-holding-its-name-on-a-busy-bus)):
      the bus may hold a thousand messages for the portal before it reads
      them, and what it asks as it starts is waited for ten seconds at
      most, so that the worst is a start that fails and is made again.
- [ ] Low: what a starting portal says may not reach programs when it
      takes its name from a copy still running; to be seen with a real
      toolkit, which no test can show
      ([finding 18](reviews/2026-11-19-after-the-redesign-of-windows.md#18-what-a-starting-portal-says-of-every-setting-may-not-reach-programs-when-it-takes-its-name-from-a-copy-still-running)).
- [x] Low: "what last loaded" read from the disk a second time
      ([finding 19](reviews/2026-11-19-after-the-redesign-of-windows.md#19-the-copy-kept-as-what-last-loaded-is-read-from-the-disk-a-second-time)):
      what is kept is the text that was parsed, not the file read again.
- [x] Low: a sandbox whose socket is not one
      ([finding 20](reviews/2026-11-19-after-the-redesign-of-windows.md#20-a-sandbox-whose-socket-is-not-one-has-every-program-let-in-late-and-the-log-say-descriptors-ran-out)):
      its thread listens no more on an error that is not one of running
      out, and the relay is neither paused nor told of it.
- [x] Low: the side and order of a titlebar's buttons said three times
      ([finding 24](reviews/2026-11-19-after-the-redesign-of-windows.md#24-the-side-and-order-of-a-titlebars-buttons-are-said-three-times)):
      the buttons are drawn in the domain's order, `Button::ALL`, and a test
      holds what programs are told to it.
- [ ] Low: the gates' quick checks listed four times, and `uncovered`
      blind to failed tests
      ([finding 25](reviews/2026-11-19-after-the-redesign-of-windows.md#25-the-gates-quick-checks-are-listed-four-times-and-have-drifted-uncovered-by-itself-cannot-see-that-tests-failed)).
- [ ] Low: documents and comments no longer so, what was more than a line
      ([finding 27](reviews/2026-11-19-after-the-redesign-of-windows.md#27-documents-and-comments-that-said-what-is-no-longer-so)):
      ACCESSIBILITY.md's four passages, `Part::ButtonClose`'s doc, the
      `all` tier in TESTING.md, ADR 94 on `scripts` and ADR 99 on how an
      entry is checked are put right. Left: `--glass-thin` and the bar's
      dim text, to decide; DESIGN.md's "Following the sun" and "over any
      wallpaper"; and TESTING.md's times, to be measured where the gates
      are run.

The review of pull requests 44 to 48, of 20 November 2026, found in
`main`:

- [x] High: any program written for X11 ends the compositor at will
      ([finding 1](reviews/2026-11-20-pull-requests-44-to-48.md#1-any-program-written-for-x11-can-end-the-compositor-at-will)):
      it closes the window manager's connection (`KillClient`), and the
      next commit of a surface the X server named asks for a manager that
      is gone. The manager let go of is kept, and Smithay is answered by
      its id; an X server that loses its manager is ended, and started
      again as one that stops is.
- [x] An X server ended so, with nothing to say after, was never let go
      of (#347): its connection, cut, was closed only once some client
      next said something, so it kept its number and none was started in
      its place, and a session ended meanwhile cut it again and aborted
      in Smithay. The session now lets go of it by name in the turn it is
      cut (`docs/UPSTREAM.md`, under wayland-rs). The test that would show
      it, holding the X server stopped, needs a runner that runs a test
      as a process of its own, as where the fault is it would wait for
      good or end the whole run; that runner was planned with #321 and
      not built, as no wait for good has been seen since 4 December.
- [x] The tests of programs written for X11 failed, with no X server,
      where several runs shared a machine (#321): an X server told no
      number takes one of 33, and runs side by side used them up. Each
      test now gives its X server a number of its own, from 1000, held by
      a lock on a file in `/tmp`, and one with no X server fails saying
      so. The hang that once held a run for hours was WSL's driver, kept
      off since 4 December; bounding every wait on an X server that stops
      answering, which no run has shown since, was weighed and left for the
      tests; the compositor's own waits are #349's, below.
- [ ] Low, from before #347, seen by its security review: an X server
      that does not read is cut by wayland-backend itself once 1 MiB is
      kept for it (`KEPT_FOR_A_PROGRAM`), and that cut is let go of only
      once some client speaks, as #347's was. Until then `disconnected`
      cutting it again, or the `XWayland` dropped with the session, tells
      Smithay a second time, which aborts in its `take().unwrap()`
      (`docs/UPSTREAM.md`, "Xwayland's connection cut twice ends the
      compositor"). In omorfos: `disconnected` notes that the X server is
      to be cut rather than cutting it, and `let_go_of_cut` reads it by
      name, cuts it only where it is not cut already, and reads it again;
      the same before the X server is dropped. Shown by a test that holds
      the X server stopped, moves the pointer over its window some 37,000
      turns, so that 1 MiB is kept, and ends the session in a child
      process, which must exit with 0. wayland-backend cutting a client
      twice in one send, in `send_delete_id`, is upstream's alone.
- [ ] Low, seen in passing with #347: Smithay waits for an X server that
      has stopped on a thread it starts with `std::thread::spawn`
      (`XWaylandClientData::disconnected`), which panics where no thread
      can be started (ADR 95), so the compositor ends where its X server
      alone has (`docs/UPSTREAM.md`, "What Xwayland's process is waited
      on with may not start"). To be raised upstream.
- [x] The compositor waits without bound on an X server that stops
      answering ([#349](https://github.com/omorfos/desktop/issues/349)),
      found with #321: Smithay's `X11Wm::start_wm` (`x11.rs`) and the
      window manager's replies (`.reply()`) are waited for in the
      compositor's turn, and `set_resources`' connect on a thread of its
      own, so an Xwayland that says it is ready and then answers nothing
      freezes the whole desktop, and one that never says it is ready is
      waited for for good. Said decided in the issue as it was opened, on 5
      December 2026, with no name to it:
      an X server that has not answered within 10 seconds is cut or
      ended and started again, recorded in an ADR. What #347 needed first
      is done; the waits #321 had planned for the tests were left there,
      these of the compositor's own kept here. A change to the turn, so
      planned before it is built: how a reply is waited for without
      blocking the turn, what is shown meanwhile, and a test with an X
      server that stops answering, run apart as #347's would need.
      An X server that is never ready is ended and started again after
      ten seconds, as one that stops is
      ([ADR 140](adr/0140-ten-seconds-for-an-x-server.md)), and
      `set_resources`' thread gives up after ten seconds, so an X server
      that answers nothing ends it rather than keeping it;
      and the window manager's waits in the turn, starting it among them,
      are watched from a thread of its own: a turn under way at two looks
      ten seconds apart, with an X server that does not answer a
      connection of the watch's own either, has the window manager's
      connection shut down, so that the turn goes on, and the X server is
      started again, the user told it did not answer, and given up on the
      third time in a row (ADR 140, decided by the maintainer on 14
      December 2026).
      - [ ] Smithay's `unwrap` of which screen is primary, as the screens
            change (`docs/UPSTREAM.md`, "A screen changed while the X
            server goes ends it"): a cut in just that wait ends the
            compositor, which is started again, rather than freezing it.
            To be raised upstream, and the note in ADR 140 taken out once
            it is mended.
      - [ ] An Xwayland that reads nothing once cut off, as one stopped
            does, keeps its number, as one never ready does (ADR 140,
            Consequences).
- [ ] To be looked at: any program written for X11 may freeze the
      compositor with `GrabServer`, as asking which screen is primary
      did: a wait it holds up is now cut off after half a minute, and
      every program written for X11 closes, but not where the program
      has first filled the X server's table of programs, which turns the
      watch's question away, nor where it lets the X server go on just
      before each look, which holds the desktop to a turn every ten
      seconds (ADR 140, Consequences); Xwayland listens on the abstract socket with no `-auth`, so a
      sandbox with the network may reach every program written for X11
      ([seen in passing](reviews/2026-11-20-pull-requests-44-to-48.md#seen-in-passing-for-later)).
- [x] Low: the welcome card says `Super+C` copies whatever
      `keyboard.super_as_ctrl` is; `omorfos-ask` takes an empty `LC_ALL`
      as set and never reads `LC_MESSAGES`
      ([seen in passing](reviews/2026-11-20-pull-requests-44-to-48.md#seen-in-passing-for-later)):
      the card says it only where Super is Ctrl, and `omorfos-ask` takes
      the first of `LC_ALL`, `LC_MESSAGES` and `LANG` set to something.

The review of 22 November 2026, of the whole tree again, by eight
reviewers at once, is written up in
[reviews/2026-11-22-the-whole-tree-again.md](reviews/2026-11-22-the-whole-tree-again.md),
in the order to take it; what was written but could not be built there
was a pull request of its own, built and tested before it was merged:

- [x] High: one connection has the relay, and the compositor behind it,
      keep about a thousand million rectangles or kinds, the bound on
      each object multiplied by the objects a link may hold
      ([finding 1](reviews/2026-11-22-the-whole-tree-again.md#1-one-connection-can-have-the-relay-and-the-compositor-behind-it-keep-about-a-thousand-million-rectangles-or-kinds)):
      a connection may keep 65,536 additions over all its objects, and
      what is added to an object let go of no longer counts (#68). Used
      on the maintainer's laptop from 22 November 2026 with nothing let
      go for it.
- [x] Medium: a configuration directory taken away and put back, or a
      link to one pointed elsewhere, never watched again by any program
      ([finding 2](reviews/2026-11-22-the-whole-tree-again.md#2-a-configuration-directory-taken-away-and-put-back-or-a-link-to-one-pointed-elsewhere-is-never-watched-again-by-any-program-of-the-session)): the directory it is in is watched for its name, and it is watched again wherever its path leads (#69).
- [ ] Medium: a window's frame decided again by each compositor, so a
      tab can come back with two titlebars; the place text's version,
      decided on 24 November 2026: what is added is read by a compositor
      before it as today, which knows nothing of the frame and does as
      it does now, since an older build is installed often to try one
      ([finding 3](reviews/2026-11-22-the-whole-tree-again.md#3-a-windows-frame-is-decided-again-by-each-compositor-so-a-framed-window-can-come-back-without-one-and-a-tab-with-two-titlebars)).
- [x] Low: the test of the question after a withdrawn picture gives up
      after about 350 ms, which the tick of finding 16 of 19 November
      does not say ([finding 4](reviews/2026-11-22-the-whole-tree-again.md#4-the-test-said-to-wait-however-long-that-takes-after-a-withdrawn-picture-gives-up-after-about-350-ms)): it asks until the question goes up, for as long as ten seconds (#76).
- [x] Low: "About" takes Super with Return, space, Escape and the arrows
      from their bindings ([finding 5](reviews/2026-11-22-the-whole-tree-again.md#5-while-about-is-shown-super-with-return-space-escape-or-an-arrow-does-what-about-does-not-what-the-key-is-bound-to)): "About" takes a key only with nothing held (#70).
- [ ] Low: without Xwayland, the notice says "os error 2" and not what is
      missing ([finding 6](reviews/2026-11-22-the-whole-tree-again.md#6-without-xwayland-installed-every-logins-notice-says-no-such-file-or-directory-os-error-2)).
- [x] Low: today faint among the days of another month ([finding 7](reviews/2026-11-22-the-whole-tree-again.md#7-today-is-drawn-as-faintly-as-the-days-of-another-month-when-the-month-shown-is-not-todays)):
      `popover-day-outside:active` has the accent too (#71).
- [x] Low: a screen's global let go of only when something else wakes the
      compositor ([finding 8](reviews/2026-11-22-the-whole-tree-again.md#8-a-screens-global-kept-five-seconds-after-the-screen-goes-is-let-go-of-only-when-something-else-wakes-the-compositor)): the time it goes is among what the compositor waits for (#72).
- [x] Low: the locale looked up by five copies of one lookup ([finding 9](reviews/2026-11-22-the-whole-tree-again.md#9-the-users-locale-is-looked-up-by-five-copies-of-one-lookup-and-the-fix-of-21-november-went-into-one)): `omorfos_i18n::locale` (#75).
- [x] Low: the limits on what a copy is offered as said in four places
      ([finding 10](reviews/2026-11-22-the-whole-tree-again.md#10-how-many-kinds-a-copy-may-come-in-and-how-long-each-may-be-is-said-in-four-places-and-nothing-holds-the-relays-and-the-compositors-alike)): `omorfos_ipc::copied` (#74).
- [x] Low: a screen's name copied each frame, and each turn the overview,
      the switcher or the sealed prompt is up ([finding 11](reviews/2026-11-22-the-whole-tree-again.md#11-each-frame-drawn-copies-the-screens-name-and-so-does-each-turn-while-the-overview-the-switcher-or-the-sealed-prompt-is-up)):
      `Head::name` borrowed in the four (#287). A quiet turn with the
      overview up is held at the 124 allocations it makes now, one fewer;
      the rest is the overview laid out and drawn anew each turn, changed
      or not, which is still to go.
- [x] Low: every start of the X server reads `/proc` ([finding 12](reviews/2026-11-22-the-whole-tree-again.md#12-every-start-of-the-x-server-reads-proc-and-looks-at-tmpx11-unix-though-only-a-start-that-failed-needs-them)):
      only a start that failed (#73).
- [x] Low: the compositor's count of kinds held by no test ([finding 13](reviews/2026-11-22-the-whole-tree-again.md#13-a-program-that-offers-too-many-short-kinds-is-never-shown-to-be-refused-by-the-compositor)): a copy in 2000 short kinds is refused (#77).
- [x] Low: three fixes since 19 November run by the tests and held by none
      ([finding 14](reviews/2026-11-22-the-whole-tree-again.md#14-three-fixes-since-19-november-are-run-by-the-tests-and-held-by-none)):
      the decoration rule for a program that names itself late, the
      keypad's Enter in "About" and the relay's socket that is not one
      are held now (#78); and the manager of an X server kept once its
      connection is cut (`lost`), by a paste from X11 under way as it is
      cut, which without it ends the compositor (#286). Left:
      `super_as_ctrl` on the welcome card is in a part no test runs,
      gone with the welcome program (ADR 126).
- [x] Low: four documents no longer so ([finding 15](reviews/2026-11-22-the-whole-tree-again.md#15-four-documents-said-what-is-no-longer-so)): the roadmap's items asked
      of Smithay and the PipeWire bindings, ADR 11, `OutputScale::Auto`'s
      comment and the README's launcher put right.

Accessibility:

- [ ] Everything in the shell reachable from the keyboard.
- [ ] High contrast, larger text and reduced motion, as settings the
      portal also tells applications of. High contrast is a built-in
      theme of its own, in both schemes, held to the strictest test, and
      the setting is what `prefers-contrast: more` answers to
      ([ADR 132](adr/0132-a-theme-carries-its-schemes.md)).
- [ ] A magnifier: the screen, or the part round the pointer, made larger,
      following the pointer, the focus and where text is typed, by keys
      that zoom in and out and turn it on and off. The compositor's,
      since only it has the whole screen and the pointer; so it is part
      of omorfos and not a program to install elsewhere, where each
      desktop has its own.
- [ ] Sticky and slow keys.
- [ ] What a screen reader needs of the shell (AT-SPI), which depends on
      the toolkit decision. The narrator is Orca, which reads every
      desktop on Linux and every program that speaks AT-SPI, rather than
      one of omorfos's own: omorfos's part is that what it draws is told
      to it, a key that starts and stops it (`Super+Alt+S`, as GNOME
      has), and the packages recommending it.

The review of 26 November 2026 (stage 4 has where it is written up, and
its findings of the look) found these besides, in the order to take
them. The first two are of security, and are written down in the open as
the maintainer decided that day, omorfos having had no release: they are
to be put right before a release of any kind, and the first release
(below, under "Reaching people") waits for them:

- [x] **High: a key meant for another program says yes to sharing the
      screen**
      ([finding 3](reviews/2026-11-26-accessibility-design-wcag.md#3-a-key-meant-for-another-program-says-yes-to-sharing-the-screen)):
      the portal's question took the keyboard as it came up, and Enter
      was "Share". Every box that asks is answered now as ADR 111 has
      it: the keyboard starts on what refuses, shown; what gives waits
      half a second after the box is up; a key counts as it is let go,
      having gone down while it was up, and a press as it is let go on
      what it went down on. What it left, found on 2 December 2026, is
      put right too: the portal took no modifiers, so Shift+Tab read as
      Tab and left the keyboard on Share; and the keyboard stayed on the
      button that gives whatever was typed after, so Tab, letters and
      Enter meant for a form said yes. Shift+Tab now goes back, and any
      other key but a modifier takes the keyboard back to what refuses,
      in every box that asks (ADR 111, addendum of 2 December). A
      security audit of that work the same day found more, put right
      too: a run of Tabs and Enter said yes, Shift+Tab went forward in
      the compositor's own questions, and the portal counted its half
      second from before the box could be seen, as behind a lock (ADR
      111, second addendum).
- [x] The press or key that wakes the screens answering a question
      already up as they went off, on the button that gives, before the
      user could see it. Decided by the maintainer: waking the screens
      shows every question anew, and its half second starts again; the
      waking input still reaches programs. The compositor's own questions
      wait again directly, and the portal's is given the keyboard anew
      (ADR 111, second addendum of 2 December 2026).
- [x] What a verification and a second security re-audit of that work
      found, on 2 December 2026: a program's picture of the pointer drawn
      over a question at any size (drawn under questions and prompts, as
      what a program drags is, and cut to 256 pixels, decided by the
      maintainer, ADR 12), and a surface counted shown though none of it
      could be; input timed by the last turn, so a question woken from
      the screens off took a second press at once, and Enter long after
      Tab did nothing; a press held from before, a press meant for a
      prompt over the question, and a frame dropped, each answering it;
      keys down as a prompt was replaced told to the next, a click with a
      key down handing the keyboard back with it, and a key that never
      goes up holding the keyboard for good (let go after five seconds,
      decided by the maintainer, and only while the keyboard is held back);
      a question taking itself to have the keyboard after an earlier one;
      and the relay's late first turn ending the hold (ADR 12, 48 and 111, addenda of 2 December).
- [x] **High: a box for a secret that is withdrawn hands the keyboard
      straight back**
      ([finding 26](reviews/2026-11-26-accessibility-design-wcag.md#26-a-box-for-a-secret-that-is-withdrawn-hands-the-keyboard-straight-back)):
      the rest of a password was typed into the window under it. A prompt
      that goes unanswered now leaves the keyboard to nothing until every
      key is up and half a second has gone by with none pressed, or until
      the pointer is pressed (ADR 48, addendum). What it left, found on 2
      December 2026, is put right too: an answer counted however long
      before the prompt went, so a withdrawal while the next password was
      typed after a wrong one handed the keyboard back, and Enter at a
      lock screen over a prompt answered it; an answer now counts for a
      second, and a lock screen's keys answer nothing under it. And a
      compositor that takes a session over, after a crash or a restart,
      holds the keyboard back as it comes up (ADR 48, addenda of 2
      December). The security audit of that work found more, put right
      too: the hold timed by a clock that could be long stale, a key down
      as a prompt went said to be held to the next window, the last key
      of a passphrase rolled into Enter handed over with it, an answer
      carried to the next request, and Ctrl+Alt and a function key
      swallowed meanwhile (ADR 48, addenda of 2 December). And, as
      [#307](https://github.com/omorfos/desktop/issues/307), a finger or
      a security key that unlocked the lock screen while a password was
      being typed handed the rest to the window; any unlock now holds the
      keyboard back as a prompt withdrawn does, from a prompt under it
      too, the password and Enter's as much as a finger's, as the
      maintainer decided on 3 December, guessing from the keys whether
      Enter unlocked having let some of a password through each time
      (ADR 52, addendum of 2 December); and who has the keyboard is now
      decided in one step, by one machine, for a prompt as for the lock,
      after three audits each found another way through the five points
      it had been decided at (ADR 48, addendum of 3 December). The audit of
      that work found any program outside a sandbox could unlock the
      session, with the lock it was refused, as Smithay unlocks after
      saying it may not; only the lock holding the session unlocks it
      now (UPSTREAM.md). The means to lock is still offered to programs
      without the role, to be refused and the user told what to write:
      the maintainer kept ADR 37's "refused, not hidden" (2 December
      2026), the unlock refused closing the hole.
- [ ] A program told of a screen that reads of it only after the screen
      has gone and been forgotten is ended
      ([#323](https://github.com/omorfos/desktop/issues/323)): open, the
      cause found and nothing of the compositor changed. Found writing a
      test of #307 as "a client connected before a second screen was
      added gets EINVAL on read when that screen is withdrawn"; being
      connected before is not it. What programs were told of a screen is
      kept to be bound five seconds after the screen goes (ADR 15,
      `WITHDRAWN` and `forget_withdrawn` in `outputs.rs`), and the test's
      program read nothing while the test's clock went on two minutes.
      It then read, in one go, and asked as any program does:

      ```text
      wl_registry#2.global(41, "wl_output", 4)
      wl_registry#2.global_remove(41)
       -> wl_registry#2.bind(41, "wl_output", 4, new id [unknown]#49)
      wl_display#1.error(wl_display#1, 0, "Invalid binding of wl_output version 4 for global 41.")
      ```

      The compositor ends it for that, and libwayland, which the tests'
      client is built on wherever every feature is on, hands
      `invalid_object` on `wl_display` to the program as `EINVAL`. A
      program in a session loses the same race when it reads nothing for
      five seconds while a screen comes and goes: stopped (Ctrl+Z, a
      debugger) or starved while the machine is awake. A suspend does not
      count, as the five seconds are counted by `Instant`, whose clock
      stops while the machine sleeps. Ours are no
      better than the test's: the panel binds `wl_output` as it is told of
      it (`omorfos-panel/src/panel.rs`, `"wl_output" =>`), and so do the
      wallpaper, the lock screen, the launcher, the notifier, the picker
      and the portal. A longer wait only moves the race. What holds today:
      a test that the program is ended for binding that screen and for
      nothing before it
      (`a_program_that_read_nothing_until_a_screen_that_came_and_went_was_forgotten_is_ended`),
      and #307's test connecting before the screen comes, as it first
      meant to, its program reading of the screen as it comes.

      What is agreed for it is `wl_fixes.ack_global_remove`: the second
      version of `wl_fixes`, in the core protocol (`wayland.xml`) from
      Wayland 1.26, not in wayland-protocols. A program answers every
      `wl_registry.global_remove` with it, whether or not it bound what
      went, and the compositor forgets what was removed once every
      program has answered. The crates in `Cargo.lock` have both ends of
      it made from that file, `wayland-server` 0.31.14 and
      `wayland-client` 0.31.15. Nothing offers or sends it yet: Smithay
      0.7.0 has no `wl_fixes` at all, nor has omorfos, so it would be
      offered by a handler of ours, with `destroy_registry`, which the
      first version asks for; `wayland-client`'s own list of globals
      binds the first version only and answers nothing (wayland-rs #944,
      a draft). libwayland sends nothing by itself: each toolkit does,
      and Qt, GTK 3 and 4, SDL, Xwayland, Mesa, Chromium and Firefox had
      changes for it written in March 2026, whether each is released not
      looked into. To offer it the compositor would keep what was removed
      until every registry it was told to has answered, and no longer
      than some bound for a program that never does, as one that bound
      no `wl_fixes`, or its first version, never will: five seconds for
      those, as now. In the way: the registries are known to
      `wayland-backend` alone (`known_registries`, in its
      `rs/server_impl/registry.rs`), which lets nothing outside it ask
      which a program has, so answers cannot be counted against them
      without a change there or to Smithay, to go by `UPSTREAM.md`; a
      program often has more than one, its toolkit's and Mesa's. And a
      program the relay keeps (ADR 61) is told of screens through the
      relay, which keeps its own account of what was announced
      (`omorfos-relay/src/keep.rs`), not looked into further. Decided
      in [ADR 134](adr/0134-a-forgotten-screen-waits-for-wl-fixes.md)
      (5 December 2026): done with `wl_fixes.ack_global_remove` once
      Smithay offers `wl_fixes` at its second version, not by a
      `wl_fixes` of ours on Smithay 0.7, and nothing changed meanwhile;
      the check is in `UPSTREAM.md`, "A screen that went is forgotten by
      a clock, not by an answer". The bound for a program that never
      answers, its clock, the relay and whether ours answer are decided
      then, with what Smithay gives.
- [x] **High, security: keys and presses sent to an answered box, or to
      the next before the compositor had its picture, taken by the next
      box that asks for a secret**
      ([#348](https://github.com/omorfos/desktop/issues/348)).
      `omorfos-ask` took every key and press as being for what it was
      asking as it read it. Keys typed after Enter, in the same turn,
      went into polkit's next question. Keys sent to a box taken down
      went into the next, as GnuPG asked a new passphrase again; so did
      keys sent to the next, or to the next question in the same box,
      before the compositor had its picture. A click, or a button let go,
      on the box gone pressed Switch user or the eye on the next; a key
      held as a box was answered, or as the next question was asked, was
      done again into the next question; a press that went down on one
      question was let go on the next; and Authenticate's wait was not
      had again in the next box. Now a key or press counts only on the
      box's own surface, once the compositor has taken in a picture of
      what is asked now (Escape: of anything asked in that box), and not
      after an answer in the same turn. A key held or a button pressed is
      dropped as a box is answered or the next question is asked, and
      Authenticate waits its moment in each box. The compositor counts
      Enter, Escape or a press as answering a prompt only once it has a
      picture. The eye is shut for each try and each person (ADR 48 and
      119, addenda of 5 December). This keeps out what was sent before
      the compositor had a box's picture; between then and the screen
      showing it, a key typed before the box could be seen may still
      count, a gap the maintainer accepted. What is typed into a box once
      shown, meant for the one before, is the two items below. Left as
      the compositor decides it: a key typed between an answered box and
      the next goes to the window under them.
- [x] **High, security: a box put up in place of one that went
      unanswered takes what was being typed into the one before**
      ([#389](https://github.com/omorfos/desktop/issues/389)). A box
      goes without an answer when polkit withdraws its request, the
      pinentry goes, or the helper that checks cannot be started; the
      user may still be typing, and the box put up next took the keys
      as soon as it was shown. Now `Desk` is told how the box before
      went, and one put up in place of one unanswered takes no key,
      Escape included, until every key it has seen is up and half a
      second has gone by since the last went down or up, counted from
      when it has the keyboard; a click counts at once (ADR 48, addendum
      of 11 December, amending the rule of 3 December for `omorfos-ask`'s
      boxes, as decided on 5 December). Every such box is deaf to the
      keyboard for its first half second. Keys read late, the box's loop
      stopped or the compositor keeping them back, are not taken: the
      wait ends only on the compositor's answer to a `wl_display.sync`
      with no key read before it (the security review's finding, medium,
      put right as the maintainer chose).
- [ ] **Low, security: keys the compositor takes in late can still
      reach a box put up in place of one unanswered after its wait**
      (security review of #389, third pass). The round trip shows what
      the compositor had sent before it answered, not what had been
      typed: were the compositor itself stalled for most of the half
      second, it could answer the box before taking in keys typed
      meanwhile, and send them after. Nobody can bring it about. To
      decide: count the wait by the time `wl_keyboard.key` carries, or
      say that a stalled compositor is outside the rule.
- [ ] **Low, security: a box the compositor closes is told it was
      answered** (security review of #389). The compositor closes a box
      without the user when its screen goes, unplugged or turned off by
      the configuration; `omorfos-ask` takes that as Cancel, and the box
      put up next takes keys at once, a hold in progress dropped. To
      change: a box closed by the compositor goes as unanswered. No
      program brings it about.
- [ ] **Low, security: a dead key pressed for a box that went can combine
      with the first key the next takes** (security review of #389).
      `Typing`'s compose state is not reset as a box goes. To change:
      reset it in `dismiss`.
- [x] **High, security: the keyboard given back without the half-second
      hold after two boxes that ask for a secret come and go while a key
      is down** ([#354](https://github.com/omorfos/desktop/issues/354)).
      Found by the security review of #348, and there before it, in the
      compositor's holding back of the keyboard (`withheld.rs`). A box
      put up in place of one that went unanswered, with a key down, waits
      for every key to be up; if it went too before then, the keyboard was
      given back at the last key up. Now the wait remembers the half
      second it stands in for, and a box that goes without having had the
      keyboard leaves it owed; after an answered box, nothing changes. The
      walk of every sequence checks it as a promise (ADR 48, addendum of
      8 December). The item above, on what a box put up in place of
      another takes once it has the keyboard, is `omorfos-ask`'s and
      still to do.
- [x] **High, security: a session unlocked as a locked sleep begins
      could sleep unlocked**
      ([#355](https://github.com/omorfos/desktop/issues/355)). Found by
      the security review of #350, and there before it. Unlocked after
      `omorfos-session` had let a locked sleep go and before the machine
      slept, it slept and woke unlocked; unlocked while the sleep was
      held, it waited out logind's delay and slept unlocked with a
      warning. Now, while the sleep is held, `omorfos-session` has the
      session locked again and covered before it lets the sleep go; and
      once the compositor is told the machine is about to sleep, it does
      not unlock until told it has woken, leaving the session locked for
      a locker it starts, unless no locker is named; `omorfos-session`
      says it has woken each time it starts, so that the word is not lost
      (ADR 35 and 127, addenda of 8 December).
- [x] **Reliability: the lock screen started a helper again every
      second after ending it for asking what it may not**
      ([#363](https://github.com/omorfos/desktop/issues/363)). Found by
      the reliability review of #351. A way other than the password that
      asks for something to be typed, as a key for its PIN, is ended and
      not asked again; but the end of what its helper said came back as a
      try that failed, and the helper was started again a second later,
      for as long as the session was locked. Now a way ended stays ended,
      and nothing its helper says after counts as a try or unlocks.
- [x] **Reliability: a helper of the lock screen read by no thread, and
      what it said after it ended**
      ([#364](https://github.com/omorfos/desktop/issues/364)). Found by
      the reliability review of #351. A helper whose reading thread could
      not be started was left running, unread and never asked again; and
      what a helper said after how it ended was still passed on, with a
      `Wrong` of its own at the end. Now the thread is started first, and a
      helper is started only once it is there, so one that cannot be is
      asked again a second later; and the first line that ends the
      conversation is the last heard.
- [ ] Low, reliability (seen by the reviews of #364, and there before
      it): what the lock screen reads of a helper has no bound on the
      length of a line, so one long message from a PAM module is held
      whole; and a helper that cannot be started, as one not installed,
      is tried again each second without a word in the log. To change:
      read no more than a line may be, and say once why a helper could
      not be started.
- [x] **A stress run as a tier of the gates**
      ([#374](https://github.com/omorfos/desktop/issues/374)). The loop
      `docs/TESTING.md` gave under "Stress" failed every `x11::` test under
      WSL, as it gave the X servers no directory of their own, and sent
      each run's output nowhere. `tools/gates.sh stress` runs the
      integration binary, or each test binary of a crate, many times over
      as every tier runs tests, keeps what each failing run said, and
      names the tests that failed (`tools/stress.sh`, with its tests).
- [ ] Low, tests (seen by the reviews of #374): the `stress` tier's own
      part of `tools/gates.sh`, which builds what is named and runs each
      binary, has no test, as `gates.sh` has none, and was tried by hand;
      and a filter that matches no test is said to pass every run. To
      change: a test of the tier with a stand-in cargo, and a run that
      ran no test said so.
- [ ] Low, reliability (seen by the reliability review of #374, and there
      before it in `tested`): a tier stopped from outside, by Ctrl-C or a
      signal to it, leaves the test binary it was running going, as
      `timeout` puts it in a group of its own, and the gates' lock is
      let go meanwhile; a stress run, whose runs are long, makes that
      likelier. To change: what is stopped stops what it started, its
      group with it.
- [ ] Low, experience (seen by the reliability review of #363, and there
      before it): a key whose PAM asks for its PIN is left out without a
      word. The line `types` in `lock.ftl` is set as it goes, but the lock
      screen draws no way that has gone, and nothing is logged. To decide:
      say it under the password's line, or take the message out and log
      why once.
- [ ] Low, reliability (seen by the reliability review of #363, and there
      before it): a way gone as `UNAVAILABLE`, as a fingerprint reader not
      yet back as the machine wakes, is not asked again until the session
      is unlocked and locked again. To change: a way gone that way is
      asked again after a while, or when a device is plugged in.
- [ ] Low, security (seen by the security review of #354, and there
      before it): a box that was up beside the one typed into, which by
      #333 does not take the rest of the secret, takes it after all if
      another box comes and goes between them: `beside` is cleared as the
      first goes, so the one beside it, up next, is taken as put up in its
      place. It needs a program with the role to ask that puts up a box as
      the first goes. To change: what was beside the box typed into is
      kept until the hold it began is over, not only until it goes.
- [ ] Low, security (found by the security review of #355): a session
      unlocked while its sleep is held, whose compositor then refuses to
      lock it again because no locker is named any longer, is let sleep
      at once without the warning that it slept unlocked. The compositor
      says that nothing is set to lock with.
- [ ] Low, security (found by the security review of #355): an unlock
      refused as the machine goes to sleep starts the locker named, but
      a locker that cannot be started (a program not installed) leaves
      the session black and locked with nothing to start another (since
      #375, also when refused on waking, with the user there), and
      these starts are outside `relock`'s three a minute. To decide:
      unlock as with no locker named, which leaves that sleep open, or
      say "the locker keeps stopping", which tells how to unlock from
      elsewhere.
- [ ] Low, security (found by the security review of #355): any program
      that can reach the IPC socket can say the machine is about to
      sleep when it is not, and each unlock then leads to the locker
      again until the machine is said to have woken. Whether
      `sleeping` is to be for `omorfos-session` alone is to be decided
      with the other requests only it sends.
- [ ] Low, security (found by the security review of #355, from
      memory of logind's code, to be checked there): `omorfos-session`
      started again after the one before ended while holding a sleep
      back may read logind's `PreparingForSleep` as false before the
      machine has slept, though logind documents it as true until its
      second `PrepareForSleep`; it would then say the machine woke, and
      an unlock made before the machine sleeps would be let through
      (ADR 127, addendum of 8 December).
- [ ] Low, reliability (found by the reliability review of #355, from
      memory of logind's code, to be checked there): logind may refuse a
      new hold on sleep while a sleep waits on others' holds, so that
      `omorfos-session`, started again in that moment, fails at once
      each time and is given up on, and the compositor, taking the
      machine to be awake, lets an unlock through before it sleeps, and,
      since #375, lifts the cover once the locker answers, so the locker
      may be shown again before it sleeps. To change, once checked: go
      on without a hold until the machine has woken, rather than end.
- [ ] Low, security (found by the security review of #355): the
      compositor may step down for its own new version between being
      told the machine is about to sleep and being told it woke, and the
      one that comes up takes the machine to be awake, so an unlock then
      is let through. To change: hold the step-down back while the
      machine is about to sleep, as while the screens are off.
- [x] **High, security: GnuPG's two boxes for a new passphrase**
      ([#391](https://github.com/omorfos/desktop/issues/391)). Once the
      box for a new passphrase was answered it went, and the box that
      asks for it again came only after whatever else was waiting; what
      was typed meanwhile went where it should not. Now, as the
      maintainer decided on 5 December, the box stays up, wiped, taking
      only Escape, and the same pinentry asking again, known by the
      process the door let in, goes ahead of what waits, for a second at
      most; then the box goes unanswered, and the next waits for the
      keyboard to be quiet. Escape gives the change up (ADR 48 and ADR
      58, addenda of 11 December 2026).
- [ ] Low, security: a program of the user's can stop the user's
      pinentry to turn the kept box's going first off (security review
      of #391). With a `gpg-agent` of its own running the installed
      pinentry, it has a new passphrase of the user's key asked for, in
      line, and stops the user's pinentry once the first new passphrase
      is given, or holds `omorfos-ask`'s loop up with a pinentry that
      says nothing at the door for two seconds: after the second, its
      box comes next, in our words. To
      decide: keep the box until the pinentry asks again, ends (a pidfd
      from the door, `SO_PEERPIDFD`, also rules out a reused number) or
      is given up with Escape, which leaves a stopped pinentry's box up
      until Escape (ADR 48, addendum of 11 December 2026).
- [ ] Low, reliability: the door's loop of `accept` stops at the first
      error, and an error other than having none to take, as too many
      descriptors open, leaves the socket readable: the loop then wakes
      at once, again and again, while it lasts (reliability review of
      #391, seen in passing). To change: note the error and wait a
      moment before listening again.
- [ ] Later, the general form of GnuPG's two boxes, above: one
      connection to ADR 58's door for each pinentry's session, which
      also covers a passphrase asked again after a wrong one, and a new
      one asked for once more after the two given were not the same,
      whose box still comes after whatever waits (#391). A change to
      ADR 58.
- [ ] **Security review of ADR 58's door.** It lets the installed
      pinentry in when whatever started it has a program file named
      `gpg-agent`. Whether that is enough, and what else the door should
      know of what started a pinentry, is to be reviewed; the details
      are for a private advisory, not this document.
- [ ] Low, security (found by the security review of #348):
      Authenticate's initial wait (`answering.shown`, ADR 111) starts
      when `omorfos-ask` sends its buffer in `Shell::show` rather than
      when `Taken` (`wl_display.sync`) confirms the compositor took it
      in, so if the compositor is delayed by half a second or more
      before taking the buffer in, a click straight after `Taken` is
      accepted without waiting. To change: call `answering.shown` in
      `Taken` when `face.is_some() && *question >= shell.question`.
- [x] Medium: the boxes that ask not answering alike
      ([finding 14](reviews/2026-11-26-accessibility-design-wcag.md#14-the-boxes-that-ask-do-not-answer-alike)).
      Every box that asks starts on what refuses, shown, takes Tab and
      Shift+Tab, has buttons a pointer presses as it is let go, and says
      what it will do and when if it acts when left alone: the portal's
      question, the one before leaving, the screens' and the password
      box's since ADR 111, which keeps a password box's keyboard in its
      field. The lock screen's question before leaving, gone through on
      12 December 2026 (#399), answered alike already, but for the half
      second, which it does without, as nothing but the user can type on
      a locked screen (ADR 111, addendum of that day). The review's table
      is as things were on 26 November.
- [x] Medium: nearly everything acting as the button goes down
      ([finding 5](reviews/2026-11-26-accessibility-design-wcag.md#5-nearly-everything-acts-as-the-button-goes-down)).
      ADR 113: menus, with pressing, dragging and letting go, the
      overview, the switcher, the bar and its month, the launcher,
      notifications, the lock screen's buttons, About and the notice, the
      welcome card, the pictures of tiling arrangements and the windows
      offered for an empty tile act as the button is let go on what it
      went down on, `:active` while held on a menu's row and on a
      notification's and the lock screen's buttons.
- [ ] `:active` drawn on the overview's and the switcher's windows, the
      bar's items, the launcher's rows, the buttons of the boxes that ask,
      and "About"'s buttons and the notice, which act as they are let go
      but are drawn pressed nowhere yet (ADR 113), with the looks unified.
- [x] Medium: times that cannot be changed, and the question before leaving
      saying yes by itself after a minute
      ([finding 7](reviews/2026-11-26-accessibility-design-wcag.md#7-times-that-cannot-be-changed-and-one-that-says-yes-by-itself)).
      ADR 112: `power.wait`, put off by being there; the screens'
      question with buttons, put off to two minutes at most and put back
      at once by Escape; a notification held while pointed at, the user's
      timeout the shortest; `mouse.double_click`; the lock screen's
      pointer.
- [ ] What finding 7 left of times that cannot be changed: a tooltip's
      half second, a full screen's bar. The volume and the brightness
      shown for a second and a half are not among them: ADR 112 keeps a
      level's sender's time, as it says what the key just did and is not
      there to be read, and it is held while the pointer is on it, as
      every notification is.
- [ ] A history of notifications, to read again one that has gone: what
      finding 7 found missing, a feature of its own (ADR 112), to be the
      notification centre of stage 5
      ([ADR 129](adr/0129-quick-settings-and-the-notification-centre.md)).
- [x] Medium: which program is taking pictures told only to a pointer at
      rest
      ([finding 6](reviews/2026-11-26-accessibility-design-wcag.md#6-which-program-is-taking-pictures-is-told-only-to-a-pointer-at-rest)).
      ADR 114: who takes pictures of what, and since when, in the IPC
      state, said once as it begins, and listed in a menu from the mark,
      the root menu and `show_capturing`, each with Stop. Tooltips stay
      while pointed at, go at Escape and show while the keyboard is on
      what they are of (ADR 117).
- [ ] Medium: a window moved and resized only by dragging, and what else
      only a drag or a pointer does
      ([finding 4](reviews/2026-11-26-accessibility-design-wcag.md#4-a-window-is-moved-and-resized-only-by-dragging)): its table is "everything in the shell
      reachable from the keyboard", above, a row at a time.
      Moving and resizing a window and opening its menu are done by
      `move`, `resize` and `window_menu`, and Move and Resize in a
      window's menu (ADR 116). Left: the line between tiles (`grow`,
      `shrink`), tabs (`attach`, `detach`), the arrows for the picker's
      region, and a key for the notice, each a change of its own.
- [ ] Low: chords of four and five keys, and things with no key or no place
      to press
      ([finding 21](reviews/2026-11-26-accessibility-design-wcag.md#21-chords-of-four-and-five-keys-and-things-with-no-key-or-no-place-to-press)).
- [ ] Medium: accessibility settings turned on only by editing a file
      ([finding 12](reviews/2026-11-26-accessibility-design-wcag.md#12-accessibility-settings-are-turned-on-only-by-editing-a-file)).
      `omorfosctl config set KEY VALUE` writes any value of `config.yaml`
      as the welcome card does, the rest of the file kept. Left, each a
      decision for the maintainer first: actions that step the scale and
      turn each setting on and off, and a menu of them, "Accessibility",
      with its key, opened from the bar, the root menu, the welcome card
      and the lock screen.
- [x] Medium: a passphrase that cannot be pasted, nor anything looked up
      while it is asked
      ([finding 8](reviews/2026-11-26-accessibility-design-wcag.md#8-a-passphrase-cannot-be-pasted-nor-anything-looked-up-while-it-is-asked)).
      Decided by [ADR 119](adr/0119-what-the-box-that-asks-for-a-secret-says.md): a paste taken, its first line only, in
      the box that asks and on the lock screen; nothing copied or cut out
      ([review of the box that asks](reviews/2026-12-02-the-box-that-asks-for-a-password.md#9-paste), finding 9) (#340).
- [ ] Medium: the lock screen not saying why a password failed
      ([finding 9](reviews/2026-11-26-accessibility-design-wcag.md#9-the-lock-screen-does-not-say-why-a-password-failed)).
      Done: "Caps Lock is on" under the lock screen's field while it is;
      in the boxes that ask (`omorfos-ask`), the error in `--danger` and
      Caps Lock in `--warning` under the field at once, each after its
      sign, what PAM says kept rather than written over, and two new
      passphrases that differ asked again with "The two were not the
      same." without cancelling GnuPG
      ([review of the box that asks](reviews/2026-12-02-the-box-that-asks-for-a-password.md#6-an-error-and-caps-lock-cannot-both-be-said-and-the-mock-invents-a-lockout),
      finding 6).
      On the lock screen since, as [ADR 52](adr/0052-the-lock-screen.md)'s
      addendum of 5 December 2026 has it: what went wrong in `--danger`
      after its sign, what PAM said kept, what `pam_faillock` tells of an
      account locked as the next conversation begins shown, PAM's words
      cleaned as the boxes that ask clean them, and Caps Lock in
      `--warning` after its own on a line under it; the eye, opened by
      the pointer's first button alone, which shows what is typed on the
      one screen it was pressed on and closes again after every try, at
      every Escape, when the screen is left alone, at Sleep, when the
      machine has slept, when a screen is unplugged and at a press held
      on it across a rest; the layout typed with named beside the field
      where there is more than one, or under it on a narrow screen; and
      the key bound to `next_layout` acted on behind the lock, the one
      binding that is, and not under a box that asks.
      Left, each a decision for the maintainer first: the first key
      typed as well as waking, which ADR 52 decided against ("the key
      that wakes the screen types nothing") and nothing since has
      decided otherwise; the layout changed by a press on its name, for
      which the lock screen would need a way to ask the compositor for
      an action; and, decided for now and open: with more than one
      screen the eye is not reached with Tab, so someone with several
      screens who uses only the keyboard cannot open it, as the keyboard
      is on whichever screen the pointer was left on, which may be a
      projector's. The other way is to show which screen has the
      keyboard (a ring, or the field's focus drawn on that screen alone)
      and open the eye there. Seen in passing: the key for the next
      layout does nothing under a box that asks either, by ADR 119, so a
      password for polkit in another layout has no key there.
- [ ] Low: what the reviews of the lock screen's half of finding 9
      (verify, review-reliability and review-security, 5 December 2026)
      found that is left:
      - [ ] The input method's virtual keyboard reaches the lock surface
            (Smithay's `virtual_keyboard_handle.rs`), and can press Tab
            and Enter there.
      - [ ] The compositor checks the `next_layout` binding before the
            switch of virtual terminal while locked, where `key()` checks
            them the other way round; and the key on a lock screen
            showing only the time changes the layout unseen.
      - [ ] Every `Modifiers` event draws every screen again, and
            `Typing::layout()` allocates a name at each drawing: compare
            what is said of the keyboard before marking it stale.
      - [ ] `Drop` for `Lock` does not wipe what is typed.
      What `pam_faillock preauth` set to `requisite` said shown by halves
      and uncoloured each second as it was told again, and an error with
      no words wiping one kept, were put right in the same change; its
      helper started again at once, over and over, was put right by
      #351. Put right in the port (#378), from its reviews: what PAM
      tells in many lines kept to 1 KiB; an error told first before
      asking kept with what follows; a screen unplugged while locked let
      go of, its surface and last picture with it, which the compositor
      had kept until the unlock.
      - [ ] Security, low (#378): a program given the `input` role can
            send a keymap through the virtual keyboard whose layouts
            are named in words of its own, which the lock screen shows
            as the layout's name on every screen until a real key is
            pressed: beside the field, or, too long for that, on a line
            of its own under it, where PAM's words go and in their ink,
            so that it can pass for them; uncleaned, so with marks that
            reorder text, and of any length. Keeping virtual keyboards
            from the lock surface, already above, closes it; until then
            the name could be cleaned (`omorfos_shell::clean`) and cut
            to a few dozen characters in `Typing::layout()`.
      - [ ] Tests, low (#378, found by the reliability and verify
            reviews): `a_screen_unplugged_while_locked_takes_its_lock_surface_with_it`
            asserts only that the screen's `wl_output` is let go of; with
            the lock surface's role, scale and surface left undestroyed
            in `Shell::unplugged` every test still passes (shown). No
            test can see a client's surfaces: the compositor forgets its
            entry as the output goes, and its `DisplayHandle`, which
            would let a test look the surface up, is not public. To
            decide: an accessor for tests, or a count of a client's live
            surfaces.
      - [ ] Reliability, low (#378), for the maintainer to decide: once
            a lock-out set to `requisite` has run out, its last line
            ("... 1 minutes left to unlock") stays in red under a field
            that asks again, until something is typed; it could go as
            the next conversation asks without telling anything.
      - [ ] Reliability, low (#378), older than it: where the thread
            that does a power button cannot be started, the press is
            taken as under way and never ends (`power.rs`, `let _ =` on
            `threads::start`), every power button stays dead for the
            rest of the lock, and Sleep now shows only the time while
            the machine does not sleep; nothing says why.
- [ ] Medium: larger text cut, and a larger scale running off the screen
      ([finding 10](reviews/2026-11-26-accessibility-design-wcag.md#10-larger-text-is-cut-and-a-larger-scale-runs-off-the-screen)).
      In the box that asks, with finding 5 of its
      [review](reviews/2026-12-02-the-box-that-asks-for-a-password.md#5-the-box-is-too-tall-for-a-small-screen-and-the-mock-taller-still):
      its layout taken up as ADR 92 left it, its field in the band, every
      row as tall as its text; on a short screen the note first, then the
      box scrolling as one; what is asked and the command never cut
      ([ADR 119](adr/0119-what-the-box-that-asks-for-a-secret-says.md)). Test first: at 22pt on a screen 384 tall, the box
      is wholly on the screen and no line of what is asked is cut.
      Done, the box that asks (`omorfos-ask`): laid out by
      `omorfos_ask::Layout` from the theme's fonts and padding, every row
      as tall as its text, its buttons as wide as their words, the hint
      over them where it has no room beside them; against the height the
      compositor answers its layer surface with, the note going first and
      the box then scrolling as one, by the wheel, Page Up and Page Down
      and to whatever the keyboard is on, with the thin bar and the edge
      shade "About" has; the compositor's tests take every place in the
      box from that layout. Against the width it answers with too: on a
      screen narrower than the box, as 1366 pixels at a scale of four,
      the box is as narrow and its words wrapped to that. Each part as
      large as the largest of the states it is drawn in. The note goes
      for the screen's sake alone, decided without the command's rows; a
      screen made shorter keeps what the keyboard is on in sight; typing,
      and a password that was not right, show the field with the line
      under it; a place past the window of a scrolled box is on no
      button; and the bar is held to the box's padding.
      Done, the boxes that ask (#400, ADR 92's addendum of 12 December
      2026): what is asked and the lines under it wrapped whole, a word
      wider than the box across its characters, the box as tall as they
      make it, as in the portal's question, which names a sandboxed
      application by an identifier as long as 255 characters, shown whole
      rather than cut after a name the user may trust; a count of seconds
      keeps to one row, so that the box keeps its height as it counts.
      Gone through again on 12 December 2026 (#400): the root menu
      scrolls to the row the keyboard is on, the grid of programs is as
      many across as fit, the welcome card moves to keep what the
      keyboard is on in sight and scrolls by the wheel, and "About"'s rows
      grow with its text, so the review's table of the scale is as things
      were on 26 November.
      Done, the buttons ([ADR 136](adr/0136-every-row-as-tall-as-its-text.md)'s
      first step, 12 December 2026): a question's, the lock screen's and
      a notification's are as tall as their words in whichever state, of
      theirs or of the notification they are on, writes them largest, and
      no less than the theme says, the box and the notification growing
      to hold them. And a menu's row (its second step): as tall as its
      label and its keys in whichever state writes them largest, the menu
      laid out, scrolled and pressed by that. And the bar (its third
      step): as tall as what stands on it needs, a line of its words with
      their padding, border and margin in whichever state, keeping as
      much of the screen from windows, and where the panels keep more
      than the screen, windows are given none of it rather than a band
      under them or past the screen. And the days of the calendar (its
      fourth step): each day, arrow and day of the week as tall as a line
      of the words written in them, a day's ring round them. And the
      titlebar (its fifth and last step): as tall as a line of a title
      with its tab's padding and border and the window's border above, in
      whichever state writes it largest, every window's frame laid out by
      that. Left: a box that asks is as wide as its caller says,
      380 for the compositor's, whatever its buttons, so that at 30pt
      Cancel and Shut down run past its left edge, Cancel first; a menu
      is 264 wide whatever its text, so that at 40pt a row's label is cut
      short to a few letters; a day of the calendar is as wide as it is
      tall, so that from about 22pt, by the font, the days of the week and
      the month's name are cut short across; and a
      button's width is measured in no state, so that a theme writing it
      larger with the keyboard on it cuts its words across; a box that asks is not held to the screen's height, so
      that the longest identifier runs the portal's box, its buttons
      with it, off the foot of a screen 384 units tall, where the
      keyboard still refuses, and says yes only by a move and Enter
      (ADR 92's addendum of 12 December), and on a screen narrower than
      440 units, as 1366 pixels at a scale of four, any question of the
      portal's runs off the right edge, the button that gives first; to
      fit it to the room it is given, wrapped to the width and scrolled
      in the height, as the box that asks for a password does;
      notifications stack downwards with no regard to the screen's
      height, so that on a short screen the oldest, a critical one among
      them, are below it until those above go; and a notification's body
      past three lines, its title, a menu's row and an arrangement's
      caption are cut short with no way to read them whole.
      Done, the lock screen (#379, ADR 52's addendum of 9 December
      2026): laid out in the height it is given, what is said under the
      field never drawn over the power buttons nor under what they ask:
      room kept for the password's line and Caps Lock, all of it moved
      up, then the face, half the time and then the time and the name
      left out as there is less room, and on a screen too short even for
      the field's lines, those that do not fit left out, the last first.
      Left of the lock screen: the time and the name are drawn at 64pt and
      20pt whatever the theme says (the theme's `lock > clock` and the
      name's size, a change to what the theme promises); a way's line
      that comes under the field, as a key's once it is plugged in,
      moves everything above it up at once where room is short, without
      easing; and on a screen under about 92 units tall the field itself
      has no floor, and is drawn under the power buttons (a press there
      being the button's, as it is drawn over the field); and every hold a
      program sets, which any session program may set thousands of, is
      worded on every frame though only those that fit are drawn, where
      it could be capped as it is read (`Offered::read`) at the most a
      screen can show (security review of #379, low); and on a screen
      just too short for all the field's lines, the line kept above the
      buttons for a question leaves out Caps Lock's though no question is
      asked.
      Left of the box: its buttons' words and the line under its field
      are still cut with an ellipsis where one is wider than the box, a
      long line of PAM's at any size and a button's words at 40pt and
      above; its bar is not dragged or pressed; a key held on
      Page Up or Page Down scrolls once; and the bar and the shade are
      `dialog.about`'s parts, there being none of `dialog.password`'s.
      Open, for the maintainer, of a long command, which is the caller's
      (`pkexec` sends the path whole, and about 1,100 characters of it
      pass a screen 768 units tall): at the first key what the box says
      it is and what polkit asks leave the window, the caller's path over
      the field. Either keep the heading and what is asked at the top and
      scroll the command alone, or draw a space in the command as a sign,
      or both (ADR 119's risks; the security review of this change on 5
      December, before it was ported, finding 1). The note no longer goes
      for a command's sake. Low, seen in that review and from before this
      change: letters written right to left reorder a row of the command,
      by the shaper's own ordering; a command of characters with no width
      has `Text::break_across` measure ever longer lines; and Page Up and
      Page Down are taken by their numbers before the keymap, so a layout that
      moves them does not move them here. Low, of this change: the shades
      of a scrolled box are made anew for every drawing of it, where
      "About" keeps its own. Low, security, found by the review of the
      ported change (#376): a GnuPG key's first user ID, chosen by whoever
      made the key and up to 80 characters, is the box's message, and
      its rows count when whether the note goes is decided, so a long one
      takes the note on a screen where a short one would not, and the
      heading leaves the window at the first key, as the command's does;
      to change, leave the message's rows beyond its first out of that
      decision, as the command's are, a test first in `layout.rs`. And a
      scroll or a new layout does not count as a new picture as a new
      question does (#348), so a press in the same batch as a wheel turn,
      a Page key or a narrower configure is read against a place the
      screen does not show yet; to change, count each picture put and
      take a press only for the one the compositor has.
      Done, the root menu (#380, ADR 123's addendum of 9 December
      2026): a panel no taller than its screen, its rows scrolling in it,
      by the wheel over it and to the row the keys go to, with a shade at
      an edge past which there are more and a thin bar at its right, the
      theme's `menu > shade` and `menu > scrollbar`; a submenu alike, and
      closed as the panel it was opened from scrolls. Left of the menu:
      its bar is not dragged or pressed, as a card's is; its contrast,
      3 to 1 against the menu, is not held by the theme's tests, as a
      card's is not either; a menu opened where no screen is has no
      height and is dismissed by any press, where it had its full size;
      and a turn of the wheel that is not a number, which no device
      sends, would stop the wheel scrolling it until it is opened again;
      and only the rows in its window are drawn, but the place and the
      look of every row are still worked out each time it is drawn again,
      which a menu of thousands of rows makes slow.
      The welcome card's part was done by finding 9 of the review of the
      three cards, held by its test on a screen 400 tall at 22pt.
      Done, the rows of fixed height (#382): a question's lines (the
      portal's and the one before leaving), a tooltip, the notice, an
      arrangement's caption and the picker's help are each as tall as a
      line of their font, and no shorter than they were; "About" was so
      already. Done, the lock screen's rows: its lines under the field
      and above the power buttons, its field and what its eye says are
      each as tall as their text, and no shorter than they were, the
      field in whichever state the theme makes it tallest, and the
      layout's name beside the field in a row as tall as its text,
      centred on the field (#384). Left by it: on a short screen at the
      largest sizes, what is under the field gives
      way, the last first, sooner than it did, as each line is taller,
      and what the eye says, put above the field when there is no room
      under it, can go off the top of the screen; and with the dialog's
      text above about 52pt, the layout's name, its row taller than the
      field, can touch the first line under the field with its tails,
      as nothing keeps room for what it reaches past the field.
      Left of finding 10, the lock screen's time and name
      (`omorfos-lock/src/screen.rs`), 64pt and 20pt whatever the theme
      says: the theme's `lock > clock` and the name's size, a change to
      what the theme promises, to be decided. Left beside it: the password box's tooltip and the lock
      screen's are not drawn by `omorfos_ui::tooltip_row`, the one rule
      for a tooltip's row; a notice of eight rows at the largest sizes is
      taller than a short screen and loses its last rows off its foot; and
      the pictures of arrangements go, rather than being drawn again, if
      the theme changes the height of their words while the pointer is on
      them.
      Done, the grid of every program (#381): as many to a line as its
      screen has room for, up to six, and one at least, the program lit
      kept in sight as that changes.
- [ ] What the [review of the box that asks for a password](reviews/2026-12-02-the-box-that-asks-for-a-password.md)
      found, beyond findings 8, 9 and 10 above, each decided by
      [ADR 119](adr/0119-what-the-box-that-asks-for-a-secret-says.md):
      - [x] High, security: a screen being shared shows the box, and with
            the eye open the password ([finding
            3](reviews/2026-12-02-the-box-that-asks-for-a-password.md#3-a-screen-being-shared-shows-the-box-and-with-the-eye-open-the-password)).
            Captures show the dim where the sealed box is, as a private
            window is blank; the share carries on, the mark still shows (#340).
      - [x] High, security: what polkit says shown uncleaned and cut, and
            the command not shown ([finding
            1](reviews/2026-12-02-the-box-that-asks-for-a-password.md#1-the-box-names-who-asked-by-what-cannot-be-known-and-shows-what-polkit-says-uncleaned-and-cut)).
            polkit's message and the `program` detail in JetBrains Mono,
            broken anywhere, never cut; Cc and Cf taken out of all polkit,
            PAM and GnuPG supply; never a name or version.
      - [x] High, security: a fake at full screen can be given Super, and
            the box has no note the user can check ([finding
            2](reviews/2026-12-02-the-box-that-asks-for-a-password.md#2-the-note-that-says-the-box-is-real-can-be-copied-and-a-fake-can-be-given-super)).
            Super never taken by a shortcuts inhibitor (ADR 125 amended,
            #340); a note in `--text-dim` naming what can be checked
            ("Everything else is dimmed; Super does nothing.").
      - [x] Low: several who may answer, and no choice among them ([finding
            14](reviews/2026-12-02-the-box-that-asks-for-a-password.md#14-who-is-asked-and-when-there-are-several)):
            **Switch user** cycles among those polkit lists, the user at the
            keyboard first if among them; when another account is asked, its
            label marks "(another account)" in `--warning`.
      - [x] Low: the field only turns its border the accent ([finding
            10](reviews/2026-12-02-the-box-that-asks-for-a-password.md#10-the-fields-ring)):
            `dialog.password > input:focus` and `lock > dialog > input:focus`
            ringed 2 px out in the accent, as DESIGN.md rings what the
            keyboard is on.
      - [x] Low: the foot's hint ([finding
            12](reviews/2026-12-02-the-box-that-asks-for-a-password.md#12-the-foots-hint-is-an-instruction-and-its-flash-goes-by-itself)):
            `Esc cancels` at the foot beside the buttons, the key drawn as a
            key (or named in words per `appearance.key_names`) in `--text-dim`;
            no flash.
- [ ] Low: four things smaller than 24 by 24
      ([finding 18](reviews/2026-11-26-accessibility-design-wcag.md#18-four-things-are-smaller-than-24-by-24)).
- [x] Low: reduced motion leaving two things moving
      ([finding 19](reviews/2026-11-26-accessibility-design-wcag.md#19-reduced-motion-leaves-two-things-moving)):
      with `reduce_motion`, the lock screen's time and what is under it
      are in their places as they fade in, and the windows set aside on a
      workspace left are back at once; ACCESSIBILITY.md says which
      motions the theme does not time.
- [x] Low: what Enter starts in the launcher following a pointer that did
      not move
      ([finding 20](reviews/2026-11-26-accessibility-design-wcag.md#20-what-enter-starts-follows-a-pointer-that-did-not-move)):
      a row that comes under the pointer as the launcher changes size is
      not chosen by it until it has moved 4 units from where it was.
- [ ] Low: words that are the house's own, and two spellings
      ([finding 23](reviews/2026-11-26-accessibility-design-wcag.md#23-words)).
- [x] Low: fifteen things ACCESSIBILITY.md does not list as not there yet
      ([finding 24](reviews/2026-11-26-accessibility-design-wcag.md#24-what-is-listed-as-not-there-yet-leaves-out)):
      each is in its list now, with what there is today; the time for a
      double click, a setting since, and Caps Lock on the lock screen
      are under what there is.
- [x] Low: documents that say more than is so
      ([finding 25](reviews/2026-11-26-accessibility-design-wcag.md#25-documents-that-say-more-than-is-so)).
      Qualified DESIGN.md (urgent mark and focused notification ring,
      slow sun/night-light transitions vs 300 ms movement, overview `+`
      and calendar arrows without tooltips) and ACCESSIBILITY.md (fixed-height
      clipping at large font sizes, ADR 125 Alt+Tab switching, and
      portal question ring already built); fixed `palette.rs`'s comment
      naming the third titlebar button the second.
- [ ] The session walked through by hand, which the review could not
      do: the keyboard alone from logging in to logging out; Orca with
      one program of GTK and one of Qt; a screen of 1366 by 768 at a
      scale of 2; and the theme at 22pt.
- [ ] Accessibility as a dimension of its own in the review routine,
      where it is one word among those of "experience".

Hardware and performance:

- [ ] A window that fills the screen shown without being copied (direct
      scanout), and the refresh rate following it (VRR).
- [ ] Touch screens and drawing tablets.
- [ ] Wide colour and HDR: a screen that can show more than sRGB, or
      brighter than white, driven so, and a program that draws for it
      shown as it drew. What it takes:
      - programs told what each screen can show, and saying what colours
        and brightness they drew in, through `wp_color_management_v1`,
        whose description `wayland-protocols` already carries (staging);
      - the screen told, through its connector's `Colorspace` and
        `HDR_OUTPUT_METADATA`, that it is sent HDR (PQ, BT.2020), and
        driven at 10 bits or more;
      - the session composed in a space wide and deep enough for both,
        what was drawn for sRGB, the panel, titlebars and most programs,
        brought into it at a brightness of the user's choosing, and what
        is brighter than the screen can show tone-mapped to fit;
      - pictures of the screen and sharing it, which programs expect in
        sRGB, mapped back down, and the colour picker reading what was
        drawn, not what was sent;
      - a setting for it, each screen's own, off unless the screen says
        it can and the user says so.
      Waits on Smithay, which has no handler for the protocol, composes
      in 8-bit sRGB, and sets neither connector property. Night light
      (stage 4) warms a screen through its gamma table, which an HDR
      screen needs for its own curve: there it is to warm the picture as
      it is composed instead.
- [ ] Measured: what an idle session costs, and how long a frame takes.
- [x] The third priority as a gate: `quiet::` holds that a session with
      nothing changing, a window open, draws nothing, has nothing due to
      wake it, and keeps nothing it allocates, turn after turn; and that
      a turn allocates no more than it does today, 42 times then.
- [x] `sync` allocating nothing for a window with no frame of ours on a
      turn in which no window came or went: what it builds in is kept
      from turn to turn, the screens' names are kept rather than copied
      out of Smithay to work out which comes first, and nothing is put
      aside for titles when there are none.
- [x] What programs written for X11 are told worked out only when the
      configuration or the scale has changed, not on every turn to find
      it the same; a program written for X11 costs a turn with nothing
      changing no more than any other.
- [x] A frame's titlebar known again at no cost when it looks as it did:
      asked of what it was painted as, part by part, rather than of a new
      copy of all of it, its tabs' looks worked out in the room they had,
      and its shadow not placed again where it is.
- [x] Whether a screen is given over to windows filling it asked of the
      domain without listing every workspace (`Desktop::shows_tiles`), the
      dims of the sealed prompt kept up to date without a list of the
      screens, and a screen's name borrowed, not copied, to draw its glass.
- [x] The strips a window is cut into for its frame's rounded corners
      kept with the frame, and worked out again only when the frame, the
      window or the radius changes, rather than twice a turn.
- [ ] Every program that loads the configuration woken by whatever is
      made, taken away or renamed beside its directory, as in `~/.config`
      as each program there saves a file by renaming: since the watcher
      watches the directory it is in for it being replaced (ADR 3), to do
      nothing. Found on 23 November 2026, when it made the two tests that
      count the loop's turns while no descriptor is left fail on a busy
      `/tmp`, where each test's configuration was then; it is now in a
      directory of its own. inotify cannot watch one name in a directory
      alone, so the cost is to be weighed against what the watch catches,
      or the watch made on the directory itself only, with what is lost
      where it is replaced said in the guide.
- [ ] A turn with nothing changing allocating nothing, the gate's ceiling
      lowered as each goes. With one window in a frame of ours, as `quiet::`
      has it since the X11 work showed the frame was being left out, 13:
      10 in drawing, where what is drawn is made anew each time, as lists
      of elements, much of it Smithay's for what the program drew, which
      keeping them from frame to frame would take a rework of drawing and
      part of it Smithay's; and 3 in the turn before it, Smithay's
      refreshing of the space among them, which waits on Smithay.
- [ ] What is claimed of speed made by a script, and each number kept
      with the commit, the card, its driver and how many runs it is of.
- [ ] A window on another desktop (the nested backend) that does no work
      when nothing changes. It draws again at each frame of the host's,
      as the swap paces it, and swaps a frame where nothing changed: 7%
      of a core under WSLg with nothing moving. The hardware backend's
      way, a frame said to have gone only while something waits for one,
      would do, with what the window is told of the host's frames.
- [ ] The panel reading its configuration again at every turn while it
      cannot watch it, as where there is no `~/.config/omorfos` at all:
      each motion of the pointer and each frame makes a watcher and
      reads the whole configuration again (`Following::refresh`, called
      from `Panel::learn`). The notifications and the wallpaper call it
      at each turn too. The task manager's window reads it at most once
      a second then (`omorfos_shell::theming::Theming`, ADR 138); the
      others to be looked at for the same.

Reports and recovery:

- [ ] Programs that let a failed wait pass for a wake-up. The panel, the
      notifications, the wallpaper, the launcher, the lock screen and
      `omorfos-ask` each wait with `let _ = poll(..)`, so a wait the
      kernel keeps refusing would have them turn without rest; the task
      manager's window waits again where it was interrupted and ends,
      saying why, on any other failure (`sleep` in
      `crates/omorfos-tasks/src/window/client.rs`). The others to do the
      same.

- [x] `omorfosctl report`: the versions, the graphics cards, the
      configuration, the end of the session's logs, which the holder now
      keeps, this login's and the one before's, in
      `~/.local/state/omorfos` (ADR 60), and the state the IPC socket
      gives, gathered into one text for the user to look over before
      handing it on. Window titles and paths in the home are left out
      unless `--whole` is given, and nothing is sent anywhere. Made
      without a compositor too.
- [x] What the report lacked: a path elsewhere that names the user, as
      a mount under `/media`, left out after the parts before it; the
      journal's last thousand lines of this login, or of the user since
      the computer started where the login is not known; and a login's
      log kept within 8 MiB by the holder, cut to its last 2 MiB (ADR 60).
- [x] A user whose name is also a common part of the system's paths, as
      `share` or `bin`, named in a report only where the user's own disks
      are mounted, under `/media`, `/run/media` or `/mnt`, and not in
      every `/usr/share`.
- [ ] Known gaps in the report: the journal's lines of this login are all its programs', not
      only omorfos's; and a line written in the moment the log is cut is
      lost, or put before what was kept.
- [ ] The report does not know its login where the program it is run
      from does not, found by hand on 17 November 2026: a terminal that
      the user's systemd starts, as ghostty is, has no `XDG_SESSION_ID`,
      so the report run in it gives "The journal, the user's since the
      computer started" in place of this login's. It is to ask the
      compositor, or logind, which login it is of.
- [ ] The user's name by itself, and the computer's, left out of a
      report unless `--whole` is given (decided on 17 November 2026).
      Only paths are left out today, so the journal's lines of `sudo`,
      `pkexec` and PAM name the user, and every line of the journal
      names the computer.
- [x] What `gpg-agent` gives the pinentry to say kept out of the
      session's log, and so out of a report (seen by the maintainer on
      22 November 2026): for a smartcard it names whose card it is and
      its number, and for a key its owner's name and address. It was
      passed to `omorfos-ask` for the log alone, and is passed no more.
- [x] The screen kept lit while the compositor is started again (ADR
      60): the holder holding the screen's device, so that the last frame
      stays until the next compositor draws over it. The hardware
      backend's, which no test runs. Built as the picture kept through a
      change of compositor, under stage 3.

Programs written for X11:

- [ ] The X server kept when the compositor is started again, and the
      windows written for X11 with it (ADR 60), an item of its own as
      the maintainer decided on 24 November 2026 (#124): the X server is
      the compositor's today and goes with it. A Wayland program too may
      lose its connection, even without an X window. To keep the X server,
      it would be held as the socket of
      Wayland is, and taken up by each compositor as its window manager;
      but Smithay's window manager takes up only windows made after it
      starts. Waits on: Smithay. Weighed against the rest before it is
      begun.
- [x] A new version waits for connections to the X server, not just
      windows. A restart by hand is refused while they are in use.
      Ask the kernel before stepping down, without waiting on the X
      server (ADR 60). A connection made after that check can still
      be lost, as can one held through a crash.
- [ ] Count connections from another network namespace too when
      there is no X window. A short connection of our own to set
      resources can also delay an update or refuse a restart by hand.
- [ ] Known gap, found on 20 November 2026 and not yet seen happen: a
      paste from a program written for X11 into one written for Wayland
      that is under way as its X server ends. Smithay leaves the
      transfer's pipe in the event loop when the window manager is
      dropped, held open while its source waits, so the Wayland program
      reading it waits for an end that does not come; and cannot be asked
      whether a transfer is under way, so the compositor cannot tell when
      a manager it let go of may go. What once made this end the
      compositor, `xwm_state` asked for a manager that was gone, is the
      high finding of the review of pull requests 44 to 48. To do: once
      Smithay closes a dropped transfer's pipe, or says whether one is
      under way, drop the manager let go of when nothing of it is left,
      and have a test end an X server in the middle of a paste. What
      Smithay leaves in the loop is in `docs/UPSTREAM.md`.
- [ ] Dialogs kept with the window they belong to, and docks, splash
      screens and the like treated as such.
- [ ] The X server started when first asked for. Waits on: a change in
      Smithay, which is worth offering to it, as is the fix for what it
      leaves unsent (ADR 27).

Known gaps carried forward:

- [x] During a resize from the left or top edge, the window's content can
      lag the frame by a frame or two, until a window that changes size
      does so smoothly (stage 4, "Movement"): its last picture is now
      stretched to the frame until it has drawn, where windows change
      over a time (ADR 72).
- [x] Dragging and dropping between applications, which works through
      Smithay's defaults, tested through two real clients (`drag_and_drop::`):
      text dragged from one and dropped on the other arrives, and both are
      told the drop was taken; one let go where nothing takes it is given
      back.
- [x] The picture a program drags something with drawn under the pointer
      while it drags, where the program has it hang, and gone once it is
      let go: Smithay hands it over and leaves the drawing to the
      compositor, which drew nothing.
- [x] A picture dragged that moves told when to draw its next, as the
      pointer's is; and what is dropped to be moved, rather than copied,
      told to its program as moved, which a file manager lets go of what
      it moved by, tested.
- [ ] Known gaps in dragging and dropping: no test drags between a
      program written for X11 and one written for Wayland.
- [x] Two tests that failed only sometimes, both mended on 20 October
      2026 and found so on 15 November: what a program written for X11
      asks of a window not on the desktop is now waited for until it is
      heard (`a066bea`), and the region it reaches was covered in each of
      five coverage runs of `x11::`; and the launcher run by itself waits
      30 seconds by the clock for the program it starts (`fb49475`), where
      some five seconds of turns had been too few on a busy runner. Neither
      has failed in the nightly stress since, some 780 runs of the whole
      suite, nor in 400 runs of the launcher's, four at a time.
- [x] A program the compositor ends by its number, as a keeper retired
      after a new one takes over or a component that is to be started
      anew, could have ended already, and its number been given to
      another process, which would then have been sent `TERM` instead. It
      is now asked only while it is a child not yet waited for, whose
      number cannot be another's, or, kept from a compositor before,
      through the pidfd held for it.
- [ ] Protocols that let another's dock or bar manage windows and
      workspaces (`ext-workspace`, foreign-toplevel management). Waits on:
      people wanting to bring their own, as ours use the IPC socket.
- [ ] Programs written for X11 under WSL, where `/tmp/.X11-unix` is
      WSLg's and read-only: tried by hand on 22 November 2026, that was the
      one error, and glass was blurred, not solid, on llvmpipe and on
      Direct3D 12's Mesa alike. Meanwhile the guide says to start omorfos
      under `bwrap` with a directory of its own there (`docs/guide/wsl.md`).
      Waits on: Smithay listening on the abstract socket alone where the
      directory cannot be written to (`docs/UPSTREAM.md`). Tried by hand
      at the same time, a window under WSLg ended at its first frame where
      nothing changed, as Mesa will not swap a window it is not drawing
      into, and a blur had drawn elsewhere since; that is fixed.

A way in:

- [ ] A login screen of our own, in place of GDM, SDDM or LightDM: who
      is logging in, their secret, and which session. Long term. It is
      to be a greeter for `greetd`, which is the small service that
      checks the secret and starts the session, so that nothing of ours
      runs as root (ADR 35). It runs on the compositor itself, wears the
      design language, and shares what asks for a secret with the lock
      screen, and the on-screen keyboard (stage 7) with it.
- [ ] The lock screen and the login screen made from one template and
      one theme, so that what is unlocked looks as what was logged into:
      the same parts, the same layout of time, face, name and field, and
      the same `theme.css` rules for both. Each with a wallpaper of its
      own, set apart from the desktop's: the pictures, directories,
      slides, fit and fade of `wallpaper`, under a setting of their own,
      and the desktop's when that is not set. The lock screen's can come
      first, as it reads the user's configuration; the login screen's is
      the system's, in `/etc`, since the greeter runs as a user of its
      own and may not read anyone's home.

How the project is run, as learnt in part from Vela's:

- [x] Tests that need a graphics card reported as ignored, with that as
      the reason, where none is asked for, as in CI, and not as passed.
- [x] The workflows checked by `zizmor` in CI, for what lets a pull
      request or a release run what it should not.
- [x] `SECURITY.md`, a private way to report a vulnerability, and a
      form for reporting a bug that asks for what one needs.
- [x] The links between the documents checked in CI, without the
      network: each relative link in a Markdown file leads to a file or
      directory that is there, and to a heading in it where it names one,
      as GitHub makes them (`crates/omorfos-config/tests/links.rs`, among
      the tests every gate runs). Links elsewhere are not followed.
- [x] What a version promises written down (ADR 73, and in
      `RELEASING.md`): what someone else writes down or starts by name,
      the configuration's files and keys, the theme's parts, states and
      variables, the IPC protocol, `omorfosctl`'s commands, JSON and exit
      codes, the programs' and the IPC socket's names, and where the
      session's log is; not what only a person reads, nor the defaults,
      whose changes are said in the changelog all the same.
- [x] CI that finds a breaking change not marked as one, in the
      configuration: `schemas/promised.txt` lists each key by its path and
      each value by name, made from the schemas, and a commit that takes
      a line away from it without `!` or a `BREAKING CHANGE:` footer
      fails `Promises kept` (ADR 73).
- [ ] Known gaps in finding breaking changes: a key whose type narrows,
      as a number made a word, keeps its line; the theme's parts, states
      and variables, the IPC protocol and `omorfosctl`'s JSON are not
      listed yet.

What a user reads, asked for after trying the overview, so that what
there is can be found without reading the source (looked at on
2026-11-12: only `omorfos`, `omorfos-hold`, `omorfos-relay` and
`omorfosctl` answer `--help` with help, and two more with a line of
usage; there are no manual pages; the guide is `CONFIGURATION.md` alone):

- [x] Every program answers `--help` and `-h` with what it is, how it is
      started and what it takes, and `--version` and `-V` with its
      version, and does nothing else, wherever among its arguments it is
      asked: where `omorfos-panel`, `omorfos-launcher`, `omorfos-wallpaper`,
      `omorfos-notifications`, `omorfos-clipboard`, `omorfos-ask`,
      `omorfos-pinentry`, `omorfos-recording`, `omorfos-lock`,
      `omorfos-session`, `omorfos-screenshot` and the portal started as if
      run, `omorfos-lock` trying to lock the session. One way for all,
      `omorfos_ipc::help`, each program saying what it is, how it is
      started and who starts it, laid out as `omorfosctl`'s is: the
      commands and options of `omorfos-session`, `omorfos-screenshot` and
      `omorfos-lock` each with what it does, and examples, kept within 80
      columns; and a test of each that it answers, run where starting
      would fail.
- [x] `omorfosctl action` alone lists every action, in groups, with what
      it takes and what it does, from one list in `omorfos_ipc::actions`
      that a test holds to every action the configuration promises; and
      an action given one word, as `tile left`, is built as keys.yaml
      takes it, where it was refused.
- [x] A manual page for each program, `omorfos(1)`, `omorfosctl(1)` and
      the rest, and for the files a user writes in section 5,
      `omorfos-config(5)` for `config.yaml` and `omorfos-keys(5)`,
      `omorfos-rules(5)`, `omorfos-menu(5)` and `omorfos-theme(5)`, made
      from what `--help` and the schemas say, so that the two cannot
      disagree, and kept in `man/` by tests that make them again (ADR 77).
      Installed by `make install`, the `.deb`, the AUR package and the
      release's tarball, which a test checks, with a page for every program
      and every page a page points to. Doing so found the `.deb` without
      `omorfos-pinentry` and the tarball without `omorfos-hold` and
      `omorfos-relay`, now in both, which the same test checks.
- [x] The built-in bindings in `omorfos-keys(5)`, and the built-in menu in
      `omorfos-menu(5)`, before the keys, written as the files would write
      them, each binding with what its action does; a test reads each
      back as the same binding or menu. The schemas now give the defaults
      of the keys that take a number within bounds, which they had left out.
- [x] The guide lists the built-in bindings in a table of their own, made
      from them by the test that makes the manual pages, in place of the
      keys its table of actions named by hand.
- [x] `omorfosctl` completes on Tab in bash, zsh and fish (#248, ADR
      124): its commands and options, the actions and the words they
      take, a program after `action spawn`, and the keys of `config.yaml`
      after `config set` with their values, in zsh and fish each key and
      value with the first sentence its schema says of it, and each command,
      option and action with what it does; made from its `About` and the
      schemas by the test that makes the manual pages, kept in
      `completions/`, and installed by `make install`, the `.deb`, the AUR
      package and the release's tarball.
- [ ] The other programs' completions on Tab, made from their `About` as
      `omorfosctl`'s are (ADR 124).
- [x] Super is the desktop's (ADR 78): a chord with it that nothing binds
      reaches the program as Ctrl, as Cmd does on macOS (Ctrl+Shift in a
      terminal, by `keyboard.terminals`), unless `keyboard.super_as_ctrl`
      is off. The switcher on Super+Tab as well as Alt+Tab, the tabs of a
      group on Super+\`, fullscreen and new workspaces on Super+Ctrl, so
      that find and a new window are the program's, and the overview on
      the Mission Control key, F3 on a MacBook.
- [x] `keyboard-shortcuts-inhibit`: a virtual machine, a remote desktop
      or a game that asks is given every key, Super among them, while its
      window has the keyboard, with a notice; `Super+Escape` takes them
      back until it asks again (ADR 78).
- [x] The guide split into `docs/guide/`: a first page for the first
      login (what is there, the keys that matter, which a test holds to the
      built-in bindings, where the files are, how to bind what has no
      key), a page for each file and each part of the desktop, and what to
      do when something is wrong; installed whole by every packaging,
      which a test checks.
- [x] The guide's pages put where a user looks for them: `config.yaml`'s
      page holds its settings, and links to a page of its own for the
      screens and to the windows' page for workspaces, fullscreen and
      tiles, which it told of at length; the theme's page has the
      built-in theme folded away, so that it begins with what to change.
      The prose of each page is still as it was written.
- [ ] A change to a dependency read by a reviewer of security: one made
      by hand, at handover, and Dependabot's updates, which go by the
      `dependencies` skill, before they are merged. No reviewer reads
      either today, and no reviewer's file says what to look for in one:
      `review-security` is told of what a program, a peer or a file can
      make omorfos do, not of what a crate's build script can do on the
      machine that builds, or an action with the workflow's permissions.
      What holds a dependency meanwhile is the gates, `cargo deny` and
      `zizmor` among them, the actions' lockfile, and the seven days
      Dependabot waits before it offers a new version, which it does not
      wait when the update mends a vulnerability. A step for Dependabot's
      updates was drafted on 4 December 2026 and found wanting before it
      had been tried: the head that was read has to be the head that is
      merged; both versions of a crate have to be on the machine for a
      reviewer to say what changed between them; an action that is new
      has no commit before it to compare; a merge moves `main` under the
      pull requests still open; and a major version is built here before
      its build script is read. To be designed as one thing, tried on a
      real pull request, and only then written into the reviewer's file,
      the table of `handover` and the skill.

Reviews, and what is still to decide (asked for on 14 November 2026):

- [ ] Whether the `unsafe` there still has to be: `omorfos-shm` and
      `omorfos-pipewire`, each against the safe ways its dependencies
      offer by then, with the checks of `docs/UPSTREAM.md` run; and each
      that can go, gone. Looked at on 15 November 2026: `omorfos-shm` has
      none since ADR 115, but reaches a program's memory through `/proc`
      for want of a safe write, asked of Smithay as Smithay#2288; the
      sixteen blocks of `omorfos-pipewire` all wait on the PipeWire
      bindings, asked of them as pipewire-rs#124. Open until either
      answers.
- [ ] The standards omorfos does not follow, and those it should take
      up: freedesktop.org's and Wayland's, the portals', the
      accessibility ones, the desktop entries' and the icon themes', the
      base directories' and the trash's, and the like, each listed with
      whether omorfos follows it, should, or has a reason not to.
- [ ] A review of the codebase, of how fast it is, and of how secure,
      by a stronger model than writes it, as Mythos 5.2 or Fable 5.2; what
      it finds fixed or put on this roadmap.
- [x] What other applications a desktop needs with it, beyond stage 7:
      decided on 15 November 2026, and added to stage 7: a calculator,
      one player for sound and video rather than two, a camera, a sound
      recorder, and a text editor last; a magnifier and a narrator are
      accessibility's, above.
- [ ] Stage 7's applications installable on any desktop, as GNOME, KDE
      or Xfce, and not only under omorfos: Files, the task manager, the
      image viewer, and those marked standalone in stage 7, packaged each
      by itself, needing nothing of omorfos's session.
- [ ] The configuration made clean: the defaults made really good and
      polished, with the review of the defaults (stage 4); then how the
      files are laid out and written. One `config.yaml`; a file for each
      part (`omorfos/bar.yaml`, `omorfos/files.yaml`,
      `omorfos/wallpaper.yaml`); or files read in the order of their
      names, each laid over the ones before it, as `00-config.yaml`,
      `01-config.yaml`, `99-config.local.yaml`; and whether Settings and
      the welcome card write the user's files at all, or keep what is
      chosen elsewhere until it is exported. The aim: not everyone cares
      for the files, and those who keep them, in git, want them changed
      only by themselves, holding nothing more than they set, so that a
      commit stays small. What is decided may change where ADR 81 has
      programs write. What is chosen is then exported, to standard output
      only, so that writing it to a file is the user's own doing, as
      `omorfosctl config export > ~/.config/omorfos/config.yaml` (the
      command's name and place to be settled): by default only what
      differs from the defaults, every default left out, so that the file
      stays small; with `--full`, everything, with comments, examples and
      the values each may take, for whoever wants the whole of it.

Reaching people:

- [x] The README put right: what omorfos is now, how to build, install
      and try it, and where the guide, the roadmap and the decisions are.
- [ ] Pictures of it in the README, once it wears the design language.
- [ ] A first release, which is also the first real test of the release
      pipeline (see [RELEASING.md](RELEASING.md)). Tried here first: the
      `.deb` and the tarball made from a release build as the workflow
      makes them, which found the tarball failing on the PAM service
      `omorfos-lock` beside the program of that name, now in `pam.d/`;
      and release-please set to start at 0.1.0, where it would have made
      a first release 1.0.0. What is left is the maintainer's: merging
      release-please's pull request, and watching the workflow build it.
      Not before the two high findings of the review of 26 November 2026
      are put right (above, under "Accessibility"), and what they left:
      no release of any kind is made while either stands. Both are, and
      what was found left of them on 2 December 2026, #307 of the lock
      screen among it.
- [ ] After the first release: the gates run in CI, and `main` moved on
      by a merge queue only once they pass, so that a push no longer waits
      for the coverage gate on the maintainer's machine; a failure is then
      found some minutes after a push rather than before it (ADR 96,
      "Alternatives").
- [x] The shell in the user's language, Polish first: the mechanism
      (ADR 79), Fluent's messages in `i18n/<language>/<program>.ftl` of the crate, built
      in, the language the environment asks for with English beneath it a
      message at a time, and CI holding every language to the English (no
      message unknown to it, no value it is not given, every plural form
      the language has). The panel is the first program to speak through
      it, in English and Polish, the Polish by a machine and marked so.
- [x] The lock screen's words through `omorfos-i18n`, in English and
      Polish: its power buttons and what they ask, who keeps the machine
      from sleeping, and a password that was not right. What the fingerprint
      reader and a security key say is said in our words too: PAM's modules
      speak English to a program that has not set its locale, which needs
      `unsafe`, and pam_u2f has no translations at all.
- [x] The boxes that ask for the administrator's password and GnuPG's
      passphrases, through `omorfos-i18n`, in English and Polish, in the
      language the session is in as polkit is told it; what polkit asks
      for is polkit's, in the language it speaks.
- [x] `omorfos-session`'s notices through `omorfos-i18n`, in English and
      Polish: the volume, the microphone and the brightness, the radios and
      aeroplane mode, and a machine that woke unlocked.
- [x] The compositor's window menu, the pictures of where a window may
      go, and the question whether to keep the screens as the display key
      has them, through `omorfos-i18n`, in English and Polish.
- [x] The compositor's notices through `omorfos-i18n`, in English and
      Polish: of its own new versions, its locker and X server stopping,
      glass drawn solid, a program refused a role or given every key, and
      what the mark of a screen being recorded says. What it says of a
      mistake in the configuration, which names its keys and values, is
      English, as the configuration's own diagnostics are.
- [x] "About omorfos" and the list of problems through `omorfos-i18n`, in
      English and Polish: what the computer has, the headings of what
      omorfos is made with, its version and licence, and the button that
      copies, whose text for a bug report stays English.
- [x] The built-in root menu's labels in the user's language, which are
      the configuration's defaults, through `omorfos-i18n`, in English and
      Polish; and so an entry of `menu.yaml` named and doing just as one of
      them. The notifications program says nothing of its own but what
      programs send it.
- [ ] Nice to have: what the programs and the files say of themselves in
      the user's language, from one set of messages made into each of
      `--help`, the manual pages, the completions on Tab (ADR 124) and, if
      omorfos is given web pages, those, so that a translation is written
      once and the four cannot disagree, as `--help` and the manual pages
      already cannot in English (ADR 77). All of it English for now. What
      is to be translated is written in the code: the programs' `About`,
      and what each key and value of the files is, in the comments on the
      configuration's types that the schemas are made from; it would become
      messages in `.ftl` files, with a test that every program, command,
      option, key and value has one, and the schemas, the pages and the
      scripts made from them. The completions need no new binary for a new
      language: a script would hold each and choose by `$LC_ALL`,
      `$LC_MESSAGES` or `$LANG` at each Tab.
- [x] The launcher showing applications by their names in the user's
      language, as their desktop entries give them (`Name[pl]`), and what
      they say of themselves (`Comment[pl]`), matched by the locale as the
      Desktop Entry Specification matches it. A name is found by what is
      shown; the English one, and the names the portal gives the programs
      that ask it for something, wait for the items they belong to.
- [ ] Someone who speaks Polish reads its files, and becomes their owner
      in `CODEOWNERS`.
- [x] A guide for someone who has just logged in for the first time, and
      a first run that is not an empty screen: `omorfos-welcome`, a card
      shown at the first login and from the menu's **Welcome**, with what
      the keys that matter do as `keys.yaml` has them, and the wallpapers
      that come with omorfos and light or dark to choose from, each saved
      to `config.yaml` as it is chosen (ADR 81), in English and Polish.
      It is drawn with the launcher's parts of the theme; parts of its own
      wait for a reason to look different. In steps, as the maintainer
      asked on 14 November 2026: a welcome with the mark, the keys,
      light, dark or with the day as small pictures of the desktop, a
      wallpaper, and the applications that open what, read from
      `mimeapps.list` and not yet chosen there; Skip, Back and Next on
      each, its buttons as a question's. The close button it had in its
      corner was taken out on 18 November 2026, as the maintainer
      asked: it looked out of place, and Skip does what it did.
- [ ] Packages beyond `.deb` and the AUR.

How functional the code is, and how solid that makes it, reviewed on
22 November 2026 as the maintainer asked
([reviews/2026-11-22-how-functional-it-is.md](reviews/2026-11-22-how-functional-it-is.md)):
a functional core inside an imperative shell, solid where the data is
modelled and fragile where a state is spread over fields that must
agree. Eight small faults were put right the same day, each in a pull
request of its own; what is larger, in the order worth taking:

- [ ] Medium: one flag, `fullscreen`, says both fullscreen and tiled, so a
      tiled window cannot go fullscreen as ADR 39 promises; an enum on
      `Group` and `Frame` in its place ([the review of how functional it is](reviews/2026-11-22-how-functional-it-is.md#on-the-roadmap), item 1).
- [ ] Medium: each component's Wayland globals as one `Globals`, gathered
      once and naming what is missing, in place of 54 `Option`s ([the review of how functional it is](reviews/2026-11-22-how-functional-it-is.md#on-the-roadmap), item 2).
- [ ] Low: one `Now` of the instant and the wall clock given to `refresh`,
      `deadline` and what starts a timer, so that nothing decides by
      reading the clock itself ([the review of how functional it is](reviews/2026-11-22-how-functional-it-is.md#on-the-roadmap), item 3).
- [ ] Low: the X server's life as one enum in place of six `Option`s, and
      `manage_x11` a function from one state to the next ([the review of how functional it is](reviews/2026-11-22-how-functional-it-is.md#on-the-roadmap), item 4).
- [ ] Low: the relay given the time in `step`, so its grace and its pause
      are tested without waiting ([the review of how functional it is](reviews/2026-11-22-how-functional-it-is.md#on-the-roadmap), item 5).
- [ ] Low: the relay's maps of what is told of an object emptied by one
      `forget` ([the review of how functional it is](reviews/2026-11-22-how-functional-it-is.md#on-the-roadmap), item 6).
- [ ] Low: the clipboard keeper deciding on its main thread alone ([the review of how functional it is](reviews/2026-11-22-how-functional-it-is.md#on-the-roadmap), item 7).
- [ ] Low: states spread over pairs of fields made one each, in the relay,
      the portal, the screenshot, the panel and the holder ([the review of how functional it is](reviews/2026-11-22-how-functional-it-is.md#on-the-roadmap), item 8).
- [ ] Low: a screen counted locked once its frame is shown, not drawn
      ([the review of how functional it is](reviews/2026-11-22-how-functional-it-is.md#on-the-roadmap), item 9).
- [ ] Low: `clippy::indexing_slicing` turned on, crate by crate, from
      `omorfos-core` out ([the review of how functional it is](reviews/2026-11-22-how-functional-it-is.md#on-the-roadmap), item 10).
- [ ] Low: `Config.scheme` and `theme` private, worked out in one place
      ([the review of how functional it is](reviews/2026-11-22-how-functional-it-is.md#on-the-roadmap), item 11).

What the coverage gate leaves out, reviewed on 23 November 2026 as the
maintainer asked
([reviews/2026-11-23-what-the-coverage-gate-leaves-out.md](reviews/2026-11-23-what-the-coverage-gate-leaves-out.md)):
the seven files ADR 2 excludes are 2.7% of the code that is not tests,
and hold about seventy decisions ADR 2 says they do not, most in the
hardware backend; in the order worth taking:

- [ ] Low: nothing stops a decision being put into an excluded file
      again
      ([finding 11](reviews/2026-11-23-what-the-coverage-gate-leaves-out.md#11-nothing-stops-a-decision-being-put-into-an-excluded-file-again)):
      a test that counts the branches of each file ADR 2 excludes,
      parsed with `syn`, against a blessed budget, and fails where the
      coverage alias, ADR 2's table and the budget differ. First, so
      that the rest only bring the budget down.
- [ ] Medium: back from another virtual terminal, a screen that is to be
      off is not turned off again
      ([finding 2](reviews/2026-11-23-what-the-coverage-gate-leaves-out.md#2-back-from-another-virtual-terminal-a-screen-that-is-to-be-off-is-not-turned-off-again)):
      small: on activation, `dark` and `lit` are taken as not known, so
      the next turn applies them.
- [ ] Medium: a screen that could not be drawn on is not tried again
      until something else wakes the loop
      ([finding 1](reviews/2026-11-23-what-the-coverage-gate-leaves-out.md#1-a-screen-that-could-not-be-drawn-on-is-not-tried-again-until-something-else-wakes-the-loop)):
      what each screen is in as one plain type in `backend/mod.rs`,
      saying what to do; a failed draw sets the timer the tick does.
- [ ] Medium: what the session tells D-Bus and systemd as it starts,
      starts again and ends is not tested, nor that its values stay
      arguments to the shell
      ([finding 4](reviews/2026-11-23-what-the-coverage-gate-leaves-out.md#4-what-the-session-tells-d-bus-and-systemd-as-it-starts-starts-again-and-ends-is-not-tested-nor-how-the-values-reach-the-shell)):
      plain functions returning `Command`.
- [ ] Medium: how a wheel, a pointer that reports positions and a
      touchpad's gestures become input is decided only where no test
      reaches, though ADR 2 says it is covered
      ([finding 3](reviews/2026-11-23-what-the-coverage-gate-leaves-out.md#3-how-a-wheel-a-pointer-that-reports-positions-and-a-touchpads-gestures-become-input-is-decided-only-where-no-test-reaches)):
      `on_input` into a covered module, or first two plain functions;
      ADR 2's row put right.
- [ ] Low: a blur by the card's shader that fails leaves what it had
      drawn so far behind glass
      ([finding 9](reviews/2026-11-23-what-the-coverage-gate-leaves-out.md#9-a-blur-by-the-cards-shader-that-fails-leaves-what-it-had-drawn-so-far-behind-glass)):
      glass, which is covered, does not draw it.
- [ ] Low: the nested window's empty frame, added on 22 November, is
      decided where no test reaches
      ([finding 7](reviews/2026-11-23-what-the-coverage-gate-leaves-out.md#7-the-nested-windows-empty-frame-is-decided-where-no-test-reaches)):
      into a covered function generic over the renderer; ADR 5 to say
      whether a nested drawing error ends the session.
- [ ] Low: what is written to the log, and how often, is decided twice
      where no test reaches
      ([finding 6](reviews/2026-11-23-what-the-coverage-gate-leaves-out.md#6-what-is-written-to-the-log-and-how-often-is-decided-twice-where-no-test-reaches)):
      one `Compositor` method both backends write from.
- [ ] Low: which pointers are touchpads, and when settings are given
      again, is not tested
      ([finding 10](reviews/2026-11-23-what-the-coverage-gate-leaves-out.md#10-which-pointers-are-touchpads-and-when-settings-are-given-again-is-not-tested)).
- [ ] Low: a screen driven in a new mode, and the screens found, are
      given their size, scale, pace, order and names in two copies no
      test reaches
      ([finding 5](reviews/2026-11-23-what-the-coverage-gate-leaves-out.md#5-a-screen-driven-in-a-new-mode-and-the-screens-found-are-given-their-size-scale-pace-order-and-names-in-code-no-test-reaches)).
- [ ] Low: a layout of the card agreed but not to be had gives no
      memory, where its comment says something else is made
      ([finding 8](reviews/2026-11-23-what-the-coverage-gate-leaves-out.md#8-a-layout-of-the-card-agreed-for-a-shared-screen-but-not-to-be-had-gives-no-memory-where-its-comment-says-something-else-is-made)):
      to be decided which is meant; with the roadmap's item for a card
      in CI.

A review of the project from outside, of 23 November 2026, read from its
documents and not its code, asked for four things that hold when the code
is looked at; the rest it asked for was done already, or is for the
stages it belongs to:

- [x] The relay's reading of what programs send, and what it keeps of
      them, fuzzed: it reads every byte every Wayland program sends, and
      is the parser most open to them. `messages` fuzzed its reading and
      keeping already, message by message, but never what comes from a
      socket: a message in pieces, the descriptors beside it, and the
      bounds on what is kept to be written. `link` drives the relay's
      link for a program as the relay does, over sockets, with
      descriptors.
- [x] Arbitrary sequences of what can be done to windows, workspaces and
      screens, run against `omorfos-core` and the desktop checked to be
      whole after each: as a fuzz target, which needs no new dependency.
      `desktop` adds and takes away windows and screens, moves, tiles,
      arranges, attaches and focuses windows, and switches and slides
      workspaces, checking after each that every window is listed once,
      in a frame that holds it, on a workspace and a screen there are,
      that each screen shows a workspace it has, and that at most one
      window has the keyboard. Ten minutes found nothing.
- [x] Who may use the IPC socket, written down in `SECURITY.md`: any
      program of the user's outside a sandbox may have programs started,
      windows closed and the clipboard written, which is no more than it
      can do as the user, and a sandbox reaches the socket only if given
      `xdg-run`. Requests held to a role, should components of others
      come, to be weighed then. Written down under "Who is trusted",
      with what was found in writing it: a peer may `spawn` a program
      with any role, which is no more than writing `keys.yaml` gives it,
      and a sandbox given write access to `~/.config/omorfos` is as good
      as outside it.
- [x] How long frames take kept over time by the compositor, its middle
      and its slowest, for `omorfosctl frames` to say, in place of the
      last frame alone, which measuring glass on 23 November needed a
      sampler written for. Each screen keeps its last 256 frames' times,
      written over in a ring held once, and `frames` says the middle and
      the slowest of them beside the last; `omorfosctl frames` prints
      them.

The review of 23 November 2026, of the whole tree for safety, speed and
use, by eight reviewers at once, is written up in
[reviews/2026-11-23-the-whole-tree-for-safety-speed-and-use.md](reviews/2026-11-23-the-whole-tree-for-safety-speed-and-use.md),
in the order to take it; each that is put right is a pull request of
its own. It found one high, five medium and four low findings:

- [x] Medium: a lock screen started after a file has gone wrong uses the
      defaults, where the rest of the session uses what it kept
      ([finding 1](reviews/2026-11-23-the-whole-tree-for-safety-speed-and-use.md#1-a-lock-screen-started-after-a-file-has-gone-wrong-uses-the-defaults-where-the-rest-of-the-session-uses-what-it-kept)):
      it starts from the kept copy, for what it offers and how it looks
      (#95).
- [x] Medium: a critical notification can be the one to go when there
      are too many
      ([finding 2](reviews/2026-11-23-the-whole-tree-for-safety-speed-and-use.md#2-a-critical-notification-can-be-the-one-to-go-when-there-are-too-many)):
      the oldest that is not critical goes, while there is one (#100).
- [x] Medium: each refresh looks every window up in two lists, so a
      quiet turn costs as the square of the windows
      ([finding 3](reviews/2026-11-23-the-whole-tree-for-safety-speed-and-use.md#3-each-refresh-looks-every-window-up-in-two-lists-so-a-quiet-turn-costs-as-the-square-of-the-windows)):
      the benchmark first. #102 looked two of them up in maps made anew
      each turn, and was taken back: a window over a framed one no longer
      eased where it was sent, and a turn with nothing changing took as
      long with it as without, measured in an optimised build: 70 µs
      with 32 framed windows and 0.9 ms with 256. The measure is kept, in
      `quiet.rs`, run by hand. Timed part by part, the two lists were not
      what grew: Smithay's `map_element`, which searches and sorts what
      the space holds for each window mapped, was a clean square (2.5 µs
      at 32 windows, 138 µs at 256); and whether a window is private,
      asked by its id twice for each, looked for its frame through every
      workspace. Windows are mapped again only when the space does not
      hold the scene's, in its order and where each was mapped; and how a
      frame is hidden is worked out once, from the frame, as the frames
      are known (`Desktop::hidden`). A turn with nothing changing, framed
      windows: 66 µs at 32, 0.72 ms at 256; windows drawing their own
      frames, 57 to 54 µs and 0.70 to 0.52 ms. Nothing tested that a
      window is told the screen it is on: with the space never mapped
      again, every test passed. One does now.
- [ ] What is left of that: three walks still go as the square of the
      windows, about 0.1 ms at 256 and nothing that shows at 32: the
      frame looked for by each window, the titlebar painted before looked
      for by each frame's tabs (`painted`), and, of windows drawing their
      own frames, whether each that was shown still is (`leave`). The two
      last are tied by `painted` taking what it finds out of the scene
      before, which is how #102 went wrong; changed only with a test of a
      window over a framed one, as #103's.
- [ ] A turn with nothing changing doing about 2.7 µs of work for each
      window, as each is eased where it is, its picture's stretch worked
      out, its titlebar asked whether it looks as it did, its program told
      how it is placed, and Smithay told which screens it is on: the third
      priority says no work when nothing changes, measured first.
- [x] Medium: what is captured is worked out, and written, rectangle by
      rectangle
      ([finding 4](reviews/2026-11-23-the-whole-tree-for-safety-speed-and-use.md#4-what-is-captured-is-worked-out-and-written-rectangle-by-rectangle)):
      measured first, in an optimised build, with 1, 4 and 16 programs
      taking pictures of a window that says 1, 16, 256 and 4096 pixels
      changed. The cost followed the rectangles, about 0.8 µs each for
      each picture, a write of its own: 13 ms a frame with four programs
      and 4096; and sixteen programs were told 65,536 rectangles in one
      turn, more than their connection held, and were let go. Finding
      what is captured by session and screen was not borne out: sixteen
      programs and one rectangle cost 0.1 ms more than one, and is left
      as it is. A picture is now written in, and its program told, no
      more than sixteen rectangles: more are joined row by row, and then
      where they are least far apart, never beyond the rectangle round
      them all; four programs and 4096 take 2.4 ms, and sixteen 7.2 ms.
- [ ] What is left of that: each program taking pictures has Smithay's
      tracker of what changed go through every rectangle a window says,
      most of the 7.2 ms; one tracker for those taking the same drawing,
      measured first.
- [x] Low: the tests' Wayland client took a connection it could not read
      for one with nothing to read
      ([finding 5](reviews/2026-11-23-the-whole-tree-for-safety-speed-and-use.md#5-the-tests-wayland-client-took-a-connection-it-could-not-read-for-one-with-nothing-to-read)) (#98).
- [x] Low: the shell's pictures handed to the compositor without
      checking that their size and bytes agree
      ([finding 6](reviews/2026-11-23-the-whole-tree-for-safety-speed-and-use.md#6-the-shells-pictures-are-handed-to-the-compositor-without-checking-that-their-size-and-bytes-agree)) (#97).
- [x] Low: the relayed clipboard test's last assertion holds whatever the
      keeper does
      ([finding 7](reviews/2026-11-23-the-whole-tree-for-safety-speed-and-use.md#7-the-relayed-clipboard-tests-last-assertion-holds-whatever-the-keeper-does)) (#99).
- [x] Low: three documents said what is not so
      ([finding 8](reviews/2026-11-23-the-whole-tree-for-safety-speed-and-use.md#8-three-documents-said-what-is-not-so)) (#96).
- [x] Why the portal sometimes waits more than five seconds to end
      once the bus has gone, failing
      `it_ends_when_the_bus_does_and_needs_no_configuration_it_can_watch`
      in full runs
      ([seen in passing](reviews/2026-11-23-the-whole-tree-for-safety-speed-and-use.md#seen-in-passing)).
      It took its name on the bus before most of its starting: joining
      the compositor, which starts the text and the keyboard's layouts,
      and loading the configuration and the theme twice. It notices the
      bus gone only in its loop, after all that, which took over four
      seconds in 106 of 200 runs sixteen at once. Taking its name last,
      once ready, none took over four, ten over two; alone it ends in
      a tenth of a second rather than a quarter.
- [x] High: a same-user process can make the sealed prompt ask for its
      passphrase
      ([finding 9](reviews/2026-11-23-the-whole-tree-for-safety-speed-and-use.md#9-a-same-user-process-can-make-the-sealed-prompt-ask-for-its-passphrase)):
      decided on 24 November 2026 to keep ADR 58 as it is, which accepts
      it: the check on the pinentry's parent raises the bar and is not
      the boundary, as a program running as the user, outside a sandbox,
      is trusted ([SECURITY.md](SECURITY.md), "Who is trusted"). Telling
      the agent the user configured from one of its own would need a
      binding to it that GnuPG does not give, and would close one door
      of many such a program has.
- [x] Medium: the notification service advertises actions it does not
      provide
      ([finding 10](reviews/2026-11-23-the-whole-tree-for-safety-speed-and-use.md#10-the-notification-service-advertises-actions-it-does-not-provide)):
      preserve named actions, show them accessibly and emit the selected
      identifier; do not remove the capability as a stopgap. A program's
      named actions are kept, up to three shown as buttons under the
      words, drawn as `question-button`; the one chosen is told by its
      name, and the notification goes unless it is `resident`. The new
      action `focus_notifications` gives the newest the keyboard, which
      goes through it and its buttons; no key is bound to it until the
      defaults are reviewed.

The pull requests merged on 23 November 2026, #67 to #102, reviewed on
24 November by eight reviewers at once, with every gate run on `main`
as they left it, are written up in
[reviews/2026-11-24-the-pull-requests-merged-on-23-november.md](reviews/2026-11-24-the-pull-requests-merged-on-23-november.md),
in the order to take it. `main` passes every gate with all of it in:

- [x] High: one region set on many surfaces is counted once by the
      relay and copied into each by the compositor, so one program can
      still fill the compositor's memory, #68's bound notwithstanding
      ([finding 1](reviews/2026-11-24-the-pull-requests-merged-on-23-november.md#1-one-region-set-on-many-surfaces-is-counted-once-by-the-relay-and-copied-into-each-surface-by-the-compositor-so-one-program-can-still-fill-the-compositors-memory)):
      each naming counted, and a program that takes a number withheld
      from it let go, by which the count could be got past
      ([the fixes, read again](reviews/2026-11-24-the-pull-requests-merged-on-23-november.md#the-fixes-read-again))
      (#104).
- [x] Medium: a window over one in a frame of ours no longer eases where
      it is sent, and every turn makes three maps anew
      ([finding 2](reviews/2026-11-24-the-pull-requests-merged-on-23-november.md#2-a-window-over-one-in-a-frame-of-ours-no-longer-eases-where-it-is-sent-and-every-turn-makes-three-maps-anew-that-it-then-throws-away)):
      #102 taken back, and the gate's ceiling lowered to what a turn
      allocates (#103).
- [x] Medium: a locked frame drawn and then refused by the card still
      counts its screen as showing nothing of the session
      ([finding 3](reviews/2026-11-24-the-pull-requests-merged-on-23-november.md#3-a-locked-frame-that-was-drawn-and-then-refused-by-the-card-still-counts-its-screen-as-showing-nothing-of-the-session)):
      not shown, on any failure to draw (#105).
- [x] Medium: the launcher, the screenshot tool and the welcome card
      still start from the files on disk, and nothing holds the lock
      screen, as it is started, to the copy
      ([finding 4](reviews/2026-11-24-the-pull-requests-merged-on-23-november.md#4-the-launcher-the-screenshot-tool-and-the-welcome-card-still-start-from-the-files-on-disk-and-nothing-holds-the-lock-screen-as-it-is-started-to-the-copy)):
      one way in for every program but the compositor, and a test that
      reads each program's source for one that opens the configuration
      without the copy (#106).
- [x] Low: an ordinary notification that comes while eight critical ones
      show is itself the one to go
      ([finding 5](reviews/2026-11-24-the-pull-requests-merged-on-23-november.md#5-an-ordinary-notification-that-comes-while-eight-critical-ones-show-is-itself-the-one-to-go-and-is-never-seen)):
      what has just come is never the one to go (#107).
- [x] Low: a configuration directory's changes still missed, or
      mistaken, four ways
      ([finding 6](reviews/2026-11-24-the-pull-requests-merged-on-23-november.md#6-a-configuration-directorys-changes-are-still-missed-or-mistaken-four-ways)):
      three of the four, with what sleeps until its watcher can be
      read woken to look again for a link's directory; the directory
      above said in ADR 3 (#108).
- [x] Low: what every peer asks in a turn read into memory before any of
      it is answered
      ([finding 7](reviews/2026-11-24-the-pull-requests-merged-on-23-november.md#7-what-every-peer-asks-in-a-turn-is-now-read-into-memory-before-any-of-it-is-answered)) (#109).
- [x] Low: six of the day's fixes held by no test
      ([finding 8](reviews/2026-11-24-the-pull-requests-merged-on-23-november.md#8-six-of-the-days-fixes-are-run-by-the-tests-and-held-by-none)):
      #69 in #108, #85 in #105, the other four in #110.
- [x] Low: a program let go for what it added in all told it added too
      much to one object
      ([finding 9](reviews/2026-11-24-the-pull-requests-merged-on-23-november.md#9-a-program-let-go-for-what-it-added-over-all-its-objects-is-told-it-added-too-much-to-one)) (#104).
- [x] Low: the check of `omorfos_shell::pixels` that function's alone
      ([finding 10](reviews/2026-11-24-the-pull-requests-merged-on-23-november.md#10-the-check-97-gave-omorfos_shellpixels-is-that-functions-alone)):
      taken by all five, and by the stream's own shared memory (#111).
- [x] Low: what the review of 23 November says that is not so
      ([finding 11](reviews/2026-11-24-the-pull-requests-merged-on-23-november.md#11-the-review-merged-in-101-says-six-things-that-are-not-so)):
      put right with this write-up.
- [x] Low: documents and comments the day's changes left behind
      ([finding 12](reviews/2026-11-24-the-pull-requests-merged-on-23-november.md#12-documents-and-comments-the-days-changes-left-behind)):
      the three reviews with this write-up, and the rest in #109, #113
      and #114.
- [x] Low: a pull request's fix-ups squashed before it is rebased onto
      `main`, and why `committed` passes a subject of 74
      ([finding 13](reviews/2026-11-24-the-pull-requests-merged-on-23-november.md#13-six-commit-messages-do-not-hold-to-agentsmd-or-do-not-stand-alone-on-main)).
- [x] The gates' `commit` tier building `omorfos-pinentry` where it tests
      `omorfos` in a build folder with nothing in it
      ([seen in passing](reviews/2026-11-24-the-pull-requests-merged-on-23-november.md#seen-in-passing-for-later)) (#112).
- [x] Text a program gives, as a window's title, a notification or what
      a box asks, handed by `omorfos_ui::Text` to the font library only
      as the library can set it, which ended the process over text made
      to:
      - each character that ends a paragraph (class B of UAX #9: a line
        feed, a carriage return, U+001C to U+001E, U+0085 and U+2029) is
        a space, as paragraphs of two directions in one line ended it
        ([UPSTREAM.md](UPSTREAM.md#paragraphs-of-two-directions-in-one-line-end-the-process));
        a line feed in a title is now a space on its one line, where it
        began a second line no one saw, and text wrapped onto lines, as a
        notification's is, is broken into words at these as it is drawn;
      - each that embeds or overrides a direction (U+202A to U+202E) is
        left out, as 62 of them deep before a long number ended it where
        its ellipsis was
        ([UPSTREAM.md](UPSTREAM.md#embeddings-as-deep-as-levels-go-end-the-process-where-a-line-is-reordered)).
        Text that used them to reorder, as `file\u{202e}txt.exe` drawn
        as `fileexe.txt`, is drawn in the order it is written; an
        isolate (U+2066 to U+2069) still sets a direction.
      Text with neither, as nearly all is, is handed on as it is, with
      nothing allocated. The pictures of glyphs kept to draw again are
      let go of, with the room for them, beyond 2048 once a line is drawn,
      which a title of a few thousand characters no font repeats could
      grow by megabytes for good. Text drawn where there is no room, an
      area of no height, is not drawn, where the library ended the
      process.
- [ ] High: a character no font installed has, or only a face late in
      the order fonts are fallen back through, makes the font library
      shape each word of the text with face after face, at every draw;
      and a program decides how often that is, as a titlebar is painted
      again from nothing whenever its title changes. A program that
      renames its window before every commit keeps the whole desktop
      at a few frames a second until it is closed.
      It is from before the change above, which leaves it as it was,
      but for text with paragraph ends: all of it is now shaped at each
      draw, where only its first two lines were before.
      `cosmic-text` 0.19.0 shapes a word with the next face wherever a
      glyph came out as 0, without first asking whether that face has
      the character (`src/shape.rs:327-338`; `src/font/fallback/mod.rs:468-481`,
      with its own `TODO: do not evaluate fonts more than once!`). The
      reviews measured, for a title any program can set: about a third of
      a second a titlebar for 1024 characters no face has, and 394 to
      475 ms with 76 faces; 63 ms with 86 faces for 512 words of U+E000,
      which only a late face has; 55 and 149 ms for Hangul fillers only
      Unifont has. What a user sees is the whole screen held up while
      such a title is drawn, and a box where the character is. For the
      maintainer to choose among:
      - (a) remember which face has each character met, kept for good
        and in little room (as a set of bits a face), and hand the
        library the text as runs, each in the family of the face that has
        its characters (`Buffer::set_rich_text`), so that it falls back
        through nothing. This is the only one of these that takes
        away the cost of a character only a late face has.
      - (b) set each character no face has as U+FFFD before the library
        has it. Tried and taken out: a character with no entry of its
        own in a face's map may still be drawn from its canonical
        decomposition (U+0340 from U+0300, in DejaVu Serif), so these
        would have to be checked; and what is passed over as needing no
        glyph has to be the shaper's own list (`harfrust`'s, in
        `src/hb/unicode.rs`), not Unicode's `Default_Ignorable_Code_Point`,
        or the Hangul fillers, U+180F and U+1BCA0 to U+1BCA3, still made
        the library walk every face, 394 to 475 ms a titlebar. It leaves
        the cost of a character only a late face has.
      - (c) upstream: an entry in the `cosmic-text` section of
        [UPSTREAM.md](UPSTREAM.md), asking that a face's map of
        characters be checked before a word is shaped with it.
      - (d) hand the library no more of a text than its area could show,
        as it shapes a whole line before cutting it to fit
        (`ShapeLine::build`): each draw is then bounded by the width,
        not the title's length, whatever (a) to (c) do. It changes what
        `measure` says of long text, and can change the direction a
        text starts in.

## 9. For others to build on

Asked for on 14 November 2026: a way for other projects and repositories
to plug into omorfos, as a bar, an applet or the look of windows, through
an integration layer that shares what omorfos's own components are built
with, rather than each copying it. The open standards come first, as
everywhere: what a Wayland protocol, a portal or a freedesktop.org
specification already says is not said again in a way of omorfos's own.

- [ ] First, what is made more than once made once (asked on
      15 November 2026), so that what is offered is one way of each thing
      and not several, nor a copy frozen by a promise. The components were
      written one at a time, and each made its own of what they share:
      buttons, drawn by the lock screen, the boxes that ask for a password,
      the welcome card, the panel, the portal's question and "About", as
      the theme's `question-button` and `about-button`; fields typed in,
      `omorfos_ui::Field` in the launcher only, the lock screen and the
      boxes for a password their own, as `launcher-input` and
      `question-input`; what dims or blurs the rest of the screen behind
      something, as `launcher-backdrop`, `switcher-backdrop`,
      `overview-backdrop` and `sealed`; and boxes that ask or tell, the
      question, "About", the notice, the welcome card and the lock screen,
      each laid out in its own way. A review of the components finds each
      such thing; each becomes one widget in `omorfos-ui`, drawn as one
      part of the theme with its states, that every component takes up,
      the parts it replaces kept as names for it until a major version, as
      ADR 73 has it; and what is left apart says why. Begun on
      15 November 2026 with the buttons and the boxes that ask (ADR 92):
      one button and one box in `omorfos-ui`, taken up by the leave
      question, the portal's question, the welcome card, the lock screen
      and the password box's buttons. Next: the password box's layout, as
      a change of its own; the fields typed in; and the backdrops.
- [ ] The one button and the one field, further (asked on 17 November
      2026, as the buttons were tried by hand), for every button and
      field omorfos draws, in the compositor's parts and in the
      components alike:
      - a button may hold an icon, and is no larger or smaller for
        holding one;
      - the pointer changes over a button that can be pressed, changes
        again while it is pressed, and is the shape that says "not
        allowed" over one that is blocked, which a press does not change.
        No shape is named for a button pressed, so it is one of the
        theme's own, with another to fall back on where a theme has
        none;
      - the pointer is the shape of text over a field that can be typed
        into, and "not allowed" over one that cannot.

      What other programs, games and pages show over their own windows
      stays theirs to say.
- [ ] Whether, and what: an ADR on what is offered to others and how
      firmly it is promised. Nothing loaded into the compositor's own
      process: a plugin there would run with every key and every window
      within its reach, and Rust offers no stable way to load one without
      `unsafe`, against the first priority (and ADR 18, that what can be
      a program of its own is one). What others build runs as a program,
      over the protocols and omorfos's own socket (`docs/IPC.md`, already
      promised as the configuration is).
- [ ] The crates omorfos's components are built with offered to others,
      with a promise of what does not change without a major version: as
      `omorfos-ui` (drawing), `omorfos-config` (the theme and the
      configuration), `omorfos-shell` (a component's Wayland plumbing and
      its starting again), `omorfos-i18n` (words in the user's language)
      and the IPC client, so that another repository's bar or applet
      looks and behaves as omorfos's own, started and kept as they are
      (ADR 28, ADR 60).
- [ ] What is not yet a standard, raised where it could become one
      (ADR 99, [STANDARDS.md](STANDARDS.md)), each read up on first and
      joined where someone has proposed it already, by the maintainer
      or an agent asked to:
  - [ ] the side and order of a titlebar's buttons, as a setting of the
        portal's own in place of GNOME's `button-layout`;
  - [ ] the interface's font and the monospaced one, likewise;
  - [ ] the pointer's theme and size, if a setting is still wanted
        where programs name shapes;
  - [ ] the icon theme in use;
  - [ ] less transparency, as a key beside `reduced-motion`;
  - [ ] layer-shell, or what follows it, in wayland-protocols, which
        every small desktop's shell stands on and GNOME does not offer;
  - [ ] raising and closing another program's windows, with the dock;
  - [ ] a window's picture shown by a program that is not given it, as
        a dock's previews, a taskbar's, a switcher's or an overview's,
        and what chooses a window to share: once the dock is built;
  - [ ] controls in a titlebar: merge requests 274 and 354 to
        wayland-protocols read in a browser, and the one alive joined
        (ADR 128);
  - [ ] typing without a keyboard and input methods, with the on-screen
        keyboard;
  - [ ] what a protocol for a session that outlives its compositor
        would have to carry, written up from what the relay remembers.
- [ ] Programs that stand alone (ADR 98), the first of them: the lock
      screen, the wallpaper and `omorfos-clipboard` made to run where
      omorfos is not, what little they ask of it made optional, each
      with settings and a theme it finds by itself, tried on one other
      compositor and packaged apart. The applications of stage 7, the
      greeter, the dock, Launchpad and the on-screen keyboard are built
      so from the start; `omorfos-pinentry` stands alone unsealed. Each
      with a version, a changelog, a tag and a release of its own, the
      licences of what is in it and no more, its licence and credits in
      its manual page, a README for whoever finds it without the rest,
      the release workflow building only what it releases, and CI only
      what a change reaches (ADR 102).
- [ ] Settings that stand alone and change whatever of omorfos's is on
      the machine, and nothing else (ADR 98): a page for each program of
      ours that is installed, made from its schema, and what is not the
      user's own to change, as the greeter's settings, locked until
      they unlock it. How, with nothing of ours left running as root,
      is for an ADR of its own and a review for security first.
- [ ] The look of windows offered as themes, not code: what stage 4's
      redesign settles is made of the theme's parts, so that another
      project's decorations are a stylesheet laid over the built-in one.
- [ ] A guide for whoever builds on it, with a component written outside
      this repository as its worked example (a widget on the desktop, as
      a clock, being the obvious one), run by CI against each
      release so that a promise broken shows.

## Done

In the order it was built. The decisions are in [adr/](adr/), and the
detail of each step is in the history of this file.

- **Bootstrap.** The workspace, lints, the coverage gate, CI.
- **Configuration.** YAML files with defaults, validated with file, line
  and column; the last good version of each kept; watched and reloaded as
  they are saved; JSON Schemas generated (ADR 3).
- **The desktop model.** Windows, screens, workspaces, focus, stacking,
  placement, tabs, key chains and rules, knowing nothing of Wayland
  (ADR 1).
- **The compositor.** On Smithay: xdg-shell, input, key bindings,
  damage-tracked drawing, and a harness that tests it through a real
  client with a software renderer.
- **Releases.** From commit messages, for amd64 and arm64, as a `.deb`
  and for the AUR. Not yet exercised by a real release.
- **Frames.** Frames with tabs drawn by the compositor, moving
  and resizing, the root menu.
- **IPC and protocols.** The socket and `omorfosctl`; layer-shell; the
  clipboard and the primary selection; popup grabs; activation; the list
  of windows for taskbars; problems shown on screen.
- **Real hardware.** DRM, libinput and libseat (ADR 9, 10); several
  screens, each with its own scale and its own workspaces (ADR 11, 15,
  17); the pointer (ADR 12); a session for login screens (ADR 13); idle,
  inhibiting it, and locking by another's locker (ADR 14); rounded
  corners (ADR 16).
- **Shell components** (ADR 18): a shared drawing crate; the panel with
  workspaces, windows and a clock; the launcher (ADR 22); notifications
  over D-Bus (ADR 23); the theme as parts and states in CSS (ADR 19, 20,
  21).
- **Movement.** Colours that change over time (ADR 24); what comes onto
  the screen fading in and what goes fading out (ADR 25, 26).
- **Programs written for X11** (ADR 27): framed and managed like any
  other, started again if the X server stops, copying and pasting with
  programs written for Wayland, and drawn sharply on a dense screen for
  whoever asks (ADR 30).
- **Looking after itself.** The panel and the notifications started again
  if they crash (ADR 28); what is wrong shown among the notifications,
  and what merely happened told apart from it (ADR 29).
