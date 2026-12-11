//! The omorfos Wayland compositor.
//!
//! This crate is the adapter layer: it connects Smithay (Wayland protocols,
//! input, rendering) to the pure window-management model in `omorfos-core`,
//! configured by `omorfos-config`. Policy lives in those crates; code here
//! translates between them and the outside world.
//!
//! [`Compositor`] is the whole compositor except for where pixels go and
//! where input comes from. A [`Session`] pairs it with the event loop and
//! the Wayland display, and keeps it up to date as clients talk to it. A
//! backend adds its input to that loop as [`Input`] values and draws each
//! turn with [`Compositor::render`].

mod aside;
mod asked;
mod backdrops;
pub mod backend;
pub mod bridge;
mod capture;
mod card;
pub mod cli;
mod compositor;
mod corners;
mod cursor;
mod fading;
mod fingers;
mod fitted;
mod frames;
mod gestures;
mod ghost;
mod glass;
mod gpu;
mod handlers;
mod hold;
mod holding;
mod icons;
mod input;
mod ipc;
mod kde_blur;
mod kept;
mod keyed;
mod leaving;
mod lock;
mod night;
mod outputs;
mod overview;
mod paint;
mod palette;
mod pictures;
mod presentation;
mod problems;
mod recording;
mod restarts;
mod reveal;
mod roles;
mod scaling;
mod sealed;
mod seat;
mod sent;
mod session;
mod shader;
mod shadows;
mod slide;
mod standing;
mod surfaces;
mod switcher;
mod system;
mod tiles;
mod tips;
mod typing;
mod versions;
mod welcome;
mod withheld;
mod x11;

pub use compositor::{ClientState, Compositor, DESKTOP_NAME, Drawn};
pub use cursor::Themes;
pub use glass::{Frosting, Software};
pub use handlers::Offer;
pub use input::{Gesture, Input};
pub use omorfos_ui::Scale;
pub use overview::Overviewed;
pub use presentation::Feedback;
pub use roles::Roles;
pub use seat::{HeldSeat, Refused};
pub use session::{Handed, Session};
pub use shader::{Gles, Shader};
pub use x11::Focus;
