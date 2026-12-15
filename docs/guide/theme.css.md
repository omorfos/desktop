# `theme.css`

The theme is a stylesheet, in a part of CSS. Everything the desktop draws
is an element in a tree, as a web page's are: a `button` in a titlebar's
`controls`, an `item` in the launcher's `list`. A rule names elements as
CSS does, by type, class, state and where they are, and gives them
properties: `button { border-radius: 8px; }` rounds every button there
is. Yours is laid over the built-in theme, so you only write what you want
changed. A rule of yours always wins over a built-in one, however
specific the built-in one is; among your own, the more specific wins, as
in CSS, and then the later one.

The whole built-in theme, which also names every element there is, is
folded away here; open it to see how an element is drawn before changing
it.

<details>
<summary>The built-in theme</summary>

```css
/* The built-in theme of omorfos, drawn in its design language (DESIGN.md).
 *
 * Your own theme.css is laid over this one: a rule of yours always wins
 * over a rule here, so you only write what you want changed. The quickest
 * change is to give the variables below other values. */

:root {
  --background: #0c1226;     /* behind everything, where there is no wallpaper */
  --surface: #141c38;        /* what is solid; the glass below is this, seen through */
  --surface-dim: #10172f;    /* the same, where focus is elsewhere */
  --surface-raised: #243364; /* a field, and a row under the pointer */
  --text: #e6eaf5;
  --text-dim: #a2abcc;       /* what is beside the point */
  --text-faint: #727b9c;     /* what is only there to fill, as other months' days */
  --border: #2b3a6b;         /* a hairline between or around surfaces */
  --border-faint: #222e57;   /* fainter, as the lines between days */
  --border-strong: #7482b3;  /* the edge of what takes input */
  --accent: #22d3ee;         /* what has focus, and what is picked out */
  --on-accent: #0c1226;      /* text on the accent */
  --accent-tint: rgba(34, 211, 238, 0.12); /* behind what is on, faintly */
  /* --accent-tint-solid, the tint laid on --surface, solid, for what is
   * picked out on a window's glass, is worked out from the two, unless
   * a theme names it itself. */
  --accent-raised: #4edbf1; /* the accent under the pointer */
  --danger: #f8616d;         /* what is urgent or wrong */
  --warning: #fde047;        /* what to be wary of */
  --success: #a3e635;        /* what is done, or well */
  --capture: #f8616d;        /* the screen is being captured */
  /* Glass: the surface, at as much of itself as text on it needs to be
   * read over anything, and light along its top as on the rim of a sheet.
   * Everything that floats is glass, and a titlebar, and the bar:
   *   menu {
   *     background: var(--surface);
   *     backdrop-filter: none;
   *   }
   * makes a menu solid again. Give the surface another colour, and these
   * too. */
  --glass-thin: rgba(20, 28, 56, 0.7);    /* the panel: text on it, never dim */
  --glass-thick: rgba(20, 28, 56, 0.84);  /* menus, notifications, the launcher */
  --glass-sealed: rgba(20, 28, 56, 0.95); /* a notice, which is to be read */
  --glass-rim: rgba(255, 255, 255, 0.06); /* the light along the top */
  /* Kept for themes that name it; a titlebar is `--glass-window-dim`. */
  --glass-thick-dim: rgba(16, 23, 47, 0.84);
  /* A window's glass, its titlebar's and the ground of omorfos's own
   * windows under it, one sheet: thicker than what floats, as an
   * application writes on it what is read and what takes input, End task
   * in the colour of danger among them, at 4.5 to 1 and 3 to 1 over the
   * worst behind it; the least that is (ADR 138). */
  --glass-window: rgba(20, 28, 56, 0.93);
  --glass-window-dim: rgba(16, 23, 47, 0.91); /* where focus is elsewhere */
  --shade: rgba(0, 0, 0, 0.16); /* over what scrolls, at an edge with more past it */
  --sunken: rgba(0, 0, 0, 0.14); /* what is set into a card, as a box that scrolls */
  --scrollbar: rgba(255, 255, 255, 0.5); /* where in what scrolls one is */
  --scrollbar-hover: rgba(255, 255, 255, 0.72);
  /* What is the same for everything that floats, and for a window: the
   * hairline round it, and how far what is behind it is blurred where it
   * is glass. The hairline is light that can be seen through, so that it
   * is there over anything and loud over nothing. `--edge: none` does
   * without it everywhere; a `border` or a `backdrop-filter` of a part's
   * own changes that part alone. */
  --edge: 1px solid rgba(255, 255, 255, 0.08);
  /* The shadow of everything that floats, one for all as the hairline is:
   * soft enough over a white page that it reads as depth and not as an
   * edge of its own. */
  --shadow-float: 0 12px 32px rgba(0, 0, 0, 0.24);
  --blur: 32px;
  /* A titlebar's buttons, which are the same colours in the light scheme,
   * where they have an edge to be seen by on cream. */
  --close: #f8616d;
  /* The bead that closes a card, on its glass: in the light scheme, the
   * colour of danger, which is seen there. */
  --close-on-glass: var(--close);
  --close-pressed: #d64a57; /* the one that closes a card, held */
  --minimize: #fde047;
  --maximize: #a3e635;
  --on-button: #0c1226;      /* the sign on one */
  --button-rim: transparent;

  /* What programs are told to write code and terminals in, at the size of
   * the rest; and what omorfos writes the name of a key drawn as a key in. */
  --font-monospace: JetBrains Mono, monospace;

  /* What everything is written in, and the colour of what is written,
   * which every element has unless it is given its own (ADR 110). */
  color: var(--text);
  font-family: Inter, sans-serif; /* Inter where it is installed */
  font-size: 11pt;
}

/* Colours take a moment to change when a part's state does. To have them
 * change at once, write `*, *::backdrop { transition: none; }` in your
 * theme. */
*, *::backdrop { transition: 120ms ease-out; }

/* What comes onto the screen takes a little longer than a colour does to
 * change, and leaves quicker than it came, so that what has been dismissed
 * is not in the way of what is next: it comes over its own transition,
 * from how it is in @starting-style, a little small and not yet seen; and
 * it goes over the one it has :state(closing), to how it is then, a little less
 * small. `scale` is only for this: how large a part is drawn as it comes
 * and goes. */
window,
menu,
notice,
tooltip,
panel,
notification,
launcher,
launcher > modes,
switcher,
dialog.question,
dialog.password,
lock > dialog,
dialog.about,
dialog.move {
  transition: 180ms ease-out;
}
window:state(closing),
menu:state(closing),
notice:state(closing),
tooltip:state(closing),
panel:state(closing),
notification:state(closing),
launcher:state(closing),
launcher > modes:state(closing),
switcher:state(closing),
dialog.question:state(closing),
dialog.password:state(closing),
lock > dialog:state(closing),
dialog.about:state(closing),
dialog.move:state(closing) {
  transition: 120ms ease-in;
  scale: 98%;
  opacity: 0;
}
@starting-style {
  window,
  menu,
  notice,
  tooltip,
  panel,
  notification,
  launcher,
  launcher > modes,
  switcher,
  dialog.question,
  dialog.password,
  lock > dialog,
  dialog.about,
  dialog.move {
    scale: 96%;
    opacity: 0;
  }
}
/* What dims the screen behind the launcher only fades, being as large as
 * the screen. */
launcher:state(closing)::backdrop { opacity: 0; }
@starting-style {
  launcher::backdrop { opacity: 0; }
}

desktop { background: var(--background); }

/* A window's frame. Its sizes are taken from the rule without a state.
 * Its edge is the hairline of everything that floats, with focus or
 * without: focus is in the titlebar, and in the shadow; `border: none`
 * does without it. A window that fills the screen, or a part of it beside
 * others, floats over nothing and has none.
 * The shadow says the window floats over the desktop, and how far: the one
 * with focus is lifted higher. A shadow is black and falls straight down;
 * `box-shadow: none` does without it. */
window {
  border: var(--edge);
  border-radius: 12px;
  box-shadow: 0 4px 12px rgba(0, 0, 0, 0.14);
  /* What fills a frame where its program has not drawn yet, while the
   * frame is dragged larger by its edge. */
  background: var(--surface);
  /* What is behind a program, blurred where it asks to be see-through, as
   * far as behind its titlebar, so that the two are one sheet (ADR 138).
   * `backdrop-filter: none` gives programs no blur. */
  backdrop-filter: blur(var(--blur));
}
window:focus-within { box-shadow: 0 8px 24px rgba(0, 0, 0, 0.28); }

/* The line between windows that share a workspace. */
desktop > separator { color: var(--border); }

/* A window offered in a part with nothing in it: the box round its picture
 * and its title, and the title, brighter under the pointer, on a ground of
 * its own, as the overview's title is, whatever the wallpaper is. */
desktop > button.offer {
  padding: 0 8px;
  background: var(--surface);
  color: var(--text-dim);
  border: 1px solid var(--border);
  border-radius: 10px;
}
desktop > button.offer:hover { color: var(--text); }

/* A titlebar is a window's glass: what is behind it blurred, under the
 * surface at as much of itself as what is written on it needs. omorfos's
 * own windows stand on the same glass under it, one sheet with it, solid
 * where it cannot be blurred (ADR 138). `backdrop-filter: none` and a
 * background that cannot be seen through make it solid. */
window > titlebar {
  height: 48px;
  background: var(--glass-window-dim);
  color: var(--text-dim);
  backdrop-filter: blur(var(--blur));
  box-shadow: inset 0 1px var(--glass-rim);
}
window:focus-within > titlebar {
  background: var(--glass-window);
  color: var(--text);
}
/* A window that fills the screen, or a part of it beside others, does not
 * float, and its titlebar has no rim: under a line between two rows of
 * windows, the rim would be a second line. */
window:fullscreen > titlebar { box-shadow: none; }

/* A title in a titlebar: in the middle of it where it is alone. Where
 * there are several, each is a tab, and the border on the left is the
 * line between one tab and the next. */
window > titlebar > tab {
  padding: 0 12px;
  color: var(--text-dim);
  border-left: 1px solid var(--border);
}
/* The tab shown is underlined, in dim text's colour where focus is
 * elsewhere, as a hairline's would not be seen (3 to 1, WCAG 1.4.11). */
window > titlebar > tab:checked { border-bottom: 2px solid var(--text-dim); }
window:focus-within > titlebar > tab:checked {
  color: var(--text);
  border-bottom-color: var(--accent);
}

/* The buttons at the left of a titlebar: close, minimize, maximize. Each
 * is a box in its share of the titlebar, as wide as its min-width with its
 * margin around it, and its color is that of the sign drawn on it. They
 * are in a window that is :focus-within, and each is :hover while the
 * pointer is on it. They are in the titlebar's controls, which are :hover
 * while the pointer is on any of them: named before a button, as below,
 * they have all three show their signs at once. Give one a min-width of 0
 * to do without it. */
window > titlebar > controls > button.close,
window > titlebar > controls > button.minimize,
window > titlebar > controls > button.maximize {
  min-width: 16px;
  margin: 16px 4px;
  border: 1px solid var(--button-rim);
  border-radius: 8px;
  background: var(--border);
  color: transparent;
}
window > titlebar > controls > button.close { margin-left: 12px; }
window:focus-within > titlebar > controls > button.close,
window > titlebar > controls:hover > button.close { background: var(--close); }
window:focus-within > titlebar > controls > button.minimize,
window > titlebar > controls:hover > button.minimize {
  background: var(--minimize);
}
window:focus-within > titlebar > controls > button.maximize,
window > titlebar > controls:hover > button.maximize {
  background: var(--maximize);
}
window > titlebar > controls:hover > button.close,
window > titlebar > controls:hover > button.minimize,
window > titlebar > controls:hover > button.maximize {
  color: var(--on-button);
}

/* What floats over windows casts a deeper shadow than they do. */
menu {
  background: var(--glass-thick);
  backdrop-filter: blur(var(--blur));
  border: var(--edge);
  border-radius: 10px;
  box-shadow: var(--shadow-float), inset 0 1px var(--glass-rim);
}
/* A sign is 8 from the row's start, from its top and bottom, and from its
 * label. */
menu > item {
  height: 32px;
  padding: 0 12px 0 8px;
}
menu > item:hover { background: var(--surface-raised); }
/* A row that takes nothing for now, as the task manager's Grid where two
 * graphs cannot stand side by side: dim, its sign too, and never lit nor
 * pressed, as what is :disabled is (DESIGN.md). */
menu > item:disabled { color: var(--text-dim); }
menu > item:disabled > icon { color: var(--text-dim); }
/* The row the pointer's button is held on, chosen as it is let go there
 * (ADR 113), its words in the text's colour on the accent's tint: never
 * dim there, as a row that takes nothing would otherwise be, should it be
 * held and disabled at once, and dim text on the tint is under 4.5 to 1. */
menu > item:active {
  background: var(--accent-tint);
  color: var(--text);
}
menu > separator { color: var(--border); }
/* A panel taller than its screen scrolls: the shade at an edge past which
 * there are more rows, as a card's list has, and the thin bar at its right
 * that says where in it one is (ADR 123's addendum of 9 December 2026). */
menu > shade {
  height: 16px;
  color: var(--shade);
}
menu > scrollbar {
  min-width: 4px;
  background: var(--scrollbar);
  border-radius: 2px;
}
/* What stands before a row's label, in the accent while what the row
 * turns on and off is on. */
menu > item > icon {
  padding: 3px;
  border-radius: 6px;
}
/* A sign that is on is in the accent, on nothing of its own: a square of
 * the accent behind it left it under 3 to 1 over glass at its worst. */
menu > item:checked > icon { color: var(--accent); }
/* On the row being pressed, the sign is in the text's colour, on or off:
 * the accent on its own tint is under 3 to 1, and it is only for as long
 * as the button is held. */
menu > item:active > icon { color: var(--text); }
/* The keys that do what a row does, at its end; on the row being pressed,
 * in the text's own colour, as dim on the tint of the accent is under 4.5
 * to 1. */
menu > item > kbd { color: var(--text-dim); }
menu > item:active > kbd { color: var(--text); }
/* The row the keyboard is on, in the accent: seen from across the room,
 * where the pointer's is only raised. */
menu > item:focus {
  background: var(--accent);
  color: var(--on-accent);
}
menu > item:focus > icon { color: var(--on-accent); }
menu > item:focus > kbd { color: var(--on-accent); }

/* What is wrong with the configuration, when it was last read. */
/* Its glass is as thick as the prompt's: what is wrong is said in red,
 * which is read over a white window at no less. */
notice {
  padding: 12px;
  background: var(--glass-sealed);
  backdrop-filter: blur(var(--blur));
  border: 1px solid var(--danger);
  border-radius: 10px;
  box-shadow: var(--shadow-float), inset 0 1px var(--glass-rim);
}
notice > heading { color: var(--danger); }

tooltip {
  padding: 4px 8px;
  background: var(--glass-thick);
  backdrop-filter: blur(var(--blur));
  border: var(--edge);
  border-radius: 10px;
  box-shadow: var(--shadow-float), inset 0 1px var(--glass-rim);
}

/* The mark shown while a program takes pictures of the screen. */
capture {
  background: var(--background);
  color: var(--capture);
  border-radius: 6px;
}

/* The line round a screen or a window while it is shared or recorded,
 * which is in no picture of it. */
frame.capture { border: 2px solid var(--capture); }

/* The panel, and what is on it: the workspaces, a task for each window on
 * the one being shown, and the clock. A margin on the panel moves it in
 * from the edges of the screen. All that is written on it is in the full
 * colour of text, as it is to be when it is thin glass. */
panel {
  height: 28px;
  background: var(--glass-thick);
  backdrop-filter: blur(var(--blur));
}
panel > workspace, panel > task {
  padding: 0 12px;
}
panel > workspace { min-width: 28px; }
panel > task { max-width: 240px; }
panel > workspace:checked, panel > task:checked {
  background: var(--surface-raised);
  border-bottom: 2px solid var(--accent);
}
panel > clock {
  padding: 0 12px;
}
/* What the keyboard rings on the bar, given it by `focus_panel`: a ring
 * inside it, the padding narrowed by as much, so that its label stays. */
panel > workspace:focus, panel > task:focus, panel > clock:focus {
  border: 2px solid var(--accent);
  padding: 0 10px;
}

/* What hangs from a bar, as the month from the clock: a box as a menu's,
 * and its rows and buttons. The days of a month are a faint grid, with
 * room between them; the week and the weekday of the day under the
 * pointer stand out more, that day the most, and today is in the accent.
 * The days of the months beside it, filling its weeks, are faded. */
popover {
  padding: 8px;
  background: var(--glass-thick);
  backdrop-filter: blur(var(--blur));
  border: var(--edge);
  border-radius: 10px;
  box-shadow: var(--shadow-float), inset 0 1px var(--glass-rim);
}
popover > item {
  border-radius: 6px;
}
popover > item:hover { background: var(--surface-raised); }
popover > calendar > day, popover > calendar > day.outside {
  height: 32px;
  min-width: 32px;
  margin: 2px;
  border: 1px solid var(--border-faint);
  border-radius: 6px;
}
/* The days of the months beside the one shown are read too: dim, and with
 * no box, as the month's own have. */
popover > calendar > day.outside {
  color: var(--text-dim);
  border-color: transparent;
}
popover > calendar > day:state(in-line),
popover > calendar > day.outside:state(in-line) { border-color: var(--border); }
popover > calendar > day:hover, popover > calendar > day.outside:hover {
  background: var(--surface-raised);
  border: 2px solid var(--accent);
}
popover > calendar > day:state(today),
popover > calendar > day.outside:state(today) {
  background: var(--accent);
  border-color: var(--accent);
  color: var(--on-accent);
}
popover > calendar > day:state(today):hover,
popover > calendar > day.outside:state(today):hover {
  border-color: var(--text);
}

/* The launcher: where a name is typed, and the programs that match. The
 * launcher is as wide as its min-width. */
launcher {
  min-width: 480px;
  padding: 12px;
  background: var(--glass-thick);
  backdrop-filter: blur(var(--blur));
  border: var(--edge);
  /* With nothing typed, a bar with half circles for ends, round about
   * its field's: half as tall as the two of them, its field and its
   * border and padding. */
  border-radius: 41px;
  box-shadow: var(--shadow-float), inset 0 1px var(--glass-rim);
  /* A little slower to come than the rest, and slower again to leave. */
  transition: 220ms ease-out;
}
launcher:state(closing) {
  transition: 140ms ease-in;
  scale: 96%;
}
/* The field is large, and of the launcher's own glass, as Spotlight's. */
launcher > input {
  height: 56px;
  margin: 0 0 8px 0;
  padding: 0 8px;
  font-size: 20pt;
  border-radius: 28px;
}
/* What is typed, when all of it is chosen, as Ctrl+A chooses it. */
launcher > input::selection {
  background: var(--accent);
  color: var(--on-accent);
}
/* A row has two lines: the name, and under it what the program says of
 * itself, if the launcher shows that; its icon is as tall as both. */
launcher > list > item {
  height: 56px;
  padding: 8px 14px;
  border-radius: 28px;
}
/* The row lit, by the arrows or the pointer: a tint of the accent behind
 * it and a ring of the accent 2 wide inside its edge, its padding 2 less
 * so that its words stay where they were; its words in the text's colour,
 * as dim is under 4.5 to 1 on the tint, and a program's icon in its own
 * colours (ADR 123). */
launcher > list > item:checked {
  padding: 6px 12px;
  background: var(--accent-tint);
  border: 2px solid var(--accent);
}
/* What a program says of itself, where the launcher is set to show it. */
launcher > list > item > description { color: var(--text-dim); }
launcher > list > item:checked > description { color: var(--text); }
/* A program in the grid of every program: its icon, half as wide as the
 * room inside its padding, over its name. It is as wide as its min-width. */
launcher > grid > item {
  min-width: 112px;
  padding: 8px;
  border-radius: 16px;
}
launcher > grid > item:checked {
  padding: 6px;
  background: var(--accent-tint);
  border: 2px solid var(--accent);
}
/* The best of all, alone at the top of what is found: outlined while
 * nothing is lit, as what Enter takes, and lit as any row, its outline
 * left out while another is lit. */
launcher > list > item.top {
  height: 64px;
  padding: 7px 14px;
  font-weight: 600;
  border: 1px solid var(--accent);
  border-radius: 32px;
}
launcher > list > item.top:checked {
  padding: 6px 13px;
  background: var(--accent-tint);
  border: 2px solid var(--accent);
}
/* A key drawn as a key, the same wherever it is (ADR 123): small and
 * quiet, a dim ground with a hairline round it, its name in small letters
 * of fixed width. The key that Enter is, at the end of the row it will
 * take: the top hit while what is typed has the keyboard, the row lit once
 * one is; Escape at the right end of the field, which clears what is
 * typed and then closes it; the key that goes to a mode, after its name,
 * which `display: none` leaves out; a key in a line at a foot; and those
 * on the cards. */
launcher > input > kbd,
launcher > list > item > kbd,
launcher > modes > button > kbd,
launcher > legend > kbd,
dialog.about > kbd,
dialog.about > legend > kbd,
dialog.move > kbd {
  padding: 0 5px;
  background: var(--surface-dim);
  color: var(--text);
  font-family: var(--font-monospace);
  font-size: 9pt;
  border: var(--edge);
  border-radius: 6px;
}
/* The heading over each section of what is found: small and dim, with
 * more room above it than below, so that it is the head of what follows
 * it; the one at the top of what is in sight has none of its margin above
 * it (ADR 123). */
launcher > list > heading {
  margin: 12px 0 0 0;
  padding: 4px 14px;
  color: var(--text-dim);
  font-size: 9pt;
  font-weight: 600;
}
/* Each mode on glass of its own, which is exactly its button, 8 over the
 * launcher and 8 from the next, while the pointer is over the launcher or
 * them, or the keyboard is on them, coming out one by one and folding
 * back (ADR 123); and the mode, which fills its glass. */
launcher > modes {
  margin: 0 0 8px 0;
  background: var(--glass-thick);
  backdrop-filter: blur(var(--blur));
  border-radius: 16px;
  box-shadow: var(--shadow-float), inset 0 1px var(--glass-rim);
}
launcher > modes > button {
  padding: 6px 12px;
  border: var(--edge);
  border-radius: 16px;
}
launcher > modes > button:hover { background: var(--accent-tint); }
launcher > modes > button:checked {
  background: var(--accent);
  color: var(--on-accent);
}
/* The mode the keyboard is on, after Up from what is typed, has a ring of
 * the accent 2 wide inside its edge, as the lit row has, there being
 * nothing outside its glass to draw on; on the mode shown, which is filled
 * with the accent, the ring is in the colour written on it. */
launcher > modes > button:focus {
  padding: 5px 11px;
  border: 2px solid var(--accent);
}
launcher > modes > button:checked:focus { border-color: var(--on-accent); }
/* On the mode shown, filled with the accent, its key turned about, so
 * that it is seen on any accent. */
launcher > modes > button:checked > kbd {
  background: var(--on-accent);
  color: var(--accent);
}
/* The line at the foot, under a hairline from edge to edge, its padding
 * measured from the launcher's border, that says what the keys do to
 * what is lit or typed, and how many are found, at the caption's size and
 * dim; and a key in it, drawn as a key is on the card of the keys (ADR
 * 123). */
launcher > legend {
  margin-top: 8px;
  padding: 9px 24px 0 24px;
  color: var(--text-dim);
  font-size: 9pt;
  border-top: var(--edge);
}
/* The faint dot between one thing the line at the foot says and the
 * next (ADR 123). */
launcher > legend > separator { color: var(--text-faint); }
/* How many are found, at the right of the line at the foot, in the
 * monospaced font, so that its figures stand in columns (ADR 123). */
launcher > legend > status {
  font-family: var(--font-monospace);
}
/* The rest of the screen while the launcher is open. A click on it closes
 * the launcher. Give it a see-through colour to dim what is behind. */
launcher::backdrop { background: transparent; }

/* A notification. The margin is the room between one and the next, and
 * between them and the edges of the screen. One a program marks critical
 * is :state(urgent). */
notification {
  min-width: 340px;
  margin: 8px;
  padding: 12px;
  background: var(--glass-thick);
  backdrop-filter: blur(var(--blur));
  border: var(--edge);
  border-radius: 10px;
  box-shadow: var(--shadow-float), inset 0 1px var(--glass-rim);
}
notification:hover { border-color: var(--border-strong); }
notification:focus { border-color: var(--accent); }
notification:state(urgent) { border-color: var(--danger); }
notification > title {
  font-weight: 600;
}
notification > body { color: var(--text-dim); }
/* How full something a notification tells of is, such as the volume: the
 * background is the whole, the colour how much of it is full, and the
 * border where the whole ends, seen at 3 to 1 on the glass as the faint
 * background is not. */
notification > meter {
  margin-top: 8px;
  background: var(--border);
  color: var(--accent);
  border: 1px solid var(--text-dim);
  border-radius: 4px;
}

/* What the portals and omorfos ask, whether an application may see the
 * screen or the session is to end, `dialog.question`; the box that asks
 * for a password, `dialog.password`; and what the lock screen asks, in its
 * middle, `lock > dialog`: each alike, as are the welcome card's buttons
 * and a notification's, until a theme says otherwise. The button that gives is :default. The
 * border is also the ring of the loupe a colour on the screen is picked
 * with. */
dialog.question,
dialog.password,
lock > dialog {
  padding: 20px;
  background: var(--surface);
  border: 1px solid var(--border-strong);
  border-radius: 12px;
  box-shadow: var(--shadow-float);
}
dialog.question > detail,
dialog.password > detail { color: var(--text-dim); }
dialog.question > button,
dialog.password > button,
lock > dialog > button,
dialog.welcome > button,
notification > button {
  height: 36px;
  padding: 0 20px;
  background: var(--surface-dim);
  border-radius: 6px;
}
dialog.question > button:hover,
dialog.password > button:hover,
lock > dialog > button:hover,
dialog.welcome > button:hover,
notification > button:hover { background: var(--surface-raised); }
dialog.question > button:default,
dialog.password > button:default,
lock > dialog > button:default,
dialog.welcome > button:default {
  background: var(--accent);
  color: var(--on-accent);
}
/* The one that goes on, under the pointer, raised from the accent, as the
 * others are from their ground (finding 1 of the review of 1 December). */
dialog.question > button:default:hover,
dialog.password > button:default:hover,
lock > dialog > button:default:hover,
dialog.welcome > button:default:hover { background: var(--accent-raised); }
/* A button the pointer's button is held on, which acts as it is let go
 * there (ADR 113), the one that goes on as well, in the ordinary colour
 * on the tint. */
dialog.question > button:active,
dialog.question > button:default:active,
dialog.password > button:active,
dialog.password > button:default:active,
lock > dialog > button:active,
lock > dialog > button:default:active,
dialog.welcome > button:active,
dialog.welcome > button:default:active,
notification > button:active {
  background: var(--accent-tint);
  color: var(--text);
}
/* What the keyboard is on has a ring of the accent, a little way out from
 * it, which shows round a button filled with the accent as well as round
 * one that is not. */
dialog.question > button:focus,
dialog.password > button:focus,
lock > dialog > button:focus,
dialog.welcome > button:focus,
notification > button:focus {
  outline: 2px solid var(--accent);
  outline-offset: 2px;
}
/* While what was typed is checked, the box takes no key and no press,
 * and its buttons say so: dim, with nothing picked out, the one that goes
 * on as well (finding 22 of the review of 26 November 2026). */
dialog.question > button:disabled,
dialog.question > button:default:disabled,
dialog.password > button:disabled,
dialog.password > button:default:disabled,
lock > dialog > button:disabled,
lock > dialog > button:default:disabled,
dialog.welcome > button:disabled,
dialog.welcome > button:default:disabled {
  background: var(--surface-dim);
  color: var(--text-dim);
}
dialog.password > input,
lock > dialog > input {
  padding: 8px;
  background: var(--surface-raised);
  border: 1px solid var(--border-strong);
  border-radius: 6px;
}
dialog.password > input:focus,
lock > dialog > input:focus {
  border-color: var(--accent);
  outline: 2px solid var(--accent);
  outline-offset: 2px;
}
/* And what is typed, while it is checked. */
dialog.password > input:disabled,
lock > dialog > input:disabled { color: var(--text-dim); }
/* What is typed, when all of it is chosen, as Ctrl+A chooses it. */
dialog.password > input::selection,
lock > dialog > input::selection {
  background: var(--accent);
  color: var(--on-accent);
}
/* The lock screen, under what it asks and its time, which is written in
 * its colour and font. */
lock { background: var(--background); }

/* The switcher on Alt+Tab: its box, each window's place in rows, and the
 * title. In rows, the box is in the middle of the screen, each place in it
 * with its picture over its title, as wide as its min-width. On a diagonal,
 * the box is under the queue, with the title of the one picked. The one
 * picked is :checked. */
switcher {
  padding: 12px;
  background: var(--glass-thick);
  backdrop-filter: blur(var(--blur));
  border: var(--edge);
  border-radius: 12px;
  box-shadow: var(--shadow-float), inset 0 1px var(--glass-rim);
}
switcher > item {
  min-width: 200px;
  padding: 8px;
  border: 2px solid transparent;
  border-radius: 6px;
}
switcher > item:checked {
  background: var(--surface-raised);
  border-color: var(--accent);
}
/* On a diagonal, each window in the switcher: its border round its picture,
 * its padding away. The one picked is :checked. */
switcher > thumbnail {
  padding: 4px;
  border: 2px solid transparent;
  border-radius: 10px;
}
switcher > thumbnail:checked { border-color: var(--accent); }
/* The screen behind the switcher: dimmed, and blurred out of focus. */
switcher::backdrop {
  background: rgba(0, 0, 0, 0.35);
  backdrop-filter: blur(16px);
}
/* The overview: each window in it, its border round its picture, its
 * padding away, the one picked :checked; the title of the one picked,
 * under it; each workspace in the strip along the top, the one shown :checked
 * and one under the pointer :hover; the button after them that makes a
 * new workspace, its plus in its colour; and the screen behind it all,
 * dimmed and blurred out of focus. */
overview > thumbnail {
  padding: 4px;
  border: 2px solid transparent;
  border-radius: 10px;
}
overview > thumbnail:checked { border-color: var(--accent); }
overview > title {
  padding: 4px 10px;
  background: var(--surface);
  border-radius: 6px;
}
overview > workspace {
  border: 2px solid var(--border);
  border-radius: 6px;
}
overview > workspace:hover { border-color: var(--text); }
overview > workspace:checked { border-color: var(--accent); }
overview > button.add {
  border: 2px solid var(--border);
  border-radius: 6px;
}
overview > button.add:hover { border-color: var(--text); }
/* The button on a window, or a workspace, in the overview that closes it:
 * a disc of a menu's glass, ringed and crossed in the colour of closing. */
overview > thumbnail > button.close {
  background: var(--glass-thick);
  color: var(--close);
  border: 2px solid var(--close);
  border-radius: 13px;
}
overview::backdrop {
  background: rgba(0, 0, 0, 0.5);
  backdrop-filter: blur(16px);
}

/* The screens shown still, to pick what a picture is to be of: what is not
 * picked is dimmed by the background, and what is drawn has the border. */
picker {
  background: #00000066;
  border: 2px solid var(--accent);
}

/* What dims the session while a prompt asks for a secret, such as the
 * administrator's password, and blurs it: nothing a program draws can dim
 * and blur it so. `backdrop-filter: none` dims it alone. */
sealed {
  background: rgba(0, 0, 0, 0.5);
  backdrop-filter: blur(24px);
}

/* "About omorfos", from the root menu: the name and version, what the
 * computer is, and what is someone else's under its headings, whose each
 * is dimmer, as is the line at its foot that says how it is put away. It
 * is glass, as glass is drawn everywhere; Escape, a press beside it or
 * its button that closes, `button.close`, in its top corner, puts it
 * away, and its button copies what the computer is. */
dialog.about {
  padding: 20px;
  background: var(--glass-thick);
  backdrop-filter: blur(var(--blur));
  border: var(--edge);
  border-radius: 12px;
  box-shadow: var(--shadow-float), inset 0 1px var(--glass-rim);
}
dialog.about > heading {
  font-weight: 600;
}
/* The heading over a section of what it lists, as a section's heading in
 * the launcher is: small and dim, with more room above it than below; the
 * first has none of its margin above it (ADR 123). */
dialog.about > heading.section {
  margin: 12px 0 0 0;
  padding: 4px 0;
  color: var(--text-dim);
  font-size: 9pt;
  font-weight: 600;
}
dialog.about > detail { color: var(--text-dim); }
/* The line at a card's foot that says how it is put away, faint, at its
 * left, under a hairline from edge to edge, its padding measured from the
 * card's border; and a key in it, drawn as a key where keys are drawn by
 * their signs (ADR 123). */
dialog.about > legend {
  /* As much room over what it says as the card's padding under it, so
   * that it and a card's buttons stand in the middle of the foot. */
  padding: 20px 20px 0 20px;
  color: var(--text-dim);
  border-top: var(--edge);
}
/* Copy, small, at the right of the heading of what it copies. */
dialog.about > button {
  padding: 2px 8px;
  font-size: 9pt;
  background: var(--surface-dim);
  border-radius: 6px;
}
dialog.about > button:hover { background: var(--surface-raised); }
/* For a moment once it has copied, it says so, in the colour of what is
 * done, with a tick. */
dialog.about > button:state(copied) {
  background: var(--success);
  color: var(--background);
}
/* The button that closes a card, in its top corner on the side a
 * titlebar's buttons are: a titlebar's bead of 16, its cross always shown,
 * 12 in from the corner, its margin making a box of 32 that a press takes,
 * mirrored at the right as a titlebar's margin is. It is the colour of
 * closing on dark glass, and of danger on cream, where that one is not
 * seen at 3 to 1 (ADR 123). */
dialog.about > button.close,
dialog.about > button.close:hover {
  min-width: 16px;
  margin: 12px 4px 4px 12px;
  padding: 0;
  border-radius: 8px;
  font-size: 11pt;
  background: var(--close-on-glass);
  color: var(--background);
}
dialog.about > button.close:focus {
  outline: 2px solid var(--accent);
  outline-offset: 2px;
}
/* A card's buttons held, as a press on them acts as it is let go there
 * (ADR 113): Copy on the accent's tint, as a question's button is, and the
 * one that closes in a red its cross is seen on in either scheme. */
dialog.about > button:active {
  background: var(--accent-tint);
  color: var(--text);
}
dialog.about > button.close:active { background: var(--close-pressed); }
/* The box set into "About" that lists what is someone else's and scrolls,
 * a little darker than its glass (ADR 123). */
dialog.about > box {
  /* Wider at the right, where the bar that says where in it one is stands
   * clear of its words. */
  padding: 0 16px 0 12px;
  background: var(--sunken);
  border-radius: 10px;
}
/* The version beside the name on "About", in a small pill (ADR 123). */
dialog.about > version {
  padding: 0 8px;
  background: var(--surface-dim);
  color: var(--text-dim);
  border: var(--edge);
  border-radius: 10px;
}
/* A row of what a card lists, a hairline over it, as tall as a control at
 * least; and what a thing is, at the right of its row, in the monospaced
 * font (ADR 123). */
dialog.about > item {
  height: 28px;
  border-top: var(--edge);
}
dialog.about > value {
  font-family: var(--font-monospace);
}
/* The shade at an edge of a card's list past which there is more: a glow
 * round the middle of the edge, fading to nothing at its ends and at its
 * height, as deep as that; and whole once the list is scrolled as far,
 * from nothing at the top until it is scrolled at all (ADR 123). */
dialog.about > list > shade {
  height: 24px;
  color: var(--shade);
}
/* The thin bar that says where in a card's list one is, at its right, while
 * the pointer is over the list and for a moment after it is scrolled by
 * any means (ADR 123); seen at 3 to 1, as what is pressed is, brighter
 * under the pointer and brighter again while it is dragged. */
dialog.about > list > scrollbar {
  min-width: 4px;
  background: var(--scrollbar);
  border-radius: 2px;
}
dialog.about > list > scrollbar:hover { background: var(--scrollbar-hover); }
dialog.about > list > scrollbar:active { background: var(--text); }
/* What the keyboard is on, after Tab, has a ring of the accent a little
 * way out from it, as a question's button has: Copy, what a card lists,
 * which the keys of scrolling then scroll, and a row of it cut short,
 * which shows all of itself then (ADR 123). */
dialog.about > button:focus,
dialog.about > list:focus,
dialog.about > item:focus {
  outline: 2px solid var(--accent);
  outline-offset: 2px;
}
/* The heading of each step of the welcome card, large as what is typed in
 * the launcher is, and heavy as a heading is (ADR 123). The rest of the
 * card is drawn in "About"'s parts (ADR 126). */
dialog.welcome > heading {
  font-size: 20pt;
  font-weight: 600;
}
/* A picture the welcome card offers to choose by, three to a row: rounded
 * no more than its padding, so that the picture keeps inside it and its
 * ring; raised under the pointer and on the tint held, as a button is; the
 * one in use bordered in the accent, the one the keyboard is on ringed in
 * it (ADR 126). */
dialog.welcome > thumbnail {
  padding: 4px;
  background: var(--surface-dim);
  border: 2px solid transparent;
  border-radius: 6px;
}
dialog.welcome > thumbnail:hover { background: var(--surface-raised); }
dialog.welcome > thumbnail:checked { background: var(--accent-tint); }
dialog.welcome > thumbnail:active { background: var(--accent-tint); }
dialog.welcome > thumbnail:focus {
  outline: 2px solid var(--accent);
  outline-offset: 2px;
}
/* What says a window is moved or resized by the keyboard, in the middle of
 * it, on glass as everything that floats is: what is done, where it is or
 * how large, and each key drawn as a key. */
dialog.move {
  padding: 16px 20px;
  background: var(--glass-thick);
  backdrop-filter: blur(var(--blur));
  border: var(--edge);
  border-radius: 12px;
  box-shadow: 0 12px 32px rgba(0, 0, 0, 0.36), inset 0 1px var(--glass-rim);
}
dialog.move > detail { color: var(--text-dim); }
/* A table in an application's window, as the task manager's list of
 * processes, on the window's ground, its titlebar's glass, with no ground
 * of its own (ADR 138). Its headings are captions, small, dim and heavy
 * over a hairline, the one sorted by in the text's colour beside a sign of
 * which way; each heading's padding is the room either side of every cell under it, and
 * stays as the ring takes the hairline's place. Its rows are as tall as a
 * control, raised under the pointer, the one chosen on the accent's tint
 * laid on the surface, solid, as its edge is seen at 3 to 1 on no tint
 * over glass (ADR 138), with an edge 2 wide inside it, which turns the
 * accent where the keyboard is on it (ADR 123), and one whose process has
 * ended dim, as it says in words. */
table > heading {
  height: 28px;
  padding: 0 12px;
  color: var(--text-dim);
  font-size: 9pt;
  font-weight: 600;
  border-bottom: 1px solid var(--border);
}
table > heading:state(sorted) { color: var(--text); }
table > heading:hover { background: var(--surface-raised); }
table > heading:focus {
  padding: 0 10px;
  border: 2px solid var(--accent);
  border-radius: 6px;
}
table > row { height: 32px; }
table > row:hover { background: var(--surface-raised); }
table > row:disabled { color: var(--text-dim); }
table > row:checked {
  background: var(--accent-tint-solid);
  border: 2px solid var(--border-strong);
  border-radius: 6px;
}
table > row:checked:focus { border-color: var(--accent); }
/* Where in a table's rows one is, at its right, as a card's bar is. */
table > scrollbar {
  min-width: 4px;
  margin-right: 2px;
  background: var(--scrollbar);
  border-radius: 2px;
}
/* The shade at an edge of a table's rows past which there are more, as a
 * card's list has it (ADR 123): under the headings once it is scrolled,
 * at the foot while more are below, a glow round the middle of the edge
 * as deep as its height, whole once the rows are scrolled as far. The task
 * manager's list of graphs is shaded by it too (ADR 138). */
table > shade {
  height: 24px;
  color: var(--shade);
}
/* A chart in an application's window, as the task manager's graphs, on the
 * ground of the tile it is drawn in (ADR 138). Its axes are light hairlines at the left and
 * the foot, with what is written along them dim and small; its lines are
 * the accent, told apart by their dashes, the first over the accent's tint
 * where it is filled. The moment pointed at is a fine line across it, the
 * same moment on every chart shown, what is said of it written in its head;
 * `chart > readout`, the box that stood beside it until 8 December 2026,
 * is drawn by nothing now (ADR 138). The ring where the keyboard is on
 * it takes the place of padding, so that nothing in it moves (ADR 123).
 * Where charts stand side by side, as in a grid, each is as wide as its
 * min-width at the least, room for its head and its axes. */
chart {
  min-width: 320px;
  padding: 4px;
  background: var(--surface-dim);
  border-radius: 6px;
}
chart:focus {
  padding: 2px;
  border: 2px solid var(--accent);
}
chart > axis {
  color: var(--text-dim);
  font-size: 9pt;
  border-left: 1px solid var(--border);
  border-bottom: 1px solid var(--border);
}
chart > line {
  color: var(--accent);
  background: var(--accent-tint);
}
chart > crosshair { color: var(--text-dim); }
chart > readout {
  padding: 4px 8px;
  color: var(--text);
  background: var(--surface-raised);
  border: 1px solid var(--border);
  border-radius: 6px;
}
/* A row of chips, which choose one of a few, as the task manager's views
 * (DESIGN.md): pills as tall as a control, edged as what takes input is;
 * a step darker under the pointer, as the buttons beside them are; the one chosen filled with the accent and
 * heavier, so that it is told by more than its colour; and the one the
 * keyboard is on ringed, as anything is (ADR 123). */
chips > chip {
  height: 32px;
  padding: 0 12px;
  color: var(--text);
  border: 1px solid var(--border-strong);
  border-radius: 16px;
}
chips > chip:hover { background: var(--surface-dim); }
chips > chip:checked {
  color: var(--on-accent);
  background: var(--accent);
  border-color: var(--accent);
  font-weight: 600;
}
chips > chip:focus {
  outline: 2px solid var(--accent);
  outline-offset: 2px;
}
/* The task manager's window (ADR 138), with the same room at every side
 * of what is in it, and no ground of its own: it stands on the glass of
 * its titlebar, `window > titlebar`, one sheet with it, which the window
 * paints solid where it cannot be blurred. Its search is quiet: as tall as a
 * control, across the content's width, edged as what takes input is, with a
 * magnifier before what it says while nothing is typed, both dim; ringed
 * whenever it has the keyboard, however it got it, as a field that takes
 * typing is (DESIGN.md, ADR 138). Its buttons are pills, as the chips
 * beside them, a step darker under the pointer, on which the colour of
 * danger End task is
 * written in is still read at 4.5 to 1; Hold, on,
 * is filled with the accent and heavier, as the chip chosen is, so that
 * it is told by more than its colour; one that can do nothing for now is
 * dim, as DESIGN.md has it. A figure stands in a tile a step darker than
 * the window, with a hairline round it: what it is of small and dim over
 * it, and the figure large, in the monospaced face; a graph's tile is
 * titled at the size of the rest, heavier, beside its figure. Along the foot, a bar
 * under a hairline, its hint dim. */
tasks {
  min-width: 560px;
  padding: 16px;
}
tasks > input {
  height: 32px;
  padding: 0 8px;
  border: 1px solid var(--border-strong);
  border-radius: 6px;
}
tasks > input:hover { background: var(--surface-raised); }
tasks > input:focus {
  border-color: var(--accent);
  outline: 2px solid var(--accent);
  outline-offset: 2px;
}
tasks > input::placeholder { color: var(--text-dim); }
tasks > input::selection {
  background: var(--accent);
  color: var(--on-accent);
}
tasks > button {
  height: 32px;
  padding: 0 12px;
  border: 1px solid var(--border-strong);
  border-radius: 16px;
}
tasks > button:hover { background: var(--surface-dim); }
tasks > button:checked {
  color: var(--on-accent);
  background: var(--accent);
  border-color: var(--accent);
  font-weight: 600;
}
tasks > button:focus {
  outline: 2px solid var(--accent);
  outline-offset: 2px;
}
tasks > button:disabled {
  color: var(--text-dim);
  background: transparent;
  border-color: var(--border);
}
tasks > tile {
  padding: 12px;
  color: var(--text-dim);
  font-size: 9pt;
  background: var(--surface-dim);
  border: 1px solid var(--border);
  border-radius: 10px;
}
tasks > tile > figure {
  color: var(--text);
  font-family: var(--font-monospace);
  font-size: 14pt;
  font-weight: 600;
}
tasks > tile > heading {
  color: var(--text);
  font-size: 11pt;
  font-weight: 600;
}
tasks > footer {
  height: 56px;
  padding: 12px 0;
  color: var(--text-dim);
  border-top: 1px solid var(--border);
}
/* The heading of a menu drawn in a program's own window, as the task
 * manager's View: a caption, small, heavy and dim, as a heading over a part
 * of a list is (DESIGN.md), its words where the rows' signs stand. */
menu > heading {
  height: 28px;
  padding: 0 12px 0 8px;
  color: var(--text-dim);
  font-size: 9pt;
  font-weight: 600;
}
/* The column of a program's window that holds its views (DESIGN.md), a
 * step darker than the content, with a hairline along it; as wide as its
 * min-width open, and folded to a strip of its entries' signs, each entry
 * as wide as it is tall, by itself where the window is narrower than it
 * and the content's min-width (`tasks`). Its entries are rows: raised
 * under the pointer, as a row is; the view shown in the accent's tint and
 * heavier, with a bar of the accent at its start, so that it is told by
 * more than a tint; and the one the keyboard is on ringed, as anything
 * is (ADR 123). It opens over its transition, as something coming onto
 * the screen does, and folds over the quicker one it has
 * :state(closing); under reduce_motion it is open and folded at once. */
sidebar {
  min-width: 160px;
  padding: 8px;
  transition: 180ms ease-out;
  background: var(--surface-dim);
  border-right: 1px solid var(--border);
}
sidebar:state(closing) { transition: 120ms ease-in; }
sidebar > item {
  height: 32px;
  padding: 0 12px;
  color: var(--text);
  border-radius: 6px;
}
sidebar > item:hover { background: var(--surface-raised); }
sidebar > item:checked {
  background: var(--accent-tint);
  border-left: 3px solid var(--accent);
  font-weight: 600;
}
sidebar > item:focus {
  outline: 2px solid var(--accent);
  outline-offset: 2px;
}
```

</details>

That is the theme in its dark scheme. With `appearance.scheme: light` in
`config.yaml`, these are laid over it, so that the same rules draw it
light:

```css
/* The light scheme, laid over the built-in theme by
 * `appearance: { scheme: light }`: the same variables, in a warm cream
 * where the dark scheme has navy. The accent, and what is written on it,
 * come from `appearance.accent`. */
:root {
  --background: #fcf7e3;
  --surface: #fffdf4;
  --surface-dim: #f6f0da;
  --surface-raised: #ffffff;
  --text: #0c1226;
  --text-dim: #576382;
  --text-faint: #8d95a8;
  --border: #e4ddc4;
  --border-faint: #efead7;
  --border-strong: #7a8099;
  --danger: #c4303a;
  --close-on-glass: var(--danger); /* --close on cream is under 3 to 1 */
  --warning: #8a5a00;
  --success: #2f7a35;
  --capture: #c4303a;
  --glass-thin: rgba(255, 253, 244, 0.7);
  /* More of itself than in the dark scheme: dim text, and the accent as
   * text, are read on cream over an ordinary ground at no less. */
  --glass-thick: rgba(255, 253, 244, 0.89);
  --glass-sealed: rgba(255, 253, 244, 0.95);
  --glass-rim: transparent; /* light on cream is not seen */
  /* Kept for themes that name it, as it was: dim text on the dimmer
   * cream is read over an ordinary ground at this much of it. A titlebar
   * is `--glass-window-dim`. */
  --glass-thick-dim: rgba(246, 240, 218, 0.97);
  /* A window's glass, and omorfos's own windows' ground (ADR 138): End
   * task's red is read on the dimmer cream over black only at this much
   * of it. */
  --glass-window: rgba(255, 253, 244, 0.92);
  --glass-window-dim: rgba(246, 240, 218, 0.98);
  --shade: rgba(12, 18, 38, 0.08);
  /* A box set into a card is lighter than its cream: dim words are read on
   * the cream at no darker a ground. */
  --sunken: rgba(255, 255, 255, 0.5);
  --scrollbar: rgba(12, 18, 38, 0.5);
  --scrollbar-hover: rgba(12, 18, 38, 0.72);
  --button-rim: rgba(12, 18, 38, 0.14);
  --edge: 1px solid rgba(12, 18, 38, 0.1); /* navy, on cream */
}
```

`appearance.accent` gives `--accent`, `--on-accent`, what is written on
it, and `--accent-tint`, the accent faint enough to stand behind what is
in the accent, in either scheme; and `--accent-tint-solid` is that tint
laid on `--surface`, solid, for what is picked out on a window's glass, as
the row chosen in the task manager's table: worked out from the two as
they are in effect, so that a theme of yours that changes `--surface`, or
the tint, has it follow, unless the theme names it too. It is the tint's
colour laid over the surface's as far as the tint is opaque: a tint at
12% is 12% of the way from the surface to the accent. Either may be
anything `background` takes, and each is taken as the one colour it comes
to, as glass drawn solid is: a colour as it is, a gradient over no colour
as its colour halfway along, and a colour under a gradient as that colour.
Each of `cyan`, `blue`, `teal`, `purple`, `pink`
and `orange` has a colour for each scheme, deeper in the light one, as a
colour clear on navy is too pale on cream, and text on it that can be
read. A colour of your own, as `'#3584e4'`, is the same in both, and what
is written on it is whichever of the scheme's dark and light text stands
out from it more. Your own theme is laid over all of this, and has the
last word: a `--background` of yours is the background in either scheme.
A change of either is drawn as soon as `config.yaml` is saved, and
applications that follow the desktop are told it. A window of omorfos's
own, as the task manager's, follows it while it is open, as it follows a
change to this file, the scheme turning by the sun among them, so that it
stays one sheet with the titlebar over it.

With `appearance.scheme: auto` the desktop is light by day and dark by
night: from sunrise to sunset, worked out to within a minute or two,
where `appearance.location` says. That is the time zone the system is set
to, `system`, unless you say otherwise: a time zone by its name, as
`Europe/London`, or your latitude and longitude in degrees, north and east
above 0. A time zone is taken to be where the time zone database puts its
principal city, which for most of a zone is within some minutes of the
sun there. Where the sun does not set or does not rise that day, it is
light or dark all day. Given `appearance.day` and no location, day is
those hours instead, as `{ from: '07:00', to: '19:00' }`, in the time zone
of the system; a day that ends earlier than it begins runs through
midnight. A system whose time zone has no city, as `UTC`, goes by the
hours, `07:00` to `19:00` unless you say otherwise. As day turns into
night, or night into day, the colours of what omorfos draws, its panel
and its notifications change over a minute, and applications that follow
the desktop are told as it begins. Each part asks again by every midnight,
and when the clock is set, as after a suspend. A scheme set by hand, as
`scheme: dark`, changes at once. The location is only read here, never told to any program. A
change of time zone is seen at the next of these, not at once; and the
lock screen and the box that asks for a password stay in the scheme they
were opened in.

The quickest change is to give the built-in theme's variables other
values:

```css
:root {
  --accent: #e0af68;
  --background: #101014;
}
```

Two of them are what every surface shares: `--edge`, the hairline round
a window and round everything that floats (menus, tooltips, the panel's
popovers, the launcher, notifications, the switcher and "About"), which
is seen through, so that it takes its colour from what is under it, and
`--blur`, how far what is behind glass is blurred wherever there is
glass. Change either once and it is changed everywhere; a rule for one
part changes that part alone:

```css
:root {
  --edge: none;   /* no hairline round anything */
  --blur: 24px;
}
menu { border: 1px solid var(--border); } /* but round menus, a stronger one */
```

A panel that floats clear of the screen's edges, see-through, with rounded
buttons, is a few rules more:

```css
panel {
  margin: 6px 8px;
  border-radius: 10px;
  background: rgba(27, 29, 35, 0.8);
}
panel workspace, panel task {
  margin: 3px 2px;
  border-radius: 6px;
}
panel > workspace:checked, panel > task:checked { border-bottom: none; }
```

**Elements** are these, each at its place in the tree, with the states
it can be in and the element each is written on. Nothing else is drawn;
`list`, `grid`, `calendar`, `modes` and the like are there to be named
before what is in them.

| Element | States |
|---|---|
| `desktop` | — |
| `window` | `:focus-within`, `:state(closing)`, `:fullscreen` |
| `desktop > separator` | — |
| `desktop > button.offer` | `:hover` |
| `window > titlebar` | `window:focus-within`, `window:fullscreen` |
| `window > titlebar > tab` | `:checked`, `window:focus-within`, `window:fullscreen` |
| `window > titlebar > controls` | `window:focus-within`, `:hover`, `window:fullscreen` |
| `window > titlebar > controls > button.close` | `window:focus-within`, `window:fullscreen`, `:hover`, `controls:hover` |
| `window > titlebar > controls > button.maximize` | `window:focus-within`, `window:fullscreen`, `:hover`, `controls:hover` |
| `window > titlebar > controls > button.minimize` | `window:focus-within`, `window:fullscreen`, `:hover`, `controls:hover` |
| `menu` | `:state(closing)` |
| `menu > item` | `:hover`, `:focus`, `:active`, `:disabled` |
| `menu > separator` | — |
| `menu > shade` | — |
| `menu > scrollbar` | — |
| `menu > item > icon` | `item:hover`, `item:focus`, `item:checked`, `item:active`, `item:disabled` |
| `menu > item > kbd` | `item:hover`, `item:focus`, `item:checked`, `item:active`, `item:disabled` |
| `notice` | `:state(closing)` |
| `notice > heading` | — |
| `capture` | — |
| `frame.capture` | — |
| `tooltip` | `:state(closing)` |
| `panel` | `:state(closing)` |
| `panel > workspace` | `:checked`, `:focus` |
| `panel > task` | `:checked`, `:focus`, `:state(closing)` |
| `panel > clock` | `:focus`, `:state(closing)` |
| `popover` | `:state(closing)` |
| `popover > item` | `:hover` |
| `popover > calendar > day` | `:hover`, `:state(today)`, `:state(in-line)` |
| `popover > calendar > day.outside` | `:hover`, `:state(today)`, `:state(in-line)` |
| `launcher` | `:state(closing)` |
| `launcher > input` | — |
| `launcher > input::selection` | — |
| `launcher > input > kbd` | — |
| `launcher > list > item` | `:checked` |
| `launcher > list > item > description` | `item:checked` |
| `launcher > list > item > kbd` | `item:checked` |
| `launcher > grid > item` | `:checked` |
| `launcher > list > item.top` | `:checked` |
| `launcher > list > heading` | — |
| `launcher > modes` | `:state(closing)` |
| `launcher > modes > button` | `:checked`, `:hover`, `:focus` |
| `launcher > modes > button > kbd` | `button:checked`, `button:hover`, `button:focus` |
| `launcher > legend` | — |
| `launcher > legend > kbd` | — |
| `launcher > legend > separator` | — |
| `launcher > legend > status` | — |
| `launcher::backdrop` | `launcher:state(closing)` |
| `notification` | `:state(urgent)`, `:hover`, `:focus`, `:state(closing)` |
| `notification > title` | `notification:state(urgent)`, `notification:hover`, `notification:focus` |
| `notification > body` | `notification:state(urgent)`, `notification:hover`, `notification:focus` |
| `notification > meter` | `notification:state(urgent)`, `notification:hover`, `notification:focus` |
| `notification > button` | `notification:state(urgent)`, `notification:hover`, `notification:focus`, `:hover`, `:focus`, `:active` |
| `dialog.question` | `:state(closing)` |
| `dialog.question > detail` | — |
| `dialog.question > button` | `:default`, `:hover`, `:focus`, `:active`, `:disabled` |
| `dialog.password` | `:state(closing)` |
| `dialog.password > detail` | — |
| `dialog.password > button` | `:default`, `:hover`, `:focus`, `:active`, `:disabled` |
| `dialog.password > input` | `:focus`, `:disabled` |
| `dialog.password > input::selection` | `input:focus`, `input:disabled` |
| `lock` | — |
| `lock > dialog` | `:state(closing)` |
| `lock > dialog > button` | `:default`, `:hover`, `:focus`, `:active`, `:disabled` |
| `lock > dialog > input` | `:focus`, `:disabled` |
| `lock > dialog > input::selection` | `input:focus`, `input:disabled` |
| `lock > clock` | — |
| `switcher` | `:state(closing)` |
| `switcher > item` | `:checked` |
| `switcher > item > title` | `item:checked` |
| `switcher > thumbnail` | `:checked` |
| `switcher::backdrop` | — |
| `overview > thumbnail` | `:checked` |
| `overview > title` | — |
| `overview > workspace` | `:checked`, `:hover` |
| `overview > button.add` | `:hover` |
| `overview > thumbnail > button.close` | `thumbnail:checked` |
| `overview::backdrop` | — |
| `picker` | — |
| `sealed` | — |
| `dialog.about` | `:state(closing)` |
| `dialog.about > heading` | — |
| `dialog.about > heading.section` | — |
| `dialog.about > detail` | — |
| `dialog.about > button` | `:hover`, `:state(copied)`, `:focus`, `:active` |
| `dialog.about > button.close` | `:hover`, `:focus`, `:active` |
| `dialog.about > legend` | — |
| `dialog.about > legend > kbd` | — |
| `dialog.about > list` | `:focus` |
| `dialog.about > list > shade` | `list:focus` |
| `dialog.about > list > scrollbar` | `:hover`, `:active`, `list:focus` |
| `dialog.about > item` | `:focus` |
| `dialog.about > value` | — |
| `dialog.about > version` | — |
| `dialog.about > box` | — |
| `dialog.about > kbd` | — |
| `dialog.move` | `:state(closing)` |
| `dialog.move > detail` | — |
| `dialog.move > kbd` | — |
| `dialog.welcome > heading` | — |
| `dialog.welcome > thumbnail` | `:hover`, `:focus`, `:checked`, `:active` |
| `dialog.welcome > button` | `:default`, `:hover`, `:focus`, `:active`, `:disabled` |
| `table` | — |
| `table > heading` | `:state(sorted)`, `:hover`, `:focus` |
| `table > row` | `:hover`, `:checked`, `:focus`, `:disabled` |
| `table > scrollbar` | — |
| `table > shade` | — |
| `chart` | `:focus` |
| `chart > axis` | `chart:focus` |
| `chart > line` | `chart:focus` |
| `chart > crosshair` | `chart:focus` |
| `chart > readout` | `chart:focus` |
| `chips > chip` | `:checked`, `:hover`, `:focus` |
| `tasks` | — |
| `tasks > input` | `:hover`, `:focus` |
| `tasks > input::placeholder` | — |
| `tasks > input::selection` | — |
| `tasks > button` | `:checked`, `:hover`, `:focus`, `:active`, `:disabled` |
| `tasks > tile` | — |
| `tasks > tile > figure` | — |
| `tasks > tile > heading` | — |
| `tasks > footer` | — |
| `menu > heading` | — |
| `sidebar` | `:state(closing)` |
| `sidebar > item` | `:checked`, `:hover`, `:focus` |

**Naming them** is as in CSS:

- `button` is every button, wherever it is; `*` every element but what
  is behind something over the whole screen, which `*::backdrop` is,
  what is chosen of what is typed, which `*::selection` is, and what a
  field says while nothing is typed in it, which `*::placeholder` is.
- `button.close` is a button of the class `close`: the classes are in
  the table, and a theme adds none.
- `window button` is a button anywhere in a window, and `window >
  titlebar` a titlebar directly in one.
- `launcher::backdrop` is what is behind the launcher over the screen,
  `launcher > input::selection` what is chosen of what is typed in
  its field, and `tasks > input::placeholder` what the task manager's
  search says while it is empty. Each is in the states of its element,
  written before it, as `dialog.password > input:focus::selection`;
  nothing comes after it, and nothing is in it.
- A state follows the element it is of, which may be any further out:
  `window:focus-within > titlebar` is a titlebar whose window has the
  keyboard, `controls:hover button.close` the close button while the
  pointer is on any of the three, `button.close:hover` while it is on
  that one, and `window:fullscreen:focus-within titlebar controls
  button:hover` names states of three. What is in an element is drawn in
  each state the element can be in but one: `:state(closing)`, as what
  is in something going from the screen is faded with it rather than
  drawn again, so `menu:state(closing) item` is an error and
  `menu:state(closing)` is what to write.
- Rules may be nested, as CSS Nesting has them, eight deep:
  `launcher { modes { button { … } } }` is `launcher modes button`, and
  `button { &.close { … } &:hover { … } > kbd { … } }` is `button.close`,
  `button:hover` and `button > kbd`.
- Several can share a rule: `panel workspace, panel task { ... }`.

Of two rules for one element, the one naming more classes and states
wins, then the one naming more types, then the later, as CSS counts them.

**What an element is written in is inherited**, as in CSS: `color`,
`font-family`, `font-size`, `font-weight` and `font-style`. An element no
rule gives one of them has it from the element it is in, in the states
that element is in, so `window:focus-within > titlebar { color: … }`
reaches the titlebar's controls too; what is behind an element,
`::backdrop`, has them from the element. Above every element is
`:root`, as a page's root is in CSS, which is given only these, and
declares the variables: `:root { color: #e0e0e0; font-family: Inter; }`
reaches whatever has no colour or font of its own. It is named alone,
in no state and with nothing nested in it. A value given to an element,
by the built-in theme or by yours, wins over one it would inherit: the
built-in theme dims what a program in the launcher says of itself, so
`launcher { color: red; }` leaves it dim, and `launcher > list > item >
description { color: red; }` makes it red. Nothing else is inherited,
`opacity` among it: what is in a faint element is as faint as it says
itself. Where an element is in one that is only there to be named, as an
`item` in the launcher's `list`, it inherits from the one that holds that.
A selector that reaches no element is an error, which says why and names
the nearest there are; one that reaches some elements and not others is
not: `button:checked` is the launcher's mode shown, and no other button.

**States** are the web's, meaning what they mean there: `:hover` (the
pointer is on it), `:focus` (the keyboard is on it), `:focus-within` (a
window whose content has the keyboard), `:checked` (the one picked or
shown, as a radio button is, or what is turned on, as a box ticked),
`:default` (a question's button that gives, the one Enter takes) and
`:fullscreen` (a window that fills the screen, or a part of it beside
others on a workspace they share). Those the web has no word
for are written as CSS writes a state of one's own, `:state(name)`:
`:state(urgent)` (a notification its sender marked critical),
`:state(closing)` (it is going from the screen), `:state(today)`,
`:state(in-line)` (a day in the week or on the weekday of today) and
`:state(copied)`. `:checked` is, as in CSS, pressed, which nothing is
drawn as yet.

**Coming and going.** A part that comes and goes, as a window, the menu,
the notice or a component's panel, notification or launcher does, comes
over its own `transition`, from how it is in `@starting-style`, and leaves
over the one it has `:state(closing)`, for how it is then; so that it can leave
quicker than it came:

```css
menu { transition: 180ms ease-out; }
menu:state(closing) { transition: 120ms ease-in; scale: 98%; opacity: 0; }
@starting-style {
  menu { scale: 96%; opacity: 0; }
}
```

Of each, only how see-through the part is (`opacity`) and how large it is
drawn (`scale`) are taken so far: its colours stay as they are while it
comes and goes. What it draws is made larger or smaller about its middle,
its shadow and its glass with it. A part with no `@starting-style` is there
at once, as in CSS, and one whose `:state(closing)` look can be seen stays as it
is until its time to leave is up. The built-in theme gives both to the
parts that come and go, as above, and has `launcher::backdrop` fade in and
out without changing size, so yours keeps them unless it says otherwise.
`@starting-style` holds rules for elements in no state, and nothing else;
rules may be nested within it.

**Nothing moving.** With `appearance.reduce_motion: true` in `config.yaml`,
whatever the theme says, a part that comes and goes keeps its size and
only fades, and no change, of a colour or of a part coming and going,
takes longer than 120 ms. Workspaces change without sliding, whether by
a key or by three fingers or four, which change it as they lift if they went far
enough or fast enough; the box that asks for a password, and the lock
screen's field, do not shake at a wrong one, and the cursor in a field
does not blink; nor does it where the theme has the box it is in move
nothing, `launcher`, `dialog.password` or `lock > dialog`. Programs are
told, to move
nothing either: through the settings portal's `reduced-motion` and GNOME's
`enable-animations`, which GTK and libadwaita read, in a sandbox too, and
as `Gtk/EnableAnimations` to programs written for X11. Day turning into
night under `scheme: auto` still takes its minute, being a change of
colour and not a movement.

**Every part is a box.** From the outside in it has a margin, which is room
kept clear around it; a border; padding, which is room between the border
and what the part holds; and its content. Its height, where it has one,
is measured to the outside of its border.

| Property | Value | Notes |
|---|---|---|
| `background` | a colour, a gradient, or a colour and a gradient over it | what the part is filled with; what it leaves out is none, as in CSS, so a gradient alone has no colour under it. `background-color` gives the colour alone and `background-image` the gradient alone, or `none`. On `window`, its colour alone fills the frame where its program has not drawn yet, while the frame is dragged larger by its edge; with none, what is behind shows there |
| `color` | a color | text; for `menu > separator` and `desktop > separator`, the line |
| `opacity` | `0` to `1`, or a percentage | of everything the part draws |
| `display` | `none`, `block` or `inline` | `none` leaves the part out, and the room it took; `block` and `inline` put it back. Read by `launcher > modes > button > kbd` only |
| `scale` | `0` to `2`, or `0%` to `200%` | how large the part is drawn as it comes and goes, as a share of its size: in `@starting-style`, and while it is `:state(closing)`, and nowhere else |
| `border` | a width, `solid` or `none`, a color | any of them, in any order |
| `border-color`, `border-width` | a color; `0` to `16px` | |
| `outline` | a width, `solid` or `none`, a color | a line round the outside of the box, any of them in any order; its corners are rounded by as much more than the box's as it is out, unless the box's are square. A ring round what the keyboard is on, as `dialog.question > button:focus` has it; the eye in the password field has its ring close round it, there being no room to stand off |
| `outline-color`, `outline-width`, `outline-offset` | a color; `0` to `16px`; `0` to `16px` | how far out the outline is, with nothing drawn between |
| `border-radius` | `0` to `64px` | rounds the corners of the box, no more than half as round as the box is wide or tall, so that one as round as it is tall is rounded whole; a `menu`'s rows are kept to its corners, so the first and last, highlighted, follow the curve, as `overflow: hidden` would have it |
| `padding`, `margin` | one to four sizes, `0` to `64px` | all; top and bottom, then sides; top, sides, bottom; or top, right, bottom, left. A `menu`'s rows begin inside its border and padding: with none, as in the built-in theme, the first and last reach its border; `menu { padding: 4px 0; }` leaves room above and below them |
| `height` | `16px` to `64px` | of `launcher > input` and `launcher > list > item`; of the launcher's parts, of a button on the welcome card, of `window > titlebar`, which holds a line of a title, `window > titlebar > tab`, with its padding and border and the window's border above it, of `menu > item`, whose label and keys it holds, of `panel`, which holds what stands on it with their padding, border and margin, and keeps as much of the screen from windows, of `popover > calendar > day`, and of `dialog.question > button`, `lock > dialog > button`, `notification > button`, `table > heading` and `table > row`, the least: text too large for it, in any of the part's states, or a notification's for its buttons, makes it taller rather than being cut |
| `min-width`, `max-width` | `0` to `4096px` | of `workspace`, `task` and `clock`, and of `popover > calendar > day`, whose height or `min-width`, or how tall a line of the words written in a day, an arrow, the month or a day of the week is, with their padding and border, whichever is most, is how large each day of a month is, and each day of the months beside it, each arrow and each day of the week; `max-width: 0` is no limit. The launcher is as wide as its `min-width`, and so is each program in its grid, `launcher > grid > item`, and so is each button of a titlebar, which is not there at all if that is `0` |
| `font-family`, `font-size` | a name, or names apart by commas; `6pt` to `72pt` | the first of the names that is installed, or a generic one such as `sans-serif`, is used, and `sans-serif` if none is: the built-in theme's `Inter, sans-serif` is Inter where it is installed. Programs are told the font of `menu > item`, which is as most text is, as GTK writes one, `Inter, sans-serif 11`: in the settings toolkits follow under X11 and through the settings portal's `font-name`. The variable `--font-monospace`, names as `font-family` takes them, is the monospaced font programs are told for code and terminals, at the same size, `JetBrains Mono, monospace 11`, through the settings portal's `monospace-font-name`; X11 has no setting for it |
| `font-weight`, `font-style` | `normal`, `bold`, `100` to `900`; `normal`, `italic` | |
| `transition` | a time up to `10s`, perhaps a second up to `10s`, and perhaps `linear`, `ease`, `ease-in`, `ease-out`, `ease-in-out` or `cubic-bezier(x1, y1, x2, y2)`; or `none` | how long the part's colours take to change when its state does, how long they wait first, and how; also `transition-duration`, `transition-delay` and `transition-timing-function`. In `cubic-bezier()` each x is from 0 to 1 and each y from -10 to 10, as in CSS; a curve that goes before its start or past its end goes no further than either |
| `box-shadow` | `none`, or across and down, perhaps how soft and how far it spreads, in px, then a color | the shadow the part casts, as `0 8px 24px rgba(0, 0, 0, 0.28)`: across and down from `-64px` to `64px`, soft from `0` to `64px`, spread from `-32px` to `32px`. After a comma, or alone, one `inset`: a sharp line inside the border along the side it falls from, as wide as it falls, following the corners, as `inset 0 1px rgba(255, 255, 255, 0.06)` is light along the top, with neither a soft edge nor a spread; drawn wherever the part is drawn as a box, its titlebar among them. Cast by `window`, but not while it is maximized or fullscreen, nor by a program that draws its own frame; by `menu`, and by the pictures of arrangements, which are drawn as a menu; by `dialog.move`, under what says a window is moved or resized by the keyboard; by `notice`, and by `tooltip` over the mark that says the screen is captured, though not by a component's tooltip, such as the panel's; by `switcher`, under the switcher on Alt+Tab and the windows shown in it; by the parts the components show, such as `launcher`; by `dialog.password` under the box that asks for a password, which it follows as the box shakes; and by `dialog.question` under what an application asks through the portals, and the question before the session ends. Each notification casts its own; the shadow of one panel or notification does not fall on another beside it. It changes with the part's state, as its colours do |
| `backdrop-filter` | `none`, or `blur()` of `0px` to `64px` | makes the part glass: what is behind it, blurred by as much as a Gaussian's deviation, as CSS has it, but never less than `16px`, below which what is behind could still be read, is drawn under the part where its `background` lets it be seen. A part whose background cannot be seen through has none. Under `menu`, and the pictures of arrangements, which are drawn as a menu; `notice`; `tooltip`, under what the mark says; `switcher`; `dialog.password`, under the box that asks for a password; `dialog.question`, under what an application asks through the portals, and the question before the session ends; `dialog.move`, under what says a window is moved or resized by the keyboard; `sealed`, under the dim of every screen while a password is asked for, which is blurred and is the dim alone where blur cannot be drawn; `switcher::backdrop`, likewise under the dim of the screen the switcher is on; `overview::backdrop`, under the dim of the screen the overview is on; and the parts the components show, such as `panel` and `notification`, under each surface. Under `titlebar`, with its top corners rounded as the window's are; a `tab` in a frame of several is drawn over it, and covers it unless its own `background` can be seen through too. A window of omorfos's own, as the task manager's, stands on its `titlebar`'s `background`, one sheet with it, with focus and without, and asks for what is behind it blurred as programs do, below; solid where programs may have no blur. With `appearance.reduce_transparency` its titlebar is solid too, and the two one sheet still; with `backdrop-filter: none` on `window` alone, its titlebar keeps its own blur over the solid window. On `window`, how far what is behind a program is blurred where it asks to be see-through (`ext-background-effect-v1`, or KDE's `org_kde_kwin_blur`, which Ghostty's `background-blur` asks through); `none` gives programs no blur, and those that ask through the first are told so. Such glass has no tint, the program drawing its own, and is nothing at all where blur cannot be drawn. A part keeps its glass as it fades out. Glass is drawn solid in the part's `background`, or halfway along its gradient where it has no colour, made opaque, where blur cannot be drawn: on a graphics card whose blur, tried as omorfos starts, is not as it should be, which you are told once; and with `appearance.reduce_transparency` |

`border`, `padding` and `margin` can name one side: `border-bottom`,
`border-left-color`, `padding-top`, `margin-right`.

Colors are written as CSS writes them: `#rgb` or `#rrggbb`, with opacity
as a fourth digit or pair; `rgb(91, 156, 245)` and `rgba(91, 156, 245,
0.5)`; `hsl(215, 89%, 66%)`; a name such as `steelblue`; or `transparent`.
Sizes are whole numbers of `px`, and of `pt` for a font. A variable is
declared in `:root` with a name beginning `--` and used as `var(--name)`,
alone or as part of a value: `border: 1px solid var(--accent)`.

**A part may be filled with a gradient**, `linear-gradient()`, as in
CSS: perhaps which way it runs, as an angle (`90deg`, `0.25turn`) or a
side or corner (`to right`, `to top left`), down if it does not say; then
two to eight colours, each perhaps with how far along it is (`40%`). A
colour placed nowhere is halfway between those either side. It runs across
what is inside the border, from one side to the other whatever the part's
shape, and is drawn over the part's colour, so `background: #222
linear-gradient(to right, transparent, #fff3)` brightens a dark part
towards its right. A gradient is drawn wherever a part is a box, its
titlebar among them; where a part is one colour across the screen, the
desktop and the dims behind the launcher, the prompt and a picture being
taken, or the colour of chosen text, it is the gradient's colour halfway
along. A gradient changes at once when the part's state does, its colour
under it as `transition` says.

**Colours change over time.** When a part changes state, as a window does
on gaining focus or a menu row when the pointer comes onto it, its
background, text and border colours go from the old to the new over the
time its `transition` gives, written as `150ms` or `0.2s`. It is the
`transition` of the state being entered that counts, so
`menu > item:hover { transition: none; }` lights a row at once and lets it
fade when the pointer leaves. Everything takes 120ms unless you say
otherwise; `*, *::backdrop { transition: none; }` turns it all off. A
second time is how long the colours wait before they change, as in CSS:
`menu > item:hover { transition: 80ms ease-out 300ms; }` lights a row only
once the pointer
has rested on it. Only colours
change this way. Sizes change at once, so that nothing moves under the
pointer, and a `transition` names no property: all the colours of a part
go together. Something drawn for the first time has its colours from the
start.

**What comes onto the screen fades in, and what goes fades out**, over
the same time: a window with its frame over `window`'s `transition`, the
menu over `menu`'s, the notice over `notice`'s, and the panel, the launcher
with what is behind it, and the notifications over `panel`'s, `launcher`'s,
`launcher::backdrop`'s and `notification`'s. A window goes and comes each
time it is hidden and shown: when its workspace is left and returned to, or
when it is minimized and brought back, so that one workspace fades into
the next. Showing another tab of a frame is neither. `window { transition:
none; }` has windows there and gone at once and leaves everything else as
it was. A panel of a program that is not part of omorfos comes and goes at
once, and so does one notification among others that stay, and the
question an application has asked, whatever `dialog.question`'s `transition`, so
that it is not in the picture of the screen it leads to.

**A window that changes size fills its frame at once.** Until its
program has drawn it at the size it has been given, by being maximized,
tiled or moved by the line beside it, its last picture is stretched to
fill the frame; once the program has drawn, that picture fades into the
new one over `window`'s `transition`, unless you were dragging the line,
when the new one is shown at once. A window you drag larger or smaller
by its edge is not stretched: its last picture stays as it was, kept to
the corner opposite the edge you hold, cut where the window is smaller
and with `window`'s `background` round it where it is larger, until the
program draws the new size, which is shown at once; but one whose program draws its own shadow is
stretched, shadow and all. A program that has
drawn and chosen another size, as a terminal may to fit its lines, keeps
the corner opposite the edge you dragged. While it catches up, you can
click where the picture is. `window { transition: none; }` leaves the picture as
it is, short of the frame or past it, until the program draws.

**A window sent somewhere eases there.** Maximized or restored, tiled,
arranged, changed over with another or given the room of one that
closed or left, a window's frame goes there over 240 ms, easing in and
out, its picture stretched to fill it on the way; the program is told
at once how large it is to be, and nothing in between. What you drag,
a window or the line between two, follows the pointer at once. A theme
whose `window` changes at once, or `appearance.reduce_motion`, has the
frame there at once.

Not every part uses every property yet:

- `margin` is honoured by `panel` (it moves the bar in from the edges of
  the screen), by `workspace`, `task` and `clock` (room around each on
  the bar), and by the buttons of a titlebar (room around each in the
  titlebar, which is how one is made smaller than the titlebar is tall).
- The buttons of a titlebar are drawn from `background`, `border`,
  `border-radius` and `color`, which is the colour of the sign on each: a
  cross, a bar and a plus. They stand at the left, the cross outermost,
  and programs that draw their own titlebars are told the same. Each is
  `:hover` while the pointer is on it, and `window > titlebar > controls`, which holds
  them, while it is on any of them.
- `padding` is honoured by `tab`, `menu > item`, `menu > item > icon`, `notice`,
  `panel`, `workspace`, `task`, `clock`, `dialog.question` and `dialog.password`
  (the room round what a box that asks holds) and their buttons (the room either
  side of its words, which with them makes it as wide as it is).
- `border-radius` is honoured by `window`, `tab`, `menu`, `menu > item`,
  `menu > item > icon`, `notice`, `capture`, `panel`, `workspace`, `task` and
  `clock`.
- A window's border is the same on every side: its `border-top` stands for
  all four. The sizes of a window's frame and titlebar are taken from the
  rules without a state, since a window does not change size when it gains
  focus.
- Layout (`position`, `flex`, and `display` but for `none`),
  `radial-gradient()`, more than
  one background, more than one shadow cast or inside, and a shadow
  inside with a soft edge or a spread are not there, and nor are
  `steps()` or `@keyframes`.

Nothing is passed over in silence: a part, state, property or value that
is not understood is a mistake, reported with its line and column, and the
previous theme stays in use, in the scheme and with the accent it was in:
an `appearance.scheme` or `appearance.accent` changed meanwhile waits until
the theme is put right. Where there was no theme of yours to keep, as when
the session starts with one that is wrong, it is the built-in theme in the
scheme and with the accent `config.yaml` gives. A `theme.yaml` from an
earlier version is no longer read, and omorfos says so while it is there.
