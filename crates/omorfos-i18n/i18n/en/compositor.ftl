### The compositor's own words, in English, which every other language
### falls back on a message at a time (ADR 79).

## The menu of a window's titlebar.
close = Close
move = Move
resize = Resize
maximize = Maximize
minimize = Minimize
fullscreen = Fullscreen
tile = Tile
left-half = Left half
right-half = Right half
top-half = Top half
bottom-half = Bottom half
shade = Shade
keep-above = Keep above
stick = Show on every workspace
send = Send to workspace
new-workspace = New workspace
# To join the windows of a workspace made for them, by its $workspace name.
beside = Beside { $workspace }

## The pictures of where a window may go, under the titlebar's button.
choose-place = Choose where this window goes
# The part of an $arrangement the pointer is on, and where in it, $part.
placed = { $arrangement }: this window { $part }
two-side-by-side = Two side by side
one-above-the-other = One above the other
one-beside-two = One beside two
two-beside-one = Two beside one
one-above-two = One above two
two-above-one = Two above one
four-quarters = Four quarters
on-the-left = on the left
on-the-right = on the right
at-the-top = at the top
at-the-bottom = at the bottom
at-the-top-left = at the top left
at-the-top-right = at the top right
at-the-bottom-left = at the bottom left
at-the-bottom-right = at the bottom right

## The screens tried another way, by the display key.
screens-configured = As config.yaml has them
# Every screen shows what $first, the name of the first, shows.
screens-mirrored = Mirrored: every screen shows what { $first } shows
# The screen named $alone alone is on.
screens-alone = Only { $alone }: the others are off
keep-screens = Keep the screens like this?
# How many seconds are $left before they go back as they were.
screens-back-in = They go back as they were in { $left } { $left ->
    [one] second
   *[other] seconds
}.
# The question's buttons: putting the screens back as they were, which
# refuses, and keeping them.
put-back = Put back
keep = Keep
screens-kept = The screens are kept as they are
screens-back = The screens are back as they were
only-one-screen = There is only one screen, so it stands only one way

## What the compositor says of itself, as a notice or among the problems.
not-held = the compositor cannot be started again here: nothing would start it, as omorfos-hold does where omorfos is the whole session
older = omorfos was updated, but the new version would not start, so the one before it is running: whatever the update was to fix is not fixed yet
updated = omorfos has been updated to its new version, which waited as long as it may for a moment the session was not in use
log-in-again = omorfos has been updated, and the new version is used once you log in again
waits-for-x11 = omorfos has been updated, and the new version is taken up once programs stop using X11, or once you log in again
restart-uses-x11 = Close programs using X11 before restarting omorfos. A program on Wayland can also use X11.
x11-check-failed = omorfos cannot check which programs use X11. Restarting could close them. Log in again to take up the new version.
# Its own new version, the file $program, does not start, for $why, in
# the words of what failed.
not-starting = the new version of omorfos, `{ $program }`, does not start ({ $why }), so the one running stays until another is installed
# A program that comes with omorfos, the file $program, keeps stopping.
keeps-stopping = `{ $program }` keeps stopping, and will not be started again until you log in
locker-keeps-stopping = The locker keeps stopping with the session locked: from another virtual terminal, `omorfosctl action lock` starts it again
no-locker = nothing is set to lock the session with, as `locker` in config.yaml is `null`: take that line away to lock with omorfos-lock, or name another screen locker, such as `locker: [swaylock, -f]`
# The keyboard's layout in config.yaml, $layout with its $variant and
# $options, cannot be had, and the one before it is kept.
keyboard-layout-invalid = config.yaml: keyboard layout `{ $layout }` (variant `{ $variant }`, options `{ $options }`) is not valid; keeping the previous layout
# A program that could not be started, and why, in the system's words.
cannot-start = cannot start `{ $program }`: { $why }
# One that is not installed, as `foot` may not be, which Super+Return
# starts with no configuration.
cannot-find = cannot start `{ $program }`, which is not installed: install it, or name another in its place in the configuration
# What was typed in the launcher, kept for a while once it closes, could
# not be forgotten as the session locked; $path is where it is kept.
cannot-forget-typed = cannot forget what was typed in the launcher, at `{ $path }`: { $why }
x11-cannot-run = cannot run programs written for X11: { $why }
# /tmp/.X11-unix is there and cannot be written to, so no X server can
# put its socket there; $why is what the X server said. Under WSL, which
# keeps it read-only for its own X server, the second is said.
x11-sockets-read-only = cannot run programs written for X11: /tmp/.X11-unix, where X servers put their sockets, cannot be written to ({ $why })
x11-sockets-read-only-wsl = cannot run programs written for X11 inside omorfos: WSL keeps /tmp/.X11-unix read-only, for its own X server ({ $why }); programs written for Wayland are not affected
x11-cannot-manage = cannot manage programs written for X11: { $why }
x11-restarted = the X server stopped and has been started again; programs written for X11 that were running have closed
# An X server that never said it was ready for programs to use it, within
# $seconds seconds of being started, is ended and started again (#349).
x11-not-ready = the X server did not get ready within { $seconds } seconds and has been started again
# An X server that left the compositor waiting on its answer for at
# least $seconds seconds, and answered nothing else for as long either,
# is cut off and started again (#349).
x11-not-answering = the X server did not answer for { $seconds } seconds and has been started again; programs written for X11 that were running have closed
x11-keeps-stopping = the X server keeps stopping; programs written for X11 will not run until you log in again
# Glass is drawn solid, the blur of the graphics card being one of these:
# one that could not be made, for $why, in the words of what failed; one
# that could not blur a picture to be tried; and one that blurred it
# otherwise than it should, by as much as $most in 255.
glass-solid-unmade = Glass is drawn solid: the blur of this graphics card could not be made ({ $why })
glass-solid-untried = Glass is drawn solid: the blur of this graphics card could not blur a picture to be tried
glass-solid-otherwise = Glass is drawn solid: the blur of this graphics card blurs otherwise than it should, by as much as { $most } in 255

## What programs did, or were not let do.
# A program that is not named, or not named in a way that can be read.
a-program = A program
# omorfos could not take on a program that connected, as it had no file
# descriptors left; it tries again a moment later.
no-descriptors = A program could not be connected, as omorfos has no file descriptors left: it is taken on once one is free. A program may be holding many open
# $program asked for every key, and was given every key but Super (ADR 119).
every-key = { $program } has every key but Super while it has the keyboard: Super+Escape takes them back
# $program asked to do what it may only if omorfos started it with the
# role $role, and was refused: $asked is which of these it asked.
refused = `{ $program }` asked to { $asked ->
    [capture] take pictures of the screen
    [pointer] follow the pointer
    [panel] put a panel on the screen
   *[lock] lock the session
} and was not let; to let it, have omorfos start it with `may: [{ $role }]`, from `autostart` in config.yaml or a key in keys.yaml
# The root menu's row, while something takes pictures, that lists what.
screen-sharing = Screen sharing
# A row of the menu of what takes pictures, which stops $program.
stop-taking = Stop { $program }
# Said once as $program begins sharing a screen or a window.
begun-taking = { $program } has begun taking pictures of your screen
# What the mark of a screen being recorded says when the pointer rests on
# it: $program takes pictures of it, or of a window on it if $window is
# `yes`, or is shown them through $through.
taking = { $program } is taking pictures of { $window ->
    [yes] a window on this screen
   *[no] this screen
}
shown-through = { $program } is shown { $window ->
    [yes] a window on this screen
   *[no] this screen
}, through { $through }
records-microphone = { $program } is recording from the microphone
records-sound = { $program } is recording the sound that plays
uses-camera = { $program } is using the camera
taken-ago = Pictures of this screen were taken a moment ago
sound-ago = Sound was recorded a moment ago
camera-ago = The camera was used a moment ago

## The list of what is wrong, in the corner of the screen.
problems-heading = Problems (click to dismiss)
# How many more there are than there is room for, $hidden.
problems-more = … and { $hidden } more

## "About omorfos".
this-computer = This computer
# A kind of thing the computer has, by its $kind in English, which is
# said as it is where there is nothing for it here.
thing = { $kind ->
    [Processor] Processor
    [Memory] Memory
    [Graphics] Graphics
    [Storage] Storage
    [System] System
    [Screens] Screens
   *[other] { $kind }
}
# The heading of a table of what omorfos is made with, by $heading, its
# words joined by hyphens, and $original, as CREDITS.md writes it.
credits = { $heading ->
    [built-in] Built in
    [used-to-make-what-is-shipped] Used to make what is shipped
    [recommended-by-the-packages-not-shipped] Recommended by the packages, not shipped
    [thanks] Thanks
   *[other] { $original }
}
licence = Under the MIT licence
# The faint line at its foot saying how it is put away (ADR 123). $key is
# Escape, drawn as a key, or written as its name where keys are named;
# put it where the language puts what is pressed.
put-away = { $key }, or a click outside, puts it away
# The button that copies what the computer is, as text for a bug report,
# which is in English; and what it says once it has.
copy = Copy
copied = Copied

## The card of the keys that matter (ADR 120): its heading, the heading of
## each group, and what each key does.
keys-heading = Keyboard shortcuts
keys-programs = Programs and windows
keys-workspaces = Workspaces
keys-screen = The screen
keys-session = The session
keys-terminal = Start a terminal
keys-launcher = Open the launcher
keys-menu = Open the menu
keys-switch-programs = Go back to the program before, or hold Alt to choose one
keys-next-window = Go to the program's next window
keys-quit-program = Quit the program: close every window of it
keys-minimize = Minimize the window
keys-hide-program = Hide the program
keys-hide-others = Hide every other program
keys-maximize = Maximize the window, or restore it
keys-left-half = Have the window take the left half
keys-right-half = Have the window take the right half
keys-fullscreen = Make the window fullscreen, or not
keys-overview = See every window of the workspace
keys-program-windows = See the windows of the program in front alone
# Ctrl+c, x, v and z, as every program has them.
keys-copy-paste = Copy, cut, paste and undo
# On the welcome card, the key that shows every one of them.
keys-every = See every key
keys-first-workspace = Go to the first workspace, and with 2 to 9 the others
keys-send-to-first = Send the window to the first workspace, and with 2 to 9 the others
keys-next-workspace = Go to the next workspace
keys-previous-workspace = Go to the workspace before
keys-move-workspace-right = Move the workspace one place to the right
keys-move-workspace-left = Move the workspace one place to the left
keys-screenshot = Take a picture of every screen
keys-screenshot-picked = Pick what to take a picture of
keys-lock = Lock the screen
keys-log-out = Log out, asking first

## The built-in root menu, which menu.yaml takes the place of. An entry of
## menu.yaml named and doing just as one of these is said by it too.
terminal = Terminal
run = Run…
browser = Browser
files = Files
editor = Editor
settings = Settings
stay-awake = Stay awake
about-omorfos = About omorfos
lock-screen = Lock screen
sleep = Sleep
log-out-session = Log out…
# Each asks first, unless power.ask in config.yaml is false.
restart-machine = Restart…
shut-down-machine = Shut down…

## Asked before the machine is started again or turned off, unless
## power.ask in config.yaml is false: the question, what it means, and the
## buttons that answer it.
restart-ask = Restart now?
shut-down-ask = Shut down now?
log-out-ask = Log out now?
# How many seconds, $left, before it is done, left alone.
restart-in = Restarting in { $left } { $left ->
    [one] second
   *[other] seconds
}
shut-down-in = Shutting down in { $left } { $left ->
    [one] second
   *[other] seconds
}
log-out-in = Logging out in { $left } { $left ->
    [one] second
   *[other] seconds
}
leave-unsaved = Whatever is not saved in open programs will be lost.
cancel = Cancel
restart = Restart
shut-down = Shut down
log-out = Log out

# Said when the root menu's Browser, Files, Editor or Settings is chosen
# and nothing is set to open it, by $application.
nothing-opens = { $application ->
    [browser] No web browser is set: choose one in your system's settings, or set x-scheme-handler/https in mimeapps.list
    [files] No file manager is set: set inode/directory in mimeapps.list
    [editor] No text editor is set: set text/plain in mimeapps.list
   *[settings] omorfos has no settings of its own yet
}
# What says a window is moved or resized by the keyboard: what is done to
# $program, where it is on its screen or how large it is to be, and what
# each key does.
moving-window = Moving { $program }
resizing-window = Resizing { $program }
moving-at = { $x }px, { $y }px
resizing-to = { $width }px × { $height }px
keyed-move = move by 10px
keyed-resize = resize by 10px
keyed-larger = by 50px at a time
keyed-finer = by 1px at a time
keyed-keep = keep
keyed-cancel = put back
# The space bar, among the keys a menu or the card of the keys shows,
# where the other keys are named as they are printed (#249).
key-space = Space
# The arrow keys, by name where `appearance.key_names` is `words` (#272).
key-up = Up
key-down = Down
key-left = Left
key-right = Right

## The welcome card, shown at the first login and from the menu (ADR 126).
welcome-title = Welcome to omorfos
welcome-greeting = A few steps to make it yours. Each can be changed later, and putting the card away keeps everything as it is.
welcome-keys = The keys that matter
welcome-scheme = Light or dark
welcome-wallpaper = Wallpaper
welcome-applications = What opens what
welcome-dark = Dark
welcome-light = Light
welcome-auto = With the day
# The wallpapers that come with omorfos, by their designs.
welcome-prism = Prism
welcome-spill = Spill
welcome-horizon = Horizon
welcome-facets = Facets
welcome-ground = Ground
# The kinds of thing an application opens.
welcome-web = The web
welcome-files = Files
welcome-mail = Mail
welcome-pictures = Pictures
welcome-music = Music
welcome-video = Video
welcome-none-set = None set
welcome-chosen-elsewhere = These are chosen by the system for now; Settings will let you change them.
welcome-back = Back
welcome-next = Next
welcome-finish = Finish
# Why a choice was not saved, in English, as $why.
welcome-refused = config.yaml was left as it was: { $why }
# Why config.yaml was left as it was, after the colon of welcome-refused;
# $why is the parser's own words, $key a key of config.yaml.
refused-unread = cannot read file: { $why }
# $most is how many KiB the configuration reads at most.
refused-too-large = file is larger than the { $most } KiB limit
refused-mistaken = it has a mistake to mend first: { $why }
refused-unreadable = the change would not be read: { $why }
refused-unsafe = the change could not be made safely
refused-unparsed = it cannot be read: { $why }
refused-documents = it has more than one document
refused-no-room = a key cannot be added to what it would go in
refused-no-key = no key was named
refused-twice = `{ $key }` is written more than once
refused-written = `{ $key }` is written in a way this cannot change
# The welcome card could not be marked as closed, as $why says.
welcome-unmarked = The welcome card could not be marked as closed, and will be shown at the next login: { $why }
