use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::platform::favicon_parse::{favicon_candidates, image_type_from_content, to_data_url};
use crate::web::web_fetch::{FetchedPage, Fetcher};

const REFRESH_AFTER_MS: u64 = 7 * 24 * 60 * 60 * 1000;
const MOST_ICON_ADDRESSES_TRIED: usize = 8;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
struct CacheEntry {
    data_url: String,
    fetched_at: u64,
}

impl CacheEntry {
    fn is_an_image(&self) -> bool {
        self.data_url.starts_with("data:image/")
    }
}

#[derive(Default)]
pub struct Favicons {
    cache: BTreeMap<String, CacheEntry>,
    pending: HashSet<String>,
    forgotten_while_fetching: HashSet<String>,
    unsaved: bool,
}

impl Favicons {
    pub fn read_from(text: Option<&str>) -> Self {
        let saved = crate::storage::state::object_in(text);
        let cache = saved
            .into_iter()
            .filter_map(|(id, entry)| {
                let entry = serde_json::from_value::<CacheEntry>(entry).ok()?;
                entry.is_an_image().then_some((id, entry))
            })
            .collect();
        Self {
            cache,
            ..Self::default()
        }
    }

    pub fn all(&self) -> BTreeMap<String, String> {
        self.cache
            .iter()
            .map(|(id, entry)| (id.clone(), entry.data_url.clone()))
            .collect()
    }

    pub fn has(&self, platform_id: &str) -> bool {
        self.cache.contains_key(platform_id)
    }

    pub fn needs_refresh(&self, platform_id: &str, now: u64) -> bool {
        self.cache
            .get(platform_id)
            .is_none_or(|cached| now.saturating_sub(cached.fetched_at) >= REFRESH_AFTER_MS)
    }

    pub fn start(&mut self, platform_id: &str) -> bool {
        self.pending.insert(platform_id.to_string())
    }

    pub fn finished(&mut self, platform_id: &str, data_url: Option<String>, now: u64) -> bool {
        self.pending.remove(platform_id);
        let was_forgotten = self.forgotten_while_fetching.remove(platform_id);
        let Some(data_url) = data_url.filter(|_| !was_forgotten) else {
            return false;
        };
        let entry = CacheEntry {
            data_url,
            fetched_at: now,
        };
        self.cache.insert(platform_id.to_string(), entry);
        self.unsaved = true;
        true
    }

    pub fn forget(&mut self, platform_id: &str) -> bool {
        if self.pending.contains(platform_id) {
            self.forgotten_while_fetching
                .insert(platform_id.to_string());
        }
        let removed = self.cache.remove(platform_id).is_some();
        self.unsaved |= removed;
        removed
    }

    pub fn take_unsaved_text(&mut self) -> Option<String> {
        if !std::mem::take(&mut self.unsaved) {
            return None;
        }
        serde_json::to_string_pretty(&self.cache).ok()
    }
}

pub fn candidates_on(home: &str, page: Option<&FetchedPage>) -> Vec<String> {
    match page {
        Some(page) => favicon_candidates(&page.text, &page.url),
        None => favicon_candidates("", home),
    }
}

fn worth_trying(candidates: Vec<String>) -> Vec<String> {
    let mut seen = HashSet::new();
    candidates
        .into_iter()
        .filter(|url| seen.insert(url.clone()))
        .take(MOST_ICON_ADDRESSES_TRIED)
        .collect()
}

pub async fn first_image_among(fetcher: &Fetcher, candidates: Vec<String>) -> Option<String> {
    for url in worth_trying(candidates) {
        let Ok(bytes) = fetcher.image(&url).await else {
            continue;
        };
        if let Some(mime) = image_type_from_content(&bytes) {
            return Some(to_data_url(&bytes, mime));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const PNG: &str = "data:image/png;base64,AA==";

    #[test]
    fn keeps_only_saved_images() {
        let saved = r#"{
            "netflix": { "dataUrl": "data:image/png;base64,AA==", "fetchedAt": 1 },
            "evil": { "dataUrl": "javascript:alert(1)", "fetchedAt": 1 },
            "broken": "junk"
        }"#;
        let favicons = Favicons::read_from(Some(saved));
        assert_eq!(favicons.all().keys().collect::<Vec<_>>(), ["netflix"]);
    }

    #[test]
    fn fetches_again_once_a_week_has_passed() {
        let mut favicons = Favicons::default();
        assert!(favicons.needs_refresh("netflix", 0));
        assert!(favicons.start("netflix"));
        assert!(favicons.finished("netflix", Some(PNG.into()), 1000));
        assert!(!favicons.needs_refresh("netflix", 1000 + REFRESH_AFTER_MS - 1));
        assert!(favicons.needs_refresh("netflix", 1000 + REFRESH_AFTER_MS));
    }

    #[test]
    fn fetches_each_platform_once_at_a_time() {
        let mut favicons = Favicons::default();
        assert!(favicons.start("netflix"));
        assert!(!favicons.start("netflix"));
        favicons.finished("netflix", None, 0);
        assert!(favicons.start("netflix"));
    }

    #[test]
    fn drops_an_icon_that_arrives_after_its_platform_was_removed() {
        let mut favicons = Favicons::default();
        favicons.start("netflix");
        favicons.forget("netflix");
        assert!(!favicons.finished("netflix", Some(PNG.into()), 0));
        assert!(!favicons.has("netflix"));
        assert!(favicons.start("netflix"));
        assert!(favicons.finished("netflix", Some(PNG.into()), 0));
        assert!(favicons.has("netflix"));
    }

    #[test]
    fn tries_only_a_few_different_addresses() {
        let many: Vec<String> = (0..40)
            .map(|n| format!("https://example.com/{}.png", n % 20))
            .collect();
        let tried = worth_trying(many);
        assert_eq!(tried.len(), MOST_ICON_ADDRESSES_TRIED);
        assert_eq!(tried[0], "https://example.com/0.png");
        assert_eq!(tried[1], "https://example.com/1.png");
    }

    #[test]
    fn saves_after_each_change() {
        let mut favicons = Favicons::default();
        assert_eq!(favicons.take_unsaved_text(), None);
        favicons.start("netflix");
        favicons.finished("netflix", Some(PNG.into()), 5);
        let saved = favicons.take_unsaved_text().expect("an icon to save");
        assert_eq!(Favicons::read_from(Some(&saved)).all(), favicons.all());
        assert!(favicons.forget("netflix"));
        assert!(favicons.take_unsaved_text().is_some());
    }
}
