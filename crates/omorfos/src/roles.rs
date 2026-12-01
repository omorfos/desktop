//! What a program may do that an ordinary program may not.
//!
//! A privilege is given to a program the compositor started itself, for a
//! role its configuration names, by starting the program with a connection
//! that has the role. Nothing is given by a name, which a program can
//! choose. See `docs/adr/0037-who-may-do-what.md`.

use omorfos_i18n::Value;
use std::fs;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{self, Receiver, Sender};

use omorfos_config::Role;
use omorfos_ipc::relay::roles;
use smithay::delegate_security_context;
use smithay::reexports::wayland_server::Client;
use smithay::wayland::security_context::{
    SecurityContext, SecurityContextHandler, SecurityContextListenerSource,
};

use crate::compositor::{ClientState, Compositor};

/// The roles a connection has. Most have none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Roles(u8);

impl Roles {
    /// No role: an ordinary program.
    pub const NONE: Self = Self(0);
    /// Every role there is.
    pub const ALL: Self = Self(roles::ALL);
    /// Put surfaces on the screen outside windows, and list the windows.
    pub const PANEL: Self = Self(roles::PANEL);
    /// Put surfaces on the screen as a panel may, and with one of them
    /// take the keyboard from whatever has it.
    pub const OVERLAY: Self = Self(roles::OVERLAY);
    /// Lock the session.
    pub const LOCK: Self = Self(roles::LOCK);
    /// Take pictures of the screen.
    pub const CAPTURE: Self = Self(roles::CAPTURE);
    /// Read the clipboard and set it at any time, not only while one of
    /// its windows has the keyboard.
    pub const CLIPBOARD: Self = Self(roles::CLIPBOARD);
    /// See what is typed into fields and type as the user, as an input
    /// method does.
    pub const INPUT: Self = Self(roles::INPUT);
    /// Show the sealed prompt, which asks for a secret: the session is
    /// dimmed behind it and the keyboard is its alone.
    pub const ASK: Self = Self(roles::ASK);

    /// These roles as a number, as the relay carries them (ADR 61), laid
    /// out by `omorfos_ipc::relay::roles`.
    #[must_use]
    pub const fn bits(self) -> u8 {
        self.0
    }

    /// The roles the relay carries as `bits`, which a compositor gave.
    #[must_use]
    pub const fn from_bits(bits: u8) -> Self {
        Self(bits)
    }

    /// These roles and those as well.
    #[must_use]
    pub const fn with(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// These roles but not those.
    #[must_use]
    pub const fn without(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }

    /// Whether any of `wanted` is among these.
    #[must_use]
    pub const fn has(self, wanted: Self) -> bool {
        self.0 & wanted.0 != 0
    }

    /// The roles a configuration names. Those the compositor has nothing
    /// to give for yet are named for the day it has.
    #[must_use]
    pub fn named(roles: &[Role]) -> Self {
        let one = |role: &Role| match role {
            Role::Panel => Self::PANEL,
            Role::Overlay => Self::OVERLAY,
            Role::Lock => Self::LOCK,
            Role::Capture => Self::CAPTURE,
            Role::Clipboard => Self::CLIPBOARD,
            Role::Input => Self::INPUT,
            Role::Ask => Self::ASK,
            Role::Screens => Self::NONE,
        };
        roles.iter().map(one).fold(Self::NONE, Self::with)
    }
}

/// The most things told that are remembered, so as not to be told again:
/// more than a session meets, and few enough that a program that changes
/// what it is called and asks again, which is told each time, costs little.
const MOST_TOLD: usize = 64;

/// What a program can be refused for want of a role. The user is told of
/// each once for each connection, whatever the program calls itself as it
/// asks again.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Asked {
    Lock,
    Capture,
    Pointer,
    Panel,
}

impl Asked {
    /// The key the message `refused` chooses its words by, and the role
    /// that would let it.
    fn said(self) -> (&'static str, &'static str) {
        match self {
            Self::Lock => ("lock", "lock"),
            Self::Capture => ("capture", "capture"),
            Self::Pointer => ("pointer", "capture"),
            Self::Panel => ("panel", "panel"),
        }
    }

    /// Its place among what a connection has been refused.
    fn bit(self) -> u8 {
        1 << self as u8
    }
}

/// What has been refused, so that the user is told of each thing once.
#[derive(Debug)]
pub(crate) struct Refused {
    /// What the user has been told already.
    told: Vec<String>,
    /// What is to be said when the compositor next knows what time it is.
    pending: Vec<String>,
    /// What each screen has refused of how it was to be driven, by the
    /// screen's name, as a mode it does not offer: among the problems
    /// until it is put right, whatever else changes.
    pub(crate) screens: Vec<(String, String)>,
    /// Where it is said, as it happens, which programs were disconnected
    /// for breaking the protocol, for the log.
    pub(crate) disconnected: (Sender<String>, Receiver<String>),
}

impl Default for Refused {
    fn default() -> Self {
        Self {
            told: Vec::new(),
            pending: Vec::new(),
            screens: Vec::new(),
            disconnected: mpsc::channel(),
        }
    }
}

impl Refused {
    /// Notes something to tell the user, once however often it happens.
    pub(crate) fn say(&mut self, said: &str) {
        if !self.told.iter().any(|told| told == said) {
            // Past the most, the longest ago is forgotten.
            if self.told.len() == MOST_TOLD {
                self.told.remove(0);
            }
            self.told.push(said.to_owned());
            self.pending.push(said.to_owned());
        }
    }

    /// Notes something to tell the user, each time it happens, as what
    /// they asked for that cannot be done.
    pub(crate) fn tell(&mut self, said: &str) {
        self.pending.push(said.to_owned());
    }

    /// What has been refused since this was last asked.
    pub(crate) fn take(&mut self) -> Vec<String> {
        std::mem::take(&mut self.pending)
    }
}

impl Compositor {
    /// The roles a client's connection has.
    pub(crate) fn roles(client: Option<&Client>) -> Roles {
        let state = client.and_then(|client| client.get_data::<ClientState>());
        state.map_or(Roles::NONE, |state| state.roles)
    }

    /// Whether a client is told what windows there are, which is for
    /// what shows them: their titles say what the user is doing.
    pub(crate) fn lists(client: &Client) -> bool {
        Self::roles(Some(client)).has(Roles::PANEL)
    }

    /// Whether a client is given the clipboard at any time. That is
    /// what is copied wherever, passwords among it, so it is not offered
    /// to a program that has not the role: offering it is giving it.
    pub(crate) fn copies(client: &Client) -> bool {
        Self::roles(Some(client)).has(Roles::CLIPBOARD)
    }

    /// Whether a client may be an input method, or type as a keyboard
    /// would. An input method is shown what is typed into whatever has the
    /// keyboard, passwords among it, and either can type into it: so
    /// neither is offered to a program that has not the role.
    pub(crate) fn types(client: &Client) -> bool {
        Self::roles(Some(client)).has(Roles::INPUT)
    }

    /// Whether a client is outside any sandbox. One inside is not shown
    /// what only a role allows, since it can be given none, nor the way a
    /// sandbox is made, by which it could say it is another program.
    pub(crate) fn outside(client: &Client) -> bool {
        let state = client.get_data::<ClientState>();
        !state.is_some_and(|state| state.sandboxed)
    }

    /// Notes that a client was refused something it has no role for, so
    /// that the user is told once what asked, for what, and how it could
    /// be let: once for each connection, and once for each name among
    /// connections.
    pub(crate) fn refuse(&mut self, client: Option<&Client>, asked: Asked) {
        let Some(name) = self.first_time(client, asked.bit()) else {
            return;
        };
        let (asked, role) = asked.said();
        let given = [
            ("program", Value::Words(&name)),
            ("asked", Value::Words(asked)),
            ("role", Value::Words(role)),
        ];
        let said = self.words.say("refused", &given);
        self.refused.say(&said);
    }

    /// Notes that a client was given every key, so that the user is told
    /// once for each connection which program has them and how to have
    /// them back, whatever its windows call themselves as each asks.
    pub(crate) fn given_every_key(&mut self, client: Option<&Client>) {
        let Some(name) = self.first_time(client, EVERY_KEY) else {
            return;
        };
        let said = self
            .words
            .say("every-key", &[("program", Value::Words(&name))]);
        self.refused.say(&said);
    }

    /// What to call the program of `client`, if what `told` stands for is
    /// to be told of it for the first time on this connection.
    fn first_time(&self, client: Option<&Client>, told: u8) -> Option<String> {
        let state = client.and_then(|client| client.get_data::<ClientState>());
        let before = state.map_or(0, |state| state.refused.fetch_or(told, Ordering::Relaxed));
        if before & told != 0 {
            return None;
        }
        // What a program calls itself is only to tell the user which it
        // was. Nothing is decided by it.
        let process = client.and_then(|client| self.process(client));
        let called =
            process.and_then(|process| fs::read_to_string(format!("/proc/{process}/comm")).ok());
        let unnamed = self.words.say("a-program", &[]);
        Some(called_by(called.as_deref()).unwrap_or(unnamed))
    }
}

/// Its place among what a connection has been told of, past those of
/// [`Asked`]: that it was given every key.
const EVERY_KEY: u8 = 1 << 7;

impl SecurityContextHandler for Compositor {
    fn context_created(&mut self, source: SecurityContextListenerSource, _: SecurityContext) {
        // Whatever connects where the sandbox listens is inside it. If the
        // sandbox cannot be listened to, its programs cannot connect at
        // all, which holds them to less still.
        let accepted = self
            .event_loop
            .insert_source(source, |stream, (), compositor| {
                let _ = compositor.insert_sandboxed(stream);
            });
        let _ = accepted;
    }
}

delegate_security_context!(Compositor);

/// What to call a program, given what it calls itself if that could be
/// found out.
fn called_by(itself: Option<&str>) -> Option<String> {
    // What a program calls itself is its own to set, control characters
    // and all, which would be put before the user as they are.
    let shown = |name: &str| name.chars().filter(|letter| !letter.is_control()).collect();
    itself
        .map(str::trim)
        .map(shown)
        .filter(|name: &String| !name.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_said_is_said_once_and_no_more_is_remembered_than_the_most() {
        let mut refused = Refused::default();
        refused.say("asked");
        refused.say("asked");
        assert_eq!(refused.take(), ["asked"], "said once");
        // A program that asks under a new name each time.
        for name in 0..1000 {
            refused.say(&format!("program {name} asked"));
        }
        assert_eq!(refused.take().len(), 1000, "each said");
        assert_eq!(refused.told.len(), MOST_TOLD, "the most remembered");
        // What is remembered is said no more; what was forgotten would be.
        refused.say("program 999 asked");
        assert_eq!(refused.take(), Vec::<String>::new());
        refused.say("asked");
        assert_eq!(refused.take(), ["asked"]);
    }

    #[test]
    fn the_roles_a_configuration_names_are_those_there_is_something_to_give_for() {
        let named = Roles::named(&[Role::Panel, Role::Lock]);
        assert!(named.has(Roles::PANEL) && named.has(Roles::LOCK));
        assert!(!named.has(Roles::OVERLAY));
        assert_eq!(Roles::named(&[Role::Overlay]), Roles::OVERLAY);
        assert_eq!(Roles::named(&[Role::Capture]), Roles::CAPTURE);
        assert_eq!(Roles::named(&[Role::Clipboard]), Roles::CLIPBOARD);
        assert_eq!(Roles::named(&[Role::Input]), Roles::INPUT);
        assert_eq!(Roles::named(&[Role::Ask]), Roles::ASK);
        let later = [Role::Screens];
        assert_eq!(Roles::named(&later), Roles::NONE, "nothing to give yet");
        assert_eq!(Roles::named(&[]), Roles::NONE);
        assert!(Roles::ALL.has(Roles::PANEL.with(Roles::OVERLAY)));
        let most = Roles::ALL.without(Roles::ASK);
        assert!(most.has(Roles::LOCK) && !most.has(Roles::ASK));
        assert!(!Roles::NONE.has(Roles::ALL));
    }

    #[test]
    fn no_role_and_not_all_of_them_is_taken_for_a_part_the_user_started() {
        let roles = [
            Roles::PANEL,
            Roles::OVERLAY,
            Roles::LOCK,
            Roles::CAPTURE,
            Roles::CLIPBOARD,
            Roles::INPUT,
            Roles::ASK,
            Roles::ALL,
        ];
        for role in roles {
            assert_eq!(role.bits() & roles::USERS, 0, "{role:?}");
        }
    }

    #[test]
    fn a_program_is_called_what_it_calls_itself_if_that_is_known() {
        assert_eq!(called_by(Some("waybar\n")).as_deref(), Some("waybar"));
        assert_eq!(called_by(Some("  \n")), None, "said to be a program");
        assert_eq!(called_by(None), None);
        // What a program calls itself, without what would not be shown as
        // written: here, what would move the cursor and colour the rest.
        let odd = "sh\u{1b}[2Jell\u{7}";
        assert_eq!(called_by(Some(odd)).as_deref(), Some("sh[2Jell"));
        assert_eq!(called_by(Some("\u{1b}\u{7}")), None);
    }
}
