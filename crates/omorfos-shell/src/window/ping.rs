//! Answering the compositor's pings, and nothing else.
//!
//! The coverage gate leaves this file out (ADR 2): `xdg_wm_base` has one
//! event, but wayland-scanner makes every enum of events
//! `#[non_exhaustive]`, so the ping can only be matched with an else that
//! no compositor can reach. The pong is tested in `window.rs`, over a
//! socket whose other end the test speaks for the compositor.

use wayland_client::{Connection, Dispatch, QueueHandle};
use wayland_protocols::xdg::shell::client::xdg_wm_base;

use super::Window;

impl<S> Dispatch<xdg_wm_base::XdgWmBase, (), S> for Window
where
    S: Dispatch<xdg_wm_base::XdgWmBase, ()>,
{
    fn event(
        _: &mut S,
        shell: &xdg_wm_base::XdgWmBase,
        event: xdg_wm_base::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<S>,
    ) {
        // Answered at once, or the compositor takes the program to have
        // stopped answering, as many say on the window.
        if let xdg_wm_base::Event::Ping { serial } = event {
            shell.pong(serial);
        }
    }
}
