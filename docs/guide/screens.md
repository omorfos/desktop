# Screens

With more than one screen, they are placed side by side from left to
right in the order they were plugged in, a laptop's own first. To say
otherwise, list them under `outputs`:

```yaml
outputs:
  - { name: HDMI-A-1, scale: 1.25, mode: 2560x1440@144 }
  - { name: eDP-1, place: below, offset: -30% }
```

The screens listed stand in that order, each to the right of the one
listed before it unless its `place` says `left`, `above` or `below`: side
by side their tops are in line, and one above or below another is in the
middle of it. `align` says otherwise: `start` lines up the tops, or the
left sides, `middle` the middles and `end` the bottoms, or the right
sides. `offset` then moves it along the edge the two share, in units of
layout, such as `-300`, or as a share of its own length along that edge,
such as `-30%`: less than nothing to the left, or up. The first listed
has none before it, and you are told if it is given a `place`, an
`align` or an `offset`.

To have the screens stand one way at a desk and another away from it,
list each way under `arrangements`, as `outputs` is listed: the first
that names just the screens plugged in, in whatever order, is used in
place of `outputs`, and is followed again as soon as a screen is plugged
in or taken out.

```yaml
arrangements:
  - [{ name: eDP-1, scale: 2 }]
  - [{ name: HDMI-A-1, primary: true }, { name: eDP-1, place: below }]
```

A screen named by its socket is whatever screen is plugged in there,
and another plugged in there takes its settings. To know a screen by
what it says it is, wherever it is plugged in, give it a name of your
own under `screens`, with any of what `omorfosctl screens` shows it
says, and use that name in `outputs`, `arrangements` and `mirror` in
place of the socket's:

```yaml
screens:
  laptop: { maker: BOE, product: 0x07c8 }
  office: { maker: DEL, name: DELL U2720Q, serial: 7X3KD13 }
outputs:
  - { name: office, scale: 1.5 }
  - { name: laptop, place: below }
```

A screen is taken for the first name used that it says all of, and that
no screen before it has been taken for; a screen listed by its socket is
that socket's, whatever it says. So two monitors alike that say no
serial are told apart by two names that say the same of them: the first
plugged in is taken for the first used. A laptop's own panel often says
no name or serial, and is known by its maker and product. A name of
your own may not end in a dash and a number, as sockets' do.
`omorfosctl screens` shows what each screen says, as `screens` takes it,
and the name it goes by in brackets. `wallpaper.screens` in `config.yaml`
still names screens by their sockets.

One listed screen may be `primary: true`: the notice of what is wrong is
shown on it, and the windows of a screen that is unplugged go to it.
Without one, the first screen plugged in is.

A screen may instead show what another shows, as a projector does a
laptop's, with `mirror` and the other's name:

```yaml
arrangements:
  - [{ name: eDP-1 }, { name: HDMI-A-1, mirror: eDP-1 }]
```

It shows the other's picture as large as fits on it, in the middle, with
black either side where the two are not of a shape. It stands nowhere of
its own: the pointer and windows do not go onto it, and programs are not
told of it, so it has no panel or wallpaper of its own; what was on it
goes to the other. It may have a `mode` and a `rotate`, but not a
`place`, `align`, `offset`, `scale` or `primary`, and a screen it mirrors
cannot mirror another. While the one it mirrors is not plugged in, it
stands as any screen does. `omorfosctl screens` lists it after those that
stand, where the one it mirrors stands.

A screen is turned off with `enabled: false`, as a laptop's own is under
its lid at a desk:

```yaml
arrangements:
  - [{ name: eDP-1, enabled: false }, { name: HDMI-A-1 }]
```

It shows nothing and stands nowhere, and programs are not told of it, as
one unplugged; what was on it goes to the others. It takes no `place`,
`align`, `offset`, `scale`, `primary` or `mirror`, and no screen may
mirror it. If every screen plugged in would be off, the first is left on
and you are told, so that a mistake never leaves you with no screen at
all. `omorfosctl screens` lists it last, as off.

The display key (`XF86Display`, the `next_screens` action) has the
screens stand another way for now, without changing this file: first as
the configuration says, then all showing what the one that comes first
shows, then that one alone, then each of the others alone, and round
again. Each screen keeps its `mode` and `rotate`. In the middle of each
screen that is on, a box says which way they are in, such as "Mirrored:
every screen shows what eDP-1 shows", and asks whether to keep them so,
with two buttons, **Put back** and **Keep**. **Escape puts them back as
they were at once**, whenever it is pressed, and so does **Put back**,
where the keyboard starts, so that Enter does too; Tab, or Right, to
**Keep** and Enter a moment after, or a click on it, keeps them (ADR
111). Space is left to programs meanwhile, as it goes on with a slide
on a screen just mirrored to a projector; it, and any other key but
Shift, Control, Alt and Super, takes the keyboard back to **Put back**. Shift+Tab goes back to it as well. The click or key that wakes the screens, if they went off meanwhile, answers nothing. Left alone 15 seconds they go back by themselves, since it is the
key you press when a screen has gone dark; any key, a click or the
pointer moving starts the 15 seconds again, but they go back two minutes
after the box came up at the latest, however much you do meanwhile (ADR
112). Pressing the key again goes on to the next way. What is kept is for
the screens plugged in when it was; plugging one in or taking one out
has them stand as this file says again, and plugging those back in has
them stand as they were kept, at the next login too: each in the `mode`
this file gives it, or else in what the screen says suits it best.
Keeping the way this file says forgets any other.

A screen turned on its stand is said with `rotate`, as `xrandr --rotate`
says it: `left`, with the top of the picture on the left as the screen
was made, `right`, or `inverted`; `normal` is as it was made. It then
stands as tall as it was wide, and what it shows, and pictures of it,
are the right way up. Inside another desktop, in a window, `rotate` is
not used. Those that are connected but not listed stand to the right of
all the rest, and each listed may have a `scale` of its own in
place of `output.scale`, and a `mode`: the size it is driven at in
pixels, and how many times a second it is drawn if that matters. Without
a rate, the fastest the screen offers at that size; without a mode, what
the screen says suits it best. A mode the screen does not offer is not
used, and what it is driven at instead is said among the problems, as a
mistake in this file is, until the mode is put right. A change of mode
takes effect as soon as the file is saved. `omorfosctl screens` lists
the modes each screen offers, written as `mode` takes them. A screen's name is the `output` shown by
`omorfosctl state`. One that is listed but not plugged in is skipped.

`output.scale` is how large everything is drawn, on every screen that
`outputs` does not give a scale of its own. With `auto`, omorfos
chooses for each screen from how dense it is and how near it is read,
by the size the screen says it is (ADR 100). A screen under 20 inches
along the diagonal, as a laptop's own, is read from near, so things on
it are drawn a little smaller than on one as dense of 20 inches or more
on a desk. A television, over 56 cm on its shorter side, and a screen that
does not say its size, are drawn by their resolution alone: 2 at 3840
by 2160. The scale is a quarter up to 2 and a half beyond, and 1 or 2
where it is near them, those being the sharpest, and 2 a little further
above it than below, so that a 14-inch laptop of 3840 by 2160 is drawn
at 2 and not 2.5. The guess is made once for each screen, at each
size it is driven at, and kept from then on, in `~/.local/state/omorfos/screens.yaml`
with the way the display key last kept the screens in: a better guess
in a later version of omorfos does not change a screen already seen.
`omorfosctl action guess_scales` has every screen plugged in guessed for
anew and kept so, and `omorfosctl action guess_scale eDP-1` one screen;
deleting that file has every screen guessed for again at the next login. If the choice does not
suit you, give a number: `1` is one pixel to a pixel, `1.5` half as
large again, `2` twice the size.

`auto` once went by how dense a screen is alone, and by this rule most
laptops' own screens come out a step smaller than they did then: a
15.6-inch 3840 by 2160 at 2 where it was 2.25, and a 13.3-inch 1920 by
1080 at 1.25 where it was 1.5; dense monitors come out a step larger.
To have the old size back, give the number it was, as `output.scale`,
or for that screen in `outputs`. It was how many pixels the screen has
to the inch across, over 120, to the nearest quarter: 25.4 times its
pixels across, over its width in millimetres, over 120.
