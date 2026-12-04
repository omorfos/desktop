# The maintainer's mocks of parts not yet built

An influence and an inspiration, not the way: each gives a rough idea of
how a part could look, and what is built from it is to be better, made as
omorfos needs it, with its usability and accessibility. What each must
answer is in its review on `main`, under `docs/reviews/`, and on the
roadmap.

This branch shares no history with `main`, is never merged into it, and
is deleted whole once the parts are built. Nothing in it is code of
omorfos's: the HTML files run in a browser, each with a script of its own
for how it behaves, and load nothing from elsewhere.

| Folder | What | Reviewed in |
|---|---|---|
| `dock/` | A dock, stage 5 | `docs/reviews/2026-12-01-the-mocks-and-the-components-proposal.md` |
| `lock-and-login/` | The lock screen and a login greeter, stages 3 and 8 | the same |
| `apps/` | Files, Settings, Tasks and the on-screen keyboard, stage 7 | the same; the titlebar in ADR 128 |
| `components/` | The COMPONENTS.md proposal | the same |
| `password-prompt/` | The box that asks for a password | `docs/reviews/2026-12-02-the-box-that-asks-for-a-password.md`; ADR 119 |
| `notifications/` | Notifications, their centre, and quick settings: the calendar, sound, display, connections, Wi-Fi and Bluetooth, stage 5 | `docs/reviews/2026-12-02-notifications-and-quick-settings.md` |
| `clipboard/` | The clipboard's history: what was copied, kept and secret, to copy again or forget | its review of 2 December 2026 on, to be written |
| `schemes/` | Two more schemes beside dark and light: Slate, a neutral graphite, and Dusk, cream windows under navy bars, titlebars and notifications, which was dropped; and `slate-proposed.html`, Slate in both its schemes beside Omorfos as built, for the maintainer to approve | `docs/reviews/2026-12-04-two-more-schemes.md`; ADR 132 |

The pictures in `notifications/`, and those of `schemes/` from 5 on, were made from their HTML by Firefox with no window, each
panel opened by its own buttons and with nothing moving; the others are the maintainer's own.

The signs in the mocks are drawn after Lucide, under the ISC licence, as
omorfos's own are ([CREDITS.md](https://github.com/omorfos/desktop/blob/main/docs/CREDITS.md)).
