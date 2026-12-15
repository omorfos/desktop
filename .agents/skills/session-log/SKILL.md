---
name: session-log
description: Review omorfos's session log on the machine the session runs on - what it said since the last review, each restart's pause and how long the compositor took to come up, repeated lines grouped, the install's time and size against the nightly build, and whether gates were running when a restart was slow. Use when the maintainer says "review the log file" or "review the log files", before "commit and merge" when they ask for it, or after they report trying a build.
---

# Reviewing the session log

On the machine the session runs on, from the top of the repository:

```sh
tools/review-log.sh          # new since the last review, then kept as read
tools/review-log.sh --peek   # the same, not kept as read
tools/review-log.sh --all    # this login's and the one before
```

The log is `$XDG_STATE_HOME/omorfos/session.log` (`~/.local/state/omorfos`),
with the previous login's in `session.log.old`; its lines have no times,
so "new" is what was written since the last review.

Then tell the maintainer, briefly:

- whether the installed build is the one last built (the size line), so
  that a stale install shows;
- each restart, and any slow to come up (over 600 ms), with whether a
  tier was building or testing then, which the script lists: a slow
  restart while cargo runs says nothing;
- every other line: an error from the configuration (with its file, line
  and column: is it the maintainer's own edit, already fixed? `omorfosctl
  config check` says), a crash, a program let go;
- that nothing is wrong, plainly, when nothing is.

Do not quote the maintainer's own data beyond what the line needs, such
as window titles or paths in their home. A fault to be reported upstream
or in an issue goes by `omorfosctl report`, which leaves such data out.
