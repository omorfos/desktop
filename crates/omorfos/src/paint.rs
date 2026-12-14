//! Drawing the compositor's own pixels: titlebars, menus, the notice, and
//! what the switcher and the overview show round their pictures. The cards
//! are drawn in [`crate::card`].
//!
//! Everything is drawn on the CPU into a [`Canvas`], which is then uploaded
//! as a texture. That keeps drawing independent of the renderer, so the same
//! code runs on a GPU and in tests, and it only happens when what is drawn
//! changes, not every frame.

use omorfos_config::{Color, Edges, Font, Line, Part, State, States, Style, Theme};
use omorfos_core::{Button, Decoration, Item, Keycap, Mark, Menu, Panel, Side, SwitcherLayout};
use omorfos_i18n::{Value, Words};
use omorfos_ui::{Area, Image, inset, scrolling};
pub(crate) use omorfos_ui::{Canvas, Motion, Text};

use crate::Scale;
use crate::bridge::button_part;
use crate::icons::{WindowIcons, icon_pixels};

/// The width set aside on a menu row for the arrow that marks a submenu.
const ARROW: u32 = 14;

/// How large a sign, or a picture, in a row is, as `docs/DESIGN.md` has
/// it.
pub(crate) const SIGN: u32 = 16;

/// `area` grown by `edges` on each side.
const fn outset((x, y, width, height): Area, edges: Edges<u32>) -> Area {
    (
        x.saturating_sub_unsigned(edges.left),
        y.saturating_sub_unsigned(edges.top),
        width.saturating_add(edges.left).saturating_add(edges.right),
        height
            .saturating_add(edges.top)
            .saturating_add(edges.bottom),
    )
}

/// Paints the border where it turns a bottom corner of a frame: a quarter
/// ring `radius` across and `border` thick, smooth at both edges. It is the
/// left-hand corner, or the right-hand one if `mirrored`.
pub(crate) fn corner(
    color: Color,
    radius: u32,
    border: u32,
    mirrored: bool,
    scale: Scale,
) -> Canvas {
    let mut canvas = Canvas::scaled(radius, radius, scale);
    canvas.quarter_ring(color, border, mirrored);
    canvas
}

/// How a frame's decoration looks at the moment, which while it is gaining
/// or losing focus is somewhere between how it looks with and without.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Looks {
    /// Whether the frame has keyboard focus.
    pub(crate) focused: bool,
    /// Whether it fills the screen, or a part of it.
    pub(crate) fullscreen: bool,
    /// Which tab is the one being shown.
    pub(crate) active: usize,
    /// The frame: its border and how far its corners are rounded.
    pub(crate) window: Style,
    pub(crate) titlebar: Style,
    /// Each tab, in order.
    pub(crate) tabs: Vec<Style>,
    /// Each button of the titlebar, from the left.
    pub(crate) buttons: [Style; 3],
}

impl Looks {
    /// The states of a frame's tab, its frame's among them.
    fn tab_states(framed: States, active: bool) -> States {
        framed.when(State::Active, active)
    }

    /// How the frame showing the window numbered `shown` looks, with a tab
    /// for each of the windows numbered `tabs`, of which `active` is the
    /// one being shown, and the pointer over the button `hovered`, if over
    /// any: that button is `:hover`, and so are the window controls all
    /// three are in, by which the built-in theme has each say what it does
    /// once the pointer is among them (ADR 97). Whatever has just
    /// changed state is as far on its way as
    /// `motion` has it. The frame, and all that is in its titlebar, are
    /// `:fullscreen` if it fills the screen or a part of it. The tabs'
    /// looks are worked out
    /// in the room `room` has, so that a frame with as many tabs as before
    /// costs nothing to look at again.
    pub(crate) fn of_in(
        mut room: Vec<Style>,
        theme: &Theme,
        motion: &mut Motion,
        shown: u64,
        tabs: impl Iterator<Item = u64>,
        (active, hovered): (usize, Option<Button>),
        (focused, fullscreen): (bool, bool),
    ) -> Self {
        let states = States::NONE.when(State::Focused, focused);
        let framed = states.when(State::Fullscreen, fullscreen);
        let controls = states.when(State::Hovered, hovered.is_some());
        let buttons = Button::ALL.map(|button| {
            let own = framed.when(State::Hovered, hovered == Some(button));
            motion.style_in(theme, button_part(button), shown, (own, controls))
        });
        let tabs = tabs.enumerate().map(|(index, window)| {
            let states = Self::tab_states(framed, index == active);
            motion.style(theme, Part::Tab, window, states)
        });
        room.clear();
        room.extend(tabs);
        Self {
            focused,
            fullscreen,
            active,
            tabs: room,
            buttons,
            window: motion.style(theme, Part::Window, shown, framed),
            titlebar: motion.style(theme, Part::Titlebar, shown, framed),
        }
    }
}

/// Paints a frame's titlebar: one tab per window with its title, and the
/// outline that continues the border around the top.
///
/// `titles` are the tabs' titles in order, `wanting` whether each wants
/// the user's attention, which a bell before its title says, and `looks`
/// is how the frame and each of them looks.
pub(crate) fn titlebar(
    (text, icons): (&mut Text, &mut WindowIcons),
    theme: &Theme,
    decoration: &Decoration,
    (titles, wanting): (&[&str], &[bool]),
    looks: &Looks,
    scale: Scale,
) -> Canvas {
    let bar = decoration.titlebar();
    let (width, height) = (bar.size.width, bar.size.height);
    // A frame's border is the same all round; the top stands for it.
    let outline = looks.window.border.top;
    let border = outline.width;
    let edge = border.cast_signed();
    let mut canvas = Canvas::scaled(width, height, scale);

    // The background within the outline alone, so that a background that
    // can be seen through shows what is behind the titlebar, its glass if
    // it has any. It and the outline are each the top of a box taller than
    // the titlebar by as much as its corners need, so that only its top
    // corners are rounded.
    let radius = looks.window.radius;
    let below = radius.saturating_mul(2);
    let inner_height = height.saturating_sub(border);
    let inner_width = width.saturating_sub(border * 2);
    let within = Style {
        background: looks.titlebar.background,
        gradient: looks.titlebar.gradient,
        inset: looks.titlebar.inset,
        ..Style::NONE
    };
    let inside = (edge, edge, inner_width, inner_height.saturating_add(below));
    canvas.draw_box_within(
        (edge, edge, inner_width, inner_height),
        &within,
        (inside, radius.saturating_sub(border)),
    );

    for (button, style) in Button::ALL.into_iter().zip(&looks.buttons) {
        let share = decoration.button(button);
        let left = share.origin.x - bar.origin.x;
        // A margin the theme gives a button towards the edge of the frame,
        // as close's, is towards it at either end.
        let mut margin = style.margin;
        if decoration.side() == Side::Right {
            (margin.left, margin.right) = (margin.right, margin.left);
        }
        // As tall as the theme's titlebar makes it, in the middle of one
        // a title makes taller (ADR 136), so that it keeps its shape.
        let theirs = theme.style(Part::Titlebar, States::NONE).height;
        let band = theirs.min(share.size.height);
        let top = (share.size.height - band) / 2;
        let area = inset((left, top.cast_signed(), share.size.width, band), margin);
        canvas.draw_box(area, style);
        sign(&mut canvas, button, area, style.color);
    }

    let tabbed = titles.len() > 1;
    for (index, (title, style)) in titles.iter().zip(&looks.tabs).enumerate() {
        let tab = decoration.tab(index);
        let left = tab.origin.x - bar.origin.x;
        let framed = States::NONE.when(State::Focused, looks.focused);
        let framed = framed.when(State::Fullscreen, looks.fullscreen);
        let tab_states = Looks::tab_states(framed, index == looks.active);
        let mut style = *style;
        // The line on a tab's left is the line between it and the tab
        // before, which the first has none of. A title alone in its
        // titlebar is not set apart as a tab at all.
        if index == 0 {
            style.border.left.width = 0;
        }
        if !tabbed {
            style.border = Edges::all(Line::NONE);
        }
        let area = (left, edge, tab.size.width, inner_height);
        let font = theme.font(Part::Tab, tab_states);
        let bell = wanting.get(index).is_some_and(|wants| *wants);
        let room = if tabbed {
            canvas.draw_box(area, &style);
            area
        } else {
            // A title alone stands in the middle of its titlebar: of what
            // the buttons leave of it, less as much again at the other end,
            // whichever end they stand at.
            let buttons = bar.size.width.saturating_sub(tab.size.width);
            let clear = tab.size.width.saturating_sub(buttons);
            (buttons.cast_signed(), edge, clear, inner_height)
        };
        let room = (inset(room, style.inset()), !tabbed);
        let tools = (&mut *text, &mut *icons);
        named(tools, &mut canvas, title, room, (&style, font, bell), scale);
    }

    // The outline along the top, down each side and round the corners
    // between, over what reaches into them.
    canvas.round_top_corners(radius);
    let rim = Style {
        border: Edges {
            bottom: Line::NONE,
            ..Edges::all(outline)
        },
        radius,
        ..Style::NONE
    };
    canvas.draw_box((0, 0, width, height.saturating_add(below)), &rim);
    canvas
}

/// Writes a tab's `title` in `room`, at its start or, `centred`, in its
/// middle, in the tab's `style` and `font`; with a bell before it, in its
/// colour, while its window wants the user's attention: a shape, as what
/// is urgent has (DESIGN.md), where there is room for one. Centred, the
/// two stand in the middle together.
fn named(
    (text, icons): (&mut Text, &mut WindowIcons),
    canvas: &mut Canvas,
    title: &str,
    (room, centred): (Area, bool),
    (style, font, bell): (&Style, &Font, bool),
    scale: Scale,
) {
    let (left, top, wide, tall) = room;
    // Only where there is room for it, so that it never reaches into the
    // next tab or onto the buttons.
    let bell = bell && wide >= SIGN + BELL_APART;
    if centred && !bell {
        text.draw_centered(canvas, title, room, style.color, font);
        return;
    }
    let rung = if bell { SIGN + BELL_APART } else { 0 };
    let words = wide.saturating_sub(rung);
    // Centred, as wide as the title is, and no wider than there is room.
    let (start, words) = if centred {
        let needed = text.measure(title, font).saturating_add(1).min(words);
        let start = left.saturating_add_unsigned(wide.saturating_sub(rung + needed) / 2);
        (start, needed)
    } else {
        (left, words)
    };
    let written = (start.saturating_add_unsigned(rung), top, words, tall);
    text.draw(canvas, title, written, style.color, font);
    let down = tall.saturating_sub(SIGN) / 2;
    let place = (start, top.saturating_add_unsigned(down), SIGN, SIGN);
    let pixels = icon_pixels(SIGN, scale);
    if bell && let Some(image) = icons.mark(&BELL, pixels, style.color) {
        canvas.draw_image(place, image);
    }
}

/// Draws on a titlebar button what it does, for those who cannot tell
/// the buttons apart by colour: a cross to close, a plus to make larger,
/// a bar to put away. Each is three eighths as large as the button, in
/// the middle of it, so that even the cross's ends keep clear of a round
/// button's edge, drawn as Lucide draws its `x`, `plus` and `minus`: lines
/// a twelfth as thick as the button is wide, with round ends, smooth at
/// any scale.
fn sign(canvas: &mut Canvas, button: Button, area: Area, ink: Color) {
    if button == Button::Close {
        omorfos_ui::closing::cross(canvas, area, ink);
        return;
    }
    let (left, top, width, height) = area;
    let whole = f64::from(width.min(height));
    let size = whole * 3.0 / 8.0;
    let x = f64::from(left) + (f64::from(width) - size) / 2.0;
    let y = f64::from(top) + (f64::from(height) - size) / 2.0;
    let (middle, end) = (size / 2.0, size);
    let thick = whole / 12.0;
    let across = [(x, y + middle), (x + end, y + middle)];
    let mut line = |points: [(f64, f64); 2]| canvas.draw_stroke(&points, thick, ink, 1.0);
    line(across);
    if button == Button::Maximize {
        line([(x + middle, y), (x + middle, y + end)]);
    }
}

/// The states of a row of a menu that is `highlighted` or not, by the
/// keyboard, `keyed`, or by the pointer: [`State::Focused`] where the
/// keyboard is, [`State::Hovered`] where the pointer is.
fn row_states(highlighted: bool, keyed: bool) -> States {
    let states = States::NONE.when(State::Focused, highlighted && keyed);
    states.when(State::Hovered, highlighted && !keyed)
}

/// How each row of each panel of an open menu looks, from the root panel
/// outwards. A row the pointer has just come onto or left is as far on its
/// way as `motion` has it.
pub(crate) fn menu_looks<A: Clone>(
    theme: &Theme,
    motion: &mut Motion,
    menu: &Menu<A>,
    held: Option<(usize, usize)>,
) -> Vec<Vec<Style>> {
    let panels = menu.panels().iter().zip(0_u64..).enumerate();
    let looks = panels.map(|(at, (panel, depth))| {
        let rows = (0..panel.items().len()).zip(0_u64..);
        let looks = rows.map(|(index, row)| {
            let highlighted = panel.highlighted() == Some(index);
            let states = row_states(highlighted, panel.keyed());
            // The row the pointer's button is held on (ADR 113).
            let states = states.when(State::Pressed, held == Some((at, index)));
            // A row is told from the others by its panel and its place.
            motion.style(theme, Part::MenuItem, depth << 32 | row, states)
        });
        looks.collect()
    });
    looks.collect()
}

/// Paints one panel of an open menu: its rows, each as `looks` has it,
/// which is how the row under the pointer comes to be highlighted, what
/// stands before each label, from `icons`, in the room kept for it on every
/// row, and an arrow on rows that open a submenu.
pub(crate) fn menu_panel<A: Clone>(
    (text, icons): (&mut Text, &mut WindowIcons),
    theme: &Theme,
    menu: &Menu<A>,
    panel: &Panel<A>,
    looks: &[Style],
    scale: Scale,
) -> Canvas {
    let bounds = menu.panel_rect(panel);
    let (width, height) = (bounds.size.width, bounds.size.height);
    let style = theme.style(Part::Menu, States::NONE);
    let whole = (0, 0, width, height);
    let mut canvas = Canvas::scaled(width, height, scale);
    canvas.draw_box(whole, &style);
    // Rows run from one side of the menu to the other, inside its border
    // and padding, and are kept to its rounded corners, which within the
    // border are rounded less by as much as the border is thick.
    let widths = style.border.widths();
    let inside = inset(whole, widths);
    let (edge, _, inner, _) = inset(whole, style.inset());
    let thickest = [widths.right, widths.bottom, widths.left]
        .into_iter()
        .fold(widths.top, u32::max);
    let within = (inside, style.radius.saturating_sub(thickest));
    let room = (edge, inner);
    // A panel taller than its screen has the rows in its window, inside its
    // padding, drawn apart, as far down them as it is scrolled, and shown
    // there: those wholly out of it are not drawn at all, however many.
    if let Some((scrolled, list, window)) = menu.scrolled(panel) {
        let mut rows = Canvas::scaled(width, window, scale);
        let above = style.inset().top.cast_signed();
        let down = bounds.origin.y + above;
        // The rounded corners as the rows' canvas has them, from its top.
        let ((x, y, across, high), radius) = within;
        let rows_within = ((x, y - above, across, high), radius);
        let target = (&mut rows, down, rows_within, room);
        menu_rows((text, icons), theme, (menu, panel, looks), target, scale);
        canvas.draw_over_at((0, above), &rows, 1.0);
        let place = (above, widths.right, within);
        menu_scrolled(&mut canvas, theme, (scrolled, list, window), place, scale);
    } else {
        let target = (&mut canvas, bounds.origin.y, within, room);
        menu_rows((text, icons), theme, (menu, panel, looks), target, scale);
    }
    canvas
}

/// How far in from the border at the right of a panel of the menu that
/// scrolls the bar that says where in it one is stands: clear of the
/// border, over the end of its rows, which are padded at their right.
const MENU_SCROLLBAR_IN: u32 = 2;

/// Draws over a panel of the menu that scrolls, `scrolled` units down rows
/// `list` tall shown through a window `window` tall from `above` units down
/// it, the shade at each edge of its window past which there are more
/// rows, as far as it is scrolled from each, and the bar that says where
/// in its rows one is, `right` units in from its right, inside its border
/// and kept to its rounded corners `within` (ADR 123's addendum of 9
/// December 2026).
fn menu_scrolled(
    canvas: &mut Canvas,
    theme: &Theme,
    (scrolled, list, window): (u32, u32, u32),
    (above, right, within): (i32, u32, (Area, u32)),
    scale: Scale,
) {
    let width = canvas.units().0;
    let shade = theme.style(Part::MenuShade, States::NONE);
    let depth = shade.height.min(window);
    let (top, foot) = scrolling::shade(width, depth, shade.color, scale);
    let hidden = f64::from(list.saturating_sub(window));
    let far = f64::from(scrolled);
    let (from_top, from_foot) = scrolling::shade_share(far, hidden, f64::from(depth));
    canvas.draw_over_at((0, above), &top, from_top);
    let foot_top = above.saturating_add_unsigned(window - depth);
    canvas.draw_over_at((0, foot_top), &foot, from_foot);
    // There is a bar, as the rows are taller than their window.
    let bar = theme.style(Part::MenuScrollbar, States::NONE);
    let (down, tall) = scrolling::scrollbar(far, list, window).unwrap_or((0, window));
    let across = bar.min_width;
    let left = width.saturating_sub(right + MENU_SCROLLBAR_IN + across);
    let place = (
        left.cast_signed(),
        above.saturating_add_unsigned(down),
        across,
        tall,
    );
    canvas.draw_box_within(place, &bar, within);
}

/// Paints the rows of a panel of an open menu on `canvas`, whose top is
/// `down` units down the screen, inside the room `(edge, inner)` across it
/// and kept to the rounded corners `within`; each row as `looks` has it.
fn menu_rows<A: Clone>(
    (text, icons): (&mut Text, &mut WindowIcons),
    theme: &Theme,
    (menu, panel, looks): (&Menu<A>, &Panel<A>, &[Style]),
    (canvas, down, within, (edge, inner)): (&mut Canvas, i32, (Area, u32), (i32, u32)),
    scale: Scale,
) {
    let (_, tall) = canvas.units();
    // A row that turns something on and off has a tick at its end while it
    // is on (ADR 70); every entry of a panel with one keeps room for it, so
    // that their keys stand in one column.
    let ticks = panel.items().iter().any(|item| {
        matches!(
            item,
            Item::Entry {
                mark: Mark::Toggle(..),
                ..
            }
        )
    });
    let rows = panel.items().iter().zip(menu.rows(panel)).zip(looks);
    for (index, ((item, row), style)) in rows.enumerate() {
        let top = row.origin.y - down;
        // Only what is on the canvas: a menu scrolled may have many more.
        let bottom = top.saturating_add_unsigned(row.size.height);
        if bottom <= 0 || top >= tall.cast_signed() {
            continue;
        }
        let area = (edge, top, inner, row.size.height);
        let (label, mark) = match item {
            Item::Separator => {
                // From where the signs of the rows around it begin to as
                // far from the other side.
                let plain = theme.style(Part::MenuItem, States::NONE);
                let (left, _, _, _) = inset(area, plain.inset());
                let room = inner.saturating_sub(plain.inset().left * 2);
                let middle = top + (row.size.height / 2).cast_signed();
                let line = theme.style(Part::MenuSeparator, States::NONE);
                canvas.fill((left, middle, room, 1), line.color);
                continue;
            }
            Item::Entry { label, mark, .. } | Item::Submenu { label, mark, .. } => (label, mark),
        };
        let highlighted = panel.highlighted() == Some(index);
        let states = row_states(highlighted, panel.keyed());
        let font = theme.font(Part::MenuItem, states);
        canvas.draw_box_within(area, style, within);
        let (left, top, room, tall) = inset(area, style.inset());
        // The sign is in the middle of its row, and as far from its label
        // as from the row's start. What the theme gives `menu-sign` is
        // drawn round it, as far out as its padding, and moves nothing.
        let around = tall.saturating_sub(SIGN) / 2;
        let place = (left, top.saturating_add_unsigned(around), SIGN, SIGN);
        // Its sign and its keys are in its states, and on while what it
        // turns on and off is.
        let on = matches!(mark, Mark::Toggle(_, true));
        let marked = states.when(State::Active, on);
        let sign = theme.style(Part::MenuSign, marked);
        canvas.draw_box(outset(place, sign.inset()), &sign);
        let pixels = icon_pixels(SIGN, scale);
        if let Some(image) = icons.mark(mark, pixels, sign.color) {
            canvas.draw_image(place, image);
        }
        let used = SIGN + style.inset().left;
        let left = left.saturating_add_unsigned(used);
        let arrow = if matches!(item, Item::Submenu { .. }) {
            ARROW
        } else {
            0
        };
        let tick = if ticks && matches!(item, Item::Entry { .. }) {
            style.inset().left + SIGN
        } else {
            0
        };
        // The keys that do the same stand at the end of the row, each sign
        // or word a little apart, and the label has what room is left
        // before them.
        let keys: &[Keycap] = match item {
            Item::Entry { keys, .. } => keys,
            _ => &[],
        };
        let written = theme.style(Part::MenuKeys, marked);
        let keys_font = theme.font(Part::MenuKeys, marked);
        let room = room.saturating_sub(used + arrow + tick);
        let keys_wide = keys_width(text, keys, keys_font);
        let apart = if keys_wide > 0 { KEYS_APART } else { 0 };
        text.draw(
            canvas,
            label,
            (left, top, room.saturating_sub(keys_wide + apart), tall),
            style.color,
            font,
        );
        let at = left.saturating_add_unsigned(room.saturating_sub(keys_wide));
        let looks = (written.color, keys_font, scale);
        draw_keys(canvas, (text, icons), keys, (at, top, tall), looks);
        if arrow > 0 {
            let left = left.saturating_add_unsigned(room);
            let area = (left, top, ARROW, tall);
            text.draw(canvas, "\u{203a}", area, style.color, font);
        }
        // In the label's colour: a shape that says it is on in any accent.
        let at = left.saturating_add_unsigned(room + tick.saturating_sub(SIGN));
        let place = (at, top.saturating_add_unsigned(around), SIGN, SIGN);
        if on && let Some(image) = icons.mark(&TICK, pixels, style.color) {
            canvas.draw_image(place, image);
        }
    }
}

/// What stands at the end of a row of a menu while it is on.
const TICK: Mark = Mark::Sign(omorfos_core::Sign::Tick);

/// What stands before the title of a window that wants the user's
/// attention, on its tab.
const BELL: Mark = Mark::Sign(omorfos_core::Sign::Bell);

/// How far a title is from the bell before it.
const BELL_APART: u32 = 6;

/// How wide `keys` are drawn at the end of a row of a menu, in `font`,
/// with the room between them.
fn keys_width(text: &mut Text, keys: &[Keycap], font: &Font) -> u32 {
    let widths = keys.iter().map(|cap| match cap {
        Keycap::Sign(_) => KEYCAP,
        Keycap::Text(said) => text.measure(said, font),
    });
    let count = u32::try_from(keys.len()).unwrap_or(u32::MAX);
    widths.sum::<u32>() + KEYS_BETWEEN * count.saturating_sub(1)
}

/// Draws `keys` from `left`, on a row `tall` from `top`: each sign in the
/// middle of the row, each word on it, in `color` and `font`.
fn draw_keys(
    canvas: &mut Canvas,
    (text, icons): (&mut Text, &mut WindowIcons),
    keys: &[Keycap],
    (left, top, tall): (i32, i32, u32),
    (color, font, scale): (Color, &Font, Scale),
) {
    let mut at = left;
    for cap in keys {
        let wide = match cap {
            Keycap::Sign(sign) => {
                let down = top.saturating_add_unsigned(tall.saturating_sub(KEYCAP) / 2);
                let pixels = icon_pixels(KEYCAP, scale);
                let drawn = icons.mark(&Mark::Sign(*sign), pixels, color);
                let _ = drawn.inspect(|image| {
                    canvas.draw_image((at, down, KEYCAP, KEYCAP), image);
                });
                KEYCAP
            }
            Keycap::Text(said) => {
                let wide = text.measure(said, font);
                text.draw(canvas, said, (at, top, wide, tall), color, font);
                wide
            }
        };
        at = at.saturating_add_unsigned(wide + KEYS_BETWEEN);
    }
}

/// The height of one line of the problem notice, in units of layout, at
/// least: as tall as a line of its text, where that is taller.
const NOTICE_ROW: u32 = 22;

/// How far the keys at the end of a row of a menu are from its label, at
/// least; how large the sign of a key is among them; and the room between
/// each sign or word of them and the next, which stands for the `+`.
const KEYS_APART: u32 = 16;
pub(crate) const KEYCAP: u32 = omorfos_ui::key::SIGN;
pub(crate) const KEYS_BETWEEN: u32 = 4;

/// The most problems the notice lists before summarising the rest.
const NOTICE_LINES: usize = 6;

/// Paints the notice that tells the user something is wrong: a heading and
/// one line per problem, each cut short if it does not fit.
pub(crate) fn notice(
    (text, words): (&mut Text, &Words),
    theme: &Theme,
    problems: &[String],
    width: u32,
    scale: Scale,
) -> Canvas {
    let hidden = problems.len().saturating_sub(NOTICE_LINES);
    let heading = words.say("problems-heading", &[]);
    let more = (hidden > 0).then(|| {
        let hidden = i64::try_from(hidden).unwrap_or(i64::MAX);
        words.say("problems-more", &[("hidden", Value::Number(hidden))])
    });
    let lines: Vec<&String> = std::iter::once(&heading)
        .chain(problems.iter().take(NOTICE_LINES))
        .chain(more.iter())
        .collect();

    let style = theme.style(Part::Notice, States::NONE);
    // The first line is the heading.
    let part = |index| {
        if index == 0 {
            Part::NoticeHeading
        } else {
            Part::Notice
        }
    };
    let row = |index| theme.font(part(index), States::NONE).line().max(NOTICE_ROW);
    let rows = (0..lines.len()).map(row).fold(0, u32::saturating_add);
    let height = rows.saturating_add(style.inset().down());
    let whole = (0, 0, width, height);
    let mut canvas = Canvas::scaled(width, height, scale);
    canvas.draw_box(whole, &style);
    let (left, mut top, room, _) = inset(whole, style.inset());
    for (index, line) in lines.into_iter().enumerate() {
        let ink = theme.style(part(index), States::NONE).color;
        let font = theme.font(part(index), States::NONE);
        let tall = row(index);
        text.draw(&mut canvas, line, (left, top, room, tall), ink, font);
        top += tall.cast_signed();
    }
    canvas
}

/// Paints a window's title as it is written under its picture where it is
/// offered in a part with nothing in it: in the `offer` part's colour and
/// font in `states`, `height` tall and only as wide as it is, but no wider
/// than `room`, where it is cut short; after `before`, as tall as the line.
pub(crate) fn offer_title(
    text: &mut Text,
    (theme, states): (&Theme, States),
    (title, before): (&str, Before<'_>),
    (room, height): (u32, u32),
    scale: Scale,
) -> Canvas {
    let style = theme.style(Part::Offer, states);
    let font = theme.font(Part::Offer, states);
    let aside = if matches!(before, Before::Nothing) {
        0
    } else {
        (height + BESIDE).min(room)
    };
    // On a ground of its own, its padding at either end, whatever the
    // wallpaper is behind it; none where there is no title to write.
    let (left, right) = if title.is_empty() {
        (0, 0)
    } else {
        (style.padding.left, style.padding.right)
    };
    let wanted = left + aside + text.measure(title, font) + right;
    let width = wanted.clamp(1, room.max(1));
    let mut canvas = Canvas::scaled(width, height, scale);
    let ground = Style {
        background: style.background,
        radius: style.radius.min(height / 2),
        ..Style::NONE
    };
    if left + right > 0 {
        canvas.draw_box((0, 0, width, height), &ground);
    }
    if let Before::Icon(image) = before {
        let side = height.min(width.saturating_sub(left));
        canvas.draw_image((left.cast_signed(), 0, side, height), image);
    }
    let start = left + aside;
    let rest = (
        start.cast_signed(),
        0,
        width.saturating_sub(start + right),
        height,
    );
    text.draw(&mut canvas, title, rest, style.color, font);
    canvas
}

/// What goes before a title, in a square as tall as its line.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Before<'a> {
    /// Nothing: the title starts where it is.
    Nothing,
    /// An icon, painted with it.
    Icon(&'a Image),
    /// Room for an icon the renderer draws, as a program gave it.
    Room,
}

/// Paints an icon `side` units across, as a window's picture is shown by
/// its icon where it is not shown.
pub(crate) fn large_icon(image: &Image, side: u32, scale: Scale) -> Canvas {
    let mut canvas = Canvas::scaled(side, side, scale);
    canvas.draw_image((0, 0, side, side), image);
    canvas
}

/// The room between an icon and the title beside it.
const BESIDE: u32 = 6;

/// The largest an icon is drawn where a window's picture would be.
pub(crate) const LARGE_ICON: u32 = 64;

/// What the switcher shows of one window, but for its picture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Shown<I> {
    pub(crate) title: String,
    /// Its icon, if it has one: a picture, or what the renderer draws one
    /// from.
    pub(crate) icon: Option<I>,
    /// Whether its picture is shown; if not, its icon is shown large in
    /// its place.
    pub(crate) pictured: bool,
}

/// Where the switcher shows what it shows of one window in its `place`,
/// `picture` tall: its icon beside its title, the title, and the icon
/// large where the picture would be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Places {
    pub(crate) icon: Area,
    pub(crate) title: Area,
    pub(crate) large: Area,
}

impl Places {
    /// Where things go in `place`, as the theme has it in `states`, for a
    /// window with an icon if `iconic`.
    pub(crate) fn of(
        place: Area,
        theme: &Theme,
        states: States,
        picture: u32,
        iconic: bool,
    ) -> Self {
        let style = theme.style(Part::SwitcherItem, states);
        let (left, top, room, down) = inset(place, style.inset());
        let font = theme.font(Part::SwitcherTitle, states);
        let tall = font.line().min(down);
        let bottom = top.saturating_add_unsigned(down - tall);
        let icon = (left, bottom, tall.min(room), tall);
        let aside = if iconic { (tall + BESIDE).min(room) } else { 0 };
        let title = (
            left.saturating_add_unsigned(aside),
            bottom,
            room - aside,
            tall,
        );
        let picture = picture.min(down);
        let side = LARGE_ICON.min(room).min(picture);
        let large = (
            left.saturating_add_unsigned((room - side) / 2),
            top.saturating_add_unsigned((picture - side) / 2),
            side,
            side,
        );
        Self { icon, title, large }
    }
}

/// Paints the switcher as `layout` has it: its box, each window's place in
/// it, the one picked set apart, and under where each picture is to go its
/// title and the icon it has as a picture, in the order of `shown`. Where
/// a window's picture is not shown, its icon is, large.
pub(crate) fn switcher(
    text: &mut Text,
    theme: &Theme,
    layout: &SwitcherLayout,
    shown: &[Shown<Option<Image>>],
    picture: u32,
    scale: Scale,
) -> Canvas {
    let area = layout.area;
    let (width, height) = (area.size.width, area.size.height);
    let mut canvas = Canvas::scaled(width, height, scale);
    canvas.draw_box(
        (0, 0, width, height),
        &theme.style(Part::Switcher, States::NONE),
    );
    for (item, shown) in layout.items.iter().zip(shown) {
        let (at, picked) = (item.place, item.picked);
        let states = States::NONE.when(State::Active, picked);
        let style = theme.style(Part::SwitcherItem, states);
        let left = at.origin.x - area.origin.x;
        let top = at.origin.y - area.origin.y;
        let place = (left, top, at.size.width, at.size.height);
        canvas.draw_box(place, &style);
        let places = Places::of(place, theme, states, picture, shown.icon.is_some());
        let font = theme.font(Part::SwitcherTitle, states);
        let ink = theme.style(Part::SwitcherTitle, states).color;
        text.draw(&mut canvas, &shown.title, places.title, ink, font);
        // A private window is blank where its picture would be, as in
        // pictures of the screen.
        if !shown.pictured {
            let (left, top, room, down) = inset(place, style.inset());
            let blank = theme.style(Part::Capture, States::NONE).ground();
            canvas.fill((left, top, room, picture.min(down)), blank);
        }
        if let Some(Some(image)) = &shown.icon {
            canvas.draw_image(places.icon, image);
            if !shown.pictured {
                canvas.draw_image(places.large, image);
            }
        }
    }
    canvas
}

/// Where the title of the window picked goes in the switcher's box under
/// the queue, `area`, and its icon beside it if it has one.
pub(crate) fn title_places(area: Area, theme: &Theme, iconic: bool) -> (Area, Area) {
    let style = theme.style(Part::Switcher, States::NONE);
    let (left, top, room, down) = inset(area, style.inset());
    let font = theme.font(Part::SwitcherTitle, States::NONE.with(State::Active));
    let tall = font.line().min(down);
    let icon = (left, top, tall.min(room), tall);
    let aside = if iconic { (tall + BESIDE).min(room) } else { 0 };
    let title = (left.saturating_add_unsigned(aside), top, room - aside, tall);
    (icon, title)
}

/// Paints the switcher's box under the queue, `width` by `height`, with
/// the title of the window picked, and its icon beside it if it has one.
pub(crate) fn switcher_title(
    text: &mut Text,
    theme: &Theme,
    (width, height): (u32, u32),
    (title, icon): (&str, Option<&Image>),
    scale: Scale,
) -> Canvas {
    let mut canvas = Canvas::scaled(width, height, scale);
    let area = (0, 0, width, height);
    canvas.draw_box(area, &theme.style(Part::Switcher, States::NONE));
    let states = States::NONE.with(State::Active);
    let (beside, line) = title_places(area, theme, icon.is_some());
    let font = theme.font(Part::SwitcherTitle, states);
    let ink = theme.style(Part::SwitcherTitle, states).color;
    text.draw(&mut canvas, title, line, ink, font);
    if let Some(image) = icon {
        canvas.draw_image(beside, image);
    }
    canvas
}

/// Paints a window in the queue round its picture, `picture` as large as
/// it is in front: its border, its padding away from the picture, set
/// apart if it is `picked`; and, where its picture is not shown, a blank in
/// the picture's stead, in the colour of the `capture` part as a private
/// window's is in every picture, with its icon large in the middle.
pub(crate) fn switcher_window(
    theme: &Theme,
    (across, down): (u32, u32),
    picked: bool,
    shown: &Shown<Option<Image>>,
    scale: Scale,
) -> Canvas {
    let mut style = theme.style(
        Part::SwitcherWindow,
        States::NONE.when(State::Active, picked),
    );
    style.background = Color::rgba(0, 0, 0, 0);
    style.gradient = None;
    let edges = style.inset();
    let (width, height) = (across + edges.across(), down + edges.down());
    let mut canvas = Canvas::scaled(width, height, scale);
    canvas.draw_box((0, 0, width, height), &style);
    if !shown.pictured {
        let picture = (
            edges.left.cast_signed(),
            edges.top.cast_signed(),
            across,
            down,
        );
        canvas.fill(picture, theme.style(Part::Capture, States::NONE).ground());
    }
    let side = LARGE_ICON.min(across).min(down);
    let large = (
        (edges.left + (across - side) / 2).cast_signed(),
        (edges.top + (down - side) / 2).cast_signed(),
        side,
        side,
    );
    if let Some(Some(image)) = shown.icon.as_ref().filter(|_| !shown.pictured) {
        canvas.draw_image(large, image);
    }
    canvas
}

/// Paints the border round the window picked in the overview, its picture
/// `across` by `down` inside it, its padding away.
pub(crate) fn overview_window(theme: &Theme, (across, down): (u32, u32), scale: Scale) -> Canvas {
    let mut style = theme.style(Part::OverviewWindow, States::NONE.with(State::Active));
    style.background = Color::rgba(0, 0, 0, 0);
    style.gradient = None;
    let edges = style.inset();
    let (width, height) = (across + edges.across(), down + edges.down());
    let mut canvas = Canvas::scaled(width, height, scale);
    canvas.draw_box((0, 0, width, height), &style);
    canvas
}

/// Paints the border of a workspace in the overview's strip, `width` by
/// `height`, in `states`: the one shown, and one under the pointer.
pub(crate) fn overview_workspace(
    theme: &Theme,
    (width, height): (u32, u32),
    states: States,
    scale: Scale,
) -> Canvas {
    let mut style = theme.style(Part::OverviewWorkspace, states);
    style.background = Color::rgba(0, 0, 0, 0);
    style.gradient = None;
    let mut canvas = Canvas::scaled(width, height, scale);
    canvas.draw_box((0, 0, width, height), &style);
    canvas
}

/// Paints the button after the overview's strip that makes a new
/// workspace, `width` by `height`: its border, and a plus in the middle in
/// its colour, as under the pointer if `hovered`.
pub(crate) fn overview_add(
    theme: &Theme,
    (width, height): (u32, u32),
    hovered: bool,
    scale: Scale,
) -> Canvas {
    let mut style = theme.style(
        Part::OverviewAdd,
        States::NONE.when(State::Hovered, hovered),
    );
    let ink = style.color;
    style.background = Color::rgba(0, 0, 0, 0);
    style.gradient = None;
    let mut canvas = Canvas::scaled(width, height, scale);
    canvas.draw_box((0, 0, width, height), &style);
    // A third of the shorter side across, and two units thick.
    let long = width.min(height) / 3;
    let thick = 2;
    let (middle_x, middle_y) = ((width / 2).cast_signed(), (height / 2).cast_signed());
    let half = (long / 2).cast_signed();
    canvas.fill((middle_x - half, middle_y - 1, long, thick), ink);
    canvas.fill((middle_x - 1, middle_y - half, thick, long), ink);
    canvas
}

/// How large the button that closes a window or a workspace in the overview
/// is, across and down.
pub(crate) const OVERVIEW_CLOSE: u32 = 26;

/// Paints the button that closes a window or a workspace in the overview,
/// as the theme has `overview > thumbnail > button.close` in `states`: a
/// box filled with its background, ringed by its border, and a small
/// cross in its colour, with room round it.
pub(crate) fn overview_close(theme: &Theme, states: States, scale: Scale) -> Canvas {
    let disc = theme.style(Part::OverviewClose, states);
    let mut canvas = Canvas::scaled(OVERVIEW_CLOSE, OVERVIEW_CLOSE, scale);
    canvas.draw_box((0, 0, OVERVIEW_CLOSE, OVERVIEW_CLOSE), &disc);
    let ink = disc.color;
    // The cross a third as wide as the button, in the middle of it.
    let room = OVERVIEW_CLOSE / 6;
    let within = OVERVIEW_CLOSE - 2 * room;
    let middle = (room.cast_signed(), room.cast_signed(), within, within);
    sign(&mut canvas, Button::Close, middle, ink);
    canvas
}

/// How tall the title of the window picked in the overview is.
pub(crate) fn overview_title_height(theme: &Theme) -> u32 {
    let style = theme.style(Part::OverviewTitle, States::NONE);
    let font = theme.font(Part::OverviewTitle, States::NONE);
    font.line() + style.inset().down()
}

/// Paints the title of the window picked in the overview, `width` by
/// `height`, in its box.
pub(crate) fn overview_title(
    text: &mut Text,
    theme: &Theme,
    (width, height): (u32, u32),
    title: &str,
    scale: Scale,
) -> Canvas {
    let mut canvas = Canvas::scaled(width, height, scale);
    let style = theme.style(Part::OverviewTitle, States::NONE);
    canvas.draw_box((0, 0, width, height), &style);
    let font = theme.font(Part::OverviewTitle, States::NONE);
    text.draw(
        &mut canvas,
        title,
        inset((0, 0, width, height), style.inset()),
        style.color,
        font,
    );
    canvas
}

/// What the mark that says something is captured shows a sign of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Signs {
    /// That pictures are taken of the screen.
    pub(crate) screen: bool,
    /// That a microphone, or the sound that plays, is recorded.
    pub(crate) sound: bool,
    /// That a camera is.
    pub(crate) camera: bool,
}

impl Signs {
    /// Whether there is anything to show.
    pub(crate) const fn any(self) -> bool {
        self.screen || self.sound || self.camera
    }

    /// The signs there are, in the order they are shown.
    fn shown(self) -> impl Iterator<Item = Sign> {
        let signs = [
            (self.screen, Sign::Screen),
            (self.sound, Sign::Sound),
            (self.camera, Sign::Camera),
        ];
        signs
            .into_iter()
            .filter(|(shown, _)| *shown)
            .map(|(_, sign)| sign)
    }
}

/// One sign of the mark.
#[derive(Debug, Clone, Copy)]
enum Sign {
    Screen,
    Sound,
    Camera,
}

/// How much room the mark has round its signs, and how much each has.
const CAPTURE_EDGE: u32 = 4;
const CAPTURE_SIGN: u32 = 16;
const CAPTURE_DOT: u32 = 8;

/// The size of the mark with `signs`: a sign's room each, side by side.
pub(crate) fn capture_mark_size(signs: Signs) -> (u32, u32) {
    let count = u32::try_from(signs.shown().count()).unwrap_or(1).max(1);
    (CAPTURE_EDGE * 2 + CAPTURE_SIGN * count, CAPTURE_SIGN)
}

/// Paints the mark that says something is captured: a sign for each of
/// `signs`, in the part's text colour on its background. A dot for the
/// screen, a microphone for sound, and a camera.
pub(crate) fn capture_mark(theme: &Theme, scale: Scale, signs: Signs) -> Canvas {
    let style = theme.style(Part::Capture, States::NONE);
    let (width, height) = capture_mark_size(signs);
    let mut canvas = Canvas::scaled(width, height, scale);
    canvas.draw_box((0, 0, width, height), &style);
    let ink = |radius: u32| Style {
        background: style.color,
        radius,
        ..Style::NONE
    };
    for (index, sign) in signs.shown().enumerate() {
        let across = u32::try_from(index).unwrap_or(0);
        let left = (CAPTURE_EDGE + CAPTURE_SIGN * across).cast_signed();
        let shapes: &[(i32, i32, u32, u32, u32)] = match sign {
            // A dot in the middle.
            Sign::Screen => &[(4, 4, CAPTURE_DOT, CAPTURE_DOT, CAPTURE_DOT / 2)],
            // A microphone on a stand.
            Sign::Sound => &[(5, 2, 6, 8, 3), (7, 10, 2, 2, 0), (4, 12, 8, 2, 1)],
            // A camera, its body and its lens.
            Sign::Camera => &[(1, 4, 10, 8, 2), (11, 6, 4, 4, 1)],
        };
        for (x, y, wide, high, radius) in shapes {
            canvas.draw_box((left + x, *y, *wide, *high), &ink(*radius));
        }
    }
    canvas
}

#[cfg(test)]
mod tests {
    use omorfos_core::Metrics as FrameMetrics;
    use omorfos_core::Sign;
    use omorfos_core::geometry::{Point, Rect, Size};

    use super::*;

    #[test]
    fn each_buttons_sign_is_drawn_smooth_at_any_scale() {
        let white = Color {
            red: 255,
            green: 255,
            blue: 255,
            alpha: 255,
        };
        for scale in [Scale::ONE, Scale::new(1.5), Scale::new(2.0)] {
            for button in Button::ALL {
                let mut canvas = Canvas::scaled(16, 16, scale);
                sign(&mut canvas, button, (0, 0, 16, 16), white);
                let (wide, tall) = (canvas.width(), canvas.height());
                let alphas = (0..wide).flat_map(|x| (0..tall).map(move |y| (x, y)));
                let alphas: Vec<u32> = alphas.map(|(x, y)| canvas.at(x, y) >> 24).collect();
                // Its round ends, and a slant all along, blend into what is
                // under it, as a smooth line does, not a pixel at a time.
                let partly = alphas
                    .iter()
                    .filter(|alpha| (1..255).contains(*alpha))
                    .count();
                assert!(
                    partly >= 2,
                    "{button:?} at {scale:?}: {partly} partly covered"
                );
                // And it keeps well inside a round button, with room all
                // round it: no ink further from the middle than a little
                // over a third of the button's width.
                let half = f64::from(wide) / 2.0;
                let far = |x: u32, y: u32| {
                    let (x, y) = (f64::from(x) + 0.5 - half, f64::from(y) + 0.5 - half);
                    x.hypot(y) > f64::from(wide) * 0.35
                };
                let outside = (0..wide).flat_map(|x| (0..tall).map(move |y| (x, y)));
                let stray = outside.filter(|(x, y)| far(*x, *y) && canvas.at(*x, *y) >> 24 > 0);
                assert_eq!(stray.count(), 0, "{button:?} at {scale:?}");
            }
        }
    }

    /// The compositor's words in English, as the tests read them.
    fn english() -> Words {
        Words::in_languages(&omorfos_i18n::COMPOSITOR, &[])
    }

    /// The colours of a theme, by what the built-in theme uses them for.
    struct Palette {
        accent: Color,
        /// A row under the pointer.
        raised: Color,
        /// What is wrong.
        danger: Color,
        /// A menu, and what else floats.
        surface: Color,
        /// The hairline round it.
        edge: Color,
        /// A line between things: rows of a menu, tabs.
        line: Color,
        focused: Tone,
        unfocused: Tone,
    }

    /// The colours of a frame and its titlebar, with focus or without.
    #[derive(Clone, Copy)]
    struct Tone {
        border: Color,
        titlebar: Color,
    }

    fn palette(theme: &Theme) -> Palette {
        let tone = |states| Tone {
            border: theme.style(Part::Window, states).border.top.color,
            titlebar: theme.style(Part::Titlebar, states).background,
        };
        Palette {
            accent: theme.style(Part::Picker, States::NONE).border.top.color,
            raised: theme
                .style(Part::MenuItem, States::NONE.with(State::Hovered))
                .background,
            danger: theme.style(Part::NoticeHeading, States::NONE).color,
            surface: theme.style(Part::Menu, States::NONE).background,
            edge: theme.style(Part::Menu, States::NONE).border.top.color,
            line: theme.style(Part::Tab, States::NONE).border.left.color,
            focused: tone(States::NONE.with(State::Focused)),
            unfocused: tone(States::NONE),
        }
    }

    /// The built-in theme with a hairline round its frames and its
    /// titlebars solid, so that an outline is there to be seen and a pixel
    /// of a titlebar is a colour of the theme's.
    fn solid() -> Theme {
        let solid = "window { border-width: 1px; }\n\
                     window > titlebar { background: var(--surface-dim); }\n\
                     window:focus-within > titlebar { background: var(--surface); }";
        Theme::parse(solid).unwrap()
    }

    /// A titlebar with nothing on its way anywhere.
    fn titlebar(
        text: &mut Text,
        theme: &Theme,
        decoration: &Decoration,
        titles: &[&str],
        active: usize,
        focused: bool,
        scale: Scale,
    ) -> Canvas {
        let tabs = (0_u64..).take(titles.len());
        let state = (active, None);
        let looks = Looks::of_in(
            Vec::new(),
            theme,
            &mut Motion::new(),
            0,
            tabs,
            state,
            (focused, false),
        );
        let tools = (text, &mut WindowIcons::default());
        super::titlebar(tools, theme, decoration, (titles, &[]), &looks, scale)
    }

    /// A focused titlebar with nothing on its way anywhere, of whose tabs,
    /// the first shown, those `wanting` want the user's attention.
    fn wanting(decoration: &Decoration, titles: &[&str], wanting: &[bool]) -> Canvas {
        let theme = solid();
        let tabs = (0_u64..).take(titles.len());
        let mut motion = Motion::new();
        let looks = Looks::of_in(
            Vec::new(),
            &theme,
            &mut motion,
            0,
            tabs,
            (0, None),
            (true, false),
        );
        let tools = (&mut Text::new(), &mut WindowIcons::default());
        super::titlebar(
            tools,
            &theme,
            decoration,
            (titles, wanting),
            &looks,
            Scale::ONE,
        )
    }

    /// The first panel of a menu with nothing on its way anywhere.
    fn menu_panel(text: &mut Text, theme: &Theme, menu: &Menu<()>) -> Canvas {
        let looks = menu_looks(theme, &mut Motion::new(), menu, None);
        let tools = (text, &mut WindowIcons::default());
        super::menu_panel(tools, theme, menu, &menu.panels()[0], &looks[0], Scale::ONE)
    }

    /// A colour as a canvas holds it: each of red, green and blue as much
    /// of itself as the colour is there at all.
    fn argb(color: Color) -> u32 {
        let share = |channel: u8| {
            let shared = (u16::from(channel) * u16::from(color.alpha) + 127) / 255;
            u8::try_from(shared).unwrap()
        };
        let (red, green, blue) = (share(color.red), share(color.green), share(color.blue));
        u32::from_be_bytes([color.alpha, red, green, blue])
    }

    #[test]
    fn text_and_corners_grow_with_the_scale() {
        let theme = solid();
        let mut text = Text::new();
        let mut paint =
            |scale| titlebar(&mut text, &theme, &frame(1), &["Terminal"], 0, true, scale);
        let plain = paint(Scale::ONE);
        let doubled = paint(Scale::new(2.0));
        assert_eq!((doubled.width(), doubled.height()), (800, 56));
        assert_eq!(doubled.units(), (400, 28));

        let background = argb(palette(&theme).focused.titlebar);
        let ink = |canvas: &Canvas, columns| inked(canvas, columns, background);
        assert!(
            ink(&doubled, 300..500) > ink(&plain, 150..250) * 3,
            "letters twice as tall and twice as wide cover about four times as much"
        );
        assert_eq!(plain.at(1, 1), 0, "inside the rounded corner");
        assert_eq!(doubled.at(3, 3), 0, "which is twice the size");
    }

    /// The number of pixels in a row range that are not exactly `background`.
    fn inked(canvas: &Canvas, columns: std::ops::Range<u32>, background: u32) -> usize {
        (0..canvas.height())
            .flat_map(|y| columns.clone().map(move |x| (x, y)))
            .filter(|(x, y)| canvas.at(*x, *y) != background)
            .count()
    }

    /// The same, below the outline along the top of a titlebar.
    fn lettered(canvas: &Canvas, columns: std::ops::Range<u32>, background: u32) -> usize {
        (2..canvas.height())
            .flat_map(|y| columns.clone().map(move |x| (x, y)))
            .filter(|(x, y)| canvas.at(*x, *y) != background)
            .count()
    }

    #[test]
    fn a_row_with_keys_has_them_at_its_end_and_its_label_stops_short_of_them() {
        use omorfos_core::MenuMetrics;

        let theme = Theme::default();
        let background = argb(palette(&theme).surface);
        let entry = |label: &str, keys: Vec<Keycap>| Item::Entry {
            label: label.to_owned(),
            action: (),
            mark: Mark::Blank,
            keys,
        };
        let long = "A label long enough to run the whole width of the row and on";
        let super_q = vec![Keycap::Sign(Sign::Super), Keycap::Text("Q".to_owned())];
        let items = vec![entry(long, super_q), entry(long, Vec::new())];
        let metrics = MenuMetrics {
            width: 240,
            row: 28,
            separator: 9,
            above: 4,
            below: 4,
            overlap: 0,
        };
        let area = Rect::new(Point::new(0, 0), Size::new(1000, 800));
        let menu = Menu::open(items, Point::new(0, 0), area, metrics);
        let canvas = menu_panel(&mut Text::new(), &theme, &menu);
        let ink = |rows: std::ops::Range<u32>, columns: std::ops::Range<u32>| {
            let place = rows.flat_map(|y| columns.clone().map(move |x| (x, y)));
            place
                .filter(|&(x, y)| canvas.at(x, y) != background)
                .count()
        };
        // Rows: the first at 4..32, the second at 32..60. The keys end
        // where the row's padding begins, short of the menu's border.
        let font = theme.font(Part::MenuKeys, States::NONE);
        let keys = KEYCAP + KEYS_BETWEEN + Text::new().measure("Q", font);
        let inked = |x: &u32| ink(8..28, *x..*x + 1) > 0;
        let end = (0..236).rev().find(inked).unwrap_or_default();
        assert!(end > 220, "at the row's end");
        let start = end + 1 - keys;
        assert!(ink(8..28, start..start + KEYCAP) > 10, "the sign of Super");
        assert!(ink(8..28, start + KEYCAP + KEYS_BETWEEN..end + 1) > 5, "Q");
        // Between the sign's last ink and the letter's first, the room that
        // stands for the `+`: four units, and the sign's own margin.
        let last_of_sign = (start..start + KEYCAP)
            .rev()
            .find(inked)
            .unwrap_or_default();
        let first_of_letter = (last_of_sign + 1..=end).find(inked).unwrap_or_default();
        assert!(
            first_of_letter - last_of_sign > 4,
            "room between them: {last_of_sign} to {first_of_letter}"
        );
        let gap = start - KEYS_APART + 2..start - 2;
        assert_eq!(ink(8..28, gap.clone()), 0, "clear before the keys");
        assert!(ink(36..56, gap) > 0, "without keys, the label runs on");
    }

    #[test]
    fn a_menu_panel_shows_its_rows_with_the_hovered_one_highlighted() {
        use omorfos_core::MenuMetrics;

        let theme = Theme::default();
        let colors = palette(&theme);
        let mut text = Text::new();
        let items = vec![
            Item::Entry {
                label: "Terminal".to_owned(),
                action: (),
                mark: Mark::Blank,
                keys: Vec::new(),
            },
            Item::Separator,
            Item::Submenu {
                label: "Session".to_owned(),
                items: Vec::new(),
                mark: Mark::Sign(Sign::Quit),
            },
        ];
        let metrics = MenuMetrics {
            width: 200,
            row: 28,
            separator: 9,
            above: 4,
            below: 4,
            overlap: 0,
        };
        let area = Rect::new(Point::new(0, 0), Size::new(1000, 800));
        let mut menu = Menu::open(items, Point::new(300, 200), area, metrics);

        // Rows: Terminal at 4..32, the separator at 32..41, Session at 41..69.
        let plain = menu_panel(&mut text, &theme, &menu);
        assert_eq!((plain.width(), plain.height()), (200, 73));
        assert_eq!(plain.at(0, 30), argb(colors.edge), "outlined");
        assert_eq!(plain.at(190, 10), argb(colors.surface));
        assert_eq!(plain.at(100, 36), argb(colors.line), "the separator's line");
        assert!(inked(&plain, 10..100, argb(colors.surface)) > 40, "labels");
        let arrow = (176..190).flat_map(|x| (41..69).map(move |y| (x, y)));
        let arrow_ink = arrow
            .filter(|(x, y)| plain.at(*x, *y) != argb(colors.surface))
            .count();
        assert!(arrow_ink > 3, "the submenu row has an arrow");
        // A sign is drawn 16 across, after the border of 1 and the row's
        // padding of 8, and the label 8 after it, in the middle of its row.
        let background = argb(colors.surface);
        let signed = |rows: std::ops::Range<u32>, columns: std::ops::Range<u32>| {
            let place = rows.flat_map(|y| columns.clone().map(move |x| (x, y)));
            place.filter(|&(x, y)| plain.at(x, y) != background).count()
        };
        assert!(signed(41..69, 9..25) > 10, "the submenu row's sign");
        // Below the menu's rounded corner.
        assert_eq!(
            signed(12..32, 1..33),
            0,
            "none for the other, nor its label"
        );
        assert_eq!(
            signed(41..69, 25..33),
            0,
            "room between the sign and the label"
        );

        menu.hover(Point::new(350, 215));
        let lit = menu_panel(&mut text, &theme, &menu);
        assert_eq!(
            lit.at(190, 10),
            argb(colors.raised),
            "the hovered row is highlighted"
        );
        assert_eq!(lit.at(190, 50), argb(colors.surface), "the others are not");
    }

    #[test]
    fn a_title_in_the_switcher_is_drawn_as_its_window_s_place_is_picked_or_not() {
        use omorfos_core::{SwitcherItem, WindowId};

        let theme = Theme::parse("switcher > item:checked > title { color: #ff0000; }").unwrap();
        let item = |x: i32, picked| SwitcherItem {
            window: WindowId::from_raw(1),
            place: Rect::new(Point::new(x, 0), Size::new(160, 140)),
            picked,
            opacity: 1000,
        };
        let layout = SwitcherLayout {
            area: Rect::new(Point::new(0, 0), Size::new(340, 140)),
            items: vec![item(0, false), item(170, true)],
            program: Vec::new(),
            focus: None,
        };
        let shown = |title: &str| Shown {
            title: title.to_owned(),
            icon: None,
            pictured: true,
        };
        let shown = [shown("Terminal"), shown("Terminal")];
        let canvas = switcher(&mut Text::new(), &theme, &layout, &shown, 60, Scale::ONE);
        let red = |columns: std::ops::Range<u32>| {
            let place = columns.flat_map(|x| (60..140).map(move |y| (x, y)));
            let red = |pixel: u32| pixel >> 16 & 0xff > 150 && pixel >> 8 & 0xff < 80;
            place.filter(|(x, y)| red(canvas.at(*x, *y))).count()
        };
        assert_eq!(red(0..160), 0, "not picked");
        assert!(red(170..330) > 5, "picked");
    }

    #[test]
    fn the_keys_of_a_row_are_drawn_as_the_row_is_turned_on_or_off() {
        use omorfos_core::MenuMetrics;

        let theme = Theme::parse("menu > item:checked > kbd { color: #ff0000; }").unwrap();
        let entry = |on| Item::Entry {
            label: "Keep above".to_owned(),
            action: (),
            mark: Mark::Toggle(Sign::Pin, on),
            keys: vec![Keycap::Text("Q".to_owned())],
        };
        let metrics = MenuMetrics {
            width: 240,
            row: 28,
            separator: 9,
            above: 4,
            below: 4,
            overlap: 0,
        };
        let area = Rect::new(Point::new(0, 0), Size::new(1000, 800));
        let menu = Menu::open(
            vec![entry(false), entry(true)],
            Point::new(0, 0),
            area,
            metrics,
        );
        let panel = menu_panel(&mut Text::new(), &theme, &menu);
        // Rows at 4..32 and 32..60, their keys at the end of each.
        let red = |rows: std::ops::Range<u32>| {
            let place = (160..236).flat_map(move |x| rows.clone().map(move |y| (x, y)));
            let red = |pixel: u32| pixel >> 16 & 0xff > 150 && pixel >> 8 & 0xff < 80;
            place.filter(|(x, y)| red(panel.at(*x, *y))).count()
        };
        assert_eq!(red(4..32), 0, "off");
        assert!(red(32..60) > 5, "on");
    }

    #[test]
    fn a_row_that_is_on_has_a_tick_at_its_end_in_its_labels_colour_and_keys_stand_before_it() {
        use omorfos_core::MenuMetrics;

        let theme = Theme::default();
        let colors = palette(&theme);
        let toggle = |on| Item::Entry {
            label: "Keep above".to_owned(),
            action: (),
            mark: Mark::Toggle(Sign::Pin, on),
            keys: Vec::new(),
        };
        let keyed = Item::Entry {
            label: "Lock".to_owned(),
            action: (),
            mark: Mark::Sign(Sign::Lock),
            keys: vec![Keycap::Text("Q".to_owned())],
        };
        let metrics = MenuMetrics {
            width: 240,
            row: 32,
            separator: 9,
            above: 4,
            below: 4,
            overlap: 0,
        };
        let area = Rect::new(Point::new(0, 0), Size::new(1000, 800));
        let submenu = Item::Submenu {
            label: "Send".to_owned(),
            items: Vec::new(),
            mark: Mark::Sign(Sign::Send),
        };
        let items = vec![toggle(false), toggle(true), keyed, submenu];
        let menu = Menu::open(items, Point::new(0, 0), area, metrics);
        let panel = menu_panel(&mut Text::new(), &theme, &menu);
        let background = argb(colors.surface);
        // Rows at 4..36, 36..68, 68..100 and 100..132.
        let ink = |rows: std::ops::Range<u32>, columns: std::ops::Range<u32>| {
            let place = rows.flat_map(|y| columns.clone().map(move |x| (x, y)));
            place.filter(|&(x, y)| panel.at(x, y) != background).count()
        };
        let last = |rows: std::ops::Range<u32>| {
            let inked = |x: &u32| ink(rows.clone(), *x..*x + 1) > 0;
            (0..236).rev().find(inked).unwrap_or_default()
        };
        // The tick, in the label's colour, at the end of the row that is on.
        let end = last(40..64);
        assert!(end > 215, "at the row's end: {end}");
        let tick = end + 1 - SIGN..end + 1;
        assert!(ink(40..64, tick.clone()) > 10, "a tick");
        assert_eq!(ink(8..32, tick.clone()), 0, "none where it is off");
        // Not in the accent, cyan, but in the label's colour, nearly white:
        // where it is bright, as much red as the rest.
        let place = tick.clone().flat_map(|x| (40..64).map(move |y| (x, y)));
        let bright: Vec<u32> = place
            .map(|(x, y)| panel.at(x, y))
            .filter(|pixel| pixel >> 8 & 0xff > 150)
            .collect();
        assert!(!bright.is_empty(), "drawn bright");
        assert!(
            bright.iter().all(|pixel| pixel >> 16 & 0xff > 150),
            "{bright:x?}"
        );
        // The keys of the panel end before its column, where it would be;
        // a submenu's arrow, which turns nothing on, stays at the end.
        let keys = last(72..96);
        assert!(keys < tick.start, "keys {keys} before the tick at {tick:?}");
        let arrow = last(104..128);
        assert!(arrow >= tick.start, "arrow at {arrow}, at the row's end");
    }

    #[test]
    fn the_sign_of_what_is_on_is_in_the_accent_and_that_of_what_is_off_is_not() {
        use omorfos_core::MenuMetrics;

        let theme = Theme::default();
        let colors = palette(&theme);
        let mut text = Text::new();
        let entry = |label: &str, on| Item::Entry {
            label: label.to_owned(),
            action: (),
            mark: Mark::Toggle(Sign::Pin, on),
            keys: Vec::new(),
        };
        let metrics = MenuMetrics {
            width: 200,
            row: 28,
            separator: 9,
            above: 4,
            below: 4,
            overlap: 0,
        };
        let area = Rect::new(Point::new(0, 0), Size::new(1000, 800));
        let items = vec![entry("Keep above", false), entry("Keep above", true)];
        let menu = Menu::open(items, Point::new(300, 200), area, metrics);

        // Rows: 4..32 and 32..60, each with its sign at 9..25 across, after
        // the border and the row's padding, and 6 below the row's top; and
        // round the sign the theme's 3 of padding, at 6..28, where nothing
        // is drawn behind it, on or off.
        let panel = menu_panel(&mut text, &theme, &menu);
        let background = argb(colors.surface);
        assert_eq!(panel.at(7, 18), background, "off, nothing behind it");
        assert_eq!(panel.at(7, 46), background, "nor on");
        assert_eq!(panel.at(27, 46), background, "on either side");
        // The pin's lines are in the accent, cyan, while it is on, and in the
        // colour of the text, nearly white, while it is off: bright, and
        // with as much red as the rest or almost none.
        let bright = |rows: std::ops::Range<u32>| {
            let place = (9..25).flat_map(move |x| rows.clone().map(move |y| (x, y)));
            let pixels = place.map(|(x, y)| panel.at(x, y));
            pixels
                .filter(|pixel| pixel >> 8 & 0xff > 150)
                .collect::<Vec<u32>>()
        };
        let (off, on) = (bright(10..26), bright(38..54));
        assert!(!off.is_empty() && !on.is_empty(), "both are drawn");
        assert!(
            off.iter().all(|pixel| pixel >> 16 & 0xff > 150),
            "off: {off:x?}"
        );
        assert!(
            on.iter().all(|pixel| pixel >> 16 & 0xff < 100),
            "on: {on:x?}"
        );
    }

    #[test]
    fn a_menu_of_more_rows_than_a_canvas_holds_shows_those_in_its_window() {
        use omorfos_core::MenuMetrics;

        // Five thousand rows of 32 at a scale of 2 are 320,000 pixels
        // tall, more than a canvas of a menu's width holds (ADR 91): only
        // those in its window are drawn, which it does hold.
        let theme = Theme::default();
        let colors = palette(&theme);
        let items = (0..5000).map(|row| Item::Entry {
            label: format!("Row {row}"),
            action: (),
            mark: Mark::Blank,
            keys: Vec::new(),
        });
        let metrics = MenuMetrics {
            width: 240,
            row: 32,
            separator: 9,
            above: 4,
            below: 4,
            overlap: 0,
        };
        let area = Rect::new(Point::new(0, 0), Size::new(1000, 800));
        let mut menu = Menu::open(items.collect(), Point::new(0, 0), area, metrics);
        assert!(menu.scroll(Point::new(10, 400), 80_000));
        let looks = menu_looks(&theme, &mut Motion::new(), &menu, None);
        let tools = (&mut Text::new(), &mut WindowIcons::default());
        let panel = &menu.panels()[0];
        let scale = Scale::new(2.0);
        let canvas = super::menu_panel(tools, &theme, &menu, panel, &looks[0], scale);
        // Clear of the shades at the window's edges, 16 deep, and of the
        // row under the pointer, raised, about 800 pixels down: the labels
        // of the rows about it.
        let rows = (60..700).chain(900..1500);
        let clear = rows.flat_map(|y| (20..200).map(move |x| (x, y)));
        let background = argb(colors.surface);
        let labels = clear.filter(|&(x, y)| canvas.at(x, y) != background);
        assert!(labels.count() > 400, "labels");
    }

    #[test]
    fn the_bar_of_a_menu_that_scrolls_keeps_to_its_rounded_corners() {
        use omorfos_core::MenuMetrics;

        let theme = Theme::default();
        let items = (0..40).map(|row| Item::Entry {
            label: format!("Row {row}"),
            action: (),
            mark: Mark::Blank,
            keys: Vec::new(),
        });
        let metrics = MenuMetrics {
            width: 240,
            row: 32,
            separator: 9,
            above: 1,
            below: 1,
            overlap: 0,
        };
        let area = Rect::new(Point::new(0, 0), Size::new(1000, 400));
        let menu = Menu::open(items.collect(), Point::new(0, 0), area, metrics);
        let canvas = menu_panel(&mut Text::new(), &theme, &menu);
        // Its bar at the top, at its right; its top corners alike, the
        // right as the left with no bar there.
        for (x, y) in [(236, 1), (237, 2), (238, 3)] {
            assert_eq!(canvas.at(x, y), canvas.at(239 - x, y), "at ({x}, {y})");
        }
    }

    #[test]
    fn the_bar_of_a_menu_scrolled_to_its_end_reaches_the_foot_of_its_window() {
        use omorfos_core::MenuMetrics;

        // Padded 40 above and below its rows, inside its border of 1.
        let theme = Theme::parse("menu { padding: 40px 0; }").unwrap();
        let items = (0..40).map(|row| Item::Entry {
            label: format!("Row {row}"),
            action: (),
            mark: Mark::Blank,
            keys: Vec::new(),
        });
        let metrics = MenuMetrics {
            width: 240,
            row: 32,
            separator: 9,
            above: 41,
            below: 41,
            overlap: 0,
        };
        let area = Rect::new(Point::new(0, 0), Size::new(1000, 400));
        let mut menu = Menu::open(items.collect(), Point::new(0, 0), area, metrics);
        assert!(menu.scroll(Point::new(10, 200), 10_000));
        let canvas = menu_panel(&mut Text::new(), &theme, &menu);
        // The window ends 41 above the panel's foot, at 359; the bar, from
        // 233 to 237, runs to it, where the other side has nothing.
        for y in [350, 355, 358] {
            assert_ne!(canvas.at(235, y), canvas.at(4, y), "the bar at {y}");
        }
    }

    #[test]
    fn the_first_and_last_rows_highlighted_keep_to_the_menus_rounded_corners() {
        use omorfos_core::MenuMetrics;

        let red = Color::rgb(255, 0, 0);
        let theme = Theme::parse(
            "menu { border-radius: 16px; } menu > item:hover { background: #ff0000; }",
        )
        .unwrap();
        let mut text = Text::new();
        let entry = |label: &str| Item::Entry {
            label: label.to_owned(),
            action: (),
            mark: Mark::Blank,
            keys: Vec::new(),
        };
        let metrics = MenuMetrics {
            width: 200,
            row: 28,
            separator: 9,
            above: 4,
            below: 4,
            overlap: 0,
        };
        let area = Rect::new(Point::new(0, 0), Size::new(1000, 800));
        let items = vec![entry("Terminal"), entry("Files")];
        let mut menu = Menu::open(items, Point::new(300, 200), area, metrics);

        // Rows: Terminal at 4..32, Files at 32..60, in a menu 64 high.
        menu.hover(Point::new(350, 215));
        let first = menu_panel(&mut text, &theme, &menu);
        assert_eq!(first.at(100, 10), argb(red), "the row is highlighted");
        assert_eq!(first.at(2, 5), 0, "but not beyond the top left corner");
        assert_eq!(first.at(197, 5), 0, "nor the top right one");
        menu.hover(Point::new(350, 245));
        let last = menu_panel(&mut text, &theme, &menu);
        assert_eq!(last.at(100, 50), argb(red), "the row is highlighted");
        assert_eq!(last.at(2, 58), 0, "but not beyond the bottom left corner");
        assert_eq!(last.at(197, 58), 0, "nor the bottom right one");
    }

    #[test]
    fn a_notice_of_large_text_has_each_row_as_tall_as_its_own() {
        let css = "notice { font-size: 30pt; }\nnotice > heading { font-size: 36pt; }\n";
        let theme = Theme::parse(css).unwrap();
        let problems = vec!["One".to_owned(), "Two".to_owned()];
        let mut text = Text::new();
        let canvas = notice((&mut text, &english()), &theme, &problems, 400, Scale::ONE);
        let inset = theme.style(Part::Notice, States::NONE).inset();
        // The heading's 60, five thirds of 36, and the problems' 50 each.
        assert_eq!(canvas.units().1, 60 + 2 * 50 + inset.down());
        // Small text keeps the rows of 22.
        let css = "notice, notice > heading { font-size: 6pt; }\n";
        let theme = Theme::parse(css).unwrap();
        let canvas = notice((&mut text, &english()), &theme, &problems, 400, Scale::ONE);
        assert_eq!(canvas.units().1, 3 * NOTICE_ROW + inset.down());
    }

    #[test]
    fn a_notice_lists_each_problem_under_a_heading() {
        let theme = Theme::default();
        let colors = palette(&theme);
        let mut text = Text::new();
        let problems = vec![
            "theme.css:2:13: `nope` is not a color".to_owned(),
            "keys.yaml: no such key".to_owned(),
        ];

        let canvas = notice((&mut text, &english()), &theme, &problems, 400, Scale::ONE);

        // A heading and two problems, 22 pixels each, inside the padding
        // and the border.
        assert_eq!((canvas.width(), canvas.height()), (400, 92));
        assert_eq!(
            canvas.at(0, 40),
            argb(colors.danger),
            "outlined in the colour of danger"
        );
        let ground = argb(theme.style(Part::Notice, States::NONE).background);
        assert_eq!(canvas.at(395, 40), ground);
        let row = |top: u32| (10..300).flat_map(move |x| (top..top + 22).map(move |y| (x, y)));
        let ink = |top: u32| {
            row(top)
                .filter(|(x, y)| canvas.at(*x, *y) != ground)
                .count()
        };
        assert!(
            ink(13) > 30 && ink(35) > 30 && ink(57) > 30,
            "three lines of text"
        );
    }

    #[test]
    fn a_long_list_of_problems_is_summarised() {
        let mut text = Text::new();
        let few: Vec<String> = (0..6).map(|n| format!("problem {n}")).collect();
        let many: Vec<String> = (0..40).map(|n| format!("problem {n}")).collect();
        let exactly = notice(
            (&mut text, &english()),
            &Theme::default(),
            &few,
            400,
            Scale::ONE,
        );
        let capped = notice(
            (&mut text, &english()),
            &Theme::default(),
            &many,
            400,
            Scale::ONE,
        );
        assert_eq!(exactly.height(), 7 * 22 + 26, "a heading and six problems");
        assert_eq!(
            capped.height(),
            8 * 22 + 26,
            "the same, and a line counting the rest"
        );
    }

    const METRICS: FrameMetrics = FrameMetrics {
        side: Side::Left,
        border: 1,
        titlebar: 28,
        buttons: [0; 3],
    };

    fn frame(tabs: usize) -> Decoration {
        let outer = Rect::new(Point::new(300, 200), Size::new(400, 300));
        Decoration::new(outer, METRICS, tabs)
    }

    #[test]
    fn a_titlebar_spans_the_frame_with_an_outline_and_rounded_corners() {
        let theme = solid();
        let mut text = Text::new();
        let canvas = titlebar(
            &mut text,
            &theme,
            &frame(1),
            &["Terminal"],
            0,
            true,
            Scale::ONE,
        );

        assert_eq!((canvas.width(), canvas.height()), (400, 28));
        assert_eq!(canvas.at(0, 0), 0, "rounded");
        assert_eq!(
            canvas.at(200, 0),
            argb(palette(&theme).focused.border),
            "outline along the top"
        );
        assert_eq!(
            canvas.at(0, 20),
            argb(palette(&theme).focused.border),
            "and down the side"
        );
        assert_eq!(canvas.at(399, 20), argb(palette(&theme).focused.border));
        assert_eq!(canvas.at(300, 14), argb(palette(&theme).focused.titlebar));
        assert_eq!(
            canvas.at(300, 27),
            argb(palette(&theme).focused.titlebar),
            "no underline"
        );
        let background = argb(palette(&theme).focused.titlebar);
        assert!(inked(&canvas, 150..250, background) > 20, "the title");
        assert_eq!(lettered(&canvas, 10..120, background), 0, "in the middle");
    }

    #[test]
    fn a_title_alone_stands_in_the_middle_of_what_is_as_far_from_each_end_as_the_buttons_reach() {
        let theme = solid();
        let mut text = Text::new();
        let background = argb(palette(&theme).focused.titlebar);
        let mut titled = |title: &str| {
            let canvas = titlebar(
                &mut text,
                &theme,
                &buttoned(),
                &[title],
                0,
                true,
                Scale::ONE,
            );
            let inked = |x: &u32| lettered(&canvas, *x..*x + 1, background) > 0;
            // Beyond the buttons, which reach 80 in, and short of the
            // rounded corner at the right.
            let first = (80..386).find(inked).unwrap_or_default();
            let last = (80..386).rev().find(inked).unwrap_or_default();
            (first, last)
        };
        let (first, last) = titled("Terminal");
        assert!(
            (197..=203).contains(&u32::midpoint(first, last)),
            "{first} to {last}"
        );
        // One too long for it is cut short as far from the right as the
        // buttons and the title's own room are from the left.
        let (first, last) = titled(&"A title that goes on and on ".repeat(8));
        assert!((92..100).contains(&first), "{first}");
        assert!((290..308).contains(&last), "{last}");
    }

    #[test]
    fn the_built_in_titlebar_is_glass_within_its_hairline() {
        let theme = Theme::default();
        let mut text = Text::new();
        let tall = FrameMetrics {
            titlebar: 48,
            ..METRICS
        };
        let outer = Rect::new(Point::new(300, 200), Size::new(400, 300));
        let frame = Decoration::new(outer, tall, 1);
        let alpha = |canvas: &Canvas, x| canvas.at(x, 40) >> 24;
        // A window's glass: 93% of it with focus, 91% without (ADR 138).
        for (focused, tint) in [(true, 237), (false, 232)] {
            let canvas = titlebar(&mut text, &theme, &frame, &[""], 0, focused, Scale::ONE);
            assert_eq!(canvas.height(), 48);
            for x in [1, 200, 398] {
                assert_eq!(alpha(&canvas, x), tint, "{focused}: at {x}");
            }
            assert_eq!(alpha(&canvas, 0), 20, "the hairline down its side");
        }
    }

    #[test]
    fn an_unfocused_titlebar_uses_the_unfocused_colours() {
        let theme = solid();
        let mut text = Text::new();
        let canvas = titlebar(
            &mut text,
            &theme,
            &frame(1),
            &["Terminal"],
            0,
            false,
            Scale::ONE,
        );
        assert_eq!(canvas.at(200, 0), argb(palette(&theme).unfocused.border));
        assert_eq!(canvas.at(300, 14), argb(palette(&theme).unfocused.titlebar));
    }

    #[test]
    fn a_titlebar_that_can_be_seen_through_is_so_within_its_outline() {
        let theme = "window { border-width: 1px; }\n\
                     window:focus-within > titlebar { background: rgba(255, 255, 255, 0.5); }";
        let theme = Theme::parse(theme).unwrap();
        let mut text = Text::new();
        let canvas = titlebar(
            &mut text,
            &theme,
            &frame(1),
            &["Terminal"],
            0,
            true,
            Scale::ONE,
        );
        let border = argb(palette(&theme).focused.border);
        assert_eq!(canvas.at(200, 0), border, "the outline along the top");
        assert_eq!(canvas.at(0, 20), border, "and down the side");
        assert_eq!(
            canvas.at(300, 14),
            0x8080_8080,
            "white at half, and nothing under it"
        );
    }

    /// The colours the built-in theme gives the buttons of a frame with
    /// focus, from the left: close, minimize, maximize; and the one it
    /// gives them all without.
    const BUTTON_COLORS: [u32; 3] = [0xfff8_616d, 0xfffd_e047, 0xffa3_e635];
    const BUTTON_PLAIN: u32 = 0xff2b_3a6b;

    /// The middle of each button, from the left, under the built-in
    /// theme: sixteen across with room around them, the outermost further
    /// in from the edge than the others are from each other.
    const BUTTON_MIDDLES: [u32; 3] = [20, 44, 68];

    /// A frame with room for the buttons the built-in theme has, and as
    /// tall a titlebar.
    fn buttoned() -> Decoration {
        let outer = Rect::new(Point::new(300, 200), Size::new(400, 300));
        let metrics = FrameMetrics {
            titlebar: 48,
            buttons: [32, 24, 24],
            ..METRICS
        };
        Decoration::new(outer, metrics, 1)
    }

    #[test]
    fn a_titlebar_has_three_round_buttons_at_its_left_coloured_when_it_has_focus() {
        let theme = solid();
        let mut text = Text::new();
        let frame = buttoned();
        let focused = titlebar(&mut text, &theme, &frame, &["Title"], 0, true, Scale::ONE);
        let other = titlebar(&mut text, &theme, &frame, &["Title"], 0, false, Scale::ONE);
        for (middle, color) in BUTTON_MIDDLES.into_iter().zip(BUTTON_COLORS) {
            assert_eq!(focused.at(middle, 24), color);
            assert_eq!(
                other.at(middle, 24),
                BUTTON_PLAIN,
                "all alike without focus"
            );
            // Round, and sixteen across: its corner is the titlebar's.
            assert_eq!(focused.at(middle - 7, 24), color);
            assert_ne!(focused.at(middle - 8, 16), color);
            assert_ne!(focused.at(middle + 9, 24), color);
        }
        // The titlebar shows between them, and no title is written there.
        let background = argb(palette(&theme).focused.titlebar);
        for between in [32, 56] {
            assert_eq!(focused.at(between, 24), background);
        }
    }

    #[test]
    fn the_buttons_say_what_they_do_while_the_pointer_is_on_any_of_them() {
        let theme = solid();
        let mut text = Text::new();
        let hovered = States::NONE.with(State::Hovered);
        // The sign, as the built-in theme has it with the pointer among
        // the three.
        let ink = argb(
            theme
                .style_in(Part::ButtonClose, States::NONE, hovered)
                .color,
        );
        let mut hovering = |button: Option<Button>, focused: bool| {
            let looks = Looks::of_in(
                Vec::new(),
                &theme,
                &mut Motion::new(),
                0,
                0..1,
                (0, button),
                (focused, false),
            );
            let tools = (&mut text, &mut WindowIcons::default());
            let titles = (["Title"].as_slice(), [].as_slice());
            super::titlebar(tools, &theme, &buttoned(), titles, &looks, Scale::ONE)
        };
        let count = |canvas: &Canvas, middle: u32| {
            let around = (middle - 8..middle + 8).flat_map(|x| (16..32).map(move |y| (x, y)));
            around.filter(|(x, y)| canvas.at(*x, *y) == ink).count()
        };
        let plain = hovering(None, true);
        for middle in BUTTON_MIDDLES {
            assert_eq!(count(&plain, middle), 0, "nothing until it is pointed at");
        }

        // A cross from corner to corner, a bar, and a plus: on all three,
        // whichever the pointer is on, each drawn smooth, so told by where
        // it is unlike its button rather than by whole pixels of its ink.
        let marked = |canvas: &Canvas, (x, y): (u32, u32), under: u32| canvas.at(x, y) != under;
        let colours = BUTTON_COLORS;
        for button in Button::ALL {
            let over = hovering(Some(button), true);
            let inked = |middle: u32, under: u32| {
                let around = (middle - 6..middle + 6).flat_map(|x| (18..30).map(move |y| (x, y)));
                around.filter(|at| marked(&over, *at, under)).count()
            };
            for (middle, under) in BUTTON_MIDDLES.into_iter().zip(colours) {
                assert!(inked(middle, under) > 8, "{button:?}: a sign at {middle}");
            }
            // The cross reaches its corners, where the bar does not.
            assert!(marked(&over, (17, 21), colours[0]), "the cross's corner");
            assert!(marked(&over, (22, 21), colours[0]), "and its other");
            assert!(!marked(&over, (41, 21), colours[1]), "no corner to the bar");
            assert!(marked(&over, (68, 21), colours[2]), "the plus upright");
        }

        // With the pointer among them the buttons have their colours
        // whether or not their frame has focus.
        let unfocused = hovering(Some(Button::Close), false);
        for (middle, color) in BUTTON_MIDDLES.into_iter().zip(BUTTON_COLORS) {
            assert_eq!(unfocused.at(middle - 6, 24), color);
        }
    }

    #[test]
    fn a_theme_can_do_without_a_button_and_the_title_takes_its_room() {
        let theme = "window > titlebar > controls > button.close, window > titlebar > controls > button.maximize, window > titlebar > controls > button.minimize { min-width: 0; }\n\
                     window:focus-within > titlebar { background: var(--surface); }";
        let theme = Theme::parse(theme).unwrap();
        let mut text = Text::new();
        let canvas = titlebar(
            &mut text,
            &theme,
            &frame(1),
            &["Title"],
            0,
            true,
            Scale::ONE,
        );
        for (middle, color) in BUTTON_MIDDLES.into_iter().zip(BUTTON_COLORS) {
            assert_ne!(canvas.at(middle, 14), color);
        }
        let background = argb(palette(&theme).focused.titlebar);
        assert!(
            inked(&canvas, 150..250, background) > 10,
            "the title is there"
        );
    }

    #[test]
    fn a_title_alone_that_wants_attention_has_a_bell_before_it_and_both_stand_in_the_middle() {
        let background = argb(palette(&solid()).focused.titlebar);
        let ends = |wants: bool| {
            let canvas = wanting(&buttoned(), &["Terminal"], &[wants]);
            let inked = |x: &u32| lettered(&canvas, *x..*x + 1, background) > 0;
            // Beyond the buttons, which reach 80 in, and short of the
            // rounded corner at the right.
            let first = (80..386).find(inked).unwrap_or_default();
            let last = (80..386).rev().find(inked).unwrap_or_default();
            (first, last)
        };
        let (first, last) = ends(false);
        let (bell, end) = ends(true);
        // The two stand in the middle together: the bell before where the
        // title began by half of itself and the room after it, and the
        // title on as far past where it ended.
        assert!(
            bell + SIGN / 2 < first,
            "a bell from {bell}, before {first}"
        );
        assert!(end > last + SIGN / 2, "the title, on to {end} from {last}");
        assert!(
            (195..=205).contains(&u32::midpoint(bell, end)),
            "{bell} to {end}"
        );
    }

    #[test]
    fn a_tab_that_wants_attention_has_a_bell_before_its_title_and_the_others_do_not() {
        let background = argb(palette(&solid()).focused.titlebar);
        let titles = ["one", "two"];
        // Tab 0 covers columns 0..200, tab 1 covers 200..400; their words
        // above the line that marks the shown one, and short of the
        // rounded corner at the right.
        let ink = |canvas: &Canvas, columns: std::ops::Range<u32>| {
            let place = (4..24).flat_map(|y| columns.clone().map(move |x| (x, y)));
            let inked: Vec<u32> = place
                .filter(|&(x, y)| canvas.at(x, y) != background)
                .map(|(x, _)| x)
                .collect();
            let first = inked.iter().min().copied().unwrap_or_default();
            (first, inked.iter().max().copied().unwrap_or_default())
        };
        let plain = wanting(&frame(2), &titles, &[false, false]);
        let rung = wanting(&frame(2), &titles, &[false, true]);
        assert_eq!(
            ink(&rung, 2..198),
            ink(&plain, 2..198),
            "the first as it was"
        );
        let (start, last) = ink(&plain, 202..380);
        let (bell, end) = ink(&rung, 202..380);
        assert!(start > 202 && bell > 202, "both written: {start}, {bell}");
        assert!(bell <= start + 2, "the bell where the title began: {bell}");
        assert!(end >= last + SIGN, "the title after it: {end} from {last}");
    }

    #[test]
    fn a_tab_too_narrow_for_a_bell_has_none_to_reach_beyond_it() {
        // Forty tabs of 10 each, narrower than the bell.
        let titles = ["a"; 40];
        let plain = wanting(&frame(40), &titles, &[false; 40]);
        let rung = wanting(&frame(40), &titles, &[true; 40]);
        let all = |canvas: &Canvas| {
            let place = (0..canvas.height()).flat_map(|y| (0..400).map(move |x| (x, y)));
            place.map(|(x, y)| canvas.at(x, y)).collect::<Vec<u32>>()
        };
        assert!(all(&rung) == all(&plain), "no bell drawn");
    }

    #[test]
    fn tabs_are_separated_and_the_shown_one_is_marked() {
        let theme = solid();
        let colors = palette(&theme);
        let mut text = Text::new();
        let titles = ["one", "two"];
        let focused = titlebar(&mut text, &theme, &frame(2), &titles, 1, true, Scale::ONE);

        // Tab 0 covers columns 0..200, tab 1 covers 200..400.
        assert_eq!(
            focused.at(150, 14),
            argb(colors.focused.titlebar),
            "a tab has no ground of its own, shown or hidden"
        );
        assert_eq!(focused.at(350, 14), argb(colors.focused.titlebar));
        assert_eq!(
            focused.at(200, 14),
            argb(colors.line),
            "a line separates the tabs"
        );
        assert_eq!(
            focused.at(350, 27),
            argb(colors.accent),
            "the shown tab is underlined"
        );
        assert_eq!(focused.at(150, 27), argb(colors.focused.titlebar));

        let unfocused = titlebar(&mut text, &theme, &frame(2), &titles, 0, false, Scale::ONE);
        // Without focus, in dim text's colour, which is seen on the
        // titlebar, where the line's would not be (finding 11 of the review
        // of 26 November 2026).
        let shown = States::NONE.with(State::Active);
        let dim = theme.style(Part::Tab, shown).border.bottom.color;
        assert_ne!(dim, colors.line);
        assert_eq!(
            unfocused.at(150, 27),
            argb(dim),
            "marked without the accent"
        );
        assert_eq!(unfocused.at(350, 27), argb(colors.unfocused.titlebar));
    }

    #[test]
    fn what_is_in_a_titlebar_is_drawn_in_its_window_s_states() {
        let theme = Theme::parse(
            "window:fullscreen > titlebar > tab { color: #ff0000; font-size: 18pt; }\n\
             window:fullscreen button.close { background: #00ff00; }",
        )
        .unwrap();
        let looks = |fullscreen| {
            Looks::of_in(
                Vec::new(),
                &theme,
                &mut Motion::new(),
                0,
                0..1,
                (0, None),
                (true, fullscreen),
            )
        };
        let red = Color::rgb(0xff, 0, 0);
        let green = Color::rgb(0, 0xff, 0);
        let (tiled, floating) = (looks(true), looks(false));
        assert_eq!(tiled.tabs[0].color, red);
        assert_eq!(tiled.buttons[0].background, green);
        assert_ne!(floating.tabs[0].color, red);
        assert_ne!(floating.buttons[0].background, green);
        // Its title written in the font it has then, larger.
        let mut text = Text::new();
        let mut drawn = |looks: &Looks| {
            let tools = (&mut text, &mut WindowIcons::default());
            let titles = (["Title"].as_slice(), [].as_slice());
            super::titlebar(tools, &theme, &frame(1), titles, looks, Scale::ONE)
        };
        let tall = |canvas: &Canvas| {
            let inked = |y: u32| (0..400).any(|x| canvas.at(x, y) >> 16 & 0xff > 0xc0);
            (0..28).filter(|y| inked(*y)).count()
        };
        let mut floating = floating;
        floating.tabs[0].color = red;
        assert!(tall(&drawn(&tiled)) > tall(&drawn(&floating)));
    }

    #[test]
    fn the_overview_s_close_button_takes_its_look_from_its_element() {
        let theme = Theme::parse(
            "overview > thumbnail > button.close { border: 2px solid #ff0000; \
             background: #0000ff; color: #00ff00; }",
        )
        .unwrap();
        let canvas = overview_close(&theme, States::NONE, Scale::ONE);
        let middle = OVERVIEW_CLOSE / 2;
        // Its ring at its edge, its ground inside it, its cross across the
        // middle.
        assert_eq!(canvas.at(middle, 0), 0xffff_0000, "the ring");
        assert_eq!(canvas.at(middle, 3), 0xff00_00ff, "the ground");
        assert_eq!(canvas.at(middle, middle), 0xff00_ff00, "the cross");
    }

    #[test]
    fn the_overview_s_close_button_is_drawn_as_the_window_it_is_on_is_picked() {
        let theme =
            Theme::parse("overview > thumbnail:checked > button.close { background: #0000ff; }")
                .unwrap();
        let ground = |states| overview_close(&theme, states, Scale::ONE).at(OVERVIEW_CLOSE / 2, 3);
        assert_eq!(ground(States::NONE.with(State::Active)), 0xff00_00ff);
        assert_ne!(ground(States::NONE), 0xff00_00ff);
    }
}
