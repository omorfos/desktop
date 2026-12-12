//! The screens: where each one is in the space windows live in, and how
//! large things are drawn on it.
//!
//! Windows, the pointer and everything else are positioned in one space,
//! measured in units of layout. Each output shows a rectangle of it. The
//! outputs stand where the configuration says, next to one another, or
//! else side by side in the order they were added, and each has its own
//! scale, so a rectangle of the same size in units can be a
//! different number of pixels on each.
//!
//! An output may instead mirror another: it stands nowhere of its own,
//! programs are not told of it, and it shows what the other shows.
//!
//! See `docs/adr/0015-several-outputs.md`.

use std::cell::Cell;
use std::time::{Duration, Instant};

use omorfos_config::{Align, OfferedMode, Offset, Place, Rotation};
use omorfos_core::Screen;
use omorfos_core::geometry::{Point as DomainPoint, Rect, Size as DomainSize};
use smithay::backend::renderer::Color32F;
use smithay::backend::renderer::element::solid::SolidColorBuffer;
use smithay::desktop::layer_map_for_output;
use smithay::output::{Mode, Output, PhysicalProperties, Scale as OutputScale, Subpixel};
use smithay::reexports::wayland_server::backend::GlobalId;
use smithay::utils::{Logical, Physical, Point, Rectangle, Size, Transform};

use omorfos_config::Facts;
use omorfos_core::Identity;

use crate::compositor::Compositor;
use crate::{Scale, bridge};

/// An output, with what the compositor keeps about it.
#[derive(Debug)]
pub(crate) struct Head {
    pub(crate) output: Output,
    /// The output's name, which never changes, kept so that it can be
    /// looked at without Smithay making a copy of it each time.
    name: String,
    /// What the screen says it is, if it says.
    identity: Option<Identity>,
    /// The name the configuration knows it by: that of the screen it is
    /// in `screens`, where an entry for one there takes it, or else its
    /// own (ADR 103).
    known: String,
    /// What clients see the output as, withdrawn when it goes or mirrors
    /// another; none until it is first settled where it stands.
    global: Option<GlobalId>,
    /// How the backend's picture of it is oriented.
    transform: Transform,
    /// Which way the configuration says the screen is turned.
    rotation: Transform,
    /// The ways the backend says it can be driven, and the one it is
    /// driven in: none, from a backend that does not say.
    pub(crate) modes: Vec<OfferedMode>,
    pub(crate) mode: Option<OfferedMode>,
    /// The scale the backend says suits it, or the one kept for it.
    suggested: Scale,
    /// The scale the backend last guessed for it, kept or not.
    guessed: Scale,
    /// How many pixels it draws to a unit of layout.
    pub(crate) scale: Scale,
    /// How often it shows a new picture, in millihertz, as programs are
    /// told: [`SIXTY_HERTZ`] until the backend says.
    refresh: i32,
    /// Whether a frame showing nothing of the session has been drawn on it
    /// since the session was locked, and drawing the last frame did not
    /// fail. Set while drawing, which does not change anything else.
    pub(crate) blanked: Cell<bool>,
}

impl Head {
    /// The output's name, as `eDP-1`.
    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    /// The name the configuration knows it by.
    pub(crate) fn known(&self) -> &str {
        &self.known
    }

    /// What the screen says it is, if it says.
    pub(crate) const fn identity(&self) -> Option<&Identity> {
        self.identity.as_ref()
    }

    /// What the screen is known by to what the session keeps of it: all it
    /// says it is, with its socket where it says no serial, or its socket
    /// alone where it says nothing.
    fn kept_by(&self) -> String {
        let said = self.identity.as_ref();
        said.map_or_else(
            || self.name.clone(),
            |identity| kept_as(identity, &self.name),
        )
    }

    /// The size of the output in pixels, as the screen is made.
    pub(crate) fn pixels(&self) -> Size<i32, Physical> {
        let mode = self.output.current_mode();
        mode.map_or_default(|mode| mode.size)
    }

    /// How what is drawn on it is turned: as the configuration says the
    /// screen is, unless the backend's picture is turned already, as that
    /// of one drawing into a window is, which a turn would only spoil.
    pub(crate) fn turned(&self) -> Transform {
        if self.transform == Transform::Normal {
            self.rotation
        } else {
            self.transform
        }
    }

    /// The size of the output in pixels as it stands, the right way up.
    pub(crate) fn upright(&self) -> Size<i32, Physical> {
        self.turned().transform_size(self.pixels())
    }

    /// The part of the space the output shows, in units of layout.
    pub(crate) fn area(&self) -> Rectangle<i32, Logical> {
        let pixels = self.upright();
        let size = (self.scale.units(pixels.w), self.scale.units(pixels.h));
        Rectangle::new(self.output.current_location(), size.into())
    }

    /// Whether `point` is on the output.
    pub(crate) fn contains(&self, point: Point<f64, Logical>) -> bool {
        self.area().to_f64().contains(point)
    }

    /// Sets the output's size in pixels, keeping everything else.
    fn set_pixels(&self, (width, height): (i32, i32)) {
        let mode = Mode {
            size: (width, height).into(),
            refresh: self.refresh,
        };
        let scale = OutputScale::Fractional(self.scale.factor());
        self.output
            .change_current_state(Some(mode), Some(self.turned()), Some(scale), None);
        self.output.set_preferred(mode);
        // Smithay keeps every mode it was given, and offers them all to a
        // program that binds the output; one it was in before, at another
        // size or rate, is not one it can be put in.
        let before = self.output.modes().into_iter();
        let before = before.filter(|told| *told != mode);
        before.for_each(|told| self.output.delete_mode(told));
    }
}

/// The outputs that stand nowhere of their own: those that show what
/// another shows, and those that are off.
#[derive(Debug, Default)]
pub(crate) struct Aside {
    pub(crate) mirrors: Vec<Mirror>,
    pub(crate) dark: Vec<Head>,
    /// What programs were told of outputs taken out of the space: no
    /// longer offered, but still there to be bound, until when it goes for
    /// good, once a turn has said when that is, as the turn it was taken
    /// out in ends.
    withdrawn: Vec<(GlobalId, Option<Instant>)>,
}

/// How long what programs were told of an output is kept after the output
/// is taken out. One told of it just before may bind it still, and binding
/// what is gone is a protocol error that ends the program's connection:
/// the portal's, and with it every screen being shared, where a screen
/// came and went at once.
const WITHDRAWN: Duration = Duration::from_secs(5);

/// The rate a screen is taken to refresh at until its backend says, in
/// millihertz: that told of a window, whose pace its host sets, and of a
/// screen with no backend, which is drawn when a test says.
const SIXTY_HERTZ: i32 = 60_000;

/// An output that shows what another shows.
#[derive(Debug)]
pub(crate) struct Mirror {
    pub(crate) head: Head,
    /// The output whose picture it shows.
    pub(crate) source: Output,
    /// What is drawn where the picture, as large as fits, does not cover
    /// the screen: to its left, its right, above and below it. Kept from
    /// one frame to the next, so that they are only drawn again when they
    /// change.
    pub(crate) bars: [SolidColorBuffer; 4],
}

/// What the panels on `output`, a screen of `size`, leave of it, in its
/// own coordinates, or nothing if they leave none of it. Smithay's own
/// answer is not bounded: panels keeping more than the screen leave it a
/// size below nothing, and one on the screen's edge past it or a little
/// way in, which would be room under them or off the screen; and it cannot
/// be held to the screen by Smithay's [`Rectangle::intersection`], which
/// asserts that no size is below nothing while debugging, as a program
/// with two panels can make it.
pub(crate) fn left_free(
    output: &Output,
    size: Size<i32, Logical>,
) -> Option<Rectangle<i32, Logical>> {
    let zone = layer_map_for_output(output).non_exclusive_zone();
    let (wide, tall) = (size.w.max(0), size.h.max(0));
    let left = zone.loc.x.clamp(0, wide);
    let top = zone.loc.y.clamp(0, tall);
    let right = zone.loc.x.saturating_add(zone.size.w).clamp(left, wide);
    let foot = zone.loc.y.saturating_add(zone.size.h).clamp(top, tall);
    let free = Rectangle::new((left, top).into(), (right - left, foot - top).into());
    (!free.is_empty()).then_some(free)
}

/// A rectangle of the space, as the window-management model has it.
pub(crate) fn domain(rectangle: Rectangle<i32, Logical>) -> Rect {
    Rect::new(
        DomainPoint::new(rectangle.loc.x, rectangle.loc.y),
        DomainSize::new(
            rectangle.size.w.unsigned_abs(),
            rectangle.size.h.unsigned_abs(),
        ),
    )
}

impl Compositor {
    /// Adds an output of `size` pixels, to the right of those there are.
    ///
    /// `name` is what clients are told it is called. `transform` describes
    /// how the backend's framebuffer is oriented; a backend drawing through
    /// OpenGL into a window is flipped.
    ///
    /// The value returned names the output in every other call about it.
    pub fn add_output(&mut self, name: &str, size: (i32, i32), transform: Transform) -> Output {
        self.add_output_saying(name, size, transform, None)
    }

    /// Adds an output as [`Compositor::add_output`] does, of a screen that
    /// says it is `identity`, by which the configuration may know it.
    pub fn add_output_saying(
        &mut self,
        name: &str,
        size: (i32, i32),
        transform: Transform,
        identity: Option<Identity>,
    ) -> Output {
        let output = Output::new(
            name.to_owned(),
            PhysicalProperties {
                size: (0, 0).into(),
                subpixel: Subpixel::Unknown,
                make: "omorfos".to_owned(),
                model: name.to_owned(),
            },
        );
        let suggested = Scale::ONE;
        let head = Head {
            // Told to programs once it is known not to mirror another.
            global: None,
            output: output.clone(),
            name: name.to_owned(),
            identity,
            known: name.to_owned(),
            transform,
            rotation: self.rotation_for(name),
            modes: Vec::new(),
            mode: None,
            suggested,
            guessed: suggested,
            scale: self.scale_for(name, suggested),
            refresh: SIXTY_HERTZ,
            blanked: Cell::new(false),
        };
        head.set_pixels(size);
        self.heads.push(head);
        // Another arrangement may now be the one for the screens there are.
        self.apply_scale();
        output
    }

    /// Says the ways `output` can be driven, as its backend has them, and
    /// the one it is driven in, which programs that ask are told.
    pub fn offer_modes(&mut self, output: &Output, modes: &[OfferedMode], driven: OfferedMode) {
        let head = self.every_head_mut().find(|head| head.output == *output);
        if let Some(head) = head {
            head.modes = modes.to_vec();
            head.mode = Some(driven);
            self.changes += 1;
        }
    }

    /// Takes an output away. Windows left stranded move to the first of
    /// those that remain, and panels that were on it are closed.
    pub fn remove_output(&mut self, output: &Output) {
        self.aside
            .mirrors
            .retain(|mirror| mirror.head.output != *output);
        self.aside.dark.retain(|head| head.output != *output);
        let index = self.heads.iter().position(|head| head.output == *output);
        if let Some(index) = index {
            self.withdraw(index);
        }
        self.apply_scale();
    }

    /// Takes the output at `index` out of the space, and out of what
    /// programs are told of. Its windows go to the first output that is
    /// left, and its panels are closed.
    fn withdraw(&mut self, index: usize) -> Head {
        let mut head = self.heads.remove(index);
        // Its windows are kept to go back to it if it comes back.
        self.desktop.remove_output_known(index, &head.kept_by());
        for layer in layer_map_for_output(&head.output).layers() {
            layer.layer_surface().send_close();
        }
        self.space.unmap_output(&head.output);
        // Its windows are told they are no longer on it while they still
        // know of it, and only then is it gone.
        self.space.refresh();
        if let Some(global) = head.global.take() {
            self.display.disable_global::<Self>(global.clone());
            self.aside.withdrawn.push((global, None));
        }
        self.forget_lock_surface(&head.output);
        // The pointer does not stay behind where there is no screen.
        let at = self.moved_by(0.0, 0.0);
        self.pointer_location = at;
        head
    }

    /// Takes away for good what programs were told of outputs withdrawn a
    /// while ago, and starts the wait for those withdrawn since.
    pub(crate) fn forget_withdrawn(&mut self, now: Instant) {
        let due = |(_, until): &mut (GlobalId, Option<Instant>)| {
            *until.get_or_insert(now + WITHDRAWN) <= now
        };
        for (global, _) in self.aside.withdrawn.extract_if(.., due) {
            self.display.remove_global::<Self>(global);
        }
    }

    /// When the first of what programs were told of outputs withdrawn is
    /// to go for good, of those a turn has said when of.
    pub(crate) fn withdrawn_due(&self) -> Option<Instant> {
        let due = self.aside.withdrawn.iter().filter_map(|(_, until)| *until);
        due.min()
    }

    /// Every output: those that stand in the space, those that mirror one
    /// of them, and those that are off.
    pub(crate) fn every_head(&self) -> impl Iterator<Item = &Head> + Clone {
        let mirrors = self.aside.mirrors.iter().map(|mirror| &mirror.head);
        self.heads.iter().chain(mirrors).chain(&self.aside.dark)
    }

    fn every_head_mut(&mut self) -> impl Iterator<Item = &mut Head> {
        let mirrors = self.aside.mirrors.iter_mut().map(|mirror| &mut mirror.head);
        self.heads
            .iter_mut()
            .chain(mirrors)
            .chain(&mut self.aside.dark)
    }

    /// Whether `output` is off, as the configuration says: a backend that
    /// drives screens turns it off, and draws nothing on it.
    #[must_use]
    pub fn is_dark(&self, output: &Output) -> bool {
        self.aside.dark.iter().any(|head| head.output == *output)
    }

    /// Has each output be off, or mirror the one the configuration says if
    /// that one stands, or else stand in the space itself; and tells
    /// programs of those that stand there and were not told of.
    ///
    /// Not every screen plugged in is turned off: if the configuration
    /// would have them all off, the first is left on, and the user told.
    fn settle_screens(&mut self) {
        let names: Vec<String> = self.every_head().map(|head| head.known.clone()).collect();
        self.forget_tried(&names);
        let arrangement = self.arrangement_for(&names.iter().map(String::as_str));
        let off = |name: &&String| arrangement.named(name).is_some_and(|named| !named.enabled);
        let mut dark: Vec<String> = names.iter().filter(off).cloned().collect();
        let all = !dark.is_empty() && dark.len() == names.len();
        let left_on = all.then(|| dark.remove(0));
        // What each is to mirror: one plugged in that is on, and mirrors
        // nothing itself, as the configuration makes sure of.
        let wanted: Vec<(String, Output)> = names
            .iter()
            .filter_map(|name| {
                let source = arrangement.named(name)?.mirror.as_deref()?;
                let mut plugged = self.every_head();
                let source = plugged.find(|head| head.known == source)?;
                Some((name.clone(), source.output.clone()))
            })
            .collect();
        let mirroring = |name: &str| wanted.iter().find(|(mirror, _)| mirror == name);
        // Those that are to be otherwise stand again first, and are taken
        // from there for what they are to be.
        let back = self.aside.mirrors.extract_if(.., |mirror| {
            let wanted = mirror_wanted(mirroring(&mirror.head.known));
            wanted != Some(&mirror.source)
        });
        let back: Vec<Head> = back.map(|mirror| mirror.head).collect();
        self.heads.extend(back);
        let lit = self
            .aside
            .dark
            .extract_if(.., |head| !dark.contains(&head.known));
        let lit: Vec<Head> = lit.collect();
        self.heads.extend(lit);
        let going = self.heads.iter().enumerate().filter_map(|(at, head)| {
            let name = &head.known;
            let off = dark.contains(name);
            let source = mirror_wanted(mirroring(name)).cloned();
            (off || source.is_some()).then_some((at, source))
        });
        let going: Vec<(usize, Option<Output>)> = going.collect();
        for (at, source) in going.into_iter().rev() {
            let head = self.withdraw(at);
            match source {
                Some(source) => {
                    // A standing screen that already drew a lock surface
                    // must draw black as a mirror before lock confirmation
                    // counts it as blanked (#352).
                    head.blanked.set(false);
                    let bars =
                        std::array::from_fn(|_| SolidColorBuffer::new((0, 0), Color32F::BLACK));
                    self.aside.mirrors.push(Mirror { head, source, bars });
                }
                None => self.aside.dark.push(head),
            }
        }
        for head in &mut self.heads {
            if head.global.is_none() {
                head.global = Some(head.output.create_global::<Self>(&self.display));
            }
        }
        if let Some(name) = left_on {
            self.refused.say(&format!(
                "config.yaml: every screen plugged in is to be off, so `{name}` is left on"
            ));
        }
    }

    /// Says how often `output` shows a new picture, in millihertz, as the
    /// mode it is driven in has it, which programs are told: some pace
    /// themselves by it, or choose a frame rate. A rate of none is taken as
    /// the 60 Hz an output has until it is told.
    pub fn set_refresh(&mut self, output: &Output, millihertz: i32) {
        let millihertz = if millihertz > 0 {
            millihertz
        } else {
            SIXTY_HERTZ
        };
        for head in self.every_head_mut().filter(|head| head.output == *output) {
            head.refresh = millihertz;
            let pixels = head.pixels();
            head.set_pixels((pixels.w, pixels.h));
        }
    }

    /// How long one of `output`'s pictures is shown for, at the rate it
    /// was said to refresh at: that of 60 Hz, for one not known.
    pub fn frame_length(&self, output: &Output) -> Duration {
        let head = self.every_head().find(|head| head.output == *output);
        let millihertz = head.map_or(SIXTY_HERTZ, |head| head.refresh);
        Duration::from_nanos(1_000_000_000_000 / u64::from(millihertz.unsigned_abs()))
    }

    /// Changes the size of an output, in pixels.
    pub fn resize_output(&mut self, output: &Output, size: (i32, i32)) {
        let known = self.every_head().find(|head| head.output == *output);
        let resized = known.map(|head| head.set_pixels(size)).is_some();
        if resized {
            self.lay_out();
        }
    }

    /// Says what scale suits an output, which a backend knows from how
    /// dense the screen is and how near it is read (ADR 100). It is used unless the configuration names one.
    pub fn suggest_scale(&mut self, output: &Output, scale: Scale) {
        let kept = self.kept_scale(output, scale);
        let known = self.every_head_mut().find(|head| head.output == *output);
        if let Some(head) = known {
            (head.suggested, head.guessed) = (kept, scale);
            self.apply_scale();
        }
    }

    /// Has the scale last guessed for each screen plugged in, or for the
    /// one called `screen` by its socket or the configuration, used and
    /// kept in place of the one kept before (ADR 104).
    pub(crate) fn guess_scales(&mut self, screen: Option<&str>) {
        let called =
            |head: &Head| screen.is_none_or(|screen| screen == head.name || screen == head.known);
        let kept: Vec<(String, (u32, u32), Scale)> = self
            .every_head()
            .filter(|head| called(head))
            .filter_map(|head| {
                let pixels = head.pixels();
                let size = (pixels.w.unsigned_abs(), pixels.h.unsigned_abs());
                Some((kept_as(head.identity()?, head.name()), size, head.guessed))
            })
            .collect();
        for (kept, size, guessed) in kept {
            self.interim
                .remembered
                .keep_scale(&kept, size, guessed.factor());
        }
        for head in self.every_head_mut().filter(|head| called(head)) {
            head.suggested = head.guessed;
        }
        self.remember();
        self.apply_scale();
    }

    /// The scale kept for `output` at the size it is driven at, if one was
    /// guessed for it before; or else `guessed`, kept for it from now on. A
    /// screen that says nothing of what it is keeps none (ADR 104).
    fn kept_scale(&mut self, output: &Output, guessed: Scale) -> Scale {
        let head = self.every_head().find(|head| head.output == *output);
        let Some((screen, size)) = head.and_then(|head| {
            let identity = head.identity()?;
            let pixels = head.pixels();
            let size = (pixels.w.unsigned_abs(), pixels.h.unsigned_abs());
            Some((kept_as(identity, head.name()), size))
        }) else {
            return guessed;
        };
        if let Some(kept) = self.interim.remembered.scale(&screen, size) {
            return Scale::new(kept);
        }
        let factor = guessed.factor();
        self.interim.remembered.keep_scale(&screen, size, factor);
        self.remember();
        guessed
    }

    /// How many pixels an output draws to a unit of layout. One for an
    /// output that is not there.
    #[must_use]
    pub fn scale_of(&self, output: &Output) -> Scale {
        self.head(output).map_or(Scale::ONE, |head| head.scale)
    }

    /// The part of the space an output shows, in units of layout, which is
    /// what windows and the pointer are positioned in. Empty for an output
    /// that is not there.
    #[must_use]
    pub fn area_of(&self, output: &Output) -> Rectangle<i32, Logical> {
        self.head(output).map_or_default(Head::area)
    }

    pub(crate) fn head(&self, output: &Output) -> Option<&Head> {
        self.heads.iter().find(|head| head.output == *output)
    }

    /// The output a point of the space is on.
    pub(crate) fn head_at(&self, point: Point<f64, Logical>) -> Option<&Head> {
        self.heads.iter().find(|head| head.contains(point))
    }

    /// The screens as they are to stand for those called `names`: as the
    /// display key has them for now, or else as the configuration does.
    pub(crate) fn arrangement_for<'a>(
        &self,
        names: &(impl Iterator<Item = &'a str> + Clone),
    ) -> &omorfos_config::Outputs {
        let stood = self.stood_for(names);
        stood.unwrap_or_else(|| self.configured_for(names))
    }

    /// The screens as the configuration has them for those called `names`:
    /// the first arrangement that names just those, or else `outputs`.
    pub(crate) fn configured_for<'a>(
        &self,
        names: &(impl Iterator<Item = &'a str> + Clone),
    ) -> &omorfos_config::Outputs {
        let general = &self.config().general;
        let mut arrangements = general.arrangements.iter();
        let found = arrangements.find(|arrangement| arrangement.are(names.clone()));
        found.unwrap_or(&general.outputs)
    }

    /// The screens as the configuration has them for those plugged in.
    pub(crate) fn arrangement(&self) -> &omorfos_config::Outputs {
        self.arrangement_for(&self.every_head().map(Head::name))
    }

    /// Where among the outputs the one that comes first is: the one the
    /// configuration makes primary, if it is plugged in, or else the
    /// first plugged in.
    pub(crate) fn primary(&self) -> usize {
        let listed = self.arrangement().listed();
        let primary = |head: &Head| {
            let mut primaries = listed.iter().filter(|listed| listed.primary);
            primaries.any(|listed| listed.name == head.known)
        };
        self.heads.iter().position(primary).unwrap_or(0)
    }

    /// The name each of `plugged`, a socket's name and what the screen
    /// there says it is, if it says, goes by in the configuration: in the
    /// first arrangement that, so named, names just those, or else in
    /// `outputs` (ADR 103).
    pub fn known_names(&self, plugged: &[(&str, Option<&Identity>)]) -> Vec<String> {
        let general = &self.config().general;
        let plugged: Vec<(&str, Option<Facts<'_>>)> = plugged
            .iter()
            .map(|(socket, identity)| (*socket, identity.map(facts)))
            .collect();
        let screens = &general.screens;
        let fits = |listed: &omorfos_config::Outputs| {
            let known = listed.known_as(screens, &plugged);
            listed
                .are(known.iter().map(String::as_str))
                .then_some(known)
        };
        let fitting = general.arrangements.iter().find_map(fits);
        fitting.unwrap_or_else(|| general.outputs.known_as(screens, &plugged))
    }

    /// The name the configuration knows `output` by, if it is there.
    #[must_use]
    pub fn known_as(&self, output: &Output) -> Option<&str> {
        let head = self.every_head().find(|head| head.output == *output);
        head.map(Head::known)
    }

    /// Has each screen go by the name the configuration knows it by, as
    /// the screens plugged in and the configuration are now.
    fn recognise(&mut self) {
        let plugged: Vec<(String, Option<Identity>)> = self
            .every_head()
            .map(|head| (head.name.clone(), head.identity.clone()))
            .collect();
        let plugged: Vec<(&str, Option<&Identity>)> = plugged
            .iter()
            .map(|(socket, identity)| (socket.as_str(), identity.as_ref()))
            .collect();
        let known = self.known_names(&plugged);
        for (head, known) in self.every_head_mut().zip(known) {
            head.known = known;
        }
    }

    /// The output that comes first, if there is one.
    pub(crate) fn primary_head(&self) -> Option<&Head> {
        self.heads.get(self.primary())
    }

    /// The output the pointer is on, or failing that the one that comes
    /// first.
    pub(crate) fn pointer_head(&self) -> Option<&Head> {
        self.head_at(self.pointer_location)
            .or_else(|| self.primary_head())
    }

    /// The scale things at the pointer are drawn at.
    pub(crate) fn pointer_scale(&self) -> Scale {
        self.pointer_head().map_or(Scale::ONE, |head| head.scale)
    }

    /// The output most of a rectangle of the space is on, or failing that
    /// the one that comes first.
    pub(crate) fn head_for(&self, rectangle: Rect) -> Option<&Head> {
        let overlap = |head: &&Head| {
            let shared = domain(head.area()).intersection(rectangle);
            shared.map_or(0, |shared| {
                u64::from(shared.size.width) * u64::from(shared.size.height)
            })
        };
        let most = self.heads.iter().max_by_key(overlap);
        most.filter(|head| overlap(head) > 0)
            .or_else(|| self.primary_head())
    }

    /// Where the pointer ends up after moving by a distance: anywhere on an
    /// output, and otherwise as far as the edge of the one it was on.
    pub(crate) fn moved_by(&self, dx: f64, dy: f64) -> Point<f64, Logical> {
        let from = self.pointer_location;
        let to = from + Point::from((dx, dy));
        if self.head_at(to).is_some() {
            return to;
        }
        let Some(area) = self.pointer_head().map(|head| head.area().to_f64()) else {
            return from;
        };
        let last = area.loc + area.size.to_point() - Point::from((1.0, 1.0));
        Point::from((
            to.x.clamp(area.loc.x, last.x.max(area.loc.x)),
            to.y.clamp(area.loc.y, last.y.max(area.loc.y)),
        ))
    }

    /// The scale for the output called `name`: what the configuration says
    /// for it by name, or else for every output, or else what the backend
    /// suggested.
    fn scale_for(&self, name: &str, suggested: Scale) -> Scale {
        let general = &self.config().general;
        let named = self
            .arrangement()
            .named(name)
            .and_then(|output| output.scale);
        bridge::scale(named.unwrap_or(general.output.scale), suggested)
    }

    /// Settles each output's scale and place, from the configuration and
    /// the backend's suggestions, and lays the outputs out again.
    pub(crate) fn apply_scale(&mut self) {
        self.recognise();
        self.settle_screens();
        let standing = self.heads.iter().map(|head| {
            let name = &head.known;
            let scale = self.scale_for(name, head.suggested);
            (head.output.clone(), scale, self.rotation_for(name))
        });
        let standing: Vec<(Output, Scale, Transform)> = standing.collect();
        // A mirror is drawn at the scale of the one it mirrors, which is
        // what everything it shows is made the size of, before the whole
        // is made to fit on it.
        let mirrors = self.aside.mirrors.iter().map(|mirror| {
            let source = standing
                .iter()
                .find(|(output, ..)| *output == mirror.source);
            let scale = source.map_or(Scale::ONE, |(_, scale, _)| *scale);
            (scale, self.rotation_for(&mirror.head.known))
        });
        let dark = self.aside.dark.iter().map(|head| {
            let name = &head.known;
            (
                self.scale_for(name, head.suggested),
                self.rotation_for(name),
            )
        });
        let scales = standing
            .iter()
            .map(|(_, scale, rotation)| (*scale, *rotation));
        let scales: Vec<(Scale, Transform)> = scales.chain(mirrors).chain(dark).collect();
        for (head, (scale, rotation)) in self.every_head_mut().zip(scales) {
            if (scale, rotation) != (head.scale, head.rotation) {
                (head.scale, head.rotation) = (scale, rotation);
                let pixels = head.pixels();
                head.set_pixels((pixels.w, pixels.h));
            }
        }
        self.lay_out();
    }

    /// Which way the configuration says the output called `name` is
    /// turned, as the protocol says it: a turn to the left is a quarter
    /// turn against the clock.
    fn rotation_for(&self, name: &str) -> Transform {
        let listed = self.arrangement().named(name);
        match listed.map_or_default(|listed| listed.rotate) {
            Rotation::Normal => Transform::Normal,
            Rotation::Left => Transform::_90,
            Rotation::Inverted => Transform::_180,
            Rotation::Right => Transform::_270,
        }
    }

    /// The outputs in the order they stand, from the left: those the
    /// configuration lists, in the order it lists them, and then the rest
    /// in the order they were added.
    pub(crate) fn arranged(&self) -> Vec<usize> {
        let listed = self.arrangement().listed();
        let place = |index: &usize| {
            let name = &self.heads[*index].known;
            let place = listed.iter().position(|output| output.name == *name);
            // Those not listed come after all that are.
            place.unwrap_or(usize::MAX)
        };
        let mut order: Vec<usize> = (0..self.heads.len()).collect();
        // The sort is stable, so those not listed keep their order.
        order.sort_by_key(place);
        order
    }

    /// Stands each output where the configuration says, next to the one
    /// listed before it, or else to the right of all the others, and
    /// brings everything that depends on where they are up to date.
    fn lay_out(&mut self) {
        let order = self.arranged();
        let listed = self.arrangement();
        let placed: Vec<_> = order
            .iter()
            .map(|index| {
                let head = &self.heads[*index];
                let named = listed.named(&head.known);
                let placing =
                    named.map(|named| (named.place.unwrap_or_default(), named.align, named.offset));
                (head.area().size, placing)
            })
            .collect();
        for (index, at) in order.into_iter().zip(arrangement(&placed)) {
            let head = &self.heads[index];
            head.output.change_current_state(None, None, None, Some(at));
            self.space.map_output(&head.output, at);
            layer_map_for_output(&head.output).arrange();
        }
        self.desktop.set_primary(self.primary());
        self.changes += 1;
        self.update_screens();
        // The windows of a screen that went go back to it, if it has come
        // back and they have not been moved since.
        let back: Vec<String> = self.heads.iter().map(Head::kept_by).collect();
        for (index, screen) in back.iter().enumerate() {
            self.desktop.bring_back(index, screen);
        }
        self.configure_lock_surfaces();
    }

    /// Tells the desktop where the outputs are and how much of each panels
    /// have left for windows, if any of that changed.
    pub(crate) fn update_screens(&mut self) {
        let screen = |head: &Head| {
            let area = head.area();
            // Panels keeping as much as the screen or more leave windows
            // none of it, at its corner (ADR 136, the maintainer's decision
            // of 12 December 2026).
            let none = Rectangle::new((0, 0).into(), (0, 0).into());
            let mut usable = left_free(&head.output, area.size).unwrap_or(none);
            usable.loc += area.loc;
            Screen {
                area: domain(area),
                usable: domain(usable),
            }
        };
        // Worked out again only where one changed.
        let same = self
            .heads
            .iter()
            .map(screen)
            .eq(self.screens.iter().copied());
        if !same {
            self.screens = self.heads.iter().map(screen).collect();
            self.desktop.set_outputs(self.screens.iter().copied());
        }
    }
}

/// How the session keeps a screen that says it is `identity`, plugged in
/// at `socket`: by all it says, and by its socket too where it says no
/// serial, as two alike are then told apart by nothing else.
fn kept_as(identity: &Identity, socket: &str) -> String {
    let mut kept = format!("{} {:#06x}", identity.maker, identity.product);
    for said in [&identity.name, &identity.serial].into_iter().flatten() {
        kept.push(' ');
        kept.push_str(said);
    }
    if identity.serial.is_none() {
        kept.push_str(" on ");
        kept.push_str(socket);
    }
    kept
}

/// What a screen that says it is `identity` says, as the configuration
/// is matched against.
fn facts(identity: &Identity) -> Facts<'_> {
    Facts {
        maker: &identity.maker,
        product: identity.product,
        name: identity.name.as_deref(),
        serial: identity.serial.as_deref(),
    }
}

/// How a listed screen stands next to the one before it: on which side,
/// where along the edge they share it is lined up, if that is said, and how
/// far along it it is moved from there.
type Placing = (Place, Option<Align>, Option<Offset>);

/// Where screens stand, `screens` large, in the order given: each next to
/// the one before it as its placing says, or, for one that is not listed,
/// to the right of all those before it, its top in line with theirs. Each
/// corner, from the top left corner of all they cover.
fn arrangement(screens: &[(Size<i32, Logical>, Option<Placing>)]) -> Vec<Point<i32, Logical>> {
    let mut stood: Vec<Rectangle<i32, Logical>> = Vec::new();
    for &(size, placing) in screens {
        let before = stood.last().copied();
        let all = stood.iter().copied().reduce(Rectangle::merge);
        let corner = match (before, placing) {
            (None, _) => (0, 0),
            (Some(_), None) => all.map_or((0, 0), |all| (all.loc.x + all.size.w, all.loc.y)),
            (Some(before), Some(placing)) => beside(before, size, placing),
        };
        stood.push(Rectangle::new(corner.into(), size));
    }
    let left = stood
        .iter()
        .map(|stood| stood.loc.x)
        .min()
        .unwrap_or_default();
    let top = stood
        .iter()
        .map(|stood| stood.loc.y)
        .min()
        .unwrap_or_default();
    stood
        .into_iter()
        .map(|stood| stood.loc - Point::from((left, top)))
        .collect()
}

/// Where the corner of a screen `size` large goes next to one standing at
/// `before`, as `placing` says: side by side lined up at the start, its top
/// with the other's, unless said otherwise, and above or below at the
/// middle; and then moved along the edge they share by the offset.
fn beside(
    before: Rectangle<i32, Logical>,
    size: Size<i32, Logical>,
    (place, align, offset): Placing,
) -> (i32, i32) {
    let beside = matches!(place, Place::Right | Place::Left);
    let align = align.unwrap_or(if beside { Align::Start } else { Align::Middle });
    // Along the edge they share: where the other begins, how long it is
    // there, and how long this one is.
    let lined = |from: i32, other: i32, length: i32| {
        let along = match align {
            Align::Start => from,
            Align::Middle => from + (other - length) / 2,
            Align::End => from + other - length,
        };
        along + offset.map_or(0, |offset| offset.along(length))
    };
    match place {
        Place::Right => (
            before.loc.x + before.size.w,
            lined(before.loc.y, before.size.h, size.h),
        ),
        Place::Left => (
            before.loc.x - size.w,
            lined(before.loc.y, before.size.h, size.h),
        ),
        Place::Below => (
            lined(before.loc.x, before.size.w, size.w),
            before.loc.y + before.size.h,
        ),
        Place::Above => (
            lined(before.loc.x, before.size.w, size.w),
            before.loc.y - size.h,
        ),
    }
}

/// What is wrong with where the screens are said to stand: the first one
/// listed placed next to the one before it, which there is not, in
/// `outputs` or in any of the arrangements.
pub(crate) fn misplaced(general: &omorfos_config::General) -> Vec<String> {
    let all = std::iter::once(&general.outputs).chain(&general.arrangements);
    all.filter_map(misplaced_in).collect()
}

/// The same, for one list of screens.
fn misplaced_in(outputs: &omorfos_config::Outputs) -> Option<String> {
    let first = outputs.listed().first();
    let placed = first
        .filter(|first| first.place.is_some() || first.align.is_some() || first.offset.is_some());
    placed.map(|first| {
        format!(
            "config.yaml: `{}` is the first screen listed under `outputs`, with none before it \
             to stand next to, so its `place`, `align` and `offset` are not used",
            first.name
        )
    })
}

/// The output one that mirrors is to mirror, if it is to.
fn mirror_wanted(wanted: Option<&(String, Output)>) -> Option<&Output> {
    wanted.map(|(_, source)| source)
}
