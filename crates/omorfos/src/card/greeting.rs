//! The welcome card as the compositor shows it (ADR 126): asked for, it is
//! made from what is offered and drawn in the middle of the screen it was
//! asked on, on glass as the cards are; the keyboard and the pointer go to
//! it while it is shown; and a choice on it is saved to `config.yaml`.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use omorfos_config::{Config, Part, States, Theme};
use omorfos_core::geometry::{Point as DomainPoint, Rect, Size as DomainSize};
use smithay::backend::renderer::{ImportAll, ImportMem, Renderer, Texture};
use smithay::input::keyboard::Keysym;
use smithay::utils::{Logical, Point, Rectangle};

use crate::Scale;
use crate::bridge;
use crate::card::welcome::{Card, Choice, Key, Outcome};
use crate::compositor::{Compositor, Element, NOTICE_MARGIN, Painted, View, logical};
use crate::glass::{self, Pane};
use crate::paint::Motion;
use crate::shadows::Shadowing;
use crate::tips::Tip;

/// The welcome card: open, while it is asked for, and painted; and what
/// outlives it.
#[derive(Debug, Default)]
pub(crate) struct WelcomeCard {
    /// The card, while it is asked for.
    pub(crate) open: Option<Open>,
    pub(crate) shown: Option<Welcomed>,
    /// Whether the press that put it away, beside it, is still held, so
    /// that letting it go reaches no window either.
    pub(crate) put_away_by: bool,
    /// The file whose being there says it has been closed, in the session's
    /// state directory, once a backend has said where that is: then it is
    /// not shown at a login again (ADR 126).
    pub(crate) marked: Option<PathBuf>,
    /// All of what of it is cut short the pointer or the keyboard is on,
    /// while it is; and whether that was put away, by Escape, until neither
    /// is on it (finding 1 of the review of the three cards).
    tip: Option<Tip>,
    away: bool,
}

impl WelcomeCard {
    /// It, its tooltip over it, as see-through as `opacity` says; and their
    /// glass: where it is drawn, over everything, or `behind` the windows,
    /// as it is while it has stepped aside.
    pub(crate) fn elements<R>(
        &self,
        renderer: &mut R,
        (view, opacity, behind): (View, f32, bool),
        (elements, panes): (&mut Vec<Element<R>>, &mut Vec<Pane>),
    ) where
        R: Renderer + ImportAll + ImportMem,
        R::TextureId: Clone + Texture + Send + 'static,
    {
        let Some(shown) = &self.shown else {
            return;
        };
        if self.aside() != behind {
            return;
        }
        let tip = self.tip.as_ref();
        let glass = tip.and_then(|tip| tip.element(renderer, view, "welcome's tooltip", elements));
        if let Some(shadow) = tip.and_then(Tip::shadow) {
            shadow.elements(renderer, opacity, view, elements);
        }
        panes.extend(glass.map(|pane| pane.under(elements.len())));
        shown.elements(renderer, view, opacity, (elements, panes));
    }

    /// Whether it has stepped aside, behind the windows.
    pub(crate) fn aside(&self) -> bool {
        self.open.as_ref().is_some_and(|open| open.aside)
    }

    /// All of what of it cut short is shown, a line each; empty where none.
    pub(crate) fn tooltip(&self) -> &[String] {
        self.tip.as_ref().map_or(&[], |tip| tip.says.as_slice())
    }
}

/// The welcome card while it is asked for: where, the card, which keeps
/// its step and its choices while it is shown, and the wallpapers it
/// offers.
#[derive(Debug)]
pub(crate) struct Open {
    /// Where the pointer was when it was asked for: it is shown on the
    /// screen there.
    at: Point<f64, Logical>,
    card: Card,
    offered: crate::welcome::Offered,
    /// Whether it is to be painted again, as what is on it has changed.
    stale: bool,
    /// Whether it has stepped aside for what a binding opened, behind the
    /// windows, keeping its step, with neither the keyboard nor the
    /// pointer, until a press on it or `show_welcome` takes it back
    /// (finding 4 of the review of the three cards).
    aside: bool,
    /// How far it is moved up, where it is taller than its screen, so that
    /// what is under it is seen (finding 9 of the review of the three
    /// cards); and whether it is to move as little as keeps what the
    /// keyboard is on in sight, as a key has moved it.
    scrolled: f64,
    follow: bool,
    /// When, by the animation's clock, its dots began on their way to the
    /// step it went to, while they are.
    dots_since: Option<Duration>,
}

/// How long the dots of the welcome card take from one step to the next.
const DOTS_FOR: Duration = Duration::from_millis(240);

/// The welcome card painted: where it is, and as what.
#[derive(Debug)]
pub(crate) struct Welcomed {
    pub(crate) area: Rect,
    pixels: Painted,
    shadow: Option<Shadowing>,
    theme: Theme,
    scale: Scale,
    within: Rectangle<i32, Logical>,
}

impl Welcomed {
    /// It, then the shadow under it, as see-through as `opacity` says;
    /// and its glass, as the cards' is.
    fn elements<R>(
        &self,
        renderer: &mut R,
        view: View,
        opacity: f32,
        (elements, panes): (&mut Vec<Element<R>>, &mut Vec<Pane>),
    ) where
        R: Renderer + ImportAll + ImportMem,
        R::TextureId: Clone + Texture + Send + 'static,
    {
        let at = Point::<i32, Logical>::from((self.area.origin.x, self.area.origin.y));
        elements.extend(self.pixels.element(renderer, at.to_f64(), view, opacity));
        let glass = elements.len();
        if let Some(shadow) = &self.shadow {
            shadow.elements(renderer, opacity, view, elements);
        }
        let style = self.theme.style(Part::About, States::NONE);
        let at = (glass::key(&"welcome"), glass, elements.len());
        panes.extend(Pane::of(&style, (logical(self.area), view), at, opacity));
    }

    /// Where `point` is on it, in units of layout from its corner.
    fn local(&self, point: DomainPoint) -> (i32, i32) {
        (point.x - self.area.origin.x, point.y - self.area.origin.y)
    }
}

/// What a key is to the card: Tab back round it with Shift held, as
/// `shifted` says.
fn key_of(keysym: Keysym, shifted: bool) -> Option<Key> {
    match keysym {
        Keysym::Escape => Some(Key::Escape),
        Keysym::Return | Keysym::KP_Enter | Keysym::space => Some(Key::Enter),
        Keysym::Tab if !shifted => Some(Key::Next),
        Keysym::Tab | Keysym::ISO_Left_Tab => Some(Key::Back),
        Keysym::Left | Keysym::KP_Left => Some(Key::Left),
        Keysym::Right | Keysym::KP_Right => Some(Key::Right),
        Keysym::Up | Keysym::KP_Up => Some(Key::Up),
        Keysym::Down | Keysym::KP_Down => Some(Key::Down),
        _ => None,
    }
}

impl Compositor {
    /// Shows the welcome card, made from what is offered now, in the middle
    /// of the screen the pointer is on, unless the session is locked; asked
    /// for while it is shown, it stays, so that a step half done is not
    /// lost.
    pub(crate) fn show_welcome(&mut self) {
        if self.is_locked() {
            return;
        }
        // Shown already, it is taken back from where it stepped aside.
        if let Some(open) = self.cards.welcome.open.as_mut() {
            open.aside = false;
            return;
        }
        let config = self.store.current();
        let (config_dirs, data) = &self.applications_places();
        let locales = self.called.locales();
        let places = ((config_dirs.as_slice(), data.as_slice()), locales);
        let (shown, offered) = crate::welcome::shown(config, &self.words, places);
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let picture = config.general.wallpaper.picture.as_ref();
        let in_use = crate::welcome::in_use(picture, &offered, home.as_deref());
        let said = crate::welcome::said(&self.words);
        let card = Card::new(said, shown, (in_use, config.general.appearance.scheme));
        self.cards.welcome.open = Some(Open {
            at: self.pointer_location,
            card,
            offered,
            stale: true,
            aside: false,
            scrolled: 0.0,
            follow: false,
            dots_since: None,
        });
    }

    /// When the welcome card is to be drawn again of itself: a frame on,
    /// while its dots are on their way from one step to the next.
    pub(crate) fn welcome_due(&self) -> Option<Instant> {
        let open = self.cards.welcome.open.as_ref();
        let moving = open.is_some_and(|open| open.card.moving());
        let epoch = self.animation.epoch.filter(|_| moving);
        epoch.map(|epoch| epoch + self.animation.clock + Motion::FRAME)
    }

    /// Whether the welcome card has the keyboard and the pointer: shown,
    /// and not stepped aside.
    pub(crate) fn welcome_holds(&self) -> bool {
        self.cards
            .welcome
            .open
            .as_ref()
            .is_some_and(|open| !open.aside)
    }

    /// Has the welcome card, where it is shown, step aside for what a
    /// binding opens, so that it has the keyboard (finding 4 of the review
    /// of the three cards).
    pub(crate) fn welcome_step_aside(&mut self) {
        let welcome = &mut self.cards.welcome;
        welcome.open.iter_mut().for_each(|open| open.aside = true);
        welcome.tip = None;
    }

    /// Whether a press at `position`, `pressed`, on nothing but the
    /// desktop, is on the welcome card stepped aside, which takes it back;
    /// it is taken.
    pub(crate) fn welcome_taken_back(&mut self, position: DomainPoint, pressed: bool) -> bool {
        let on = pressed && self.cards.welcome.aside() && self.on_welcome(position).is_some();
        if on {
            self.cards
                .welcome
                .open
                .iter_mut()
                .for_each(|open| open.aside = false);
        }
        on
    }

    /// Brings the welcome card up to date: painted again where what is on
    /// it, the theme or the screen has changed, and gone once it is no
    /// longer asked for, or there is no screen to show it on.
    pub(crate) fn repaint_welcome(&mut self, config: &Config) {
        let at = self.cards.welcome.open.as_ref().map(|open| open.at);
        let screen = at.and_then(|at| self.head_at(at).or(self.primary_head()));
        let screen = screen.map(|screen| (screen.area(), screen.scale));
        let clock = self.animation.clock;
        let welcome = &mut self.cards.welcome;
        let Some(((within, scale), open)) = screen.zip(welcome.open.as_mut()) else {
            welcome.open = None;
            welcome.shown = None;
            welcome.tip = None;
            return;
        };
        let theme = &config.theme;
        let appearance = &config.general.appearance;
        // The keys as they are bound now, as `keys.yaml` changes while it is
        // shown (#148).
        open.stale |= open.card.rebound(crate::welcome::rows(config, &self.words));
        open.stale |= open.card.name_keys(appearance.key_names);
        open.stale |= open.card.draw_in(config.scheme);
        let across = (within.size.w.unsigned_abs(), NOTICE_MARGIN);
        open.stale |= open.card.measure(&mut self.text, theme, across);
        // Its dots on their way from one step to the next, at once where
        // motion is reduced.
        if open.card.moving() {
            let since = *open.dots_since.get_or_insert(clock);
            let gone = clock.saturating_sub(since).as_secs_f32() / DOTS_FOR.as_secs_f32();
            let along = if appearance.reduce_motion { 1.0 } else { gone };
            open.stale |= open.card.dots_along(along);
            open.dots_since = open.card.moving().then_some(since);
        }
        open.stale |= open.card.buttons(appearance.buttons);
        let same = welcome.shown.as_ref().is_some_and(|shown| {
            shown.theme == *theme && shown.scale == scale && shown.within == within
        });
        if same && !open.stale {
            return;
        }
        open.stale = false;
        let naming = bridge::KeyWords::new(appearance.key_names, &self.words);
        let tools = (&mut self.text, &mut self.switch.icons, &naming);
        let (canvas, cuts) = open.card.paint(tools, theme, scale);
        open.card.cut(cuts);
        let (across, down) = canvas.units();
        let (wide, high) = (within.size.w.unsigned_abs(), within.size.h.unsigned_abs());
        // Taller than its screen within the margins, it is moved up as far
        // as it has been scrolled, or as keeps what a key moved the keyboard
        // onto in sight, and no further than its foot.
        let room = high.saturating_sub(2 * NOTICE_MARGIN);
        let over = f64::from(down.saturating_sub(room));
        if std::mem::take(&mut open.follow) {
            open.card
                .ringed(theme)
                .into_iter()
                .for_each(|(_, y, _, tall)| {
                    let (top, foot) = (f64::from(y) - 8.0, f64::from(y) + f64::from(tall) + 8.0);
                    open.scrolled = open.scrolled.min(top).max(foot - f64::from(room));
                });
        }
        open.scrolled = open.scrolled.clamp(0.0, over);
        // In the middle, and as far down as keeps its top on the screen.
        let left = wide.saturating_sub(across) / 2;
        let top = if over > 0.0 {
            NOTICE_MARGIN.cast_signed() - units(open.scrolled)
        } else {
            (high.saturating_sub(down) / 2).cast_signed()
        };
        let origin = DomainPoint::new(within.loc.x + left.cast_signed(), within.loc.y + top);
        let area = Rect::new(origin, DomainSize::new(across, down));
        let style = theme.style(Part::About, States::NONE);
        let placed = (origin.x, origin.y, across, down);
        let shadow = self.animation.shades.cast(&style, scale, placed, None);
        self.cards.welcome.shown = Some(Welcomed {
            area,
            pixels: Painted::new(&canvas),
            shadow,
            theme: theme.clone(),
            scale,
            within,
        });
    }

    /// Where `position` is on the welcome card, painted, in units of layout
    /// from its corner; none beside it.
    fn on_welcome(&self, position: DomainPoint) -> Option<(i32, i32)> {
        let shown = self.cards.welcome.shown.as_ref();
        let shown = shown.filter(|shown| shown.area.contains(position));
        shown.map(|shown| shown.local(position))
    }

    /// Drives the welcome card, while it is open, by `drive`, and does what
    /// comes of it: saves a choice, saying on the card why where it could
    /// not be, or puts the card away. Whether it was open.
    fn drive_welcome(&mut self, drive: &mut dyn FnMut(&mut Open, &Theme) -> Outcome) -> bool {
        let Some(mut open) = self.cards.welcome.open.take() else {
            return false;
        };
        let theme = self.store.current().theme.clone();
        match drive(&mut open, &theme) {
            Outcome::Stay => {}
            Outcome::Close => {
                self.close_welcome();
                return true;
            }
            Outcome::Choose(choice) => self.choose_on_welcome(&mut open, choice),
        }
        self.cards.welcome.open = Some(open);
        true
    }

    /// What a key does to the welcome card while it is shown, and whether
    /// it took it: those of its steps, its choices and its buttons, with no
    /// modifier held but Shift with Tab, which goes back round it.
    pub(crate) fn welcome_takes(
        &mut self,
        keysym: Keysym,
        held: omorfos_config::Modifiers,
    ) -> bool {
        let shifted = held == omorfos_config::Modifiers::SHIFT;
        let tab = matches!(keysym, Keysym::Tab | Keysym::ISO_Left_Tab);
        let key = key_of(keysym, shifted);
        let key = key.filter(|_| held == omorfos_config::Modifiers::NONE || shifted && tab);
        // Escape puts away what is shown whole first, as on "About".
        let welcome = &mut self.cards.welcome;
        if key == Some(Key::Escape) && welcome.tip.is_some() {
            welcome.tip = None;
            welcome.away = true;
            return true;
        }
        key.is_some_and(|key| {
            self.drive_welcome(&mut |open, _| {
                open.stale = true;
                open.follow = true;
                open.card.key(key)
            })
        })
    }

    /// Scrolls the welcome card, where it is taller than its screen, `by`
    /// as far down.
    pub(crate) fn scroll_welcome(&mut self, by: f64) {
        self.cards.welcome.open.iter_mut().for_each(|open| {
            open.scrolled += by;
            open.stale = true;
        });
    }

    /// The pointer moved, to `position`, while the welcome card is shown.
    /// Under "About" or the card of the keys, it is as if the pointer had
    /// left it, the card on top having the pointer.
    pub(crate) fn point_welcome(&mut self, position: DomainPoint) {
        let under = self.cards.about.asked.is_some();
        let local = self.on_welcome(position).filter(|_| !under);
        self.drive_welcome(&mut |open, theme| {
            open.stale |= match local {
                Some((x, y)) => open.card.point(x, y, theme),
                None => open.card.left(),
            };
            Outcome::Stay
        });
    }

    /// The pointer's button going down or up while the welcome card is
    /// shown: a press beside it puts it away at once, as one beside the
    /// other cards does (ADR 126), and its release reaches no window
    /// either; on it, what it went down on is pressed as it is let go there
    /// (ADR 113).
    pub(crate) fn press_welcome(&mut self, position: DomainPoint, pressed: bool) {
        let local = self.on_welcome(position);
        let beside = pressed && local.is_none();
        self.cards.welcome.put_away_by |= beside;
        self.drive_welcome(&mut |open, theme| {
            open.stale = true;
            match (pressed, local) {
                (true, None) => Outcome::Close,
                (true, Some((x, y))) => {
                    open.card.pointer_down(x, y, theme);
                    Outcome::Stay
                }
                (false, at) => open.card.pointer_up(at, theme),
            }
        });
    }

    /// Whether the welcome card takes the pointer's button going down or up
    /// at `position`: while it holds the pointer, or as the end of the
    /// press that put it away.
    pub(crate) fn welcome_takes_press(&mut self, position: DomainPoint, pressed: bool) -> bool {
        if self.welcome_holds() {
            self.press_welcome(position, pressed);
            return true;
        }
        self.welcome_release_taken(pressed)
    }

    /// Whether the pointer's button let go, `pressed` being false, is the end
    /// of the press that put the welcome card away, which no window is to
    /// see; it is taken.
    fn welcome_release_taken(&mut self, pressed: bool) -> bool {
        let taken = !pressed && self.cards.welcome.put_away_by;
        self.cards.welcome.put_away_by &= pressed;
        taken
    }

    /// Whether `position` is on what of the welcome card a press does
    /// something with, for the pointer to be a hand over it.
    /// None under "About" or the card of the keys.
    pub(crate) fn welcome_presses_at(&self, position: DomainPoint) -> bool {
        let theme = &self.store.current().theme;
        let under = self.cards.about.asked.is_some();
        let open = self.cards.welcome.open.as_ref().filter(|_| !under);
        let local = self.on_welcome(position);
        open.zip(local)
            .is_some_and(|(open, (x, y))| open.card.focus_at(x, y, theme).is_some())
    }

    /// Brings what of the welcome card is shown whole up to date: all of
    /// what cut short the keyboard is on, or else the pointer is on, or
    /// between that and it, beside it on its screen; unless it was put
    /// away, until neither is on it.
    pub(crate) fn note_welcome_tip(&mut self) {
        let pointer = self.pointer_location;
        let under = self.cards.about.asked.is_some();
        let local = self.on_welcome(self.pointer_position()).filter(|_| !under);
        let welcome = &mut self.cards.welcome;
        let shown = welcome.shown.as_ref();
        // None while it has stepped aside.
        let open = welcome.open.as_ref().filter(|open| !open.aside);
        let found = open.zip(shown).and_then(|(open, shown)| {
            let cut = open.card.tip(local)?;
            let (x, y, width, height) = cut.place;
            let (left, top) = (shown.area.origin.x + x, shown.area.origin.y + y);
            let size = (width.cast_signed(), height.cast_signed());
            let place = Rectangle::new((left, top).into(), size.into());
            Some((place, cut.says.clone(), shown))
        });
        let kept = welcome.tip.as_ref().is_some_and(|tip| {
            tip.keeps(pointer) && found.as_ref().is_none_or(|(_, says, _)| tip.says == *says)
        });
        if kept {
            return;
        }
        welcome.away &= found.is_some();
        let found = found.filter(|_| !welcome.away);
        let made = found.map(|(row, says, shown)| {
            let (within, scale, theme) = (shown.within, shown.scale, shown.theme.clone());
            let place = |size| crate::tips::beside(row, within, size);
            let tools = (&mut self.text, &mut self.animation.shades);
            Tip::new(tools, (&theme, scale), says, (row, place))
        });
        self.cards.welcome.tip = made;
    }

    /// Saves `choice` on `open` to `config.yaml`, and reads the
    /// configuration again at once, so that the desktop behind changes as it
    /// is made; or says on the card why the file was left as it was.
    fn choose_on_welcome(&mut self, open: &mut Open, choice: Choice) {
        let directory = self.store.directory().to_owned();
        let saved = crate::welcome::save(&directory, choice, (&open.offered, &self.words));
        match saved {
            Ok(()) => {
                self.reload_config();
                open.card.saved(choice);
            }
            Err(why) => open.card.refused(why),
        }
    }

    /// Shows the welcome card as at a login: unless it has been closed
    /// before, which the file it marks so says.
    pub(crate) fn greet_with_welcome(&mut self) {
        let marked = self.cards.welcome.marked.as_ref();
        if !marked.is_some_and(|marked| marked.exists()) {
            self.show_welcome();
        }
    }

    /// Puts the welcome card away, and marks it closed, so that it is not
    /// shown at a login again; one that cannot be marked is said, as it
    /// would be shown at every login.
    pub(crate) fn close_welcome(&mut self) {
        self.cards.welcome.open = None;
        self.cards.welcome.tip = None;
        let Some(marked) = self.cards.welcome.marked.clone() else {
            return;
        };
        let written = marked
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&marked, ""));
        if let Err(why) = written {
            let why = why.to_string();
            let said = self.words.say(
                "welcome-unmarked",
                &[("why", omorfos_i18n::Value::Words(&why))],
            );
            self.refused.tell(&said);
        }
    }
}

/// `scrolled`, clamped to how much taller than its screen a card is, in
/// whole units.
#[expect(
    clippy::cast_possible_truncation,
    reason = "no further than a card is taller than its screen"
)]
fn units(scrolled: f64) -> i32 {
    scrolled.round() as i32
}
