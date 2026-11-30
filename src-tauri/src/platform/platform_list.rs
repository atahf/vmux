use serde_json::Value;

use crate::platform::platform_visibility::rearranged_among_their_own_slots;
use crate::platform::{
    MAX_PLATFORM_NAME_LENGTH, Platform, home_url_from, platform_id_problem,
    provisional_platform_name,
};

pub fn tidy_name(name: &str) -> String {
    name.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(MAX_PLATFORM_NAME_LENGTH)
        .collect()
}

fn as_platform(saved: &Value, taken_ids: &[String]) -> Option<Platform> {
    let id = saved.get("id")?.as_str()?;
    let home = home_url_from(saved.get("home")?.as_str()?)?;
    if platform_id_problem(id, taken_ids).is_some() {
        return None;
    }
    let name = saved
        .get("name")
        .and_then(Value::as_str)
        .map(tidy_name)
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| provisional_platform_name(&home));
    Some(Platform {
        id: id.to_string(),
        name,
        home,
    })
}

pub fn platforms_as_saved(saved: Option<&Value>) -> Vec<Platform> {
    let mut platforms: Vec<Platform> = Vec::new();
    for item in saved.and_then(Value::as_array).into_iter().flatten() {
        let taken: Vec<String> = platforms
            .iter()
            .map(|platform| platform.id.clone())
            .collect();
        if let Some(platform) = as_platform(item, &taken) {
            platforms.push(platform);
        }
    }
    platforms
}

#[derive(Default)]
pub struct PlatformList {
    platforms: Vec<Platform>,
}

impl PlatformList {
    pub fn as_saved(saved: Option<&Value>) -> Self {
        Self {
            platforms: platforms_as_saved(saved),
        }
    }

    pub fn all(&self) -> &[Platform] {
        &self.platforms
    }

    pub fn ids(&self) -> Vec<String> {
        self.platforms
            .iter()
            .map(|platform| platform.id.clone())
            .collect()
    }

    pub fn find(&self, id: &str) -> Option<&Platform> {
        self.platforms.iter().find(|platform| platform.id == id)
    }

    pub fn add(&mut self, typed_home: &str, id: &str) -> Result<Platform, String> {
        let home = home_url_from(typed_home)
            .ok_or_else(|| "Enter a web address, such as example.com.".to_string())?;
        if let Some(problem) = platform_id_problem(id, &self.ids()) {
            return Err(problem);
        }
        let added = Platform {
            id: id.to_string(),
            name: provisional_platform_name(&home),
            home,
        };
        self.platforms.push(added.clone());
        Ok(added)
    }

    pub fn rename(&mut self, id: &str, name: &str) -> bool {
        let tidied = tidy_name(name);
        let Some(platform) = self.platforms.iter_mut().find(|platform| platform.id == id) else {
            return false;
        };
        if tidied.is_empty() || tidied == platform.name {
            return false;
        }
        platform.name = tidied;
        true
    }

    pub fn remove(&mut self, id: &str) -> bool {
        let before = self.platforms.len();
        self.platforms.retain(|platform| platform.id != id);
        self.platforms.len() != before
    }

    pub fn reorder(&mut self, submitted: &[String]) {
        let order = rearranged_among_their_own_slots(&self.ids(), submitted);
        self.platforms = order
            .iter()
            .filter_map(|id| self.find(id).cloned())
            .collect();
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn platform(id: &str, name: &str, home: &str) -> Platform {
        Platform {
            id: id.into(),
            name: name.into(),
            home: home.into(),
        }
    }

    #[test]
    fn starts_empty_on_a_new_profile() {
        assert!(PlatformList::as_saved(None).all().is_empty());
    }

    #[test]
    fn reads_back_what_it_saved() {
        let mut list = PlatformList::default();
        list.add("netflix.com", "netflix").unwrap();
        let saved = serde_json::to_value(list.all()).unwrap();
        assert_eq!(PlatformList::as_saved(Some(&saved)).ids(), vec!["netflix"]);
    }

    #[test]
    fn adds_several_accounts_of_one_site_under_their_own_ids() {
        let mut list = PlatformList::default();
        assert_eq!(
            list.add("netflix.com", "netflix"),
            Ok(platform("netflix", "Netflix", "https://netflix.com/"))
        );
        assert!(list.add("https://www.netflix.com/", "netflix-work").is_ok());
        assert_eq!(
            list.add("netflix.com", "netflix"),
            Err("Another platform already uses “netflix”.".to_string())
        );
        assert!(list.add("not a site", "other").is_err());
        assert_eq!(list.ids(), vec!["netflix", "netflix-work"]);
    }

    #[test]
    fn renames_reorders_and_removes() {
        let mut list = PlatformList::default();
        list.add("netflix.com", "netflix").unwrap();
        list.add("youtube.com", "youtube").unwrap();
        assert!(list.rename("netflix", "  Netflix   Work "));
        assert!(!list.rename("netflix", ""));
        assert_eq!(
            list.find("netflix").map(|found| found.name.as_str()),
            Some("Netflix Work")
        );
        list.reorder(&["youtube".to_string(), "netflix".to_string()]);
        assert_eq!(list.ids(), vec!["youtube", "netflix"]);
        assert!(list.remove("youtube"));
        assert!(!list.remove("youtube"));
        assert_eq!(list.ids(), vec!["netflix"]);
    }

    #[test]
    fn skips_saved_entries_that_are_broken_or_repeat_an_id() {
        let saved = json!([
            { "id": "netflix", "name": "Netflix", "home": "https://www.netflix.com/" },
            { "id": "netflix", "name": "Again", "home": "https://www.netflix.com/" },
            { "id": "Bad Id", "name": "x", "home": "https://x.example/" },
            { "id": "nohome", "name": "x" },
            { "id": "unnamed", "home": "https://www.twitch.tv/" },
            "junk",
        ]);
        assert_eq!(
            platforms_as_saved(Some(&saved)),
            vec![
                platform("netflix", "Netflix", "https://www.netflix.com/"),
                platform("unnamed", "Twitch", "https://www.twitch.tv/"),
            ]
        );
        assert!(platforms_as_saved(Some(&json!({ "not": "a list" }))).is_empty());
    }
}
