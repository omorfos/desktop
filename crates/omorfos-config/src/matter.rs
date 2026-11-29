//! The keys that matter, in groups, as the card of them and the guide's
//! first page list them (ADR 120).

use crate::{Action, Application, Half, Keys, Started, WorkspaceNumber};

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

/// The keys that matter as `keys` binds them, written as `keys.yaml`
/// writes keys, each with the name of the message that says what it does,
/// in their groups: one bound to nothing is left out, and so is a group
/// with nothing left in it. Copying with Super is said, among the
/// programs, only where it is so, `super_as_ctrl`.
#[must_use]
pub fn bound(keys: &Keys, super_as_ctrl: bool) -> Vec<(Group, Vec<(String, &'static str)>)> {
    let groups = matter().into_iter().map(|(group, rows)| {
        let rows = rows.iter().filter_map(|(action, message)| {
            keys.written(action).map(|written| (written, *message))
        });
        let mut rows: Vec<_> = rows.collect();
        if group == Group::Programs && super_as_ctrl {
            rows.push(("Super+c, x, v, z".to_owned(), COPYING));
        }
        (group, rows)
    });
    groups.filter(|(_, rows)| !rows.is_empty()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(yaml: &str) -> Keys {
        serde_saphyr::from_str(yaml).unwrap()
    }

    #[test]
    fn the_keys_that_matter_are_said_as_they_are_bound_in_their_groups() {
        let groups = bound(&Keys::default(), false);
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
        assert_eq!(every, 22, "each of them built in");
    }

    #[test]
    fn one_bound_to_nothing_is_left_out_and_so_is_a_group_left_empty() {
        let keys = keys(
            "defaults: false\nbindings:\n  - { keys: Super+l, action: lock }\n  \
             - { keys: Super+t, action: { open: terminal } }\n",
        );
        assert_eq!(
            bound(&keys, false),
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
    fn copying_with_super_is_said_only_where_it_is_so() {
        let keys = keys("defaults: false\n");
        assert_eq!(
            bound(&keys, true),
            [(
                Group::Programs,
                vec![("Super+c, x, v, z".to_owned(), COPYING)]
            )]
        );
        assert_eq!(bound(&keys, false), []);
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
