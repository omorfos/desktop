//! Pure window-management domain model for the omorfos compositor.
//!
//! This crate performs no I/O and depends on no windowing library. Everything
//! in it is deterministic, so it can be tested exhaustively without a display.
//!
//! - [`Desktop`] is the state of the session: windows, tab groups, workspaces,
//!   stacking and focus. Adapters call its methods as things happen and read
//!   back what to show.
//! - [`Decoration`] lays out a frame's titlebar, tabs and borders.
//! - [`KeyChains`] recognises key bindings, including multi-key chains.
//! - [`Menu`] lays out pop-up menus and reacts to the pointer and to keys.
//! - [`Rule`] and [`Pattern`] describe per-application rules.
//! - [`place`] decides where a new window goes.
//! - [`Switcher`] and [`Used`] are the switcher on `Alt+Tab` and the order
//!   of use it goes by.

mod credits;
mod decoration;
mod desktop;
pub mod geometry;
mod identity;
mod keys;
mod menu;
mod names;
mod overview;
mod placement;
mod rules;
mod sign;
mod switcher;
mod system;

pub use credits::{Credit, Credits, credits};
pub use decoration::{Button, CORNER, Decoration, Edges, GRIP, Metrics, Part, Side, resize};
pub use desktop::{
    Arrangement, Desk, Desktop, Frame, Half, Home, Kept, Line, Listed, Offer, Opening, Order,
    Place, Screen, Settings, Showing, Standing, States, Tab, Tile, Window, WindowId, WorkspaceId,
};
pub use identity::Identity;
pub use keys::{KeyChains, KeyOutcome};
pub use menu::{Item, Keycap, Mark, Menu, MenuKey, MenuMetrics, MenuOutcome, Panel};
pub use overview::{OverviewLayout, OverviewMetrics, overview};
pub use placement::{CASCADE_STEP, Placement, place};
pub use rules::{Effects, Pattern, Private, Rule, resolve};
pub use sign::Sign;
pub use switcher::{QueueMetrics, Switcher, SwitcherItem, SwitcherLayout, SwitcherMetrics, Used};
pub use system::{Card, Disk, Monitor, Said, System, Thing};
