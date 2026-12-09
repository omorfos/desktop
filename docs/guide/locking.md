# Locking the screen

omorfos does not lock by itself; it starts a screen locker to:
`omorfos-lock`, which comes with it, unless `locker` in `config.yaml`
names another. `Super+l` and the `lock` action start it, as the one
program let lock, as does being away for `idle.lock` seconds:

```yaml
# config.yaml
locker: [swaylock, -f]    # null for none, and nothing to lock with
idle:
  lock: 300
```

```yaml
# keys.yaml
bindings:
  - keys: Super+l
    action: lock
```

A machine left locked still holds the keys you gave it: those
`ssh-agent` holds, and the passphrases `gpg-agent` has kept for a while.
`lock.forget` has them forgotten as the session locks, however it is
locked and whatever the locker:

```yaml
# config.yaml
lock:
  forget: [ssh, gpg]
```

`ssh` has `ssh-add -D` forget every key `ssh-agent` holds; `gpg` has
`gpg-agent` forget every passphrase it has kept, of GnuPG's keys and of
the SSH keys it holds, and ends its smartcard daemon, so that a key on a
card such as a YubiKey asks for the card's PIN again. It starts no
`gpg-agent` that is not running. Where `gpg-agent` is your SSH agent too,
`gpg` is the one that matters: a key on a card cannot be taken out of an
agent, only locked again.
Nothing is forgotten unless named, since each key is to be given again
after unlocking. What could not be forgotten, as where there is no agent,
is in the journal.

An idle daemon of your own, as `swayidle`, still works: it is told when
you have been away, and asks omorfos to lock with `omorfosctl action
lock`. It does not start the locker itself: a locker it started would be
an ordinary program, and refused.
While the screen is locked nothing else is shown and no key binding
works, except Ctrl+Alt+F1 to F12 and the key you bound to `next_layout`
(`XF86Keyboard` as built in), which changes the layout the password is
typed with and reaches nothing else; a chain of keys bound to it does
not. If the locker ends with the screen still
locked, as one that crashed does, omorfos starts it again, up to three
times in a minute; after that the screen stays black and locked, and
`omorfosctl action lock` from another virtual terminal starts it again.

omorfos comes with a lock screen of its own, `omorfos-lock`, the
locker unless you name another:

```yaml
# config.yaml
lock:
  fingerprint: true
  key: true
```

It shows the time on every screen until you press a key or a mouse
button. Then the rest comes into view: your face, your name, a field for
your password and what each way of unlocking says. The key that wakes it
types nothing, so start typing your password after it. Backspace held
down goes on taking out, at the pace of `keyboard.repeat_rate` and
`repeat_delay`, and Ctrl+A chooses all of what you typed,
which `lock > dialog > input::selection` marks, for Backspace to take it out at once
or what you type next to take its place. Ctrl+V pastes the first line on
the clipboard into the field, and nothing can be copied or cut out of it
(ADR 119). What you type is shown as a dot for each character. The eye
at the end of the field shows it as it is, and hides it again: press it
with the pointer's left button, or, with one screen, go to it with Tab
and press Enter; while the pointer or the keyboard is on it, it says
which it would do. With more than one screen, Tab does not reach it,
and only a press of the pointer opens it: what is typed is shown on the
screen it was pressed on and stays dots on the others, as another may
be a projector's, and the keyboard is on whichever screen the pointer
was left on, which nothing shows. It hides what is typed again by
itself after every try, at Escape, when the screen is left alone, when
you press Sleep, when the machine has slept and when a screen is
unplugged, so that whoever comes next never finds it open, and nothing
that takes a picture of the screen is given the lock screen at all.
While it is open, the password is kept in the lock screen's memory by
what draws it, until you unlock. Where the keyboard has more than one
layout (`keyboard.layout: 'us,de'`), the one typed with is named beside
the field, or under it on a screen too narrow for that, and the key
bound to `next_layout` goes to the next, as it does
when the screen is not locked (see [typing](typing.md)). On a short
screen, as a laptop's at a scale of 2, what is said under the field is
never drawn over the power buttons: the rest moves up, and then your
face, half the time's size, and the time and your name go, in that
order, to make room for it. Escape or
being left alone for 30 seconds empties the field
and shows only the time again, the rest going the way it came. A sleep
of the machine of a second or more does the same at once, without
fading: what was typed is not tried after it, keys and clicks waiting
behind it do nothing, and a finger or security key has to be touched
again. What it does not yet stop: a password, finger or security key
already being checked in the moment the machine went to sleep may still
unlock as it wakes, and a key or two pressed in that moment may still
reach the lock screen (ADR 52). A key, a button or the
pointer moving counts as being there, though moving the pointer over the
time alone does not show the rest (ADR 112). Your name is
your full name where your system has one (the first part of the comment
in `/etc/passwd`, which `chfn` sets), and your face is the picture your
login screen shows (`/var/lib/AccountsService/icons/` and your name),
or else `~/.face` or `~/.face.icon`, a PNG or a JPEG. Without one, your
initials are shown in a circle instead. However long your name, it is
shown whole, and cut short only where it would be wider than the screen.
In `theme.css` the lock screen is `lock`, its ground; `lock > clock`, the
time, in its colour and font; and `lock > dialog`, the rest, in its colour
and font, with its field, `lock > dialog > input`, and its buttons, `lock >
dialog > button`. Until your theme says otherwise, these look as a
question's do, and the ground as the desktop's.

It asks PAM, so whatever your system's login accepts unlocks it. A wrong
password shakes the field, as the administrator's prompt does, unless the
theme has nothing move (`lock > dialog { transition: none; }`), and then
nothing comes into view or goes gradually either, nor does the field's
cursor blink. What went wrong is said under the field, in the theme's
`--danger` after a sign, an exclamation mark in a ring: what your
system's login said of it where it said anything, as that the account
is locked, and else that the password was not right; it stays until the
next try. While Caps Lock is on, the lock screen says so on a line of
its own under that, in `--warning` after an arrow over a bar, so that
both are said at once. A finger on
the reader and a security key, such as a YubiKey, are asked for at the
same time, each through a PAM service of its own, and whichever you use
first unlocks: you never wait for a finger to time out before typing.
However the session is unlocked, by a finger, a key or your password and
Enter, the keyboard reaches nothing until every key is up and half a
second has gone by with none pressed, or until you click where you mean
to type, as after a box for a password that goes unanswered (see
[passwords](passwords.md)): unlocked by a finger while you were typing,
the rest of the password goes nowhere. omorfos cannot see what is in the
lock screen's field, so it does not guess whether your Enter unlocked
it. A box asking for a password under the lock waits the same before it
has the keyboard.
Each is offered only where its module is installed and you have
something enrolled: `pam_fprintd` with a finger enrolled by `fprintd-enroll`,
and `pam_u2f` with a key registered by `pamu2fcfg`. Turn either off with
`fingerprint: false` or `key: false` under `lock:`, as in the example
above. The password is always
offered, so that a reader that breaks or a key that is lost never keeps
you out. The screen says nothing of the other ways until they speak: a
reader once it asks for a finger, and a key once it is plugged in and asks
to be touched, so that it does not tell whoever is at your desk what else
would unlock it.

Along the bottom are Sleep, Restart, Shut Down and Log Out, so that the
machine can be put to sleep or turned off, or the session ended, without
unlocking. Each is there only where your system lets it be done without a
password, as it does for whoever is at the machine when nobody else is
logged in; a password could not be asked for over the lock screen.
Restart, Shut Down and Log Out ask first, since the programs that are open
close and what is not saved in them is lost; Cancel or Escape says no.
Sleep is done at once, and you come back to the lock screen showing only
the time, with nothing typed. Tab moves from the field to the eye, where
there is one screen, and then to each button in turn, and Shift+Tab
back; Enter presses
the one you are on, which looks `lock > dialog > button:focus`. Asked whether to
go ahead, you are on Cancel, so that pressing Enter twice loses nothing;
typing goes back to the field. When a
program keeps the machine from turning off, such as a download, the
screen says which, and that button is not there. On a machine others use,
`power: false` under `lock:` takes them all away:

```yaml
# config.yaml
lock:
  power: false
```

The services are files the package installs in `/etc/pam.d`, yours to
change: `omorfos-lock` for the password (as your system's login asks),
`omorfos-lock-fingerprint` and `omorfos-lock-key`. Any one way unlocks, so
the session is as hard to get into as the weakest of them. To need a key
and the password both, put the key's module in `omorfos-lock`, before the
password's, and turn `lock.key` off: they are then asked in turn. A key
that asks for its PIN belongs there too, since only the password's field
is typed into.
