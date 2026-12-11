# The panel

`omorfos-panel` puts a bar along the bottom of every screen: that screen's
workspaces, then the windows on the one it is showing, and the time at the
end. Click a workspace to show it, or a window to bring it up. The
workspace being shown and the window with focus are underlined; a
minimized window's title is in brackets. A window that wants your
attention, as one that asked to come forward while you were busy in
another, has a bell before its title, and its workspace's button has one
too, until you give it focus. The time is the local time, in
24 hours.

Click the time to open the month above it, today in the accent: six weeks
from the day your locale begins a week on, the days of the months before
and after it faded, so that it is as large whichever month it shows and
its arrows stay where they are. The day is the one the territory of the
first of `LC_ALL`, `LC_TIME` and `LANG` that is set begins its weeks on,
as they were when the panel started: Sunday for `en_US`, Monday for
`pl_PL` or `en_GB`, and Monday where the locale names no territory.
The week and the weekday of the day under the pointer stand out, that day
the most. The arrows at its top, or Left and Right on the keyboard, go a
month back or on; Escape, a click anywhere else or on the time again puts
it away, and so does saving the theme, after which it opens as the theme
now has it.

Rest the pointer on the time for half a second and a tooltip says the whole
date; on a window whose title is cut short, the whole title; and on what
says the session is kept awake, that a click lets the screen sleep again.
Once one is showing, the next shows as soon as the pointer is on it. A
click puts it away until the pointer leaves what was clicked. A tooltip
stays while the pointer is on it, so the pointer can be brought to its
words, and Escape puts it away, the next Escape going to the window as
before (ADR 117).

The bar can be reached by the keyboard too, with the action `focus_panel`
bound to a key of your own in `keys.yaml`: Tab and the arrows ring what is
on it, which shows its tooltip at once, Enter or space press it as a click
does, and Escape gives the keyboard back, as pressing a workspace or a
window does. A click on the bar never takes the keyboard from the window
that has it.

It is a program of its own, started with the session, and started again if
it crashes. How it looks is in `theme.css`, under `panel`, `workspace`,
`task` and `clock`, the month under `popover`, `popover > item`,
`popover > calendar > day` and `popover > calendar > day.outside`, and its tooltips under `tooltip`;
it follows the file as you save it.

To go without it, or to use another panel that speaks layer-shell, such as
`waybar`, turn it off in `config.yaml`:

```yaml
panel:
  enabled: false
autostart:
  - [waybar]
```

Like `autostart`, this takes effect the next time you log in.
