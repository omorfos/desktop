//! Configuration for the omorfos compositor.
//!
//! Configuration lives in a directory of optional YAML files, one per
//! concern (see [`FILES`]). This crate turns that directory into a validated
//! [`Config`] value and keeps it current:
//!
//! - [`Config::load`] reads and validates every file, reporting problems as
//!   [`Diagnostic`]s that carry the file, line and column.
//! - [`Store`] holds the configuration in effect. A file that fails to load
//!   keeps its previous value, so a typo never breaks a running session.
//! - [`Watcher`] and [`Debouncer`] tell the caller when to reload.
//!
//! Every value in a [`Config`] is valid by construction: validation happens
//! while deserializing, so nothing downstream needs to re-check it.

mod action;
mod alarm;
mod bounded;
mod color;
#[cfg(feature = "schema")]
pub mod completion;
mod config;
mod css;
mod daylight;
mod debounce;
mod diagnostic;
pub mod edit;
mod general;
mod gradient;
mod kept;
mod keys;
#[cfg(feature = "schema")]
pub mod manual;
mod matching;
pub mod matter;
mod menu;
mod night;
mod paths;
mod rules;
#[cfg(feature = "schema")]
pub mod schema;
mod scheme;
mod screens;
mod store;
mod style;
mod theme;
mod transition;
mod value;
mod wallpaper;
mod watcher;

pub use action::{
    Action, Along, Application, Command, Half, MAX_WORKSPACES, Role, Started, WorkspaceNumber,
};
pub use alarm::{Alarm, SLEPT, SleepWatch, monotonic_ms};
pub use bounded::Bounded;
pub use color::Color;
pub use config::{Config, FILES, MAX_FILE_SIZE};
pub use daylight::{Coordinates, Day, Location};
pub use debounce::Debouncer;
pub use diagnostic::{Diagnostic, Position, Severity};
pub use general::{
    Acceleration, Align, Appearance, ButtonSide, Clipboard, Cursor, Focus, FocusModel, Forgotten,
    General, Icons, Idle, Kept, KeyNames, Keyboard, Launcher, Lock, Locker, Mode, ModeOrder, Mouse,
    NamedOutput, Notifications, OfferedMode, Offset, Output, OutputScale, Outputs, Panel, Place,
    Placement, Portals, Rotation, ScreenMode, Screenshots, Speed, Switcher, SwitcherStyle,
    Touchpad, Update, Workspaces, X11Scaling, Xwayland,
};
pub use gradient::{Direction, Gradient, Run, Stop};
pub use kept::{KeptScale, KeptScreens, KeptWay, Stands};
pub use keys::{Binding, KeyChain, KeyChord, Keys, Modifiers};
pub use menu::{Menu, MenuItem};
pub use night::{DAYLIGHT, NightLight, between, ramps, tint};
pub use paths::{cache_dir, config_dir, kept_dir, typed_path};
pub use rules::{Match, Private, Rule, Rules};
pub use scheme::{Accent, Scheme, SchemeChoice};
pub use screens::{Facts, NamedScreens, Said, ScreenMatch};
pub use store::{STEP, Store, TURNING};
pub use style::{Edges, Line, Node, Part, Presence, Shadow, Slot, Spelling, State, States, Style};
pub use theme::{Font, STILL, Theme, ThemeError};
pub use transition::{Easing, Transition};
pub use wallpaper::{
    Fit, Order, Picture, PicturePlace, ScreenWallpaper, Screens, Shown, Wallpaper,
};
pub use watcher::{Following, UNWATCHED, Watcher};
