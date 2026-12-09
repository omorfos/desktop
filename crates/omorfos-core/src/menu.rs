//! Pop-up menus: where their panels go, and what the pointer and the
//! keyboard do to them.
//!
//! A menu is a column of rows. A row that opens a submenu shows it in a
//! further panel beside itself while the pointer is on it, or when the
//! keyboard goes into it. This module decides layout and behaviour; the
//! compositor draws the panels and feeds in pointer events and keys.

use crate::Sign;
use crate::geometry::{Point, Rect, Size};

/// One row of a menu. `A` is whatever an entry does when chosen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item<A> {
    /// Does something when chosen.
    Entry {
        /// The text shown.
        label: String,
        /// What choosing the entry does.
        action: A,
        /// What stands before the text.
        mark: Mark,
        /// The keys that do the same, shown at the row's end; none if no
        /// binding does.
        keys: Vec<Keycap>,
    },
    /// Opens a further panel.
    Submenu {
        /// The text shown.
        label: String,
        /// The rows of the further panel.
        items: Vec<Self>,
        /// What stands before the text.
        mark: Mark,
    },
    /// A dividing line. Cannot be chosen.
    Separator,
}

/// A piece of the keys at the end of a row: the sign of a key that has
/// one, as an arrow up for Shift, or what is written on one that has none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Keycap {
    /// A key shown by its sign.
    Sign(Sign),
    /// A key shown by what is written on it, such as `Q` or `Esc`.
    Text(String),
}

/// What stands before the text of a row: a sign of what it does, or a
/// picture of the program it starts. A row that turns something on and
/// off says the same either way, and its sign is pressed in while it is on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mark {
    /// Nothing.
    Blank,
    /// One of the interface's signs.
    Sign(Sign),
    /// The icon of the program of this name: the one its desktop entry
    /// names, or else the one of its own name.
    Program(String),
    /// An icon of the icon theme by its name, or a picture by its path.
    Icon(String),
    /// The sign of what the row turns on and off, and whether it is on.
    Toggle(Sign, bool),
}

/// The sizes a menu is laid out with, in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MenuMetrics {
    /// The width of every panel.
    pub width: u32,
    /// The height of an entry or submenu row.
    pub row: u32,
    /// The height of a separator row.
    pub separator: u32,
    /// The room above the first row: the menu's border and padding there.
    pub above: u32,
    /// The room below the last row.
    pub below: u32,
    /// How far a submenu's panel lies over the edge of the panel it opens
    /// from, so that the two are seen as one.
    pub overlap: u32,
}

/// One column of an open menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Panel<A> {
    origin: Point,
    items: Vec<Item<A>>,
    /// How far its rows are scrolled up, where they are more than its
    /// window shows: as far as it is from the top of all of them.
    scrolled: u32,
    highlighted: Option<usize>,
    /// Whether the keyboard put the highlighted row there, not the
    /// pointer.
    keyed: bool,
}

impl<A> Panel<A> {
    /// The rows, top to bottom.
    #[must_use]
    pub fn items(&self) -> &[Item<A>] {
        &self.items
    }

    /// The row the pointer is on or the keyboard went to, if it is one
    /// that can be chosen.
    #[must_use]
    pub const fn highlighted(&self) -> Option<usize> {
        self.highlighted
    }

    /// Whether the keyboard, and not the pointer, put the highlighted row
    /// there: it is drawn so that it is seen from further off, as the
    /// keyboard's place has no pointer over it to find it by.
    #[must_use]
    pub const fn keyed(&self) -> bool {
        self.keyed
    }
}

/// What a press on an open menu means.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuOutcome<A> {
    /// An entry was chosen: close the menu and do this.
    Activate(A),
    /// The press was outside the menu: close it.
    Dismiss,
    /// The press was on the menu but chose nothing: keep it open.
    Nothing,
}

/// A key that means something to an open menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MenuKey {
    /// To the row above, and from the first to the last.
    Up,
    /// To the row below, and from the last to the first.
    Down,
    /// Out of a submenu, back to the row it belongs to.
    Left,
    /// Into the submenu of the highlighted row.
    Right,
    /// Chooses the highlighted row.
    Enter,
}

/// An open menu: a root panel and the submenu panels leading to wherever
/// the pointer is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Menu<A> {
    metrics: MenuMetrics,
    area: Rect,
    /// Never empty. Each panel after the first belongs to the highlighted
    /// row of the one before it.
    panels: Vec<Panel<A>>,
}

impl<A: Clone> Menu<A> {
    /// Opens a menu with its top-left corner at `at`, moved as needed to
    /// stay within `area`.
    #[must_use]
    pub fn open(items: Vec<Item<A>>, at: Point, area: Rect, metrics: MenuMetrics) -> Self {
        let mut menu = Self {
            metrics,
            area,
            panels: Vec::new(),
        };
        menu.push(items, at);
        menu
    }

    /// Gives each entry, in every panel and in every submenu not yet
    /// opened, the keys `keys` says do the same as its action: as the
    /// bindings change while it is open, so that what it says stays so.
    pub fn rekey(&mut self, keys: &impl Fn(&A) -> Vec<Keycap>) {
        for panel in &mut self.panels {
            rekeyed(&mut panel.items, keys);
        }
    }

    /// The panels, from the root outwards.
    #[must_use]
    pub fn panels(&self) -> &[Panel<A>] {
        &self.panels
    }

    /// The rectangle a panel occupies: as tall as its rows and its padding,
    /// or as the area it is opened in where they are taller, its rows then
    /// scrolling.
    #[must_use]
    pub fn panel_rect(&self, panel: &Panel<A>) -> Rect {
        Rect::new(panel.origin, self.panel_size(&panel.items))
    }

    /// How far a panel's rows are scrolled, how tall they all are, and how
    /// tall the window they are shown through is, inside its padding,
    /// where they are taller than it; none where all of them are shown.
    #[must_use]
    pub fn scrolled(&self, panel: &Panel<A>) -> Option<(u32, u32, u32)> {
        let (list, window) = self.list_and_window(&panel.items);
        (list > window).then_some((panel.scrolled, list, window))
    }

    /// Scrolls the panel under `point` `by` units down, or up if less than
    /// nothing, no further than the ends of its rows, and closes the
    /// panels opened from it, which were beside a row that has moved; the
    /// row under the pointer is then the one scrolled to it. Says whether
    /// anything was scrolled.
    pub fn scroll(&mut self, point: Point, by: i32) -> bool {
        let Some(index) = self
            .panels
            .iter()
            .rposition(|panel| self.panel_rect(panel).contains(point))
        else {
            return false;
        };
        let (list, window) = self.list_and_window(&self.panels[index].items);
        let had = self.panels[index].scrolled;
        let to = had
            .saturating_add_signed(by)
            .min(list.saturating_sub(window));
        if to == had {
            return false;
        }
        self.panels[index].scrolled = to;
        // The pointer is on this panel: those opened from it close.
        self.hover(point);
        true
    }

    /// The rectangle of each of a panel's rows, top to bottom, where they
    /// are on the screen as it is scrolled: some, then, outside its window.
    #[must_use]
    pub fn rows(&self, panel: &Panel<A>) -> Vec<Rect> {
        let down = self.metrics.above.cast_signed() - panel.scrolled.cast_signed();
        let mut top = panel.origin.offset(0, down);
        panel
            .items
            .iter()
            .map(|item| {
                let height = self.row_height(item);
                let row = Rect::new(top, Size::new(self.metrics.width, height));
                top = top.offset(0, height.cast_signed());
                row
            })
            .collect()
    }

    /// Reports the pointer moving to `point`.
    ///
    /// The row under it is highlighted, and if that row has a submenu its
    /// panel opens. Panels that no longer lead to the pointer close. Moving
    /// off the menu altogether changes nothing, so a submenu stays open
    /// while the pointer crosses the gap to it.
    pub fn hover(&mut self, point: Point) {
        let Some((panel, row)) = self.locate(point) else {
            return;
        };
        self.panels.truncate(panel + 1);
        self.panels[panel].highlighted = row;
        self.panels[panel].keyed = false;
        let submenu = row.and_then(|row| match &self.panels[panel].items[row] {
            Item::Submenu { items, .. } => Some((row, items.clone())),
            _ => None,
        });
        if let Some((row, items)) = submenu {
            self.unfold(panel, row, items);
        }
    }

    /// Reports a key being pressed.
    ///
    /// The keys act on the outermost panel: the root, or the submenu the
    /// pointer or the keyboard last opened. Up and down go round its rows,
    /// passing over separators. Right goes into the submenu of the
    /// highlighted row and left comes back out. Enter chooses the row: an
    /// entry is activated, a submenu is gone into.
    #[must_use]
    pub fn key(&mut self, key: MenuKey) -> MenuOutcome<A> {
        let last = self.panels.len().saturating_sub(1);
        let highlighted = self.panels[last].highlighted;
        match key {
            MenuKey::Up | MenuKey::Down => {
                let down = key == MenuKey::Down;
                let panel = &mut self.panels[last];
                panel.keyed = true;
                let count = panel.items.len();
                // Where to look first: the row after or before the
                // highlighted one, or the first or last row of all.
                let from = match (highlighted, down) {
                    (Some(row), true) => row + 1,
                    (Some(row), false) => row + count - 1,
                    (None, true) => 0,
                    (None, false) => count.saturating_sub(1),
                };
                // Going all the way round comes back to the highlighted
                // row, so a row stays highlighted once one is.
                panel.highlighted = (0..count)
                    .map(|step| {
                        if down {
                            (from + step) % count
                        } else {
                            (from + count - step) % count
                        }
                    })
                    .find(|row| !matches!(panel.items[*row], Item::Separator));
                self.reveal();
            }
            MenuKey::Left => {
                if last > 0 {
                    self.panels.pop();
                }
            }
            MenuKey::Right | MenuKey::Enter => {
                let chosen = highlighted.map(|row| (row, self.panels[last].items[row].clone()));
                match chosen {
                    Some((_, Item::Entry { action, .. })) if key == MenuKey::Enter => {
                        return MenuOutcome::Activate(action);
                    }
                    Some((row, Item::Submenu { items, .. })) => {
                        self.unfold(last, row, items);
                        return self.key(MenuKey::Down);
                    }
                    _ => {}
                }
            }
        }
        MenuOutcome::Nothing
    }

    /// Opens the panel of `items` beside the row of a panel they belong to.
    fn unfold(&mut self, panel: usize, row: usize, items: Vec<Item<A>>) {
        let beside = self.rows(&self.panels[panel])[row];
        // As far from the row's edge as it lies over it.
        let width = self.metrics.width.saturating_sub(self.metrics.overlap);
        let width = width.cast_signed();
        let above = self.metrics.above.cast_signed();
        // Open to the right, or to the left if that would leave the area.
        let fits = beside.right() + i64::from(width) <= self.area.right();
        let x = if fits {
            beside.origin.offset(width, 0).x
        } else {
            beside.origin.offset(-width, 0).x
        };
        // Its first row level with the row it opens from.
        self.push(items, Point::new(x, beside.origin.offset(0, -above).y));
    }

    /// Reports a button press at `point`.
    #[must_use]
    pub fn press(&mut self, point: Point) -> MenuOutcome<A> {
        self.hover(point);
        match self.locate(point) {
            None => MenuOutcome::Dismiss,
            Some((panel, Some(row))) => match &self.panels[panel].items[row] {
                Item::Entry { action, .. } => MenuOutcome::Activate(action.clone()),
                _ => MenuOutcome::Nothing,
            },
            Some((_, None)) => MenuOutcome::Nothing,
        }
    }

    /// The panel and the row of the entry at `point`, if it is on one: a
    /// row that does something as it is chosen, not a submenu's or a
    /// separator.
    #[must_use]
    pub fn entry_at(&self, point: Point) -> Option<(usize, usize)> {
        let (panel, row) = self.locate(point)?;
        let row = row?;
        matches!(self.panels[panel].items[row], Item::Entry { .. }).then_some((panel, row))
    }

    /// The outermost panel under `point` and, if the point is on a row that
    /// can be chosen, that row.
    fn locate(&self, point: Point) -> Option<(usize, Option<usize>)> {
        let index = self
            .panels
            .iter()
            .rposition(|panel| self.panel_rect(panel).contains(point))?;
        let panel = &self.panels[index];
        let shown = self.panel_rect(panel);
        let top = i64::from(shown.origin.y) + i64::from(self.metrics.above);
        let foot = shown.bottom() - i64::from(self.metrics.below);
        // A row's part under the padding, scrolled there, is not on show.
        let within = (top..foot).contains(&i64::from(point.y));
        let row = self
            .rows(panel)
            .iter()
            .position(|row| within && row.contains(point))
            .filter(|row| !matches!(panel.items[*row], Item::Separator));
        Some((index, row))
    }

    fn push(&mut self, items: Vec<Item<A>>, at: Point) {
        let size = self.panel_size(&items);
        let fit = |wanted: i32, start: i32, end: i64, length: u32| {
            let last = (end - i64::from(length)).max(i64::from(start));
            i32::try_from(i64::from(wanted).clamp(i64::from(start), last)).unwrap_or(i32::MAX)
        };
        let origin = Point::new(
            fit(at.x, self.area.origin.x, self.area.right(), size.width),
            fit(at.y, self.area.origin.y, self.area.bottom(), size.height),
        );
        self.panels.push(Panel {
            origin,
            items,
            scrolled: 0,
            highlighted: None,
            keyed: false,
        });
    }

    fn panel_size(&self, items: &[Item<A>]) -> Size {
        let rows: u32 = items.iter().map(|item| self.row_height(item)).sum();
        let tall = rows
            .saturating_add(self.metrics.above)
            .saturating_add(self.metrics.below);
        Size::new(self.metrics.width, tall.min(self.area.size.height))
    }

    /// How tall `items` are, and the window they are shown through: the
    /// panel inside its padding.
    fn list_and_window(&self, items: &[Item<A>]) -> (u32, u32) {
        let list = items.iter().map(|item| self.row_height(item)).sum();
        let padding = self.metrics.above.saturating_add(self.metrics.below);
        let window = self.panel_size(items).height.saturating_sub(padding);
        (list, window)
    }

    /// Scrolls the outermost panel no further than it must for its
    /// highlighted row to be whole in its window.
    fn reveal(&mut self) {
        let last = self.panels.len().saturating_sub(1);
        let panel = &self.panels[last];
        let Some(row) = panel.highlighted else {
            return;
        };
        let (_, window) = self.list_and_window(&panel.items);
        let top: u32 = panel.items[..row]
            .iter()
            .map(|item| self.row_height(item))
            .sum();
        let foot = top.saturating_add(self.row_height(&panel.items[row]));
        let scrolled = panel.scrolled;
        self.panels[last].scrolled = if top < scrolled {
            top
        } else {
            scrolled.max(foot.saturating_sub(window))
        };
    }

    fn row_height(&self, item: &Item<A>) -> u32 {
        match item {
            Item::Separator => self.metrics.separator,
            _ => self.metrics.row,
        }
    }
}

/// Gives each entry of `items`, and of their submenus, the keys `keys`
/// says do the same as its action.
fn rekeyed<A>(items: &mut [Item<A>], keys: &impl Fn(&A) -> Vec<Keycap>) {
    for item in items {
        match item {
            Item::Entry {
                action, keys: had, ..
            } => *had = keys(action),
            Item::Submenu { items, .. } => rekeyed(items, keys),
            Item::Separator => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const METRICS: MenuMetrics = MenuMetrics {
        width: 200,
        row: 20,
        separator: 10,
        above: 4,
        below: 4,
        overlap: 0,
    };
    const AREA: Rect = Rect::new(Point::new(0, 0), Size::new(1000, 800));

    fn entry(label: &str) -> Item<&'static str> {
        Item::Entry {
            label: label.to_owned(),
            action: Box::leak(label.to_owned().into_boxed_str()),
            mark: Mark::Blank,
            keys: Vec::new(),
        }
    }

    /// Terminal / ---- / Session > (Reload, Quit) / About
    fn items() -> Vec<Item<&'static str>> {
        vec![
            entry("Terminal"),
            Item::Separator,
            Item::Submenu {
                label: "Session".to_owned(),
                items: vec![entry("Reload"), entry("Quit")],
                mark: Mark::Blank,
            },
            entry("About"),
        ]
    }

    fn open_at(x: i32, y: i32) -> Menu<&'static str> {
        Menu::open(items(), Point::new(x, y), AREA, METRICS)
    }

    /// The keys of each entry of `items`, and of their submenus, by label.
    fn keys_of(items: &[Item<&'static str>]) -> Vec<(String, Vec<Keycap>)> {
        items
            .iter()
            .flat_map(|item| match item {
                Item::Entry { label, keys, .. } => vec![(label.clone(), keys.clone())],
                Item::Submenu { items, .. } => keys_of(items),
                Item::Separator => Vec::new(),
            })
            .collect()
    }

    #[test]
    fn an_open_menu_is_given_its_keys_anew_in_every_panel_and_submenu() {
        let mut menu = open_at(100, 100);
        // The submenu open, as its own panel.
        menu.hover(Point::new(110, 100 + 4 + 20 + 10 + 5));
        assert_eq!(menu.panels().len(), 2);
        let quit = |action: &&str| {
            if *action == "Quit" {
                vec![Keycap::Text("Q".to_owned())]
            } else {
                Vec::new()
            }
        };
        menu.rekey(&quit);
        let q = vec![Keycap::Text("Q".to_owned())];
        let root = keys_of(menu.panels()[0].items());
        assert!(root.contains(&("Quit".to_owned(), q.clone())), "{root:?}");
        assert!(root.contains(&("Terminal".to_owned(), Vec::new())));
        let opened = keys_of(menu.panels()[1].items());
        assert_eq!(
            opened,
            [("Reload".to_owned(), Vec::new()), ("Quit".to_owned(), q)]
        );
    }

    fn rect(x: i32, y: i32, width: u32, height: u32) -> Rect {
        Rect::new(Point::new(x, y), Size::new(width, height))
    }

    #[test]
    fn a_menu_opens_as_one_panel_at_the_given_point() {
        let menu = open_at(100, 100);
        assert_eq!(menu.panels().len(), 1);
        let panel = &menu.panels()[0];
        assert_eq!(panel.items(), items());
        assert_eq!(panel.highlighted(), None);
        // Three rows of 20, one separator of 10, and 4 of padding each end.
        assert_eq!(menu.panel_rect(panel), rect(100, 100, 200, 78));
    }

    #[test]
    fn rows_are_stacked_inside_the_padding_and_separators_are_shorter() {
        let menu = open_at(100, 100);
        assert_eq!(
            menu.rows(&menu.panels()[0]),
            [
                rect(100, 104, 200, 20),
                rect(100, 124, 200, 10),
                rect(100, 134, 200, 20),
                rect(100, 154, 200, 20)
            ]
        );
    }

    #[test]
    fn the_room_above_and_below_the_rows_may_differ() {
        let metrics = MenuMetrics {
            above: 1,
            below: 9,
            ..METRICS
        };
        let menu = Menu::open(items(), Point::new(100, 100), AREA, metrics);
        let panel = &menu.panels()[0];
        assert_eq!(menu.panel_rect(panel), rect(100, 100, 200, 80));
        assert_eq!(menu.rows(panel)[0], rect(100, 101, 200, 20));
        assert_eq!(menu.rows(panel)[3], rect(100, 151, 200, 20));
    }

    #[test]
    fn a_menu_opened_near_an_edge_is_moved_to_stay_on_screen() {
        let menu = open_at(950, 790);
        assert_eq!(menu.panel_rect(&menu.panels()[0]), rect(800, 722, 200, 78));
        let menu = open_at(-50, -50);
        assert_eq!(menu.panel_rect(&menu.panels()[0]).origin, Point::new(0, 0));
    }

    #[test]
    fn a_menu_taller_than_the_area_starts_at_its_top() {
        let short = Rect::new(Point::new(0, 0), Size::new(1000, 50));
        let menu = Menu::open(items(), Point::new(10, 40), short, METRICS);
        assert_eq!(menu.panel_rect(&menu.panels()[0]).origin, Point::new(10, 0));
    }

    #[test]
    fn the_row_under_the_pointer_is_highlighted() {
        let mut menu = open_at(100, 100);
        menu.hover(Point::new(150, 110));
        assert_eq!(menu.panels()[0].highlighted(), Some(0));
        menu.hover(Point::new(150, 160));
        assert_eq!(menu.panels()[0].highlighted(), Some(3));
    }

    #[test]
    fn a_row_is_known_to_have_been_put_there_by_the_keyboard_or_by_the_pointer() {
        let mut menu = open_at(100, 100);
        menu.hover(Point::new(150, 110));
        assert!(!menu.panels()[0].keyed(), "by the pointer");
        let _ = menu.key(MenuKey::Down);
        assert!(menu.panels()[0].keyed(), "by the keyboard");
        menu.hover(Point::new(150, 110));
        assert!(!menu.panels()[0].keyed(), "by the pointer again");
    }

    #[test]
    fn separators_and_padding_are_not_highlighted() {
        let mut menu = open_at(100, 100);
        menu.hover(Point::new(150, 110));
        menu.hover(Point::new(150, 128));
        assert_eq!(menu.panels()[0].highlighted(), None, "on the separator");
        menu.hover(Point::new(150, 110));
        menu.hover(Point::new(150, 101));
        assert_eq!(menu.panels()[0].highlighted(), None, "in the padding");
    }

    #[test]
    fn hovering_a_submenu_row_opens_its_panel_beside_it() {
        let mut menu = open_at(100, 100);
        menu.hover(Point::new(150, 140));
        assert_eq!(menu.panels().len(), 2);
        let submenu = &menu.panels()[1];
        // To the right of the row, with its first row level with it.
        assert_eq!(menu.panel_rect(submenu), rect(300, 130, 200, 48));
        assert_eq!(submenu.items().len(), 2);
    }

    #[test]
    fn a_submenu_opens_to_the_left_when_there_is_no_room_on_the_right() {
        let mut menu = open_at(790, 100);
        menu.hover(Point::new(850, 140));
        assert_eq!(
            menu.panel_rect(&menu.panels()[1]).origin,
            Point::new(590, 130)
        );
    }

    #[test]
    fn a_submenu_lies_over_the_edge_of_its_menu_and_has_the_pointer_there() {
        let metrics = MenuMetrics {
            overlap: 4,
            ..METRICS
        };
        let mut menu = Menu::open(items(), Point::new(100, 100), AREA, metrics);
        menu.hover(Point::new(150, 140));
        let submenu = menu.panel_rect(&menu.panels()[1]);
        assert_eq!(submenu, rect(296, 130, 200, 48), "over the right edge");
        // Where both are, the pointer is on the submenu, which is over the
        // other: on its first row, and not on the row that opened it.
        menu.hover(Point::new(298, 140));
        assert_eq!(menu.panels().len(), 2);
        assert_eq!(menu.panels()[1].highlighted(), Some(0));

        let mut menu = Menu::open(items(), Point::new(790, 100), AREA, metrics);
        menu.hover(Point::new(850, 140));
        let submenu = menu.panel_rect(&menu.panels()[1]);
        assert_eq!(submenu.origin, Point::new(594, 130), "over the left edge");
    }

    #[test]
    fn a_submenu_stays_open_while_the_pointer_is_on_it_or_off_the_menu() {
        let mut menu = open_at(100, 100);
        menu.hover(Point::new(150, 140));
        menu.hover(Point::new(350, 140));
        assert_eq!(menu.panels().len(), 2);
        assert_eq!(menu.panels()[1].highlighted(), Some(0));
        assert_eq!(
            menu.panels()[0].highlighted(),
            Some(2),
            "the row it belongs to stays lit"
        );

        menu.hover(Point::new(700, 700));
        assert_eq!(
            menu.panels().len(),
            2,
            "moving off the menu changes nothing"
        );
    }

    #[test]
    fn a_submenu_closes_when_the_pointer_moves_to_another_row_of_its_parent() {
        let mut menu = open_at(100, 100);
        menu.hover(Point::new(150, 140));
        menu.hover(Point::new(150, 160));
        assert_eq!(menu.panels().len(), 1);
        assert_eq!(menu.panels()[0].highlighted(), Some(3));
    }

    #[test]
    fn pressing_an_entry_activates_it() {
        let mut menu = open_at(100, 100);
        assert_eq!(
            menu.press(Point::new(150, 110)),
            MenuOutcome::Activate("Terminal")
        );
    }

    #[test]
    fn pressing_an_entry_in_a_submenu_activates_it() {
        let mut menu = open_at(100, 100);
        menu.hover(Point::new(150, 140));
        assert_eq!(
            menu.press(Point::new(350, 160)),
            MenuOutcome::Activate("Quit")
        );
    }

    #[test]
    fn pressing_a_submenu_row_opens_it_and_keeps_the_menu() {
        let mut menu = open_at(100, 100);
        assert_eq!(menu.press(Point::new(150, 140)), MenuOutcome::Nothing);
        assert_eq!(menu.panels().len(), 2);
    }

    #[test]
    fn pressing_a_separator_or_the_padding_does_nothing() {
        let mut menu = open_at(100, 100);
        assert_eq!(menu.press(Point::new(150, 128)), MenuOutcome::Nothing);
        assert_eq!(menu.press(Point::new(150, 101)), MenuOutcome::Nothing);
    }

    #[test]
    fn pressing_outside_the_menu_dismisses_it() {
        let mut menu = open_at(100, 100);
        assert_eq!(menu.press(Point::new(50, 50)), MenuOutcome::Dismiss);
        assert_eq!(
            menu.press(Point::new(350, 140)),
            MenuOutcome::Dismiss,
            "no submenu is open there"
        );
    }

    fn highlights(menu: &Menu<&'static str>) -> Vec<Option<usize>> {
        menu.panels().iter().map(Panel::highlighted).collect()
    }

    fn keys(menu: &mut Menu<&'static str>, keys: &[MenuKey]) -> MenuOutcome<&'static str> {
        keys.iter()
            .map(|key| menu.key(*key))
            .last()
            .unwrap_or(MenuOutcome::Nothing)
    }

    #[test]
    fn down_goes_to_the_first_row_then_on_past_separators_and_round() {
        let mut menu = open_at(100, 100);
        assert_eq!(menu.key(MenuKey::Down), MenuOutcome::Nothing);
        assert_eq!(highlights(&menu), [Some(0)]);
        let _ = menu.key(MenuKey::Down);
        assert_eq!(highlights(&menu), [Some(2)]);
        let _ = keys(&mut menu, &[MenuKey::Down, MenuKey::Down]);
        assert_eq!(highlights(&menu), [Some(0)]);
    }

    #[test]
    fn up_goes_to_the_last_row_then_back_past_separators_and_round() {
        let mut menu = open_at(100, 100);
        let _ = menu.key(MenuKey::Up);
        assert_eq!(highlights(&menu), [Some(3)]);
        let _ = keys(&mut menu, &[MenuKey::Up, MenuKey::Up]);
        assert_eq!(highlights(&menu), [Some(0)]);
        let _ = menu.key(MenuKey::Up);
        assert_eq!(highlights(&menu), [Some(3)]);
    }

    #[test]
    fn the_keys_carry_on_from_the_row_the_pointer_is_on() {
        let mut menu = open_at(100, 100);
        menu.hover(Point::new(110, 160));
        assert_eq!(highlights(&menu), [Some(3)]);
        let _ = menu.key(MenuKey::Up);
        assert_eq!(highlights(&menu), [Some(2)]);
    }

    #[test]
    fn enter_activates_the_highlighted_entry() {
        let mut menu = open_at(100, 100);
        assert_eq!(menu.key(MenuKey::Enter), MenuOutcome::Nothing);
        assert_eq!(
            keys(&mut menu, &[MenuKey::Down, MenuKey::Enter]),
            MenuOutcome::Activate("Terminal")
        );
    }

    #[test]
    fn right_does_not_activate_an_entry() {
        let mut menu = open_at(100, 100);
        assert_eq!(
            keys(&mut menu, &[MenuKey::Down, MenuKey::Right]),
            MenuOutcome::Nothing
        );
        assert_eq!(highlights(&menu), [Some(0)]);
    }

    #[test]
    fn right_and_enter_go_into_a_submenu_at_its_first_row() {
        for into in [MenuKey::Right, MenuKey::Enter] {
            let mut menu = open_at(100, 100);
            let outcome = keys(&mut menu, &[MenuKey::Down, MenuKey::Down, into]);
            assert_eq!(outcome, MenuOutcome::Nothing);
            assert_eq!(highlights(&menu), [Some(2), Some(0)]);
            assert_eq!(
                menu.panel_rect(&menu.panels()[1]),
                rect(300, 130, 200, 48),
                "where the pointer would have opened it"
            );
            assert_eq!(
                keys(&mut menu, &[MenuKey::Down, MenuKey::Enter]),
                MenuOutcome::Activate("Quit")
            );
        }
    }

    #[test]
    fn up_and_down_stay_in_the_submenu_that_is_open() {
        let mut menu = open_at(100, 100);
        let into = [MenuKey::Up, MenuKey::Up, MenuKey::Right];
        let _ = keys(&mut menu, &into);
        let _ = keys(&mut menu, &[MenuKey::Down, MenuKey::Down, MenuKey::Down]);
        assert_eq!(highlights(&menu), [Some(2), Some(1)]);
    }

    #[test]
    fn left_comes_out_of_a_submenu_to_the_row_it_belongs_to() {
        let mut menu = open_at(100, 100);
        let _ = keys(&mut menu, &[MenuKey::Up, MenuKey::Up, MenuKey::Right]);
        assert_eq!(menu.key(MenuKey::Left), MenuOutcome::Nothing);
        assert_eq!(highlights(&menu), [Some(2)]);
        let _ = menu.key(MenuKey::Left);
        assert_eq!(highlights(&menu), [Some(2)], "the root stays");
    }

    #[test]
    fn the_keys_go_into_a_submenu_the_pointer_opened() {
        let mut menu = open_at(100, 100);
        menu.hover(Point::new(110, 140));
        assert_eq!(highlights(&menu), [Some(2), None]);
        let _ = menu.key(MenuKey::Down);
        assert_eq!(highlights(&menu), [Some(2), Some(0)]);
    }

    #[test]
    fn the_keys_find_nothing_to_highlight_in_a_menu_with_nothing_to_choose() {
        for items in [Vec::new(), vec![Item::Separator]] {
            let mut menu = Menu::<&str>::open(items, Point::new(0, 0), AREA, METRICS);
            let all = [
                MenuKey::Down,
                MenuKey::Up,
                MenuKey::Right,
                MenuKey::Left,
                MenuKey::Enter,
            ];
            assert_eq!(keys(&mut menu, &all), MenuOutcome::Nothing);
            assert_eq!(highlights(&menu), [None]);
        }
    }

    /// An area 384 tall, as 768 pixels at a scale of 2, and a menu of 20
    /// entries, 408 tall with its padding: taller than it.
    const SHORT: Rect = Rect::new(Point::new(0, 0), Size::new(683, 384));

    fn long() -> Vec<Item<&'static str>> {
        let labels = (0..20).map(|n| Box::leak(format!("Row {n}").into_boxed_str()));
        labels.map(|label| entry(label)).collect()
    }

    /// Whether row `row` of panel `panel` is whole within the panel's
    /// window: inside its padding, above and below.
    fn whole(menu: &Menu<&'static str>, panel: usize, row: usize) -> bool {
        let shown = menu.panel_rect(&menu.panels()[panel]);
        let place = menu.rows(&menu.panels()[panel])[row];
        let top = i64::from(shown.origin.y) + i64::from(METRICS.above);
        let foot = shown.bottom() - i64::from(METRICS.below);
        i64::from(place.origin.y) >= top && place.bottom() <= foot
    }

    #[test]
    fn a_menu_taller_than_its_area_is_as_tall_as_it_and_scrolls_to_the_row_the_keyboard_is_on() {
        let mut menu = Menu::open(long(), Point::new(0, 0), SHORT, METRICS);
        assert_eq!(menu.panel_rect(&menu.panels()[0]), rect(0, 0, 200, 384));
        assert!(whole(&menu, 0, 0));
        assert!(!whole(&menu, 0, 19), "all of it is on the screen at first");
        // Up from nothing goes to the last row, which is scrolled to.
        let _ = menu.key(MenuKey::Up);
        assert_eq!(highlights(&menu), [Some(19)]);
        assert!(whole(&menu, 0, 19));
        assert!(!whole(&menu, 0, 0));
        // And round from it to the first, which is scrolled back to.
        let _ = menu.key(MenuKey::Down);
        assert_eq!(highlights(&menu), [Some(0)]);
        assert!(whole(&menu, 0, 0));
        // Every row is reached, each whole as it is.
        for row in 1..20 {
            let _ = menu.key(MenuKey::Down);
            assert!(whole(&menu, 0, row), "row {row}");
        }
    }

    #[test]
    fn a_menu_that_fits_its_area_is_not_scrolled() {
        let mut menu = open_at(100, 100);
        let before = menu.rows(&menu.panels()[0]);
        assert!(!menu.scroll(Point::new(110, 110), 50));
        assert_eq!(menu.rows(&menu.panels()[0]), before);
        assert_eq!(menu.scrolled(&menu.panels()[0]), None);
    }

    #[test]
    fn the_wheel_scrolls_the_panel_under_it_no_further_than_its_ends() {
        let mut menu = Menu::open(long(), Point::new(0, 0), SHORT, METRICS);
        let at = Point::new(10, 200);
        assert!(menu.scroll(at, 10));
        assert_eq!(menu.scrolled(&menu.panels()[0]), Some((10, 400, 376)));
        assert_eq!(menu.rows(&menu.panels()[0])[0].origin.y, 4 - 10);
        // No further than its end: 400 rows in a window of 376.
        assert!(menu.scroll(at, 1000));
        assert_eq!(menu.scrolled(&menu.panels()[0]), Some((24, 400, 376)));
        assert!(whole(&menu, 0, 19));
        assert!(!menu.scroll(at, 1), "nothing further to go");
        // Nor back past its top.
        assert!(menu.scroll(at, -1000));
        assert_eq!(menu.scrolled(&menu.panels()[0]), Some((0, 400, 376)));
        // Off the menu, the wheel scrolls nothing.
        assert!(!menu.scroll(Point::new(600, 200), 10));
    }

    #[test]
    fn the_row_under_the_pointer_is_the_one_scrolled_to_it() {
        let mut menu = Menu::open(long(), Point::new(0, 0), SHORT, METRICS);
        let at = Point::new(10, 4 + 5);
        menu.hover(at);
        assert_eq!(highlights(&menu), [Some(0)]);
        assert!(menu.scroll(at, 20));
        assert_eq!(highlights(&menu), [Some(1)]);
        assert_eq!(menu.press(at), MenuOutcome::Activate("Row 1"));
    }

    #[test]
    fn a_row_scrolled_under_the_padding_takes_no_press() {
        let mut menu = Menu::open(long(), Point::new(0, 0), SHORT, METRICS);
        assert!(menu.scroll(Point::new(10, 200), 10));
        // Row 0 is from -6 to 14: its part above the padding's foot, at
        // 4, is under the padding, and is the menu's but no row's.
        assert_eq!(menu.press(Point::new(10, 2)), MenuOutcome::Nothing);
        assert_eq!(menu.entry_at(Point::new(10, 2)), None);
        // At the foot likewise: the padding from 380, under row 19's
        // place had it been whole.
        assert_eq!(menu.press(Point::new(10, 382)), MenuOutcome::Nothing);
    }

    #[test]
    fn scrolling_a_panel_closes_the_submenu_opened_from_it() {
        let mut items = long();
        items[2] = Item::Submenu {
            label: "More".to_owned(),
            items: long(),
            mark: Mark::Blank,
        };
        let mut menu = Menu::open(items, Point::new(0, 0), SHORT, METRICS);
        menu.hover(Point::new(10, 4 + 40 + 5));
        assert_eq!(menu.panels().len(), 2);
        // The submenu is as tall as the area too.
        assert_eq!(menu.panel_rect(&menu.panels()[1]).size.height, 384);
        // Scrolling the submenu keeps it open; the root, closes it.
        assert!(menu.scroll(Point::new(210, 200), 10));
        assert_eq!(menu.panels().len(), 2);
        assert!(menu.scroll(Point::new(10, 300), 10));
        assert_eq!(menu.panels().len(), 1);
    }

    #[test]
    fn an_empty_menu_is_just_its_padding() {
        let menu: Menu<&str> = Menu::open(Vec::new(), Point::new(10, 10), AREA, METRICS);
        assert_eq!(menu.panel_rect(&menu.panels()[0]), rect(10, 10, 200, 8));
        assert_eq!(menu.rows(&menu.panels()[0]), []);
    }
}
