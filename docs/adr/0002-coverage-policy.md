# 2. Coverage policy

- Status: accepted
- Date: 2026-10-09

## Context

The project targets 100% test coverage. Part of a compositor talks to a real
GPU, TTY and seat, none of which exist on CI runners, so a literal 100% of
every line cannot be measured honestly.

## Decision

CI fails unless `cargo llvm-cov` reports 100% of lines, functions and
regions across the workspace.

Code that cannot execute in CI, or whose execution cannot be counted, is
kept out of that measurement only when all of the following hold:

1. It sits behind a trait whose other implementation (headless) is covered,
   or is one function whose result covered code decides on.
2. It contains no policy: only calls into the operating system or Smithay.
3. The file is listed in the table below, with its reason, in the same
   commit that adds the exclusion.

Exclusions are made by file path in the coverage command (the `coverage`
alias in `.cargo/config.toml`), never by scattering attributes through the
code, so the full list is visible in one place.

## Excluded files

The gate's `--ignore-filename-regex` in `.cargo/config.toml` leaves out
these and no others: `omorfos-config`'s test `excluded` fails while a
file is left out with no row here, or a row names a file that is gone or
no longer left out.

| File | Reason |
|---|---|
| `crates/omorfos/src/backend/winit.rs` | Opens a window on a host display and draws with OpenGL; CI runners have neither. It translates winit events into `Input` and draws with `Compositor::render` after each turn of the `Session`, all of which are covered through the software renderer. |
| `crates/omorfos/src/gpu.rs` | Draws a picture of the screen into a buffer in the memory of a graphics card that a program handed over, and waits for the card. Only a real buffer of a card gets past binding it, and CI runners have no card. Whether a picture goes this way, and what the program is told when it could not be drawn, is decided in covered code, and a buffer that cannot be bound is covered in CI; the rest is tested on a machine with a card (`docs/TESTING.md`). |
| `crates/omorfos/src/shader.rs` | Blurs what is behind glass with a shader on the graphics card, and draws what it made (ADR 33). CI runners have no card. It decides nothing: what is blurred, when, by how much and at what sizes, whether the shader blurs as it should, and what is done when it cannot, are decided in covered code, through the software blur that is its specification. A test that needs a card runs it against that specification through the manager of several cards, as the hardware backend does, and the compositor does the same each time it starts on a card. |
| `crates/xdg-desktop-portal-omorfos/src/card.rs` | Opens the graphics card the compositor draws with, makes the memory of a screen being shared on it, and names that memory to the compositor. Only a real card gets past opening it. Each call says what came of it or does what it is given to do instead; what the stream offers, what was agreed, and shared memory when the card cannot be had, are decided in covered code, and a card that cannot be opened is covered in CI. The rest is tested on a machine with a card. |
| `crates/omorfos-hold/src/exec.rs` | Becomes another program in the same process, as `omorfos-hold` does to take up its own new version and to go back to the one before (ADR 60). This runs in CI, but a process that becomes another ends without writing down the coverage it counted, so it cannot be measured. It holds three calls: what to become and with what is worked out in `renew`, which is covered, and the tests run the holder taking its own place for real and see the session go on in the same process. |
| `crates/omorfos-hold/src/seat.rs` | Asks libseat for the seat's devices, as `omorfos-hold` does to keep the seat while compositors come and go (ADR 63). The tests run the holder with libseat's `noop` seat, which controls nothing, but no compositor of theirs asks it for a device, which needs a real one. It decides nothing: what is opened, for whom, and when it is closed is worked out in `seating`, which is covered with a seat of the tests' own. |
| `crates/omorfos/src/backend/hardware.rs` | Takes the seat, opens the graphics card and the input devices, and sets a mode on a real screen; CI runners have none of these. It translates libinput events into `Input` with the same function as the nested backend, and draws with `Compositor::render`. What it needs decided (which backend to use, where the pointer stops, which keys switch virtual terminal) is decided in covered code. See ADR 10. |
| `crates/omorfos-shell/src/window/effects.rs` | Hears what the compositor says a program may have behind it, `ext-background-effect-v1`'s `capabilities`, and hands it to the window as it is, deciding nothing: whether that is blur, and what the window's ground becomes, is decided in `window.rs`, which is counted. `ext_background_effect_manager_v1` has one event, but wayland-scanner, which wayland-rs makes a protocol's types with, marks every enum of events `#[non_exhaustive]`, so `capabilities` can only be taken out of its event with an `if let` whose else, one region, no compositor can make run, as in `ping.rs`. What it hands on is tested in `window.rs` by tests that speak for the compositor over a pair of sockets and say blur may be had, and then may not: the file runs in CI, and only its counting is left out. It goes once wayland-rs lets the match be whole ([UPSTREAM](../UPSTREAM.md#a-one-event-interfaces-events-are-matched-as-though-there-could-be-more)). |
| `crates/omorfos-shell/src/window/ping.rs` | Answers the compositor's pings to a program with a window, and does nothing else. `xdg_wm_base` has one event, `ping`, but wayland-scanner, which wayland-rs makes a protocol's types with, marks every enum of events `#[non_exhaustive]`, so the ping can only be taken out of its event with an `if let` whose else, one region, no compositor can make run. No condition may stand in for it, as the protocol has it that "a client must always respond to any xdg_wm_base object it created". The other ways were measured, and none counted whole: a `let ... else`, a `match`, a helper on a trait, the library's own helpers, and answering below `Dispatch`. The pong is tested in `window.rs` by a test that speaks for the compositor over a pair of sockets, pings, and reads the pong back: the file runs in CI, and only its counting is left out. It goes once wayland-rs lets the match be whole ([UPSTREAM](../UPSTREAM.md#a-one-event-interfaces-events-are-matched-as-though-there-could-be-more)). |

Outside the workspace, and so never measured, is the fuzzer of the relay's
reader, `fuzz/` (ADR 61): `cargo-fuzz` builds it with a nightly toolchain,
which nothing else uses. It holds only what feeds the fuzzer; what it runs,
the relay's `wire` and `objects`, is covered by the relay's tests.

## Consequences

- Hardware glue must stay thin, which also keeps it easy to review.
- Doctests are not instrumented on stable Rust. They run in CI but do not
  count towards coverage, so behaviour must also be covered by unit or
  integration tests.
- Branch coverage needs nightly and is not gated yet.
