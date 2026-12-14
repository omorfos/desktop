//! The configuration followed while a program of omorfos's own is open
//! (ADR 138), as the panel and the notifications follow it: a theme
//! edited, or the scheme turning by the sun, is drawn by the program as
//! the compositor draws it, so that a window of its own stays one sheet
//! with the titlebar the compositor draws over it.
//!
//! It is [`Store`] and [`Following`] together, as each program that
//! follows the configuration has them, with what such a program does with
//! them each time it wakes: the files read again where they changed, and
//! the scheme's colours moved on a step while day turns into night or
//! night into day ([`Store::at`]). The program sleeps until
//! [`Theming::as_fd`] is readable, or [`Theming::longest`] has gone by.

use std::io;
use std::os::fd::BorrowedFd;
use std::sync::Arc;
use std::time::Duration;

use omorfos_config::{Config, Following, Store, UNWATCHED};

/// The configuration as it is in effect, followed as it changes.
#[derive(Debug)]
pub struct Theming {
    store: Store,
    following: Following,
    /// When the files are next to be looked at while they are not watched,
    /// on the program's own clock: a second after they last were, and a
    /// second after they began to be followed, as they were read then.
    next: Duration,
}

impl Theming {
    /// Follows the configuration `store` loads, from now on; with why its
    /// directory cannot be watched, where it cannot be, for the program
    /// to say, as it is then looked at each second instead
    /// ([`Following::of`]).
    #[must_use]
    pub fn follow(store: Store) -> (Self, Option<io::Error>) {
        let (following, why) = Following::of(&store);
        let next = UNWATCHED;
        (
            Self {
                store,
                following,
                next,
            },
            why,
        )
    }

    /// The configuration in effect.
    #[must_use]
    pub const fn config(&self) -> &Arc<Config> {
        self.store.current()
    }

    /// Takes in what changed by `now`, on the program's own clock: the
    /// files, read again where they changed, and the scheme's colours a
    /// step further on while it turns. Returns whether the configuration
    /// in effect changed.
    ///
    /// A watcher that can no longer be read is let go, and the files
    /// looked at each second instead, as where they could not be watched
    /// at first ([`Following::keep_up`]); why is kept for
    /// [`Theming::lost`]. While they are not watched, as where there is no
    /// configuration at all, they are read again at most once a second
    /// however often it is refreshed, `now` going by, as a program may be
    /// refreshed at each motion of the pointer.
    pub fn refresh(&mut self, now: Duration) -> bool {
        let due = self.following.as_fd().is_some() || now >= self.next;
        let changed = due && self.following.keep_up(&mut self.store);
        if due {
            self.next = now.saturating_add(UNWATCHED);
        }
        self.store.at(now) | changed
    }

    /// Why the files stopped being watched since this was last asked, if
    /// they did, for the program to say: once, and not why they could not
    /// be watched at first, which [`Theming::follow`] gave.
    pub fn lost(&mut self) -> Option<io::Error> {
        self.following.lost()
    }

    /// What becomes readable when the files are to be read again: nothing
    /// while they cannot be watched.
    #[must_use]
    pub fn as_fd(&self) -> Option<BorrowedFd<'_>> {
        self.following.as_fd()
    }

    /// The longest a program following it may sleep from `now`, on its own
    /// clock, before it refreshes it: until the scheme's next step while it
    /// turns, and while the files cannot be watched, until they are next
    /// looked at, a second after they last were; no limit otherwise.
    #[must_use]
    pub fn longest(&self, now: Duration) -> Option<Duration> {
        let turns = self.store.turns().map(|at| at.saturating_sub(now));
        let looked = self.following.longest();
        let looked = looked.map(|_| self.next.saturating_sub(now));
        turns.into_iter().chain(looked).min()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use omorfos_config::{Part, States};

    /// The colour of the titlebar of a window with no focus in `theming`.
    fn titlebar(theming: &Theming) -> omorfos_config::Color {
        let theme = &theming.config().theme;
        theme.style(Part::Titlebar, States::NONE).background
    }

    #[test]
    fn a_theme_written_while_it_is_followed_is_taken_in_once_it_is_refreshed() {
        let directory = tempfile::tempdir().unwrap();
        let (mut theming, why) = Theming::follow(Store::open(directory.path()));
        assert!(why.is_none(), "{why:?}");
        assert!(theming.as_fd().is_some(), "watched");
        assert_eq!(theming.longest(Duration::ZERO), None, "nothing to wake for");
        let before = titlebar(&theming);
        assert!(!theming.refresh(Duration::ZERO), "nothing changed");

        let red = "window > titlebar { background: #ff0000; }\n";
        std::fs::write(directory.path().join("theme.css"), red).unwrap();
        assert!(theming.refresh(Duration::ZERO));
        assert_ne!(titlebar(&theming), before);
        assert_eq!(titlebar(&theming), omorfos_config::Color::rgb(255, 0, 0));
        assert!(!theming.refresh(Duration::ZERO), "and once");
    }

    #[test]
    fn where_it_cannot_be_watched_it_says_why_and_is_looked_at_each_second() {
        // Under a file, so that it cannot be watched, as where the user may
        // have no more watchers.
        let directory = tempfile::tempdir().unwrap();
        let above = directory.path().join("above");
        std::fs::write(&above, "").unwrap();
        let (mut theming, why) = Theming::follow(Store::open(above.join("omorfos")));
        assert!(why.is_some(), "said");
        assert!(theming.as_fd().is_none());
        assert_eq!(
            theming.longest(Duration::ZERO),
            Some(Duration::from_secs(1))
        );
        assert!(!theming.refresh(Duration::ZERO), "nothing there");
        assert!(!theming.refresh(Duration::from_secs(1)), "looked at again");
        assert_eq!(
            theming.longest(Duration::from_millis(1500)),
            Some(Duration::from_millis(500)),
            "until a second after it was last looked at"
        );
    }

    #[test]
    fn while_it_is_not_watched_it_is_read_again_at_most_once_a_second_however_often_it_is_refreshed()
     {
        // Not made yet, as where there is no configuration at all.
        let directory = tempfile::tempdir().unwrap();
        let config = directory.path().join("omorfos");
        let (mut theming, why) = Theming::follow(Store::open(&config));
        assert!(why.is_none(), "nothing to say: {why:?}");
        let before = titlebar(&theming);
        std::fs::create_dir(&config).unwrap();
        let red = "window > titlebar { background: #ff0000; }\n";
        std::fs::write(config.join("theme.css"), red).unwrap();
        let soon = Duration::from_millis(400);
        assert_eq!(theming.longest(soon), Some(Duration::from_millis(600)));
        for turn in [Duration::ZERO, soon, Duration::from_millis(999)] {
            assert!(!theming.refresh(turn), "not read again at {turn:?}");
            assert_eq!(titlebar(&theming), before);
        }
        assert!(theming.refresh(Duration::from_secs(1)), "read a second on");
        assert_eq!(titlebar(&theming), omorfos_config::Color::rgb(255, 0, 0));
        assert!(theming.as_fd().is_some(), "and watched from then on");
        assert!(theming.lost().is_none(), "nothing lost");
    }

    /// `config.yaml` going by the sun, on the equator, as far round as it
    /// is noon now, or midnight.
    fn by_the_sun(noon: bool) -> String {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::SystemTime::UNIX_EPOCH)
            .unwrap();
        #[expect(clippy::cast_precision_loss, reason = "the seconds of a day")]
        let hours = (now.as_secs() % 86_400) as f64 / 3600.0;
        let noon_here = (12.0 - hours) * 15.0;
        let midnight = (noon_here + 360.0) % 360.0 - 180.0;
        let longitude = [midnight, noon_here][usize::from(noon)];
        format!(
            "appearance: {{ scheme: auto, location: {{ latitude: 0, longitude: {longitude:.3} }} }}\n"
        )
    }

    #[test]
    fn while_day_turns_into_night_it_is_refreshed_a_step_at_a_time_until_it_is_night() {
        let directory = tempfile::tempdir().unwrap();
        let yaml = directory.path().join("config.yaml");
        std::fs::write(&yaml, by_the_sun(true)).unwrap();
        let (mut theming, _) = Theming::follow(Store::open(directory.path()));
        let day = titlebar(&theming);
        std::fs::write(&yaml, by_the_sun(false)).unwrap();
        let start = Duration::from_secs(100);
        assert!(theming.refresh(start), "begun");
        assert_eq!(titlebar(&theming), day, "drawn from the day");
        let next = theming.longest(start).unwrap();
        assert_eq!(next, omorfos_config::STEP, "woken for the next step");
        assert!(theming.refresh(start + next), "a step on");
        assert!(theming.refresh(start + omorfos_config::TURNING));
        assert_ne!(titlebar(&theming), day, "night");
        assert_eq!(theming.longest(start + omorfos_config::TURNING), None);
    }
}
