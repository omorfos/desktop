//! Pictures of the screen: a program that may take them is given what
//! the screen shows, and the user is shown that it is happening.

use std::fs::File;
use std::os::unix::fs::FileExt;
use std::time::Duration;

use omorfos::{Input, Roles};
use wayland_client::protocol::wl_buffer::WlBuffer;
use wayland_client::protocol::wl_shm::Format;
use wayland_protocols::ext::image_copy_capture::v1::client::{
    ext_image_copy_capture_frame_v1::{ExtImageCopyCaptureFrameV1, FailureReason},
    ext_image_copy_capture_session_v1::ExtImageCopyCaptureSessionV1,
};

use crate::common::{Client, Event, HEIGHT, Picture, Session, Toplevel, WIDTH, mapped, open_on};
use crate::windows::{BACKGROUND, BLUE, GREEN, RED, SENT};
use wayland_protocols::wp::cursor_shape::v1::client::wp_cursor_shape_device_v1::Shape;

/// The dot in the middle of the mark that says the screen is captured.
const DOT: u32 = 0xfff8_616d;
/// The middle of the mark: it is 24 by 16, and 8 from the top and the
/// right of the screen.
const MARK: (i32, i32) = (WIDTH - 8 - 12, 8 + 8);

type Taking = ExtImageCopyCaptureSessionV1;

/// A program that may take pictures of the screen.
pub(crate) fn camera(session: &mut Session) -> Client {
    session.connect_as(Roles::CAPTURE)
}

/// Asks for a picture in `buffer`, without waiting for it.
pub(crate) fn ask(
    client: &Client,
    taking: &Taking,
    buffer: &WlBuffer,
) -> ExtImageCopyCaptureFrameV1 {
    let frame = client.shot(taking);
    frame.attach_buffer(buffer);
    frame.damage_buffer(0, 0, WIDTH, HEIGHT);
    frame.capture();
    frame
}

/// What came of a picture asked for: the events about it, once the
/// screen has been drawn.
pub(crate) fn develop(session: &mut Session, client: &mut Client) -> Vec<Event> {
    session.roundtrip(client);
    session.draw();
    session.roundtrip(client);
    client.take_events()
}

/// Takes a picture of the first screen as it is now.
pub(crate) fn snap(
    session: &mut Session,
    client: &mut Client,
    taking: &Taking,
) -> (Picture, Vec<Event>) {
    let (file, buffer) = client.shot_buffer((WIDTH, HEIGHT));
    let frame = ask(client, taking, &buffer);
    let events = develop(session, client);
    frame.destroy();
    (picture(&file), events)
}

fn picture(file: &File) -> Picture {
    Picture::read(file, WIDTH)
}

/// A picture of the whole screen, as a program that may take one is given
/// it.
pub(crate) fn photographed(session: &mut Session) -> Picture {
    let mut camera = camera(session);
    let taking = camera.capture(0, false);
    snap(session, &mut camera, &taking).0
}

/// How many colours there are in `picture` from `left`, `top` to before
/// `right`, `bottom`: one where nothing is written, more where anything
/// is.
pub(crate) fn colours(
    picture: &Picture,
    (left, top, right, bottom): (i32, i32, i32, i32),
) -> usize {
    let mut seen: Vec<u32> = (top..bottom)
        .flat_map(|y| (left..right).map(move |x| (x, y)))
        .map(|(x, y)| picture.at(x, y))
        .collect();
    seen.sort_unstable();
    seen.dedup();
    seen.len()
}

#[test]
fn a_program_that_may_is_given_what_the_screen_shows() {
    let mut session = Session::new();
    let mut app = session.connect();
    session.open(&mut app, "app", (200, 100), RED);
    let mut camera = camera(&mut session);

    let taking = camera.capture(0, false);
    session.roundtrip(&mut camera);
    let width = WIDTH.unsigned_abs();
    let told = [
        Event::CaptureSize(width, HEIGHT.unsigned_abs()),
        Event::CaptureFormat(Format::Xrgb8888),
        Event::CaptureKnown,
    ];
    assert_eq!(camera.take_events(), told);

    let (shot, events) = snap(&mut session, &mut camera, &taking);
    let whole = Event::ShotDamage(0, 0, WIDTH, HEIGHT);
    assert_eq!(events, [whole, Event::ShotReady], "the first is all new");
    assert_eq!(shot.at(10, 10), RED, "the window");
    assert_eq!(shot.at(199, 99), RED);
    assert_eq!(shot.at(300, 300), BACKGROUND, "the desktop");
    assert_eq!(shot.at(WIDTH - 1, HEIGHT - 1), BACKGROUND);

    // Having finished, it lets go of everything.
    taking.destroy();
    camera.finish_capturing();
    session.roundtrip(&mut camera);
}

#[test]
fn a_mark_is_shown_while_pictures_are_taken_and_is_not_in_them() {
    let mut session = Session::new();
    let mut camera = camera(&mut session);
    assert_eq!(session.draw().at(MARK.0, MARK.1), BACKGROUND);

    let taking = camera.capture(0, false);
    session.roundtrip(&mut camera);
    assert_eq!(session.draw().at(MARK.0, MARK.1), DOT, "as soon as it may");

    let (shot, _) = snap(&mut session, &mut camera, &taking);
    assert_eq!(shot.at(MARK.0, MARK.1), BACKGROUND, "not in the picture");
    assert_eq!(session.draw().at(MARK.0, MARK.1), DOT, "but on the screen");

    // It stays a moment after the last picture, so that one picture
    // cannot be taken unseen, and then goes.
    taking.destroy();
    session.roundtrip(&mut camera);
    session.advance(Duration::from_millis(1400));
    assert_eq!(session.draw().at(MARK.0, MARK.1), DOT);
    session.advance(Duration::from_millis(200));
    assert_eq!(session.draw().at(MARK.0, MARK.1), BACKGROUND);
}

#[test]
fn a_line_goes_round_a_screen_only_once_it_is_taken_again_and_again() {
    let mut session = Session::new();
    let mut camera = camera(&mut session);
    let taking = camera.capture(0, false);
    session.roundtrip(&mut camera);
    let edge = (0, HEIGHT / 2);
    // One picture, as a screenshot takes, has the mark and no line.
    let _ = snap(&mut session, &mut camera, &taking);
    let screen = session.draw();
    assert_eq!(screen.at(MARK.0, MARK.1), DOT);
    assert_eq!(
        screen.at(edge.0, edge.1),
        BACKGROUND,
        "no line for one picture"
    );
    // Another asked for, as sharing goes on taking them, and the line is
    // round it. It is in no picture, which the tests of sharing show.
    let _ = snap(&mut session, &mut camera, &taking);
    assert_ne!(session.draw().at(edge.0, edge.1), BACKGROUND, "the line");
}

#[test]
fn a_line_goes_round_a_window_only_once_it_is_taken_again_and_again_and_is_in_no_picture() {
    let mut session = Session::new();
    let mut app = session.connect();
    session.open(&mut app, "app", (200, 100), RED);
    let mut sharer = window_camera(&mut session);
    session.roundtrip(&mut sharer);
    let taking = sharer.capture_window("app");
    session.roundtrip(&mut sharer);
    // The window's right side, just inside it.
    let side = (199, 50);
    let _ = snap_sized(&mut session, &mut sharer, &taking, (200, 100));
    assert_eq!(
        session.draw().at(side.0, side.1),
        RED,
        "no line for one picture"
    );
    let _ = snap_sized(&mut session, &mut sharer, &taking, (200, 100));
    assert_ne!(session.draw().at(side.0, side.1), RED, "the line");
    // A picture of the screen taken meanwhile has the window, and no line.
    let mut screen = camera(&mut session);
    let whole = screen.capture(0, false);
    session.roundtrip(&mut screen);
    let (picture, _) = snap(&mut session, &mut screen, &whole);
    assert_eq!(picture.at(side.0, side.1), RED, "not in a picture");
}

#[test]
fn the_mark_is_only_on_the_screen_pictures_are_taken_of() {
    let mut session = Session::new();
    session.add_output((WIDTH, HEIGHT));
    let mut camera = camera(&mut session);
    let _taking = camera.capture(1, false);
    session.roundtrip(&mut camera);
    assert_eq!(session.draw_on(1).at(MARK.0, MARK.1), DOT);
    assert_eq!(session.draw_on(0).at(MARK.0, MARK.1), BACKGROUND);
}

#[test]
fn the_mark_follows_the_theme() {
    let mut session = Session::new();
    let mut camera = camera(&mut session);
    let _taking = camera.capture(0, false);
    session.roundtrip(&mut camera);
    assert_eq!(session.draw().at(MARK.0, MARK.1), DOT);
    session.write_config("theme.css", "capture { color: #00ff00; }");
    session.settle();
    assert_eq!(session.draw().at(MARK.0, MARK.1), GREEN);
}

#[test]
fn an_ordinary_program_is_given_no_pictures_and_the_user_is_told() {
    let mut session = Session::new();
    let mut client = session.connect_plain();
    let taking = client.capture(0, false);
    session.roundtrip(&mut client);
    assert_eq!(client.take_events(), [Event::CaptureStopped]);
    // What is in that corner is the notice, which says what was refused.
    assert_ne!(session.draw().at(MARK.0, MARK.1), DOT, "nothing is taken");

    let said: Vec<String> = session.compositor().events().map(str::to_owned).collect();
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].contains("asked to take pictures of the screen"),
        "{said:?}"
    );
    assert!(said[0].contains("may: [capture]"), "{said:?}");

    // A picture it asks for all the same fails.
    let (file, buffer) = client.shot_buffer((WIDTH, HEIGHT));
    let _frame = ask(&client, &taking, &buffer);
    let events = develop(&mut session, &mut client);
    assert_eq!(events, [Event::ShotFailed(FailureReason::Stopped)]);
    assert_eq!(picture(&file).at(10, 10), 0, "nothing was written");
}

#[test]
fn the_pointer_is_in_a_picture_only_if_the_program_asks() {
    let mut session = Session::new();
    let themes = session.install_cursors("default", &[("default", 8, BLUE)]);
    session.compositor_mut().set_cursor_themes(themes);
    session.compositor_mut().show_pointer();
    session
        .compositor_mut()
        .input(Input::Motion { x: 300.0, y: 200.0 }, 0);
    let mut camera = camera(&mut session);
    assert_eq!(session.draw().at(303, 203), BLUE, "the pointer is drawn");

    // Both are asked for at once, and both are taken when the screen is
    // next drawn.
    let without = camera.capture(0, false);
    let with = camera.capture(0, true);
    let (plain, first) = camera.shot_buffer((WIDTH, HEIGHT));
    let (pointed, second) = camera.shot_buffer((WIDTH, HEIGHT));
    let _first = ask(&camera, &without, &first);
    let _second = ask(&camera, &with, &second);
    let events = develop(&mut session, &mut camera);
    assert_eq!(
        events
            .iter()
            .filter(|event| **event == Event::ShotReady)
            .count(),
        2
    );
    assert_eq!(picture(&plain).at(303, 203), BACKGROUND);
    assert_eq!(picture(&pointed).at(303, 203), BLUE);
    assert_eq!(session.draw().at(303, 203), BLUE, "and still on the screen");
}

#[test]
fn only_what_has_changed_and_what_the_program_says_is_stale_is_written() {
    use std::os::unix::fs::FileExt;
    let mut session = Session::new();
    let mut app = session.connect();
    let window = session.open(&mut app, "app", (200, 100), RED);
    let mut camera = camera(&mut session);
    let taking = camera.capture(0, false);
    snap(&mut session, &mut camera, &taking);

    // A buffer of the program's that holds something else altogether, of
    // which it says only the bottom right corner is out of date.
    let (file, buffer) = camera.shot_buffer((WIDTH, HEIGHT));
    let old = 0x1234_5678_u32
        .to_le_bytes()
        .repeat((WIDTH * HEIGHT) as usize);
    file.write_all_at(&old, 0).unwrap();
    let frame = camera.shot(&taking);
    frame.attach_buffer(&buffer);
    frame.damage_buffer(WIDTH - 4, HEIGHT - 4, 4, 4);
    frame.capture();
    app.fill(&window.surface, (200, 100), GREEN);
    session.roundtrip(&mut app);
    let events = develop(&mut session, &mut camera);
    assert_eq!(events.last(), Some(&Event::ShotReady));
    let shot = picture(&file);
    assert_eq!(shot.at(100, 80), GREEN, "what changed is written");
    let corner = shot.at(WIDTH - 2, HEIGHT - 2) & 0x00ff_ffff;
    assert_eq!(corner, BACKGROUND & 0x00ff_ffff, "and what was stale");
    assert_eq!(shot.at(400, 400), 0x1234_5678, "and nothing else");
}

#[test]
fn a_picture_after_the_first_waits_for_something_to_change() {
    let mut session = Session::new();
    let mut app = session.connect();
    let window = session.open(&mut app, "app", (200, 100), RED);
    let mut camera = camera(&mut session);
    let taking = camera.capture(0, false);
    snap(&mut session, &mut camera, &taking);

    let (file, buffer) = camera.shot_buffer((WIDTH, HEIGHT));
    let _frame = ask(&camera, &taking, &buffer);
    assert_eq!(
        develop(&mut session, &mut camera),
        [],
        "nothing has changed"
    );
    assert_eq!(picture(&file).at(10, 10), 0);

    app.fill(&window.surface, (200, 100), GREEN);
    session.roundtrip(&mut app);
    let events = develop(&mut session, &mut camera);
    assert_eq!(events.last(), Some(&Event::ShotReady));
    assert_eq!(picture(&file).at(10, 10), GREEN);
    // What is said to have changed is the window, not all of the screen.
    let changed = |event: &Event| match event {
        Event::ShotDamage(x, y, width, height) => Some((*x, *y, *width, *height)),
        _ => None,
    };
    let changed: Vec<_> = events.iter().filter_map(changed).collect();
    assert_ne!(changed, []);
    assert!(
        changed
            .iter()
            .all(|(.., width, height)| *width <= 200 && *height <= 100),
        "{changed:?}"
    );
}

/// What a picture holds before anything is written into it.
const UNWRITTEN: u32 = 0x1234_5678;

/// Where `count` pixels apart from each other go, in rows, in a square
/// `side` pixels wide from the top left corner.
fn dots(count: i32, side: i32) -> impl Iterator<Item = (i32, i32)> {
    let across = count.isqrt();
    let step = side / across;
    (0..count).map(move |each| ((each % across) * step, (each / across) * step))
}

/// Shows `color` in `window`, of `size`, saying that only the pixels at
/// `changed` have changed, as a program may that draws many small things.
fn change(
    session: &mut Session,
    app: &mut Client,
    window: &Toplevel,
    (size, color): ((i32, i32), u32),
    changed: impl Iterator<Item = (i32, i32)>,
) {
    let surface = &window.surface;
    surface.attach(Some(&app.buffer(size, color)), 0, 0);
    for (each, (x, y)) in changed.enumerate() {
        surface.damage_buffer(x, y, 1, 1);
        // Read as it goes, as the client and the compositor here take
        // turns on one thread.
        if each % 1024 == 1023 {
            session.roundtrip(app);
        }
    }
    surface.commit();
    session.roundtrip(app);
}

#[test]
fn many_small_changes_are_told_and_written_in_a_few_rectangles_to_every_program_taking_pictures() {
    let mut session = Session::new();
    let mut app = session.connect();
    let window = session.open(&mut app, "app", (400, 400), RED);
    let mut camera = camera(&mut session);
    let takings: Vec<Taking> = (0..16).map(|_| camera.capture(0, false)).collect();
    for taking in &takings {
        snap(&mut session, &mut camera, taking);
    }
    let frame = session.compositor().desktop().frames().next().unwrap();
    let at = frame.client().origin;
    let at = (at.x, at.y);

    let buffers: Vec<_> = takings
        .iter()
        .map(|taking| {
            let (file, buffer) = camera.shot_buffer((WIDTH, HEIGHT));
            let unwritten = UNWRITTEN.to_le_bytes().repeat((WIDTH * HEIGHT) as usize);
            file.write_all_at(&unwritten, 0).unwrap();
            let frame = camera.shot(taking);
            frame.attach_buffer(&buffer);
            frame.capture();
            (file, frame)
        })
        .collect();
    session.roundtrip(&mut camera);
    // Four thousand pixels, each its own rectangle, which told to sixteen
    // takings is more than a connection holds.
    change(
        &mut session,
        &mut app,
        &window,
        ((400, 400), GREEN),
        dots(4096, 384),
    );
    session.render();
    let mut events = Vec::new();
    while events
        .iter()
        .filter(|event| **event == Event::ShotReady)
        .count()
        < takings.len()
    {
        session.roundtrip(&mut camera);
        events.extend(camera.take_events());
    }

    let told = events
        .iter()
        .filter(|event| matches!(event, Event::ShotDamage(..)));
    assert!(told.count() <= 16 * takings.len(), "each is told a few");
    for (file, _) in &buffers {
        let shot = picture(file);
        for (x, y) in dots(4096, 384) {
            assert_eq!(
                shot.at(at.0 + x, at.1 + y),
                GREEN,
                "what changed is written"
            );
        }
        // Nothing of the window beyond the rectangle round what changed,
        // though it is all green now.
        for (x, y) in [(390, 10), (10, 390)] {
            let (x, y) = (at.0 + x, at.1 + y);
            assert_eq!(shot.at(x, y), UNWRITTEN, "nothing is written at {x}, {y}");
        }
    }
}

#[test]
fn a_buffer_that_is_not_as_asked_fails_the_picture() {
    let mut session = Session::new();
    let mut camera = camera(&mut session);
    let taking = camera.capture(0, false);
    session.roundtrip(&mut camera);
    camera.take_events();
    let failed = [Event::ShotFailed(FailureReason::BufferConstraints)];

    // Too small.
    let (file, buffer) = camera.shot_buffer((WIDTH / 2, HEIGHT));
    let frame = ask(&camera, &taking, &buffer);
    assert_eq!(develop(&mut session, &mut camera)[..], failed);
    assert_eq!(Picture::read(&file, WIDTH / 2).at(10, 10), 0);
    frame.destroy();

    // Not memory shared with the compositor at all.
    let buffer = camera.pixel_buffer();
    let frame = ask(&camera, &taking, &buffer);
    assert_eq!(develop(&mut session, &mut camera)[..], failed);
    frame.destroy();

    // The next, in a buffer as asked, is still the first to be taken.
    let (shot, events) = snap(&mut session, &mut camera, &taking);
    assert_eq!(events.last(), Some(&Event::ShotReady));
    assert_eq!(shot.at(10, 10), BACKGROUND);
}

#[test]
fn a_picture_is_given_in_memory_a_program_made_as_most_make_it() {
    let mut session = Session::new();
    let mut app = session.connect();
    session.open(&mut app, "app", (200, 100), RED);
    let mut camera = camera(&mut session);
    let taking = camera.capture(0, false);
    session.roundtrip(&mut camera);
    camera.take_events();

    // Not a file in a directory, but memory with no name.
    let (memory, buffer) = camera.shot_buffer_in_memory((WIDTH, HEIGHT));
    let frame = ask(&camera, &taking, &buffer);
    assert_eq!(
        develop(&mut session, &mut camera).last(),
        Some(&Event::ShotReady)
    );
    frame.destroy();
    assert_eq!(picture(&memory).at(10, 10), RED);
    assert_eq!(picture(&memory).at(300, 300), BACKGROUND);
}

#[test]
fn a_program_that_makes_its_file_shorter_is_given_no_picture_and_the_file_stays_short() {
    let mut session = Session::new();
    let mut camera = camera(&mut session);
    let taking = camera.capture(0, false);
    session.roundtrip(&mut camera);
    camera.take_events();

    // The last row of the buffer is no longer in the file.
    let (file, buffer) = camera.shot_buffer((WIDTH, HEIGHT));
    let short = u64::try_from(WIDTH * 4 * (HEIGHT - 1)).unwrap();
    file.set_len(short).unwrap();
    let frame = ask(&camera, &taking, &buffer);
    let failed = [Event::ShotFailed(FailureReason::BufferConstraints)];
    assert_eq!(develop(&mut session, &mut camera)[..], failed);
    assert_eq!(file.metadata().unwrap().len(), short, "not made longer");
    frame.destroy();
}

#[test]
fn a_picture_goes_into_the_file_of_its_own_buffer_and_one_let_go_of_is_closed() {
    let mut session = Session::new();
    let mut app = session.connect();
    let window = session.open(&mut app, "app", (200, 100), RED);
    let mut camera = camera(&mut session);
    let taking = camera.capture(0, false);
    session.roundtrip(&mut camera);
    camera.take_events();

    let (first, buffer) = camera.shot_buffer((WIDTH, HEIGHT));
    let frame = ask(&camera, &taking, &buffer);
    assert_eq!(
        develop(&mut session, &mut camera).last(),
        Some(&Event::ShotReady)
    );
    frame.destroy();
    assert_eq!(picture(&first).at(10, 10), RED);

    // The program lets go of the buffer and clears its file. Once the
    // compositor has let go of its memory, the next buffer's is likely to
    // be put where the first one's was.
    buffer.destroy();
    session.roundtrip(&mut camera);
    session.eventually(|_| !mapped(&first));
    let cleared = vec![0; usize::try_from(WIDTH * HEIGHT * 4).unwrap()];
    first.write_all_at(&cleared, 0).unwrap();
    let (second, buffer) = camera.shot_buffer((WIDTH, HEIGHT));
    session.roundtrip(&mut camera);
    app.fill(&window.surface, (200, 100), GREEN);
    session.roundtrip(&mut app);
    let frame = ask(&camera, &taking, &buffer);
    assert_eq!(
        develop(&mut session, &mut camera).last(),
        Some(&Event::ShotReady)
    );
    frame.destroy();
    assert_eq!(
        picture(&second).at(10, 10),
        GREEN,
        "the picture is in the new buffer"
    );
    assert_eq!(picture(&first).at(10, 10), 0, "and not in the old");

    // Nothing of the compositor's is left open on the old file: only the
    // program's own.
    session.eventually(|_| open_on(&first) == 1);
}

#[test]
fn a_picture_asked_for_before_the_screen_changes_size_fails_and_the_next_is_taken_at_once() {
    let mut session = Session::new();
    let mut camera = camera(&mut session);
    let taking = camera.capture(0, false);
    snap(&mut session, &mut camera, &taking);

    // Asked for in memory made to the size the screen was, and drawn once
    // it is smaller: the memory would hold the picture, but is not what
    // pictures are made to now.
    let (_file, buffer) = camera.shot_buffer((WIDTH, HEIGHT));
    let frame = ask(&camera, &taking, &buffer);
    session.roundtrip(&mut camera);
    session.resize_output((320, 240));
    let events = develop(&mut session, &mut camera);
    let failed = Event::ShotFailed(FailureReason::BufferConstraints);
    assert!(events.contains(&failed), "{events:?}");
    frame.destroy();

    // The next, in memory of the new size, is the first at that size, and
    // is taken at once, though nothing on the screen has changed.
    let (file, buffer) = camera.shot_buffer((320, 240));
    let _frame = ask(&camera, &taking, &buffer);
    let events = develop(&mut session, &mut camera);
    assert_eq!(events.last(), Some(&Event::ShotReady), "{events:?}");
    assert_eq!(Picture::read(&file, 320).at(10, 10), BACKGROUND);
}

#[test]
fn nothing_is_given_while_the_session_is_locked() {
    let mut session = Session::new();
    let mut app = session.connect();
    session.open(&mut app, "secret", (200, 100), RED);
    let mut camera = camera(&mut session);
    let taking = camera.capture(0, false);
    session.roundtrip(&mut camera);
    camera.take_events();

    let mut locker = session.connect();
    let lock = locker.lock();
    let surface = locker.lock_surface(&lock);
    session.roundtrip(&mut locker);
    locker.fill(&surface, (WIDTH, HEIGHT), GREEN);
    session.roundtrip(&mut locker);
    session.draw();
    session.send_frames(Duration::from_millis(16));
    session.roundtrip(&mut locker);
    assert!(locker.take_events().contains(&Event::Locked));

    let (file, buffer) = camera.shot_buffer((WIDTH, HEIGHT));
    let _frame = ask(&camera, &taking, &buffer);
    let events = develop(&mut session, &mut camera);
    assert_eq!(events, [Event::ShotFailed(FailureReason::Unknown)]);
    assert_eq!(
        picture(&file).at(10, 10),
        0,
        "neither the locker nor what is behind it"
    );
}

#[test]
fn a_program_is_told_when_its_screen_changes_size_or_goes() {
    let mut session = Session::new();
    let second = session.add_output((WIDTH, HEIGHT));
    let mut camera = camera(&mut session);
    let taking = camera.capture(1, false);
    session.roundtrip(&mut camera);
    camera.take_events();

    session.compositor_mut().resize_output(&second, (320, 240));
    session.roundtrip(&mut camera);
    let told = [
        Event::CaptureSize(320, 240),
        Event::CaptureFormat(Format::Xrgb8888),
        Event::CaptureKnown,
    ];
    let events = camera.take_events();
    assert!(
        told.iter().all(|event| events.contains(event)),
        "{events:?}"
    );

    // A picture is asked for, and the screen is unplugged before it is
    // taken: the picture fails and no more are given.
    let (_file, buffer) = camera.shot_buffer((320, 240));
    let _frame = ask(&camera, &taking, &buffer);
    session.roundtrip(&mut camera);
    session.compositor_mut().remove_output(&second);
    session.roundtrip(&mut camera);
    let events = camera.take_events();
    assert!(events.contains(&Event::CaptureStopped), "{events:?}");
    assert!(
        events.contains(&Event::ShotFailed(FailureReason::Stopped)),
        "{events:?}"
    );
}

/// How large a picture of the pointer is, across and down.
const POINTER: i32 = 256;

/// A session whose pointer is drawn from a theme of squares 8 pixels
/// across, one pixel in from whose corner is the pointer's position: blue
/// for the ordinary pointer and green over text. The pointer is at
/// `(300, 200)`.
fn pointing() -> Session {
    let mut session = Session::new();
    let themes = session.install_cursors("default", &[("default", 8, BLUE), ("text", 8, GREEN)]);
    session.compositor_mut().set_cursor_themes(themes);
    session.compositor_mut().show_pointer();
    session
        .compositor_mut()
        .input(Input::Motion { x: 300.0, y: 200.0 }, 0);
    session
}

/// Asks for a picture of the pointer, and returns what came of it and
/// where it was put.
fn point(session: &mut Session, camera: &mut Client, taking: &Taking) -> (Vec<Event>, Picture) {
    let (file, buffer) = camera.shot_buffer_of((POINTER, POINTER), Format::Argb8888);
    let frame = ask(camera, taking, &buffer);
    let events = develop(session, camera);
    frame.destroy();
    (events, Picture::read(&file, POINTER))
}

#[test]
fn a_program_following_the_pointer_is_told_where_it_is_and_given_its_picture() {
    let mut session = pointing();
    let mut camera = camera(&mut session);
    let (cursor, taking) = camera.capture_pointer(0);
    session.roundtrip(&mut camera);
    session.step();
    session.roundtrip(&mut camera);
    let told = [
        Event::CaptureSize(256, 256),
        Event::CaptureFormat(Format::Argb8888),
        Event::CaptureKnown,
        Event::PointerEntered,
        Event::PointerTip(1, 1),
        Event::PointerAt(300, 200),
    ];
    assert_eq!(camera.take_events(), told);

    // Its picture is the pointer's own, at the top left corner, and
    // nothing round it.
    let (events, picture) = point(&mut session, &mut camera, &taking);
    let whole = Event::ShotDamage(0, 0, POINTER, POINTER);
    assert_eq!(events, [whole.clone(), Event::ShotReady]);
    assert_eq!(picture.at(4, 4), BLUE);
    assert_eq!(picture.at(100, 100), 0, "what is not the pointer is clear");

    // It moving is only told; its picture is taken again only once it
    // looks different.
    let (file, buffer) = camera.shot_buffer_of((POINTER, POINTER), Format::Argb8888);
    let frame = ask(&camera, &taking, &buffer);
    session
        .compositor_mut()
        .input(Input::Motion { x: 310.0, y: 205.0 }, 0);
    assert_eq!(
        develop(&mut session, &mut camera),
        [Event::PointerAt(310, 205)]
    );
    let mut app = session.connect();
    session.open(&mut app, "app", (200, 100), RED);
    session
        .compositor_mut()
        .input(Input::Motion { x: 50.0, y: 50.0 }, 0);
    session.roundtrip(&mut app);
    app.set_cursor_shape(Shape::Text);
    session.roundtrip(&mut app);
    let events = develop(&mut session, &mut camera);
    assert_eq!(events, [Event::PointerAt(50, 50), whole, Event::ShotReady]);
    assert_eq!(Picture::read(&file, POINTER).at(4, 4), GREEN);
    frame.destroy();

    // A pointer an application draws is given as it draws it, and again
    // when it changes; one it hides, as nothing.
    let drawn = app.surface();
    app.fill(&drawn, (8, 8), RED);
    app.set_cursor(Some(&drawn), (2, 2));
    session.roundtrip(&mut app);
    let (events, picture) = point(&mut session, &mut camera, &taking);
    assert!(events.contains(&Event::PointerTip(2, 2)), "{events:?}");
    assert_eq!(picture.at(4, 4), RED);
    assert_eq!(picture.at(100, 100), 0, "what is not the pointer is clear");
    app.fill(&drawn, (8, 8), GREEN);
    session.roundtrip(&mut app);
    let (_, picture) = point(&mut session, &mut camera, &taking);
    assert_eq!(picture.at(4, 4), GREEN);
    app.set_cursor(None, (0, 0));
    session.roundtrip(&mut app);
    let (events, picture) = point(&mut session, &mut camera, &taking);
    assert_eq!(events[0], Event::PointerTip(0, 0));
    assert_eq!(picture.at(4, 4), 0);

    // Leaving the screen and coming back is told; away from the
    // application that hid it, the pointer is shown again, which is told
    // once it is back: nothing of it is told between leaving and entering.
    session.add_output((WIDTH, HEIGHT));
    let on_the_second = Input::Motion {
        x: f64::from(WIDTH + 10),
        y: 10.0,
    };
    session.compositor_mut().input(on_the_second, 0);
    let events = develop(&mut session, &mut camera);
    assert_eq!(events, [Event::PointerLeft]);
    session
        .compositor_mut()
        .input(Input::Motion { x: 20.0, y: 30.0 }, 0);
    let events = develop(&mut session, &mut camera);
    let back = [
        Event::PointerEntered,
        Event::PointerTip(1, 1),
        Event::PointerAt(20, 30),
    ];
    assert_eq!(events, back);

    // A program that lets go of the pointer's pictures is still told where
    // it is; one that stops following it is told nothing more.
    taking.destroy();
    session
        .compositor_mut()
        .input(Input::Motion { x: 40.0, y: 30.0 }, 0);
    assert_eq!(
        develop(&mut session, &mut camera),
        [Event::PointerAt(40, 30)]
    );
    cursor.destroy();
    session
        .compositor_mut()
        .input(Input::Motion { x: 50.0, y: 30.0 }, 0);
    assert_eq!(develop(&mut session, &mut camera), []);
}

#[test]
fn a_picture_of_the_pointer_is_taken_only_in_a_buffer_it_fits_and_not_while_locked() {
    let mut session = pointing();
    let mut camera = camera(&mut session);
    let (_cursor, taking) = camera.capture_pointer(0);
    session.roundtrip(&mut camera);
    camera.take_events();
    let (file, buffer) = camera.shot_buffer((POINTER, POINTER));
    let frame = ask(&camera, &taking, &buffer);
    let failed = Event::ShotFailed(FailureReason::BufferConstraints);
    assert_eq!(develop(&mut session, &mut camera), [failed]);
    assert_eq!(picture(&file).at(4, 4), 0, "nothing was written");
    frame.destroy();

    let mut locker = session.connect();
    let lock = locker.lock();
    let surface = locker.lock_surface(&lock);
    session.roundtrip(&mut locker);
    locker.fill(&surface, (WIDTH, HEIGHT), GREEN);
    session.roundtrip(&mut locker);
    session.draw();
    session.send_frames(Duration::from_millis(16));
    session.roundtrip(&mut locker);
    let (events, _) = point(&mut session, &mut camera, &taking);
    let failed = Event::ShotFailed(FailureReason::Unknown);
    assert_eq!(events, [Event::PointerLeft, failed]);
}

#[test]
fn a_program_following_the_pointer_is_told_nothing_of_it_while_locked() {
    let mut session = pointing();
    let mut camera = camera(&mut session);
    let (_cursor, _taking) = camera.capture_pointer(0);
    session.roundtrip(&mut camera);
    session.step();
    session.roundtrip(&mut camera);
    let told = camera.take_events();
    assert!(told.contains(&Event::PointerAt(300, 200)), "{told:?}");

    // Locking takes the pointer away from it, and moving it over the
    // lock screen is not told.
    let mut locker = session.connect();
    let lock = locker.lock();
    let surface = locker.lock_surface(&lock);
    session.roundtrip(&mut locker);
    locker.fill(&surface, (WIDTH, HEIGHT), GREEN);
    session.roundtrip(&mut locker);
    session.draw();
    session.send_frames(Duration::from_millis(16));
    session.roundtrip(&mut locker);
    assert!(session.compositor().is_locked());
    let events = develop(&mut session, &mut camera);
    assert_eq!(events, [Event::PointerLeft], "and nothing after it");
    for (x, y) in [(310.0, 205.0), (40.0, 30.0)] {
        session.compositor_mut().input(Input::Motion { x, y }, 0);
        assert_eq!(develop(&mut session, &mut camera), []);
    }

    // Unlocked, it is told where the pointer is again, and as it moves;
    // the hotspot it was last told has not changed, and is not told again.
    lock.unlock_and_destroy();
    session.roundtrip(&mut locker);
    let events = develop(&mut session, &mut camera);
    assert_eq!(events, [Event::PointerEntered, Event::PointerAt(40, 30)]);
    session
        .compositor_mut()
        .input(Input::Motion { x: 50.0, y: 30.0 }, 0);
    let events = develop(&mut session, &mut camera);
    assert_eq!(events, [Event::PointerAt(50, 30)]);
}

#[test]
fn the_pointer_is_followed_over_a_screen_or_a_window_by_a_program_that_may() {
    let mut session = pointing();
    // Not by one that may not, and the user is told.
    let mut plain = session.connect_plain();
    let _refused = plain.capture_pointer(0);
    session.roundtrip(&mut plain);
    session.step();
    session.roundtrip(&mut plain);
    assert_eq!(plain.take_events(), [Event::CaptureStopped]);
    let said: Vec<String> = session.compositor().events().map(str::to_owned).collect();
    assert!(said[0].contains("asked to follow the pointer"), "{said:?}");
    let mut app = session.connect();

    // Over a window, where it is in a picture of the window, from its
    // corner, while it is over it.
    let mut camera = session.connect_as(Roles::CAPTURE.with(Roles::PANEL));
    session.open(&mut app, "app", (200, 100), RED);
    session.roundtrip(&mut camera);
    let (_cursor, _taking) = camera.capture_pointer_over_window("app");
    session.roundtrip(&mut camera);
    session.step();
    session.roundtrip(&mut camera);
    let events = camera.take_events();
    assert!(!events.contains(&Event::CaptureStopped), "{events:?}");
    assert!(!events.contains(&Event::PointerEntered), "{events:?}");
    session
        .compositor_mut()
        .input(Input::Motion { x: 50.0, y: 40.0 }, 0);
    session.step();
    session.roundtrip(&mut camera);
    let events = camera.take_events();
    assert!(events.contains(&Event::PointerEntered), "{events:?}");
    assert!(events.contains(&Event::PointerAt(50, 40)), "{events:?}");
    session
        .compositor_mut()
        .input(Input::Motion { x: 300.0, y: 200.0 }, 0);
    session.step();
    session.roundtrip(&mut camera);
    assert!(camera.take_events().contains(&Event::PointerLeft));

    // Over a screen that goes, the pointer is no longer followed, and
    // the program is told it has left if it was over it.
    let second = session.add_output((WIDTH, HEIGHT));
    let third = session.add_output((WIDTH, HEIGHT));
    session.roundtrip(&mut camera);
    let over = Input::Motion {
        x: f64::from(WIDTH + 10),
        y: 10.0,
    };
    session.compositor_mut().input(over, 0);
    let (_over, _) = camera.capture_pointer(1);
    let (_away, _) = camera.capture_pointer(2);
    session.roundtrip(&mut camera);
    session.step();
    session.roundtrip(&mut camera);
    camera.take_events();
    session.compositor_mut().remove_output(&third);
    session.compositor_mut().remove_output(&second);
    session.step();
    session.roundtrip(&mut camera);
    let events = camera.take_events();
    let stopped = events
        .iter()
        .filter(|event| **event == Event::CaptureStopped);
    assert_eq!(stopped.count(), 2, "{events:?}");
    let left = events.iter().filter(|event| **event == Event::PointerLeft);
    assert_eq!(left.count(), 1, "{events:?}");
}

#[test]
fn a_picture_let_go_of_before_it_is_asked_for_is_forgotten() {
    let mut session = Session::new();
    let mut camera = camera(&mut session);
    let taking = camera.capture(0, false);
    camera.shot(&taking).destroy();
    session.roundtrip(&mut camera);
    let (_, events) = snap(&mut session, &mut camera, &taking);
    assert_eq!(events.last(), Some(&Event::ShotReady));
}

/// The errors a program that does not keep to the rules is ended with:
/// what it did, and the number of the error on a picture or on what
/// pictures are asked for through.
#[test]
fn a_program_that_breaks_the_rules_of_asking_is_ended() {
    type Wrong = fn(&Client, &Taking, &WlBuffer);
    let picture = "ext_image_copy_capture_frame_v1";
    let wrongs: [(&str, u32, Wrong); 5] = [
        (picture, 1, |client, taking, _| {
            client.shot(taking).capture();
        }),
        (picture, 2, |client, taking, _| {
            client.shot(taking).damage_buffer(-1, 0, 10, 10);
        }),
        (picture, 2, |client, taking, _| {
            client.shot(taking).damage_buffer(0, 0, 0, 10);
        }),
        (picture, 3, |client, taking, buffer| {
            ask(client, taking, buffer).attach_buffer(buffer);
        }),
        (
            "ext_image_copy_capture_session_v1",
            1,
            |client, taking, _| {
                let _first = client.shot(taking);
                let _second = client.shot(taking);
            },
        ),
    ];
    for (about, number, wrong) in wrongs {
        let mut session = Session::new();
        let mut camera = camera(&mut session);
        let taking = camera.capture(0, false);
        let (_file, buffer) = camera.shot_buffer((WIDTH, HEIGHT));
        wrong(&camera, &taking, &buffer);
        let mut error = None;
        for _ in 0..10 {
            session.step();
            error = error.or_else(|| camera.error());
        }
        assert_eq!(error, Some((about.to_owned(), number)));
    }
}

#[test]
fn a_program_that_asks_twice_for_pictures_of_the_pointer_it_follows_is_ended() {
    let mut session = pointing();
    let mut camera = camera(&mut session);
    let (cursor, _taking) = camera.capture_pointer(0);
    let _again = camera.capture_pointer_again(&cursor);
    let mut error = None;
    for _ in 0..10 {
        session.step();
        error = error.or_else(|| camera.error());
    }
    let about = "ext_image_copy_capture_cursor_session_v1".to_owned();
    assert_eq!(error, Some((about, 1)));
}

/// Windows called `wallet`, and any whose title has "Bank" in it, are
/// private; and what is blank in a picture is green, to tell it from the
/// desktop.
const PRIVATE: [(&str, &str); 2] = [
    (
        "rules.yaml",
        "rules:\n  - match: { app_id: wallet }\n    private: true\n  - match: { title: '*Bank*' }\n    private: true\n",
    ),
    ("theme.css", "capture { background: #00ff00; }"),
];

/// Takes a picture of the first screen as it is now, the screen drawn as
/// one with two pictures to draw into in turn: [`Session::draw_swapped`].
fn snap_swapped(session: &mut Session, client: &mut Client, taking: &Taking) -> (Picture, Picture) {
    let (file, buffer) = client.shot_buffer((WIDTH, HEIGHT));
    let frame = ask(client, taking, &buffer);
    session.roundtrip(client);
    let screen = session.draw_swapped();
    session.roundtrip(client);
    client.take_events();
    frame.destroy();
    (picture(&file), screen)
}

#[test]
fn a_private_window_gone_is_in_no_picture_drawn_where_it_was_shown_two_frames_before() {
    // On a graphics card the screen is drawn into two pictures in turn,
    // each holding what was shown two frames before when it comes round
    // again. A private window shown in one, and gone by the next, is to be
    // drawn over in it, in a picture of the screen as on the screen.
    let mut session = Session::with_config(&PRIVATE);
    let mut app = session.connect();
    let wallet = session.open(&mut app, "wallet", (200, 100), RED);
    let notes = session.open(&mut app, "notes", (200, 100), BLUE);
    // Where the wallet is and the notes are not.
    let at = {
        let frames = session.compositor().desktop().frames();
        let mut frames = frames.filter(|frame| frame.window().app_id == "wallet");
        frames.next().unwrap().geometry.origin
    };
    let (x, y) = (at.x + 2, at.y + 2);
    let mut camera = camera(&mut session);
    let taking = camera.capture(0, false);
    let (shot, screen) = snap_swapped(&mut session, &mut camera, &taking);
    assert_eq!((shot.at(x, y), screen.at(x, y)), (GREEN, RED));
    wallet.role.destroy();
    wallet.xdg_surface.destroy();
    wallet.surface.destroy();
    session.roundtrip(&mut app);
    // Gone, faded and all, before the next frame is drawn into the other.
    session.advance(Duration::from_secs(1));
    let (shot, screen) = snap_swapped(&mut session, &mut camera, &taking);
    assert_eq!((shot.at(x, y), screen.at(x, y)), (BACKGROUND, BACKGROUND));
    // Back in the first, which showed it, as the notes change elsewhere.
    app.fill(&notes.surface, (200, 100), 0xffff_ffff);
    session.roundtrip(&mut app);
    let (shot, screen) = snap_swapped(&mut session, &mut camera, &taking);
    assert_eq!(shot.at(x, y), BACKGROUND, "in the picture");
    assert_eq!(screen.at(x, y), BACKGROUND, "on the screen");
}

#[test]
fn a_private_window_that_closes_is_not_in_a_picture_as_it_fades() {
    let rules = PRIVATE[0];
    let theme = ("theme.css", "window { transition: 100ms linear; }\n");
    let mut session = Session::with_config(&[rules, theme]);
    let mut app = session.connect();
    let wallet = session.open(&mut app, "wallet", (200, 100), RED);
    let notes = session.open(&mut app, "notes", (200, 100), BLUE);
    session.advance(Duration::from_millis(100));
    let corner = |id: &str| {
        let frames = session.compositor().desktop().frames();
        let mut frames = frames.filter(|frame| frame.window().app_id == id);
        let at = frames.next().unwrap().geometry;
        (
            at.origin.x,
            at.origin.y,
            at.size.width.cast_signed(),
            at.size.height.cast_signed(),
        )
    };
    // Where one is and the other is not.
    let (x, y, ..) = corner("wallet");
    let at_wallet = (x + 2, y + 2);
    let (x, y, width, height) = corner("notes");
    let at_notes = (x + width - 3, y + height - 3);
    let mut camera = camera(&mut session);
    let taking = camera.capture(0, false);
    snap(&mut session, &mut camera, &taking);

    for window in [wallet, notes] {
        window.role.destroy();
        window.xdg_surface.destroy();
        window.surface.destroy();
    }
    session.roundtrip(&mut app);
    session.advance(Duration::from_millis(50));
    let screen = session.draw();
    assert!(crate::common::between(
        screen.at(at_wallet.0, at_wallet.1),
        BACKGROUND,
        RED
    ));
    let (shot, _) = snap(&mut session, &mut camera, &taking);
    assert_eq!(
        shot.at(at_wallet.0, at_wallet.1),
        BACKGROUND,
        "gone at once"
    );
    let fading = shot.at(at_notes.0, at_notes.1);
    assert!(
        crate::common::between(fading, BACKGROUND, BLUE),
        "{fading:#x}"
    );
}

#[test]
fn a_private_window_is_blank_in_a_picture_and_not_on_the_screen() {
    let mut session = Session::with_config(&PRIVATE);
    let mut app = session.connect();
    let _wallet = session.open_decorated(&mut app, "wallet", (200, 100), RED);
    let on_screen = session.draw();
    let frame = on_screen.at(10, 5);
    assert_eq!(on_screen.at(100, 80), RED, "the user sees it as ever");

    let mut camera = camera(&mut session);
    let taking = camera.capture(0, false);
    let (shot, _) = snap(&mut session, &mut camera, &taking);
    assert_eq!(shot.at(100, 80), GREEN, "the window");
    assert_eq!(
        shot.at(10, 5),
        GREEN,
        "and its titlebar, which says what it is"
    );
    assert_eq!(shot.at(400, 400), BACKGROUND, "and nothing else");
    let after = session.draw();
    assert_eq!((after.at(100, 80), after.at(10, 5)), (RED, frame));

    // A picture after the first still waits for something to change:
    // what is blank is not new each time.
    let (_file, buffer) = camera.shot_buffer((WIDTH, HEIGHT));
    let _frame = ask(&camera, &taking, &buffer);
    assert_eq!(develop(&mut session, &mut camera), []);
}

/// Windows called `photos` are private and to be blurred, and what is
/// blank in a picture is green.
const BLURRED: [(&str, &str); 2] = [
    (
        "rules.yaml",
        "rules:\n  - match: { app_id: photos }\n    private: blur\n",
    ),
    ("theme.css", "capture { background: #00ff00; }"),
];

#[test]
fn a_private_window_a_rule_says_to_blur_is_blurred_in_a_picture_and_not_on_the_screen() {
    let mut session = Session::with_config(&BLURRED);
    session.blurring();
    let mut app = session.connect();
    // Small, so that what is round it is blurred into it.
    session.open(&mut app, "photos", (20, 20), RED);
    assert_eq!(session.draw().at(10, 10), RED, "the user sees it as ever");

    let mut camera = camera(&mut session);
    let taking = camera.capture(0, false);
    let (shot, _) = snap(&mut session, &mut camera, &taking);
    let middle = shot.at(10, 10);
    assert!(
        crate::common::between(middle, BACKGROUND, RED),
        "neither it nor a blank: {middle:#x}"
    );
    assert_eq!(shot.at(400, 400), BACKGROUND, "and nothing else");
    assert_eq!(session.draw().at(10, 10), RED);

    // A picture of it by itself, which cannot be blurred, is blank.
    let mut camera = window_camera(&mut session);
    let taking = camera.capture_window("photos");
    let (shot, _) = snap_sized(&mut session, &mut camera, &taking, (20, 20));
    assert_eq!(shot.at(10, 10), GREEN);
}

#[test]
fn the_menus_of_a_private_window_to_be_blurred_are_not_in_a_picture() {
    let mut session = Session::with_config(&BLURRED);
    let mut app = session.connect();
    // In a frame with round corners, which has its menus drawn apart.
    let photos = session.open_decorated(&mut app, "photos", (20, 20), RED);
    // A menu reaching past its window.
    let (surface, _popup, _positioner) = app.popup(&photos, (10, 10), (100, 60));
    session.roundtrip(&mut app);
    app.fill(&surface, (100, 60), BLUE);
    session.roundtrip(&mut app);
    assert_eq!(session.draw().at(80, 100), BLUE);

    let mut camera = camera(&mut session);
    let taking = camera.capture(0, false);
    let (shot, _) = snap(&mut session, &mut camera, &taking);
    assert_eq!(
        shot.at(80, 100),
        BACKGROUND,
        "what is under it in its place"
    );
}

#[test]
fn a_private_window_to_be_blurred_in_a_frame_with_glass_is_nowhere_sharp_in_a_picture() {
    // In a frame of ours, whose titlebar is glass, and with a part of
    // another colour in it, which blurred is that colour nowhere.
    let mut session = Session::with_config(&BLURRED);
    session.blurring();
    let mut app = session.connect();
    let photos = session.open_decorated(&mut app, "photos", (100, 100), RED);
    let _part = app.subsurface(&photos.surface, (46, 46), (8, 8), BLUE);
    session.roundtrip(&mut app);
    session.roundtrip(&mut app);
    let everywhere = |picture: &Picture, color: u32| {
        let places = (0..HEIGHT).flat_map(|y| (0..WIDTH).map(move |x| (x, y)));
        places.filter(|(x, y)| picture.at(*x, *y) == color).count()
    };
    assert!(
        everywhere(&session.draw(), BLUE) > 0,
        "on the screen, sharp"
    );

    let mut camera = camera(&mut session);
    let taking = camera.capture(0, false);
    let (shot, _) = snap(&mut session, &mut camera, &taking);
    assert_eq!(everywhere(&shot, BLUE), 0, "in a picture, blurred");
}

#[test]
fn a_private_window_to_be_blurred_is_blank_where_nothing_is_blurred() {
    let solid = ("config.yaml", "appearance: { reduce_transparency: true }\n");
    let mut session = Session::with_config(&[BLURRED[0], BLURRED[1], solid]);
    let mut app = session.connect();
    session.open(&mut app, "photos", (20, 20), RED);
    let mut camera = camera(&mut session);
    let taking = camera.capture(0, false);
    let (shot, _) = snap(&mut session, &mut camera, &taking);
    assert_eq!(
        (shot.at(0, 0), shot.at(10, 10), shot.at(19, 19)),
        (GREEN, GREEN, GREEN)
    );
}

#[test]
fn what_a_private_window_to_be_blurred_draws_past_its_frame_is_not_in_a_picture() {
    let mut session = Session::with_config(&BLURRED);
    session.blurring();
    let mut app = session.connect();
    // With no frame of omorfos's, and a part of its own 40 units past it;
    // the window says where it is, as a program with parts does.
    let photos = app.toplevel("photos", "photos");
    session.roundtrip(&mut app);
    let _part = app.subsurface(&photos.surface, (60, 0), (20, 20), BLUE);
    photos.xdg_surface.set_window_geometry(0, 0, 20, 20);
    app.fill(&photos.surface, (20, 20), RED);
    session.roundtrip(&mut app);
    session.roundtrip(&mut app);
    assert_eq!(session.draw().at(70, 10), BLUE, "the user sees it as ever");

    let mut camera = camera(&mut session);
    let taking = camera.capture(0, false);
    let (shot, _) = snap(&mut session, &mut camera, &taking);
    assert_eq!(shot.at(70, 10), BACKGROUND, "what is under it in its place");
    let middle = shot.at(10, 10);
    assert!(
        crate::common::between(middle, BACKGROUND, RED),
        "the window itself still blurred: {middle:#x}"
    );
}

#[test]
fn what_a_private_window_to_be_blurred_draws_past_its_frame_is_not_in_a_picture_as_it_changes_size()
{
    // Changing size over time, as `MOVING` has it.
    let theme = (
        "theme.css",
        "capture { background: #00ff00; }\nwindow { transition: 180ms ease-out; }\n",
    );
    let mut session = Session::with_config(&[BLURRED[0], theme]);
    session.blurring();
    let mut app = session.connect();
    // A part of its own 10 units past it, out of the picture to begin with.
    let photos = app.toplevel("photos", "photos");
    session.roundtrip(&mut app);
    let _part = app.subsurface(&photos.surface, (110, 0), (20, 20), BLUE);
    photos.xdg_surface.set_window_geometry(0, 0, 100, 100);
    app.fill(&photos.surface, (100, 100), RED);
    session.roundtrip(&mut app);
    session.roundtrip(&mut app);
    session.advance(Duration::from_secs(1));

    // Made larger, and not yet drawn so, its last picture is stretched to
    // its frame: the part with it, to where the frame no longer is.
    session
        .compositor_mut()
        .perform(&omorfos_config::Action::Tile(omorfos_config::Half::Left));
    session.roundtrip(&mut app);
    session.roundtrip(&mut app);
    session.advance(SENT);
    let mut camera = camera(&mut session);
    let taking = camera.capture(0, false);
    let (shot, _) = snap(&mut session, &mut camera, &taking);
    let stretched = (shot.at(370, 10), shot.at(400, 40));
    assert_eq!(stretched, (BACKGROUND, BACKGROUND), "stretched");

    // Drawn at its size, the stretched picture fades into the new one.
    let ((across, down), _) = app.last_configure();
    photos.xdg_surface.set_window_geometry(0, 0, across, down);
    app.fill(&photos.surface, (across, down), RED);
    session.roundtrip(&mut app);
    session.roundtrip(&mut app);
    session.advance(Duration::from_millis(60));
    let (shot, _) = snap(&mut session, &mut camera, &taking);
    let fading = (shot.at(370, 10), shot.at(400, 40));
    assert_eq!(fading, (BACKGROUND, BACKGROUND), "fading");
}

#[test]
fn a_private_window_to_be_blurred_coming_in_larger_than_it_is_is_blurred_as_large() {
    // Coming in from half as large again, whole at once.
    let theme = (
        "theme.css",
        "capture { background: #00ff00; }\nwindow { transition: 180ms linear; }\n\
         @starting-style { window { opacity: 1; scale: 150% } }\n",
    );
    let mut session = Session::with_config(&[BLURRED[0], theme]);
    session.blurring();
    let mut app = session.connect();
    let photos = app.toplevel("photos", "photos");
    session.roundtrip(&mut app);
    app.fill(&photos.surface, (100, 100), RED);
    session.roundtrip(&mut app);
    session.roundtrip(&mut app);
    session.advance(Duration::from_millis(20));
    assert_eq!(session.draw().at(110, 50), RED, "larger than it is");

    let mut camera = camera(&mut session);
    let taking = camera.capture(0, false);
    let (shot, _) = snap(&mut session, &mut camera, &taking);
    let beyond = shot.at(110, 50);
    assert_ne!(beyond, RED, "blurred there too");
}

#[test]
fn glass_over_a_private_window_is_not_blurred_again_while_the_screen_is_recorded_and_still() {
    // A private window to be blurred, under a panel of glass: the glass is
    // over the window itself on the screen, and over the window blurred in
    // a picture of it.
    let theme = format!("{}{}", BLURRED[1].1, crate::glass::GLASS);
    let mut session = Session::with_config(&[BLURRED[0], ("theme.css", &theme)]);
    session.blurring();
    let mut app = session.connect();
    session.open(&mut app, "photos", (200, 100), RED);
    let mut panel = session.connect();
    panel.layer_name = "panel";
    let across = crate::glass::across(30);
    session.open_layer(&mut panel, &across, (WIDTH, 30), crate::glass::TINT);
    // A program asking for a picture after each, as one recording does.
    let mut camera = camera(&mut session);
    let taking = camera.capture(0, false);
    for _ in 0..3 {
        let _ = snap(&mut session, &mut camera, &taking);
    }
    let blurs = session.compositor().blurs();
    let _ = snap(&mut session, &mut camera, &taking);
    assert_eq!(session.compositor().blurs(), blurs, "blurred again");
}

#[test]
fn glass_is_blurred_once_for_the_screen_and_a_picture_of_it_with_no_private_window() {
    let theme = format!("{}{}", BLURRED[1].1, crate::glass::GLASS);
    let mut session = Session::with_config(&[("theme.css", &theme)]);
    session.blurring();
    let mut app = session.connect();
    let window = session.open(&mut app, "app", (200, 100), RED);
    let mut panel = session.connect();
    panel.layer_name = "panel";
    let across = crate::glass::across(30);
    session.open_layer(&mut panel, &across, (WIDTH, 30), crate::glass::TINT);
    let mut camera = camera(&mut session);
    let taking = camera.capture(0, false);
    for _ in 0..3 {
        let _ = snap(&mut session, &mut camera, &taking);
    }
    // What is under the glass changes: the picture and the screen are
    // alike, and the glass is blurred once for both.
    let blurs = session.compositor().blurs();
    app.fill(&window.surface, (200, 100), BLUE);
    session.roundtrip(&mut app);
    let _ = snap(&mut session, &mut camera, &taking);
    assert_eq!(session.compositor().blurs(), blurs + 1);
}

#[test]
fn a_window_becomes_private_when_its_title_comes_to_say_so() {
    let mut session = Session::with_config(&PRIVATE);
    let mut app = session.connect();
    let browser = session.open(&mut app, "browser", (200, 100), RED);
    let mut camera = camera(&mut session);
    let taking = camera.capture(0, false);
    let (shot, _) = snap(&mut session, &mut camera, &taking);
    assert_eq!(
        shot.at(100, 50),
        RED,
        "an ordinary window is in the picture"
    );

    browser.role.set_title("My Bank - statement".to_owned());
    session.roundtrip(&mut app);
    let (shot, _) = snap(&mut session, &mut camera, &taking);
    assert_eq!(shot.at(100, 50), GREEN);
    assert_eq!(session.draw().at(100, 50), RED);

    browser.role.set_title("News".to_owned());
    session.roundtrip(&mut app);
    let (shot, _) = snap(&mut session, &mut camera, &taking);
    assert_eq!(shot.at(100, 50), RED);
}

/// A program that may take pictures and is told what windows there are,
/// which is how it says which window it wants one of.
fn window_camera(session: &mut Session) -> Client {
    session.connect_as(Roles::CAPTURE.with(Roles::PANEL))
}

/// Takes a picture as large as `size` through `taking`.
pub(crate) fn snap_sized(
    session: &mut Session,
    client: &mut Client,
    taking: &Taking,
    size: (i32, i32),
) -> (Picture, Vec<Event>) {
    snap_as(session, client, taking, (size, Format::Xrgb8888))
}

/// The same, in a buffer of pixels of `format`.
fn snap_as(
    session: &mut Session,
    client: &mut Client,
    taking: &Taking,
    (size, format): ((i32, i32), Format),
) -> (Picture, Vec<Event>) {
    let (file, buffer) = client.shot_buffer_of(size, format);
    let frame = client.shot(taking);
    frame.attach_buffer(&buffer);
    frame.damage_buffer(0, 0, size.0, size.1);
    frame.capture();
    let events = develop(session, client);
    frame.destroy();
    (Picture::read(&file, size.0), events)
}

#[test]
fn the_pointer_is_in_a_picture_of_a_window_where_it_is_over_it_if_the_program_asks() {
    let mut session = pointing();
    let mut app = session.connect();
    session.open(&mut app, "app", (200, 100), RED);
    session
        .compositor_mut()
        .input(Input::Motion { x: 50.0, y: 40.0 }, 0);
    let mut camera = window_camera(&mut session);
    session.roundtrip(&mut camera);
    let without = camera.capture_window_with("app", false);
    let with = camera.capture_window_with("app", true);
    session.roundtrip(&mut camera);
    let (plain, _) = snap_sized(&mut session, &mut camera, &without, (200, 100));
    let (pointed, _) = snap_sized(&mut session, &mut camera, &with, (200, 100));
    // The pointer's square begins a pixel up and to the left of where it
    // points.
    assert_eq!(plain.at(52, 42), RED);
    assert_eq!(pointed.at(52, 42), BLUE);
    assert_eq!(pointed.at(150, 80), RED, "the window, elsewhere");
}

#[test]
fn a_picture_of_a_window_is_see_through_where_the_window_is() {
    let mut session = Session::new();
    let mut app = session.connect();
    // Half see-through red, as a buffer of a window has it: with the red
    // already made half as strong.
    let glass = 0x8080_0000;
    session.open(&mut app, "glass", (200, 100), glass);
    let mut camera = window_camera(&mut session);
    let taking = camera.capture_window("glass");
    session.roundtrip(&mut camera);
    camera.take_events();

    let see_through = ((200, 100), Format::Argb8888);
    let (shot, _) = snap_as(&mut session, &mut camera, &taking, see_through);
    assert_eq!(shot.at(100, 50), glass);
    // In a buffer that cannot be see-through it is as dark as it is red.
    let solid = camera.capture_window("glass");
    session.roundtrip(&mut camera);
    let (shot, _) = snap_as(
        &mut session,
        &mut camera,
        &solid,
        ((200, 100), Format::Xrgb8888),
    );
    assert_eq!(shot.at(100, 50), 0xff80_0000);
}

#[test]
fn a_picture_of_a_window_after_the_first_waits_for_it_to_change() {
    let mut session = Session::new();
    let mut app = session.connect();
    let window = session.open(&mut app, "app", (200, 100), RED);
    let mut camera = window_camera(&mut session);
    let taking = camera.capture_window("app");
    session.roundtrip(&mut camera);
    snap_sized(&mut session, &mut camera, &taking, (200, 100));

    let (file, buffer) = camera.shot_buffer((200, 100));
    let frame = camera.shot(&taking);
    frame.attach_buffer(&buffer);
    frame.damage_buffer(0, 0, 200, 100);
    frame.capture();
    assert_eq!(
        develop(&mut session, &mut camera),
        [],
        "nothing has changed"
    );

    app.fill(&window.surface, (200, 100), GREEN);
    session.roundtrip(&mut app);
    let events = develop(&mut session, &mut camera);
    assert_eq!(events.last(), Some(&Event::ShotReady));
    assert_eq!(Picture::read(&file, 200).at(10, 10), GREEN);
}

#[test]
fn a_picture_of_a_window_is_no_larger_for_a_part_of_it_placed_far_off() {
    let mut session = Session::new();
    let mut app = session.connect();
    let window = session.open(&mut app, "app", (200, 100), RED);
    // A part of it, far off to its right, where nothing of it is seen; the
    // window says where it is, as a program with parts does.
    let part = app.surface();
    let placed = app.part_of(&part, &window.surface);
    placed.set_position(100_000, 0);
    app.fill(&part, (10, 10), GREEN);
    window.xdg_surface.set_window_geometry(0, 0, 200, 100);
    window.surface.commit();
    session.roundtrip(&mut app);
    let mut camera = window_camera(&mut session);
    let _taking = camera.capture_window("app");
    session.roundtrip(&mut camera);
    // As far beyond the window as a shadow a program draws may reach, and
    // no further: what it draws is one rectangle out to the part.
    assert_eq!(camera.take_events()[0], Event::CaptureSize(200 + 512, 100));
}

#[test]
fn a_picture_of_a_window_has_the_shadow_it_draws_round_itself() {
    let mut session = Session::new();
    let mut app = session.connect();
    // A window that draws a shadow ten pixels wide round what it says is
    // the window, as a program that draws its own titlebar does.
    let window = app.toplevel("shadowed", "shadowed");
    session.roundtrip(&mut app);
    window.xdg_surface.set_window_geometry(10, 10, 180, 80);
    app.fill(&window.surface, (200, 100), 0x4000_0000);
    session.roundtrip(&mut app);
    session.roundtrip(&mut app);
    let mut camera = window_camera(&mut session);
    let taking = camera.capture_window("shadowed");
    session.roundtrip(&mut camera);
    assert_eq!(camera.take_events()[0], Event::CaptureSize(200, 100));

    let see_through = ((200, 100), Format::Argb8888);
    let (shot, _) = snap_as(&mut session, &mut camera, &taking, see_through);
    assert_eq!(shot.at(0, 0), 0x4000_0000, "the shadow, faint");
    assert_eq!(shot.at(199, 99), 0x4000_0000);
}

#[test]
fn a_picture_of_a_window_has_its_frame_and_the_shadow_it_casts_wherever_it_is() {
    // A shadow with a hard edge, wider while the window has focus.
    let theme = "* { transition: none; }\n\
                 window { box-shadow: 0 0 0 4px #00000080; }\n\
                 window:focus-within { box-shadow: 0 0 0 8px #00000080; }\n";
    let mut session = Session::with_config(&[("theme.css", theme)]);
    let mut app = session.connect();
    session.open_decorated(&mut app, "editor", (200, 100), RED);
    let mut camera = window_camera(&mut session);
    let taking = camera.capture_window("editor");
    session.roundtrip(&mut camera);
    // Its frame, 202 by 149 with the titlebar and the border, and as far
    // round it as the shadow falls with focus or without, so that it is
    // one size whichever.
    assert_eq!(camera.take_events()[0], Event::CaptureSize(218, 165));

    let see_through = ((218, 165), Format::Argb8888);
    let alpha = |shot: &Picture, (x, y)| shot.at(x, y) >> 24;
    let (shot, _) = snap_as(&mut session, &mut camera, &taking, see_through);
    assert_eq!(shot.at(109, 8 + 48 + 50), RED, "the window");
    // Beside its title, which is in the middle.
    let titlebar = shot.at(180, 8 + 14);
    assert!(
        titlebar != RED && alpha(&shot, (180, 22)) == 0xff,
        "its titlebar"
    );
    assert!(alpha(&shot, (2, 72)) > 0, "the shadow it casts with focus");

    // Out of sight and without focus, it is as it would be shown.
    session
        .compositor_mut()
        .perform(&omorfos_config::Action::Minimize);
    session.roundtrip(&mut app);
    let (shot, events) = snap_as(&mut session, &mut camera, &taking, see_through);
    assert_eq!(events.last(), Some(&Event::ShotReady), "{events:?}");
    assert_eq!(shot.at(109, 8 + 48 + 50), RED);
    assert!(shot.at(180, 22) != RED && alpha(&shot, (180, 22)) == 0xff);
    assert_eq!(alpha(&shot, (2, 72)), 0, "the shadow it casts without");
    assert!(alpha(&shot, (6, 72)) > 0);
    assert_eq!(alpha(&shot, (0, 0)), 0, "nothing beyond");
}

#[test]
fn a_picture_of_a_window_rolled_up_is_of_its_titlebar_and_the_shadow_that_casts() {
    let theme = "* { transition: none; }\n\
                 window, window:focus-within { box-shadow: 0 0 0 8px #00000080; }\n";
    let mut session = Session::with_config(&[("theme.css", theme)]);
    let mut app = session.connect();
    session.open_decorated(&mut app, "editor", (200, 100), RED);
    let mut camera = window_camera(&mut session);
    let taking = camera.capture_window("editor");
    session.roundtrip(&mut camera);
    assert_eq!(camera.take_events()[0], Event::CaptureSize(218, 165));

    session
        .compositor_mut()
        .perform(&omorfos_config::Action::Shade);
    session.step();
    session.roundtrip(&mut camera);
    // As tall as its titlebar, 48, and the shadow round that.
    let events = camera.take_events();
    assert!(events.contains(&Event::CaptureSize(218, 64)), "{events:?}");
    let see_through = ((218, 64), Format::Argb8888);
    let (shot, events) = snap_as(&mut session, &mut camera, &taking, see_through);
    assert_eq!(events.last(), Some(&Event::ShotReady), "{events:?}");
    let titlebar = shot.at(180, 8 + 14);
    assert!(titlebar != RED && titlebar >> 24 == 0xff, "{titlebar:x}");
    let under = shot.at(109, 60);
    assert!(
        under != RED && under >> 24 < 0xff,
        "only its shadow: {under:x}"
    );
}

#[test]
fn a_window_larger_than_its_screen_is_given_whole() {
    let mut session = Session::new();
    let mut app = session.connect();
    let size = (WIDTH + 160, HEIGHT + 120);
    session.open(&mut app, "large", size, RED);
    let mut camera = window_camera(&mut session);
    let taking = camera.capture_window("large");
    session.roundtrip(&mut camera);
    let large = (size.0.unsigned_abs(), size.1.unsigned_abs());
    assert_eq!(
        camera.take_events()[0],
        Event::CaptureSize(large.0, large.1)
    );

    let (shot, events) = snap_sized(&mut session, &mut camera, &taking, size);
    assert_eq!(events.last(), Some(&Event::ShotReady), "{events:?}");
    assert_eq!(shot.at(size.0 - 1, size.1 - 1), RED, "to its far corner");
}

#[test]
fn a_picture_of_one_window_is_of_that_window_and_nothing_else() {
    let mut session = Session::new();
    let mut app = session.connect();
    session.open_decorated(&mut app, "editor", (200, 100), RED);
    session.open(&mut app, "terminal", (300, 150), BLUE);
    let mut camera = window_camera(&mut session);

    let taking = camera.capture_window("editor");
    session.roundtrip(&mut camera);
    // As large as the window in its frame, 202 by 149, and the shadow
    // the built-in theme gives it, which falls 24 out and 8 down with
    // focus. It may be see-through, as a screen is not.
    let told = [
        Event::CaptureSize(250, 197),
        Event::CaptureFormat(Format::Argb8888),
        Event::CaptureFormat(Format::Xrgb8888),
        Event::CaptureKnown,
    ];
    assert_eq!(camera.take_events(), told);
    assert_eq!(
        session.draw().at(MARK.0, MARK.1),
        DOT,
        "it is marked all the same"
    );

    let before = session.draw();
    let (shot, events) = snap_sized(&mut session, &mut camera, &taking, (250, 197));
    assert_eq!(
        events,
        [Event::ShotDamage(0, 0, 250, 197), Event::ShotReady]
    );
    // The window, under its titlebar and in from its border, but for the
    // corners the frame rounds at the bottom.
    let (left, top) = (24 + 1, 16 + 48);
    let corners = [(0, 0), (199, 0), (10, 89), (189, 89), (100, 50)];
    for (x, y) in corners.map(|(x, y)| (left + x, top + y)) {
        assert_eq!(shot.at(x, y), RED, "at {x}, {y}");
    }
    // The screen is as it was: the window was drawn by itself only for
    // the picture.
    let after = session.draw();
    for (x, y) in [(5, 5), (150, 60), (400, 300), (MARK.0, MARK.1)] {
        assert_eq!(after.at(x, y), before.at(x, y), "at {x}, {y}");
    }

    // Another window, another picture, of its own size.
    let other = camera.capture_window("terminal");
    session.roundtrip(&mut camera);
    assert!(camera.take_events().contains(&Event::CaptureSize(300, 150)));
    let (shot, _) = snap_sized(&mut session, &mut camera, &other, (300, 150));
    assert_eq!((shot.at(0, 0), shot.at(299, 149)), (BLUE, BLUE));
    camera.finish_capturing();
    session.roundtrip(&mut camera);
}

#[test]
fn a_program_is_told_when_its_window_changes_size_or_goes() {
    let mut session = Session::new();
    let mut app = session.connect();
    let window = session.open(&mut app, "editor", (200, 100), RED);
    let mut camera = window_camera(&mut session);
    let taking = camera.capture_window("editor");
    snap_sized(&mut session, &mut camera, &taking, (200, 100));

    app.fill(&window.surface, (240, 120), GREEN);
    session.roundtrip(&mut app);
    session.roundtrip(&mut camera);
    let events = camera.take_events();
    assert!(events.contains(&Event::CaptureSize(240, 120)), "{events:?}");
    // The next picture is all new, at the new size.
    let (shot, events) = snap_sized(&mut session, &mut camera, &taking, (240, 120));
    assert_eq!(
        events,
        [Event::ShotDamage(0, 0, 240, 120), Event::ShotReady]
    );
    assert_eq!(shot.at(239, 119), GREEN);

    window.role.destroy();
    window.xdg_surface.destroy();
    window.surface.destroy();
    session.roundtrip(&mut app);
    session.roundtrip(&mut camera);
    let events = camera.take_events();
    assert!(events.contains(&Event::CaptureStopped), "{events:?}");

    // What is asked for of a window that has gone is stopped at once.
    let _late = camera.capture_window("editor");
    session.roundtrip(&mut camera);
    assert_eq!(camera.take_events(), [Event::CaptureStopped]);
}

#[test]
fn a_window_that_is_not_shown_can_still_have_its_picture_taken() {
    let mut session = Session::new();
    let mut app = session.connect();
    session.open(&mut app, "editor", (200, 100), RED);
    session
        .compositor_mut()
        .perform(&omorfos_config::Action::Minimize);
    session.roundtrip(&mut app);
    assert_eq!(session.draw().at(100, 50), BACKGROUND, "it is out of sight");

    let mut camera = window_camera(&mut session);
    let taking = camera.capture_window("editor");
    let (shot, events) = snap_sized(&mut session, &mut camera, &taking, (200, 100));
    assert_eq!(events.last(), Some(&Event::ShotReady));
    assert_eq!(shot.at(100, 50), RED);
    assert_eq!(session.draw().at(100, 50), BACKGROUND, "and stays so");
}

#[test]
fn a_private_window_is_blank_in_a_picture_of_itself() {
    let mut session = Session::with_config(&PRIVATE);
    let mut app = session.connect();
    session.open(&mut app, "wallet", (200, 100), RED);
    let mut camera = window_camera(&mut session);
    let taking = camera.capture_window("wallet");
    let (shot, events) = snap_sized(&mut session, &mut camera, &taking, (200, 100));
    assert_eq!(events.last(), Some(&Event::ShotReady));
    assert_eq!((shot.at(0, 0), shot.at(199, 99)), (GREEN, GREEN));
    assert_eq!(session.draw().at(100, 50), RED);
}

#[test]
fn programs_that_want_the_same_are_given_it_from_one_drawing() {
    let mut session = Session::new();
    let mut app = session.connect();
    session.open(&mut app, "editor", (200, 100), RED);
    let mut camera = window_camera(&mut session);
    let takings = [camera.capture(0, false), camera.capture(0, false)];
    let windows = [
        camera.capture_window("editor"),
        camera.capture_window("editor"),
    ];
    let screens = takings.map(|taking| (camera.shot_buffer((WIDTH, HEIGHT)), taking));
    let alone = windows.map(|taking| (camera.shot_buffer((200, 100)), taking));
    let mut frames = Vec::new();
    for ((_, buffer), taking) in screens.iter().chain(&alone) {
        let frame = camera.shot(taking);
        frame.attach_buffer(buffer);
        frame.capture();
        frames.push(frame);
    }
    let events = develop(&mut session, &mut camera);
    let ready = events.iter().filter(|event| **event == Event::ShotReady);
    assert_eq!(ready.count(), 4);
    for ((file, _), _) in &screens {
        assert_eq!(picture(file).at(300, 300), BACKGROUND);
    }
    for ((file, _), _) in &alone {
        assert_eq!(Picture::read(file, 200).at(199, 99), RED);
    }
}

#[test]
fn pictures_go_on_being_given_while_a_private_window_is_open() {
    let mut session = Session::with_config(&PRIVATE);
    let mut app = session.connect();
    let notes = session.open(&mut app, "notes", (200, 100), BLUE);
    session.compositor_mut().show_pointer();
    let mut camera = camera(&mut session);
    let taking = camera.capture(0, true);
    let (_, events) = snap(&mut session, &mut camera, &taking);
    assert_eq!(events.last(), Some(&Event::ShotReady), "{events:?}");

    let _wallet = session.open(&mut app, "wallet", (200, 100), RED);
    let (_, events) = snap(&mut session, &mut camera, &taking);
    assert_eq!(events.last(), Some(&Event::ShotReady), "opened: {events:?}");

    for (x, y) in [(300.0, 300.0), (310.0, 320.0), (50.0, 400.0)] {
        session.compositor_mut().input(Input::Motion { x, y }, 0);
        session.step();
        let (_, events) = snap(&mut session, &mut camera, &taking);
        assert_eq!(events.last(), Some(&Event::ShotReady), "moved: {events:?}");
    }
    app.fill(&notes.surface, (200, 100), GREEN);
    session.roundtrip(&mut app);
    let (_, events) = snap(&mut session, &mut camera, &taking);
    assert_eq!(events.last(), Some(&Event::ShotReady), "drawn: {events:?}");
}

#[test]
fn the_mark_is_under_a_panel_along_the_top_and_not_over_its_end() {
    use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_shell_v1::Layer;
    use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::{
        Anchor, KeyboardInteractivity,
    };

    let mut session = Session::new();
    let mut client = session.connect();
    let panel = crate::common::LayerShape {
        layer: Layer::Top,
        anchor: Anchor::Top | Anchor::Left | Anchor::Right,
        size: (0, 30),
        exclusive_zone: 30,
        keyboard: KeyboardInteractivity::None,
    };
    session.open_layer(&mut client, &panel, (WIDTH, 30), BLUE);
    let mut camera = camera(&mut session);
    let _taking = camera.capture(0, false);
    session.roundtrip(&mut camera);
    let screen = session.draw();
    assert_eq!(
        screen.at(MARK.0, MARK.1),
        BLUE,
        "the end of the panel shows"
    );
    assert_eq!(screen.at(MARK.0, MARK.1 + 30), DOT, "the mark is under it");
}

#[test]
fn panels_keeping_the_whole_screen_or_nearly_do_not_take_the_mark_off_it() {
    use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_shell_v1::Layer;
    use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::{
        Anchor, KeyboardInteractivity,
    };
    /// Panels, each by its edges and what it keeps.
    type Panels<'a> = &'a [(Anchor, i32)];

    // Programs with the role of a panel keeping all of the screen, more,
    // or all but a line, along its top or its right, or between two of
    // them, would put the mark below it or past its left: the mark, the
    // compositor's own, is on the screen whatever panels keep (ADR 37),
    // as near the corner they leave as it fits, and as far from the
    // screen's edges as ever.
    let top = Anchor::Top | Anchor::Left | Anchor::Right;
    let right = Anchor::Right | Anchor::Top | Anchor::Bottom;
    let left = Anchor::Left | Anchor::Top | Anchor::Bottom;
    let foot = (MARK.0, HEIGHT - 8 - 8);
    let leftmost = (8 + 12, MARK.1);
    let cases: [(Panels, (i32, i32)); 8] = [
        (&[(top, HEIGHT)], MARK),
        (&[(top, HEIGHT + 100)], MARK),
        (&[(top, i32::MAX)], MARK),
        (&[(top, HEIGHT - 1)], foot),
        (&[(right, WIDTH)], MARK),
        (&[(right, WIDTH + 100)], MARK),
        (&[(right, WIDTH - 1)], leftmost),
        (&[(left, 100), (right, WIDTH - 10)], MARK),
    ];
    for (panels, (x, y)) in cases {
        let mut session = Session::new();
        let mut client = session.connect();
        for (anchor, zone) in panels {
            let panel = crate::common::LayerShape {
                layer: Layer::Top,
                anchor: *anchor,
                size: (30, 30),
                exclusive_zone: *zone,
                keyboard: KeyboardInteractivity::None,
            };
            session.open_layer(&mut client, &panel, (30, 30), BLUE);
        }
        let mut camera = camera(&mut session);
        let _taking = camera.capture(0, false);
        session.roundtrip(&mut camera);
        assert_eq!(session.draw().at(x, y), DOT, "{panels:?}");
    }
}

#[test]
fn resting_on_the_mark_says_which_program_takes_pictures_of_what() {
    let mut session = Session::new();
    let mut app = session.connect();
    session.open(&mut app, "app", (200, 100), RED);
    let mut camera = window_camera(&mut session);
    let screen = camera.capture(0, false);
    let window = camera.capture_window("app");
    session.roundtrip(&mut camera);
    let rest = |session: &mut Session, (x, y): (i32, i32)| {
        let (x, y) = (f64::from(x), f64::from(y));
        session.compositor_mut().input(Input::Motion { x, y }, 0);
        session.step();
        session.step();
    };
    rest(&mut session, (400, 300));
    assert_eq!(
        session.compositor().mark_tooltip(),
        [""; 0],
        "not until rested on"
    );

    // Programs are called what their files are called: here, this one.
    rest(&mut session, MARK);
    let program = std::env::current_exe().unwrap();
    let program = program.file_name().unwrap().to_string_lossy().into_owned();
    let says = [
        format!("{program} is taking pictures of this screen"),
        format!("{program} is taking pictures of a window on this screen"),
    ];
    assert_eq!(session.compositor().mark_tooltip(), says);
    let picture = session.draw();
    assert_ne!(
        picture.at(MARK.0, MARK.1 + 20),
        BACKGROUND,
        "under the mark"
    );

    rest(&mut session, (400, 300));
    assert_eq!(session.compositor().mark_tooltip(), [""; 0]);
    assert_eq!(session.draw().at(MARK.0, MARK.1 + 20), BACKGROUND);

    // Once they have stopped, for as long as the mark stays.
    screen.destroy();
    window.destroy();
    session.roundtrip(&mut camera);
    rest(&mut session, MARK);
    let said = ["Pictures of this screen were taken a moment ago"];
    assert_eq!(session.compositor().mark_tooltip(), said);
}

#[test]
fn a_screen_turned_is_drawn_turned_and_taken_the_right_way_up() {
    let turned = "outputs: [{ name: test-0, rotate: left }]\n";
    let mut session = Session::with_config(&[("config.yaml", turned)]);
    let mut app = session.connect();
    session.open(&mut app, "app", (200, 100), RED);
    // Turned to the left, it stands taller than it is wide.
    let area = session.compositor().area_of(&session.output());
    assert_eq!((area.size.w, area.size.h), (HEIGHT, WIDTH));
    // What it is drawn into is the screen as made: the window at the top
    // left of what it shows is at the bottom left of that.
    let screen = session.draw();
    assert_eq!(screen.at(10, HEIGHT - 10), RED);
    assert_eq!(screen.at(10, 10), BACKGROUND);

    // A program taking pictures of it is told it is as large as it
    // stands, and is given it the right way up.
    let mut camera = camera(&mut session);
    let taking = camera.capture(0, false);
    session.roundtrip(&mut camera);
    let events = camera.take_events();
    let upright = (HEIGHT.unsigned_abs(), WIDTH.unsigned_abs());
    assert!(
        events.contains(&Event::CaptureSize(upright.0, upright.1)),
        "{events:?}"
    );
    let (file, buffer) = camera.shot_buffer((HEIGHT, WIDTH));
    let frame = ask(&camera, &taking, &buffer);
    let events = develop(&mut session, &mut camera);
    assert_eq!(events.last(), Some(&Event::ShotReady), "{events:?}");
    frame.destroy();
    let picture = Picture::read(&file, HEIGHT);
    assert_eq!(picture.at(10, 10), RED);
    assert_eq!(picture.at(HEIGHT - 10, WIDTH - 10), BACKGROUND);

    // Turned to the right, the top left of what it shows is at the top
    // right of the screen as made; upside down, at its bottom right.
    for (rotate, corner, size) in [
        ("right", (WIDTH - 10, 10), (HEIGHT, WIDTH)),
        ("inverted", (WIDTH - 10, HEIGHT - 10), (WIDTH, HEIGHT)),
    ] {
        let turned = format!("outputs: [{{ name: test-0, rotate: {rotate} }}]\n");
        session.write_config("config.yaml", &turned);
        session.compositor_mut().reload_config();
        let area = session.compositor().area_of(&session.output());
        assert_eq!((area.size.w, area.size.h), size, "{rotate}");
        assert_eq!(session.draw().at(corner.0, corner.1), RED, "{rotate}");
    }

    // Turned back, it is as it was.
    session.write_config("config.yaml", "");
    session.compositor_mut().reload_config();
    let area = session.compositor().area_of(&session.output());
    assert_eq!((area.size.w, area.size.h), (WIDTH, HEIGHT));
    assert_eq!(session.draw().at(10, 10), RED);
}

/// What the mark's tooltip says with the pointer at `(x, y)`.
fn mark_says_at(session: &mut Session, (x, y): (i32, i32)) -> Vec<String> {
    let (x, y) = (f64::from(x), f64::from(y));
    session.compositor_mut().input(Input::Motion { x, y }, 0);
    session.step();
    session.compositor().mark_tooltip().to_vec()
}

/// Below the mark, across the gap, and onto its tooltip.
const ON_ITS_TOOLTIP: (i32, i32) = (MARK.0, MARK.1 + 8 + 4 + 6);

#[test]
fn the_marks_tooltip_stays_while_the_pointer_is_brought_onto_it() {
    let mut session = Session::new();
    let mut camera = camera(&mut session);
    let _screen = camera.capture(0, false);
    session.roundtrip(&mut camera);
    session.step();
    assert_ne!(mark_says_at(&mut session, MARK), Vec::<String>::new());
    let gap = (MARK.0, MARK.1 + 8 + 2);
    assert_ne!(
        mark_says_at(&mut session, gap),
        Vec::<String>::new(),
        "across the gap"
    );
    assert_ne!(
        mark_says_at(&mut session, ON_ITS_TOOLTIP),
        Vec::<String>::new(),
        "on it"
    );
    assert_eq!(
        mark_says_at(&mut session, (100, 100)),
        Vec::<String>::new(),
        "gone"
    );
    // Not where it would be, with the pointer never on the mark.
    assert_eq!(
        mark_says_at(&mut session, ON_ITS_TOOLTIP),
        Vec::<String>::new()
    );
}

#[test]
fn escape_puts_the_marks_tooltip_away_until_the_pointer_leaves() {
    let mut session = Session::new();
    let mut app = session.connect();
    session.open(&mut app, "app", (200, 100), RED);
    let mut camera = camera(&mut session);
    let _screen = camera.capture(0, false);
    session.roundtrip(&mut camera);
    session.step();
    assert_ne!(mark_says_at(&mut session, MARK), Vec::<String>::new());
    session.roundtrip(&mut app);
    app.take_events();
    let escape = |session: &mut Session| {
        for pressed in [true, false] {
            let code = crate::common::key::ESCAPE;
            session
                .compositor_mut()
                .input(Input::Key { code, pressed }, 0);
        }
        session.step();
    };
    let escaped = |events: &[Event]| {
        let code = crate::common::key::ESCAPE.raw() - 8;
        events.contains(&Event::Key {
            code,
            pressed: true,
        })
    };
    escape(&mut session);
    assert_eq!(
        session.compositor().mark_tooltip(),
        &[] as &[String],
        "put away"
    );
    session.roundtrip(&mut app);
    assert!(!escaped(&app.take_events()), "not the window's");
    assert_eq!(
        mark_says_at(&mut session, MARK),
        Vec::<String>::new(),
        "stays away"
    );
    escape(&mut session);
    session.roundtrip(&mut app);
    assert!(escaped(&app.take_events()), "the window's");
    // Away and back, and it shows again.
    assert_eq!(mark_says_at(&mut session, (100, 100)), Vec::<String>::new());
    assert_ne!(
        mark_says_at(&mut session, MARK),
        Vec::<String>::new(),
        "again"
    );
}

#[test]
fn the_state_says_which_program_is_capturing_what_of_which_screen_and_since_when() {
    let mut session = Session::new();
    let socket = session.listen();
    let mut app = session.connect();
    session.open(&mut app, "app", (200, 100), RED);
    let before = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let mut camera = window_camera(&mut session);
    let _screen = camera.capture(0, false);
    let _window = camera.capture_window("app");
    session.roundtrip(&mut camera);
    let mut peer = omorfos_ipc::Client::connect(&socket).unwrap();
    let omorfos_ipc::Reply::State(state) = session.ask(&mut peer, &omorfos_ipc::Request::State)
    else {
        unreachable!("the compositor answers a question about the state with it");
    };
    let program = std::env::current_exe().unwrap();
    let program = program.file_name().unwrap().to_string_lossy().into_owned();
    let what: Vec<omorfos_ipc::Captured> = state.capturing.iter().map(|one| one.what).collect();
    assert_eq!(
        what,
        [omorfos_ipc::Captured::Screen, omorfos_ipc::Captured::Window]
    );
    for one in &state.capturing {
        assert_eq!(one.program, program);
        assert_eq!(one.pid, Some(std::process::id()));
        assert_eq!(
            one.screen.as_deref(),
            Some(session.output().name().as_str())
        );
        let since = one.since.unwrap();
        assert!(since >= before && since <= before + 60, "{since}");
    }
}

/// What the compositor has said of this program beginning to take pictures.
fn begun(session: &Session) -> Vec<String> {
    let program = std::env::current_exe().unwrap_or_default();
    let program = program.file_name().unwrap_or_default().to_string_lossy();
    assert!(!program.is_empty(), "the tests are a program with a name");
    let said = session.compositor().events();
    let begun = said.filter(|event| event.contains(program.as_ref()) && event.contains("begun"));
    begun.map(str::to_owned).collect()
}

#[test]
fn a_program_beginning_to_share_the_screen_is_said_once_and_a_screenshot_is_not() {
    let mut session = Session::new();
    let mut camera = camera(&mut session);
    // One picture, as a screenshot takes, is not sharing, and not said.
    let first = camera.capture(0, false);
    session.roundtrip(&mut camera);
    let _ = snap(&mut session, &mut camera, &first);
    session.step();
    assert_eq!(begun(&session), Vec::<String>::new());
    // Another, and it is.
    let _ = snap(&mut session, &mut camera, &first);
    session.step();
    assert_eq!(begun(&session).len(), 1, "{:?}", begun(&session));
    // Stopping and sharing again, over and over, while what was said is
    // still shown, is not said again.
    first.destroy();
    session.roundtrip(&mut camera);
    session.step();
    for _ in 0..3 {
        let again = camera.capture(0, false);
        session.roundtrip(&mut camera);
        let _ = snap(&mut session, &mut camera, &again);
        let _ = snap(&mut session, &mut camera, &again);
        again.destroy();
        session.roundtrip(&mut camera);
        session.step();
    }
    assert_eq!(begun(&session).len(), 1, "{:?}", begun(&session));
}

/// What a subscriber is told by the turn after: something, as it has to be.
fn told(session: &mut Session, peer: &mut omorfos_ipc::Client) -> omorfos_ipc::State {
    session.step();
    let Ok(Some(omorfos_ipc::Reply::State(state))) = peer.try_receive() else {
        unreachable!("the subscriber is told");
    };
    state
}

#[test]
fn a_subscriber_is_told_as_what_takes_pictures_changes() {
    let mut session = Session::new();
    let socket = session.listen();
    let mut peer = omorfos_ipc::Client::connect(&socket).unwrap();
    let omorfos_ipc::Reply::State(initial) =
        session.ask(&mut peer, &omorfos_ipc::Request::Subscribe)
    else {
        unreachable!("a subscriber is given the state at once");
    };
    assert_eq!(initial.capturing, []);
    peer.set_nonblocking(true).unwrap();
    let mut camera = camera(&mut session);
    let taking = camera.capture(0, false);
    session.roundtrip(&mut camera);
    session.step();
    let updated = told(&mut session, &mut peer);
    assert_eq!(updated.capturing.len(), 1, "{:?}", updated.capturing);
    // And as it ends, though nothing else changes.
    taking.destroy();
    session.roundtrip(&mut camera);
    session.step();
    let updated = told(&mut session, &mut peer);
    assert_eq!(updated.capturing, []);
}

#[test]
fn a_program_stopped_no_longer_follows_the_pointer() {
    let mut session = Session::new();
    let mut camera = camera(&mut session);
    let _screen = camera.capture(0, false);
    let (_cursor, _following) = camera.capture_pointer(0);
    session.roundtrip(&mut camera);
    session.step();
    session.roundtrip(&mut camera);
    camera.take_events();
    session
        .compositor_mut()
        .perform(&omorfos_config::Action::StopCapturing(std::process::id()));
    session.step();
    session.roundtrip(&mut camera);
    let events = camera.take_events();
    let stopped = events
        .iter()
        .filter(|event| **event == Event::CaptureStopped);
    assert_eq!(stopped.count(), 2, "the screen and the pointer: {events:?}");
}

#[test]
fn a_program_stopped_is_told_every_picture_it_was_taking_has_stopped() {
    let mut session = Session::new();
    let socket = session.listen();
    let mut app = session.connect();
    session.open(&mut app, "app", (200, 100), RED);
    let mut camera = window_camera(&mut session);
    let _screen = camera.capture(0, false);
    let _window = camera.capture_window("app");
    session.roundtrip(&mut camera);
    camera.take_events();
    session
        .compositor_mut()
        .perform(&omorfos_config::Action::StopCapturing(std::process::id()));
    session.step();
    session.roundtrip(&mut camera);
    let events = camera.take_events();
    let stopped = events
        .iter()
        .filter(|event| **event == Event::CaptureStopped);
    assert_eq!(stopped.count(), 2, "{events:?}");
    let mut peer = omorfos_ipc::Client::connect(&socket).unwrap();
    let omorfos_ipc::Reply::State(state) = session.ask(&mut peer, &omorfos_ipc::Request::State)
    else {
        unreachable!("the compositor answers a question about the state with it");
    };
    assert_eq!(state.capturing, [], "nothing taken now");
    // Another program's pictures are not stopped, nor any by a process
    // that takes none.
    session
        .compositor_mut()
        .perform(&omorfos_config::Action::StopCapturing(1));
    session.step();
}

#[test]
fn the_list_of_what_takes_pictures_opens_by_its_action_and_stops_by_the_keyboard() {
    let mut session = Session::new();
    let mut app = session.connect();
    session.open(&mut app, "app", (200, 100), RED);
    let mut camera = window_camera(&mut session);
    // A screen and a window on it, by one program: one row, which stops
    // both.
    let _screen = camera.capture(0, false);
    let _window = camera.capture_window("app");
    session.roundtrip(&mut camera);
    camera.take_events();
    session
        .compositor_mut()
        .perform(&omorfos_config::Action::ShowCapturing);
    session.step();
    assert!(session.compositor().menu_open(), "the list is open");
    for code in [crate::common::key::DOWN, crate::common::key::RETURN] {
        for pressed in [true, false] {
            session
                .compositor_mut()
                .input(Input::Key { code, pressed }, 0);
        }
    }
    session.step();
    session.roundtrip(&mut camera);
    let events = camera.take_events();
    let stopped = events
        .iter()
        .filter(|event| **event == Event::CaptureStopped);
    assert_eq!(stopped.count(), 2, "both, with no pointer: {events:?}");
    // With nothing taking pictures, there is nothing to list.
    session
        .compositor_mut()
        .perform(&omorfos_config::Action::ShowCapturing);
    session.step();
    assert!(!session.compositor().menu_open());
}

#[test]
fn the_root_menu_has_what_takes_pictures_while_something_does() {
    let mut session = Session::new();
    let mut app = session.connect();
    session.open(&mut app, "app", (200, 100), RED);
    let mut camera = window_camera(&mut session);
    let _screen = camera.capture(0, false);
    session.roundtrip(&mut camera);
    camera.take_events();
    session
        .compositor_mut()
        .perform(&omorfos_config::Action::ShowMenu);
    session.step();
    // Its last row, by the keyboard alone: into it, and its one row chosen.
    let keys = [
        crate::common::key::UP,
        crate::common::key::RIGHT,
        crate::common::key::RETURN,
    ];
    for code in keys {
        for pressed in [true, false] {
            session
                .compositor_mut()
                .input(Input::Key { code, pressed }, 0);
        }
    }
    session.step();
    session.roundtrip(&mut camera);
    assert!(camera.take_events().contains(&Event::CaptureStopped));
}

#[test]
fn a_click_on_the_mark_opens_the_list_of_what_takes_pictures() {
    let mut session = Session::new();
    let mut app = session.connect();
    session.open(&mut app, "app", (200, 100), RED);
    let mut camera = window_camera(&mut session);
    let _screen = camera.capture(0, false);
    session.roundtrip(&mut camera);
    let (x, y) = (f64::from(MARK.0), f64::from(MARK.1));
    session.compositor_mut().input(Input::Motion { x, y }, 0);
    session.step();
    let button = |pressed| Input::Button {
        button: 0x110,
        pressed,
    };
    session.compositor_mut().input(button(true), 0);
    session.step();
    assert!(!session.compositor().menu_open(), "not as it goes down");
    session.compositor_mut().input(button(false), 0);
    session.step();
    assert!(session.compositor().menu_open(), "as it is let go");
    // Let go elsewhere, it opens nothing.
    for pressed in [true, false] {
        let code = crate::common::key::ESCAPE;
        session
            .compositor_mut()
            .input(Input::Key { code, pressed }, 0);
    }
    session.step();
    assert!(!session.compositor().menu_open(), "gone at Escape");
    session.compositor_mut().input(button(true), 0);
    session
        .compositor_mut()
        .input(Input::Motion { x: 50.0, y: 50.0 }, 0);
    session.compositor_mut().input(button(false), 0);
    session.step();
    assert!(!session.compositor().menu_open(), "let go elsewhere");
}

/// The window under the mark, and whether a menu opened, as the left
/// button goes down at `from` and is let go at `to`.
fn pressed_across(
    session: &mut Session,
    app: &mut Client,
    from: (i32, i32),
    to: (i32, i32),
) -> (Vec<Event>, bool) {
    app.take_events();
    let button = |pressed| Input::Button {
        button: 0x110,
        pressed,
    };
    for ((x, y), pressed) in [(from, true), (to, false)] {
        let (x, y) = (f64::from(x), f64::from(y));
        session.compositor_mut().input(Input::Motion { x, y }, 0);
        session.compositor_mut().input(button(pressed), 0);
        session.step();
    }
    session.roundtrip(app);
    (app.take_events(), session.compositor().menu_open())
}

#[test]
fn a_press_in_a_window_let_go_over_the_mark_is_the_windows() {
    let mut session = Session::new();
    let mut app = session.connect();
    session.open(&mut app, "app", (WIDTH, 100), RED);
    let mut camera = camera(&mut session);
    let _screen = camera.capture(0, false);
    session.roundtrip(&mut camera);
    session.step();
    let (events, menu) = pressed_across(&mut session, &mut app, (50, 50), MARK);
    let released = Event::PointerButton {
        button: 0x110,
        pressed: false,
    };
    assert!(events.contains(&released), "{events:?}");
    assert!(!menu);
}

#[test]
fn a_press_on_a_mark_with_nothing_to_list_is_the_windows() {
    let mut session = Session::new();
    let mut app = session.connect();
    session.open(&mut app, "app", (WIDTH, 100), RED);
    let mut camera = camera(&mut session);
    let screen = camera.capture(0, false);
    session.roundtrip(&mut camera);
    session.step();
    // It has stopped, and the mark stays a moment.
    screen.destroy();
    session.roundtrip(&mut camera);
    session.step();
    assert_eq!(session.draw().at(MARK.0, MARK.1), DOT, "the mark stays");
    let (events, menu) = pressed_across(&mut session, &mut app, MARK, MARK);
    let pressed = Event::PointerButton {
        button: 0x110,
        pressed: true,
    };
    assert!(events.contains(&pressed), "{events:?}");
    assert!(!menu);
}

#[test]
fn a_share_is_said_by_the_name_its_program_was_installed_with_and_the_state_keeps_its_file() {
    let program = std::env::current_exe().unwrap();
    let file = program.file_name().unwrap().to_string_lossy().into_owned();
    let data = tempfile::tempdir().unwrap();
    let applications = data.path().join("applications");
    std::fs::create_dir(&applications).unwrap();
    let entry = format!(
        "[Desktop Entry]\nType=Application\nName=Viewer of Tests\nName[pl]=Przeglądarka testów\nExec=/somewhere/{file} %u\n"
    );
    std::fs::write(applications.join("viewer.desktop"), entry).unwrap();
    let mut session = Session::new();
    session.compositor_mut().set_languages(&["pl".to_owned()]);
    session
        .compositor_mut()
        .set_data_directories(vec![data.path().to_owned()]);
    let socket = session.listen();
    let mut camera = camera(&mut session);
    let first = camera.capture(0, false);
    session.roundtrip(&mut camera);
    let _ = snap(&mut session, &mut camera, &first);
    let _ = snap(&mut session, &mut camera, &first);
    session.step();
    let said: Vec<String> = session.compositor().events().map(str::to_owned).collect();
    assert!(
        said.iter()
            .any(|event| event.contains("Przeglądarka testów")),
        "{said:?}"
    );
    assert!(!said.iter().any(|event| event.contains(&file)), "{said:?}");
    let mut peer = omorfos_ipc::Client::connect(&socket).unwrap();
    let omorfos_ipc::Reply::State(state) = session.ask(&mut peer, &omorfos_ipc::Request::State)
    else {
        unreachable!("the compositor answers a question about the state with it");
    };
    let named: Vec<&str> = state
        .capturing
        .iter()
        .map(|one| one.program.as_str())
        .collect();
    assert_eq!(named, [file.as_str()]);
}

#[test]
fn opening_the_marks_list_puts_its_tooltip_away_until_the_list_is_gone() {
    let mut session = Session::new();
    let mut camera = window_camera(&mut session);
    let _screen = camera.capture(0, false);
    session.roundtrip(&mut camera);
    session.step();
    assert_ne!(
        mark_says_at(&mut session, MARK),
        Vec::<String>::new(),
        "shown at rest"
    );
    for pressed in [true, false] {
        let button = Input::Button {
            button: 0x110,
            pressed,
        };
        session.compositor_mut().input(button, 0);
        session.step();
    }
    assert!(session.compositor().menu_open());
    assert_eq!(
        session.compositor().mark_tooltip(),
        &[] as &[String],
        "put away"
    );
    // Off the mark and back while the list is open, it stays away.
    let _ = mark_says_at(&mut session, (50, 50));
    assert_eq!(
        mark_says_at(&mut session, MARK),
        Vec::<String>::new(),
        "back on the mark"
    );
    for pressed in [true, false] {
        let code = crate::common::key::ESCAPE;
        session
            .compositor_mut()
            .input(Input::Key { code, pressed }, 0);
    }
    session.step();
    assert!(!session.compositor().menu_open());
    let _ = mark_says_at(&mut session, (50, 50));
    assert_ne!(
        mark_says_at(&mut session, MARK),
        Vec::<String>::new(),
        "once the list is gone"
    );
}

#[test]
fn the_marks_list_is_drawn_over_the_mark() {
    let mut session = Session::new();
    let mut camera = window_camera(&mut session);
    let _screen = camera.capture(0, false);
    session.roundtrip(&mut camera);
    assert_eq!(session.draw().at(MARK.0, MARK.1 + 2), DOT);
    let (x, y) = (f64::from(MARK.0), f64::from(MARK.1));
    session.compositor_mut().input(Input::Motion { x, y }, 0);
    for pressed in [true, false] {
        let button = Input::Button {
            button: 0x110,
            pressed,
        };
        session.compositor_mut().input(button, 0);
        session.step();
    }
    assert!(session.compositor().menu_open());
    assert_ne!(
        session.draw().at(MARK.0, MARK.1 + 2),
        DOT,
        "the list is over it"
    );
}

/// A session whose pointer is drawn from a theme of blue squares 8 pixels
/// across, with a screen being shared, so that the mark is shown.
fn marked_and_pointed() -> (Session, Client, (Client, ExtImageCopyCaptureSessionV1)) {
    let mut session = Session::new();
    let themes = session.install_cursors("default", &[("default", 8, BLUE)]);
    session.compositor_mut().set_cursor_themes(themes);
    session.compositor_mut().show_pointer();
    let mut app = session.connect();
    session.open(&mut app, "app", (WIDTH, HEIGHT), RED);
    let mut camera = camera(&mut session);
    let taking = camera.capture(0, false);
    session.roundtrip(&mut camera);
    (session, app, (camera, taking))
}

#[test]
fn the_pointer_on_the_mark_is_drawn_over_it() {
    let (mut session, _app, _camera) = marked_and_pointed();
    assert_eq!(session.draw().at(MARK.0 + 1, MARK.1 + 1), DOT);
    let (x, y) = (f64::from(MARK.0), f64::from(MARK.1));
    session.compositor_mut().input(Input::Motion { x, y }, 0);
    session.step();
    assert_eq!(
        session.draw().at(MARK.0 + 2, MARK.1 + 2),
        BLUE,
        "over the mark"
    );
}

#[test]
fn the_pointer_beside_the_mark_is_drawn_whole_over_it() {
    let (mut session, _app, _camera) = marked_and_pointed();
    // Its tip left of the mark, the rest of the arrow over the mark's edge.
    let (x, y) = (f64::from(MARK.0 - 14), f64::from(MARK.1 - 2));
    session.compositor_mut().input(Input::Motion { x, y }, 0);
    session.step();
    assert_eq!(
        session.draw().at(MARK.0 - 10, MARK.1 + 2),
        BLUE,
        "the part over the mark is drawn over it"
    );
}

#[test]
fn a_pointer_a_program_draws_is_under_the_mark_though_held_over_it() {
    let (mut session, mut app, _camera) = marked_and_pointed();
    // Beside the mark, over the program's window, which draws the pointer
    // itself, large enough to cover the mark.
    let (x, y) = (f64::from(MARK.0 - 30), f64::from(MARK.1 + 30));
    session.compositor_mut().input(Input::Motion { x, y }, 0);
    session.step();
    session.roundtrip(&mut app);
    let picture = app.surface();
    app.set_cursor(Some(&picture), (40, 40));
    app.fill(&picture, (64, 64), GREEN);
    session.roundtrip(&mut app);
    session.roundtrip(&mut app);
    let screen = session.draw();
    assert_eq!(
        screen.at(MARK.0 - 30, MARK.1 + 30),
        GREEN,
        "its pointer is drawn"
    );
    assert_eq!(screen.at(MARK.0, MARK.1), DOT, "and the mark over it");
}

#[test]
fn a_sealed_prompt_is_left_out_of_a_capture_of_the_screen() {
    use wayland_protocols_wlr::layer_shell::v1::client::{
        zwlr_layer_shell_v1::Layer,
        zwlr_layer_surface_v1::{Anchor, KeyboardInteractivity},
    };
    let mut session = Session::new();
    let mut prompt = session.connect_as(Roles::ASK);
    let shape = crate::common::LayerShape {
        layer: Layer::Overlay,
        anchor: Anchor::empty(),
        size: (200, 100),
        exclusive_zone: 0,
        keyboard: KeyboardInteractivity::Exclusive,
    };
    let _box = session.open_layer(&mut prompt, &shape, (200, 100), GREEN);
    let mut camera = session.connect_as(Roles::CAPTURE);
    let taking = camera.capture(0, false);
    session.roundtrip(&mut camera);

    let (shot, screen) = snap_swapped(&mut session, &mut camera, &taking);
    assert_eq!(
        screen.at(WIDTH / 2, HEIGHT / 2),
        GREEN,
        "the sealed prompt is drawn on the user's screen"
    );
    assert!(
        session.compositor().captured(&session.output()),
        "the share carries on while the prompt is up"
    );
    assert_ne!(
        shot.at(WIDTH / 2, HEIGHT / 2),
        GREEN,
        "ADR 119: the sealed prompt is left out of captures"
    );
    assert_eq!(
        shot.at(WIDTH / 2, HEIGHT / 2),
        shot.at(10, 10),
        "ADR 119: where the sealed box is, a capture shows the dim behind it"
    );
}
