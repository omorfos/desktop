//! The welcome card as the compositor shows it (ADR 126): asked for, it is
//! made from what is offered and drawn in the middle of the screen it was
//! asked on, on glass as the cards are; the keyboard and the pointer go to
//! it while it is shown; and a choice on it is saved to `config.yaml`.

use std::path::PathBuf;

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
use crate::shadows::Shadowing;

/// The welcome card, while it is asked for: the card, which keeps its step
/// and its choices while it is shown, and the wallpapers it offers; and it
/// painted.
#[derive(Debug, Default)]
pub(crate) struct WelcomeCard {
    /// Where the pointer was when it was asked for, while it is to be
    /// shown, on the screen that was there.
    pub(crate) asked: Option<Point<f64, Logical>>,
    card: Option<(Card, crate::welcome::Offered)>,
    pub(crate) shown: Option<Welcomed>,
    /// Whether it is to be painted again, as what is on it has changed.
    stale: bool,
    /// Whether the press that put it away, beside it, is still held, so
    /// that letting it go reaches no window either.
    pub(crate) put_away_by: bool,
    /// The file whose being there says it has been closed, in the session's
    /// state directory, once a backend has said where that is: then it is
    /// not shown at a login again (ADR 126).
    pub(crate) marked: Option<PathBuf>,
}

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
    pub(crate) fn elements<R>(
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

/// What a key is to the card, with no modifier held but Shift with Tab.
fn key_of(keysym: Keysym) -> Option<Key> {
    match keysym {
        Keysym::Escape => Some(Key::Escape),
        Keysym::Return | Keysym::KP_Enter | Keysym::space => Some(Key::Enter),
        Keysym::Tab => Some(Key::Next),
        Keysym::ISO_Left_Tab => Some(Key::Back),
        Keysym::Left | Keysym::KP_Left => Some(Key::Left),
        Keysym::Right | Keysym::KP_Right => Some(Key::Right),
        Keysym::Up | Keysym::KP_Up => Some(Key::Up),
        Keysym::Down | Keysym::KP_Down => Some(Key::Down),
        _ => None,
    }
}

impl Compositor {
    /// Shows the welcome card in the middle of the screen the pointer is
    /// on, unless the session is locked; asked for while it is shown, it
    /// stays, so that a step half done is not lost.
    pub(crate) fn show_welcome(&mut self) {
        if self.is_locked() || self.cards.welcome.asked.is_some() {
            return;
        }
        self.cards.welcome.asked = Some(self.pointer_location);
        self.cards.welcome.card = None;
    }

    /// Brings the welcome card up to date: made as it is first shown,
    /// painted again where what is on it, the theme or the screen has
    /// changed, and gone once it is no longer asked for.
    pub(crate) fn repaint_welcome(&mut self, config: &Config) {
        let asked = self.cards.welcome.asked;
        let screen = asked.and_then(|at| self.head_at(at).or(self.primary_head()));
        let Some(screen) = screen else {
            // Gone, all but whether the press that put it away is held, and
            // where it is marked closed.
            let welcome = &mut self.cards.welcome;
            *welcome = WelcomeCard {
                put_away_by: welcome.put_away_by,
                marked: welcome.marked.take(),
                ..WelcomeCard::default()
            };
            return;
        };
        let (within, scale) = (screen.area(), screen.scale);
        let theme = &config.theme;
        if self.cards.welcome.card.is_none() {
            let (config_dirs, data) = &self.applications_places();
            let locales = self.called.locales().to_vec();
            let places = (
                (config_dirs.as_slice(), data.as_slice()),
                locales.as_slice(),
            );
            let (shown, offered) = crate::welcome::shown(config, &self.words, places);
            let home = std::env::var_os("HOME").map(PathBuf::from);
            let picture = config.general.wallpaper.picture.as_ref();
            let in_use = crate::welcome::in_use(picture, &offered, home.as_deref());
            let said = crate::welcome::said(&self.words);
            let card = Card::new(said, shown, (in_use, config.general.appearance.scheme));
            self.cards.welcome.card = Some((card, offered));
            self.cards.welcome.stale = true;
        }
        let welcome = &mut self.cards.welcome;
        let Some((card, _)) = welcome.card.as_mut() else {
            return;
        };
        let appearance = &config.general.appearance;
        // The keys as they are bound now, as `keys.yaml` changes while it is
        // shown (#148).
        welcome.stale |= card.rebound(crate::welcome::rows(config, &self.words));
        welcome.stale |= card.name_keys(appearance.key_names);
        welcome.stale |= card.buttons(appearance.buttons);
        let same = welcome.shown.as_ref().is_some_and(|shown| {
            shown.theme == *theme && shown.scale == scale && shown.within == within
        });
        if same && !welcome.stale {
            return;
        }
        welcome.stale = false;
        let naming = bridge::KeyWords::new(appearance.key_names, &self.words);
        let tools = (&mut self.text, &mut self.switch.icons, &naming);
        let canvas = card.paint(tools, theme, scale);
        let (across, down) = canvas.units();
        let (wide, high) = (within.size.w.unsigned_abs(), within.size.h.unsigned_abs());
        // In the middle, and as far down as keeps its top on the screen.
        let left = wide.saturating_sub(across) / 2;
        let top = (high.saturating_sub(down) / 2).max(NOTICE_MARGIN.min(high.saturating_sub(down)));
        let origin = DomainPoint::new(
            within.loc.x + left.cast_signed(),
            within.loc.y + top.cast_signed(),
        );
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
        let key =
            key_of(keysym).filter(|_| held == omorfos_config::Modifiers::NONE || shifted && tab);
        let key = if shifted && keysym == Keysym::Tab {
            Some(Key::Back)
        } else {
            key
        };
        let Some(key) = key else {
            return false;
        };
        let welcome = &mut self.cards.welcome;
        let outcome = welcome.card.as_mut().map(|(card, _)| card.key(key));
        welcome.stale = true;
        if let Some(outcome) = outcome {
            self.welcome_outcome(outcome);
        }
        true
    }

    /// The pointer moved, to `position`, while the welcome card is shown.
    pub(crate) fn point_welcome(&mut self, position: DomainPoint) {
        let theme = self.store.current().theme.clone();
        let welcome = &mut self.cards.welcome;
        let local = welcome
            .shown
            .as_ref()
            .filter(|shown| shown.area.contains(position));
        let local = local.map(|shown| shown.local(position));
        if let Some((card, _)) = welcome.card.as_mut() {
            welcome.stale |= match local {
                Some((x, y)) => card.point(x, y, &theme),
                None => card.left(),
            };
        }
    }

    /// The pointer's button going down or up while the welcome card is
    /// shown: a press beside it puts it away at once, as one beside the
    /// other cards does (ADR 126); on it, what it went down on is pressed
    /// as it is let go there (ADR 113).
    pub(crate) fn press_welcome(&mut self, position: DomainPoint, pressed: bool) {
        let theme = self.store.current().theme.clone();
        let welcome = &mut self.cards.welcome;
        let local = welcome
            .shown
            .as_ref()
            .filter(|shown| shown.area.contains(position));
        let local = local.map(|shown| shown.local(position));
        let Some((card, _)) = welcome.card.as_mut() else {
            return;
        };
        welcome.stale = true;
        match (pressed, local) {
            (true, None) => {
                self.close_welcome();
                self.cards.welcome.put_away_by = true;
            }
            (true, Some((x, y))) => card.pointer_down(x, y, &theme),
            (false, at) => {
                let outcome = card.pointer_up(at, &theme);
                self.welcome_outcome(outcome);
            }
        }
    }

    /// Whether the pointer's button let go, `pressed` being false, is the end
    /// of the press that put the welcome card away, which no window is to
    /// see; it is taken.
    pub(crate) fn welcome_release_taken(&mut self, pressed: bool) -> bool {
        let taken = !pressed && self.cards.welcome.put_away_by;
        self.cards.welcome.put_away_by &= pressed;
        taken
    }

    /// Whether `position` is on what of the welcome card a press does
    /// something with, for the pointer to be a hand over it.
    pub(crate) fn welcome_presses_at(&self, position: DomainPoint) -> bool {
        let welcome = &self.cards.welcome;
        let theme = &self.store.current().theme;
        let card = welcome.card.as_ref().map(|(card, _)| card);
        let shown = welcome
            .shown
            .as_ref()
            .filter(|shown| shown.area.contains(position));
        card.zip(shown).is_some_and(|(card, shown)| {
            let (x, y) = shown.local(position);
            card.focus_at(x, y, theme).is_some()
        })
    }

    /// Does what came of a key or a press on the welcome card: saves a
    /// choice, saying on the card why where it could not be, or puts the
    /// card away.
    fn welcome_outcome(&mut self, outcome: Outcome) {
        match outcome {
            Outcome::Stay => {}
            Outcome::Close => self.close_welcome(),
            Outcome::Choose(choice) => self.choose_on_welcome(choice),
        }
    }

    /// Saves `choice` to `config.yaml`, and reads the configuration again
    /// at once, so that the desktop behind changes as it is made; or says
    /// on the card why the file was left as it was.
    fn choose_on_welcome(&mut self, choice: Choice) {
        let directory = self.store.directory().to_owned();
        let Some((_, offered)) = self.cards.welcome.card.as_ref() else {
            return;
        };
        let saved = crate::welcome::save(&directory, choice, (offered, &self.words));
        if saved.is_ok() {
            self.reload_config();
        }
        let welcome = &mut self.cards.welcome;
        welcome.stale = true;
        if let Some((card, _)) = welcome.card.as_mut() {
            match saved {
                Ok(()) => card.saved(choice),
                Err(why) => card.refused(why),
            }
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
        self.cards.welcome.asked = None;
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
