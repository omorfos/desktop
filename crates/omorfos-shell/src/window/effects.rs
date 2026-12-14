//! Hearing what the compositor says a program may have behind it
//! (`ext-background-effect-v1`), and nothing else.
//!
//! The coverage gate leaves this file out (ADR 2), as it does `ping.rs`:
//! `ext_background_effect_manager_v1` has one event, but wayland-scanner
//! makes every enum of events `#[non_exhaustive]`, so its `capabilities`
//! can only be matched with an else that no compositor can reach. Nothing
//! is decided here: what it says is handed to the window as it is, and
//! what the window makes of it is tested in `window.rs`, over a socket
//! whose other end the test speaks for the compositor.

use wayland_client::{Connection, Dispatch, QueueHandle};
use wayland_protocols::ext::background_effect::v1::client::ext_background_effect_manager_v1;

use super::Window;

impl<S> Dispatch<ext_background_effect_manager_v1::ExtBackgroundEffectManagerV1, (), S> for Window
where
    S: Dispatch<ext_background_effect_manager_v1::ExtBackgroundEffectManagerV1, ()> + AsMut<Self>,
{
    fn event(
        state: &mut S,
        _: &ext_background_effect_manager_v1::ExtBackgroundEffectManagerV1,
        event: ext_background_effect_manager_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<S>,
    ) {
        if let ext_background_effect_manager_v1::Event::Capabilities { flags } = event {
            state.as_mut().told_effects(flags);
        }
    }
}
