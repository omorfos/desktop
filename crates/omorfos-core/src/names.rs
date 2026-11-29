//! What the configuration names the workspaces, and which workspace each
//! name is with as the names change (ADR 121).
//!
//! A name is with a workspace, not with a place: one put elsewhere keeps
//! it. So when the names are read again, each is found again among those
//! there were, and goes on with the workspace that had it.

/// Which of the names in `new` each of those in `old` has become, by where
/// each is in its list: one kept is found by being the same, and of those
/// left over, one in `old` and one in `new` are taken to be the same name
/// changed, in the order they are listed. One left over in `old` with none
/// to change into has gone: `None`.
pub(crate) fn renamed<T: PartialEq>(old: &[T], new: &[T]) -> Vec<Option<usize>> {
    let mut taken = vec![false; new.len()];
    let mut became: Vec<Option<usize>> = old
        .iter()
        .map(|name| {
            let same = new
                .iter()
                .enumerate()
                .position(|(at, other)| !taken[at] && other == name);
            if let Some(at) = same {
                taken[at] = true;
            }
            same
        })
        .collect();
    let mut left = (0..new.len()).filter(|at| !taken[*at]);
    for slot in became.iter_mut().filter(|slot| slot.is_none()) {
        *slot = left.next();
    }
    became
}

/// Whether the name `name`, at `slot` among them, from zero, is only its
/// own number, as the built-in `1` is: then it is a number, not a name,
/// and the workspace is called by its place, as one made is.
pub(crate) fn is_number(slot: usize, name: &str) -> bool {
    // Read as digits, not by writing the number out: this is asked of
    // every workspace each time they are listed.
    let digits = !name.is_empty() && name.bytes().all(|byte| byte.is_ascii_digit());
    let plain = digits && !name.starts_with('0');
    plain && name.parse::<usize>().ok() == slot.checked_add(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    #[test]
    fn each_name_kept_is_found_wherever_it_now_is() {
        let old = names(&["web", "code", "chat"]);
        let new = names(&["chat", "web", "code"]);
        assert_eq!(renamed(&old, &new), [Some(1), Some(2), Some(0)]);
    }

    #[test]
    fn a_name_changed_where_it_is_is_the_same_name_changed() {
        let old = names(&["web", "code", "chat"]);
        let new = names(&["web", "dev", "chat"]);
        assert_eq!(renamed(&old, &new), [Some(0), Some(1), Some(2)]);
    }

    #[test]
    fn a_name_taken_away_has_gone_and_the_rest_are_found() {
        let old = names(&["web", "code", "chat"]);
        let new = names(&["web", "chat"]);
        assert_eq!(renamed(&old, &new), [Some(0), None, Some(1)]);
    }

    #[test]
    fn a_name_added_becomes_none_of_those_there_were() {
        let old = names(&["1"]);
        let new = names(&["1", "2"]);
        assert_eq!(renamed(&old, &new), [Some(0)]);
    }

    #[test]
    fn names_left_over_are_changed_into_each_other_in_order() {
        let old = names(&["a", "b", "c"]);
        let new = names(&["x", "c", "y"]);
        assert_eq!(renamed(&old, &new), [Some(0), Some(2), Some(1)]);
    }

    #[test]
    fn a_name_given_twice_is_found_once_for_each() {
        let old = names(&["web", "web", "code"]);
        let new = names(&["code", "web"]);
        assert_eq!(renamed(&old, &new), [Some(1), None, Some(0)]);
    }

    #[test]
    fn a_name_that_is_only_its_own_number_is_a_number() {
        assert!(is_number(0, "1"));
        assert!(is_number(11, "12"));
        assert!(!is_number(1, "1"), "another's number is a name");
        assert!(!is_number(0, "01"));
        assert!(!is_number(0, "+1"), "written as no number is");
        assert!(!is_number(0, ""));
        assert!(!is_number(0, "web"));
        assert!(!is_number(usize::MAX, "0"), "past the last number there is");
    }
}
