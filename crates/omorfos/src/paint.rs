//! Drawing the compositor's own pixels: titlebars, menus, the notice,
//! "About", and what the switcher and the overview show round their
//! pictures.
//!
//! Everything is drawn on the CPU into a [`Canvas`], which is then uploaded
//! as a texture. That keeps drawing independent of the renderer, so the same
//! code runs on a GPU and in tests, and it only happens when what is drawn
//! changes, not every frame.

use omorfos_config::{Color, Edges, Font, KeyNames, Line, Part, State, States, Style, Theme};
use omorfos_core::{Button, Decoration, Item, Keycap, Mark, Menu, Panel, Side, SwitcherLayout};
use omorfos_i18n::{Value, Words};
use omorfos_ui::{Area, Image, inset};
pub(crate) use omorfos_ui::{Canvas, Motion, Text};

use crate::Scale;
use crate::bridge::{self, button_part};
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
    /// The states of a frame's tab.
    fn tab_states(focused: bool, active: bool) -> States {
        let states = States::NONE.when(State::Focused, focused);
        states.when(State::Active, active)
    }

    /// How the frame showing the window numbered `shown` looks, with a tab
    /// for each of the windows numbered `tabs`, of which `active` is the
    /// one being shown, and the pointer over the button `hovered`, if over
    /// any: that button is `:hover`, and so are the window controls all
    /// three are in, by which the built-in theme has each say what it does
    /// once the pointer is among them (ADR 97). Whatever has just
    /// changed state is as far on its way as
    /// `motion` has it. The frame and its titlebar are `:fullscreen` if
    /// it fills the screen or a part of it. The tabs' looks are worked out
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
            let own = states.when(State::Hovered, hovered == Some(button));
            motion.style_in(theme, button_part(button), shown, (own, controls))
        });
        let tabs = tabs.enumerate().map(|(index, window)| {
            let states = Self::tab_states(focused, index == active);
            motion.style(theme, Part::Tab, window, states)
        });
        room.clear();
        room.extend(tabs);
        Self {
            focused,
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
/// `titles` are the tabs' titles in order, and `looks` is how the frame
/// and each of them looks.
pub(crate) fn titlebar(
    text: &mut Text,
    theme: &Theme,
    decoration: &Decoration,
    titles: &[&str],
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
        let area = inset((left, 0, share.size.width, share.size.height), margin);
        canvas.draw_box(area, style);
        sign(&mut canvas, button, area, style.color);
    }

    let tabbed = titles.len() > 1;
    for (index, (title, style)) in titles.iter().zip(&looks.tabs).enumerate() {
        let tab = decoration.tab(index);
        let left = tab.origin.x - bar.origin.x;
        let tab_states = Looks::tab_states(looks.focused, index == looks.active);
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
        if tabbed {
            canvas.draw_box(area, &style);
            let within = inset(area, style.inset());
            text.draw(&mut canvas, title, within, style.color, font);
        } else {
            // A title alone stands in the middle of its titlebar: of what
            // the buttons leave of it, less as much again at the other end,
            // whichever end they stand at.
            let buttons = bar.size.width.saturating_sub(tab.size.width);
            let clear = tab.size.width.saturating_sub(buttons);
            let room = (buttons.cast_signed(), edge, clear, inner_height);
            let within = inset(room, style.inset());
            text.draw_centered(&mut canvas, title, within, style.color, font);
        }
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

    let rows = panel.items().iter().zip(menu.rows(panel)).zip(looks);
    for (index, ((item, row), style)) in rows.enumerate() {
        let top = row.origin.y - bounds.origin.y;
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
        let on = matches!(mark, Mark::Toggle(_, true));
        let sign = theme.style(Part::MenuSign, states.when(State::Active, on));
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
        // The keys that do the same stand at the end of the row, each sign
        // or word a little apart, and the label has what room is left
        // before them.
        let keys: &[Keycap] = match item {
            Item::Entry { keys, .. } => keys,
            _ => &[],
        };
        let written = theme.style(Part::MenuKeys, states);
        let keys_font = theme.font(Part::MenuKeys, states);
        let room = room.saturating_sub(used + arrow);
        let keys_wide = keys_width(text, keys, keys_font);
        let apart = if keys_wide > 0 { KEYS_APART } else { 0 };
        text.draw(
            &mut canvas,
            label,
            (left, top, room.saturating_sub(keys_wide + apart), tall),
            style.color,
            font,
        );
        let at = left.saturating_add_unsigned(room.saturating_sub(keys_wide));
        let looks = (written.color, keys_font, scale);
        draw_keys(&mut canvas, (text, icons), keys, (at, top, tall), looks);
        if arrow > 0 {
            let left = left.saturating_add_unsigned(room);
            let area = (left, top, ARROW, tall);
            text.draw(&mut canvas, "\u{203a}", area, style.color, font);
        }
    }
    canvas
}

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

/// The height of one line of the problem notice, in pixels.
const NOTICE_ROW: u32 = 22;

/// How far the keys at the end of a row of a menu are from its label, at
/// least; how large the sign of a key is among them; and the room between
/// each sign or word of them and the next, which stands for the `+`.
const KEYS_APART: u32 = 16;
const KEYCAP: u32 = 14;
const KEYS_BETWEEN: u32 = 4;

/// The room above and below a key's sign, or its words, in its box on the
/// card of the keys that matter.
const CAP_ROOM: u32 = 4;

/// The room between the keys of a row of the card of the keys that matter
/// and the next row's, so that the keys of one row stand apart from the
/// next's.
const CAPS_APART: u32 = 6;

/// How tall a row of the card of the keys that matter is: a key's box and
/// the room between it and the next; or a line of "About", if that is
/// taller.
fn keys_row(theme: &Theme) -> u32 {
    let key = theme.style(Part::AboutKey, States::NONE);
    let font = theme.font(Part::AboutKey, States::NONE);
    (cap_tall(&key, font) + CAPS_APART).max(about_row(theme))
}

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
    let rows = u32::try_from(lines.len()).unwrap_or(u32::MAX);
    let height = rows.saturating_mul(NOTICE_ROW);
    let height = height.saturating_add(style.inset().down());
    let whole = (0, 0, width, height);
    let mut canvas = Canvas::scaled(width, height, scale);
    canvas.draw_box(whole, &style);
    let (left, mut top, room, _) = inset(whole, style.inset());
    for (index, line) in lines.into_iter().enumerate() {
        // The first line is the heading.
        let part = if index == 0 {
            Part::NoticeHeading
        } else {
            Part::Notice
        };
        let ink = theme.style(part, States::NONE).color;
        let font = theme.font(part, States::NONE);
        text.draw(&mut canvas, line, (left, top, room, NOTICE_ROW), ink, font);
        top += NOTICE_ROW.cast_signed();
    }
    canvas
}

/// How tall a line of "About" is at least, in units of layout.
const ABOUT_ROW: u32 = 20;

/// How tall a line of "About" is under `theme`, in units of layout: the
/// least, or a line of the largest of its fonts where that is taller, so
/// that larger text makes the card taller rather than being cut (ADR 123).
pub(crate) fn about_row(theme: &Theme) -> u32 {
    about_line(theme).max(ABOUT_ROW)
}

/// How short the bar that says where in a list one is may be, in units of
/// layout, however long the list.
const SCROLLBAR_LEAST: u32 = 16;

/// Where down a window `window` tall over a list `list` long, scrolled
/// `scrolled` units down, the bar that says where in it one is stands, and
/// how tall it is: as much of the window as is shown of the list, never
/// shorter than [`SCROLLBAR_LEAST`] nor longer than the window, from its
/// top as far as the list is scrolled from its own; none where all of the
/// list is shown (ADR 123).
pub(crate) fn scrollbar(scrolled: f64, list: u32, window: u32) -> Option<(u32, u32)> {
    let hidden = list.checked_sub(window).filter(|hidden| *hidden > 0)?;
    let shown = u64::from(window) * u64::from(window) / u64::from(list);
    let tall = u32::try_from(shown)
        .unwrap_or(window)
        .max(SCROLLBAR_LEAST)
        .min(window);
    Some((scrollbar_down(scrolled, hidden, window - tall), tall))
}

/// How far down its window the bar over a list `hidden` units longer than
/// the window, scrolled `scrolled` units down, stands, `room` being how
/// much further down than its top the bar may go: as far as the list is
/// scrolled from its own top.
pub(crate) fn scrollbar_down(scrolled: f64, hidden: u32, room: u32) -> u32 {
    let share = (scrolled / f64::from(hidden.max(1))).clamp(0.0, 1.0);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a share of the room in the window, from 0 to all of it"
    )]
    let down = (share * f64::from(room)).round() as u32;
    down
}

/// How much of the shade at each edge of a list `hidden` units longer than
/// its window, scrolled `scrolled` units down, is shown, from 0 to 1: at its
/// top as far as it is scrolled, at its foot as far as there is yet to
/// scroll, each whole from `depth` on, and none where the shade has no
/// depth (ADR 123).
pub(crate) fn shade_share(scrolled: f64, hidden: f64, depth: f64) -> (f32, f32) {
    let share = |far: f64| {
        let share = if depth > 0.0 {
            (far / depth).clamp(0.0, 1.0)
        } else {
            0.0
        };
        #[expect(clippy::cast_possible_truncation, reason = "a share from 0 to 1")]
        let share = share as f32;
        share
    };
    (share(scrolled), share(hidden - scrolled))
}

/// How tall "About"'s own head is: its mark, the room under it, and its
/// two lines under that (ADR 123).
fn about_head_tall(theme: &Theme) -> u32 {
    ABOUT_MARK + UNDER_MARK + 2 * about_row(theme)
}

/// The room between "About"'s mark and the lines under it, and between
/// its name and its version beside it.
const UNDER_MARK: u32 = 8;

/// How tall a line of the largest of "About"'s fonts is, or its version's
/// pill, as tall as the line of its own font and its padding.
fn about_line(theme: &Theme) -> u32 {
    let pill = theme.font(Part::AboutVersion, States::NONE).line();
    let pill = theme.tall(Part::AboutVersion, States::NONE, pill);
    [Part::About, Part::AboutHeading, Part::AboutDetail]
        .into_iter()
        .map(|part| theme.font(part, States::NONE).line())
        .fold(pill, u32::max)
}
/// How large the mark is at the top of "About", and the room between it
/// and the name beside it.
pub(crate) const ABOUT_MARK: u32 = 56;
/// The room after the mark, and after each list of what is someone else's.
const ABOUT_GAP: u32 = 12;
/// The room between a card's head and what it lists, and between that and
/// the line at its foot, outside the window that scrolls, so that what
/// scrolls never runs up against either (ADR 123).
const LIST_APART: u32 = 16;

/// What is at the top of "About"'s card, which does not scroll, in the
/// middle across (ADR 123): "About"'s own, the mark, under it the name
/// with `version` beside it, and under them the licence; or a heading
/// alone, as the keys that matter have (ADR 120); or "About"'s without
/// its mark, its two lines alone, where the screen is too short for the
/// mark and what it lists. `mark` is empty if it could not be drawn.
pub(crate) enum Head<'a> {
    About { mark: &'a [Image], version: &'a str },
    Titled(&'a str),
    Named(&'a str),
}

impl Head<'_> {
    /// How tall it is under `theme`, in units of layout: "About"'s as its
    /// mark and its two lines under it, or as those lines alone; the
    /// heading as its line.
    fn tall(&self, theme: &Theme) -> u32 {
        match self {
            Self::About { .. } => about_head_tall(theme),
            Self::Titled(_) => about_row(theme),
            Self::Named(_) => 2 * about_row(theme),
        }
    }

    /// It without "About"'s mark: its two lines alone.
    pub(crate) const fn without_mark(&self) -> Self {
        match *self {
            Self::About { version, .. } | Self::Named(version) => Self::Named(version),
            Self::Titled(heading) => Self::Titled(heading),
        }
    }
}

/// How tall "About"'s card is but for what it lists: its padding and
/// border, `head` with the room below it, and the line at its foot that
/// says how it is put away.
pub(crate) fn about_head(theme: &Theme, head: &Head<'_>) -> u32 {
    let style = theme.style(Part::About, States::NONE);
    style.inset().down() + head.tall(theme) + 2 * LIST_APART + about_foot_tall(theme)
}

/// A line of what "About" lists: what is first on it, in its part; then
/// what follows it, in its own, from `column` across where the line is
/// one of a table, or straight after where it is not; and how tall it is.
struct Row {
    first: (Part, String),
    then: (Part, String),
    column: Option<u32>,
    tall: u32,
    /// Where on it its words are written: how far down, and how tall.
    inside: (u32, u32),
    /// How much of the room across is kept at its right, for a button.
    kept: u32,
    /// Whether what follows what is first on it stands at its right, and
    /// whether a hairline is over it (ADR 123).
    right: bool,
    lined: bool,
}

impl Row {
    /// A line with `text` alone on it, in `part`.
    const fn alone(part: Part, text: String, tall: u32) -> Self {
        Self::of((part, text), (Part::About, String::new()), (None, tall))
    }

    /// A line with `first` on it, then `then` from `column` across, or
    /// straight after it, `tall` high and written all the way down it.
    const fn of(
        first: (Part, String),
        then: (Part, String),
        (column, tall): (Option<u32>, u32),
    ) -> Self {
        Self {
            first,
            then,
            column,
            tall,
            inside: (0, tall),
            kept: 0,
            right: false,
            lined: false,
        }
    }

    /// A row of what a card lists: `first` at its left, `then` at its right,
    /// a hairline over it, as tall as the theme's `dialog.about > item` at
    /// least, or `tall` where that is taller (ADR 123).
    fn item(theme: &Theme, (first, then): ((Part, String), (Part, String)), tall: u32) -> Self {
        let whole = theme.tall(Part::AboutItem, States::NONE, tall);
        // Its words in the middle of it, under its hairline.
        let down = (whole - tall).div_ceil(2);
        Self {
            right: true,
            lined: true,
            inside: (down, tall),
            ..Self::of(first, then, (None, whole))
        }
    }

    /// The heading over a section, `text`, as the theme's
    /// `heading.section` draws it: its line in its border and padding,
    /// with its margin round it, but for the margin above the `first`, so
    /// that it has more room above it than below (ADR 123).
    fn section(theme: &Theme, text: String, first: bool) -> Self {
        let style = theme.style(Part::AboutSection, States::NONE);
        let line = theme.font(Part::AboutSection, States::NONE).line();
        let boxed = theme.tall(Part::AboutSection, States::NONE, line);
        let above = if first { 0 } else { style.margin.top };
        let inset = style.inset();
        Self {
            inside: (above + inset.top, boxed.saturating_sub(inset.down())),
            ..Self::alone(
                Part::AboutSection,
                text,
                above + boxed + style.margin.bottom,
            )
        }
    }

    /// The first heading, `text`, `room` across, with a button `size`
    /// large at its right, on its line and a little apart from it, the
    /// line taller where the button is; and where the button goes.
    fn copied(theme: &Theme, text: String, (room, size): (u32, (u32, u32))) -> (Self, Area) {
        let heading = Self::section(theme, text, true);
        let (down, high) = heading.inside;
        let grown = size.1.saturating_sub(high);
        let (wide, tall) = size;
        let place = (
            room.saturating_sub(wide).cast_signed(),
            (down + (high + grown - tall) / 2).cast_signed(),
            wide,
            tall,
        );
        let row = Self {
            inside: (down, high + grown),
            tall: heading.tall + grown,
            kept: wide + ABOUT_GAP,
            ..heading
        };
        (row, place)
    }
}

/// The heading of a table of `CREDITS.md`, `heading`, as `words` says it:
/// known by its words joined by hyphens, as `built-in`, and as it is where
/// they have nothing for it.
fn credits_heading(words: &Words, heading: &str) -> String {
    let joined = heading.split(|letter: char| !letter.is_alphanumeric());
    let joined: Vec<String> = joined
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect();
    let given = [
        ("heading", Value::Words(&joined.join("-"))),
        ("original", Value::Words(heading)),
    ];
    words.say("credits", &given)
}

/// What "About" lists, `room` across and as tall as all of it is, on
/// nothing, to be shown on it through a window that scrolls: what the
/// computer is, `system`, in a table of each kind of thing and what there
/// is of it, under its heading, with room at the heading's right for the
/// button that copies it, `copy` large (ADR 123); then each list of
/// `credits` under its heading, each thing's name and its licence, and
/// under them whose it is. Says where on it that button goes, which is
/// drawn apart, as it changes.
pub(crate) fn about_list(
    (text, words): (&mut Text, &Words),
    theme: &Theme,
    (system, credits): (&omorfos_core::System, &[omorfos_core::Credits]),
    (room, copy, scale): (u32, (u32, u32), Scale),
) -> (Canvas, Area) {
    let (mut lines, copy) = computer_rows(words, theme, system, (room, copy));
    lines.extend(credit_rows(words, theme, credits));
    (listed(text, theme, lines, (room, scale)), copy)
}

/// What "About" lists, apart: what the computer is, `system`, `room`
/// across, to be shown still; and `credits`, `inside` across, to be shown
/// in a box of their own that scrolls (ADR 123). Says where on the first
/// the button that copies goes.
pub(crate) fn about_apart(
    (text, words): (&mut Text, &Words),
    theme: &Theme,
    (system, credits): (&omorfos_core::System, &[omorfos_core::Credits]),
    ((room, inside), copy, scale): ((u32, u32), (u32, u32), Scale),
) -> (Canvas, Canvas, Area) {
    let (lines, copy) = computer_rows(words, theme, system, (room, copy));
    let still = listed(text, theme, lines, (room, scale));
    let lines = credit_rows(words, theme, credits);
    (still, listed(text, theme, lines, (inside, scale)), copy)
}

/// The rows of what the computer is, `system`, under its heading, with
/// room at the heading's right for the button that copies it, `copy` large;
/// and where that button goes.
fn computer_rows(
    words: &Words,
    theme: &Theme,
    system: &omorfos_core::System,
    (room, copy): (u32, (u32, u32)),
) -> (Vec<Row>, Area) {
    let mut lines: Vec<Row> = Vec::new();
    let named: Vec<String> = system
        .things
        .iter()
        .map(|(name, _)| words.say("thing", &[("kind", Value::Words(name))]))
        .collect();
    let row = about_row(theme);
    let heading = words.say("this-computer", &[]);
    let (heading, copy) = Row::copied(theme, heading, (room, copy));
    lines.push(heading);
    // A row for each kind of thing, what there is of it on one line at
    // its right, in a font of fixed width (ADR 123).
    let value = theme.font(Part::AboutValue, States::NONE).line();
    for ((_, things), name) in system.things.iter().zip(&named) {
        let (kind, things) = (
            (Part::AboutDetail, name.clone()),
            (Part::AboutValue, things.join(" \u{b7} ")),
        );
        lines.push(Row::item(theme, (kind, things), row.max(value)));
    }
    (lines, copy)
}

/// The rows of each list of `credits` under its heading, set apart from the
/// one before by its heading's margin: each thing's name and its licence,
/// and under them whose it is.
fn credit_rows(words: &Words, theme: &Theme, credits: &[omorfos_core::Credits]) -> Vec<Row> {
    let row = about_row(theme);
    let mut lines: Vec<Row> = Vec::new();
    for section in credits {
        let heading = credits_heading(words, &section.heading);
        lines.push(Row::section(theme, heading, false));
        for credit in &section.credits {
            // Its licence at its right, and whose it is under it (ADR 123).
            let (what, licence) = (
                (Part::About, credit.what.clone()),
                (Part::AboutDetail, credit.licence.clone()),
            );
            lines.push(Row {
                right: true,
                ..Row::of(what, licence, (None, row))
            });
            let by = credit.by.clone();
            lines.push(Row::alone(Part::AboutDetail, by, row));
        }
    }
    lines
}

/// A group of the keys that matter, as [`omorfos_config::matter::bound`]
/// lists them: its heading, and each key with what it does.
pub(crate) type Listed = (omorfos_config::matter::Group, Vec<(String, &'static str)>);

/// Paints the keys that matter, `groups` of them as
/// [`omorfos_config::matter::bound`] lists them, `room` across: each group
/// under its heading, and each key drawn as a key, in a box of the theme's
/// `dialog.about > kbd`, by its sign or its name as `naming` has it
/// (#249, #272), before what it does.
pub(crate) fn keys_list(
    (text, words, icons): (&mut Text, &Words, &mut WindowIcons),
    theme: &Theme,
    (groups, naming): (&[Listed], &bridge::KeyWords),
    (room, scale): (u32, Scale),
) -> Canvas {
    let key = theme.style(Part::AboutKey, States::NONE);
    let font = theme.font(Part::AboutKey, States::NONE);
    let caps = |keys: &str| bridge::written_caps(keys, naming);
    let keys_tall = keys_row(theme);
    let mut lines = Vec::new();
    let mut keyed = Vec::new();
    let mut at = 0;
    for (index, (group, rows)) in groups.iter().enumerate() {
        // Each group set apart from the one before by its heading's margin.
        let heading = Row::section(theme, words.say(group.message(), &[]), index == 0);
        at += heading.tall.cast_signed();
        lines.push(heading);
        // What each key does at the left, its keys at the right, a line
        // over each (ADR 123).
        for (keys, does) in rows {
            let caps = caps(keys);
            let wide = caps_width(text, &caps, (&key, font));
            let does = (Part::About, words.say(does, &[]));
            let row = Row::item(theme, (does, (Part::About, String::new())), keys_tall);
            let tall = row.tall;
            keyed.push((at, tall, caps));
            lines.push(Row {
                kept: wide + ABOUT_GAP,
                ..row
            });
            at += tall.cast_signed();
        }
    }
    let mut canvas = listed(text, theme, lines, (room, scale));
    for (top, tall, caps) in keyed {
        let wide = caps_width(text, &caps, (&key, font));
        let place = (room.saturating_sub(wide).cast_signed(), top, tall);
        draw_caps(
            &mut canvas,
            (text, icons),
            &caps,
            place,
            (&key, font, scale),
        );
    }
    canvas
}

/// How tall a key drawn as a key is: its sign with room over and under
/// it, or a line of its words in `font` if that is taller, in its box.
fn cap_tall(key: &Style, font: &Font) -> u32 {
    (KEYCAP + CAP_ROOM).max(font.line()) + key.inset().down()
}

/// How wide `caps` are drawn as keys, each in a box of `key` but for the
/// room between chords, in `font`.
fn caps_width(text: &mut Text, caps: &[Keycap], (key, font): (&Style, &Font)) -> u32 {
    let widths = caps.iter().map(|cap| cap_width(text, cap, (key, font)));
    let count = u32::try_from(caps.len()).unwrap_or(u32::MAX);
    widths.sum::<u32>() + KEYS_BETWEEN * count.saturating_sub(1)
}

/// How wide `cap` is drawn as a key: its sign or its words in its box; the
/// room between chords, which is blank, as wide as it is written.
fn cap_width(text: &mut Text, cap: &Keycap, (key, font): (&Style, &Font)) -> u32 {
    match cap {
        Keycap::Sign(_) => KEYCAP + key.inset().across(),
        Keycap::Text(said) if said.trim().is_empty() => text.measure(said, font),
        Keycap::Text(said) => text.measure(said, font) + key.inset().across(),
    }
}

/// Draws `caps` as keys on `canvas` from `left`, in the middle of a row
/// `tall` from `top`: each in a box of `key`, its sign or its words inside
/// in its colour and `font`.
fn draw_caps(
    canvas: &mut Canvas,
    (text, icons): (&mut Text, &mut WindowIcons),
    caps: &[Keycap],
    (left, top, tall): (i32, i32, u32),
    (key, font, scale): (&Style, &Font, Scale),
) {
    let high = cap_tall(key, font);
    let down = top.saturating_add_unsigned(tall.saturating_sub(high) / 2);
    let mut at = left;
    for cap in caps {
        let wide = cap_width(text, cap, (key, font));
        let boxed = (at, down, wide, high);
        let (left, inner, across, _) = inset(boxed, key.inset());
        match cap {
            Keycap::Text(said) if said.trim().is_empty() => {}
            Keycap::Sign(sign) => {
                canvas.draw_box(boxed, key);
                let pixels = icon_pixels(KEYCAP, scale);
                let drawn = icons.mark(&Mark::Sign(*sign), pixels, key.color);
                let room = high - key.inset().down();
                let middle = inner.saturating_add_unsigned((room - KEYCAP) / 2);
                let place = (left, middle, KEYCAP, KEYCAP);
                let _ = drawn.inspect(|image| canvas.draw_image(place, image));
            }
            Keycap::Text(said) => {
                canvas.draw_box(boxed, key);
                let line = (left, inner, across, high - key.inset().down());
                text.draw(canvas, said, line, key.color, font);
            }
        }
        at = at.saturating_add_unsigned(wide + KEYS_BETWEEN);
    }
}

/// Draws `lines`, one under the other, `room` across.
fn listed(text: &mut Text, theme: &Theme, lines: Vec<Row>, (room, scale): (u32, Scale)) -> Canvas {
    let height: u32 = lines.iter().map(|line| line.tall).sum();
    let mut canvas = Canvas::scaled(room, height, scale);
    let looks = |part| {
        (
            theme.style(part, States::NONE).color,
            theme.font(part, States::NONE),
        )
    };
    let hairline = theme.style(Part::AboutItem, States::NONE);
    let mut at = 0;
    for line in lines {
        let ((part, first), (then_part, then)) = (line.first, line.then);
        let (down, high) = line.inside;
        let top = at + down.cast_signed();
        if line.lined {
            let edge = Style {
                background: Color::rgba(0, 0, 0, 0),
                ..hairline
            };
            canvas.draw_box((0, at, room, line.tall), &edge);
        }
        let (ink, font) = looks(part);
        let (then_ink, then_font) = looks(then_part);
        let open = room.saturating_sub(line.kept);
        let natural = text.measure(&first, font);
        let (wide, after) = if line.right {
            // Each whole where both fit; else what is first as wide as it
            // is up to half the room, or as what is at the right leaves it,
            // and what is at the right cut short of it.
            let then_wide = text.measure(&then, then_font);
            let leaves = open.saturating_sub(then_wide + ABOUT_GAP);
            let wide = natural.min(leaves.max(open / 2));
            let after = room.saturating_sub(then_wide).max(wide + ABOUT_GAP);
            (wide, after.min(room))
        } else {
            let wide = natural.min(open);
            (wide, line.column.unwrap_or(wide).min(room))
        };
        text.draw(&mut canvas, &first, (0, top, wide, high), ink, font);
        let rest = (after.cast_signed(), top, room - after, high);
        text.draw(&mut canvas, &then, rest, then_ink, then_font);
        at += line.tall.cast_signed();
    }
    canvas
}

/// How much taller "About" is with a box that scrolls than the room `still`
/// and the box's window `list` take: the room between the two, and the
/// box's own padding and border (ADR 123).
pub(crate) fn about_box_extra(theme: &Theme) -> u32 {
    LIST_APART + theme.style(Part::AboutBox, States::NONE).inset().down()
}

/// Whether "About" has the room for what is someone else's in a box of its
/// own, `credits` long, under what the computer is, `still` tall, with
/// `fits` under its head: where the box has the room for four lines of it,
/// or all of them where they are fewer (ADR 123).
pub(crate) fn about_boxes(theme: &Theme, fits: u32, (still, credits): (u32, u32)) -> bool {
    let window = fits.saturating_sub(still + about_box_extra(theme));
    window >= (4 * about_row(theme)).min(credits)
}

/// Paints "About"'s card, `width` across, with `head` at its top and room
/// `list` tall below it for what it lists, which is drawn on it apart, set
/// apart from the two; and at its foot, faint, at its left under a
/// hairline, how it is put away. Says where on it what it lists goes. The
/// button that closes it is drawn over it apart, in its top corner, its
/// head kept clear of it; Escape puts it away too, and a press beside it,
/// as its foot says.
/// Where `still` is more than nothing, it has room that tall under its head
/// for what is shown still, and under that a box of the theme's
/// `dialog.about > box` set into it, room `list` tall inside it for what
/// scrolls (ADR 123). Says where on it what is shown still goes too.
pub(crate) fn about(
    (text, words): (&mut Text, &Words),
    (theme, named): (&Theme, KeyNames),
    head: &Head<'_>,
    (width, (still, list), scale): (u32, (u32, u32), Scale),
) -> (Canvas, Area, Area) {
    let style = theme.style(Part::About, States::NONE);
    let boxed = still > 0;
    let extra = if boxed {
        still + about_box_extra(theme)
    } else {
        0
    };
    let height = about_head(theme, head) + extra + list;
    let whole = (0, 0, width, height);
    let mut canvas = Canvas::scaled(width, height, scale);
    canvas.draw_box(whole, &style);
    let (left, top, room, _) = inset(whole, style.inset());
    // The head clear of the button that closes, at either end, so that it
    // stays in the middle whichever side that is on (ADR 123).
    let bead = theme.style(Part::AboutClose, States::NONE);
    let (pressed, _) = omorfos_ui::closing::place(&bead, width, omorfos_config::ButtonSide::Left);
    let kept = pressed.2.saturating_sub(style.inset().left);
    let clear = (
        left + kept.cast_signed(),
        top,
        room.saturating_sub(2 * kept),
    );
    match *head {
        Head::About { mark, version } => {
            about_titles(
                (&mut canvas, text, words),
                theme,
                (Some(mark), version),
                clear,
            );
        }
        Head::Named(version) => {
            about_titles((&mut canvas, text, words), theme, (None, version), clear);
        }
        Head::Titled(heading) => {
            let line = [(Part::AboutHeading, heading)];
            centred(&mut canvas, (text, theme), &line, clear);
        }
    }
    let size = head.tall(theme).cast_signed();
    let from = top + size + LIST_APART.cast_signed();
    let still_at = (left, from, room, still);
    let below = if boxed {
        let set = theme.style(Part::AboutBox, States::NONE);
        let inset = set.inset();
        let down = from + (still + LIST_APART).cast_signed();
        canvas.draw_box((left, down, room, list + inset.down()), &set);
        let across = left.saturating_add_unsigned(inset.left);
        let window = room.saturating_sub(inset.across());
        (
            across,
            down.saturating_add_unsigned(inset.top),
            window,
            list,
        )
    } else {
        (left, from, room, list)
    };
    let foot = top + size + (extra + list + 2 * LIST_APART).cast_signed();
    about_foot((&mut canvas, text, words), theme, named, (foot, width));
    (canvas, still_at, below)
}

/// How tall the line at a card's foot is: a line of "About", or of the
/// line's own words, or the key drawn in it, whichever is tallest.
fn about_foot_tall(theme: &Theme) -> u32 {
    omorfos_ui::legend::tall(theme, about_row(theme))
}

/// Draws the line at a card's foot on `canvas`, from `top`, across the card
/// `width` wide from its border to its border, its hairline over it: how it
/// is put away, at its left, faint, Escape drawn as a key in it where keys
/// are drawn by their signs, `named` as `appearance.key_names` has it, or
/// written as its name where they are named (ADR 123); cut short where it
/// is wider than the room.
fn about_foot(
    (canvas, text, words): (&mut Canvas, &mut Text, &Words),
    theme: &Theme,
    named: KeyNames,
    (top, width): (i32, u32),
) {
    let said = put_away(words, named);
    let edge = theme.style(Part::About, States::NONE).border;
    let across = width.saturating_sub(edge.left.width + edge.right.width);
    let place = (
        edge.left.width.cast_signed(),
        top,
        across,
        about_foot_tall(theme),
    );
    omorfos_ui::legend::paint(canvas, (text, theme), &said, (place, u32::MAX));
}

/// What the line at a card's foot says, in `words`: Escape drawn as a key
/// where keys are drawn by their signs, as `named` has it, or its name in
/// the words where they are named.
fn put_away(words: &Words, named: KeyNames) -> omorfos_ui::legend::Said {
    let escape = omorfos_ui::legend::ESCAPE;
    match named {
        KeyNames::Words => omorfos_ui::legend::Said {
            before: words.say("put-away", &[("key", Value::Words(escape.1))]),
            key: None,
            after: String::new(),
        },
        KeyNames::Signs => {
            let (before, after) = words.say_around_key("put-away");
            omorfos_ui::legend::Said {
                before,
                key: Some(escape.0),
                after,
            }
        }
    }
}

/// Draws "About"'s own head on `canvas`, inside its padding from `left`
/// and `top`, `room` across, each in the middle: `mark`, where it has the
/// room for it; under it the name with `version` beside it; and under them
/// the licence.
fn about_titles(
    (canvas, text, words): (&mut Canvas, &mut Text, &Words),
    theme: &Theme,
    (mark, version): (Option<&[Image]>, &str),
    (left, top, room): (i32, i32, u32),
) {
    let row = about_row(theme).cast_signed();
    let across = left + (room.saturating_sub(ABOUT_MARK) / 2).cast_signed();
    for mark in mark.into_iter().flatten() {
        canvas.draw_image((across, top, ABOUT_MARK, ABOUT_MARK), mark);
    }
    let version = words.say("version", &[("version", Value::Words(version))]);
    let named = [
        (Part::AboutHeading, "omorfos"),
        (Part::AboutVersion, &version),
    ];
    let marked = mark.map_or(0, |_| ABOUT_MARK + UNDER_MARK);
    let under = top + marked.cast_signed();
    centred(canvas, (text, theme), &named, (left, under, room));
    let licence = words.say("licence", &[]);
    let licence = [(Part::AboutDetail, licence.as_str())];
    centred(canvas, (text, theme), &licence, (left, under + row, room));
}

/// Draws `words`, each in its part and the box the part has, as the
/// version's pill, side by side and a little apart, on a line of "About"
/// from `top`, in the middle of `room` across from `left`; cut short where
/// they are wider than it.
fn centred(
    canvas: &mut Canvas,
    (text, theme): (&mut Text, &Theme),
    words: &[(Part, &str)],
    (left, top, room): (i32, i32, u32),
) {
    let row = about_row(theme);
    let wide = |text: &mut Text, (part, said): &(Part, &str)| {
        let padded = theme.style(*part, States::NONE).inset().across();
        text.measure(said, theme.font(*part, States::NONE)) + padded
    };
    let widths: Vec<u32> = words.iter().map(|word| wide(text, word)).collect();
    let count = u32::try_from(widths.len()).unwrap_or(u32::MAX);
    let whole = widths.iter().sum::<u32>() + UNDER_MARK * count.saturating_sub(1);
    let mut at = left + (room.saturating_sub(whole) / 2).cast_signed();
    let end = left.saturating_add_unsigned(room);
    for ((part, said), wide) in words.iter().zip(widths) {
        let style = theme.style(*part, States::NONE);
        let font = theme.font(*part, States::NONE);
        let shown = wide.min(end.saturating_sub(at).max(0).unsigned_abs());
        canvas.draw_box((at, top, shown, row), &style);
        let inset = style.inset();
        let words = (
            at.saturating_add_unsigned(inset.left),
            top,
            shown.saturating_sub(inset.across()),
            row,
        );
        text.draw(canvas, said, words, style.color, font);
        at = at.saturating_add_unsigned(wide + UNDER_MARK);
    }
}

/// How large the tick it shows once it has copied is, and the room after
/// it.
const TICK: u32 = 14;

/// How large the button of "About" that copies is: as wide as the wider
/// of what it says before and once it has, so that it stays the size it
/// is.
pub(crate) fn about_copy_size(
    text: &mut Text,
    theme: &Theme,
    (copy, copied): (&str, &str),
) -> (u32, u32) {
    // As large as it is in whichever state it is largest, as under the
    // pointer or once it has copied, as it is laid out once for all.
    let wide = theme.most(|states| {
        let (style, font) = (
            theme.style(Part::AboutButton, states),
            theme.font(Part::AboutButton, states),
        );
        let before = text.measure(copy, font);
        let after = TICK + TICK / 2 + text.measure(copied, font);
        before.max(after) + style.inset().across()
    });
    // As tall as its words need: small, on the line of the heading of what
    // it copies (ADR 123).
    let tall = theme.tallest(Part::AboutButton, |states| {
        theme.font(Part::AboutButton, states).line()
    });
    (wide, tall)
}

/// Paints the button of "About" that copies, `size` large, looking as
/// `style` and `font` say: what it does; or, once it has copied, a tick as
/// much of it drawn as `tick` says, from 0 to 1, and that it has. Its
/// outline, where the keyboard is on it, is drawn round it, in room as far
/// as it reaches, `out`, on every side.
pub(crate) fn about_copy(
    text: &mut Text,
    (style, font): (&Style, &Font),
    (size, out, scale): ((u32, u32), u32, Scale),
    (tick, (copy, copied)): (Option<f64>, (&str, &str)),
) -> Canvas {
    let (wide, high) = size;
    let mut canvas = Canvas::scaled(wide + 2 * out, high + 2 * out, scale);
    let whole = (out.cast_signed(), out.cast_signed(), wide, high);
    canvas.draw_box(whole, style);
    let (left, top, room, tall) = inset(whole, style.inset());
    let said = if tick.is_some() { copied } else { copy };
    // What it says, and the tick before it once there is one, in the
    // middle of it.
    let ticked = tick.map_or(0, |_| TICK + TICK / 2);
    let words = text.measure(said, font);
    let start = left + (room.saturating_sub(ticked + words) / 2).cast_signed();
    if let Some(share) = tick {
        let (x, y) = (
            f64::from(start),
            f64::from(top) + f64::from(tall.saturating_sub(TICK)) / 2.0,
        );
        let at =
            |(across, down): (f64, f64)| (x + across * f64::from(TICK), y + down * f64::from(TICK));
        let points = [at((0.1, 0.55)), at((0.38, 0.82)), at((0.9, 0.2))];
        canvas.draw_stroke(&points, 2.0, style.color, share);
    }
    let after = start + ticked.cast_signed();
    text.draw(
        &mut canvas,
        said,
        (after, top, words, tall),
        style.color,
        font,
    );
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
/// as the theme has `overview > thumbnail > button.close`: a box filled
/// with its background, ringed by its border, and a small cross in its
/// colour, with room round it.
pub(crate) fn overview_close(theme: &Theme, scale: Scale) -> Canvas {
    let disc = theme.style(Part::OverviewClose, States::NONE);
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

    #[test]
    fn every_heading_of_the_credits_and_every_kind_of_thing_is_translated() {
        let polish = Words::in_languages(&omorfos_i18n::COMPOSITOR, &["pl".to_owned()]);
        let credits = omorfos_core::credits(include_str!("../../../docs/CREDITS.md"));
        assert!(credits.len() >= 3, "{credits:?}");
        for section in &credits {
            let said = credits_heading(&polish, &section.heading);
            assert_ne!(said, section.heading, "a heading has no Polish");
            assert_eq!(
                credits_heading(&english(), &section.heading),
                section.heading
            );
        }
        assert_eq!(credits_heading(&polish, "Something new"), "Something new");
        for kind in [
            "Processor",
            "Memory",
            "Graphics",
            "Storage",
            "System",
            "Screens",
        ] {
            let said = polish.say("thing", &[("kind", Value::Words(kind))]);
            assert!(said != kind || kind == "System", "{kind} has no Polish");
        }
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
        super::titlebar(text, theme, decoration, titles, &looks, scale)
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

    /// How many of `rows` of `canvas` have anything but `ground` on them,
    /// across `columns`.
    fn inked_rows(
        canvas: &Canvas,
        ground: u32,
        (rows, columns): (std::ops::Range<u32>, std::ops::Range<u32>),
    ) -> usize {
        rows.filter(|&y| columns.clone().any(|x| canvas.at(x, y) != ground))
            .count()
    }

    /// How many rows `words` ink in `font`, drawn with room to spare.
    fn rows_alone(words: &str, font: &Font) -> usize {
        let mut canvas = Canvas::scaled(1200, 300, Scale::ONE);
        let ink = Theme::default().style(Part::About, States::NONE).color;
        Text::new().draw(&mut canvas, words, (0, 0, 1200, 300), ink, font);
        let ground = canvas.at(1199, 299);
        inked_rows(&canvas, ground, (0..300, 0..1200))
    }

    /// Words with letters that reach up and down as far as a font's do.
    const TALL: &str = "Hjgy";

    /// "About" and the keys card in a theme that writes them at 40pt, a
    /// line of 66, three times the least line of 20.
    fn large_cards() -> Theme {
        Theme::parse(
            "dialog.about, dialog.about > heading, dialog.about > detail,\n\
             dialog.about > kbd, dialog.about > legend,\n\
             dialog.about > legend > kbd, dialog.about > value { font-size: 40pt }",
        )
        .unwrap()
    }

    #[test]
    fn abouts_head_and_foot_are_drawn_whole_at_a_size_that_needs_more_room() {
        let large = large_cards();
        let words = english();
        let mut text = Text::new();
        let style = large.style(Part::About, States::NONE);
        let (left, top, right) = (style.inset().left, style.inset().top, style.inset().right);
        let (width, row) = (900, about_row(&large));
        let across = left..width - right;
        let heading = large.font(Part::AboutHeading, States::NONE);
        // The keys card's heading, and the line at the foot under it, its
        // key named.
        let titled = Head::Titled(TALL);
        let (canvas, ..) = about(
            (&mut text, &words),
            (&large, KeyNames::Words),
            &titled,
            (width, (0, 0), Scale::ONE),
        );
        let ground = canvas.at(width - right - 1, top);
        let band = |from: u32| (from..from + row, across.clone());
        assert!(inked_rows(&canvas, ground, band(top)) + 2 >= rows_alone(TALL, heading));
        // Its words under the hairline and padding over them.
        let hairline = large.style(Part::AboutLegend, States::NONE).inset().down();
        let foot = canvas.height() - style.inset().bottom - (about_foot_tall(&large) - hairline);
        let help = words.say(
            "put-away",
            &[("key", Value::Words(omorfos_ui::legend::ESCAPE.1))],
        );
        let legend = large.font(Part::AboutLegend, States::NONE);
        assert!(inked_rows(&canvas, ground, band(foot)) + 2 >= rows_alone(&help, legend));
        // "About"'s name, on the first of its two lines under the mark.
        let head = Head::About {
            mark: &[],
            version: "0.1.0",
        };
        let (canvas, ..) = about(
            (&mut text, &words),
            (&large, KeyNames::Signs),
            &head,
            (width, (0, 0), Scale::ONE),
        );
        let under = top + ABOUT_MARK + UNDER_MARK;
        let name = (under..under + row, across);
        let named = inked_rows(&canvas, ground, name);
        assert!(named + 2 >= rows_alone("omorfos", heading), "{named}");
    }

    #[test]
    fn a_section_of_about_is_headed_small_with_more_room_above_than_below() {
        let theme = Theme::default();
        // A line of 9pt, 15, with 4 over and under it; and 12 more above
        // but for the first, its words always below the room above them.
        let first = Row::section(&theme, String::new(), true);
        let later = Row::section(&theme, String::new(), false);
        assert_eq!((first.tall, first.inside), (23, (4, 15)));
        assert_eq!((later.tall, later.inside), (35, (16, 15)));
        // Drawn so: what the computer is, under its heading, then the
        // credits' heading, its words in the middle of what is under its
        // margin and padding.
        let words = english();
        let system = omorfos_core::System {
            things: vec![("Processor", vec![TALL.to_owned()])],
        };
        let credits = [omorfos_core::Credits {
            heading: "Built in".to_owned(),
            credits: Vec::new(),
        }];
        let (list, _) = about_list(
            (&mut Text::new(), &words),
            &theme,
            (&system, &credits),
            (600, (0, 0), Scale::ONE),
        );
        let ground = canvas_ground(&list);
        let value = theme.font(Part::AboutValue, States::NONE).line();
        let thing = theme.tall(Part::AboutItem, States::NONE, about_row(&theme).max(value));
        let top = first.tall + thing;
        let inked: Vec<u32> = (top..top + later.tall)
            .filter(|&y| (0..600).any(|x| list.at(x, y) != ground))
            .collect();
        let (highest, lowest) = (inked[0], inked[inked.len() - 1]);
        let middle = top + later.inside.0 + later.inside.1 / 2;
        assert!(
            highest.midpoint(lowest).abs_diff(middle) <= 3,
            "{highest}..{lowest} round {middle}"
        );
        // And the list ends with its last line: the room under it is the
        // card's, outside the window that scrolls (ADR 123).
        assert_eq!(list.height(), top + later.tall);
    }

    /// The columns of `canvas`'s rows `rows` with a pixel of `color` in them.
    fn columns_of(canvas: &Canvas, rows: std::ops::Range<u32>, color: u32) -> Vec<u32> {
        (0..canvas.width())
            .filter(|&x| rows.clone().any(|y| canvas.at(x, y) == color))
            .collect()
    }

    #[test]
    fn this_computer_has_a_row_for_each_kind_what_it_is_at_the_right_a_line_over_it() {
        // Its kinds in blue, what they are in red, its hairlines magenta.
        let theme = Theme::parse(
            "dialog.about > detail { color: #0000ff }\n\
             dialog.about > value { color: #ff0000 }\n\
             dialog.about > item { border-top: 1px solid #ff00ff }",
        )
        .unwrap();
        let system = omorfos_core::System {
            things: vec![
                ("Processor", vec!["Hjgy".to_owned()]),
                ("Graphics", vec!["Hjgy".to_owned(), "Hjgy".to_owned()]),
            ],
        };
        let room = 600;
        let (list, _) = about_list(
            (&mut Text::new(), &english()),
            &theme,
            (&system, &[]),
            (room, (0, 0), Scale::ONE),
        );
        let first = Row::section(&theme, String::new(), true).tall;
        let value = theme.font(Part::AboutValue, States::NONE).line();
        let row = theme.tall(Part::AboutItem, States::NONE, about_row(&theme).max(value));
        // Two rows, the two graphics on one of them (ADR 123).
        assert_eq!(list.height(), first + 2 * row);
        let rows = [first..first + row, first + row..first + 2 * row];
        let mut wide = Vec::new();
        for rows in rows {
            // A line over it, from edge to edge.
            assert_eq!(
                columns_of(&list, rows.start..rows.start + 1, 0xffff_00ff).len(),
                600
            );
            // Its kind at the left, what it is at the right.
            let kind = columns_of(&list, rows.clone(), 0xff00_00ff);
            let thing = columns_of(&list, rows, 0xffff_0000);
            assert!(kind.last() < Some(&(room / 2)), "{kind:?}");
            assert!(thing.first() > Some(&(room / 2)), "{thing:?}");
            assert!(thing.last() >= Some(&(room - 12)), "{thing:?}");
            wide.push(
                thing
                    .last()
                    .zip(thing.first())
                    .map(|(last, first)| last - first),
            );
        }
        // The second says both graphics, with something between them.
        let wide: Vec<u32> = wide.into_iter().flatten().collect();
        assert!(wide[1] > 2 * wide[0], "{wide:?}");
    }

    #[test]
    fn what_a_thing_is_too_long_for_its_row_is_cut_short_and_its_kind_kept_whole() {
        let theme = Theme::parse(
            "dialog.about > detail { color: #0000ff }\n\
             dialog.about > value { color: #ff0000 }",
        )
        .unwrap();
        let long = "Hjgy ".repeat(80);
        let system = omorfos_core::System {
            things: vec![("Storage", vec![long.clone()])],
        };
        let room = 600;
        let mut text = Text::new();
        let (list, _) = about_list(
            (&mut text, &english()),
            &theme,
            (&system, &[]),
            (room, (0, 0), Scale::ONE),
        );
        let first = Row::section(&theme, String::new(), true).tall;
        let rows = first..list.height();
        let kind = columns_of(&list, rows.clone(), 0xff00_00ff);
        let thing = columns_of(&list, rows, 0xffff_0000);
        // Its kind as wide as it is written, at the left.
        let detail = theme.font(Part::AboutDetail, States::NONE);
        let named = english().say("thing", &[("kind", Value::Words("Storage"))]);
        let wide = text.measure(&named, detail);
        assert!(kind.last() >= Some(&(wide - 4)), "{kind:?} of {wide}");
        // What it is after it, to the right, cut short.
        assert!(thing.first() > kind.last(), "{thing:?}");
        assert!(thing.last() >= Some(&(room - 12)), "{thing:?}");
        // A credit's long name leaves its licence half the room at least.
        let credits = [omorfos_core::Credits {
            heading: String::new(),
            credits: vec![omorfos_core::Credit {
                what: long,
                by: String::new(),
                licence: "MIT".to_owned(),
            }],
        }];
        let theme = Theme::parse(
            "dialog.about { color: #0000ff }\n\
             dialog.about > detail { color: #ff0000 }",
        )
        .unwrap();
        let empty = omorfos_core::System { things: Vec::new() };
        let (list, _) = about_list(
            (&mut text, &english()),
            &theme,
            (&empty, &credits),
            (room, (0, 0), Scale::ONE),
        );
        let row = about_row(&theme);
        let top = list.height() - 2 * row;
        let what = columns_of(&list, top..top + row, 0xff00_00ff);
        let licence = columns_of(&list, top..top + row, 0xffff_0000);
        assert!(what.last() < licence.first(), "{what:?} {licence:?}");
        assert!(licence.last() >= Some(&(room - 12)), "{licence:?}");
    }

    #[test]
    fn a_credits_licence_is_at_the_right_of_what_it_is_for() {
        let theme = Theme::parse(
            "dialog.about { color: #0000ff }\n\
             dialog.about > detail { color: #ff0000 }",
        )
        .unwrap();
        let credits = [omorfos_core::Credits {
            heading: String::new(),
            credits: vec![omorfos_core::Credit {
                what: "Hjgy".to_owned(),
                by: String::new(),
                licence: "MIT".to_owned(),
            }],
        }];
        let system = omorfos_core::System { things: Vec::new() };
        let room = 600;
        let (list, _) = about_list(
            (&mut Text::new(), &english()),
            &theme,
            (&system, &credits),
            (room, (0, 0), Scale::ONE),
        );
        let row = about_row(&theme);
        let top = list.height() - 2 * row;
        let what = columns_of(&list, top..top + row, 0xff00_00ff);
        let licence = columns_of(&list, top..top + row, 0xffff_0000);
        assert!(what.last() < Some(&(room / 2)), "{what:?}");
        assert!(licence.first() > Some(&(room / 2)), "{licence:?}");
        assert!(licence.last() >= Some(&(room - 12)), "{licence:?}");
    }

    #[test]
    fn about_has_its_credits_in_a_box_where_the_box_has_room_for_four_lines() {
        // Lines of 20, the room between what is still and the box 16, and
        // the box with no padding above or below: this computer 200 tall
        // leaves the box four lines in 296, and three and a bit in 295.
        let theme = Theme::default();
        assert_eq!(about_row(&theme), 20);
        assert_eq!(about_box_extra(&theme), 16);
        assert!(about_boxes(&theme, 296, (200, 1000)));
        assert!(!about_boxes(&theme, 295, (200, 1000)));
        // Credits shorter than four lines need only their own room.
        assert!(about_boxes(&theme, 266, (200, 50)));
        assert!(!about_boxes(&theme, 265, (200, 50)));
        // With text twice the size, four lines need twice the room.
        let twice = Theme::parse("dialog.about { font-size: 22pt }").unwrap();
        let row = about_row(&twice);
        assert!(row >= 36, "{row}");
        assert!(!about_boxes(&twice, 296, (200, 1000)));
        assert!(about_boxes(&twice, 216 + 4 * row, (200, 1000)));
        assert!(!about_boxes(&twice, 215 + 4 * row, (200, 1000)));
    }

    #[test]
    fn a_lists_bar_is_as_tall_as_what_is_shown_of_it_and_goes_down_as_it_scrolls() {
        // A list 400 long in a window of 100: a bar of a quarter of it, at
        // the top, half way, and at the foot as it is scrolled (ADR 123).
        assert_eq!(scrollbar(0.0, 400, 100), Some((0, 25)));
        assert_eq!(scrollbar(150.0, 400, 100), Some((38, 25)));
        assert_eq!(scrollbar(300.0, 400, 100), Some((75, 25)));
        // Never shorter than a press can take, nor longer than its window.
        assert_eq!(scrollbar(0.0, 10_000, 100), Some((0, 16)));
        assert_eq!(scrollbar(9_900.0, 10_000, 100), Some((84, 16)));
        assert_eq!(scrollbar(0.0, 101, 10), Some((0, 10)));
        // None where all of it is shown.
        assert_eq!(scrollbar(0.0, 100, 100), None);
        assert_eq!(scrollbar(0.0, 50, 100), None);
    }

    #[test]
    fn a_lists_shade_grows_with_how_far_it_is_scrolled_from_each_edge() {
        // A list 100 longer than its window, its shade 24 deep: none at the
        // top until it is scrolled, half at 12, whole from 24 (ADR 123).
        let (hidden, depth) = (100.0, 24.0);
        assert_eq!(shade_share(0.0, hidden, depth), (0.0, 1.0));
        assert_eq!(shade_share(12.0, hidden, depth), (0.5, 1.0));
        assert_eq!(shade_share(24.0, hidden, depth), (1.0, 1.0));
        assert_eq!(shade_share(50.0, hidden, depth), (1.0, 1.0));
        // At its foot the same, over the last 24.
        assert_eq!(shade_share(88.0, hidden, depth), (1.0, 0.5));
        assert_eq!(shade_share(100.0, hidden, depth), (1.0, 0.0));
        // Nothing hidden, none; a shade with no depth, none.
        assert_eq!(shade_share(0.0, 0.0, depth), (0.0, 0.0));
        assert_eq!(shade_share(12.0, hidden, 0.0), (0.0, 0.0));
    }

    #[test]
    fn copy_is_small_at_the_right_of_the_heading_of_what_it_copies() {
        let theme = Theme::default();
        let words = english();
        let mut text = Text::new();
        // Small: a line of 9pt, 15, in its padding of 2 over and under.
        let copy = about_copy_size(&mut text, &theme, ("Copy", "Copied"));
        assert_eq!(copy.1, 15 + 4);
        let system = omorfos_core::System {
            things: vec![("Processor", vec!["x".to_owned()])],
        };
        let room = 400;
        let looks = (room, copy, Scale::ONE);
        let (list, place) = about_list((&mut text, &words), &theme, (&system, &[]), looks);
        // At the right, on the heading's line, in the middle of it, the line
        // grown to it: 19 where the words are 15.
        let first = Row::section(&theme, String::new(), true);
        let (x, y, wide, high) = place;
        assert_eq!(
            (x + wide.cast_signed(), wide, high),
            (room.cast_signed(), copy.0, copy.1)
        );
        assert_eq!(y, first.inside.0.cast_signed());
        // Nothing of the list drawn where it goes: it is drawn apart.
        let ground = canvas_ground(&list);
        let under = (
            y.unsigned_abs()..y.unsigned_abs() + high,
            x.unsigned_abs()..room,
        );
        assert_eq!(inked_rows(&list, ground, under), 0);
        // Made taller, the heading's line grows to it, and the list under
        // it moves down by as much.
        let (tall, _) = about_list(
            (&mut text, &words),
            &theme,
            (&system, &[]),
            (room, (copy.0, 60), Scale::ONE),
        );
        let (short, _) = about_list(
            (&mut text, &words),
            &theme,
            (&system, &[]),
            (room, (copy.0, 0), Scale::ONE),
        );
        assert_eq!(tall.height() - short.height(), 60 - first.inside.1);
    }

    #[test]
    fn a_long_heading_stops_short_of_copy_at_its_right() {
        let theme = Theme::parse("dialog.about > heading.section { font-size: 22pt }").unwrap();
        let words = Words::in_languages(&omorfos_i18n::COMPOSITOR, &[]);
        let mut text = Text::new();
        let system = omorfos_core::System { things: Vec::new() };
        let room = 120;
        let copy = (50, 19);
        let looks = (room, copy, Scale::ONE);
        let (list, (x, ..)) = about_list((&mut text, &words), &theme, (&system, &[]), looks);
        // "This computer", at 22pt wider than all the room, is cut before
        // Copy's place and the room beside it.
        let ground = canvas_ground(&list);
        let row = Row::section(&theme, String::new(), true);
        let band = (0..row.tall, 0..room);
        assert!(inked_rows(&list, ground, band) > 0, "the heading is drawn");
        let kept = x.unsigned_abs() - ABOUT_GAP..room;
        assert_eq!(inked_rows(&list, ground, (0..row.tall, kept)), 0);
    }

    #[test]
    fn abouts_list_and_the_keys_are_drawn_whole_at_a_size_that_needs_more_room() {
        let large = large_cards();
        let words = english();
        let mut text = Text::new();
        let row = about_row(&large);
        let detail = large.font(Part::AboutDetail, States::NONE);
        // What the computer is, and a credit with whose it is under it.
        let system = omorfos_core::System {
            things: vec![("Processor", vec![TALL.to_owned()])],
        };
        let credits = [omorfos_core::Credits {
            heading: "Built in".to_owned(),
            credits: vec![omorfos_core::Credit {
                what: TALL.to_owned(),
                by: TALL.to_owned(),
                licence: "MIT".to_owned(),
            }],
        }];
        let room = 1200;
        let (list, _) = about_list(
            (&mut text, &words),
            &large,
            (&system, &credits),
            (room, (0, 0), Scale::ONE),
        );
        let ground = canvas_ground(&list);
        let band = |from: u32, tall: u32| (from..from + tall, 0..room);
        // Its heading, the processor, in a row of its own with a line over
        // it, then the heading of the credits with its margin above it, the
        // credit, and whose it is.
        let first = Row::section(&large, String::new(), true).tall;
        let later = Row::section(&large, String::new(), false).tall;
        let value = large.font(Part::AboutValue, States::NONE);
        let thing = large.tall(Part::AboutItem, States::NONE, row.max(value.line()));
        let processor = inked_rows(&list, ground, band(first + 1, thing - 1));
        assert!(processor + 2 >= rows_alone(TALL, value), "{processor}");
        let whose = first + thing + later + row;
        assert!(inked_rows(&list, ground, band(whose, row)) + 2 >= rows_alone(TALL, detail));

        // A key drawn as a key: its words whole in its box, and its sign
        // in the middle of its box, however tall the box is.
        let naming = bridge::KeyWords::new(KeyNames::Signs, &words);
        let groups = [(
            omorfos_config::matter::Group::Programs,
            vec![("Super+J".to_owned(), "keys-terminal")],
        )];
        let mut icons = WindowIcons::default();
        let keys = keys_list(
            (&mut text, &words, &mut icons),
            &large,
            (&groups, &naming),
            (room, Scale::ONE),
        );
        let key = large.style(Part::AboutKey, States::NONE);
        let key_font = large.font(Part::AboutKey, States::NONE);
        let high = cap_tall(&key, key_font);
        // At the right of a row with a line over it (ADR 123).
        let tall = large.tall(Part::AboutItem, States::NONE, keys_row(&large));
        let down = first + (tall - high) / 2;
        let inner = down + key.inset().top..down + high - key.inset().bottom;
        let ground = argb_of(key.background);
        let caps = bridge::written_caps("Super+J", &naming);
        let left = room - caps_width(&mut text, &caps, (&key, key_font));
        let sign = left + key.inset().left..left + key.inset().left + KEYCAP;
        // Its box is there, in its padding left of its sign.
        let middle = inner.start.midpoint(inner.end);
        assert_eq!(
            keys.at(sign.start - 1, middle),
            ground,
            "a key at the right"
        );
        let inked: Vec<u32> = inner
            .clone()
            .filter(|&y| sign.clone().any(|x| keys.at(x, y) != ground))
            .collect();
        let (highest, lowest) = (inked[0], inked[inked.len() - 1]);
        let middle = inner.start.midpoint(inner.end);
        assert!(
            highest.midpoint(lowest).abs_diff(middle) <= 2,
            "{highest}..{lowest} round {middle}"
        );
        let wide = KEYCAP + key.inset().across() + KEYS_BETWEEN;
        // Inside the box of J alone, as wide as its words.
        let from = left + wide + key.inset().left;
        let letter = (inner, from..from + text.measure("J", key_font));
        assert!(inked_rows(&keys, ground, letter) + 2 >= rows_alone("J", key_font));
    }

    /// The colour of what nothing is drawn on in `canvas`: its last pixel.
    fn canvas_ground(canvas: &Canvas) -> u32 {
        canvas.at(canvas.width() - 1, canvas.height() - 1)
    }

    /// `color` as a canvas holds it: alpha first, each channel shared by it.
    fn argb_of(color: Color) -> u32 {
        let share = |channel: u8| {
            let shared = (u16::from(channel) * u16::from(color.alpha) + 127) / 255;
            u8::try_from(shared).unwrap()
        };
        let (red, green, blue) = (share(color.red), share(color.green), share(color.blue));
        u32::from_be_bytes([color.alpha, red, green, blue])
    }

    #[test]
    fn about_and_the_keys_that_matter_grow_with_their_text_rather_than_cut_it() {
        // At the built-in theme's sizes, what they were.
        let theme = Theme::default();
        assert_eq!((about_row(&theme), keys_row(&theme)), (20, 26));
        let about = Head::About {
            mark: &[],
            version: "0.1.0",
        };
        // "About"'s head its mark of 56, the room of 8 under it, and its two
        // lines of 20 (ADR 123).
        assert_eq!(
            (about.tall(&theme), Head::Titled("Keys").tall(&theme)),
            (56 + 8 + 40, 20)
        );
        // At twice the size: a line of 36; a key a line of its words in a
        // box of a hairline over and under, and the room to the next row's;
        // "About"'s two lines under its mark taller with them.
        let large = Theme::parse(
            "dialog.about, dialog.about > heading, dialog.about > detail,\n\
             dialog.about > kbd { font-size: 22pt }",
        )
        .unwrap();
        assert_eq!(about_row(&large), 36);
        assert_eq!(keys_row(&large), 36 + 2 + CAPS_APART);
        assert_eq!(
            (about.tall(&large), Head::Titled("Keys").tall(&large)),
            (56 + 8 + 72, 36)
        );
        // The keys alone larger: their rows grow, the rest stay.
        let keys = Theme::parse("dialog.about > kbd { font-size: 22pt }").unwrap();
        assert_eq!((about_row(&keys), keys_row(&keys)), (20, 44));
    }

    #[test]
    fn without_its_mark_abouts_head_is_its_two_lines_at_the_top() {
        let theme = Theme::default();
        let head = Head::About {
            mark: &[],
            version: "0.1.0",
        };
        let named = head.without_mark();
        assert!(matches!(named, Head::Named("0.1.0")));
        assert!(matches!(named.without_mark(), Head::Named("0.1.0")));
        assert!(matches!(
            Head::Titled("Keys").without_mark(),
            Head::Titled("Keys")
        ));
        assert_eq!(named.tall(&theme), 2 * about_row(&theme));
        // Its name on its first line, at the top, where the mark would be.
        let (canvas, ..) = about(
            (&mut Text::new(), &english()),
            (&theme, KeyNames::Signs),
            &named,
            (480, (0, 0), Scale::ONE),
        );
        let style = theme.style(Part::About, States::NONE);
        let (left, top) = (style.inset().left, style.inset().top);
        let ground = canvas.at(left, top);
        let row = about_row(&theme);
        let first = (top..top + row, left..480 - style.inset().right);
        assert!(
            inked_rows(&canvas, ground, first) > 5,
            "the name at the top"
        );
    }

    #[test]
    fn the_version_on_about_is_in_a_pill_of_its_own_beside_the_name() {
        // The name red, the version green on a pill of blue padded by 8.
        let theme = Theme::parse(
            "dialog.about > heading { color: #ff0000 }\n\
             dialog.about > version { color: #00ff00; background: #0000ff;\n\
             padding: 0 8px; border: none; border-radius: 0 }",
        )
        .unwrap();
        let style = theme.style(Part::About, States::NONE);
        let (left, top) = (style.inset().left, style.inset().top);
        let row = about_row(&theme);
        let head = Head::Named("0.1.0");
        let (canvas, ..) = about(
            (&mut Text::new(), &english()),
            (&theme, KeyNames::Signs),
            &head,
            (480, (0, 0), Scale::ONE),
        );
        let spread = |color: u32| {
            let column = |x| (top..top + row).any(|y| canvas.at(x, y) == color);
            let xs: Vec<u32> = (left..480).filter(|&x| column(x)).collect();
            (xs[0], xs[xs.len() - 1])
        };
        let (name, pill, version) = (
            spread(0xffff_0000),
            spread(0xff00_00ff),
            spread(0xff00_ff00),
        );
        // After the name, and round the version, wider by its padding.
        assert!(name.1 < pill.0, "{name:?} before {pill:?}");
        assert!(
            pill.0 + 8 <= version.0 && version.1 + 8 <= pill.1,
            "{version:?} in {pill:?}"
        );
        // As tall as the line, blue from its top to its foot.
        let x = pill.0 + 2;
        assert!((top..top + row).all(|y| canvas.at(x, y) == 0xff00_00ff));
    }

    #[test]
    fn the_version_written_larger_makes_its_pill_and_its_line_taller_rather_than_cut() {
        let theme = Theme::parse("dialog.about > version { font-size: 40pt; background: #0000ff }")
            .unwrap();
        let line = theme.font(Part::AboutVersion, States::NONE).line();
        let row = about_row(&theme);
        assert!(row >= line, "{row} for {line}");
        let style = theme.style(Part::About, States::NONE);
        let top = style.inset().top;
        let (canvas, ..) = about(
            (&mut Text::new(), &english()),
            (&theme, KeyNames::Signs),
            &Head::Named("0.1.0"),
            (640, (0, 0), Scale::ONE),
        );
        let blue = |y: u32| (0..640).any(|x| canvas.at(x, y) == 0xff00_00ff);
        let tall = (top..canvas.height()).filter(|&y| blue(y)).count();
        assert!(tall >= usize::try_from(line).unwrap(), "{tall} for {line}");
    }

    #[test]
    fn the_heads_of_about_and_of_the_keys_are_in_the_middle_across() {
        // The heading and what is said under it each in a colour of its own.
        let theme = Theme::parse(
            "dialog.about > heading { color: #ff0000 }\n\
             dialog.about > detail, dialog.about > version { color: #00ff00 }",
        )
        .unwrap();
        let (red, green) = (0xffff_0000, 0xff00_ff00);
        let style = theme.style(Part::About, States::NONE);
        let (left, top) = (style.inset().left, style.inset().top);
        let width = 480;
        let middle = left + (width - style.inset().across()) / 2;
        let row = about_row(&theme);
        let mut text = Text::new();
        let words = english();
        // Where on the rows from `from` what `inked` takes is, as far as it
        // goes, inside the card's border and padding.
        let inside = left..width - style.inset().right;
        let spread = |canvas: &Canvas, from: u32, inked: &dyn Fn(u32) -> bool| {
            let column = |x| (from..from + row).any(|y| inked(canvas.at(x, y)));
            let xs: Vec<u32> = inside.clone().filter(|&x| column(x)).collect();
            (xs[0], xs[xs.len() - 1])
        };
        // A mark of solid blue.
        let blue = [0, 0, 0xff, 0xff].repeat((ABOUT_MARK * ABOUT_MARK).try_into().unwrap());
        let mark = Image::new(ABOUT_MARK, ABOUT_MARK, blue).unwrap();
        let head = Head::About {
            mark: std::slice::from_ref(&mark),
            version: "0.1.0",
        };
        let (canvas, ..) = about(
            (&mut text, &words),
            (&theme, KeyNames::Signs),
            &head,
            (width, (0, 0), Scale::ONE),
        );
        let ground = canvas.at(left, top);
        let any = |pixel| pixel != ground;
        // The mark at the top, in the middle, as wide as it is.
        let drawn = spread(&canvas, top, &any);
        assert_eq!(drawn.1 + 1 - drawn.0, ABOUT_MARK);
        let drawn = drawn.0.midpoint(drawn.1);
        assert!(drawn.abs_diff(middle) <= 1, "{drawn} round {middle}");
        // Under the mark the name, and the version beside it after it; the
        // two together in the middle.
        let under = top + ABOUT_MARK + UNDER_MARK;
        let name = spread(&canvas, under, &|pixel| pixel == red);
        let version = spread(&canvas, under, &|pixel| pixel == green);
        assert!(name.1 < version.0, "{name:?} before {version:?}");
        let pair = spread(&canvas, under, &any);
        let pair = pair.0.midpoint(pair.1);
        assert!(pair.abs_diff(middle) <= 4, "{pair} round {middle}");
        // Under them the licence, in the middle too.
        let licence = spread(&canvas, under + row, &any);
        let licence = licence.0.midpoint(licence.1);
        assert!(licence.abs_diff(middle) <= 4, "{licence} round {middle}");
        // The heading of the keys that matter, alone, in the middle.
        let titled = Head::Titled("The keys that matter");
        let (canvas, ..) = about(
            (&mut text, &words),
            (&theme, KeyNames::Signs),
            &titled,
            (width, (0, 0), Scale::ONE),
        );
        let heading = spread(&canvas, top, &any);
        let heading = heading.0.midpoint(heading.1);
        assert!(heading.abs_diff(middle) <= 4, "{heading} round {middle}");
    }

    #[test]
    fn copy_is_as_tall_as_its_words_in_whichever_state_they_are_largest() {
        let mut text = Text::new();
        // And Copy is as tall as its own words, made large alone.
        let copy = Theme::parse("dialog.about > button { font-size: 22pt }").unwrap();
        let padding = copy.style(Part::AboutButton, States::NONE).inset().down();
        let (_, high) = about_copy_size(&mut text, &copy, ("Copy", "Copied"));
        assert_eq!(high, 36 + padding);
        // Written larger only under the pointer, or once it has copied: as
        // large as it is then, laid out once for all its states.
        let (normal_wide, _) = about_copy_size(&mut text, &Theme::default(), ("Copy", "Copied"));
        for rule in [
            "dialog.about > button:hover { font-size: 22pt }",
            "dialog.about > button:state(copied) { font-size: 22pt }",
        ] {
            let theme = Theme::parse(rule).unwrap();
            let (wide, high) = about_copy_size(&mut text, &theme, ("Copy", "Copied"));
            assert_eq!(high, 36 + padding, "{rule}");
            assert!(wide > normal_wide, "{rule}");
        }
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
        for (focused, tint) in [(true, 0xd6), (false, 0xd6)] {
            let canvas = titlebar(&mut text, &theme, &frame, &[""], 0, focused, Scale::ONE);
            assert_eq!(canvas.height(), 48);
            for x in [1, 200, 398] {
                assert_eq!(alpha(&canvas, x), tint, "84% of it at {x}");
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
            super::titlebar(
                &mut text,
                &theme,
                &buttoned(),
                &["Title"],
                &looks,
                Scale::ONE,
            )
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
    fn the_overview_s_close_button_takes_its_look_from_its_element() {
        let theme = Theme::parse(
            "overview > thumbnail > button.close { border: 2px solid #ff0000; \
             background: #0000ff; color: #00ff00; }",
        )
        .unwrap();
        let canvas = overview_close(&theme, Scale::ONE);
        let middle = OVERVIEW_CLOSE / 2;
        // Its ring at its edge, its ground inside it, its cross across the
        // middle.
        assert_eq!(canvas.at(middle, 0), 0xffff_0000, "the ring");
        assert_eq!(canvas.at(middle, 3), 0xff00_00ff, "the ground");
        assert_eq!(canvas.at(middle, middle), 0xff00_ff00, "the cross");
    }
}
