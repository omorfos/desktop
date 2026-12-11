# Passwords and passphrases

## Asking for the administrator's password

When a program wants to do what needs the administrator, installing
software or changing the date, polkit asks the desktop to ask you, and
`omorfos-ask` does, which omorfos starts with the session. A box in the
middle of the screen says what is asked for (with any `program` command
polkit gives shown under it in a monospaced font, never cut, and with
Unicode control and format characters removed, ADR 119) and whose password it wants:
yours, if you are allowed to say yes, as an administrator is, and
otherwise the first of those who are. Where polkit lists more than one
administrator, **Switch user** cycles among them (yours first), and when
the password asked for is someone else's account, the label marks it as
another account in `--warning` (ADR 119). Type it and press Enter; Escape or
Cancel gives up (shown beside the buttons as `Esc cancels`). Backspace held down, Ctrl+A and Ctrl+V work as on the lock
screen: Ctrl+V pastes the first line on the clipboard, and nothing can be
copied or cut out of the field (ADR 119). The eye at the end of the field shows what you typed, or
hides it again, and says so when the pointer rests on it. Tab moves from
the field to the eye, Cancel and Authenticate in turn, and Shift+Tab
back; Enter presses the one you are on, which looks
`dialog.password > button:focus`, and typing goes back to the field. A click on a
button counts as it is let go on it, and a click on Authenticate does
nothing until the box has been up for half a second (ADR 111); Enter,
in the field or on Authenticate, hands over what you typed at once. A wrong
password is asked for again, and the box shakes; what PAM says is kept under
the field in `--danger` beside its sign rather than written over, and while
Caps Lock is on its notice shows alongside it on the same line. A theme that has the
`dialog.password` part change at once, `dialog.password { transition: none; }`, keeps it
still, and its cursor too, which otherwise blinks.

While it asks, everything else is dimmed and blurred, and the keyboard and the
pointer reach the box alone: no key binding works, no other program and
no input method sees a key. A dim note inside the box names what you can
check — everything else is dimmed, and Super does nothing while it is up
(ADR 119). In any picture or share of the screen, the box
itself is left out and only the dim behind it shows, while the share carries
on (ADR 119). Only a program omorfos started with the `ask`
role can do that, which is how you know the box is omorfos's own and not
a window imitating it. If what asked gives up while you are typing, as
polkit does when the program that wanted something ends its request, the
box goes, and the keyboard reaches nothing until every key is up and half
a second has gone by with none pressed, or until you click where you
mean to type: the rest of the password, and Enter, go nowhere rather than
into the window under it. Answered by you, with Enter, Escape or a click,
the box gives the keyboard back at once, if it goes within a second of
it; a box that stays up longer, as one asking again after a wrong
password does, has not been answered by then, and if it goes later the
keyboard is held back as above. So a password that takes longer than a
second to be checked costs half a second of held keys once the box has
gone, and a click where you mean to type gives them back at once. Enter
on the lock screen answers the lock screen only, though a box is under
it. A key still down as the box goes, as the last of a password
rolled into Enter, holds the keyboard back until it is let go, and the
window is not told it is held; Ctrl+Alt and a function key still switch
to another console meanwhile. A key held down for five seconds, as when something lies
on it, is let go of then, and the keyboard is handed back; a click while
a key is still down waits for it to come up. The dim is the theme's `sealed` part, blurred as
far as its `backdrop-filter` says, and the box
is drawn as `dialog.password`, its field as `dialog.password > input`, and what
is chosen in it as `dialog.password > input::selection`; until your theme says
otherwise, as a question is.
While what you typed is checked, nothing typed goes into the box and
Authenticate does nothing: Escape, like Cancel, gives up, and Page Up,
Page Down and the wheel scroll a box too tall for its screen. Its field
and buttons are `:disabled` meanwhile, which the built-in theme draws dim.

Every row of the box is as tall as its text, in whichever of its states
your theme writes it largest, so a larger `font-size` makes the box
taller: what is asked, the command and the field's label are wrapped and
never cut. A button's words, and the one line under the field, which says
what went wrong as PAM words it and that Caps Lock is on, are still
shortened with an ellipsis where they are wider than the box. Where the
screen is narrower than the box, as at a large scale on a small screen,
the box is as narrow as the screen and its words are wrapped to that.
Where the screen is too short for the box, the note of what you can
check is left out first; if the box is still too tall, it is as tall as
the screen and scrolls as one: by the wheel, by Page Up and Page Down,
and by itself to whatever the keyboard is on, so that Tab to Authenticate
brings it into sight, and typing brings back the field and the line under
it, as does a password that was not right. The note is left out for the
screen's sake alone: a command long enough to make the box scroll does
not take the note with it. A thin bar at its
right says where in it you are, and a shade at an edge says there is more
past it, both as "About" draws them (`dialog.about > list > scrollbar`
and `dialog.about > list > shade`). Scrolling never moves the keyboard:
what you type still goes to the field, and Enter still hands it over.
What is asked and the command are never cut, however long (ADR 119).

What you type goes only to polkit's own helper, which checks it, and is
not kept once it has been handed over. Programs written for X11, and one in a
sandbox, ask through polkit like any other.

## Asking for a key's passphrase

GnuPG asks for the passphrase of a key, to sign, decrypt or use a key it
holds for SSH, through a pinentry. Name omorfos's in `gpg-agent.conf`, and
the same sealed box asks:

```sh
echo "pinentry-program /usr/local/bin/omorfos-pinentry" >> ~/.gnupg/gpg-agent.conf
gpg-connect-agent reloadagent /bye
```

It says only what omorfos says: that GnuPG asks for the passphrase of a
key, or for a new one twice, with the key's name and fingerprint as GnuPG
lists them. What GnuPG gives the box to say is not shown, as any program
can give it words to say there, such as "Type your login password"; it is
in the session's log, under `omorfos-ask`, if you want to read it. A wrong
passphrase is asked for again; two typings of a new passphrase that do not
match are asked again in the box rather than cancelling GnuPG. Once you
give a new passphrase, its box stays up, taking nothing more, until GnuPG
asks for it again, which comes next, before anything else waiting to be
asked; Escape there gives the change up, and if GnuPG still asks again
later, Escape that too. If GnuPG has not asked again
within a second, the box goes, and what comes next may be something else
asking: read it before typing. Asked to confirm something, it says no,
and GnuPG goes on as if you had. GnuPG's question gives nothing but its
own words to say what is to be confirmed, and any program can ask one
with words of its own, so the box does not ask it. A new passphrase
GnuPG thinks too weak, which it asks you to confirm, is not taken: choose
a stronger one, or set `min-passphrase-len` and `min-passphrase-nonalpha`
in `gpg-agent.conf`. An SSH key added with `ssh-add -c`, which asks to be
confirmed each time it is used, cannot be used: add it without `-c`.

Outside an omorfos session, or with `omorfos-ask` not running, it asks
nothing and GnuPG says so; name another pinentry there. Only
`omorfos-pinentry` started by `gpg-agent` is heard.
