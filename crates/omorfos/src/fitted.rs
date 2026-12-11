//! The state as it is sent: within what one message may be, whatever
//! programs make of it (#388, ADR 135).
//!
//! Programs make much of the state: a window's title and what its program
//! is known by are the program's to choose, a program may have many
//! windows, and a workspace made for windows is called what they are. Past
//! [`MAX_MESSAGE`] no client could read it: not the panel, nor the
//! notifications, nor a script. So a state that would be longer is cut, in
//! steps, each only as far as it must go:
//!
//! 1. the names programs give, titles, what programs are known by and the
//!    names of workspaces, are cut short;
//! 2. windows are left out, those least likely looked for first: the
//!    focused one is kept longest, then those on a workspace shown, then
//!    the rest in order; a workspace made only for windows left out goes
//!    with them, and [`State::left_out`] says how many went;
//! 3. should what is left be too long still, with room for the window
//!    kept longest, the focused one or else the first of the others, whole lists are left out, those least needed first,
//!    the workspaces last.
//!
//! What is said of the lock is never cut, and neither is anything the
//! compositor says, as a problem: what it says is the same however many
//! windows there are, so that what was said is known again.

use std::collections::{HashMap, HashSet};

use omorfos_ipc::{MAX_MESSAGE, State, Window, Workspace, encode};

/// How long a name is cut to when the state would be too long, in
/// characters: as much as any panel or list shows of one.
const SHORT: usize = 128;

/// What `{"state":…}` adds to the state as `encode` writes it.
const WRAPPED: usize = r#"{"state":}"#.len();

/// What naming its first window adds to a workspace made for windows.
const LISTED: usize = r#","windows":[]"#.len();

/// `state`, within what one message may be.
pub(crate) fn fitted(state: State) -> State {
    within(state, MAX_MESSAGE)
}

/// `state`, no longer than `limit` bytes as a message, its newline with it.
fn within(mut state: State, limit: usize) -> State {
    if length(&state) <= limit {
        return state;
    }
    for window in &mut state.windows {
        cut(&mut window.title, SHORT);
        cut(&mut window.app_id, SHORT);
    }
    for name in state.workspaces.iter_mut().map(|place| &mut place.name) {
        cut(name, SHORT);
    }
    if length(&state) <= limit {
        return state;
    }
    leave_out(state, limit)
}

/// How long `state` is as a message, its newline with it.
fn length(state: &State) -> usize {
    encode(state).len() + WRAPPED
}

/// `said`, no longer than `most` characters.
fn cut(said: &mut String, most: usize) {
    if let Some((at, _)) = said.char_indices().nth(most) {
        said.truncate(at);
    }
}

/// `state`, its names cut, with windows left out until it is no longer
/// than `limit`.
fn leave_out(mut state: State, limit: usize) -> State {
    let windows = std::mem::take(&mut state.windows);
    let workspaces = std::mem::take(&mut state.workspaces);
    // Each workspace without the windows it names, which are counted as
    // they are kept.
    let bare: Vec<Workspace> = workspaces
        .iter()
        .map(|place| Workspace {
            windows: Vec::new(),
            ..place.clone()
        })
        .collect();
    // Which workspaces made for windows name each window.
    let mut listed: HashMap<u64, Vec<usize>> = HashMap::new();
    for (at, place) in workspaces.iter().enumerate() {
        for id in &place.windows {
            listed.entry(*id).or_default().push(at);
        }
    }
    // The focused one first, then those on a workspace shown, by its
    // screen and number, or made for them, or on every workspace.
    let shown: HashSet<(&str, u32)> = workspaces
        .iter()
        .filter(|place| place.active && place.number != 0)
        .map(|place| (place.output.as_str(), place.number))
        .collect();
    let on_shown = |window: &Window| {
        let made = listed.get(&window.id).map_or(&[][..], Vec::as_slice);
        window.standing.sticky
            || shown.contains(&(window.output.as_str(), window.workspace))
            || made.iter().any(|&at| workspaces[at].active)
    };
    let mut order: Vec<usize> = (0..windows.len()).collect();
    order.sort_by_key(|&at| (!windows[at].focused, !on_shown(&windows[at])));
    // Counted at its longest, as all would be left out.
    state.left_out = windows.len();
    state.workspaces = bare
        .iter()
        .filter(|place| place.number != 0)
        .cloned()
        .collect();
    // Room is kept for the window most likely looked for before any list
    // is left out.
    let mut named = vec![false; workspaces.len()];
    let first = order.first().map_or(0, |&at| {
        let lists = listed.get(&windows[at].id).map_or(&[][..], Vec::as_slice);
        cost(&windows[at], lists, &bare, &named)
    });
    let places = lists_left_out(&mut state, limit.saturating_sub(first));
    if !places {
        listed.clear();
    }
    let mut room = limit.saturating_sub(length(&state));
    let mut kept = vec![false; windows.len()];
    for at in order {
        let window = &windows[at];
        let lists = listed.get(&window.id).map_or(&[][..], Vec::as_slice);
        let cost = cost(window, lists, &bare, &named);
        if cost > room {
            break;
        }
        room -= cost;
        kept[at] = true;
        for &place in lists {
            named[place] = true;
        }
    }
    let ids: HashSet<u64> = windows
        .iter()
        .zip(&kept)
        .filter_map(|(window, kept)| kept.then_some(window.id))
        .collect();
    let workspaces = workspaces
        .into_iter()
        .zip(named)
        .filter_map(|(place, named)| {
            let shown = places && (place.number != 0 || named);
            shown.then(|| Workspace {
                windows: place
                    .windows
                    .into_iter()
                    .filter(|id| ids.contains(id))
                    .collect(),
                ..place
            })
        });
    state.workspaces = workspaces.collect();
    state.left_out = windows.len() - ids.len();
    state.windows = windows
        .into_iter()
        .zip(kept)
        .filter_map(|(window, kept)| kept.then_some(window))
        .collect();
    state
}

/// What keeping `window` adds to the state, with the workspaces made for
/// windows that name it, at `lists`, and each of them that names none yet,
/// as `named` says: an array's commas are counted as the newline `encode`
/// adds.
fn cost(window: &Window, lists: &[usize], bare: &[Workspace], named: &[bool]) -> usize {
    let mut cost = encode(window).len();
    for &place in lists {
        cost += window.id.to_string().len() + 1;
        if !named[place] {
            cost += encode(&bare[place]).len() + LISTED;
        }
    }
    cost
}

/// Leaves out of `state` whole lists, those least needed first, until it
/// is no longer than `limit`; and whether its workspaces are still there.
fn lists_left_out(state: &mut State, limit: usize) -> bool {
    let lists: [fn(&mut State); 6] = [
        |state| state.events.clear(),
        |state| state.advice.clear(),
        |state| state.capturing.clear(),
        |state| state.radios.clear(),
        |state| state.problems.clear(),
        |state| state.screens.clear(),
    ];
    for leave in lists {
        if length(state) <= limit {
            return true;
        }
        leave(state);
    }
    let fits = length(state) <= limit;
    if !fits {
        state.workspaces.clear();
    }
    fits
}

#[cfg(test)]
mod tests {
    use super::*;
    use omorfos_ipc::{Radio, Reply, Window};

    fn window(id: u64, title: &str) -> Window {
        Window {
            id,
            app_id: "app".to_owned(),
            title: title.to_owned(),
            output: "eDP-1".to_owned(),
            workspace: 1,
            workspace_id: 0,
            focused: false,
            shown: false,
            minimized: false,
            attention: false,
            standing: omorfos_ipc::Standing::default(),
            handle: String::new(),
        }
    }

    fn workspace(id: u64, number: u32, windows: Vec<u64>) -> Workspace {
        Workspace {
            id,
            output: "eDP-1".to_owned(),
            number,
            name: "x".repeat(300),
            active: false,
            kept: true,
            windows,
            room: false,
        }
    }

    #[test]
    fn its_length_is_that_of_the_message_that_carries_it() {
        let state = State {
            windows: vec![window(1, "a")],
            ..State::default()
        };
        assert_eq!(length(&state), encode(&Reply::State(state.clone())).len());
    }

    #[test]
    fn a_state_short_enough_is_sent_as_it_is() {
        let state = State {
            windows: vec![window(1, &"t".repeat(1024))],
            ..State::default()
        };
        assert_eq!(fitted(state.clone()), state);
    }

    #[test]
    fn a_state_too_long_has_its_names_cut_first_and_nothing_left_out_if_that_will_do() {
        let long = "ż".repeat(1024);
        let named = |id| Window {
            app_id: "a".repeat(255),
            ..window(id, &long)
        };
        let state = State {
            windows: (0..70).map(named).collect(),
            workspaces: vec![workspace(1, 1, Vec::new())],
            problems: vec![long.clone(), "short".to_owned()],
            advice: vec![long.clone()],
            events: vec![long.clone()],
            ..State::default()
        };
        assert!(length(&state) > MAX_MESSAGE);
        let fitted = fitted(state);
        assert!(length(&fitted) <= MAX_MESSAGE);
        assert_eq!(fitted.windows.len(), 70, "none left out");
        assert_eq!(fitted.left_out, 0);
        let short = "ż".repeat(SHORT);
        assert!(fitted.windows.iter().all(|window| window.title == short));
        let known = "a".repeat(SHORT);
        assert!(fitted.windows.iter().all(|window| window.app_id == known));
        assert_eq!(fitted.workspaces[0].name, "x".repeat(SHORT));
        // What the compositor says is not cut.
        assert_eq!(fitted.problems, [long.clone(), "short".to_owned()]);
        assert_eq!(fitted.advice, std::slice::from_ref(&long));
        assert_eq!(fitted.events, [long]);
    }

    #[test]
    fn a_problem_is_said_the_same_however_many_windows_there_are() {
        let few = State {
            problems: vec!["p".repeat(500)],
            events: vec!["e".repeat(500)],
            ..State::default()
        };
        let many = State {
            windows: (0..400).map(|id| window(id, &"t".repeat(1024))).collect(),
            ..few.clone()
        };
        let (many, few) = (fitted(many), fitted(few));
        assert!(many.left_out > 0);
        assert!(length(&many) <= MAX_MESSAGE);
        assert_eq!(many.problems, few.problems);
        assert_eq!(many.events, few.events);
    }

    #[test]
    fn windows_are_left_out_the_focused_and_those_on_a_workspace_shown_last() {
        let mut windows: Vec<Window> = (1..=400)
            .map(|id| Window {
                shown: true,
                minimized: true,
                ..window(id, &"t".repeat(200))
            })
            .collect();
        windows[399].focused = true;
        windows[397].standing.sticky = true;
        windows[396].workspace = 2;
        // Workspaces made for windows: one for the focused one, one shown
        // for 399, and one for two of the first, which are left out with
        // them.
        let workspaces = vec![
            workspace(1, 1, Vec::new()),
            Workspace {
                active: true,
                ..workspace(5, 2, Vec::new())
            },
            workspace(2, 0, vec![400]),
            workspace(3, 0, vec![300, 301]),
            Workspace {
                active: true,
                ..workspace(4, 0, vec![399])
            },
        ];
        let state = State {
            windows,
            workspaces,
            locked: true,
            ..State::default()
        };
        let fitted = within(state, 4096);
        assert!(length(&fitted) <= 4096);
        let ids: Vec<u64> = fitted.windows.iter().map(|window| window.id).collect();
        let kept = ids.len();
        assert!(kept > 4, "{kept} kept");
        assert_eq!(fitted.left_out, 400 - kept);
        assert_eq!(
            ids[ids.len() - 4..],
            [397, 398, 399, 400],
            "on the workspace shown, on every one, on one made and shown, and focused"
        );
        assert_eq!(ids[0], 1, "then the rest in order");
        assert!(!ids.contains(&300));
        let places: Vec<u64> = fitted.workspaces.iter().map(|place| place.id).collect();
        assert_eq!(
            places,
            [1, 5, 2, 4],
            "the one made for windows left out goes"
        );
        assert_eq!(fitted.workspaces[2].windows, [400]);
        assert!(fitted.locked, "what is said of the lock is kept");
    }

    #[test]
    fn a_workspace_made_for_windows_names_only_those_kept() {
        let mut first = window(1, &"t".repeat(300));
        first.focused = true;
        let state = State {
            windows: vec![first.clone(), window(2, "short")],
            workspaces: vec![workspace(1, 0, vec![1, 2])],
            ..State::default()
        };
        // Room for the focused window, its title cut, and its workspace,
        // and no more.
        let alone = State {
            windows: vec![Window {
                title: "t".repeat(SHORT),
                ..first
            }],
            workspaces: vec![Workspace {
                name: "x".repeat(SHORT),
                windows: vec![1],
                ..workspace(1, 0, Vec::new())
            }],
            left_out: 1,
            ..State::default()
        };
        let limit = length(&alone) + 8;
        let fitted = within(state, limit);
        assert_eq!(fitted.windows.len(), 1);
        assert_eq!(fitted.workspaces[0].windows, [1]);
        assert_eq!(fitted.left_out, 1);
    }

    #[test]
    fn the_window_kept_longest_outlasts_every_list() {
        let events = vec!["e".repeat(SHORT); 40];
        let bare = State {
            events: events.clone(),
            left_out: 1,
            ..State::default()
        };
        let focused = Window {
            focused: true,
            ..window(1, "t")
        };
        let state = State {
            windows: vec![focused.clone()],
            ..bare.clone()
        };
        let fitted = within(state, length(&bare) + 8);
        assert_eq!(fitted.windows, [focused]);
        assert_eq!(fitted.events, [""; 0]);
    }

    #[test]
    fn past_every_window_whole_lists_are_left_out_the_least_needed_first() {
        let long = |count: usize| vec!["s".repeat(SHORT); count];
        let radio = Radio {
            kind: "wlan".to_owned(),
            off: false,
            switched: false,
        };
        let state = State {
            windows: vec![window(1, "t")],
            events: long(4),
            advice: long(4),
            radios: vec![radio; 4],
            problems: long(2),
            ..State::default()
        };
        // Room for the window and the problems, once events, advice and
        // radios are gone: a window is counted a byte over.
        let without = State {
            windows: vec![window(1, "t")],
            problems: long(2),
            ..State::default()
        };
        let fitted = within(state.clone(), length(&without) + 1);
        assert_eq!(fitted, without);

        // Room for the window and the workspaces once the screens are
        // gone: the workspaces go last.
        let state = State {
            workspaces: (1..=20).map(|id| workspace(id, 1, Vec::new())).collect(),
            screens: vec![omorfos_ipc::Screen::default(); 4],
            ..state
        };
        let numbered: Vec<Workspace> = (1..=20)
            .map(|id| Workspace {
                name: "x".repeat(SHORT),
                ..workspace(id, 1, Vec::new())
            })
            .collect();
        let bare = State {
            windows: vec![window(1, "t")],
            workspaces: numbered,
            ..State::default()
        };
        let fitted = within(state.clone(), length(&bare) + 1);
        assert_eq!(fitted, bare, "all but the workspaces left out");

        // Room for nothing but what is said of the lock.
        let nothing = State {
            left_out: 1,
            ..State::default()
        };
        let fitted = within(state, length(&nothing));
        assert_eq!(fitted, nothing);

        // And with no window to keep.
        let state = State {
            events: long(4),
            ..State::default()
        };
        assert_eq!(within(state, length(&State::default())), State::default());
    }
}
