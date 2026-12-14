//! The View menu (ADR 138): a button at the end of the row of controls,
//! its sign and its word, which opens a menu hanging under it, titled
//! View. In the view of the resources, it holds how the graphs are shown:
//! List or Grid, the one shown ticked, and Show as tables, ticked while it
//! is on; and, apart from them, how often the machine is read: every
//! second, two or five, the one chosen ticked (ADR 139). In the view of
//! the processes, which has no graphs to show otherwise, it holds the
//! paces alone, the one chosen kept for both.
//! Where two graphs cannot stand side by side, the graphs are a list
//! whatever was chosen, and the menu says so: List is ticked, and Grid
//! takes nothing until the window is wide enough again, saying why after
//! its word, the choice kept, so that the menu never ticks what is not
//! shown (ADR 138).
//! It is drawn in the window's own picture, as the question is, so that
//! nothing of it waits on the compositor.
//!
//! Enter, Space or Down on the button opens it with the keyboard on the
//! layout chosen, or in the view of the processes on the pace; Up, Down, Home and End walk it, Enter or Space choose
//! and close it, the keyboard back on the button, as Escape does; a press
//! of the pointer chooses as it is let go on a row, and one anywhere off
//! it closes it and does nothing else. Tab closes it and goes on from the
//! button. `g` still shows the graphs as tables, or as graphs again, the
//! menu open or not.

use omorfos_icons::Sign;
use omorfos_shell::typing::Key;
use omorfos_ui::field::{Reach, Way};
use omorfos_ui::{Area, Canvas, Scale, menu};

use super::{Button, Layout, MenuRow, Pace, Pane, Shown, Stop, Target, View, signs};

/// How far under the button the menu hangs, as a submenu lies over the
/// menu it opens from (DESIGN.md, "Icons").
const UNDER: u32 = 4;

/// The rows of the menu, by their places: List, Grid, Show as tables, and
/// the first of the paces; and the places among its words of why Grid
/// takes nothing, and of the first pace.
const TABLES: usize = 2;
const PACES: usize = 3;
const NARROW: usize = 3;
const PACES_SAID: usize = 4;

/// The sign before each row's words, by its place.
const SIGNS: [Sign; 6] = [
    Sign::Rows,
    Sign::Grid,
    Sign::Table,
    Sign::Reload,
    Sign::Reload,
    Sign::Reload,
];

/// What the menu's rows say, as the window is now: whether the rows of
/// the graphs are shown, the layout shown, whether two graphs can stand
/// side by side, whether the graphs are shown as tables, and how often the
/// machine is read.
#[derive(Debug, Clone, Copy)]
struct Rows {
    graphs: bool,
    shown: Layout,
    fits: bool,
    tables: bool,
    pace: Pace,
}

/// The menu's rows, saying `labels`, as `rows` says: the layout shown
/// ticked, Grid taking nothing where two graphs cannot stand side by side,
/// and saying why, Show as tables, ticked while it is on, apart from them,
/// and the paces, apart again where the rows of the graphs are shown, the
/// one chosen ticked.
fn entries(labels: &[String; 7], rows: Rows) -> [menu::Entry<'_>; 6] {
    let narrow = labels[NARROW].as_str();
    let laid_as = |layout| menu::Entry {
        label: &labels[usize::from(layout == Layout::Grid)],
        on: rows.shown == layout,
        apart: false,
        disabled: (layout == Layout::Grid && !rows.fits).then_some(narrow),
    };
    let paced = |place: usize| menu::Entry {
        label: &labels[PACES_SAID + place],
        on: Pace::ALL[place] == rows.pace,
        apart: place == 0 && rows.graphs,
        disabled: None,
    };
    [
        laid_as(Layout::List),
        laid_as(Layout::Grid),
        menu::Entry {
            label: &labels[TABLES],
            on: rows.tables,
            apart: true,
            disabled: None,
        },
        paced(0),
        paced(1),
        paced(2),
    ]
}

impl Pane {
    /// What the menu's rows say now.
    fn rows(&self) -> Rows {
        Rows {
            graphs: self.view == View::Resources,
            shown: self.shown_layout(),
            fits: self.grid_fits(),
            tables: self.shown == Shown::Tables,
            pace: self.pace,
        }
    }

    /// The menu's rows now, all of them, of which those from
    /// [`Pane::first_row`] are shown.
    fn menu_entries(&self) -> [menu::Entry<'_>; 6] {
        entries(&self.menu_labels, self.rows())
    }

    /// The place of the first of the menu's rows shown: all of them in the
    /// view of the resources, and in the other the paces alone.
    const fn first_row(&self) -> usize {
        match self.view {
            View::Resources => 0,
            View::Processes => PACES,
        }
    }

    /// Opens the menu, the keyboard on the button, and, where it was
    /// opened from the keyboard, `keyed`, on the layout shown, or in the
    /// view of the processes on the pace chosen.
    pub(super) fn open_menu(&mut self, keyed: bool) {
        let chosen = match self.view {
            View::Resources => {
                let shown = self.shown_layout();
                Layout::ALL.iter().position(|each| *each == shown)
            }
            View::Processes => Pace::ALL.iter().position(|each| *each == self.pace),
        };
        let chosen = chosen.unwrap_or(0);
        self.menu = Some(if keyed {
            menu::Viewing::keyed_on(chosen)
        } else {
            menu::Viewing::default()
        });
        self.focus = Stop::View;
        self.stale = true;
    }

    /// Closes the menu, if it is open, the keyboard back on its button.
    pub(super) fn close_menu(&mut self) {
        if self.menu.take().is_some() {
            self.focus = Stop::View;
            self.stale = true;
        }
        self.menu_laid = None;
    }

    /// Does what the row of the menu at `place` among those shown does,
    /// and closes it.
    fn choose_row(&mut self, place: usize) {
        match place + self.first_row() {
            TABLES => self.show_tables(),
            place if place >= PACES => self.pace_at(place - PACES),
            place => self.arrange(place),
        }
        self.close_menu();
    }

    /// Does what `key` does with the keyboard on the View button: Enter,
    /// Space, `pressing`, or Down opens its menu with the keyboard in it.
    pub(super) fn view_key(&mut self, key: &Key, pressing: bool) {
        if pressing || *key == Key::Down {
            self.open_menu(true);
        }
    }

    /// Does what `key` does while the menu is open, Enter or Space being
    /// `pressing`: says whether it was the menu's, as every key is but Tab,
    /// which closes it and goes on from the button, and `g`, which is the
    /// window's.
    pub(super) fn menu_key(&mut self, key: &Key, pressing: bool) -> bool {
        let Some(mut viewing) = self.menu else {
            return false;
        };
        let menu_key = match key {
            _ if pressing => menu::Key::Choose,
            Key::Up => menu::Key::Up,
            Key::Down => menu::Key::Down,
            Key::Move {
                way: Way::Back,
                reach: Reach::Line,
                ..
            } => menu::Key::Home,
            Key::Move {
                way: Way::On,
                reach: Reach::Line,
                ..
            } => menu::Key::End,
            Key::Escape => {
                self.close_menu();
                return true;
            }
            Key::Next | Key::Previous => {
                self.close_menu();
                return false;
            }
            Key::Typed(typed) if typed.eq_ignore_ascii_case("g") => return false,
            _ => return true,
        };
        let was = viewing;
        let keyed = viewing.key(menu_key, &self.menu_entries()[self.first_row()..]);
        self.menu = Some(viewing);
        self.stale |= viewing != was;
        if let menu::Keyed::Chose(place) = keyed {
            self.choose_row(place);
        }
        true
    }

    /// Takes in a press of the pointer's left button going down,
    /// `pressed`, or up on `target`, while the menu is open: a row is
    /// chosen as it is let go on it; a press off it closes it, and is
    /// nothing else, the button's own too. Says whether the menu was open.
    pub(super) fn menu_click(&mut self, target: Target, pressed: bool) -> bool {
        let Some(viewing) = self.menu.as_mut() else {
            return false;
        };
        let on = match target {
            Target::Menu(on) => on,
            // The press that closes it is not one on what it is over, whose
            // release finds nothing pressed.
            _ if pressed => {
                self.close_menu();
                return true;
            }
            _ => None,
        };
        let held = std::mem::replace(&mut viewing.pressed, on.filter(|_| pressed));
        if !pressed
            && held == on
            && let Some(place) = on
        {
            self.choose_row(place);
        }
        true
    }

    /// Takes in that the pointer is on `target`: a row of the menu it is
    /// on is lit, and raised.
    pub(super) fn menu_hover(&mut self, target: Target) {
        let (Some(viewing), Target::Menu(on)) = (self.menu.as_mut(), target) else {
            return;
        };
        let was = *viewing;
        viewing.point(on);
        self.stale |= *viewing != was;
    }

    /// What of the menu the point `(x, y)` is on, if it is open and the
    /// point is on it.
    pub(super) fn menu_target(&self, (x, y): (i32, i32)) -> Option<Target> {
        let ((left, top, wide, tall), laid) = self.menu_laid.as_ref()?;
        let inside = (*left..left.saturating_add_unsigned(*wide)).contains(&x)
            && (*top..top.saturating_add_unsigned(*tall)).contains(&y);
        inside.then(|| Target::Menu(menu::hit(laid, (x - left, y - top))))
    }

    /// Paints the View button over `area` at `scale`, the keyboard's or the
    /// pointer's as the window's buttons are.
    pub(super) fn paint_view(&mut self, canvas: &mut Canvas, area: Area, scale: Scale) {
        let label = self.words.say("window-view", &[]);
        let states = self.button_states(Stop::View, Target::View);
        let button = Button {
            label: &label,
            sign: Some(Sign::Menu),
            danger: false,
        };
        self.paint_button(canvas, (&button, area), states, scale);
    }

    /// Paints the menu, if it is open, hanging under the View button at
    /// `button`, its right edge under the button's, in a window `size`
    /// large, at `scale`; and says where it is.
    pub(super) fn paint_menu(
        &mut self,
        canvas: &mut Canvas,
        (button, size): (Area, (u32, u32)),
        scale: Scale,
    ) -> Option<Area> {
        let viewing = self.menu?;
        let heading = self.words.say("window-view", &[]);
        let first = self.first_row();
        let entries = entries(&self.menu_labels, self.rows());
        let model = menu::Model {
            heading: &heading,
            entries: &entries[first..],
        };
        let laid = menu::lay_out(&mut self.text, &self.theme, &model);
        let (left, top, wide, tall) = button;
        let right = left.saturating_add_unsigned(wide);
        let (width, height) = laid.size;
        // Within the window, under the button, or over it where there is
        // no room under it.
        let at_most = |room: u32, length: u32| room.saturating_sub(length).cast_signed();
        let x = right
            .saturating_sub_unsigned(width)
            .clamp(0, at_most(size.0, width));
        let under = top.saturating_add_unsigned(tall + UNDER);
        let y = under.min(at_most(size.1, height)).max(0);
        let signs = menu::paint(
            canvas,
            &mut self.text,
            &self.theme,
            (&model, &laid),
            (&viewing, (x, y)),
        );
        for (each, sign) in signs.into_iter().zip(SIGNS.into_iter().skip(first)) {
            let (left, top, ..) = each.sign;
            signs::draw(
                (&mut self.icons, &mut *canvas),
                sign,
                (left, top),
                (each.color, scale),
            );
            if let Some((left, top, ..)) = each.tick {
                let sign_in = (&mut self.icons, &mut *canvas);
                signs::draw(sign_in, Sign::Tick, (left, top), (each.color, scale));
            }
        }
        let area = (x, y, width, height);
        self.menu_laid = Some((area, laid));
        Some(area)
    }

    /// What a screen reader is to be told of the menu, if it is open: each
    /// row by its words, whether it is chosen or on and whether it takes
    /// nothing for now, and why, and the row the keyboard is on, where it
    /// is on one.
    pub(super) fn told_menu(&self) -> (Vec<MenuRow>, Option<String>) {
        let Some(viewing) = self.menu else {
            return (Vec::new(), None);
        };
        let entries = self.menu_entries();
        let heading = self.words.say("window-view", &[]);
        let model = menu::Model {
            heading: &heading,
            entries: &entries[self.first_row()..],
        };
        let told = menu::told(&model, &viewing);
        let rows = told.entries.iter().map(|entry| MenuRow {
            label: entry.label.to_owned(),
            on: entry.on,
            disabled: entry.disabled.map(str::to_owned),
        });
        (rows.collect(), told.keyboard.map(str::to_owned))
    }
}
