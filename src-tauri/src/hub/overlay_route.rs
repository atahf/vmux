use crate::pages::overlay_page::OverlayPage;

fn page_of(path: &str) -> Option<&str> {
    path.split('/').nth(2)
}

fn path_and_search_of(route: &str) -> (&str, &str) {
    match route.find('?') {
        Some(search_start) => route.split_at(search_start),
        None => (route, ""),
    }
}

pub fn overlay_route(
    open: Option<OverlayPage>,
    below: Option<OverlayPage>,
    current_route: &str,
) -> String {
    let path = match (open, below) {
        (None, _) => "/overlay".to_string(),
        (Some(open), Some(below)) => format!("/overlay/{}/{}", below.id(), open.id()),
        (Some(open), None) => format!("/overlay/{}", open.id()),
    };
    let (current_path, current_search) = path_and_search_of(current_route);
    let keeps_the_page_and_so_its_search =
        open.is_some() && page_of(&path) == page_of(current_path);
    if keeps_the_page_and_so_its_search {
        format!("{path}{current_search}")
    } else {
        path
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::overlay_page::OverlayPage::{AddPlatform, Launchpad, Settings};

    #[test]
    fn puts_each_open_page_on_its_own_route() {
        assert_eq!(overlay_route(None, None, "/overlay"), "/overlay");
        assert_eq!(
            overlay_route(Some(Launchpad), None, "/overlay"),
            "/overlay/launchpad"
        );
        assert_eq!(
            overlay_route(Some(AddPlatform), None, "/overlay"),
            "/overlay/add-platform"
        );
    }

    #[test]
    fn nests_a_modal_under_the_page_it_opened_over() {
        assert_eq!(
            overlay_route(Some(AddPlatform), Some(Settings), "/overlay/settings"),
            "/overlay/settings/add-platform"
        );
    }

    #[test]
    fn keeps_the_settings_tab_while_a_modal_opens_over_settings_and_closes_again() {
        assert_eq!(
            overlay_route(
                Some(AddPlatform),
                Some(Settings),
                "/overlay/settings?tab=about"
            ),
            "/overlay/settings/add-platform?tab=about"
        );
        assert_eq!(
            overlay_route(
                Some(Settings),
                None,
                "/overlay/settings/add-platform?tab=about"
            ),
            "/overlay/settings?tab=about"
        );
    }

    #[test]
    fn starts_another_page_or_settings_opened_afresh_without_the_last_pages_search() {
        assert_eq!(
            overlay_route(Some(Launchpad), None, "/overlay/settings?tab=about"),
            "/overlay/launchpad"
        );
        assert_eq!(
            overlay_route(None, None, "/overlay/settings?tab=about"),
            "/overlay"
        );
        assert_eq!(
            overlay_route(Some(Settings), None, "/overlay"),
            "/overlay/settings"
        );
    }
}
