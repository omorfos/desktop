# Installing a new version

Installing omorfos again, as `make install` or a package does, takes up
the new versions of the programs that come with it within a second or
two, without logging in again: the panel, the wallpaper, the
notifications, the portal, the clipboard keeper and the rest are each
started again as their new version. What is on the clipboard is handed to
the new keeper first. The portal waits while a screen is being shared,
and the agent that asks for passwords while it is asking.

omorfos itself is taken up too, its windows staying where and as they
were, at a moment you are not using the session: nothing fullscreen,
nothing recording, playing or keeping the screen awake, the prompt for a
password and the launcher closed, and no key pressed nor the pointer
moved for five seconds. The screen blinks as it starts again. It waits
while the screens are off, as they would come on, until you are back. If
no such moment comes within an hour, or an hour after you were last
back, it is taken up regardless, and a notice says so afterwards. As it
comes up, and as it does after a crash, what you type goes nowhere until
half a second has gone by with no key pressed, or until you click where
you mean to type: you may have been typing a password into a box it had
up, and the rest of it is not to go into the window under it. `wait` sets how long it waits, in seconds, up to a
week; with 0 it waits for such a moment however long:

```yaml
update:
  wait: 0
```

While a program uses X11, even without an X11 window, the update waits
and `restart_compositor` is refused. A notice says why. Close the
program and try again; an update tries again by itself. If omorfos
cannot check the connections, log in again to take up the new version.
One exception: a sandbox with its own network can hide a connection
when it has no X11 windows. Such a program can still close on restart.

Firefox can use X11 to share a window even when all its windows are
on Wayland. Losing that connection can close the browser when you
next share. In a session kept by the relay, omorfos starts `firefox`
and `firefox-esr` directly on Wayland without `DISPLAY`, unless you
have asked for X11 in `GDK_BACKEND` or disabled Wayland for Firefox.
From a terminal,
use `env -u DISPLAY firefox-esr` for the same effect. Quit all instances
first: an existing browser keeps the environment it started with.
Starting it through a wrapper such as `env firefox-esr` keeps X11
available to the browser and its children.

Where nothing keeps
the programs through it, as where omorfos is not the whole session, run by
`omorfos-hold` and its relay, a notice says the new version is used once
you log in again.
