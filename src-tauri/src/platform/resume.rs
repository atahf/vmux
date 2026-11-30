use std::collections::{BTreeMap, HashMap};

use tauri::Url;

use crate::platform::{Platform, is_web_address};

const MAX_LABEL_LENGTH: usize = 70;
const START_PAGE_REDIRECTS_SETTLE_WITHIN_MS: u64 = 5000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResumeOffer {
    pub platform_id: String,
    pub url: String,
    pub label: String,
    landed_url: String,
    shown_at: u64,
}

fn address_without_tracking_query_or_trailing_slash(url: &str) -> Option<String> {
    let parsed = Url::parse(url).ok()?;
    Some(format!(
        "{}{}",
        parsed.origin().ascii_serialization(),
        parsed.path().trim_end_matches('/')
    ))
}

pub fn same_page(a: &str, b: &str) -> bool {
    address_without_tracking_query_or_trailing_slash(a)
        .is_some_and(|a| Some(a) == address_without_tracking_query_or_trailing_slash(b))
}

pub fn should_offer_resume(platform: &Platform, previous_url: &str, landed_url: &str) -> bool {
    is_web_address(previous_url)
        && !same_page(previous_url, &platform.home)
        && !same_page(previous_url, landed_url)
}

fn shorten(text: &str) -> String {
    if text.chars().count() <= MAX_LABEL_LENGTH {
        return text.to_string();
    }
    let kept: String = text.chars().take(MAX_LABEL_LENGTH - 1).collect();
    format!("{kept}…")
}

pub fn page_label(url: &str) -> String {
    let Ok(parsed) = Url::parse(url) else {
        return shorten(url);
    };
    let host = parsed.host_str().unwrap_or_default();
    let search = parsed
        .query()
        .filter(|query| !query.is_empty())
        .map(|query| format!("?{query}"))
        .unwrap_or_default();
    shorten(&format!(
        "{}{}{search}",
        host.strip_prefix("www.").unwrap_or(host),
        parsed.path()
    ))
}

#[derive(Default)]
pub struct ResumeOffers {
    remembered: HashMap<String, String>,
    open: HashMap<String, ResumeOffer>,
}

impl ResumeOffers {
    pub fn new(last_urls: BTreeMap<String, String>) -> Self {
        Self {
            remembered: last_urls.into_iter().collect(),
            open: HashMap::new(),
        }
    }

    pub fn get(&self, platform_id: &str) -> Option<&ResumeOffer> {
        self.open.get(platform_id)
    }

    pub fn forget(&mut self, platform_id: &str) {
        self.remembered.remove(platform_id);
    }

    pub fn landed(&mut self, platform: &Platform, landed_url: &str, now: u64) {
        let Some(url) = self.remembered.remove(&platform.id) else {
            return;
        };
        if !should_offer_resume(platform, &url, landed_url) {
            return;
        }
        let label = page_label(&url);
        self.open.insert(
            platform.id.clone(),
            ResumeOffer {
                platform_id: platform.id.clone(),
                url,
                label,
                landed_url: landed_url.to_string(),
                shown_at: now,
            },
        );
    }

    pub fn moved(&mut self, platform_id: &str, url: &str, now: u64) {
        let Some(offer) = self.open.get_mut(platform_id) else {
            return;
        };
        if same_page(url, &offer.landed_url) {
            return;
        }
        let start_page_is_still_redirecting = !same_page(url, &offer.url)
            && now.saturating_sub(offer.shown_at) < START_PAGE_REDIRECTS_SETTLE_WITHIN_MS;
        if start_page_is_still_redirecting {
            offer.landed_url = url.to_string();
            return;
        }
        self.open.remove(platform_id);
    }

    pub fn close(&mut self, platform_id: &str) -> Option<ResumeOffer> {
        self.open.remove(platform_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WATCHED: &str = "https://www.netflix.com/watch/80100172?trackId=1";
    const BROWSE: &str = "https://www.netflix.com/browse";

    fn netflix() -> Platform {
        Platform {
            id: "netflix".into(),
            name: "Netflix".into(),
            home: "https://www.netflix.com/".into(),
        }
    }

    fn offers_after_watching() -> ResumeOffers {
        ResumeOffers::new(BTreeMap::from([("netflix".into(), WATCHED.into())]))
    }

    #[test]
    fn same_page_ignores_tracking_queries_and_trailing_slashes() {
        assert!(same_page("https://www.netflix.com/browse/?jbv=1", BROWSE));
        assert!(!same_page(WATCHED, BROWSE));
        assert!(!same_page("not a url", "not a url"));
    }

    #[test]
    fn offers_the_page_left_last_time_but_not_home_blank_error_or_the_landing_page() {
        let netflix = netflix();
        assert!(should_offer_resume(&netflix, WATCHED, BROWSE));
        assert!(!should_offer_resume(&netflix, &netflix.home, BROWSE));
        assert!(should_offer_resume(
            &netflix,
            "https://example.com/watch",
            BROWSE
        ));
        assert!(!should_offer_resume(&netflix, "about:blank", BROWSE));
        assert!(!should_offer_resume(
            &netflix,
            "chrome-error://chromewebdata/",
            BROWSE
        ));
        assert!(!should_offer_resume(&netflix, WATCHED, WATCHED));
    }

    #[test]
    fn labels_show_the_address_without_www_and_stay_short() {
        assert_eq!(
            page_label("https://www.netflix.com/title/1"),
            "netflix.com/title/1"
        );
        assert_eq!(page_label(WATCHED), "netflix.com/watch/80100172?trackId=1");
        assert_eq!(
            page_label(&format!("https://www.netflix.com/{}", "x".repeat(100)))
                .chars()
                .count(),
            70
        );
    }

    #[test]
    fn offers_the_last_page_once_the_platform_lands_elsewhere() {
        let mut offers = offers_after_watching();
        offers.landed(&netflix(), BROWSE, 0);
        assert_eq!(
            offers.get("netflix").map(|offer| offer.label.as_str()),
            Some("netflix.com/watch/80100172?trackId=1")
        );
    }

    #[test]
    fn follows_start_page_redirects_without_closing_the_offer() {
        let mut offers = offers_after_watching();
        offers.landed(&netflix(), BROWSE, 0);
        offers.moved("netflix", "https://www.netflix.com/browse/my-list", 1000);
        assert!(offers.get("netflix").is_some());
    }

    #[test]
    fn closes_the_offer_when_the_user_goes_somewhere_after_the_redirects_settle() {
        let mut offers = offers_after_watching();
        offers.landed(&netflix(), BROWSE, 0);
        offers.moved("netflix", "https://www.netflix.com/title/2", 10_000);
        assert!(offers.get("netflix").is_none());
    }

    #[test]
    fn offers_nothing_after_the_platform_was_told_to_forget() {
        let mut offers = offers_after_watching();
        offers.forget("netflix");
        offers.landed(&netflix(), BROWSE, 0);
        assert!(offers.get("netflix").is_none());
    }
}
