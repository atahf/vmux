pub mod favicon_parse;
pub mod favicons;
pub mod platform_data;
pub mod platform_list;
pub mod platform_name;
pub mod platform_visibility;
pub mod resume;
pub mod sealed_export;

use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::Url;

use crate::pages::overlay_page::OverlayPage;

pub const MAX_PLATFORM_ID_LENGTH: usize = 40;
pub const MAX_PLATFORM_NAME_LENGTH: usize = 60;

#[derive(Serialize, Deserialize, Type, Clone, Debug, PartialEq, Eq)]
pub struct Platform {
    pub id: String,
    pub name: String,
    pub home: String,
}

static LOWERCASE_LETTERS_DIGITS_AND_INNER_DASHES: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[a-z0-9](?:[a-z0-9-]*[a-z0-9])?$").expect("a valid pattern"));
static STARTS_WITH_A_SCHEME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^[a-z][a-z\d+.-]*:").expect("a valid pattern"));

const SECOND_LEVEL_LABELS_UNDER_A_COUNTRY: [&str; 6] = ["co", "com", "net", "org", "gov", "ac"];

pub fn platform_id_problem(id: &str, taken_ids: &[String]) -> Option<String> {
    if id.is_empty() {
        return Some("Enter an id.".into());
    }
    if id.chars().count() > MAX_PLATFORM_ID_LENGTH {
        return Some(format!(
            "Keep the id to {MAX_PLATFORM_ID_LENGTH} characters."
        ));
    }
    if !LOWERCASE_LETTERS_DIGITS_AND_INNER_DASHES.is_match(id) {
        return Some(
            "Use lowercase letters, digits and dashes, starting and ending with a letter or digit."
                .into(),
        );
    }
    if OverlayPage::named(id).is_some() {
        return Some(format!("“{id}” is taken by vmux itself."));
    }
    if taken_ids.iter().any(|taken| taken == id) {
        return Some(format!("Another platform already uses “{id}”."));
    }
    None
}

pub fn is_web_address(url: &str) -> bool {
    let lowercase = url.get(..8).unwrap_or(url).to_ascii_lowercase();
    lowercase.starts_with("https://") || lowercase.starts_with("http://")
}

pub fn home_url_from(typed: &str) -> Option<String> {
    let trimmed = typed.trim();
    if trimmed.is_empty() {
        return None;
    }
    let with_scheme = if STARTS_WITH_A_SCHEME.is_match(trimmed) {
        trimmed.to_string()
    } else {
        format!("https://{trimmed}")
    };
    let mut parsed = Url::parse(&with_scheme).ok()?;
    let is_web_page = matches!(parsed.scheme(), "https" | "http");
    let host = parsed.host_str().unwrap_or_default();
    let has_a_host_that_can_be_reached = host.contains('.') || host == "localhost";
    let has_credentials = !parsed.username().is_empty() || parsed.password().is_some();
    if !is_web_page
        || !has_a_host_that_can_be_reached
        || has_credentials
        || is_one_of_vmuxs_own_addresses(&parsed)
    {
        return None;
    }
    parsed.set_fragment(None);
    Some(parsed.to_string())
}

pub fn site_label_of(url: &str) -> Option<String> {
    let parsed = Url::parse(url).ok()?;
    let labels: Vec<&str> = parsed
        .host_str()?
        .split('.')
        .filter(|label| !label.is_empty())
        .collect();
    let [.., second_to_last, last] = labels.as_slice() else {
        return labels.first().map(|only| only.to_string());
    };
    let is_under_a_countrys_second_level = labels.len() >= 3
        && last.len() == 2
        && SECOND_LEVEL_LABELS_UNDER_A_COUNTRY.contains(second_to_last);
    let label = if is_under_a_countrys_second_level {
        labels[labels.len() - 3]
    } else {
        second_to_last
    };
    Some(label.to_string())
}

pub fn provisional_platform_name(url: &str) -> String {
    let label = site_label_of(url).unwrap_or_else(|| url.to_string());
    let mut characters = label.chars();
    match characters.next() {
        Some(first) => first.to_uppercase().chain(characters).collect(),
        None => label,
    }
}

pub fn distinct_platform_name(platform: &Platform, every: &[Platform]) -> String {
    let shares_its_name = every
        .iter()
        .any(|other| other.id != platform.id && other.name == platform.name);
    if shares_its_name {
        format!("{} ({})", platform.name, platform.id)
    } else {
        platform.name.clone()
    }
}

const HOSTS_VMUX_SERVES_ITS_OWN_PAGES_ON: [&str; 2] = ["tauri.localhost", "ipc.localhost"];
const SCHEMES_VMUX_SERVES_ITS_OWN_PAGES_ON: [&str; 2] = ["tauri", "ipc"];

pub fn is_one_of_vmuxs_own_addresses(url: &Url) -> bool {
    let host = url
        .host_str()
        .unwrap_or_default()
        .trim_end_matches('.')
        .to_ascii_lowercase();
    SCHEMES_VMUX_SERVES_ITS_OWN_PAGES_ON.contains(&url.scheme())
        || HOSTS_VMUX_SERVES_ITS_OWN_PAGES_ON.contains(&host.as_str())
}

#[derive(Serialize, Type, Clone, Debug, PartialEq, Eq)]
pub struct PageAddress {
    pub host: String,
    pub secure: bool,
}

fn host_of(url: &Url) -> Option<String> {
    let host = url.host_str()?.trim_end_matches('.').to_ascii_lowercase();
    (!host.is_empty()).then_some(host)
}

fn is_on_the_site_of(page_host: &str, home_host: &str) -> bool {
    let site = home_host.strip_prefix("www.").unwrap_or(home_host);
    page_host == site || page_host.ends_with(&format!(".{site}"))
}

pub fn site_host_of(home: &str) -> Option<String> {
    let host = host_of(&Url::parse(home).ok()?)?;
    Some(
        host.strip_prefix("www.")
            .map(str::to_string)
            .unwrap_or(host),
    )
}

pub fn homes_on_the_same_site(one: &str, other: &str) -> bool {
    match (site_host_of(one), site_host_of(other)) {
        (Some(one), Some(other)) => {
            is_on_the_site_of(&one, &other) || is_on_the_site_of(&other, &one)
        }
        _ => false,
    }
}

pub fn address_worth_showing(home: &str, page: &str) -> Option<PageAddress> {
    let page = Url::parse(page).ok()?;
    let secure = match page.scheme() {
        "https" => true,
        "http" => false,
        _ => return None,
    };
    let page_host = host_of(&page)?;
    let home_host = Url::parse(home).ok().as_ref().and_then(host_of);
    let is_on_its_own_site =
        home_host.is_some_and(|home_host| is_on_the_site_of(&page_host, &home_host));
    (!secure || !is_on_its_own_site).then_some(PageAddress {
        host: page_host,
        secure,
    })
}

const SITE_OF_A_PAGE_WITHOUT_AN_ADDRESS: &str = "Unknown site";

fn site_a_popup_shows(url: Option<&Url>) -> String {
    let origin = url
        .map(Url::origin)
        .filter(|origin| origin.is_tuple())
        .and_then(|origin| Url::parse(&origin.ascii_serialization()).ok());
    match origin
        .as_ref()
        .and_then(|origin| Some((origin.scheme(), host_of(origin)?)))
    {
        Some(("https", host)) => host,
        Some((_, host)) => format!("Not secure: {host}"),
        None => SITE_OF_A_PAGE_WITHOUT_AN_ADDRESS.into(),
    }
}

pub fn popup_title(url: Option<&Url>, page_title: &str) -> String {
    let site = site_a_popup_shows(url);
    let page_title = page_title.trim();
    if page_title.is_empty() {
        site
    } else {
        format!("{site} – {page_title}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn none() -> Vec<String> {
        Vec::new()
    }

    fn taken(ids: &[&str]) -> Vec<String> {
        ids.iter().map(|id| id.to_string()).collect()
    }

    #[test]
    fn adds_https_to_a_bare_domain_and_keeps_paths() {
        assert_eq!(
            home_url_from("netflix.com").as_deref(),
            Some("https://netflix.com/")
        );
        assert_eq!(
            home_url_from("  www.primevideo.com/region/eu  ").as_deref(),
            Some("https://www.primevideo.com/region/eu")
        );
        assert_eq!(
            home_url_from("http://localhost:3000").as_deref(),
            Some("http://localhost:3000/")
        );
    }

    #[test]
    fn drops_the_fragment() {
        assert_eq!(
            home_url_from("https://www.youtube.com/#top").as_deref(),
            Some("https://www.youtube.com/")
        );
    }

    #[test]
    fn refuses_what_is_not_a_web_page() {
        for typed in [
            "",
            "netflix",
            "file:///etc/passwd",
            "javascript:alert(1)",
            "https://user:secret@example.com/",
            "http://tauri.localhost/index.html",
            "ipc.localhost",
        ] {
            assert_eq!(home_url_from(typed), None, "{typed}");
        }
    }

    #[test]
    fn accepts_lowercase_letters_digits_and_inner_dashes() {
        assert_eq!(platform_id_problem("netflix-work-2", &none()), None);
    }

    #[test]
    fn refuses_ids_that_are_empty_malformed_taken_or_vmuxs_own() {
        let too_long = "x".repeat(41);
        for id in [
            "",
            "Netflix",
            "-netflix",
            "netflix-",
            "net flix",
            &too_long,
            "settings",
            "launchpad",
            "add-platform",
        ] {
            assert!(platform_id_problem(id, &none()).is_some(), "{id}");
        }
        assert!(platform_id_problem("netflix", &taken(&["netflix"])).is_some());
    }

    #[test]
    fn names_a_platform_after_its_site_until_its_page_says_otherwise() {
        assert_eq!(
            site_label_of("https://tvplus.com.tr/").as_deref(),
            Some("tvplus")
        );
        assert_eq!(
            provisional_platform_name("https://www.crunchyroll.com/"),
            "Crunchyroll"
        );
    }

    #[test]
    fn tells_platforms_with_the_same_name_apart_by_id() {
        let netflix = Platform {
            id: "netflix".into(),
            name: "Netflix".into(),
            home: "https://www.netflix.com/".into(),
        };
        let work = Platform {
            id: "netflix-work".into(),
            ..netflix.clone()
        };
        let both = [netflix.clone(), work.clone()];
        assert_eq!(
            distinct_platform_name(&work, &both),
            "Netflix (netflix-work)"
        );
        assert_eq!(
            distinct_platform_name(&netflix, std::slice::from_ref(&netflix)),
            "Netflix"
        );
    }

    #[test]
    fn knows_web_addresses() {
        assert!(is_web_address("HTTPS://example.com/"));
        assert!(is_web_address("http://localhost/"));
        assert!(!is_web_address("about:blank"));
        assert!(!is_web_address("chrome-error://chromewebdata/"));
    }

    fn url(text: &str) -> Url {
        Url::parse(text).expect("a url")
    }

    #[test]
    fn knows_the_addresses_vmux_serves_its_own_pages_on() {
        for own in [
            "http://tauri.localhost/index.html#/chrome",
            "https://TAURI.localhost./",
            "http://ipc.localhost/get_state",
            "tauri://localhost/index.html",
        ] {
            assert!(is_one_of_vmuxs_own_addresses(&url(own)), "{own}");
        }
        for other in ["http://localhost:3000/", "https://www.netflix.com/"] {
            assert!(!is_one_of_vmuxs_own_addresses(&url(other)), "{other}");
        }
    }

    #[test]
    fn shows_no_address_while_the_page_stays_on_its_platforms_site() {
        let home = "https://www.netflix.com/";
        for page in [
            "https://www.netflix.com/browse",
            "https://netflix.com/login",
            "https://help.netflix.com/",
        ] {
            assert_eq!(address_worth_showing(home, page), None, "{page}");
        }
    }

    #[test]
    fn shows_the_address_of_a_page_off_its_platforms_site() {
        assert_eq!(
            address_worth_showing(
                "https://www.youtube.com/",
                "https://accounts.google.com/signin"
            ),
            Some(PageAddress {
                host: "accounts.google.com".into(),
                secure: true,
            })
        );
        assert_eq!(
            address_worth_showing(
                "https://www.netflix.com/",
                "https://netflix.com.evil.example/"
            ),
            Some(PageAddress {
                host: "netflix.com.evil.example".into(),
                secure: true,
            })
        );
    }

    #[test]
    fn shows_the_address_of_a_page_that_is_not_secure() {
        assert_eq!(
            address_worth_showing("http://localhost:3000/", "http://localhost:3000/watch"),
            Some(PageAddress {
                host: "localhost".into(),
                secure: false,
            })
        );
        assert_eq!(
            address_worth_showing("https://www.netflix.com/", "about:blank"),
            None
        );
    }

    #[test]
    fn names_the_site_of_a_popup_before_its_own_title() {
        assert_eq!(
            popup_title(
                Some(&url("https://evil.example/")),
                "Sign in - Google Accounts"
            ),
            "evil.example – Sign in - Google Accounts"
        );
        assert_eq!(
            popup_title(Some(&url("http://127.0.0.1:8080/")), " "),
            "Not secure: 127.0.0.1"
        );
        assert_eq!(popup_title(None, "Anything"), "Unknown site – Anything");
    }

    #[test]
    fn knows_homes_on_the_same_site() {
        assert!(homes_on_the_same_site(
            "https://www.netflix.com/",
            "https://netflix.com/browse"
        ));
        assert!(homes_on_the_same_site(
            "https://www.youtube.com/",
            "https://m.youtube.com/"
        ));
        assert!(!homes_on_the_same_site(
            "https://www.netflix.com/",
            "https://www.hulu.com/"
        ));
        assert!(!homes_on_the_same_site(
            "https://netflix.com.evil.example/",
            "https://netflix.com/"
        ));
        assert!(!homes_on_the_same_site("not a url", "https://netflix.com/"));
    }

    #[test]
    fn never_lets_a_popup_without_a_site_pass_for_vmux() {
        assert_eq!(
            popup_title(Some(&url("about:blank")), "vmux"),
            "Unknown site – vmux"
        );
        assert_eq!(
            popup_title(Some(&url("data:text/html,hi")), "Sign in"),
            "Unknown site – Sign in"
        );
    }

    #[test]
    fn names_the_site_a_blob_popup_comes_from() {
        assert_eq!(
            popup_title(Some(&url("blob:https://evil.example/0b6e2c1a")), "Sign in"),
            "evil.example – Sign in"
        );
        assert_eq!(
            popup_title(Some(&url("blob:http://evil.example/0b6e2c1a")), ""),
            "Not secure: evil.example"
        );
    }
}
