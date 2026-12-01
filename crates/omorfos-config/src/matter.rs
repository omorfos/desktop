//! The keys that matter, in groups, as the card of them and the guide's
//! first page list them (ADR 120).

use crate::{Action, Along, Application, Config, Half, Started, WorkspaceNumber};

/// What the keys that matter are put together by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    /// Starting programs, and what is done with their windows.
    Programs,
    /// Going between workspaces, and putting windows on them.
    Workspaces,
    /// Pictures of the screen.
    Screen,
    /// Locking and leaving the session.
    Session,
}

impl Group {
    /// The name of the message the group is headed by.
    #[must_use]
    pub const fn message(self) -> &'static str {
        match self {
            Self::Programs => "keys-programs",
            Self::Workspaces => "keys-workspaces",
            Self::Screen => "keys-screen",
            Self::Session => "keys-session",
        }
    }
}

/// What a row says, by the name of its message, of copying with Super,
/// which is the desktop's own and not a binding (ADR 78).
pub const COPYING: &str = "keys-copy-paste";

/// The keys that matter, each by its action with the name of the message
/// that says what it does, in their groups, in the order of the guide's
/// first page.
#[must_use]
pub fn matter() -> [(Group, Vec<(Action, &'static str)>); 4] {
    let first = WorkspaceNumber::clamped(1);
    [
        (
            Group::Programs,
            vec![
                (Action::Open(Application::Terminal), "keys-terminal"),
                (Action::ShowLauncher, "keys-launcher"),
                (Action::ShowMenu, "keys-menu"),
                (Action::SwitchPrograms, "keys-switch-programs"),
                (Action::NextWindow, "keys-next-window"),
                (Action::CloseProgram, "keys-quit-program"),
                (Action::Minimize, "keys-minimize"),
                (Action::HideProgram, "keys-hide-program"),
                (Action::HideOthers, "keys-hide-others"),
                (Action::Maximize, "keys-maximize"),
                (Action::Tile(Half::Left), "keys-left-half"),
                (Action::Tile(Half::Right), "keys-right-half"),
                (Action::Fullscreen, "keys-fullscreen"),
                (Action::Overview, "keys-overview"),
                (Action::ShowProgramWindows, "keys-program-windows"),
            ],
        ),
        (
            Group::Workspaces,
            vec![
                (Action::Workspace(first), "keys-first-workspace"),
                (Action::MoveToWorkspace(first), "keys-send-to-first"),
                (Action::NextWorkspace, "keys-next-workspace"),
                (Action::PreviousWorkspace, "keys-previous-workspace"),
                (
                    Action::MoveWorkspace(Along::Right),
                    "keys-move-workspace-right",
                ),
                (
                    Action::MoveWorkspace(Along::Left),
                    "keys-move-workspace-left",
                ),
            ],
        ),
        (
            Group::Screen,
            vec![
                (Action::Spawn(Started::screenshot()), "keys-screenshot"),
                (
                    Action::Spawn(Started::screenshot_picked()),
                    "keys-screenshot-picked",
                ),
            ],
        ),
        (
            Group::Session,
            vec![
                (Action::Lock, "keys-lock"),
                (Action::LogOut, "keys-log-out"),
            ],
        ),
    ]
}

/// The keys that matter as `config` binds them, written as `keys.yaml`
/// writes keys, each with the name of the message that says what it does,
/// in their groups: one bound to nothing is left out, and so is a group
/// with nothing left in it. Copying is said, among the programs, as it is
/// typed, where [`Config::copying`] says.
#[must_use]
pub fn bound(config: &Config) -> Vec<(Group, Vec<(String, &'static str)>)> {
    let (keys, copying) = (&config.keys, config.copying());
    let groups = matter().into_iter().map(|(group, rows)| {
        let rows = rows.iter().filter_map(|(action, message)| {
            keys.written(action).map(|written| (written, *message))
        });
        let mut rows: Vec<_> = rows.collect();
        if group == Group::Programs {
            rows.extend(copying.map(|keys| (keys.to_owned(), COPYING)));
        }
        (group, rows)
    });
    groups.filter(|(_, rows)| !rows.is_empty()).collect()
}

/// What a row says, by the name of its message, of the key that shows the
/// card of the keys, on the welcome card, which says where to see them all
/// (finding 9 of the review of 1 December 2026).
pub const EVERY: &str = "keys-every";

/// The few keys the welcome card shows, as `config` binds them, each with
/// the name of the message the card of the keys says it by: a terminal,
/// the launcher, the menu, the programs before, and copying, as
/// [`bound`] says them; and last the key that shows them all. One bound to
/// nothing is left out.
#[must_use]
pub fn welcomed(config: &Config) -> Vec<(String, &'static str)> {
    let shown = [
        Action::Open(Application::Terminal),
        Action::ShowLauncher,
        Action::ShowMenu,
        Action::SwitchPrograms,
    ];
    let [(_, programs), ..] = matter();
    let rows = programs
        .into_iter()
        .filter(|(action, _)| shown.contains(action));
    let keys = &config.keys;
    let rows = rows.filter_map(|(action, said)| keys.written(&action).map(|keys| (keys, said)));
    let copying = config.copying().map(|keys| (keys.to_owned(), COPYING));
    let every = keys.written(&Action::ShowKeys).map(|keys| (keys, EVERY));
    rows.chain(copying).chain(every).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The configuration with `keys` for `keys.yaml`, and Super as Ctrl as
    /// `super_as_ctrl` says.
    fn config(keys: &str, super_as_ctrl: bool) -> Config {
        let mut config = Config {
            keys: serde_saphyr::from_str(keys).unwrap(),
            ..Config::default()
        };
        config.general.keyboard.super_as_ctrl = super_as_ctrl;
        config
    }

    #[test]
    fn the_keys_that_matter_are_said_as_they_are_bound_in_their_groups() {
        let groups = bound(&config("{}", false));
        let named: Vec<Group> = groups.iter().map(|(group, _)| *group).collect();
        assert_eq!(
            named,
            [
                Group::Programs,
                Group::Workspaces,
                Group::Screen,
                Group::Session
            ]
        );
        let (_, programs) = &groups[0];
        assert_eq!(
            programs[0],
            ("Super+Return".to_owned(), "keys-terminal"),
            "as keys.yaml writes them"
        );
        let every: usize = groups.iter().map(|(_, rows)| rows.len()).sum();
        // All but the menu, which a Mac's way opens by a click alone.
        assert_eq!(every, 24, "each of them built in");
    }

    #[test]
    fn one_bound_to_nothing_is_left_out_and_so_is_a_group_left_empty() {
        let config = config(
            "defaults: false\nbindings:\n  - { keys: Super+l, action: lock }\n  \
             - { keys: Super+t, action: { open: terminal } }\n",
            false,
        );
        assert_eq!(
            bound(&config),
            [
                (
                    Group::Programs,
                    vec![("Super+t".to_owned(), "keys-terminal")]
                ),
                (Group::Session, vec![("Super+l".to_owned(), "keys-lock")]),
            ]
        );
    }

    #[test]
    fn copying_is_said_as_it_is_typed_and_only_where_it_is_so() {
        let copying = |typed: &str| [(Group::Programs, vec![(typed.to_owned(), COPYING)])];
        let none = "defaults: false\n";
        assert_eq!(bound(&config(none, true)), copying("Super+c, x, v, z"));
        assert_eq!(bound(&config(none, false)), []);
        // In the ordinary way, with Ctrl, whatever Super as Ctrl says.
        for super_as_ctrl in [true, false] {
            let ordinary = bound(&config("defaults: ordinary\n", super_as_ctrl));
            let (group, rows) = &ordinary[0];
            assert_eq!(*group, Group::Programs);
            assert_eq!(rows.last(), Some(&copying("Ctrl+c, x, v, z")[0].1[0]));
            let with_super = rows.iter().filter(|(keys, _)| keys.starts_with("Super+c"));
            assert_eq!(with_super.count(), 0, "{rows:?}");
        }
    }

    #[test]
    fn the_welcome_card_says_a_few_of_them_as_the_card_of_the_keys_does() {
        let rows = welcomed(&config("{}", false));
        let messages: Vec<&str> = rows.iter().map(|(_, message)| *message).collect();
        // Each said as the card of the keys says it (finding 9 of the review
        // of 1 December 2026), but the key that shows that card.
        let said = matter();
        let every = said
            .iter()
            .flat_map(|(_, rows)| rows.iter().map(|(_, said)| *said));
        let every: Vec<&str> = every.chain([COPYING]).collect();
        for message in &messages {
            assert!(every.contains(message) || *message == EVERY, "{message}");
        }
        assert_eq!(
            rows.last(),
            Some(&("Shift+Super+slash".to_owned(), EVERY)),
            "{rows:?}"
        );
        assert_eq!(rows[0], ("Super+Return".to_owned(), "keys-terminal"));
        // One bound to nothing is left out.
        let config = config(
            "defaults: false\nbindings:\n  - { keys: Super+t, action: { open: terminal } }\n",
            false,
        );
        assert_eq!(welcomed(&config), [("Super+t".to_owned(), "keys-terminal")]);
    }

    #[test]
    fn each_group_is_headed_by_a_message_of_its_own() {
        let messages = matter().map(|(group, _)| group.message());
        assert_eq!(
            messages,
            [
                "keys-programs",
                "keys-workspaces",
                "keys-screen",
                "keys-session"
            ]
        );
    }
}
