use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

pub const ACTIVE_PLATFORM_ID: &str = "activePlatformId";
pub const LAST_URL: &str = "lastUrl";
pub const WINDOW: &str = "window";
pub const HIDDEN_PLATFORM_IDS: &str = "hiddenPlatformIds";
pub const UPDATE_AUTOMATICALLY: &str = "updateAutomatically";
pub const RESUME_WHERE_LEFT_OFF: &str = "resumeWhereLeftOff";
pub const SIGN_OUT_ON_QUIT_PLATFORM_IDS: &str = "signOutOnQuitPlatformIds";
pub const PLATFORM_IDS_STILL_TO_SIGN_OUT: &str = "platformIdsStillToSignOut";
pub const PLATFORMS: &str = "platforms";

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq)]
pub struct WindowState {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub x: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub y: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<f64>,
    #[serde(default)]
    pub maximized: bool,
}

pub fn object_in(text: Option<&str>) -> Map<String, Value> {
    match text.map(serde_json::from_str::<Value>) {
        Some(Ok(Value::Object(object))) => object,
        _ => Map::new(),
    }
}

#[derive(Default)]
pub struct StateStore {
    data: Map<String, Value>,
    unsaved: bool,
}

impl StateStore {
    pub fn read_from(text: Option<&str>) -> Self {
        Self {
            data: object_in(text),
            unsaved: false,
        }
    }

    pub fn raw(&self, key: &str) -> Option<&Value> {
        self.data.get(key)
    }

    pub fn text(&self, key: &str) -> Option<&str> {
        self.raw(key).and_then(Value::as_str)
    }

    pub fn flag(&self, key: &str) -> Option<bool> {
        self.raw(key).and_then(Value::as_bool)
    }

    pub fn texts_by_platform(&self, key: &str) -> BTreeMap<String, String> {
        let Some(Value::Object(saved)) = self.raw(key) else {
            return BTreeMap::new();
        };
        saved
            .iter()
            .filter_map(|(id, value)| Some((id.clone(), value.as_str()?.to_string())))
            .collect()
    }

    pub fn known_platform_ids_listed_under(&self, key: &str, known_ids: &[String]) -> Vec<String> {
        let Some(Value::Array(listed)) = self.raw(key) else {
            return Vec::new();
        };
        let listed: HashSet<&str> = listed.iter().filter_map(Value::as_str).collect();
        known_ids
            .iter()
            .filter(|id| listed.contains(id.as_str()))
            .cloned()
            .collect()
    }

    pub fn list_platform_under(
        &mut self,
        key: &str,
        platform_id: &str,
        listed: bool,
        known_ids: &[String],
    ) {
        let already_listed = self.known_platform_ids_listed_under(key, known_ids);
        let still_listed: Vec<&String> = known_ids
            .iter()
            .filter(|id| {
                if id.as_str() == platform_id {
                    listed
                } else {
                    already_listed.contains(id)
                }
            })
            .collect();
        self.set(key, still_listed);
    }

    pub fn window(&self) -> WindowState {
        self.raw(WINDOW)
            .and_then(|saved| WindowState::deserialize(saved).ok())
            .unwrap_or_default()
    }

    pub fn set(&mut self, key: &str, value: impl Serialize) {
        let value = serde_json::to_value(value).unwrap_or(Value::Null);
        if self.data.get(key) == Some(&value) {
            return;
        }
        self.data.insert(key.to_string(), value);
        self.unsaved = true;
    }

    pub fn remove(&mut self, key: &str) {
        if self.data.remove(key).is_some() {
            self.unsaved = true;
        }
    }

    pub fn set_for_platform(&mut self, key: &str, platform_id: &str, value: Option<&str>) {
        let mut by_platform = self.texts_by_platform(key);
        match value {
            Some(value) => by_platform.insert(platform_id.to_string(), value.to_string()),
            None => by_platform.remove(platform_id),
        };
        self.set(key, by_platform);
    }

    pub fn take_unsaved_text(&mut self) -> Option<String> {
        if !self.unsaved {
            return None;
        }
        self.unsaved = false;
        serde_json::to_string_pretty(&self.data).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_nothing_from_a_missing_or_broken_file() {
        assert!(StateStore::read_from(None).raw(PLATFORMS).is_none());
        assert!(
            StateStore::read_from(Some("not json"))
                .raw(PLATFORMS)
                .is_none()
        );
        assert!(
            StateStore::read_from(Some("[1, 2]"))
                .raw(PLATFORMS)
                .is_none()
        );
    }

    #[test]
    fn saves_only_after_something_changed() {
        let mut store = StateStore::read_from(Some(r#"{"activePlatformId":"netflix"}"#));
        assert_eq!(store.take_unsaved_text(), None);
        store.set(ACTIVE_PLATFORM_ID, "netflix");
        assert_eq!(store.take_unsaved_text(), None);
        store.set(ACTIVE_PLATFORM_ID, "youtube");
        let saved = store.take_unsaved_text().expect("a change to save");
        assert_eq!(
            StateStore::read_from(Some(&saved)).text(ACTIVE_PLATFORM_ID),
            Some("youtube")
        );
        assert_eq!(store.take_unsaved_text(), None);
    }

    #[test]
    fn keeps_one_value_per_platform() {
        let mut store = StateStore::default();
        store.set_for_platform(LAST_URL, "netflix", Some("https://www.netflix.com/browse"));
        store.set_for_platform(LAST_URL, "youtube", Some("https://www.youtube.com/"));
        store.set_for_platform(LAST_URL, "netflix", None);
        assert_eq!(
            store
                .texts_by_platform(LAST_URL)
                .into_iter()
                .collect::<Vec<_>>(),
            vec![(
                "youtube".to_string(),
                "https://www.youtube.com/".to_string()
            )]
        );
    }

    #[test]
    fn lists_only_known_platforms_in_their_own_order() {
        let known = [
            "netflix".to_string(),
            "youtube".to_string(),
            "max".to_string(),
        ];
        let mut store = StateStore::read_from(Some(
            r#"{"signOutOnQuitPlatformIds":["max","gone","netflix",3]}"#,
        ));
        assert_eq!(
            store.known_platform_ids_listed_under(SIGN_OUT_ON_QUIT_PLATFORM_IDS, &known),
            vec!["netflix".to_string(), "max".to_string()]
        );
        store.list_platform_under(SIGN_OUT_ON_QUIT_PLATFORM_IDS, "youtube", true, &known);
        store.list_platform_under(SIGN_OUT_ON_QUIT_PLATFORM_IDS, "netflix", false, &known);
        store.list_platform_under(SIGN_OUT_ON_QUIT_PLATFORM_IDS, "gone", true, &known);
        assert_eq!(
            store.known_platform_ids_listed_under(SIGN_OUT_ON_QUIT_PLATFORM_IDS, &known),
            vec!["youtube".to_string(), "max".to_string()]
        );
        assert_eq!(
            store
                .raw(SIGN_OUT_ON_QUIT_PLATFORM_IDS)
                .and_then(Value::as_array)
                .map(Vec::len),
            Some(2)
        );
    }

    #[test]
    fn removes_a_key_and_saves_that() {
        let mut store = StateStore::read_from(Some(r#"{"lastUrl":{"netflix":"https://a.b/"}}"#));
        store.remove(LAST_URL);
        assert!(store.raw(LAST_URL).is_none());
        assert_eq!(store.take_unsaved_text().as_deref(), Some("{}"));
        store.remove(LAST_URL);
        assert_eq!(store.take_unsaved_text(), None);
    }

    #[test]
    fn reads_the_window_it_saved() {
        let mut store = StateStore::default();
        let window = WindowState {
            x: Some(10.0),
            y: Some(20.0),
            width: Some(1280.0),
            height: Some(800.0),
            maximized: true,
        };
        store.set(WINDOW, window);
        assert_eq!(store.window(), window);
        assert_eq!(StateStore::default().window(), WindowState::default());
    }
}
