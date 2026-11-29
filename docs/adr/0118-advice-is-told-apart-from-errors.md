# 118. Advice is told apart from errors, and put in front of nobody

- Status: accepted
- Date: 2026-11-29

## Context

Everything the configuration found in a file was an error: shown in a
notice as soon as it was read, listed under `problems` in the state, and
failing `omorfosctl config check`. That was right while everything found
was something not used: a key that is not one, a value that cannot be
read, each with a fallback in its place.

ADR 32, after finding 2 of the review of 26 November 2026, has an accent
of one's own that may be hard to see used as asked, and the user told.
Told as an error, it was a notice in front of them each time the file was
read, about something that is not wrong but chosen. The maintainer,
trying it on 29 November 2026: the defaults are to deliver accessibility,
what the user chooses is theirs to choose, and they should be informed
without noise, and not stopped. Not a notification; a sign in Settings,
an amber triangle with the words behind it when pointed at or clicked, in
plain words and not in measures few would understand; and a warning from
`omorfosctl config check`.

## Decision

**What is found in a file is an error or advice, and nothing else.**
An error is that something was not used, and a fallback stands in its
place: the user's file says what is not so, and they are told at once,
as before. Advice is that it was used as written, and there is something
they may want to know of it, as an accent that may be hard to see.
`omorfos_config::Severity` says which, on each `Diagnostic`.

**Advice is put in front of nobody.** It is not a notice and not among
`problems`. It is in the state as `advice`, which a program that shows
the user such things reads, as Settings is to, with its triangle; in the
session's log, once each time it changes; and in `omorfosctl config
check` as `warning: ...`, which fails nothing, as what it is of was used.

**Advice is written in plain words**: what may happen, not by how much.
"The ring round what the keyboard is on, and the row lit, may not show",
not "2.7 to 1, where 3 is needed". The measure is in ADR 32 and the
design language, for those who look for it.

**Two kinds, not a scale.** Debug, info, warning and error are the log's,
for whoever reads it, and stay as they are. What the configuration says
to the user about their own files needs only these two: there is nothing
critical to say, as no file can end the session, and what advice is
about, accessibility or anything else, is a matter for how Settings
groups it, not another kind.

## Consequences

- `State` gains `advice`, beside `problems`, and a program that does not
  know of it reads what it read before; one reading the state of a
  compositor from before it finds it empty (IPC.md).
- The first advice is of an accent that may be hard to see. What else is
  advice is decided as it comes, by the rule: used as written, or not.
- Settings, when it is built (stage 7), shows advice as an amber triangle
  beside what it is of, with a title and the words when it is pointed at
  or clicked.
