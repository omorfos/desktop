//! Test support: a compositor session and a scriptable Wayland client.
#![expect(
    clippy::unwrap_used,
    reason = "test support code fails the test on any error"
)]

use std::cell::Cell;
use std::io::Write;
use std::os::fd::AsFd;
use std::os::unix::fs::MetadataExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use omorfos::{Compositor, Feedback, Frosting, Software};
use smithay::backend::allocator::Fourcc;
use smithay::backend::drm::DrmEventMetadata;
use smithay::backend::renderer::damage::OutputDamageTracker;
use smithay::backend::renderer::pixman::PixmanRenderer;
use smithay::backend::renderer::{Bind, ExportMem};
use smithay::output::Output;
use smithay::reexports::calloop::channel;
use smithay::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay::reexports::pixman::{FormatCode, Image};
use smithay::utils::{Physical, Rectangle, Transform};
use tempfile::TempDir;
use wayland_client::protocol::{
    wl_buffer, wl_callback, wl_compositor, wl_data_device, wl_data_device_manager, wl_data_offer,
    wl_data_source, wl_keyboard, wl_output, wl_pointer, wl_region, wl_registry, wl_seat, wl_shm,
    wl_shm_pool, wl_subcompositor, wl_subsurface, wl_surface,
};
use wayland_client::{Connection, Dispatch, EventQueue, QueueHandle, WEnum, delegate_noop};
use wayland_protocols::ext::background_effect::v1::client::{
    ext_background_effect_manager_v1 as backdrops, ext_background_effect_surface_v1 as backdrop,
};
use wayland_protocols::ext::foreign_toplevel_list::v1::client::{
    ext_foreign_toplevel_handle_v1 as listed_handle, ext_foreign_toplevel_list_v1 as toplevel_list,
};
use wayland_protocols::ext::idle_notify::v1::client::{
    ext_idle_notification_v1, ext_idle_notifier_v1,
};
use wayland_protocols::ext::image_capture_source::v1::client::{
    ext_foreign_toplevel_image_capture_source_manager_v1 as window_sources,
    ext_image_capture_source_v1 as capture_source,
    ext_output_image_capture_source_manager_v1 as capture_sources,
};
use wayland_protocols::ext::image_copy_capture::v1::client::{
    ext_image_copy_capture_cursor_session_v1 as capture_cursor,
    ext_image_copy_capture_frame_v1 as capture_frame,
    ext_image_copy_capture_manager_v1 as capture_manager,
    ext_image_copy_capture_session_v1 as capture_session,
};
use wayland_protocols::ext::session_lock::v1::client::{
    ext_session_lock_manager_v1, ext_session_lock_surface_v1, ext_session_lock_v1,
};
use wayland_protocols::wp::cursor_shape::v1::client::{
    wp_cursor_shape_device_v1, wp_cursor_shape_manager_v1,
};
use wayland_protocols::wp::fractional_scale::v1::client::{
    wp_fractional_scale_manager_v1, wp_fractional_scale_v1,
};
use wayland_protocols::wp::idle_inhibit::zv1::client::{
    zwp_idle_inhibit_manager_v1, zwp_idle_inhibitor_v1,
};
use wayland_protocols::wp::keyboard_shortcuts_inhibit::zv1::client::{
    zwp_keyboard_shortcuts_inhibit_manager_v1 as shortcuts_manager,
    zwp_keyboard_shortcuts_inhibitor_v1 as shortcuts_inhibitor,
};
use wayland_protocols::wp::linux_dmabuf::zv1::client::{
    zwp_linux_buffer_params_v1, zwp_linux_dmabuf_feedback_v1, zwp_linux_dmabuf_v1,
};
use wayland_protocols::wp::pointer_constraints::zv1::client::{
    zwp_confined_pointer_v1, zwp_locked_pointer_v1, zwp_pointer_constraints_v1,
};
use wayland_protocols::wp::pointer_gestures::zv1::client::{
    zwp_pointer_gesture_hold_v1, zwp_pointer_gesture_pinch_v1, zwp_pointer_gesture_swipe_v1,
    zwp_pointer_gestures_v1,
};
use wayland_protocols::wp::presentation_time::client::{wp_presentation, wp_presentation_feedback};
use wayland_protocols::wp::primary_selection::zv1::client::{
    zwp_primary_selection_device_manager_v1 as primary_manager,
    zwp_primary_selection_device_v1 as primary_device,
    zwp_primary_selection_offer_v1 as primary_offer,
    zwp_primary_selection_source_v1 as primary_source,
};
use wayland_protocols::wp::relative_pointer::zv1::client::{
    zwp_relative_pointer_manager_v1, zwp_relative_pointer_v1,
};
use wayland_protocols::wp::security_context::v1::client::{
    wp_security_context_manager_v1, wp_security_context_v1,
};
use wayland_protocols::wp::single_pixel_buffer::v1::client::wp_single_pixel_buffer_manager_v1;
use wayland_protocols::wp::text_input::zv3::client::{
    zwp_text_input_manager_v3 as text_input_manager, zwp_text_input_v3 as text_input,
};
use wayland_protocols::wp::viewporter::client::{wp_viewport, wp_viewporter};
use wayland_protocols::xdg::activation::v1::client::{xdg_activation_token_v1, xdg_activation_v1};
use wayland_protocols::xdg::decoration::zv1::client::{
    zxdg_decoration_manager_v1, zxdg_toplevel_decoration_v1,
};
use wayland_protocols::xdg::foreign::zv2::client::{
    zxdg_exported_v2, zxdg_exporter_v2, zxdg_imported_v2, zxdg_importer_v2,
};
use wayland_protocols::xdg::shell::client::{
    xdg_popup, xdg_positioner, xdg_surface, xdg_toplevel, xdg_wm_base,
};
use wayland_protocols::xdg::toplevel_icon::v1::client::{
    xdg_toplevel_icon_manager_v1 as icon_manager, xdg_toplevel_icon_v1 as toplevel_icon,
};
use wayland_protocols::xdg::xdg_output::zv1::client::{zxdg_output_manager_v1, zxdg_output_v1};
use wayland_protocols_misc::zwp_input_method_v2::client::{
    zwp_input_method_keyboard_grab_v2 as keyboard_grab,
    zwp_input_method_manager_v2 as input_method_manager, zwp_input_method_v2 as input_method,
    zwp_input_popup_surface_v2 as input_popup,
};
use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::{
    zwp_virtual_keyboard_manager_v1 as virtual_keyboard_manager,
    zwp_virtual_keyboard_v1 as virtual_keyboard,
};
use wayland_protocols_plasma::blur::client::{
    org_kde_kwin_blur as kde_blur, org_kde_kwin_blur_manager as kde_blurs,
};
use wayland_protocols_wlr::layer_shell::v1::client::{zwlr_layer_shell_v1, zwlr_layer_surface_v1};

/// A `config.yaml` for a session with four workspaces that are always
/// there.
pub(crate) const FOUR_WORKSPACES: &str = "workspaces: ['1', '2', '3', '4']\n";

pub(crate) const WIDTH: i32 = 640;
pub(crate) const HEIGHT: i32 = 480;

/// Evdev key codes offset by 8, as XKB numbers them.
pub(crate) mod key {
    use smithay::input::keyboard::Keycode;

    pub(crate) const ESCAPE: Keycode = Keycode::new(9);
    pub(crate) const ONE: Keycode = Keycode::new(10);
    pub(crate) const TWO: Keycode = Keycode::new(11);
    pub(crate) const BACKSPACE: Keycode = Keycode::new(22);
    pub(crate) const TAB: Keycode = Keycode::new(23);
    pub(crate) const Q: Keycode = Keycode::new(24);
    pub(crate) const C: Keycode = Keycode::new(54);
    pub(crate) const V: Keycode = Keycode::new(55);
    pub(crate) const T: Keycode = Keycode::new(28);
    pub(crate) const RETURN: Keycode = Keycode::new(36);
    pub(crate) const A: Keycode = Keycode::new(38);
    pub(crate) const CONTROL: Keycode = Keycode::new(37);
    pub(crate) const SHIFT: Keycode = Keycode::new(50);
    pub(crate) const CAPS_LOCK: Keycode = Keycode::new(66);
    pub(crate) const ALT: Keycode = Keycode::new(64);
    pub(crate) const X: Keycode = Keycode::new(53);
    pub(crate) const F2: Keycode = Keycode::new(68);
    pub(crate) const SPACE: Keycode = Keycode::new(65);
    pub(crate) const HOME: Keycode = Keycode::new(110);
    pub(crate) const UP: Keycode = Keycode::new(111);
    pub(crate) const PAGE_UP: Keycode = Keycode::new(112);
    pub(crate) const LEFT: Keycode = Keycode::new(113);
    pub(crate) const KP_ENTER: Keycode = Keycode::new(104);
    pub(crate) const RIGHT: Keycode = Keycode::new(114);
    pub(crate) const END: Keycode = Keycode::new(115);
    pub(crate) const DOWN: Keycode = Keycode::new(116);
    pub(crate) const PAGE_DOWN: Keycode = Keycode::new(117);
    pub(crate) const SUPER: Keycode = Keycode::new(133);
    /// The key a laptop has for its screens, `XF86Display`.
    pub(crate) const DISPLAY: Keycode = Keycode::new(235);
}

/// A session's configuration directory, in a directory of its own. Each
/// program watches the directory its configuration is in as well, for it
/// being replaced, and is woken by whatever comes and goes there: in
/// `/tmp`, where every test makes its own, that is never quiet, and a test
/// that counts the turns of the loop would count those.
pub(crate) struct Config {
    directory: PathBuf,
    _home: TempDir,
}

impl Config {
    /// Where the configuration is.
    pub(crate) fn path(&self) -> &Path {
        &self.directory
    }
}

/// A compositor with a software-rendered output and its own configuration
/// directory.
pub(crate) struct Session {
    inner: omorfos::Session,
    renderer: PixmanRenderer,
    /// The outputs, each with the picture it is drawn into. Tests that do
    /// not care have one, [`WIDTH`] by [`HEIGHT`].
    monitors: Vec<Monitor>,
    pub(crate) config: Config,
    /// The time the compositor is told it is. Tests advance it by hand.
    pub(crate) now: Instant,
    /// What else is stepped each time the compositor is, such as a relay
    /// between it and its clients.
    pub(crate) stepped: Vec<Box<dyn FnMut()>>,
    /// What blurs what is behind glass: nothing, unless the test says
    /// otherwise, as on a screen whose driver cannot, where glass is solid
    /// in its colour. Nearly everything the built-in theme draws is
    /// glass, and blurring in software what is behind all of it made the
    /// tests take three times as long, to look at what few of them look
    /// at; those that do ask for [`Session::blurring`].
    pub(crate) frosting: Option<Box<dyn Frosting<PixmanRenderer, Drawn>>>,
    /// What the test holds for as long as the session lasts, such as the
    /// lock by which the number of its X server is its own.
    pub(crate) held: Vec<Box<dyn std::any::Any>>,
}

/// What the software renderer draws into.
pub(crate) type Drawn = Image<'static, 'static>;

/// What a frame looked like.
/// An output drawn with the software renderer.
struct Monitor {
    output: Output,
    image: Image<'static, 'static>,
    tracker: OutputDamageTracker,
    size: (i32, i32),
    /// Who is to be told when the frame drawn last is shown.
    drawn: Option<Feedback>,
    /// The other picture a screen with two to draw into in turn has, as on
    /// a graphics card, once [`Session::draw_swapped`] has drawn.
    spare: Option<Image<'static, 'static>>,
    /// How many frames [`Session::draw_swapped`] has drawn.
    swapped: usize,
}

pub(crate) struct Picture {
    pixels: Vec<u8>,
    width: i32,
    /// Whether anything had to be redrawn.
    pub(crate) damaged: bool,
    /// What had to be, in pixels of the screen.
    pub(crate) damage: Vec<Rectangle<i32, Physical>>,
}

impl Picture {
    /// A picture read from a file a program was given it in.
    pub(crate) fn read(file: &std::fs::File, width: i32) -> Self {
        use std::os::unix::fs::FileExt;
        let len = usize::try_from(file.metadata().unwrap().len()).unwrap();
        let mut pixels = vec![0; len];
        file.read_exact_at(&mut pixels, 0).unwrap();
        Self {
            pixels,
            width,
            damaged: true,
            damage: Vec::new(),
        }
    }

    /// The colour at a position, as `0xAARRGGBB`.
    pub(crate) fn at(&self, x: i32, y: i32) -> u32 {
        let offset = usize::try_from((y * self.width + x) * 4).unwrap();
        u32::from_le_bytes(self.pixels[offset..offset + 4].try_into().unwrap())
    }
}

impl Session {
    /// Starts a compositor with built-in defaults.
    pub(crate) fn new() -> Self {
        Self::with_config(&[])
    }

    /// Starts a compositor with four workspaces that are always there, as
    /// a test of going between workspaces wants. There is one by default.
    pub(crate) fn with_workspaces() -> Self {
        Self::with_config(&[("config.yaml", FOUR_WORKSPACES)])
    }

    /// Starts a compositor whose configuration directory holds `files`.
    pub(crate) fn with_config(files: &[(&str, &str)]) -> Self {
        let home = TempDir::new().unwrap();
        let config = home.path().join("omorfos");
        std::fs::create_dir(&config).unwrap();
        // Written elsewhere and moved in whole. A file is seen to change
        // when the last copy of what wrote it closes, which a program
        // another test starts meanwhile holds until it is under way: written
        // here, that could come after the compositor began to watch, and
        // load it all again as a test looks at what it waits for (#142).
        let staging = TempDir::new().unwrap();
        // Nothing takes time unless the test says so.
        let theme = files.iter().find(|(name, _)| *name == "theme.css");
        let theme = theme.map_or("", |(_, contents)| contents);
        let others = files.iter().filter(|(name, _)| *name != "theme.css");
        for (name, contents) in others.chain([&("theme.css", still(theme).as_str())]) {
            std::fs::write(staging.path().join(name), contents).unwrap();
            std::fs::rename(staging.path().join(name), config.join(name)).unwrap();
        }
        Self::in_directory(home, &config)
    }

    /// Starts a compositor reading configuration from `directory`, in
    /// `home`, which goes when the session does.
    pub(crate) fn in_directory(home: TempDir, directory: &Path) -> Self {
        let config = Config {
            directory: directory.to_owned(),
            _home: home,
        };
        let mut inner = omorfos::Session::new(config.directory.clone()).unwrap();
        // In English, whatever language the machine running them is in.
        inner.compositor_mut().set_languages(&[]);
        // Its X server draws without the graphics card, and opens none
        // through Mesa: WSL's driver, stuck under load, stopped an X server
        // and the test waiting on it for good, instead of letting it fail
        // (#321). Without glamor alone, `Xwayland` 24.1 still opens the
        // card before it reads that, and Mesa its driver, unless told to
        // be software. The tests look at what the X server hands over,
        // never at how it drew it.
        let without_card = [
            ("XWAYLAND_NO_GLAMOR".into(), "1".into()),
            ("LIBGL_ALWAYS_SOFTWARE".into(), "1".into()),
        ];
        inner.compositor_mut().x11_environment(without_card.into());
        let mut session = Self {
            inner,
            renderer: PixmanRenderer::new().unwrap(),
            monitors: Vec::new(),
            config,
            now: Instant::now(),
            stepped: Vec::new(),
            frosting: None,
            held: Vec::new(),
        };
        session.add_output((WIDTH, HEIGHT));
        session
    }

    /// Plugs in another output, to the right of those there are.
    pub(crate) fn add_output(&mut self, size: (i32, i32)) -> Output {
        self.add_output_saying(size, None)
    }

    /// Plugs in another output as [`Session::add_output`] does, of a
    /// screen that says it is `identity`.
    pub(crate) fn add_output_saying(
        &mut self,
        size: (i32, i32),
        identity: Option<omorfos_core::Identity>,
    ) -> Output {
        let name = format!("test-{}", self.monitors.len());
        let compositor = self.inner.compositor_mut();
        let output = compositor.add_output_saying(&name, size, Transform::Normal, identity);
        let width = usize::try_from(size.0).unwrap();
        let height = usize::try_from(size.1).unwrap();
        self.monitors.push(Monitor {
            tracker: OutputDamageTracker::from_output(&output),
            image: Image::new(FormatCode::A8R8G8B8, width, height, true).unwrap(),
            output: output.clone(),
            size,
            drawn: None,
            spare: None,
            swapped: 0,
        });
        output
    }

    /// The first output, which is the only one unless a test adds more.
    pub(crate) fn output(&self) -> Output {
        self.monitors[0].output.clone()
    }

    /// Changes the size of the first output, in pixels.
    pub(crate) fn resize_output(&mut self, size: (i32, i32)) {
        let output = self.output();
        self.inner.compositor_mut().resize_output(&output, size);
    }

    /// Changes the size of the first output, in pixels, and of the picture
    /// it is drawn in, which [`Session::resize_output`] leaves as it was.
    pub(crate) fn resize_screen(&mut self, size: (i32, i32)) {
        self.resize_output(size);
        let monitor = &mut self.monitors[0];
        let width = usize::try_from(size.0).unwrap();
        let height = usize::try_from(size.1).unwrap();
        monitor.image = Image::new(FormatCode::A8R8G8B8, width, height, true).unwrap();
        monitor.tracker = OutputDamageTracker::from_output(&monitor.output);
        monitor.size = size;
    }

    /// Says what scale suits the first output.
    pub(crate) fn suggest_scale(&mut self, scale: omorfos::Scale) {
        let output = self.output();
        self.inner.compositor_mut().suggest_scale(&output, scale);
    }

    /// Says that the frame drawn last on the first output was shown, as
    /// the graphics card would, with what it says of it, if anything, and
    /// how long the screen's refresh takes, if that is known.
    pub(crate) fn present(&mut self, card: Option<&DrmEventMetadata>, refresh: Option<Duration>) {
        let drawn = self.monitors[0].drawn.take().unwrap();
        drawn.shown(card, refresh);
    }

    /// Tells what is on the first output that a frame was shown.
    pub(crate) fn send_frames(&mut self, elapsed: Duration) {
        let output = self.output();
        self.inner.compositor_mut().send_frames(&output, elapsed);
    }

    /// The compositor.
    pub(crate) fn compositor(&self) -> &Compositor {
        self.inner.compositor()
    }

    /// The compositor, to act on.
    pub(crate) fn compositor_mut(&mut self) -> &mut Compositor {
        // It is the session's time, as a backend tells it as input comes.
        let now = self.now;
        let compositor = self.inner.compositor_mut();
        compositor.time_is(now);
        compositor
    }

    /// The session under test itself, for what the harness does not wrap.
    pub(crate) fn inner(&mut self) -> &mut omorfos::Session {
        &mut self.inner
    }

    /// Ends the session, keeping its configuration directory.
    pub(crate) fn end(self) -> Config {
        self.config
    }

    /// Installs a cursor theme called `name` whose shapes are plain
    /// squares, one per `(shape, size, colour)`, with the hotspot one pixel
    /// in from the corner, and names it in `config.yaml` as the pointer's.
    /// Returns where themes are then to be found.
    pub(crate) fn install_cursors(
        &mut self,
        name: &str,
        shapes: &[(&str, u32, u32)],
    ) -> omorfos::Themes {
        let themes = self.config.path().join("icons");
        let folder = themes.join(name).join("cursors");
        std::fs::create_dir_all(&folder).unwrap();
        for (shape, size, color) in shapes {
            let word = |value: u32| value.to_le_bytes();
            // One image: the file's header, a table of contents with one
            // entry, then the image's own header and its pixels.
            let header = [0x7275_6358, 16, 0x1_0000, 1, 0xfffd_0002, *size, 28];
            let image = [36, 0xfffd_0002, *size, 1, *size, *size, 1, 1, 0];
            let pixels = usize::try_from(size * size).unwrap();
            let mut bytes: Vec<u8> = header.into_iter().chain(image).flat_map(word).collect();
            bytes.extend(word(*color).repeat(pixels));
            std::fs::write(folder.join(shape), bytes).unwrap();
        }
        self.write_config("config.yaml", &format!("cursor: {{ theme: {name} }}\n"));
        self.compositor_mut().reload_config();
        omorfos::Themes::new(vec![themes])
    }

    /// Adds a source that wakes the session each time something is sent to
    /// it.
    pub(crate) fn waker(&mut self) -> channel::Sender<()> {
        let (sender, receiver) = channel::channel();
        self.inner
            .handle()
            .insert_source(receiver, |_, (), _| {})
            .unwrap();
        sender
    }

    /// Runs the session as it runs in use, asleep until something happens,
    /// until `done` says so.
    ///
    /// The compositor is not stepped by hand here, so this only returns if
    /// whatever `done` waits for wakes the event loop by itself. If nothing
    /// has after half a minute the test fails, since that is what a missed
    /// wake-up looks like. The session has ended afterwards.
    pub(crate) fn run_until(&mut self, mut done: impl FnMut(&mut Compositor) -> bool) {
        let expired = Rc::new(Cell::new(false));
        let alarm = Rc::clone(&expired);
        self.inner
            .handle()
            .insert_source(
                Timer::from_duration(Duration::from_secs(30)),
                move |_, (), _| {
                    alarm.set(true);
                    TimeoutAction::Drop
                },
            )
            .unwrap();
        self.inner
            .run(|compositor| {
                if done(compositor) || expired.get() {
                    compositor.perform(&omorfos_config::Action::Quit);
                }
                Ok(())
            })
            .unwrap();
        assert!(!expired.get(), "the event loop was never woken");
    }

    /// Has the compositor start a shell that says what `words` come to,
    /// and goes on for a few seconds after; returns what it said, once it
    /// has.
    pub(crate) fn started_saying(&mut self, words: &str) -> String {
        static SAID: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let said = SAID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let marker = self.config.path().join(format!("said-{said}"));
        let writing = self.config.path().join(format!("saying-{said}"));
        let script = format!(
            "printf '%s' \"{words}\" > '{}' && mv '{}' '{}'; exec sleep 5",
            writing.display(),
            writing.display(),
            marker.display()
        );
        let command = omorfos_config::Command::new("sh", ["-c".to_owned(), script]).unwrap();
        self.compositor_mut()
            .perform(&omorfos_config::Action::Spawn(command.into()));
        // The clock still, so that the token it is handed, good for a
        // minute, does not age while a busy machine starts it.
        wait(self, |_| marker.exists());
        std::fs::read_to_string(&marker).unwrap()
    }

    /// Writes a configuration file. A theme changes colours at once and
    /// has things there at once, as the one the session started with does.
    pub(crate) fn write_config(&self, name: &str, contents: &str) {
        let contents = if name == "theme.css" {
            still(contents)
        } else {
            contents.to_owned()
        };
        std::fs::write(self.config.path().join(name), contents).unwrap();
    }

    /// Lets whatever is coming onto the screen, changing colour, or sliding
    /// in with a workspace, get there. Needed where the built-in theme is
    /// in use, which takes its time over the first two.
    pub(crate) fn settle(&mut self) {
        // What is new is first seen now, and is all there a second on.
        self.step();
        self.advance(Duration::from_secs(1));
    }

    /// Lets time pass for the compositor.
    pub(crate) fn advance(&mut self, by: Duration) {
        self.now += by;
        self.step();
    }

    /// Keeps the compositor running, with its clock moving, until
    /// `condition` holds.
    ///
    /// Some effects reach the compositor a little late: a client's socket
    /// closing, or the notification that a file was written. Both wait for
    /// the last copy of a file descriptor to be closed, and while tests run
    /// in parallel another test may be starting a process, which briefly
    /// holds copies of every descriptor in this one. Such effects have to be
    /// waited for rather than assumed.
    ///
    /// A state never reached is said to be the caller's, which says which
    /// of a test's waits it was.
    #[track_caller]
    pub(crate) fn eventually(&mut self, mut condition: impl FnMut(&mut Self) -> bool) {
        let turns = 5000usize.saturating_mul(time_scale());
        for _ in 0..turns {
            if condition(self) {
                return;
            }
            self.advance(Duration::from_millis(200));
            std::thread::sleep(Duration::from_millis(1));
        }
        unreachable!("the expected state was never reached");
    }

    /// Keeps the compositor running, with its clock moving, until `condition`
    /// holds or `base` (multiplied by `OMORFOS_TEST_TIME_SCALE`) of real time
    /// has passed: for waits on outside programs such as polkit, PipeWire or
    /// Xwayland whose startup depends on wall-clock scheduling (#312).
    #[track_caller]
    pub(crate) fn eventually_within(
        &mut self,
        base: Duration,
        mut condition: impl FnMut(&mut Self) -> bool,
    ) {
        let limit = patience(base);
        let deadline = Instant::now() + limit;
        loop {
            if condition(self) {
                return;
            }
            assert!(
                Instant::now() < deadline,
                "the expected state was never reached within {limit:?}"
            );
            self.advance(Duration::from_millis(200));
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// Keeps a client of the compositor's socket running until it connects
    /// again. Another test starting a program can delay the close by more
    /// than one retry. The client sends its first request in the turn in
    /// which it connects, so a missing request must fail without waiting.
    #[track_caller]
    pub(crate) fn reconnected(
        &mut self,
        listening: &UnixListener,
        now: &mut Duration,
        mut turn: impl FnMut(Duration),
    ) -> UnixStream {
        listening.set_nonblocking(true).unwrap();
        let mut peer = None;
        self.eventually_within(Duration::from_secs(30), |_| {
            *now += omorfos_ipc::AGAIN;
            turn(*now);
            match listening.accept() {
                Ok((stream, _)) => {
                    stream.set_nonblocking(true).unwrap();
                    peer = Some(stream);
                    true
                }
                Err(error) => {
                    assert_eq!(error.kind(), std::io::ErrorKind::WouldBlock);
                    false
                }
            }
        });
        peer.unwrap()
    }

    /// Starts the IPC socket in the session's directory and returns its path.
    pub(crate) fn listen(&mut self) -> PathBuf {
        let path = self.config.path().join("ipc.sock");
        self.compositor_mut().listen_ipc(&path).unwrap();
        path
    }

    /// Sends an IPC request and returns the compositor's answer.
    pub(crate) fn ask(
        &mut self,
        peer: &mut omorfos_ipc::Client,
        request: &omorfos_ipc::Request,
    ) -> omorfos_ipc::Reply {
        peer.send(request).unwrap();
        // Accepting the connection and answering may take a step each.
        self.step();
        self.step();
        peer.receive().unwrap()
    }

    /// Connects a new client that may do anything a program may be let:
    /// put up panels, cover the screen, lock. Most tests are of what such a
    /// program does, not of who may.
    pub(crate) fn connect(&mut self) -> Client {
        // Asking seals the session, which only the tests of that ask for.
        self.connect_as(omorfos::Roles::ALL.without(omorfos::Roles::ASK))
    }

    /// Connects a new client that is an ordinary program, with no role,
    /// as one that finds the socket by itself is.
    pub(crate) fn connect_plain(&mut self) -> Client {
        self.connect_as(omorfos::Roles::NONE)
    }

    /// Connects a new client with the roles given, as the compositor does
    /// for a program it starts.
    pub(crate) fn connect_as(&mut self, roles: omorfos::Roles) -> Client {
        let (ours, theirs) = UnixStream::pair().unwrap();
        self.compositor_mut().insert_client(ours, roles).unwrap();
        self.adopt(theirs)
    }

    /// Makes a client of a connection the compositor already has the other
    /// end of.
    pub(crate) fn adopt(&mut self, stream: UnixStream) -> Client {
        let mut client = Client::new(stream);
        self.roundtrip(&mut client);
        self.roundtrip(&mut client);
        client
    }

    /// Adopts a program as [`Session::adopt`] does, once it is let in,
    /// however late. One that connects to a sandbox of the relay's is taken
    /// from the sandbox's socket by a thread of the relay's, which on a
    /// loaded machine may be later than any number of steps take.
    pub(crate) fn adopt_once_let_in(&mut self, stream: UnixStream) -> Client {
        let mut client = Client::new(stream);
        self.eventually(|session| {
            client.connection.flush().unwrap();
            session.step();
            client.receive().unwrap();
            !client.state.offered.is_empty()
        });
        self.roundtrip(&mut client);
        self.roundtrip(&mut client);
        client
    }

    /// Runs the compositor's side once: handle requests, update, reply.
    pub(crate) fn step(&mut self) {
        for stepped in &mut self.stepped {
            stepped();
        }
        self.inner.dispatch(Some(Duration::ZERO), self.now).unwrap();
        for stepped in &mut self.stepped {
            stepped();
        }
    }

    /// Runs the compositor's side once, as [`Session::step`] does, with
    /// `then` acting on the compositor before programs are sent what the
    /// turn produced: what it does, input as a backend gives it, reaches
    /// them together with what the turn changed, in one message, so that
    /// how soon a program takes in one after the other does not depend on
    /// how busy the machine is.
    pub(crate) fn step_then(&mut self, then: impl FnOnce(&mut Compositor)) {
        for stepped in &mut self.stepped {
            stepped();
        }
        let now = self.now;
        let turned = self
            .inner
            .dispatch_then(Some(Duration::ZERO), now, |compositor| {
                // It is the session's time, as a backend tells it as input comes.
                compositor.time_is(now);
                then(compositor);
            });
        turned.unwrap();
        for stepped in &mut self.stepped {
            stepped();
        }
    }

    /// Exchanges messages until the compositor has handled everything the
    /// client has sent and the client has seen every reply.
    #[track_caller]
    pub(crate) fn roundtrip(&mut self, client: &mut Client) {
        client.state.synced = false;
        client.connection.display().sync(&client.queue.handle(), ());
        for _ in 0..100 {
            client.connection.flush().unwrap();
            self.step();
            client.receive().unwrap();
            if client.state.synced {
                return;
            }
        }
        unreachable!("the compositor did not answer the client");
    }

    /// Opens a window filled with `color` (`0xAARRGGBB`) and waits until it
    /// is on screen.
    pub(crate) fn open(
        &mut self,
        client: &mut Client,
        app_id: &str,
        size: (i32, i32),
        color: u32,
    ) -> Toplevel {
        let window = client.toplevel(app_id, &format!("{app_id} window"));
        self.roundtrip(client);
        client.fill(&window.surface, size, color);
        self.roundtrip(client);
        self.roundtrip(client);
        window
    }

    /// Puts up a layer-shell surface of `size` filled with `color`, and
    /// waits until it is on screen.
    pub(crate) fn open_layer(
        &mut self,
        client: &mut Client,
        shape: &LayerShape,
        size: (i32, i32),
        color: u32,
    ) -> (
        wl_surface::WlSurface,
        zwlr_layer_surface_v1::ZwlrLayerSurfaceV1,
    ) {
        let (surface, role) = client.layer(shape);
        self.roundtrip(client);
        client.fill(&surface, size, color);
        self.roundtrip(client);
        self.roundtrip(client);
        (surface, role)
    }

    /// Like [`Session::open`], for a window that asks the compositor to draw
    /// its titlebar and borders.
    pub(crate) fn open_decorated(
        &mut self,
        client: &mut Client,
        app_id: &str,
        size: (i32, i32),
        color: u32,
    ) -> Toplevel {
        let window = client.toplevel_uncommitted(app_id, &format!("{app_id} window"));
        client.decoration(&window);
        window.surface.commit();
        self.roundtrip(client);
        client.fill(&window.surface, size, color);
        self.roundtrip(client);
        self.roundtrip(client);
        window
    }

    /// Has what is behind glass blurred from now on, as the blur's
    /// specification says, which is in software.
    pub(crate) fn blurring(&mut self) {
        self.frosting = Some(Box::new(Software));
    }

    /// What the compositor makes of `made` as what is to blur glass on the
    /// software renderer: it, if it blurs as it should.
    pub(crate) fn try_frosting<F>(&mut self, made: Result<F, &str>) -> Result<F, String>
    where
        F: Frosting<PixmanRenderer, Drawn>,
    {
        let now = self.now;
        let compositor = self.inner.compositor_mut();
        compositor.frosting::<_, Drawn, _>(&mut self.renderer, made, now)
    }

    /// Draws a frame and returns what is on screen.
    pub(crate) fn draw(&mut self) -> Picture {
        self.draw_on(0)
    }

    /// Draws a frame on every output, the first last.
    pub(crate) fn draw_all(&mut self) {
        for index in (1..self.monitors.len()).rev() {
            drop(self.draw_on(index));
        }
        drop(self.draw());
    }

    /// Draws a frame on the first output as a screen with two pictures to
    /// draw into in turn does, as on a graphics card: into the one not
    /// drawn into last, which holds what was shown two frames ago, or is
    /// as good as new the first time each is drawn into. Returns what is
    /// on it.
    pub(crate) fn draw_swapped(&mut self) -> Picture {
        let monitor = &mut self.monitors[0];
        let (width, height) = (monitor.size.0.unsigned_abs(), monitor.size.1.unsigned_abs());
        let (width, height) = (
            usize::try_from(width).unwrap(),
            usize::try_from(height).unwrap(),
        );
        let spare = monitor
            .spare
            .take()
            .unwrap_or_else(|| Image::new(FormatCode::A8R8G8B8, width, height, true).unwrap());
        monitor.spare = Some(std::mem::replace(&mut monitor.image, spare));
        let age = if monitor.swapped < 2 { 0 } else { 2 };
        monitor.swapped += 1;
        self.draw_aged(0, age)
    }

    /// Draws a frame on the first output, as a screen does, without reading
    /// back what it shows. Returns whether anything was drawn.
    pub(crate) fn render(&mut self) -> bool {
        let monitor = &mut self.monitors[0];
        let mut target = self.renderer.bind(&mut monitor.image).unwrap();
        let result = self
            .inner
            .compositor_mut()
            .render::<_, Drawn>(
                &monitor.output,
                &mut self.renderer,
                &mut target,
                (&mut monitor.tracker, 1),
                self.frosting.as_deref_mut(),
            )
            .unwrap();
        result.damage.is_some()
    }

    /// Draws a frame on one of the outputs, counted as
    /// [`Session::draw_on`] counts them, that fails, as one may on a card,
    /// and returns that it did. The tests' renderer does not fail, so the
    /// frame is drawn by a damage tracker of an output with no mode.
    pub(crate) fn fail_to_draw_on(&mut self, index: usize) -> bool {
        let properties = smithay::output::PhysicalProperties {
            size: (0, 0).into(),
            subpixel: smithay::output::Subpixel::Unknown,
            make: String::new(),
            model: String::new(),
        };
        let modeless = Output::new("modeless".to_owned(), properties);
        let mut tracker = OutputDamageTracker::from_output(&modeless);
        let monitor = &mut self.monitors[index];
        let mut target = self.renderer.bind(&mut monitor.image).unwrap();
        self.inner
            .compositor_mut()
            .render::<_, Drawn>(
                &monitor.output,
                &mut self.renderer,
                &mut target,
                (&mut tracker, 1),
                self.frosting.as_deref_mut(),
            )
            .is_err()
    }

    /// Draws a frame on one of the outputs, counted in the order they were
    /// added, and returns what is on it.
    pub(crate) fn draw_on(&mut self, index: usize) -> Picture {
        self.draw_aged(index, 1)
    }

    /// Draws a frame on one of the outputs into a picture that holds what
    /// was drawn `age` frames ago, none if 0, and returns what is on it.
    fn draw_aged(&mut self, index: usize, age: usize) -> Picture {
        let monitor = &mut self.monitors[index];
        let mut target = self.renderer.bind(&mut monitor.image).unwrap();
        let result = self
            .inner
            .compositor_mut()
            .render::<_, Drawn>(
                &monitor.output,
                &mut self.renderer,
                &mut target,
                (&mut monitor.tracker, age),
                self.frosting.as_deref_mut(),
            )
            .unwrap();
        let damaged = result.damage.is_some();
        let damage = result.damage.unwrap_or_default();
        monitor.drawn = Some(result.feedback);
        let width = monitor.size.0;
        let region = Rectangle::from_size(monitor.size.into());
        let mapping = self
            .renderer
            .copy_framebuffer(&target, region, Fourcc::Argb8888)
            .unwrap();
        let pixels = self.renderer.map_texture(&mapping).unwrap().to_vec();
        Picture {
            pixels,
            width,
            damaged,
            damage,
        }
    }
}

/// Something the compositor told the client.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Event {
    Configure {
        size: (i32, i32),
        states: Vec<xdg_toplevel::State>,
    },
    Close,
    /// A layer-shell surface was told its size.
    LayerConfigure {
        size: (u32, u32),
    },
    /// The compositor said who draws the decoration: `true` for itself.
    Decoration {
        server_side: bool,
    },
    PopupConfigure {
        position: (i32, i32),
        size: (i32, i32),
    },
    PopupRepositioned(u32),
    /// The compositor dismissed a popup.
    PopupDone,
    /// How large an output is in the space windows are laid out in.
    ScreenSize(i32, i32),
    PointerEnter {
        x: f64,
        y: f64,
    },
    PointerLeave,
    PointerMotion {
        x: f64,
        y: f64,
    },
    PointerButton {
        button: u32,
        pressed: bool,
    },
    PointerScroll {
        vertical: bool,
        value: f64,
    },
    KeyboardEnter,
    KeyboardLeave,
    /// What a buffer has to be for a picture of the screen to be taken in.
    CaptureSize(u32, u32),
    CaptureFormat(wl_shm::Format),
    /// That is all a buffer has to be.
    CaptureKnown,
    /// No more pictures will be given.
    CaptureStopped,
    /// Whether the keys the desktop keeps for itself are this client's, as
    /// it asked: `true` once granted, `false` once taken back.
    EveryKey(bool),
    /// A part of a picture that differs from the one before.
    ShotDamage(i32, i32, i32, i32),
    /// The pointer came over the screen followed, or left it.
    PointerEntered,
    PointerLeft,
    /// Where the pointer is on the screen followed, in its pixels.
    PointerAt(i32, i32),
    /// Where in a picture of the pointer its position is.
    PointerTip(i32, i32),
    ShotReady,
    ShotFailed(capture_frame::FailureReason),
    /// A buffer in the memory of the graphics card could not be made.
    GpuBufferFailed,
    /// What buffers of the graphics card may be made has been told, whole.
    FedBack,
    /// Pictures may be taken in the memory of the graphics card with this
    /// device number, in this format and these layouts.
    CaptureCard(u64),
    CaptureCardFormat(u32, Vec<u64>),
    Key {
        code: u32,
        pressed: bool,
    },
    FrameDone,
    /// What a surface committed was shown, at a time by the clock the
    /// compositor named, in the screen's refresh `sequence`, which takes
    /// `refresh`; with how it was shown.
    Presented {
        at: Duration,
        refresh: Duration,
        sequence: u64,
        kind: wp_presentation_feedback::Kind,
    },
    /// What a surface committed was never shown.
    Discarded,
    /// Something dragged came over one of the client's surfaces, or left.
    DragEntered,
    DragLeft,
    /// What was dragged over it was let go there.
    Dropped,
    /// What the client dragged was let go where it was taken.
    DropPerformed,
    /// What the client dragged has been taken, and the drag is over.
    DragFinished,
    /// What is done with what the client drags where it is let go, as it
    /// is now: whether it is moved rather than copied.
    DragMoves(bool),
    /// What the client dragged was let go where nothing took it, or it
    /// was put on the clipboard and something else has been since.
    SourceCancelled,
    /// A window of another program's imported is not there, or no longer.
    ImportGone,
    /// The pointer moved by this much, and by this much as the device
    /// measured it, at a time in millionths of a second.
    RelativeMotion {
        by: (f64, f64),
        raw: (f64, f64),
        utime: u64,
    },
    /// What the client was told of a gesture on a touchpad, as the
    /// compositor told it.
    Gesture(omorfos::Gesture),
    /// The pointer is held in place, or let go of.
    PointerLocked,
    PointerUnlocked,
    /// The pointer is kept within a surface, or let go of.
    PointerConfined,
    PointerUnconfined,
    /// A panel was told it has nowhere to be any more.
    LayerClosed,
    /// The session is locked, as this client asked.
    Locked,
    /// This client's request to lock the session was turned down.
    LockRefused,
    /// The size a lock surface has to be.
    LockSize(u32, u32),
    /// The user has been away for as long as this client asked to be told
    /// about.
    Idle,
    /// The user is back.
    Back,
    /// A text field of this client is told it may be typed into by an
    /// input method, or no longer.
    TextEnter,
    TextLeave,
    /// What the input method put in a text field.
    TextCommitted(String),
    /// What the input method shows in a text field as it is being typed.
    TextPreedit(String),
    /// That is all the input method put there for now, after as many
    /// commits of the field as the serial says.
    TextDone(u32),
    /// This input method is told to type into a field, or no longer.
    TypingOn,
    TypingOff,
    /// The field it types into says how much has been typed into it.
    TypingDone,
    /// There is already an input method, so this one is none.
    TypingRefused,
    /// Where the text an input method's popup is for is, on the field.
    PopupText(i32, i32, i32, i32),
    /// A key an input method took while it had the keyboard.
    GrabbedKey {
        code: u32,
        pressed: bool,
    },
}

/// The client's globals and everything it has been told.
#[derive(Default)]
pub(crate) struct ClientState {
    synced: bool,
    /// The protocol by which a program gives its windows icons.
    icons: Option<icon_manager::XdgToplevelIconManagerV1>,
    /// The sizes the compositor asked icons to be given in.
    pub(crate) icon_sizes: Vec<i32>,
    /// The protocol by which a program asks for what is behind it to be
    /// blurred, and what the compositor has said it can do, each time.
    backdrops: Option<backdrops::ExtBackgroundEffectManagerV1>,
    pub(crate) backdrop_capabilities: Vec<u32>,
    /// KDE's protocol for the same, which tells nothing.
    kde_blurs: Option<kde_blurs::OrgKdeKwinBlurManager>,
    compositor: Option<wl_compositor::WlCompositor>,
    subcompositor: Option<wl_subcompositor::WlSubcompositor>,
    shm: Option<wl_shm::WlShm>,
    wm_base: Option<xdg_wm_base::XdgWmBase>,
    decorations: Option<zxdg_decoration_manager_v1::ZxdgDecorationManagerV1>,
    layer_shell: Option<zwlr_layer_shell_v1::ZwlrLayerShellV1>,
    clipboards: Option<wl_data_device_manager::WlDataDeviceManager>,
    activation: Option<xdg_activation_v1::XdgActivationV1>,

    /// The windows the compositor lists for taskbars, as this client has
    /// been told about them, in the order they were announced.
    pub(crate) taskbar: Vec<Task>,
    primaries: Option<primary_manager::ZwpPrimarySelectionDeviceManagerV1>,
    fractions: Option<wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1>,
    viewporter: Option<wp_viewporter::WpViewporter>,
    single_pixels: Option<wp_single_pixel_buffer_manager_v1::WpSinglePixelBufferManagerV1>,
    gpu_buffers: Option<zwp_linux_dmabuf_v1::ZwpLinuxDmabufV1>,
    shapes: Option<wp_cursor_shape_manager_v1::WpCursorShapeManagerV1>,
    lockers: Option<ext_session_lock_manager_v1::ExtSessionLockManagerV1>,
    /// When `Some`, `ext_session_lock_surface_v1.configure` serials are pushed
    /// here instead of being acknowledged automatically.
    pub(crate) unacked_lock_serials: Option<Vec<u32>>,
    text_inputs: Option<text_input_manager::ZwpTextInputManagerV3>,
    input_methods: Option<input_method_manager::ZwpInputMethodManagerV2>,
    virtual_keyboards: Option<virtual_keyboard_manager::ZwpVirtualKeyboardManagerV1>,
    /// How many times this input method has been told all there is.
    typing_done: u32,
    /// Which of the keyboard's layouts it was last told is typed with.
    pub(crate) layout: u32,
    /// The modifiers it was last told are held, as a mask of XKB's.
    depressed: u32,
    /// Each key it was sent, its evdev code and `true` for a press, with
    /// the modifiers it had been told were held when it came.
    pub(crate) chords: Vec<(u32, bool, u32)>,
    /// The keys each `wl_keyboard.enter` said were held, by evdev code.
    pub(crate) held_on_enter: Vec<Vec<u32>>,
    sandboxes: Option<wp_security_context_manager_v1::WpSecurityContextManagerV1>,
    capture_sources: Option<capture_sources::ExtOutputImageCaptureSourceManagerV1>,
    capturers: Option<capture_manager::ExtImageCopyCaptureManagerV1>,
    /// Sharing a window with another program by a handle, and taking one
    /// another shared; and the handle a window shared was given.
    exporter: Option<zxdg_exporter_v2::ZxdgExporterV2>,
    importer: Option<zxdg_importer_v2::ZxdgImporterV2>,
    pub(crate) exported: Option<String>,
    /// Being told when what was drawn is shown, and by which clock.
    presentation: Option<wp_presentation::WpPresentation>,
    /// Holding the pointer, and being told how far it moved.
    constraints: Option<zwp_pointer_constraints_v1::ZwpPointerConstraintsV1>,
    relative: Option<zwp_relative_pointer_manager_v1::ZwpRelativePointerManagerV1>,
    /// Being told of gestures on a touchpad.
    gestures: Option<zwp_pointer_gestures_v1::ZwpPointerGesturesV1>,
    pub(crate) clock: Option<u32>,
    window_sources: Option<window_sources::ExtForeignToplevelImageCaptureSourceManagerV1>,
    /// The name of everything the compositor offers this client.
    pub(crate) offered: Vec<String>,
    /// The version of each, in the same order.
    pub(crate) versions: Vec<u32>,
    idlers: Option<ext_idle_notifier_v1::ExtIdleNotifierV1>,
    inhibitors: Option<zwp_idle_inhibit_manager_v1::ZwpIdleInhibitManagerV1>,
    /// The protocol by which a program asks for every key, those the
    /// desktop keeps for itself among them.
    shortcuts: Option<shortcuts_manager::ZwpKeyboardShortcutsInhibitManagerV1>,
    /// The outputs the compositor offers, in the order they appeared.
    pub(crate) screens: Vec<wl_output::WlOutput>,
    /// Each mode an output was said to be in, as it was said, of any
    /// output: its width and height in pixels and its refresh rate in
    /// millihertz.
    pub(crate) modes: Vec<(i32, i32, i32)>,
    /// What says how large each output is in the space windows are laid
    /// out in.
    screen_sizes: Option<zxdg_output_manager_v1::ZxdgOutputManagerV1>,
    /// What the client's surfaces were last told about how they are shown.
    pub(crate) told: Told,
    /// In the order told: each time a surface was told it is no longer on
    /// an output, and each time an output went.
    pub(crate) outputs_left: Vec<Left>,
    primary_device: Option<primary_device::ZwpPrimarySelectionDeviceV1>,
    /// What this client hands over when asked for the text it has selected.
    selected: String,
    /// The primary selection as last offered to this client.
    pub(crate) primary: Option<primary_offer::ZwpPrimarySelectionOfferV1>,
    /// The activation token most recently issued to this client.
    pub(crate) token: Option<String>,
    data_device: Option<wl_data_device::WlDataDevice>,
    /// What this client hands over when asked for what it copied.
    copied: String,
    /// Whether it holds on to what asks for what it copied, without
    /// handing anything over, until told to.
    pub(crate) holding: bool,
    /// The forms of what it copied it holds on to whatever asks for, as it
    /// does all of them while `holding`.
    pub(crate) withheld: Vec<String>,
    /// What asked for what it copied while it was holding on.
    held: Vec<std::os::fd::OwnedFd>,
    /// How many times it has been asked for what it copied.
    pub(crate) asked: usize,
    /// Whether what it copied has been replaced on the clipboard.
    pub(crate) replaced: bool,
    /// The clipboard as last offered to this client, if it holds anything.
    pub(crate) selection: Option<wl_data_offer::WlDataOffer>,
    /// The formats the offered clipboard can be had in.
    pub(crate) formats: Vec<String>,
    /// What is being dragged over one of its surfaces, and the serial it
    /// came over it with, which taking it needs.
    dragged: Option<(wl_data_offer::WlDataOffer, u32)>,
    seat: Option<wl_seat::WlSeat>,
    pub(crate) keyboard: Option<wl_keyboard::WlKeyboard>,
    pub(crate) pointer: Option<wl_pointer::WlPointer>,
    pub(crate) outputs: usize,
    /// What the registry calls each output this client bound, in the order
    /// it was told of them.
    pub(crate) output_names: Vec<u32>,
    /// The serial of the most recent input event, for requests that need one.
    pub(crate) serial: u32,
    /// The serial of the last time the pointer entered one of this
    /// client's surfaces, which is what asking for a look of the pointer
    /// has to give.
    entered: u32,
    /// The serial of the last press of a button of the pointer, which is
    /// what starting a drag or a menu's grab has to give: the keyboard may
    /// have come since.
    pub(crate) pressed: u32,
    pub(crate) events: Vec<Event>,
}

/// A Wayland client driven step by step from a test.
pub(crate) struct Client {
    connection: Connection,
    queue: EventQueue<ClientState>,
    pub(crate) state: ClientState,
    /// What the layer-shell surfaces it creates say they are.
    pub(crate) layer_name: &'static str,
}

/// A toplevel window belonging to a [`Client`].
/// What the compositor has told a client's surfaces about the screen. The
/// tests that look at this use one surface, so it is not kept per surface.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Told {
    /// The whole scale to draw buffers at.
    pub(crate) buffer_scale: Option<i32>,
    /// The exact scale, in units of 1/120, for a surface that asked.
    pub(crate) scale: Option<u32>,
    /// How many times a surface was told it is on an output.
    pub(crate) entered: u32,
}

/// What a client was told of an output going.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Left {
    /// A surface is no longer on it.
    Surface,
    /// It is no longer there to be on.
    Gone,
}

pub(crate) struct Toplevel {
    pub(crate) surface: wl_surface::WlSurface,
    pub(crate) xdg_surface: xdg_surface::XdgSurface,
    pub(crate) role: xdg_toplevel::XdgToplevel,
}

impl Client {
    /// A client of the compositor at the other end of `stream`.
    pub(crate) fn new(stream: UnixStream) -> Self {
        let connection = Connection::from_socket(stream).unwrap();
        let queue = connection.new_event_queue();
        connection.display().get_registry(&queue.handle(), ());
        Self {
            connection,
            queue,
            state: ClientState::default(),
            layer_name: "test",
        }
    }

    fn handle(&self) -> QueueHandle<ClientState> {
        self.queue.handle()
    }

    /// Reads and handles whatever the compositor has sent, without waiting.
    /// A client a test does not read for long enough, while the compositor
    /// sends it more, is dropped by it once its socket is full and the
    /// compositor has kept a mebibyte more for it.
    ///
    /// Returns an error if the Wayland connection cannot be read or
    /// dispatched.
    pub(crate) fn receive(&mut self) -> Result<(), wayland_client::DispatchError> {
        if let Some(guard) = self.queue.prepare_read() {
            guard.read()?;
        }
        self.queue.dispatch_pending(&mut self.state)?;
        Ok(())
    }

    /// Asks to take pictures of a screen, counted in the order screens
    /// appeared, with the pointer in them or without.
    pub(crate) fn capture(
        &self,
        screen: usize,
        pointer: bool,
    ) -> capture_session::ExtImageCopyCaptureSessionV1 {
        let sources = self.state.capture_sources.as_ref().unwrap();
        let source = sources.create_source(&self.state.screens[screen], &self.handle(), ());
        let options = if pointer {
            capture_manager::Options::PaintCursors
        } else {
            capture_manager::Options::empty()
        };
        let capturers = self.state.capturers.as_ref().unwrap();
        let session = capturers.create_session(&source, options, &self.handle(), ());
        source.destroy();
        session
    }

    /// Asks to take pictures of one window, the one a taskbar is told of
    /// as being of the application `app_id`.
    pub(crate) fn capture_window(
        &self,
        app_id: &str,
    ) -> capture_session::ExtImageCopyCaptureSessionV1 {
        self.capture_window_with(app_id, false)
    }

    /// The same, with the pointer drawn in where it is over the window if
    /// `pointer`.
    pub(crate) fn capture_window_with(
        &self,
        app_id: &str,
        pointer: bool,
    ) -> capture_session::ExtImageCopyCaptureSessionV1 {
        let listed = self.state.taskbar.iter();
        let task = listed.rev().find(|task| task.app_id == app_id).unwrap();
        let sources = self.state.window_sources.as_ref().unwrap();
        let source = sources.create_source(&task.handle, &self.handle(), ());
        let capturers = self.state.capturers.as_ref().unwrap();
        let options = if pointer {
            capture_manager::Options::PaintCursors
        } else {
            capture_manager::Options::empty()
        };
        let session = capturers.create_session(&source, options, &self.handle(), ());
        source.destroy();
        session
    }

    /// Takes pictures of the window of `app_id` as the portal does: letting
    /// go of the window's handle once the source of it is made, so that
    /// nothing of the client's names the window after.
    pub(crate) fn capture_window_alone(
        &self,
        app_id: &str,
    ) -> capture_session::ExtImageCopyCaptureSessionV1 {
        let session = self.capture_window(app_id);
        let listed = self.state.taskbar.iter();
        let task = listed.rev().find(|task| task.app_id == app_id).unwrap();
        task.handle.destroy();
        session
    }

    /// Follows the pointer over a screen, and asks for pictures of it by
    /// itself.
    pub(crate) fn capture_pointer(
        &self,
        screen: usize,
    ) -> (
        capture_cursor::ExtImageCopyCaptureCursorSessionV1,
        capture_session::ExtImageCopyCaptureSessionV1,
    ) {
        let sources = self.state.capture_sources.as_ref().unwrap();
        let source = sources.create_source(&self.state.screens[screen], &self.handle(), ());
        self.follow(&source)
    }

    /// The same, over the window last listed with `app_id`.
    pub(crate) fn capture_pointer_over_window(
        &self,
        app_id: &str,
    ) -> (
        capture_cursor::ExtImageCopyCaptureCursorSessionV1,
        capture_session::ExtImageCopyCaptureSessionV1,
    ) {
        let listed = self.state.taskbar.iter();
        let task = listed.rev().find(|task| task.app_id == app_id).unwrap();
        let sources = self.state.window_sources.as_ref().unwrap();
        let source = sources.create_source(&task.handle, &self.handle(), ());
        self.follow(&source)
    }

    /// Asks again for pictures of the pointer through what follows it,
    /// which a program may do only once.
    pub(crate) fn capture_pointer_again(
        &self,
        cursor: &capture_cursor::ExtImageCopyCaptureCursorSessionV1,
    ) -> capture_session::ExtImageCopyCaptureSessionV1 {
        cursor.get_capture_session(&self.handle(), ())
    }

    fn follow(
        &self,
        source: &capture_source::ExtImageCaptureSourceV1,
    ) -> (
        capture_cursor::ExtImageCopyCaptureCursorSessionV1,
        capture_session::ExtImageCopyCaptureSessionV1,
    ) {
        let capturers = self.state.capturers.as_ref().unwrap();
        let seat = self.state.seat.as_ref().unwrap();
        let pointer = seat.get_pointer(&self.handle(), ());
        let cursor = capturers.create_pointer_cursor_session(source, &pointer, &self.handle(), ());
        let session = cursor.get_capture_session(&self.handle(), ());
        source.destroy();
        (cursor, session)
    }

    /// Lets go of what pictures of the screen are asked for through, as a
    /// program that has finished with them does.
    pub(crate) fn finish_capturing(&mut self) {
        self.state.capturers.take().unwrap().destroy();
        self.state.capture_sources.take().unwrap().destroy();
        self.state.window_sources.take().unwrap().destroy();
    }

    /// Begins a picture of the screen, which is then told what to be
    /// taken in and asked for.
    pub(crate) fn shot(
        &self,
        taking: &capture_session::ExtImageCopyCaptureSessionV1,
    ) -> capture_frame::ExtImageCopyCaptureFrameV1 {
        taking.create_frame(&self.handle(), ())
    }

    /// A buffer to take a picture of the screen in, and the file behind
    /// it, which is where the picture is then read from.
    pub(crate) fn shot_buffer(&self, size: (i32, i32)) -> (std::fs::File, wl_buffer::WlBuffer) {
        self.shot_buffer_of(size, wl_shm::Format::Xrgb8888)
    }

    /// The same, for pixels of `format`.
    pub(crate) fn shot_buffer_of(
        &self,
        (width, height): (i32, i32),
        format: wl_shm::Format,
    ) -> (std::fs::File, wl_buffer::WlBuffer) {
        self.shot_buffer_in(tempfile::tempfile().unwrap(), (width, height), format)
    }

    /// The same, in memory made with `memfd_create`, as most programs make
    /// theirs.
    pub(crate) fn shot_buffer_in_memory(
        &self,
        size: (i32, i32),
    ) -> (std::fs::File, wl_buffer::WlBuffer) {
        let flags = rustix::fs::MemfdFlags::CLOEXEC;
        let memory = rustix::fs::memfd_create("shot", flags).unwrap();
        self.shot_buffer_in(memory.into(), size, wl_shm::Format::Xrgb8888)
    }

    /// A buffer to take a picture in, of `format`, in `file`.
    fn shot_buffer_in(
        &self,
        file: std::fs::File,
        (width, height): (i32, i32),
        format: wl_shm::Format,
    ) -> (std::fs::File, wl_buffer::WlBuffer) {
        file.set_len(u64::try_from(width * height * 4).unwrap())
            .unwrap();
        let shm = self.state.shm.as_ref().unwrap();
        let pool = shm.create_pool(file.as_fd(), width * height * 4, &self.handle(), ());
        let buffer = pool.create_buffer(0, width, height, width * 4, format, &self.handle(), ());
        // The buffer keeps what it needs of the pool, as a program that is
        // done with the pool lets go of it.
        pool.destroy();
        (file, buffer)
    }

    /// Whether pictures can be handed over in the memory of the graphics
    /// card.
    pub(crate) fn offers_gpu_buffers(&self) -> bool {
        self.state.gpu_buffers.is_some()
    }

    /// A buffer in the memory of the graphics card, of one plane: the file
    /// it is, `size` pixels of `format` in the layout `modifier`, rows of
    /// `stride` bytes.
    pub(crate) fn gpu_buffer(
        &self,
        file: std::os::fd::BorrowedFd<'_>,
        (size, stride): ((i32, i32), u32),
        (format, modifier): (u32, u64),
    ) -> wl_buffer::WlBuffer {
        let buffers = self.state.gpu_buffers.as_ref().unwrap();
        let params = buffers.create_params(&self.handle(), ());
        let high = u32::try_from(modifier >> 32).unwrap();
        let low = u32::try_from(modifier & u64::from(u32::MAX)).unwrap();
        params.add(file, 0, 0, stride, high, low);
        let flags = zwp_linux_buffer_params_v1::Flags::empty();
        params.create_immed(size.0, size.1, format, flags, &self.handle(), ())
    }

    /// Asks what buffers of the graphics card may be made, told whole as
    /// [`Event::FedBack`].
    pub(crate) fn gpu_feedback(&self) -> zwp_linux_dmabuf_feedback_v1::ZwpLinuxDmabufFeedbackV1 {
        let buffers = self.state.gpu_buffers.as_ref().unwrap();
        buffers.get_default_feedback(&self.handle(), ())
    }

    /// A buffer of one pixel that is not memory shared with the compositor.
    pub(crate) fn pixel_buffer(&self) -> wl_buffer::WlBuffer {
        let pixels = self.state.single_pixels.as_ref().unwrap();
        pixels.create_u32_rgba_buffer(0, 0, 0, u32::MAX, &self.handle(), ())
    }

    /// The error the compositor ended the connection with, as the name of
    /// what it was about and its number, once the compositor has handled
    /// what was sent.
    ///
    /// A connection that cannot be read for any other reason, such as one
    /// the compositor closed without saying why, fails the test: it is not
    /// taken for one with no error.
    #[expect(
        clippy::panic,
        reason = "an I/O failure invalidates the protocol-error assertion"
    )]
    pub(crate) fn error(&mut self) -> Option<(String, u32)> {
        let _ = self.connection.flush();
        if let Some(guard) = self.queue.prepare_read() {
            match guard.read() {
                Ok(_) | Err(wayland_client::backend::WaylandError::Protocol(_)) => {}
                Err(error) => panic!("Wayland client read failed: {error}"),
            }
        }
        // A protocol error is what this helper is looking for and is read
        // from the connection below. Any other dispatch failure is a test
        // failure, not an empty event queue.
        match self.queue.dispatch_pending(&mut self.state) {
            Ok(_)
            | Err(wayland_client::DispatchError::Backend(
                wayland_client::backend::WaylandError::Protocol(_),
            )) => {}
            Err(error) => panic!("Wayland client dispatch failed: {error}"),
        }
        let error = self.connection.protocol_error()?;
        Some((error.object_interface, error.code))
    }

    /// Makes a sandbox as Flatpak does: whatever connects at `path` from
    /// now on is inside it, until what this returns is dropped.
    pub(crate) fn sandbox(&self, path: &Path) -> UnixStream {
        let listener = UnixListener::bind(path).unwrap();
        let (ours, theirs) = UnixStream::pair().unwrap();
        self.sandbox_of(&listener, &theirs);
        ours
    }

    /// Makes a sandbox as Flatpak does, listening on `listener`, that ends
    /// when the other end of `closing` closes.
    pub(crate) fn sandbox_of(&self, listener: &UnixListener, closing: &UnixStream) {
        let manager = self.state.sandboxes.as_ref().unwrap();
        let context =
            manager.create_listener(listener.as_fd(), closing.as_fd(), &self.handle(), ());
        context.set_sandbox_engine("org.flatpak".to_owned());
        context.set_app_id("org.example.App".to_owned());
        context.commit();
    }

    /// Returns the events received so far and forgets them.
    pub(crate) fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.state.events)
    }

    /// The size and states of the most recent configure, forgetting the
    /// events received so far.
    pub(crate) fn last_configure(&mut self) -> ((i32, i32), Vec<xdg_toplevel::State>) {
        let configure = self
            .take_events()
            .into_iter()
            .rev()
            .find_map(|event| match event {
                Event::Configure { size, mut states } => {
                    states.sort_by_key(|state| u32::from(*state));
                    Some((size, states))
                }
                _ => None,
            });
        configure.unwrap()
    }

    /// Creates a surface with no role.
    pub(crate) fn surface(&self) -> wl_surface::WlSurface {
        self.state
            .compositor
            .as_ref()
            .unwrap()
            .create_surface(&self.handle(), ())
    }

    /// Creates a toplevel and makes its initial, content-less commit.
    pub(crate) fn toplevel(&self, app_id: &str, title: &str) -> Toplevel {
        let window = self.toplevel_uncommitted(app_id, title);
        window.surface.commit();
        window
    }

    /// Creates a layer-shell surface, such as a panel or a wallpaper, and
    /// makes its initial commit. A `size` of zero along an axis means "as
    /// wide (or tall) as the edges I am anchored to".
    pub(crate) fn layer(
        &self,
        shape: &LayerShape,
    ) -> (
        wl_surface::WlSurface,
        zwlr_layer_surface_v1::ZwlrLayerSurfaceV1,
    ) {
        self.layer_on(shape, None)
    }

    /// As [`Client::layer`], on an output of the client's choosing, counted
    /// in the order they appeared. Without one the compositor chooses.
    pub(crate) fn layer_on(
        &self,
        shape: &LayerShape,
        output: Option<usize>,
    ) -> (
        wl_surface::WlSurface,
        zwlr_layer_surface_v1::ZwlrLayerSurfaceV1,
    ) {
        let surface = self.surface();
        let shell = self.state.layer_shell.as_ref().unwrap();
        let role = shell.get_layer_surface(
            &surface,
            output.map(|index| &self.state.screens[index]),
            shape.layer,
            self.layer_name.to_owned(),
            &self.handle(),
            (),
        );
        role.set_anchor(shape.anchor);
        role.set_size(shape.size.0, shape.size.1);
        role.set_exclusive_zone(shape.exclusive_zone);
        role.set_keyboard_interactivity(shape.keyboard);
        surface.commit();
        (surface, role)
    }

    /// Asks the compositor to negotiate who decorates a window.
    pub(crate) fn decoration(
        &self,
        window: &Toplevel,
    ) -> zxdg_toplevel_decoration_v1::ZxdgToplevelDecorationV1 {
        let manager = self.state.decorations.as_ref().unwrap();
        manager.get_toplevel_decoration(&window.role, &self.handle(), ())
    }

    /// Asks what the protocol does not allow: a popup of a surface that is
    /// a toplevel already, for which the compositor sends the client away.
    pub(crate) fn break_the_protocol(&self) {
        let window = self.toplevel_uncommitted("rude", "Rude");
        let wm_base = self.state.wm_base.as_ref().unwrap();
        let positioner = wm_base.create_positioner(&self.handle(), ());
        window
            .xdg_surface
            .get_popup(None, &positioner, &self.handle(), ());
        self.flush();
    }

    /// Creates a toplevel without committing it yet.
    pub(crate) fn toplevel_uncommitted(&self, app_id: &str, title: &str) -> Toplevel {
        let surface = self.surface();
        let wm_base = self.state.wm_base.as_ref().unwrap();
        let xdg_surface = wm_base.get_xdg_surface(&surface, &self.handle(), ());
        let toplevel = xdg_surface.get_toplevel(&self.handle(), ());
        toplevel.set_app_id(app_id.to_owned());
        toplevel.set_title(title.to_owned());
        Toplevel {
            surface,
            xdg_surface,
            role: toplevel,
        }
    }

    /// Gives a surface content: a buffer of one solid colour.
    pub(crate) fn fill(&self, surface: &wl_surface::WlSurface, size: (i32, i32), color: u32) {
        surface.attach(Some(&self.buffer(size, color)), 0, 0);
        surface.damage_buffer(0, 0, size.0, size.1);
        surface.commit();
    }

    /// Fills `surface` again, its picture moved by `offset` from where the
    /// last one was, as a program moves the picture something dragged is
    /// shown by.
    pub(crate) fn fill_moved(
        &self,
        surface: &wl_surface::WlSurface,
        size: (i32, i32),
        color: u32,
        offset: (i32, i32),
    ) {
        surface.offset(offset.0, offset.1);
        self.fill(surface, size, color);
    }

    /// Asks for the session to be locked.
    pub(crate) fn lock(&self) -> ext_session_lock_v1::ExtSessionLockV1 {
        let lockers = self.state.lockers.as_ref().unwrap();
        lockers.lock(&self.handle(), ())
    }

    /// Makes a surface the one shown while the session is locked.
    pub(crate) fn lock_surface(
        &self,
        lock: &ext_session_lock_v1::ExtSessionLockV1,
    ) -> wl_surface::WlSurface {
        self.lock_surface_on(lock, 0)
    }

    /// Makes a surface the one shown on one output while the session is
    /// locked. Outputs are counted in the order they appeared.
    pub(crate) fn lock_surface_on(
        &self,
        lock: &ext_session_lock_v1::ExtSessionLockV1,
        output: usize,
    ) -> wl_surface::WlSurface {
        self.lock_surface_pair(lock, output).0
    }

    /// Like `lock_surface_on`, also returning the `ExtSessionLockSurfaceV1`
    /// role object for protocol-level tests.
    pub(crate) fn lock_surface_pair(
        &self,
        lock: &ext_session_lock_v1::ExtSessionLockV1,
        output: usize,
    ) -> (
        wl_surface::WlSurface,
        ext_session_lock_surface_v1::ExtSessionLockSurfaceV1,
    ) {
        let surface = self.surface();
        let role = self.lock_surface_from(lock, &surface, output);
        (surface, role)
    }

    /// Asks for `surface` to become a lock surface on `output`.
    pub(crate) fn lock_surface_from(
        &self,
        lock: &ext_session_lock_v1::ExtSessionLockV1,
        surface: &wl_surface::WlSurface,
        output: usize,
    ) -> ext_session_lock_surface_v1::ExtSessionLockSurfaceV1 {
        let output = &self.state.screens[output];
        lock.get_lock_surface(surface, output, &self.handle(), ())
    }

    /// Destroys the bound `ext_session_lock_manager_v1` global.
    pub(crate) fn let_go_of_session_lock_manager(&self) {
        self.state.lockers.as_ref().unwrap().destroy();
    }

    /// Asks to be told when the user has been away for `milliseconds`.
    pub(crate) fn watch_idle(
        &self,
        milliseconds: u32,
    ) -> ext_idle_notification_v1::ExtIdleNotificationV1 {
        let idlers = self.state.idlers.as_ref().unwrap();
        idlers.get_idle_notification(milliseconds, self.seat(), &self.handle(), ())
    }

    /// Lets go of what idle notifications are asked of, as a program done
    /// with them does; those it made go on.
    pub(crate) fn let_go_of_idle_notifier(&self) {
        self.state.idlers.as_ref().unwrap().destroy();
    }

    /// Asks to be told when the user has done nothing for `milliseconds`,
    /// whatever asks for the session not to go idle.
    pub(crate) fn watch_input_idle(
        &self,
        milliseconds: u32,
    ) -> ext_idle_notification_v1::ExtIdleNotificationV1 {
        let idlers = self.state.idlers.as_ref().unwrap();
        idlers.get_input_idle_notification(milliseconds, self.seat(), &self.handle(), ())
    }

    /// Asks for the session not to go idle while `surface` is shown.
    pub(crate) fn inhibit_idle(
        &self,
        surface: &wl_surface::WlSurface,
    ) -> zwp_idle_inhibitor_v1::ZwpIdleInhibitorV1 {
        let inhibitors = self.state.inhibitors.as_ref().unwrap();
        inhibitors.create_inhibitor(surface, &self.handle(), ())
    }

    /// Asks for every key while `surface` has the keyboard, those the
    /// desktop keeps for itself among them.
    pub(crate) fn ask_every_key(
        &self,
        surface: &wl_surface::WlSurface,
    ) -> shortcuts_inhibitor::ZwpKeyboardShortcutsInhibitorV1 {
        let shortcuts = self.state.shortcuts.as_ref().unwrap();
        shortcuts.inhibit_shortcuts(surface, self.seat(), &self.handle(), ())
    }

    /// Asks for the pointer to be drawn as `picture` while it is over this
    /// client, with `hotspot` the place in it that is the position, or to
    /// be hidden.
    pub(crate) fn set_cursor(&self, picture: Option<&wl_surface::WlSurface>, hotspot: (i32, i32)) {
        let pointer = self.state.pointer.as_ref().unwrap();
        pointer.set_cursor(self.state.entered, picture, hotspot.0, hotspot.1);
    }

    /// Asks for the pointer to be one of the named shapes while it is over
    /// this client.
    pub(crate) fn set_cursor_shape(&self, shape: wp_cursor_shape_device_v1::Shape) {
        let pointer = self.state.pointer.as_ref().unwrap();
        let shapes = self.state.shapes.as_ref().unwrap();
        let device = shapes.get_pointer(pointer, &self.handle(), ());
        device.set_shape(self.state.entered, shape);
    }

    /// Asks to be told how large the first output is in the space windows
    /// are laid out in.
    pub(crate) fn watch_screen_size(&self) -> zxdg_output_v1::ZxdgOutputV1 {
        let sizes = self.state.screen_sizes.as_ref().unwrap();
        sizes.get_xdg_output(&self.state.screens[0], &self.handle(), ())
    }

    /// Asks to be told the exact scale `surface` is shown at.
    pub(crate) fn watch_scale(&self, surface: &wl_surface::WlSurface) {
        let fractions = self.state.fractions.as_ref().unwrap();
        fractions.get_fractional_scale(surface, &self.handle(), ());
    }

    /// Fills `surface` with a buffer of `pixels`, to be shown at `size`:
    /// what an application does to draw sharply at a scale.
    pub(crate) fn fill_scaled(
        &self,
        surface: &wl_surface::WlSurface,
        pixels: (i32, i32),
        size: (i32, i32),
        color: u32,
    ) {
        let viewporter = self.state.viewporter.as_ref().unwrap();
        let viewport = viewporter.get_viewport(surface, &self.handle(), ());
        viewport.set_destination(size.0, size.1);
        self.fill(surface, pixels, color);
    }

    /// Fills `surface` with a buffer of `pixels`, cropped to `size` via
    /// `wp_viewport.set_source` without setting `destination`, returning the
    /// viewport so the caller can destroy it before creating another.
    pub(crate) fn fill_cropped(
        &self,
        surface: &wl_surface::WlSurface,
        pixels: (i32, i32),
        size: (i32, i32),
        color: u32,
    ) -> wp_viewport::WpViewport {
        let viewporter = self.state.viewporter.as_ref().unwrap();
        let viewport = viewporter.get_viewport(surface, &self.handle(), ());
        viewport.set_source(0.0, 0.0, f64::from(size.0), f64::from(size.1));
        self.fill(surface, pixels, color);
        viewport
    }

    /// Gives a surface content of one colour (`0xAARRGGBB`) by way of a
    /// buffer that is a single pixel of it, stretched to `size`: what a
    /// toolkit does for a plain background.
    pub(crate) fn fill_plain(&self, surface: &wl_surface::WlSurface, size: (i32, i32), color: u32) {
        let viewporter = self.state.viewporter.as_ref().unwrap();
        let viewport = viewporter.get_viewport(surface, &self.handle(), ());
        viewport.set_destination(size.0, size.1);
        // Each channel is given as a share of all thirty-two bits.
        let [alpha, red, green, blue] = color
            .to_be_bytes()
            .map(|byte| u32::from(byte) * 0x0101_0101);
        let pixels = self.state.single_pixels.as_ref().unwrap();
        let buffer = pixels.create_u32_rgba_buffer(red, green, blue, alpha, &self.handle(), ());
        surface.attach(Some(&buffer), 0, 0);
        surface.damage_buffer(0, 0, 1, 1);
        surface.commit();
    }

    /// Gives `window` an icon called `name`, or of `pixels` (a side and a
    /// colour), or both; or, with neither, takes back the one it had.
    pub(crate) fn set_icon(
        &self,
        window: &Toplevel,
        name: Option<&str>,
        pixels: Option<(i32, u32)>,
    ) {
        let icons = self.state.icons.as_ref().unwrap();
        let icon = icons.create_icon(&self.handle(), ());
        if let Some(name) = name {
            icon.set_name(name.to_owned());
        }
        if let Some((side, color)) = pixels {
            icon.add_buffer(&self.buffer((side, side), color), 1);
        }
        icons.set_icon(&window.role, Some(&icon));
        icon.destroy();
        window.surface.commit();
    }

    /// Shares `window` with other programs, by a handle it is told and keeps
    /// in [`ClientState::exported`]. It stays shared while what is returned
    /// is kept.
    pub(crate) fn export(&self, window: &Toplevel) -> zxdg_exported_v2::ZxdgExportedV2 {
        let exporter = self.state.exporter.as_ref().unwrap();
        exporter.export_toplevel(&window.surface, &self.handle(), ())
    }

    /// Asks for what is behind `surface` to be blurred, within `rects` of
    /// it, from its next commit.
    pub(crate) fn blur_behind(
        &self,
        surface: &wl_surface::WlSurface,
        rects: &[(i32, i32, i32, i32)],
    ) -> backdrop::ExtBackgroundEffectSurfaceV1 {
        let backdrops = self.state.backdrops.as_ref().unwrap();
        let effect = backdrops.get_background_effect(surface, &self.handle(), ());
        self.blur_within(&effect, rects);
        effect
    }

    /// Lets go of the protocol by which it asks for blur, which leaves what
    /// it asked for through it as it is.
    pub(crate) fn let_go_of_backdrops(&mut self) {
        let backdrops = self.state.backdrops.take().unwrap();
        backdrops.destroy();
    }

    /// Asks for what is behind a surface to be blurred within `rects` of
    /// it from its next commit, or nowhere if there are none: a region
    /// destroyed as soon as it is given, which the compositor copies.
    pub(crate) fn blur_within(
        &self,
        effect: &backdrop::ExtBackgroundEffectSurfaceV1,
        rects: &[(i32, i32, i32, i32)],
    ) {
        let compositor = self.state.compositor.as_ref().unwrap();
        let region = compositor.create_region(&self.handle(), ());
        for &(x, y, width, height) in rects {
            region.add(x, y, width, height);
        }
        effect.set_blur_region((!rects.is_empty()).then_some(&region));
        region.destroy();
    }

    /// Asks through KDE's protocol for what is behind `surface` to be
    /// blurred, within `rects` of it if any are given and over all of it if
    /// not, from its next commit.
    pub(crate) fn kde_blur(
        &self,
        surface: &wl_surface::WlSurface,
        rects: Option<&[(i32, i32, i32, i32)]>,
    ) -> kde_blur::OrgKdeKwinBlur {
        let blurs = self.state.kde_blurs.as_ref().unwrap();
        let blur = blurs.create(surface, &self.handle(), ());
        if let Some(rects) = rects {
            self.kde_blur_within(&blur, rects);
        }
        blur.commit();
        blur
    }

    /// Sets the region `blur` asks for, `rects`, which its next commit
    /// makes what it asks for: a region destroyed as soon as it is given,
    /// which the compositor copies.
    pub(crate) fn kde_blur_within(
        &self,
        blur: &kde_blur::OrgKdeKwinBlur,
        rects: &[(i32, i32, i32, i32)],
    ) {
        let compositor = self.state.compositor.as_ref().unwrap();
        let region = compositor.create_region(&self.handle(), ());
        for &(x, y, width, height) in rects {
            region.add(x, y, width, height);
        }
        blur.set_region(Some(&region));
        region.destroy();
    }

    /// Asks through KDE's protocol for nothing behind `surface` to be
    /// blurred, from its next commit.
    pub(crate) fn kde_unblur(&self, surface: &wl_surface::WlSurface) {
        self.state.kde_blurs.as_ref().unwrap().unset(surface);
    }

    /// A region of the client's of one rectangle, to hold the pointer in.
    pub(crate) fn region(
        &self,
        (x, y, width, height): (i32, i32, i32, i32),
    ) -> wl_region::WlRegion {
        let compositor = self.state.compositor.as_ref().unwrap();
        let region = compositor.create_region(&self.handle(), ());
        region.add(x, y, width, height);
        region
    }

    /// Asks for the pointer to be held in place while it is over `surface`,
    /// or over `region` of it, until what is returned is destroyed.
    pub(crate) fn lock_pointer(
        &self,
        surface: &wl_surface::WlSurface,
        region: Option<&wl_region::WlRegion>,
    ) -> zwp_locked_pointer_v1::ZwpLockedPointerV1 {
        let constraints = self.state.constraints.as_ref().unwrap();
        let pointer = self.state.pointer.as_ref().unwrap();
        let lifetime = zwp_pointer_constraints_v1::Lifetime::Persistent;
        constraints.lock_pointer(surface, pointer, region, lifetime, &self.handle(), ())
    }

    /// Asks for the pointer to be held in place while it is over `surface`,
    /// once only: let go of, it is not held again.
    pub(crate) fn lock_pointer_once(
        &self,
        surface: &wl_surface::WlSurface,
    ) -> zwp_locked_pointer_v1::ZwpLockedPointerV1 {
        let constraints = self.state.constraints.as_ref().unwrap();
        let pointer = self.state.pointer.as_ref().unwrap();
        let lifetime = zwp_pointer_constraints_v1::Lifetime::Oneshot;
        constraints.lock_pointer(surface, pointer, None, lifetime, &self.handle(), ())
    }

    /// Asks for the pointer to be kept within `surface`, or `region` of it,
    /// once it is over it, until what is returned is destroyed.
    pub(crate) fn confine_pointer(
        &self,
        surface: &wl_surface::WlSurface,
        region: Option<&wl_region::WlRegion>,
    ) -> zwp_confined_pointer_v1::ZwpConfinedPointerV1 {
        let constraints = self.state.constraints.as_ref().unwrap();
        let pointer = self.state.pointer.as_ref().unwrap();
        let lifetime = zwp_pointer_constraints_v1::Lifetime::Persistent;
        constraints.confine_pointer(surface, pointer, region, lifetime, &self.handle(), ())
    }

    /// Asks to be told of swipes, pinches and fingers held still on a
    /// touchpad.
    pub(crate) fn gestures(
        &self,
    ) -> (
        zwp_pointer_gesture_swipe_v1::ZwpPointerGestureSwipeV1,
        zwp_pointer_gesture_pinch_v1::ZwpPointerGesturePinchV1,
        zwp_pointer_gesture_hold_v1::ZwpPointerGestureHoldV1,
    ) {
        let gestures = self.state.gestures.as_ref().unwrap();
        let pointer = self.state.pointer.as_ref().unwrap();
        let handle = self.handle();
        (
            gestures.get_swipe_gesture(pointer, &handle, ()),
            gestures.get_pinch_gesture(pointer, &handle, ()),
            gestures.get_hold_gesture(pointer, &handle, ()),
        )
    }

    /// Asks to be told how far the pointer moves.
    pub(crate) fn relative_pointer(&self) -> zwp_relative_pointer_v1::ZwpRelativePointerV1 {
        let manager = self.state.relative.as_ref().unwrap();
        let pointer = self.state.pointer.as_ref().unwrap();
        manager.get_relative_pointer(pointer, &self.handle(), ())
    }

    /// Asks to be told when what `surface` commits next is shown.
    pub(crate) fn feedback(
        &self,
        surface: &wl_surface::WlSurface,
    ) -> wp_presentation_feedback::WpPresentationFeedback {
        let presentation = self.state.presentation.as_ref().unwrap();
        presentation.feedback(surface, &self.handle(), ())
    }

    /// Makes `child` belong to the window another program shared as
    /// `handle`, as a dialog of it.
    pub(crate) fn import_parent_of(
        &self,
        handle: &str,
        child: &Toplevel,
    ) -> zxdg_imported_v2::ZxdgImportedV2 {
        let importer = self.state.importer.as_ref().unwrap();
        let parent = importer.import_toplevel(handle.to_owned(), &self.handle(), ());
        parent.set_parent_of(&child.surface);
        parent
    }

    /// The protocol by which a program gives its windows icons, and a new
    /// icon of it, to be given what a test wants.
    pub(crate) fn icon(
        &self,
    ) -> (
        icon_manager::XdgToplevelIconManagerV1,
        toplevel_icon::XdgToplevelIconV1,
    ) {
        let icons = self.state.icons.clone().unwrap();
        let icon = icons.create_icon(&self.handle(), ());
        (icons, icon)
    }

    /// A buffer of one pixel, not in shared memory.
    pub(crate) fn single_pixel(&self) -> wl_buffer::WlBuffer {
        let pixels = self.state.single_pixels.as_ref().unwrap();
        pixels.create_u32_rgba_buffer(0, 0, 0, u32::MAX, &self.handle(), ())
    }

    /// Sends what has been asked, without waiting for an answer, which a
    /// client the compositor sends away does not get.
    pub(crate) fn flush(&self) {
        self.connection.flush().unwrap();
    }

    /// A buffer of `width` by `height` pixels of `color`, in shared memory.
    pub(crate) fn buffer(&self, (width, height): (i32, i32), color: u32) -> wl_buffer::WlBuffer {
        let pixels = usize::try_from(width * height).unwrap();
        let mut file = tempfile::tempfile().unwrap();
        file.write_all(&color.to_le_bytes().repeat(pixels)).unwrap();
        let shm = self.state.shm.as_ref().unwrap();
        let pool = shm.create_pool(file.as_fd(), width * height * 4, &self.handle(), ());
        pool.create_buffer(
            0,
            width,
            height,
            width * 4,
            wl_shm::Format::Argb8888,
            &self.handle(),
            (),
        )
    }

    /// A buffer of `size` holding `bytes`, made as the shell's programs
    /// make their pictures, by `omorfos_shell::pixels`.
    pub(crate) fn shell_pixels(
        &self,
        size: (u32, u32),
        bytes: &[u8],
    ) -> std::io::Result<wl_buffer::WlBuffer> {
        let shm = self.state.shm.as_ref().unwrap();
        omorfos_shell::pixels(shm, size, bytes, &self.handle())
    }

    /// Makes `surface` a part of `parent`, drawn with it, as a new part is.
    pub(crate) fn part_of(
        &self,
        surface: &wl_surface::WlSurface,
        parent: &wl_surface::WlSurface,
    ) -> wl_subsurface::WlSubsurface {
        let subcompositor = self.state.subcompositor.as_ref().unwrap();
        subcompositor.get_subsurface(surface, parent, &self.handle(), ())
    }

    /// Attaches a filled subsurface to `parent` at `position`.
    pub(crate) fn subsurface(
        &self,
        parent: &wl_surface::WlSurface,
        position: (i32, i32),
        size: (i32, i32),
        color: u32,
    ) -> wl_surface::WlSurface {
        let surface = self.surface();
        let subcompositor = self.state.subcompositor.as_ref().unwrap();
        let subsurface = subcompositor.get_subsurface(&surface, parent, &self.handle(), ());
        subsurface.set_position(position.0, position.1);
        subsurface.set_desync();
        self.fill(&surface, size, color);
        parent.commit();
        surface
    }

    /// Creates a popup on `parent` and makes its initial commit. Returns the
    /// popup and the positioner used, for repositioning later.
    pub(crate) fn popup(
        &self,
        parent: &Toplevel,
        position: (i32, i32),
        size: (i32, i32),
    ) -> (
        wl_surface::WlSurface,
        xdg_popup::XdgPopup,
        xdg_positioner::XdgPositioner,
    ) {
        let surface = self.surface();
        let (popup, positioner) = self.popup_on(&surface, parent, position, size);
        (surface, popup, positioner)
    }

    /// Creates a popup on `parent` in `surface`, which may have been one
    /// before, as a toolkit shows a menu again, and makes its initial
    /// commit. Returns the popup and the positioner used.
    pub(crate) fn popup_on(
        &self,
        surface: &wl_surface::WlSurface,
        parent: &Toplevel,
        position: (i32, i32),
        size: (i32, i32),
    ) -> (xdg_popup::XdgPopup, xdg_positioner::XdgPositioner) {
        let wm_base = self.state.wm_base.as_ref().unwrap();
        let positioner = wm_base.create_positioner(&self.handle(), ());
        positioner.set_size(size.0, size.1);
        positioner.set_anchor_rect(position.0, position.1, 1, 1);
        positioner.set_anchor(xdg_positioner::Anchor::TopLeft);
        positioner.set_gravity(xdg_positioner::Gravity::BottomRight);
        let xdg_surface = wm_base.get_xdg_surface(surface, &self.handle(), ());
        let popup =
            xdg_surface.get_popup(Some(&parent.xdg_surface), &positioner, &self.handle(), ());
        surface.commit();
        (popup, positioner)
    }

    /// Creates a popup of `parent`, the `xdg_surface` of a window or of
    /// another popup, as a submenu is of its menu, and makes its initial
    /// commit: its surface, its `xdg_surface` and the popup.
    pub(crate) fn popup_of(
        &self,
        parent: &xdg_surface::XdgSurface,
        position: (i32, i32),
        size: (i32, i32),
    ) -> (
        wl_surface::WlSurface,
        xdg_surface::XdgSurface,
        xdg_popup::XdgPopup,
    ) {
        let wm_base = self.state.wm_base.as_ref().unwrap();
        let positioner = wm_base.create_positioner(&self.handle(), ());
        positioner.set_size(size.0, size.1);
        positioner.set_anchor_rect(position.0, position.1, 1, 1);
        positioner.set_anchor(xdg_positioner::Anchor::TopLeft);
        positioner.set_gravity(xdg_positioner::Gravity::BottomRight);
        let surface = self.surface();
        let xdg_surface = wm_base.get_xdg_surface(&surface, &self.handle(), ());
        let popup = xdg_surface.get_popup(Some(parent), &positioner, &self.handle(), ());
        surface.commit();
        (surface, xdg_surface, popup)
    }

    /// Creates a popup on a layer-shell surface, such as a panel's menu,
    /// and makes its initial commit.
    pub(crate) fn layer_popup(
        &self,
        parent: &zwlr_layer_surface_v1::ZwlrLayerSurfaceV1,
        position: (i32, i32),
        size: (i32, i32),
    ) -> (wl_surface::WlSurface, xdg_popup::XdgPopup) {
        let kept = xdg_positioner::ConstraintAdjustment::None;
        self.layer_popup_kept(parent, (position, size), kept)
    }

    /// A popup of `parent` as [`Self::layer_popup`] makes one, which asks
    /// to be kept on the screen as `kept` says.
    pub(crate) fn layer_popup_kept(
        &self,
        parent: &zwlr_layer_surface_v1::ZwlrLayerSurfaceV1,
        (position, size): ((i32, i32), (i32, i32)),
        kept: xdg_positioner::ConstraintAdjustment,
    ) -> (wl_surface::WlSurface, xdg_popup::XdgPopup) {
        let wm_base = self.state.wm_base.as_ref().unwrap();
        let positioner = wm_base.create_positioner(&self.handle(), ());
        positioner.set_size(size.0, size.1);
        positioner.set_anchor_rect(position.0, position.1, 1, 1);
        positioner.set_anchor(xdg_positioner::Anchor::TopLeft);
        positioner.set_gravity(xdg_positioner::Gravity::BottomRight);
        positioner.set_constraint_adjustment(kept);
        let surface = self.surface();
        let xdg_surface = wm_base.get_xdg_surface(&surface, &self.handle(), ());
        let popup = xdg_surface.get_popup(None, &positioner, &self.handle(), ());
        parent.get_popup(&popup);
        surface.commit();
        (surface, popup)
    }

    /// Makes `text` the primary selection, as selecting it with the mouse
    /// does.
    pub(crate) fn select(
        &mut self,
        text: &str,
    ) -> wayland_protocols::wp::primary_selection::zv1::client::zwp_primary_selection_source_v1::ZwpPrimarySelectionSourceV1{
        text.clone_into(&mut self.state.selected);
        let source = self
            .state
            .primaries
            .as_ref()
            .unwrap()
            .create_source(&self.handle(), ());
        source.offer(TEXT.to_owned());
        self.state
            .primary_device
            .as_ref()
            .unwrap()
            .set_selection(Some(&source), self.state.serial);
        source
    }

    /// Asks for the primary selection, as a middle click does. Returns
    /// where it will arrive, or `None` if nothing is selected.
    pub(crate) fn paste_selection(&self) -> Option<std::io::PipeReader> {
        let offer = self.state.primary.as_ref()?;
        let (reader, writer) = std::io::pipe().unwrap();
        offer.receive(TEXT.to_owned(), writer.as_fd());
        Some(reader)
    }

    /// Asks for an activation token: the right to hand focus to a window.
    /// `from_input` ties it to the last thing the user did in this client.
    /// The token arrives in [`ClientState::token`]; what asked for it is
    /// returned, to be let go of.
    pub(crate) fn request_token(
        &self,
        from_input: bool,
    ) -> xdg_activation_token_v1::XdgActivationTokenV1 {
        let activation = self.state.activation.as_ref().unwrap();
        let token = activation.get_activation_token(&self.handle(), ());
        if from_input {
            token.set_serial(self.state.serial, self.seat());
        }
        token.commit();
        token
    }

    /// Asks for `surface`'s window to be focused, presenting `token`.
    pub(crate) fn activate(&self, token: &str, surface: &wl_surface::WlSurface) {
        self.state
            .activation
            .as_ref()
            .unwrap()
            .activate(token.to_owned(), surface);
    }

    /// Puts `text` on the clipboard, as an application does on Ctrl+C.
    pub(crate) fn copy(&mut self, text: &str) {
        self.copy_as(text, &[TEXT]);
    }

    /// Puts `text` on the clipboard, offered in each of `formats`, and
    /// gives what offers it, of which more may be offered yet.
    pub(crate) fn copy_as(&mut self, text: &str, formats: &[&str]) -> wl_data_source::WlDataSource {
        text.clone_into(&mut self.state.copied);
        self.state.replaced = false;
        let source = self
            .state
            .clipboards
            .as_ref()
            .unwrap()
            .create_data_source(&self.handle(), ());
        for format in formats {
            source.offer((*format).to_owned());
        }
        self.state
            .data_device
            .as_ref()
            .unwrap()
            .set_selection(Some(&source), self.state.serial);
        source
    }

    /// Whether whatever asked for what was copied while this client was
    /// holding on has closed its end of every pipe it gave.
    pub(crate) fn asked_has_gone(&self) -> bool {
        use rustix::event::{PollFd, PollFlags, poll};
        self.state.held.iter().all(|fd| {
            let mut waiting = [PollFd::new(fd, PollFlags::OUT)];
            let ready = poll(&mut waiting, None);
            ready.is_ok() && waiting[0].revents().contains(PollFlags::ERR)
        })
    }

    /// Hands over what was copied to whatever asked for it while this
    /// client was holding on, and holds on no longer.
    pub(crate) fn hand_over(&mut self) {
        self.state.holding = false;
        for fd in self.state.held.drain(..) {
            // What asked may have given up and closed its end, as the
            // keeper does once its time is up.
            let _ = std::fs::File::from(fd).write_all(self.state.copied.as_bytes());
        }
    }

    /// Asks for the clipboard's text, as an application does on Ctrl+V.
    /// Returns where it will arrive, or `None` if the clipboard is empty.
    pub(crate) fn paste(&self) -> Option<std::io::PipeReader> {
        let offer = self.state.selection.as_ref()?;
        let (reader, writer) = std::io::pipe().unwrap();
        offer.receive(TEXT.to_owned(), writer.as_fd());
        Some(reader)
    }

    /// Starts dragging `text` from `surface`, as an application does when
    /// the pointer is pressed on something and moved: with the serial of
    /// that press, and to be copied or moved where it is let go, as is
    /// asked there; shown by `icon`, if there is one, under the pointer.
    pub(crate) fn drag(
        &mut self,
        surface: &wl_surface::WlSurface,
        icon: Option<&wl_surface::WlSurface>,
        text: &str,
    ) {
        text.clone_into(&mut self.state.copied);
        let clipboards = self.state.clipboards.as_ref().unwrap();
        let source = clipboards.create_data_source(&self.handle(), ());
        source.offer(TEXT.to_owned());
        let actions = wl_data_device_manager::DndAction::Copy;
        source.set_actions(actions | wl_data_device_manager::DndAction::Move);
        let device = self.state.data_device.as_ref().unwrap();
        device.start_drag(Some(&source), surface, icon, self.state.pressed);
    }

    /// Takes what is being dragged over it, as text, to copy it, or to
    /// move it if `moving`.
    pub(crate) fn accept_drag(&self, moving: bool) {
        let (offer, serial) = self.state.dragged.as_ref().unwrap();
        offer.accept(*serial, Some(TEXT.to_owned()));
        let action = if moving {
            wl_data_device_manager::DndAction::Move
        } else {
            wl_data_device_manager::DndAction::Copy
        };
        offer.set_actions(action, action);
    }

    /// Asks for what was dropped on it, as text. Returns where it will
    /// arrive.
    pub(crate) fn take_drop(&self) -> std::io::PipeReader {
        let (offer, _) = self.state.dragged.as_ref().unwrap();
        let (reader, writer) = std::io::pipe().unwrap();
        offer.receive(TEXT.to_owned(), writer.as_fd());
        reader
    }

    /// Says it has what was dropped on it, which ends the drag.
    pub(crate) fn finish_drop(&self) {
        let (offer, _) = self.state.dragged.as_ref().unwrap();
        offer.finish();
    }

    /// Asks for what is on the clipboard in one of the formats it is
    /// offered in. Returns where it will arrive, or `None` if the
    /// clipboard is empty.
    pub(crate) fn paste_as(&self, format: &str) -> Option<std::io::PipeReader> {
        let offer = self.state.selection.as_ref()?;
        let (reader, writer) = std::io::pipe().unwrap();
        offer.receive(format.to_owned(), writer.as_fd());
        Some(reader)
    }

    /// Limits where a surface accepts the pointer to one rectangle.
    pub(crate) fn input_region(
        &self,
        surface: &wl_surface::WlSurface,
        (x, y, width, height): (i32, i32, i32, i32),
    ) {
        let region = self
            .state
            .compositor
            .as_ref()
            .unwrap()
            .create_region(&self.handle(), ());
        region.add(x, y, width, height);
        surface.set_input_region(Some(&region));
        surface.commit();
    }

    /// Says that `area` of `surface` is opaque, that nothing under it shows.
    pub(crate) fn opaque_region(
        &self,
        surface: &wl_surface::WlSurface,
        (x, y, width, height): (i32, i32, i32, i32),
    ) {
        let region = self
            .state
            .compositor
            .as_ref()
            .unwrap()
            .create_region(&self.handle(), ());
        region.add(x, y, width, height);
        surface.set_opaque_region(Some(&region));
    }

    /// Asks to be told when the next frame has been shown.
    pub(crate) fn request_frame(&self, surface: &wl_surface::WlSurface) {
        surface.frame(&self.handle(), Frame);
        surface.commit();
    }

    /// The seat, for requests that take one.
    pub(crate) fn seat(&self) -> &wl_seat::WlSeat {
        self.state.seat.as_ref().unwrap()
    }

    /// A text field, as a program has one for each place text is typed.
    pub(crate) fn text_input(&self) -> text_input::ZwpTextInputV3 {
        let manager = self.state.text_inputs.as_ref().unwrap();
        manager.get_text_input(self.seat(), &self.handle(), ())
    }

    /// Asks to be the input method.
    pub(crate) fn input_method(&self) -> input_method::ZwpInputMethodV2 {
        let manager = self.state.input_methods.as_ref().unwrap();
        manager.get_input_method(self.seat(), &self.handle(), ())
    }

    /// Lets go of what input methods are asked for by, as a program that
    /// will not be one does.
    pub(crate) fn let_go_of_input_methods(&mut self) {
        let manager = self.state.input_methods.take().unwrap();
        manager.destroy();
    }

    /// Puts `text` in the field being typed into, as an input method does
    /// once the user has chosen what they meant.
    pub(crate) fn type_text(&self, typing: &input_method::ZwpInputMethodV2, text: &str) {
        typing.commit_string(text.to_owned());
        typing.commit(self.state.typing_done);
    }

    /// Shows `text` in the field as it is being typed, not yet chosen.
    pub(crate) fn type_preedit(&self, typing: &input_method::ZwpInputMethodV2, text: &str) {
        let end = i32::try_from(text.len()).unwrap();
        typing.set_preedit_string(text.to_owned(), end, end);
        typing.commit(self.state.typing_done);
    }

    /// Takes every key while a field is being typed into.
    pub(crate) fn grab_keyboard(
        &self,
        typing: &input_method::ZwpInputMethodV2,
    ) -> keyboard_grab::ZwpInputMethodKeyboardGrabV2 {
        typing.grab_keyboard(&self.handle(), ())
    }

    /// A surface shown beside the text being typed, as the characters an
    /// input method could mean are.
    pub(crate) fn input_popup(
        &self,
        typing: &input_method::ZwpInputMethodV2,
    ) -> wl_surface::WlSurface {
        let surface = self.surface();
        let _: input_popup::ZwpInputPopupSurfaceV2 =
            typing.get_input_popup_surface(&surface, &self.handle(), ());
        surface
    }

    /// A keyboard of this client's own, with the keymap a US keyboard has,
    /// as an input method passes on keys through.
    pub(crate) fn virtual_keyboard(&self) -> virtual_keyboard::ZwpVirtualKeyboardV1 {
        use smithay::input::keyboard::xkb;
        let manager = self.state.virtual_keyboards.as_ref().unwrap();
        let keyboard = manager.create_virtual_keyboard(self.seat(), &self.handle(), ());
        let context = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
        let keymap = xkb::Keymap::new_from_names(&context, "", "", "us", "", None, 0).unwrap();
        let mut text = keymap
            .get_as_string(xkb::KEYMAP_FORMAT_TEXT_V1)
            .into_bytes();
        text.push(0);
        let mut file = tempfile::tempfile().unwrap();
        file.write_all(&text).unwrap();
        let size = u32::try_from(text.len()).unwrap();
        keyboard.keymap(1, file.as_fd(), size);
        keyboard
    }
}

/// A window as a taskbar sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Task {
    handle: listed_handle::ExtForeignToplevelHandleV1,
    pub(crate) app_id: String,
    pub(crate) title: String,
    pub(crate) closed: bool,
}

/// The format the test client copies and pastes.
pub(crate) const TEXT: &str = "text/plain;charset=utf-8";

/// How a layer-shell surface asks to be placed.
pub(crate) struct LayerShape {
    pub(crate) layer: zwlr_layer_shell_v1::Layer,
    pub(crate) anchor: zwlr_layer_surface_v1::Anchor,
    pub(crate) size: (u32, u32),
    pub(crate) exclusive_zone: i32,
    pub(crate) keyboard: zwlr_layer_surface_v1::KeyboardInteractivity,
}

/// Marks a `wl_callback` as a frame callback rather than a sync.
struct Frame;

impl Dispatch<wl_registry::WlRegistry, ()> for ClientState {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        (): &(),
        _: &Connection,
        handle: &QueueHandle<Self>,
    ) {
        let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
        else {
            // Only outputs are taken away.
            state.outputs_left.push(Left::Gone);
            return;
        };
        state.offered.push(interface.clone());
        state.versions.push(version);
        match interface.as_str() {
            "ext_output_image_capture_source_manager_v1" => {
                state.capture_sources = Some(registry.bind(name, version, handle, ()));
            }
            "ext_foreign_toplevel_image_capture_source_manager_v1" => {
                state.window_sources = Some(registry.bind(name, version, handle, ()));
            }
            "zxdg_exporter_v2" => state.exporter = Some(registry.bind(name, version, handle, ())),
            "zxdg_importer_v2" => state.importer = Some(registry.bind(name, version, handle, ())),
            "ext_image_copy_capture_manager_v1" => {
                state.capturers = Some(registry.bind(name, version, handle, ()));
            }
            "wp_security_context_manager_v1" => {
                state.sandboxes = Some(registry.bind(name, version, handle, ()));
            }
            "wl_compositor" => state.compositor = Some(registry.bind(name, version, handle, ())),
            "wl_subcompositor" => {
                state.subcompositor = Some(registry.bind(name, version, handle, ()));
            }
            "wl_shm" => state.shm = Some(registry.bind(name, version, handle, ())),
            "xdg_wm_base" => state.wm_base = Some(registry.bind(name, version, handle, ())),
            "ext_foreign_toplevel_list_v1" => {
                let _: toplevel_list::ExtForeignToplevelListV1 =
                    registry.bind(name, version, handle, ());
            }
            "zwp_primary_selection_device_manager_v1" => {
                state.primaries = Some(registry.bind(name, version, handle, ()));
            }
            "xdg_activation_v1" => {
                state.activation = Some(registry.bind(name, version, handle, ()));
            }
            "wl_data_device_manager" => {
                state.clipboards = Some(registry.bind(name, version.min(3), handle, ()));
            }
            "zwlr_layer_shell_v1" => {
                state.layer_shell = Some(registry.bind(name, version.min(4), handle, ()));
            }
            "zxdg_decoration_manager_v1" => {
                state.decorations = Some(registry.bind(name, version, handle, ()));
            }
            "wp_fractional_scale_manager_v1" => {
                state.fractions = Some(registry.bind(name, version, handle, ()));
            }
            "wp_viewporter" => state.viewporter = Some(registry.bind(name, version, handle, ())),
            "zwp_linux_dmabuf_v1" => {
                state.gpu_buffers = Some(registry.bind(name, version.min(4), handle, ()));
            }
            "wp_single_pixel_buffer_manager_v1" => {
                state.single_pixels = Some(registry.bind(name, version, handle, ()));
            }
            "wp_cursor_shape_manager_v1" => {
                state.shapes = Some(registry.bind(name, version, handle, ()));
            }
            "wl_seat" => state.seat = Some(registry.bind(name, version, handle, ())),
            "xdg_toplevel_icon_manager_v1" => {
                state.icons = Some(registry.bind(name, version, handle, ()));
            }
            "zxdg_output_manager_v1" => {
                state.screen_sizes = Some(registry.bind(name, version, handle, ()));
            }
            "wl_output" => {
                state.screens.push(registry.bind(name, version, handle, ()));
                state.outputs += 1;
                state.output_names.push(name);
            }
            "ext_session_lock_manager_v1" => {
                state.lockers = Some(registry.bind(name, version, handle, ()));
            }
            "zwp_text_input_manager_v3" => {
                state.text_inputs = Some(registry.bind(name, version, handle, ()));
            }
            "zwp_input_method_manager_v2" => {
                state.input_methods = Some(registry.bind(name, version, handle, ()));
            }
            "zwp_virtual_keyboard_manager_v1" => {
                state.virtual_keyboards = Some(registry.bind(name, version, handle, ()));
            }
            "ext_idle_notifier_v1" => {
                state.idlers = Some(registry.bind(name, version, handle, ()));
            }
            "zwp_idle_inhibit_manager_v1" => {
                state.inhibitors = Some(registry.bind(name, version, handle, ()));
            }
            "zwp_keyboard_shortcuts_inhibit_manager_v1" => {
                state.shortcuts = Some(registry.bind(name, version, handle, ()));
            }
            interface => state.bind_pointing(registry, interface, (name, version), handle),
        }
    }
}

impl Dispatch<capture_session::ExtImageCopyCaptureSessionV1, ()> for ClientState {
    fn event(
        state: &mut Self,
        _: &capture_session::ExtImageCopyCaptureSessionV1,
        event: capture_session::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use capture_session::Event as Told;
        state.events.push(match event {
            Told::BufferSize { width, height } => Event::CaptureSize(width, height),
            Told::ShmFormat { format } => Event::CaptureFormat(format.into_result().unwrap()),
            Told::Done => Event::CaptureKnown,
            Told::Stopped => Event::CaptureStopped,
            Told::DmabufDevice { device } => {
                let device = u64::from_ne_bytes(device.try_into().unwrap());
                Event::CaptureCard(device)
            }
            Told::DmabufFormat { format, modifiers } => {
                let layouts = modifiers.as_chunks::<8>().0.iter();
                let layouts = layouts.map(|layout| u64::from_ne_bytes(*layout)).collect();
                Event::CaptureCardFormat(format, layouts)
            }
            other => unreachable!("{other:?}"),
        });
    }
}

impl Dispatch<capture_frame::ExtImageCopyCaptureFrameV1, ()> for ClientState {
    fn event(
        state: &mut Self,
        _: &capture_frame::ExtImageCopyCaptureFrameV1,
        event: capture_frame::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use capture_frame::Event as Told;
        match event {
            Told::Damage {
                x,
                y,
                width,
                height,
            } => state.events.push(Event::ShotDamage(x, y, width, height)),
            Told::Ready => state.events.push(Event::ShotReady),
            Told::Failed { reason } => {
                let reason = reason.into_result().unwrap();
                state.events.push(Event::ShotFailed(reason));
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_callback::WlCallback, ()> for ClientState {
    fn event(
        state: &mut Self,
        _: &wl_callback::WlCallback,
        _: wl_callback::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        state.synced = true;
    }
}

impl Dispatch<wl_callback::WlCallback, Frame> for ClientState {
    fn event(
        state: &mut Self,
        _: &wl_callback::WlCallback,
        _: wl_callback::Event,
        _: &Frame,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        state.events.push(Event::FrameDone);
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for ClientState {
    fn event(
        state: &mut Self,
        seat: &wl_seat::WlSeat,
        event: wl_seat::Event,
        (): &(),
        _: &Connection,
        handle: &QueueHandle<Self>,
    ) {
        if let wl_seat::Event::Capabilities { .. } = event {
            state
                .keyboard
                .get_or_insert_with(|| seat.get_keyboard(handle, ()));
            let clipboards = state.clipboards.as_ref().unwrap();
            state
                .data_device
                .get_or_insert_with(|| clipboards.get_data_device(seat, handle, ()));
            let primaries = state.primaries.as_ref().unwrap();
            state
                .primary_device
                .get_or_insert_with(|| primaries.get_device(seat, handle, ()));
            state
                .pointer
                .get_or_insert_with(|| seat.get_pointer(handle, ()));
        }
    }
}

impl ClientState {
    /// Binds the globals about the pointer and how what is drawn is shown,
    /// what is behind it blurred among them, if `interface` is one of them.
    fn bind_pointing(
        &mut self,
        registry: &wl_registry::WlRegistry,
        interface: &str,
        (name, version): (u32, u32),
        handle: &QueueHandle<Self>,
    ) {
        match interface {
            "zwp_pointer_constraints_v1" => {
                self.constraints = Some(registry.bind(name, version, handle, ()));
            }
            "zwp_pointer_gestures_v1" => {
                self.gestures = Some(registry.bind(name, version, handle, ()));
            }
            "zwp_relative_pointer_manager_v1" => {
                self.relative = Some(registry.bind(name, version, handle, ()));
            }
            "wp_presentation" => {
                self.presentation = Some(registry.bind(name, version, handle, ()));
            }
            "ext_background_effect_manager_v1" => {
                self.backdrops = Some(registry.bind(name, version, handle, ()));
            }
            "org_kde_kwin_blur_manager" => {
                self.kde_blurs = Some(registry.bind(name, version, handle, ()));
            }
            _ => {}
        }
    }
}

impl Dispatch<xdg_wm_base::XdgWmBase, ()> for ClientState {
    fn event(
        _: &mut Self,
        wm_base: &xdg_wm_base::XdgWmBase,
        event: xdg_wm_base::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_wm_base::Event::Ping { serial } = event {
            wm_base.pong(serial);
        }
    }
}

impl Dispatch<xdg_surface::XdgSurface, ()> for ClientState {
    fn event(
        _: &mut Self,
        surface: &xdg_surface::XdgSurface,
        event: xdg_surface::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_surface::Event::Configure { serial } = event {
            surface.ack_configure(serial);
        }
    }
}

impl Dispatch<xdg_toplevel::XdgToplevel, ()> for ClientState {
    fn event(
        state: &mut Self,
        _: &xdg_toplevel::XdgToplevel,
        event: xdg_toplevel::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            xdg_toplevel::Event::Configure {
                width,
                height,
                states,
            } => {
                let states = states
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|raw| u32::from_ne_bytes(*raw))
                    .filter_map(|raw| xdg_toplevel::State::try_from(raw).ok())
                    .collect();
                state.events.push(Event::Configure {
                    size: (width, height),
                    states,
                });
            }
            xdg_toplevel::Event::Close => state.events.push(Event::Close),
            _ => {}
        }
    }
}

impl Dispatch<zxdg_toplevel_decoration_v1::ZxdgToplevelDecorationV1, ()> for ClientState {
    fn event(
        state: &mut Self,
        _: &zxdg_toplevel_decoration_v1::ZxdgToplevelDecorationV1,
        event: zxdg_toplevel_decoration_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let zxdg_toplevel_decoration_v1::Event::Configure { mode } = event {
            let server_side = mode == WEnum::Value(zxdg_toplevel_decoration_v1::Mode::ServerSide);
            state.events.push(Event::Decoration { server_side });
        }
    }
}

impl Dispatch<zwlr_layer_surface_v1::ZwlrLayerSurfaceV1, ()> for ClientState {
    fn event(
        state: &mut Self,
        surface: &zwlr_layer_surface_v1::ZwlrLayerSurfaceV1,
        event: zwlr_layer_surface_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            zwlr_layer_surface_v1::Event::Configure {
                serial,
                width,
                height,
            } => {
                surface.ack_configure(serial);
                state.events.push(Event::LayerConfigure {
                    size: (width, height),
                });
            }
            zwlr_layer_surface_v1::Event::Closed => state.events.push(Event::LayerClosed),
            _ => {}
        }
    }
}

impl Dispatch<wl_data_device::WlDataDevice, ()> for ClientState {
    fn event(
        state: &mut Self,
        _: &wl_data_device::WlDataDevice,
        event: wl_data_device::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_data_device::Event::DataOffer { .. } => state.formats.clear(),
            wl_data_device::Event::Selection { id } => state.selection = id,
            wl_data_device::Event::Enter { serial, id, .. } => {
                state.dragged = id.map(|offer| (offer, serial));
                state.events.push(Event::DragEntered);
            }
            wl_data_device::Event::Leave => state.events.push(Event::DragLeft),
            wl_data_device::Event::Drop => state.events.push(Event::Dropped),
            _ => {}
        }
    }

    wayland_client::event_created_child!(ClientState, wl_data_device::WlDataDevice, [
        wl_data_device::EVT_DATA_OFFER_OPCODE => (wl_data_offer::WlDataOffer, ()),
    ]);
}

impl Dispatch<wl_data_offer::WlDataOffer, ()> for ClientState {
    fn event(
        state: &mut Self,
        _: &wl_data_offer::WlDataOffer,
        event: wl_data_offer::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_data_offer::Event::Offer { mime_type } = event {
            state.formats.push(mime_type);
        }
    }
}

impl Dispatch<wl_data_source::WlDataSource, ()> for ClientState {
    fn event(
        state: &mut Self,
        _: &wl_data_source::WlDataSource,
        event: wl_data_source::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_data_source::Event::Send { fd, mime_type }
                if state.holding || state.withheld.contains(&mime_type) =>
            {
                state.asked += 1;
                state.held.push(fd);
            }
            wl_data_source::Event::Send { fd, .. } => {
                state.asked += 1;
                // Hand over what was copied and close the pipe by dropping
                // it.
                std::fs::File::from(fd)
                    .write_all(state.copied.as_bytes())
                    .unwrap();
            }
            wl_data_source::Event::Cancelled => {
                state.replaced = true;
                state.events.push(Event::SourceCancelled);
            }
            wl_data_source::Event::DndDropPerformed => state.events.push(Event::DropPerformed),
            wl_data_source::Event::DndFinished => state.events.push(Event::DragFinished),
            wl_data_source::Event::Action {
                dnd_action: WEnum::Value(action),
            } => {
                let moves = action == wl_data_device_manager::DndAction::Move;
                state.events.push(Event::DragMoves(moves));
            }
            _ => {}
        }
    }
}

impl Dispatch<primary_device::ZwpPrimarySelectionDeviceV1, ()> for ClientState {
    fn event(
        state: &mut Self,
        _: &primary_device::ZwpPrimarySelectionDeviceV1,
        event: primary_device::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let primary_device::Event::Selection { id } = event {
            state.primary = id;
        }
    }

    wayland_client::event_created_child!(ClientState, primary_device::ZwpPrimarySelectionDeviceV1, [
        primary_device::EVT_DATA_OFFER_OPCODE => (primary_offer::ZwpPrimarySelectionOfferV1, ()),
    ]);
}

impl Dispatch<primary_source::ZwpPrimarySelectionSourceV1, ()> for ClientState {
    fn event(
        state: &mut Self,
        _: &primary_source::ZwpPrimarySelectionSourceV1,
        event: primary_source::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let primary_source::Event::Send { fd, .. } = event {
            std::fs::File::from(fd)
                .write_all(state.selected.as_bytes())
                .unwrap();
        }
    }
}

impl Dispatch<toplevel_list::ExtForeignToplevelListV1, ()> for ClientState {
    fn event(
        state: &mut Self,
        _: &toplevel_list::ExtForeignToplevelListV1,
        event: toplevel_list::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let toplevel_list::Event::Toplevel { toplevel } = event {
            state.taskbar.push(Task {
                handle: toplevel,
                app_id: String::new(),
                title: String::new(),
                closed: false,
            });
        }
    }

    wayland_client::event_created_child!(ClientState, toplevel_list::ExtForeignToplevelListV1, [
        toplevel_list::EVT_TOPLEVEL_OPCODE => (listed_handle::ExtForeignToplevelHandleV1, ()),
    ]);
}

impl Dispatch<listed_handle::ExtForeignToplevelHandleV1, ()> for ClientState {
    fn event(
        state: &mut Self,
        handle: &listed_handle::ExtForeignToplevelHandleV1,
        event: listed_handle::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let task = state
            .taskbar
            .iter_mut()
            .find(|task| task.handle == *handle)
            .unwrap();
        match event {
            listed_handle::Event::Title { title } => task.title = title,
            listed_handle::Event::AppId { app_id } => task.app_id = app_id,
            listed_handle::Event::Closed => task.closed = true,
            _ => {}
        }
    }
}

impl Dispatch<xdg_activation_token_v1::XdgActivationTokenV1, ()> for ClientState {
    fn event(
        state: &mut Self,
        _: &xdg_activation_token_v1::XdgActivationTokenV1,
        event: xdg_activation_token_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_activation_token_v1::Event::Done { token } = event {
            state.token = Some(token);
        }
    }
}

impl Dispatch<xdg_popup::XdgPopup, ()> for ClientState {
    fn event(
        state: &mut Self,
        _: &xdg_popup::XdgPopup,
        event: xdg_popup::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            xdg_popup::Event::Configure {
                x,
                y,
                width,
                height,
            } => {
                state.events.push(Event::PopupConfigure {
                    position: (x, y),
                    size: (width, height),
                });
            }
            xdg_popup::Event::Repositioned { token } => {
                state.events.push(Event::PopupRepositioned(token));
            }
            xdg_popup::Event::PopupDone => state.events.push(Event::PopupDone),
            _ => {}
        }
    }
}

impl Dispatch<wl_pointer::WlPointer, ()> for ClientState {
    fn event(
        state: &mut Self,
        _: &wl_pointer::WlPointer,
        event: wl_pointer::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_pointer::Event::Enter {
                serial,
                surface_x,
                surface_y,
                ..
            } => {
                state.serial = serial;
                state.entered = serial;
                state.events.push(Event::PointerEnter {
                    x: surface_x,
                    y: surface_y,
                });
            }
            wl_pointer::Event::Leave { .. } => state.events.push(Event::PointerLeave),
            wl_pointer::Event::Motion {
                surface_x,
                surface_y,
                ..
            } => {
                state.events.push(Event::PointerMotion {
                    x: surface_x,
                    y: surface_y,
                });
            }
            wl_pointer::Event::Button {
                serial,
                button,
                state: button_state,
                ..
            } => {
                state.serial = serial;
                let pressed = button_state == WEnum::Value(wl_pointer::ButtonState::Pressed);
                if pressed {
                    state.pressed = serial;
                }
                state.events.push(Event::PointerButton { button, pressed });
            }
            wl_pointer::Event::Axis { axis, value, .. } => {
                let vertical = axis == WEnum::Value(wl_pointer::Axis::VerticalScroll);
                state.events.push(Event::PointerScroll { vertical, value });
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_keyboard::WlKeyboard, ()> for ClientState {
    fn event(
        state: &mut Self,
        _: &wl_keyboard::WlKeyboard,
        event: wl_keyboard::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_keyboard::Event::Enter { serial, keys, .. } => {
                state.serial = serial;
                let held = keys
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|key| u32::from_ne_bytes(*key))
                    .collect();
                state.held_on_enter.push(held);
                state.events.push(Event::KeyboardEnter);
            }
            wl_keyboard::Event::Leave { .. } => state.events.push(Event::KeyboardLeave),
            wl_keyboard::Event::Key {
                serial,
                key,
                state: key_state,
                ..
            } => {
                state.serial = serial;
                let pressed = key_state == WEnum::Value(wl_keyboard::KeyState::Pressed);
                state.events.push(Event::Key { code: key, pressed });
                state.chords.push((key, pressed, state.depressed));
            }
            wl_keyboard::Event::Modifiers {
                group,
                mods_depressed,
                ..
            } => {
                state.layout = group;
                state.depressed = mods_depressed;
            }
            _ => {}
        }
    }
}

delegate_noop!(ClientState: wl_compositor::WlCompositor);
delegate_noop!(ClientState: toplevel_icon::XdgToplevelIconV1);
impl Dispatch<icon_manager::XdgToplevelIconManagerV1, ()> for ClientState {
    fn event(
        state: &mut Self,
        _: &icon_manager::XdgToplevelIconManagerV1,
        event: icon_manager::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let icon_manager::Event::IconSize { size } = event {
            state.icon_sizes.push(size);
        }
    }
}
delegate_noop!(ClientState: capture_sources::ExtOutputImageCaptureSourceManagerV1);
delegate_noop!(ClientState: capture_source::ExtImageCaptureSourceV1);
delegate_noop!(ClientState: window_sources::ExtForeignToplevelImageCaptureSourceManagerV1);
delegate_noop!(ClientState: capture_manager::ExtImageCopyCaptureManagerV1);
impl Dispatch<capture_cursor::ExtImageCopyCaptureCursorSessionV1, ()> for ClientState {
    fn event(
        state: &mut Self,
        _: &capture_cursor::ExtImageCopyCaptureCursorSessionV1,
        event: capture_cursor::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use capture_cursor::Event as Told;
        state.events.push(match event {
            Told::Enter => Event::PointerEntered,
            Told::Leave => Event::PointerLeft,
            Told::Position { x, y } => Event::PointerAt(x, y),
            Told::Hotspot { x, y } => Event::PointerTip(x, y),
            other => unreachable!("{other:?}"),
        });
    }
}
delegate_noop!(ClientState: wp_security_context_manager_v1::WpSecurityContextManagerV1);
delegate_noop!(ClientState: wp_security_context_v1::WpSecurityContextV1);
delegate_noop!(ClientState: wl_subcompositor::WlSubcompositor);
delegate_noop!(ClientState: wl_subsurface::WlSubsurface);
delegate_noop!(ClientState: wl_shm_pool::WlShmPool);
delegate_noop!(ClientState: wl_region::WlRegion);
delegate_noop!(ClientState: xdg_positioner::XdgPositioner);
delegate_noop!(ClientState: primary_manager::ZwpPrimarySelectionDeviceManagerV1);
delegate_noop!(ClientState: ignore primary_offer::ZwpPrimarySelectionOfferV1);
delegate_noop!(ClientState: xdg_activation_v1::XdgActivationV1);
delegate_noop!(ClientState: wl_data_device_manager::WlDataDeviceManager);
delegate_noop!(ClientState: zwlr_layer_shell_v1::ZwlrLayerShellV1);
delegate_noop!(ClientState: zxdg_decoration_manager_v1::ZxdgDecorationManagerV1);
delegate_noop!(ClientState: ignore wl_shm::WlShm);
delegate_noop!(ClientState: zxdg_exporter_v2::ZxdgExporterV2);
delegate_noop!(ClientState: zxdg_importer_v2::ZxdgImporterV2);

delegate_noop!(ClientState: zwp_pointer_constraints_v1::ZwpPointerConstraintsV1);
delegate_noop!(ClientState: zwp_relative_pointer_manager_v1::ZwpRelativePointerManagerV1);
delegate_noop!(ClientState: zwp_pointer_gestures_v1::ZwpPointerGesturesV1);

impl Dispatch<zwp_pointer_gesture_swipe_v1::ZwpPointerGestureSwipeV1, ()> for ClientState {
    fn event(
        state: &mut Self,
        _: &zwp_pointer_gesture_swipe_v1::ZwpPointerGestureSwipeV1,
        event: zwp_pointer_gesture_swipe_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use omorfos::Gesture;
        use zwp_pointer_gesture_swipe_v1::Event as Swipe;
        let told = match event {
            Swipe::Begin { fingers, .. } => Gesture::SwipeBegin { fingers },
            Swipe::Update { dx, dy, .. } => Gesture::SwipeUpdate { dx, dy },
            Swipe::End { cancelled, .. } => Gesture::SwipeEnd {
                cancelled: cancelled != 0,
            },
            _ => return,
        };
        state.events.push(Event::Gesture(told));
    }
}

impl Dispatch<zwp_pointer_gesture_pinch_v1::ZwpPointerGesturePinchV1, ()> for ClientState {
    fn event(
        state: &mut Self,
        _: &zwp_pointer_gesture_pinch_v1::ZwpPointerGesturePinchV1,
        event: zwp_pointer_gesture_pinch_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use omorfos::Gesture;
        use zwp_pointer_gesture_pinch_v1::Event as Pinch;
        let told = match event {
            Pinch::Begin { fingers, .. } => Gesture::PinchBegin { fingers },
            Pinch::Update {
                dx,
                dy,
                scale,
                rotation,
                ..
            } => Gesture::PinchUpdate {
                dx,
                dy,
                scale,
                rotation,
            },
            Pinch::End { cancelled, .. } => Gesture::PinchEnd {
                cancelled: cancelled != 0,
            },
            _ => return,
        };
        state.events.push(Event::Gesture(told));
    }
}

impl Dispatch<zwp_pointer_gesture_hold_v1::ZwpPointerGestureHoldV1, ()> for ClientState {
    fn event(
        state: &mut Self,
        _: &zwp_pointer_gesture_hold_v1::ZwpPointerGestureHoldV1,
        event: zwp_pointer_gesture_hold_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use omorfos::Gesture;
        use zwp_pointer_gesture_hold_v1::Event as Hold;
        let told = match event {
            Hold::Begin { fingers, .. } => Gesture::HoldBegin { fingers },
            Hold::End { cancelled, .. } => Gesture::HoldEnd {
                cancelled: cancelled != 0,
            },
            _ => return,
        };
        state.events.push(Event::Gesture(told));
    }
}

impl Dispatch<zwp_relative_pointer_v1::ZwpRelativePointerV1, ()> for ClientState {
    fn event(
        state: &mut Self,
        _: &zwp_relative_pointer_v1::ZwpRelativePointerV1,
        event: zwp_relative_pointer_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let zwp_relative_pointer_v1::Event::RelativeMotion {
            utime_hi,
            utime_lo,
            dx,
            dy,
            dx_unaccel,
            dy_unaccel,
        } = event
        {
            state.events.push(Event::RelativeMotion {
                by: (dx, dy),
                raw: (dx_unaccel, dy_unaccel),
                utime: u64::from(utime_hi) << 32 | u64::from(utime_lo),
            });
        }
    }
}

impl Dispatch<zwp_locked_pointer_v1::ZwpLockedPointerV1, ()> for ClientState {
    fn event(
        state: &mut Self,
        _: &zwp_locked_pointer_v1::ZwpLockedPointerV1,
        event: zwp_locked_pointer_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            zwp_locked_pointer_v1::Event::Locked => state.events.push(Event::PointerLocked),
            zwp_locked_pointer_v1::Event::Unlocked => state.events.push(Event::PointerUnlocked),
            _ => {}
        }
    }
}

impl Dispatch<zwp_confined_pointer_v1::ZwpConfinedPointerV1, ()> for ClientState {
    fn event(
        state: &mut Self,
        _: &zwp_confined_pointer_v1::ZwpConfinedPointerV1,
        event: zwp_confined_pointer_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let told = match event {
            zwp_confined_pointer_v1::Event::Confined => Event::PointerConfined,
            zwp_confined_pointer_v1::Event::Unconfined => Event::PointerUnconfined,
            _ => return,
        };
        state.events.push(told);
    }
}

impl Dispatch<wp_presentation::WpPresentation, ()> for ClientState {
    fn event(
        state: &mut Self,
        _: &wp_presentation::WpPresentation,
        event: wp_presentation::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wp_presentation::Event::ClockId { clk_id } = event {
            state.clock = Some(clk_id);
        }
    }
}

impl Dispatch<wp_presentation_feedback::WpPresentationFeedback, ()> for ClientState {
    fn event(
        state: &mut Self,
        _: &wp_presentation_feedback::WpPresentationFeedback,
        event: wp_presentation_feedback::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let told = match event {
            wp_presentation_feedback::Event::Presented {
                tv_sec_hi,
                tv_sec_lo,
                tv_nsec,
                refresh,
                seq_hi,
                seq_lo,
                flags,
            } => Event::Presented {
                at: Duration::new(u64::from(tv_sec_hi) << 32 | u64::from(tv_sec_lo), tv_nsec),
                refresh: Duration::from_nanos(u64::from(refresh)),
                sequence: u64::from(seq_hi) << 32 | u64::from(seq_lo),
                kind: flags.into_result().unwrap(),
            },
            wp_presentation_feedback::Event::Discarded => Event::Discarded,
            _ => return,
        };
        state.events.push(told);
    }
}

impl Dispatch<zxdg_exported_v2::ZxdgExportedV2, ()> for ClientState {
    fn event(
        state: &mut Self,
        _: &zxdg_exported_v2::ZxdgExportedV2,
        event: zxdg_exported_v2::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let zxdg_exported_v2::Event::Handle { handle } = event {
            state.exported = Some(handle);
        }
    }
}
impl Dispatch<zxdg_imported_v2::ZxdgImportedV2, ()> for ClientState {
    fn event(
        state: &mut Self,
        _: &zxdg_imported_v2::ZxdgImportedV2,
        event: zxdg_imported_v2::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if matches!(event, zxdg_imported_v2::Event::Destroyed) {
            state.events.push(Event::ImportGone);
        }
    }
}
delegate_noop!(ClientState: ignore wl_buffer::WlBuffer);
delegate_noop!(ClientState: wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1);
delegate_noop!(ClientState: wp_viewporter::WpViewporter);
delegate_noop!(ClientState: wp_single_pixel_buffer_manager_v1::WpSinglePixelBufferManagerV1);
delegate_noop!(ClientState: ignore zwp_linux_dmabuf_v1::ZwpLinuxDmabufV1);

impl Dispatch<zwp_linux_buffer_params_v1::ZwpLinuxBufferParamsV1, ()> for ClientState {
    fn event(
        state: &mut Self,
        _: &zwp_linux_buffer_params_v1::ZwpLinuxBufferParamsV1,
        event: zwp_linux_buffer_params_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if matches!(event, zwp_linux_buffer_params_v1::Event::Failed) {
            state.events.push(Event::GpuBufferFailed);
        }
    }
}
impl Dispatch<zwp_linux_dmabuf_feedback_v1::ZwpLinuxDmabufFeedbackV1, ()> for ClientState {
    fn event(
        state: &mut Self,
        _: &zwp_linux_dmabuf_feedback_v1::ZwpLinuxDmabufFeedbackV1,
        event: zwp_linux_dmabuf_feedback_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if matches!(event, zwp_linux_dmabuf_feedback_v1::Event::Done) {
            state.events.push(Event::FedBack);
        }
    }
}
delegate_noop!(ClientState: ext_session_lock_manager_v1::ExtSessionLockManagerV1);
delegate_noop!(ClientState: ext_idle_notifier_v1::ExtIdleNotifierV1);
delegate_noop!(ClientState: zwp_idle_inhibit_manager_v1::ZwpIdleInhibitManagerV1);
delegate_noop!(ClientState: zwp_idle_inhibitor_v1::ZwpIdleInhibitorV1);
delegate_noop!(ClientState: shortcuts_manager::ZwpKeyboardShortcutsInhibitManagerV1);

impl Dispatch<shortcuts_inhibitor::ZwpKeyboardShortcutsInhibitorV1, ()> for ClientState {
    fn event(
        state: &mut Self,
        _: &shortcuts_inhibitor::ZwpKeyboardShortcutsInhibitorV1,
        event: shortcuts_inhibitor::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let active = matches!(event, shortcuts_inhibitor::Event::Active);
        state.events.push(Event::EveryKey(active));
    }
}

impl Dispatch<ext_session_lock_v1::ExtSessionLockV1, ()> for ClientState {
    fn event(
        state: &mut Self,
        _: &ext_session_lock_v1::ExtSessionLockV1,
        event: ext_session_lock_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            ext_session_lock_v1::Event::Locked => state.events.push(Event::Locked),
            ext_session_lock_v1::Event::Finished => state.events.push(Event::LockRefused),
            _ => {}
        }
    }
}

impl Dispatch<ext_session_lock_surface_v1::ExtSessionLockSurfaceV1, ()> for ClientState {
    fn event(
        state: &mut Self,
        surface: &ext_session_lock_surface_v1::ExtSessionLockSurfaceV1,
        event: ext_session_lock_surface_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let ext_session_lock_surface_v1::Event::Configure {
            serial,
            width,
            height,
        } = event
        {
            if let Some(serials) = &mut state.unacked_lock_serials {
                serials.push(serial);
            } else {
                surface.ack_configure(serial);
            }
            state.events.push(Event::LockSize(width, height));
        }
    }
}

impl Dispatch<ext_idle_notification_v1::ExtIdleNotificationV1, ()> for ClientState {
    fn event(
        state: &mut Self,
        _: &ext_idle_notification_v1::ExtIdleNotificationV1,
        event: ext_idle_notification_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            ext_idle_notification_v1::Event::Idled => state.events.push(Event::Idle),
            ext_idle_notification_v1::Event::Resumed => state.events.push(Event::Back),
            _ => {}
        }
    }
}

impl Dispatch<backdrops::ExtBackgroundEffectManagerV1, ()> for ClientState {
    fn event(
        state: &mut Self,
        _: &backdrops::ExtBackgroundEffectManagerV1,
        event: backdrops::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let backdrops::Event::Capabilities { flags } = event {
            state.backdrop_capabilities.push(flags.into());
        }
    }
}

delegate_noop!(ClientState: backdrop::ExtBackgroundEffectSurfaceV1);
delegate_noop!(ClientState: kde_blurs::OrgKdeKwinBlurManager);
delegate_noop!(ClientState: kde_blur::OrgKdeKwinBlur);
delegate_noop!(ClientState: wp_cursor_shape_manager_v1::WpCursorShapeManagerV1);
delegate_noop!(ClientState: wp_cursor_shape_device_v1::WpCursorShapeDeviceV1);
delegate_noop!(ClientState: wp_viewport::WpViewport);

impl Dispatch<wl_surface::WlSurface, ()> for ClientState {
    fn event(
        state: &mut Self,
        _: &wl_surface::WlSurface,
        event: wl_surface::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_surface::Event::Enter { .. } => state.told.entered += 1,
            wl_surface::Event::Leave { .. } => state.outputs_left.push(Left::Surface),
            wl_surface::Event::PreferredBufferScale { factor } => {
                state.told.buffer_scale = Some(factor);
            }
            _ => {}
        }
    }
}

impl Dispatch<wp_fractional_scale_v1::WpFractionalScaleV1, ()> for ClientState {
    fn event(
        state: &mut Self,
        _: &wp_fractional_scale_v1::WpFractionalScaleV1,
        event: wp_fractional_scale_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wp_fractional_scale_v1::Event::PreferredScale { scale } = event {
            state.told.scale = Some(scale);
        }
    }
}
impl Dispatch<wl_output::WlOutput, ()> for ClientState {
    fn event(
        state: &mut Self,
        _: &wl_output::WlOutput,
        event: wl_output::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_output::Event::Mode {
            width,
            height,
            refresh,
            ..
        } = event
        {
            state.modes.push((width, height, refresh));
        }
    }
}
delegate_noop!(ClientState: zxdg_output_manager_v1::ZxdgOutputManagerV1);

impl Dispatch<zxdg_output_v1::ZxdgOutputV1, ()> for ClientState {
    fn event(
        state: &mut Self,
        _: &zxdg_output_v1::ZxdgOutputV1,
        event: zxdg_output_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let zxdg_output_v1::Event::LogicalSize { width, height } = event {
            state.events.push(Event::ScreenSize(width, height));
        }
    }
}

/// A theme with a rule after it that has every element change colour, and
/// come onto the screen, at once, what is behind one over the screen
/// among them. A theme that says how long some element takes outranks it
/// for that element, naming its type where this names none.
///
/// A theme that is broken is not read at all, and the built-in one, which
/// takes its time, is used: a test of that lets time pass.
fn still(theme: &str) -> String {
    format!("{theme}\n*, *::backdrop {{ transition: none; }}\n")
}

/// Writes `script` to `path` as a program that may be run.
///
/// A program cannot be run while a file of it is open for writing, and a
/// test starting a program meanwhile holds a copy of every descriptor of
/// this process for a while: written here, it may then fail to start with
/// "Text file busy". So it is written by a process of its own, whose
/// descriptors nothing else has.
pub(crate) fn runnable(path: &Path, script: &str) {
    let mut writer = std::process::Command::new("sh")
        .args(["-c", "cat > \"$1\" && chmod 755 \"$1\"", "sh"])
        .arg(path)
        .stdin(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    writer
        .stdin
        .take()
        .unwrap()
        .write_all(script.as_bytes())
        .unwrap();
    assert!(writer.wait().unwrap().success());
}

/// Whether a colour on the screen is about half way from red to blue, as
/// something changing from the one to the other is in the middle of it.
pub(crate) fn half_way(color: u32) -> bool {
    let [_, red, _, blue] = color.to_be_bytes();
    (100..160).contains(&red) && (100..160).contains(&blue)
}

/// Whether a colour on the screen is somewhere between two others, and
/// neither of them, as something half there is over what is behind it.
pub(crate) fn between(color: u32, one: u32, other: u32) -> bool {
    let channels = color.to_be_bytes().into_iter();
    let ends = one.to_be_bytes().into_iter().zip(other.to_be_bytes());
    let within = channels
        .zip(ends)
        .all(|(channel, (one, other))| (one.min(other)..=one.max(other)).contains(&channel));
    within && color != one && color != other
}

/// The longest a test reads what is written to a pipe for, in real time.
const READ_FOR: Duration = Duration::from_secs(30);

/// Reads what is written to `pipe` until every writer has closed it, as
/// `read_to_end` does, for as long as [`READ_FOR`] at most. What writes to
/// it is often the compositor or a program this very thread steps, and a
/// read waiting on one that never closes it would wait for good, holding
/// the whole run up without a word of which test it was in. It fails the
/// test instead, at the caller's line.
#[track_caller]
pub(crate) fn read_all(mut pipe: impl std::io::Read + Send + 'static) -> Vec<u8> {
    let (read, got) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = read.send(pipe.read_to_end(&mut bytes).map(|_| bytes));
    });
    let Ok(read) = got.recv_timeout(READ_FOR) else {
        unreachable!("what was written to the pipe never ended");
    };
    read.unwrap()
}

/// Reads what is written to `pipe`, as [`read_all`] does, as text.
#[track_caller]
pub(crate) fn read_text(pipe: impl std::io::Read + Send + 'static) -> String {
    String::from_utf8(read_all(pipe)).unwrap()
}

/// Multiplier for real-time test waits, read from `OMORFOS_TEST_TIME_SCALE`
/// (default `1`), so heavy stress or sanitizer runs can give outside programs
/// more wall-clock room without altering normal gate bounds (#312).
pub(crate) fn time_scale() -> usize {
    std::env::var("OMORFOS_TEST_TIME_SCALE")
        .ok()
        .and_then(|value| value.parse::<usize>().ok())
        .map_or(1, |scale| scale.clamp(1, 100))
}

/// Scales a real-time wait `base` by [`time_scale`].
pub(crate) fn patience(base: Duration) -> Duration {
    let scale = u32::try_from(time_scale()).unwrap_or(u32::MAX);
    base.saturating_mul(scale)
}

/// Lets the compositor carry on until something is so, without time
/// passing for it: for what the clock goes by, as how often an X server
/// may be started again does, or what changes over time and is to be seen
/// from its start.
#[track_caller]
pub(crate) fn wait(session: &mut Session, so: impl Fn(&Session) -> bool) {
    let turns = 20_000usize.saturating_mul(time_scale());
    for _ in 0..turns {
        session.step();
        if so(session) {
            return;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    let problems = session.compositor().problems();
    unreachable!("what was waited for never came about: {problems:?}");
}

/// The first render node, except on vgem, which makes pictures only
/// on its primary node. Find the primary of that same device (#371).
fn default_card() -> PathBuf {
    use smithay::backend::drm::{DrmNode, NodeType};

    let render = PathBuf::from("/dev/dri/renderD128");
    let device = Path::new("/sys/class/drm/renderD128/device");
    if device.try_exists().unwrap() && device.canonicalize().unwrap().ends_with("vgem") {
        let node = DrmNode::from_path(&render).unwrap();
        return node
            .dev_path_with_type(NodeType::Primary)
            .unwrap_or_else(|| unreachable!("vgem has no primary node for {}", render.display()));
    }
    render
}

/// The graphics card to try the tests that need one with, and its device
/// number. `OMORFOS_TEST_CARD` overrides [`default_card`]. Those tests are ignored
/// unless asked for, as CI, which has no card, does not ask; one asked for
/// where this user may use no card fails, rather than passing without
/// having tried anything.
pub(crate) fn graphics_card() -> (std::fs::File, u64) {
    let named = std::env::var_os("OMORFOS_TEST_CARD");
    let path = named.map_or_else(default_card, PathBuf::from);
    let path = path.as_path();
    let refused = |error: std::io::Error| {
        format!(
            "no graphics card this user may use at {}: {error}",
            path.display()
        )
    };
    let file = std::fs::File::options()
        .read(true)
        .write(true)
        .open(path)
        .map_err(refused)
        .unwrap();
    let number = file.metadata().map_err(refused).unwrap().rdev();
    (file, number)
}

delegate_noop!(ClientState: text_input_manager::ZwpTextInputManagerV3);
delegate_noop!(ClientState: input_method_manager::ZwpInputMethodManagerV2);
delegate_noop!(ClientState: virtual_keyboard_manager::ZwpVirtualKeyboardManagerV1);
delegate_noop!(ClientState: virtual_keyboard::ZwpVirtualKeyboardV1);

impl Dispatch<text_input::ZwpTextInputV3, ()> for ClientState {
    fn event(
        state: &mut Self,
        _: &text_input::ZwpTextInputV3,
        event: text_input::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let heard = match event {
            text_input::Event::Enter { .. } => Event::TextEnter,
            text_input::Event::Leave { .. } => Event::TextLeave,
            text_input::Event::CommitString { text } => {
                Event::TextCommitted(text.unwrap_or_default())
            }
            text_input::Event::PreeditString { text, .. } => {
                Event::TextPreedit(text.unwrap_or_default())
            }
            text_input::Event::Done { serial } => Event::TextDone(serial),
            _ => return,
        };
        state.events.push(heard);
    }
}

impl Dispatch<input_method::ZwpInputMethodV2, ()> for ClientState {
    fn event(
        state: &mut Self,
        _: &input_method::ZwpInputMethodV2,
        event: input_method::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let heard = match event {
            input_method::Event::Activate => Event::TypingOn,
            input_method::Event::Deactivate => Event::TypingOff,
            input_method::Event::Done => {
                state.typing_done += 1;
                Event::TypingDone
            }
            input_method::Event::Unavailable => Event::TypingRefused,
            _ => return,
        };
        state.events.push(heard);
    }
}

impl Dispatch<input_popup::ZwpInputPopupSurfaceV2, ()> for ClientState {
    fn event(
        state: &mut Self,
        _: &input_popup::ZwpInputPopupSurfaceV2,
        event: input_popup::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let input_popup::Event::TextInputRectangle {
            x,
            y,
            width,
            height,
        } = event
        {
            state.events.push(Event::PopupText(x, y, width, height));
        }
    }
}

impl Dispatch<keyboard_grab::ZwpInputMethodKeyboardGrabV2, ()> for ClientState {
    fn event(
        state: &mut Self,
        _: &keyboard_grab::ZwpInputMethodKeyboardGrabV2,
        event: keyboard_grab::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let keyboard_grab::Event::Key {
            key,
            state: key_state,
            ..
        } = event
        {
            let pressed = key_state == WEnum::Value(wl_keyboard::KeyState::Pressed);
            state.events.push(Event::GrabbedKey { code: key, pressed });
        }
    }
}

/// Whether `file` is mapped shared into this process's memory: the
/// compositor runs in it, so whether the compositor has it mapped.
pub(crate) fn mapped(file: &std::fs::File) -> bool {
    let inode = file.metadata().unwrap().ino().to_string();
    let maps = std::fs::read_to_string("/proc/self/maps").unwrap();
    maps.lines().any(|line| {
        let fields: Vec<_> = line.split_ascii_whitespace().collect();
        fields.get(1).is_some_and(|mode| mode.ends_with('s')) && fields.get(4) == Some(&&*inode)
    })
}

/// How many descriptors this process has open on `file`: the compositor
/// runs in it, so those it has are counted.
pub(crate) fn open_on(file: &std::fs::File) -> usize {
    let file = file.metadata().unwrap();
    let of = |meta: std::fs::Metadata| meta.dev() == file.dev() && meta.ino() == file.ino();
    let fds = std::fs::read_dir("/proc/self/fd").unwrap();
    fds.filter(|fd| std::fs::metadata(fd.as_ref().unwrap().path()).is_ok_and(of))
        .count()
}

/// Set in a test run by itself as a process of its own, by [`starved`].
const STARVED: &str = "OMORFOS_TEST_STARVED";

/// Whether the test `name` is to go on, as a process of its own with few
/// descriptors: in the test binary, as every test runs, it runs itself so,
/// sees that pass, and says it is not to go on; in that process it lowers
/// the limit on descriptors, which is the process's, and says to go on.
pub(crate) fn starved(name: &str) -> bool {
    use rustix::process::{Resource, getrlimit, setrlimit};
    if std::env::var_os(STARVED).is_none() {
        let ran = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", name, "--nocapture"])
            .env(STARVED, "1")
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&ran.stdout);
        let err = String::from_utf8_lossy(&ran.stderr);
        assert!(ran.status.success(), "{said}{err}");
        assert!(said.contains("1 passed"), "{said}");
        return false;
    }
    let mut limit = getrlimit(Resource::Nofile);
    limit.current = Some(256);
    setrlimit(Resource::Nofile, limit).unwrap();
    true
}

/// Takes every descriptor the process may have but `left`, as a program
/// can make the compositor take them, until what is returned is dropped.
pub(crate) fn take_descriptors(left: usize) -> Vec<std::fs::File> {
    let mut taken = Vec::new();
    while let Ok(file) = std::fs::File::open("/dev/null") {
        taken.push(file);
    }
    taken.truncate(taken.len().saturating_sub(left));
    taken
}

/// How many turns the session takes in `time`, each waiting for as long as
/// is left of it, or for something to happen: a few, once a moment, for a
/// session that waits; hundreds for one that spins on something always
/// ready.
pub(crate) fn turns_within(session: &mut Session, time: Duration) -> usize {
    let until = Instant::now() + time;
    let mut turns = 0;
    while let Some(left) = until.checked_duration_since(Instant::now()) {
        let now = session.now;
        session.inner().dispatch(Some(left), now).unwrap();
        turns += 1;
    }
    turns
}
