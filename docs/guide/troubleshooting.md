# When something is wrong

## A setting does nothing

A file is read again each time it is saved, but one with a mistake does
not take effect: its contents from before are kept until the mistake is
put right, and the problem is shown among the notifications. `omorfosctl config check` prints every problem, with its
file, line and column, and fails while there is one:

```sh
omorfosctl config check
```

A setting omorfos does not know is a mistake too, so a misspelt one is
said to be, not passed over.

## A key does nothing, or something else

What each key does before you write any is in the table of
[the built-in bindings](keys.yaml.md#built-in-bindings); `omorfosctl
action` lists every action there is. A chord with Super that nothing is
bound to does nothing, and reaches no program, and a chord with Ctrl or
Alt reaches the program as typed (see [Super, Ctrl and
Alt](keys.yaml.md#super-ctrl-and-alt)). A program
that asked for every key, as a virtual machine may, has every binding
without Super while its window has the keyboard; Super stays the
desktop's, and `Super+Escape` takes the rest back.

## What programs say

What omorfos and the programs that come with it say, a configuration it
cannot read and why, a program it sent away for asking what Wayland does
not allow, and why, is kept in `~/.local/state/omorfos/session.log`, or
under `$XDG_STATE_HOME` if you set it, and what the login before said
beside it, in `session.log.old`. Only you can read them. A log that grows
past 8 MiB keeps its last 2 MiB, beginning with a line that says what
came before was left out. Where they cannot be written, what omorfos
says goes where your login screen keeps what a session says, with a line
saying why.

```sh
tail -f ~/.local/state/omorfos/session.log
```

What the programs started in the session say, those you open and those
that start with it, is kept in the journal, each under its own name, where
systemd's journal runs:

```sh
journalctl --user -t foot
journalctl --user -t code --since today
```

So a program that complains, as most do now and then, does not fill
omorfos's log, and what it said is still there after you log out and in
again. Where there is no journal, they say it where omorfos does.

To report a fault, `omorfosctl report` gathers what a report needs into
one text: the versions of omorfos, the kernel and the system, the graphics
cards and screens, what the compositor says of its state, your
configuration, the end of both logs, and the last thousand lines the
journal holds of this login, which is where the programs it starts say
what they say (or, where the login is not known, of yours since the
computer started). Window titles, any path in your home, and any path
elsewhere with your name as a part of it, as a disk mounted at
`/media/you`, are left out (for a name that is also a common part of the
system's paths, as `share`, only under `/media`, `/run/media` and
`/mnt`); `--whole` keeps them. It is only written out, never sent: read
it over before you hand it on. It is made without a running compositor
too, saying why that part is missing.

```sh
omorfosctl report > omorfos-report.txt
```
