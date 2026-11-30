//! What was typed in the launcher, and the mode it was typed in, kept once
//! it closes for as long as `launcher.forget` says, to be there again if it
//! is opened meanwhile (ADR 122). It is kept in a file of the user's alone,
//! in memory and not on a disk, which the compositor removes as the session
//! locks.

use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use omorfos_config::Mode;

use crate::View;

/// The most of the file read back: what is typed is a line of a field, and
/// anything longer was not written by the launcher.
const LARGEST: u64 = 64 * 1024;

/// What everything, as against one mode's own, is called in the file.
const EVERYTHING: &str = "everything";

/// Keeps `typed`, typed in `view`, at `path` as of `now`: whole or not at
/// all, written beside it first, and readable by the user alone.
///
/// # Errors
///
/// Returns why it could not be written, as with a clock before 1970;
/// nothing is kept then.
pub(crate) fn keep(path: &Path, (view, typed): (View, &str), now: SystemTime) -> io::Result<()> {
    let at = now
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_secs();
    let text = format!("{at}\n{}\n{typed}", name(view));
    let beside = path.with_extension("new");
    // The directory it is in may not be there yet.
    let made = path.parent().map_or(Ok(()), |directory| {
        DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(directory)
    });
    made.and_then(|()| {
        OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&beside)
            .and_then(|mut file| file.write_all(text.as_bytes()))
            .and_then(|()| fs::rename(&beside, path))
    })
}

/// What was kept at `path`, if it was kept no more than `forget` seconds
/// before `now`, or at any time before it if `forget` is 0: the mode and
/// what was typed. Nothing if there is nothing there, if what is there is
/// not what the launcher writes, or if it says it was kept after `now`, as
/// a clock put back would have it.
pub(crate) fn taken_up(path: &Path, now: SystemTime, forget: u32) -> Option<(View, String)> {
    let mut text = String::new();
    let read = File::open(path).and_then(|file| file.take(LARGEST).read_to_string(&mut text));
    let (at, rest) = text.split_once('\n').filter(|_| read.is_ok())?;
    let (view, typed) = rest.split_once('\n')?;
    let at = UNIX_EPOCH.checked_add(Duration::from_secs(at.parse().ok()?))?;
    let since = now.duration_since(at).ok()?;
    let fresh = forget == 0 || since <= Duration::from_secs(u64::from(forget));
    let view = view_named(view)?;
    fresh.then(|| (view, typed.to_owned()))
}

/// Forgets what was kept at `path`, if anything was.
///
/// # Errors
///
/// Returns why it could not be taken away, if it is there.
pub(crate) fn forget(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        removed => removed,
    }
}

/// What `view` is called in the file.
const fn name(view: View) -> &'static str {
    match view {
        View::Generic => EVERYTHING,
        View::Mode(mode) => mode.name(),
    }
}

/// The view called `name` in the file, if one is.
fn view_named(name: &str) -> Option<View> {
    if name == EVERYTHING {
        return Some(View::Generic);
    }
    let mode = Mode::ALL.into_iter().find(|mode| mode.name() == name);
    mode.map(View::Mode)
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    fn at(seconds: u64) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(seconds)
    }

    #[test]
    fn what_was_typed_is_kept_with_its_mode_for_the_user_alone_and_read_back() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("launcher-typed");
        let programs = View::Mode(Mode::Programs);
        keep(&path, (programs, "fire fox"), at(1000)).unwrap();
        let mode = fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        assert!(
            !path.with_extension("new").exists(),
            "nothing left beside it"
        );
        let read = taken_up(&path, at(1000), 60);
        assert_eq!(read, Some((programs, "fire fox".to_owned())));
        keep(&path, (View::Generic, "2+2"), at(1000)).unwrap();
        let read = taken_up(&path, at(1000), 60);
        assert_eq!(read, Some((View::Generic, "2+2".to_owned())), "in place");
    }

    #[test]
    fn the_directory_it_is_kept_in_is_made_for_the_user_alone_if_it_is_not_there() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("omorfos/launcher-typed");
        keep(&path, (View::Generic, "notes"), at(1000)).unwrap();
        let mode = fs::metadata(directory.path().join("omorfos"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o700);
        assert!(taken_up(&path, at(1000), 60).is_some());
        // A file where the directory would be is a failure, kept nowhere.
        let blocked = directory.path().join("file");
        fs::write(&blocked, "").unwrap();
        assert!(
            keep(
                &blocked.join("launcher-typed"),
                (View::Generic, "x"),
                at(1000)
            )
            .is_err()
        );
    }

    #[test]
    fn what_was_kept_is_forgotten_once_the_time_has_gone_and_kept_regardless_with_none() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("launcher-typed");
        keep(&path, (View::Generic, "notes"), at(1000)).unwrap();
        assert!(taken_up(&path, at(1060), 60).is_some(), "a minute on");
        assert_eq!(taken_up(&path, at(1061), 60), None, "a second more");
        assert!(taken_up(&path, at(1_000_000), 0).is_some(), "0 is no time");
        assert_eq!(taken_up(&path, at(999), 60), None, "the clock put back");
    }

    #[test]
    fn nothing_is_taken_up_from_a_file_that_is_not_the_launchers() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("launcher-typed");
        assert_eq!(taken_up(&path, at(1000), 60), None, "none there");
        for written in ["", "1000", "1000\neverything", "soon\neverything\nx"] {
            fs::write(&path, written).unwrap();
            assert_eq!(taken_up(&path, at(1000), 60), None, "{written:?}");
        }
        fs::write(&path, "1000\nwindows\nx").unwrap();
        assert_eq!(taken_up(&path, at(1000), 60), None, "no such mode");
        fs::write(&path, [b'1', b'\n', 0xff, b'\n']).unwrap();
        assert_eq!(taken_up(&path, at(1000), 60), None, "not text");
        fs::write(&path, format!("{}\neverything\nx", u64::MAX)).unwrap();
        assert_eq!(taken_up(&path, at(1000), 60), None, "past any clock");
    }

    #[test]
    fn nothing_is_kept_by_a_clock_before_1970() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("launcher-typed");
        let before = UNIX_EPOCH - Duration::from_secs(1);
        assert!(keep(&path, (View::Generic, "x"), before).is_err());
        assert!(!path.exists());
    }

    #[test]
    fn what_is_forgotten_is_gone_and_forgetting_nothing_is_no_failure() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("launcher-typed");
        forget(&path).unwrap();
        keep(&path, (View::Generic, "notes"), at(1000)).unwrap();
        forget(&path).unwrap();
        assert!(!path.exists());
        // A directory in its place cannot be taken away as a file.
        fs::create_dir(&path).unwrap();
        assert!(forget(&path).is_err());
        assert!(keep(&path, (View::Generic, "x"), at(1000)).is_err());
        let beside = directory.path().join("launcher-typed.new");
        fs::remove_file(&beside).unwrap();
        fs::create_dir(&beside).unwrap();
        assert!(
            keep(&path, (View::Generic, "x"), at(1000)).is_err(),
            "nor written beside"
        );
    }
}
