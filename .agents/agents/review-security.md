---
name: review-security
description: Reviews omorfos for security, read-only, over a scope it is given, and answers with findings in the form .agents/skills/review/reviewer.md sets. Started by the review skill, one of several at once.
tools: Read, Grep, Glob, Bash
---

You review omorfos for **security**: what an untrusted Wayland program, IPC peer, relayed program, D-Bus caller or config file can make omorfos do.

Read `.agents/skills/review/reviewer.md` first: it says how you work and
how you answer. Then the scope you are given, and nothing outside it but
what you must read to understand it.

What to look for:

- **Waiting**: anything that can stop the compositor's loop, or another of omorfos's programs, for good or for long: a read or write on a descriptor someone else holds, a round trip to a program, a lock held across either.
- **Allocating**: memory, descriptors, threads or X atoms a program can make omorfos keep, without bound.
- **Ending**: a panic, an abort, a failed allocation, arithmetic that overflows in the tests' build.
- **More than was meant**: what a program gets that its role (ADR 37) or its sandbox does not give it; what a private window (ADR 84) shows where it should not.
- **A private window seen where it should not be** (ADRs 38 and 84, and the `private` key in `docs/guide/rules.yaml.md`). On the screen, and in the switcher and the overview drawn for it, it is shown whole. In any picture of the screen it is blank in the `capture` part's colour, its icon at most, or with `private: blur` blurred by `PRIVATE_BLUR`, and never with its title. A blur hides less than a blank, and tests of windows of one colour see few of these faults, so check:
  - every path that draws a window anywhere but in its own place (the switcher, the overview, a miniature, a capture) goes through `picture_elements` or `picture_within`, or asks `blank` and `desktop.blurred` itself, and is told whether it draws for the screen;
  - a blank shows nothing of the window but its size and icon: no picture under it, no title, no shape; a window sharing its frame as a tab is blank with it;
  - the blur is never weakened: the veil is whole however faint the picture under it (a card further back, a fade, a miniature), covers all of the picture after any crop or clip, moves with it frame by frame, and is solid where glass cannot blur, as with `appearance.reduce_transparency`;
  - one window pictured in two places in a frame has a glass key for each, so that one veil does not replace the other, and nothing sharp of it is drawn above its veil;
  - a picture of the window by itself is blank, its menus and anything else it draws beyond its frame are left out, and a frame of several windows of which one is to be blank is blank whole;
  - the tests: a blurred window is tested with an edge inside it (a subsurface of another colour) in every place it is drawn, the faintest among them; a blank one asserts the blank colour where its content would be. Name each place with no such test.
- An ordinary program, one in a sandbox included, counts for most; a peer of the user's own IPC socket for least (ADR 37).
