use std::collections::HashSet;

use serde_json::Value;

use crate::platform::Platform;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Down,
    Up,
}

pub fn hidden_platform_ids_from(saved: Option<&Value>, known_ids: &[String]) -> Vec<String> {
    let Some(Value::Array(saved)) = saved else {
        return Vec::new();
    };
    let named: HashSet<&str> = saved.iter().filter_map(Value::as_str).collect();
    known_ids
        .iter()
        .filter(|id| named.contains(id.as_str()))
        .cloned()
        .collect()
}

pub fn with_platform_shown(
    hidden_ids: &[String],
    platform_id: &str,
    shown: bool,
    known_ids: &[String],
) -> Vec<String> {
    let mut hidden: HashSet<&str> = hidden_ids.iter().map(String::as_str).collect();
    if known_ids.iter().any(|id| id == platform_id) {
        if shown {
            hidden.remove(platform_id);
        } else {
            hidden.insert(platform_id);
        }
    }
    known_ids
        .iter()
        .filter(|id| hidden.contains(id.as_str()))
        .cloned()
        .collect()
}

pub fn visible_only<'a>(in_order: &'a [Platform], hidden_ids: &[String]) -> Vec<&'a Platform> {
    in_order
        .iter()
        .filter(|platform| !hidden_ids.contains(&platform.id))
        .collect()
}

pub fn neighbour_in_sidebar_order(
    in_sidebar_order: &[String],
    active_id: Option<&str>,
    step: Step,
) -> Option<String> {
    let count = in_sidebar_order.len();
    let here = active_id.and_then(|active| in_sidebar_order.iter().position(|id| id == active));
    let next = match (here, step) {
        (None, Step::Down) => in_sidebar_order.first(),
        (None, Step::Up) => in_sidebar_order.last(),
        (Some(here), Step::Down) => in_sidebar_order.get((here + 1) % count),
        (Some(here), Step::Up) => in_sidebar_order.get((here + count - 1) % count),
    };
    next.cloned()
}

pub fn rearranged_among_their_own_slots(
    full_order: &[String],
    submitted: &[String],
) -> Vec<String> {
    let mut seen = HashSet::new();
    let moving: Vec<&String> = submitted
        .iter()
        .filter(|id| full_order.contains(id) && seen.insert(id.as_str()))
        .collect();
    let mut next = moving.iter();
    full_order
        .iter()
        .map(|id| {
            if seen.contains(id.as_str()) {
                next.next()
                    .map_or_else(|| id.clone(), |moved| (*moved).clone())
            } else {
                id.clone()
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn ids(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    fn platforms(names: &[&str]) -> Vec<Platform> {
        names
            .iter()
            .map(|id| Platform {
                id: id.to_string(),
                name: id.to_string(),
                home: format!("https://{id}.example/"),
            })
            .collect()
    }

    fn shown_ids(in_order: &[Platform], hidden: &[String]) -> Vec<String> {
        visible_only(in_order, hidden)
            .into_iter()
            .map(|platform| platform.id.clone())
            .collect()
    }

    fn added() -> Vec<String> {
        ids(&["netflix", "netflix-work", "youtube", "twitch", "kick"])
    }

    #[test]
    fn shows_every_platform_when_nothing_hidden_was_saved() {
        for saved in [
            None,
            Some(json!(null)),
            Some(json!("netflix")),
            Some(json!({ "netflix": true })),
        ] {
            assert!(hidden_platform_ids_from(saved.as_ref(), &added()).is_empty());
        }
    }

    #[test]
    fn keeps_only_platforms_still_added_once_each_in_their_order() {
        let saved = json!(["youtube", 3, "removed", "netflix", "youtube", null]);
        assert_eq!(
            hidden_platform_ids_from(Some(&saved), &added()),
            ids(&["netflix", "youtube"])
        );
    }

    #[test]
    fn hides_and_shows_one_platform_without_touching_the_others() {
        let hidden = with_platform_shown(&ids(&["twitch"]), "netflix", false, &added());
        assert_eq!(hidden, ids(&["netflix", "twitch"]));
        assert_eq!(
            with_platform_shown(&hidden, "netflix", false, &added()),
            ids(&["netflix", "twitch"])
        );
        assert_eq!(
            with_platform_shown(&hidden, "twitch", true, &added()),
            ids(&["netflix"])
        );
        assert_eq!(
            with_platform_shown(&hidden, "unknown", false, &added()),
            ids(&["netflix", "twitch"])
        );
    }

    #[test]
    fn hiding_one_account_of_a_platform_leaves_its_other_accounts_on_show() {
        let hidden = with_platform_shown(&[], "netflix-work", false, &added());
        let shown = shown_ids(&platforms(&["netflix", "netflix-work", "youtube"]), &hidden);
        assert!(shown.contains(&"netflix".to_string()));
        assert!(!shown.contains(&"netflix-work".to_string()));
    }

    #[test]
    fn keeps_hidden_platforms_in_their_slots_while_the_shown_ones_are_reordered() {
        let full = ids(&["netflix", "prime", "youtube", "twitch", "kick"]);
        let hidden = ids(&["prime", "twitch"]);
        let every = platforms(&["netflix", "prime", "youtube", "twitch", "kick"]);
        assert_eq!(
            shown_ids(&every, &hidden),
            ids(&["netflix", "youtube", "kick"])
        );

        let dragged_kick_to_the_top = ids(&["kick", "netflix", "youtube"]);
        assert_eq!(
            rearranged_among_their_own_slots(&full, &dragged_kick_to_the_top),
            ids(&["kick", "prime", "netflix", "twitch", "youtube"])
        );
    }

    #[test]
    fn replaces_the_order_when_every_platform_is_submitted() {
        let full = ids(&["netflix", "prime", "youtube", "twitch", "kick"]);
        let reversed: Vec<String> = full.iter().rev().cloned().collect();
        assert_eq!(rearranged_among_their_own_slots(&full, &reversed), reversed);
    }

    #[test]
    fn ignores_unknown_and_repeated_ids_when_reordering() {
        let full = ids(&["netflix", "prime", "youtube", "twitch", "kick"]);
        assert_eq!(
            rearranged_among_their_own_slots(&full, &ids(&["kick", "nope", "kick", "netflix"])),
            ids(&["kick", "prime", "youtube", "twitch", "netflix"])
        );
        assert_eq!(rearranged_among_their_own_slots(&full, &[]), full);
    }

    #[test]
    fn cycles_through_the_platforms_on_show_only() {
        let order = ids(&["youtube", "prime"]);
        let next = |active, step| neighbour_in_sidebar_order(&order, active, step);
        assert_eq!(next(Some("youtube"), Step::Down).as_deref(), Some("prime"));
        assert_eq!(next(Some("prime"), Step::Down).as_deref(), Some("youtube"));
        assert_eq!(next(Some("youtube"), Step::Up).as_deref(), Some("prime"));
    }

    #[test]
    fn starts_from_the_top_or_the_bottom_while_no_platform_is_open() {
        let order = ids(&["youtube", "prime"]);
        assert_eq!(
            neighbour_in_sidebar_order(&order, None, Step::Down).as_deref(),
            Some("youtube")
        );
        assert_eq!(
            neighbour_in_sidebar_order(&order, None, Step::Up).as_deref(),
            Some("prime")
        );
        assert_eq!(neighbour_in_sidebar_order(&[], None, Step::Down), None);
    }
}
