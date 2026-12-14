//! End-to-end tests: a real Wayland client talks to the compositor over a
//! socket, and the compositor draws with the software renderer.
//!
//! Everything runs on one thread. The tests step the client and the
//! compositor by hand, so each exchange is deterministic.
#![expect(
    clippy::disallowed_methods,
    reason = "a test ends with its threads, and one that cannot be started fails it"
)]

mod about;
mod actions;
mod activation;
mod app_window;
mod ask;
mod backdrops;
mod capture;
mod client_reads;
mod clipboard;
mod common;
mod config;
mod corners;
mod cursors;
mod decorations;
mod display_key;
mod drag_and_drop;
mod dragging;
mod executable;
mod fading;
mod gestures;
mod glass;
mod gpu;
mod hold;
mod holding;
mod idle;
mod input;
mod ipc;
mod kde_blur;
mod keeper;
mod launcher;
mod layers;
mod leaving;
mod lock;
mod lock_screen;
mod login;
mod menu;
mod mirroring;
mod night;
mod notice;
mod notifications;
mod opening;
mod outputs;
mod overview;
mod palette;
mod panel;
mod popups;
mod portal;
mod presentation;
mod protocols;
mod quiet;
mod real;
mod recording;
mod relayed;
mod reveal;
mod roles;
mod scaling;
mod screens_off;
mod screenshot;
mod sealed;
mod session;
mod shadows;
mod sharing;
mod shell_pixels;
mod shortcuts;
mod sleep;
mod switcher;
mod taskbar;
mod tasks;
mod tiles;
mod typing;
mod versions;
mod wallpaper;
mod welcome_card;
mod windows;
mod x11;
