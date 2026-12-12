//! Drawing for the omorfos compositor and its shell components.
//!
//! The compositor paints its titlebars and menus, and each shell component
//! paints itself. They share how: a [`Canvas`] described in units of
//! layout and drawn at a [`Scale`], with [`Text`] set in the fonts the
//! system has. Sharing it is what makes a panel look as if it belongs to
//! the window frames beside it.

pub mod answering;
pub mod blink;
mod blur;
mod button;
mod canvas;
pub mod closing;
pub mod field;
mod glide;
pub mod key;
pub mod legend;
mod motion;
pub mod pressing;
pub mod question;
mod scale;
pub mod scrolling;
mod shadow;
pub mod sign;
mod tooltip;

pub use answering::{Answering, Held};
pub use blink::{Blink, Moment};
pub use blur::Blur;
pub use button::{button, button_look, button_size, button_tall};
pub use canvas::{Area, Canvas, Image, Text, inset};
pub use field::{Edit, Field};
pub use glide::Glide;
pub use motion::{Motion, Seen};
pub use pressing::Pressing;
pub use scale::Scale;
pub use shadow::{Cut, Piece, Shade, falls};
pub use tooltip::{row as tooltip_row, tooltip};
