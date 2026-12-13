use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{AppHandle, Manager, Runtime};

use crate::storage::engine_data::{self, EngineData};
use crate::storage::local_key::{self, KeyStoreOfThisSystem, LOCAL_DATA_KEY, SecretFound};
use crate::storage::lock::{NotUnlocked, UserPresence, UserPresenceOfThisSystem};
use crate::storage::sealed::{self, Key};

const FOLDER_FOR_TESTING: &str = "VMUX_USER_DATA";
const STARTING_STATE_FOR_TESTING: &str = "VMUX_STARTING_STATE";
const WEBVIEW_DATA_FOLDER: &str = "webview";
const LONGEST_PLATFORM_ID: usize = 40;
const SEALED_FILE_EXTENSION: &str = ".sealed";
const HALF_WRITTEN_EXTENSION: &str = "sealed.tmp";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Start {
    AsSaved,
    Afresh,
}

#[derive(Debug, PartialEq, Eq)]
pub enum NotOpened {
    Refused,
    Failed(String),
}

impl From<NotUnlocked> for NotOpened {
    fn from(not_unlocked: NotUnlocked) -> Self {
        match not_unlocked {
            NotUnlocked::Refused => Self::Refused,
            NotUnlocked::Unavailable(reason) => Self::Failed(reason),
        }
    }
}

pub struct Profile {
    folder: PathBuf,
    local_data_key: Key,
    engine_data: Option<EngineData>,
    locked: AtomicBool,
    opens_again_after_exiting: AtomicBool,
    changing_the_lock: Mutex<()>,
}

fn every_secret_name() -> impl Iterator<Item = &'static str> {
    std::iter::once(LOCAL_DATA_KEY).chain(engine_data::SECRET_NAMES.iter().copied())
}

fn must_unlock_first(store: &impl local_key::KeyStore, folder: &Path, start: Start) -> bool {
    start == Start::AsSaved
        && every_secret_name().any(|name| local_key::is_locked(store, name, folder))
}

impl Profile {
    fn folder_of<R: Runtime>(app: &AppHandle<R>) -> Result<PathBuf, String> {
        match std::env::var_os(FOLDER_FOR_TESTING).filter(|path| !path.is_empty()) {
            Some(folder) => Ok(PathBuf::from(folder)),
            None => app
                .path()
                .app_local_data_dir()
                .map_err(|error| error.to_string()),
        }
    }

    pub fn open<R: Runtime>(app: &AppHandle<R>, start: Start) -> Result<Self, NotOpened> {
        let folder = Self::folder_of(app).map_err(NotOpened::Failed)?;
        let store = KeyStoreOfThisSystem;
        let locked = must_unlock_first(&store, &folder, start);
        let unlocking_key = if locked {
            Some(UserPresenceOfThisSystem.unlocking_key(&folder)?)
        } else {
            None
        };
        if start == Start::Afresh {
            UserPresenceOfThisSystem.forget_unlocking_key(&folder);
        }
        let secret_named = |name: &str| -> Result<SecretFound, String> {
            match start {
                Start::AsSaved => local_key::secret(&store, name, &folder, unlocking_key.as_ref()),
                Start::Afresh => local_key::new_secret(&store, name, &folder, None),
            }
        };
        let local_data_key = secret_named(LOCAL_DATA_KEY).map_err(NotOpened::Failed)?.key;
        let engine_data = EngineData::open(&folder, secret_named).map_err(NotOpened::Failed)?;
        Ok(Self {
            folder,
            local_data_key,
            engine_data: Some(engine_data),
            locked: AtomicBool::new(locked),
            opens_again_after_exiting: AtomicBool::new(false),
            changing_the_lock: Mutex::new(()),
        })
    }

    pub fn is_locked(&self) -> bool {
        self.locked.load(Ordering::SeqCst)
    }

    pub fn set_locked(&self, locked: bool) -> Result<(), NotUnlocked> {
        let _changing = self
            .changing_the_lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if locked == self.is_locked() {
            return Ok(());
        }
        let unlocking_key = if locked {
            Some(UserPresenceOfThisSystem.new_unlocking_key(&self.folder)?)
        } else {
            None
        };
        let store = KeyStoreOfThisSystem;
        let engine_secrets = self
            .engine_data
            .as_ref()
            .map(EngineData::secrets)
            .unwrap_or_default();
        let every_secret =
            std::iter::once((LOCAL_DATA_KEY, &self.local_data_key)).chain(engine_secrets);
        for (name, key) in every_secret {
            local_key::keep(&store, name, &self.folder, key, unlocking_key.as_ref())
                .map_err(NotUnlocked::Unavailable)?;
        }
        if !locked {
            UserPresenceOfThisSystem.forget_unlocking_key(&self.folder);
        }
        self.locked.store(locked, Ordering::SeqCst);
        Ok(())
    }

    pub fn open_again_after_vmux_exits(&self) {
        self.opens_again_after_exiting.store(true, Ordering::SeqCst);
    }

    pub fn close_after_vmux_exits(&self) {
        if let Some(engine_data) = &self.engine_data {
            engine_data
                .close_after_vmux_exits(self.opens_again_after_exiting.load(Ordering::SeqCst));
        }
    }

    pub fn webview_data_folder(&self) -> PathBuf {
        self.folder.join(WEBVIEW_DATA_FOLDER)
    }

    pub fn profile_identifier(&self, platform_id: &str) -> [u8; 16] {
        let name = format!("vmux|{}|{platform_id}", self.folder.display());
        *uuid::Uuid::new_v5(&uuid::Uuid::NAMESPACE_URL, name.as_bytes()).as_bytes()
    }

    fn file(&self, name: &str) -> Result<PathBuf, String> {
        if is_profile_file_name(name) {
            Ok(self.folder.join(name))
        } else {
            Err(format!("{name} is not a profile file"))
        }
    }

    pub fn read_sealed(&self, name: &str) -> Option<String> {
        let sealed = fs::read(self.file(name).ok()?).ok()?;
        let opened =
            sealed::open_one_piece(&self.local_data_key, &associated_data_of(name), &sealed)?;
        String::from_utf8(opened.to_vec()).ok()
    }

    pub fn write_sealed(&self, name: &str, text: &str) -> Result<(), String> {
        let file = self.file(name)?;
        let sealed = sealed::seal_into_one_piece(
            &self.local_data_key,
            &associated_data_of(name),
            text.as_bytes(),
        )?;
        write_atomically(&file, &sealed).map_err(|error| error.to_string())
    }

    #[cfg(test)]
    pub fn in_folder_for_testing(folder: PathBuf) -> Self {
        Self {
            folder,
            local_data_key: zeroize::Zeroizing::new([0; sealed::KEY_LENGTH]),
            engine_data: None,
            locked: AtomicBool::new(false),
            opens_again_after_exiting: AtomicBool::new(false),
            changing_the_lock: Mutex::new(()),
        }
    }
}

pub fn starting_state_for_testing() -> Option<String> {
    let file = std::env::var_os(STARTING_STATE_FOR_TESTING).filter(|path| !path.is_empty())?;
    fs::read_to_string(file).ok()
}

fn associated_data_of(name: &str) -> Vec<u8> {
    format!("vmux sealed file|{name}").into_bytes()
}

pub fn is_platform_id(id: &str) -> bool {
    let is_lowercase_letter_digit_or_dash =
        |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
    !id.is_empty()
        && id.len() <= LONGEST_PLATFORM_ID
        && id.chars().all(is_lowercase_letter_digit_or_dash)
        && !id.starts_with('-')
        && !id.ends_with('-')
}

fn is_profile_file_name(name: &str) -> bool {
    name.strip_suffix(SEALED_FILE_EXTENSION)
        .is_some_and(|stem| {
            !stem.is_empty() && stem.chars().all(|c| c.is_ascii_lowercase() || c == '-')
        })
}

fn write_atomically(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let half_written = path.with_extension(HALF_WRITTEN_EXTENSION);
    fs::write(&half_written, bytes)?;
    fs::rename(&half_written, path)
}

#[cfg(test)]
mod tests {
    use zeroize::Zeroizing;

    use super::*;

    struct TestProfile(Profile);

    impl TestProfile {
        fn in_a_new_folder(test: &str, key_byte: u8) -> Self {
            Self::in_folder(folder_for(test), key_byte)
        }

        fn in_folder(folder: PathBuf, key_byte: u8) -> Self {
            Self(Profile {
                folder,
                local_data_key: Zeroizing::new([key_byte; sealed::KEY_LENGTH]),
                engine_data: None,
                locked: AtomicBool::new(false),
                opens_again_after_exiting: AtomicBool::new(false),
                changing_the_lock: Mutex::new(()),
            })
        }
    }

    impl Drop for TestProfile {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0.folder);
        }
    }

    fn folder_for(test: &str) -> PathBuf {
        std::env::temp_dir().join(format!("vmux-profile-test-{test}-{}", std::process::id()))
    }

    #[test]
    fn platform_ids_are_what_the_hub_allows() {
        assert!(is_platform_id("netflix"));
        assert!(is_platform_id("netflix-work-2"));
        assert!(!is_platform_id(""));
        assert!(!is_platform_id("-netflix"));
        assert!(!is_platform_id("netflix-"));
        assert!(!is_platform_id("Netflix"));
        assert!(!is_platform_id("../hub"));
        assert!(!is_platform_id(&"a".repeat(41)));
    }

    #[test]
    fn only_plain_sealed_names_are_profile_files() {
        assert!(is_profile_file_name("hub-state.sealed"));
        assert!(!is_profile_file_name("hub-state.json"));
        assert!(!is_profile_file_name("hub-statesealed"));
        assert!(!is_profile_file_name("../hub-state.sealed"));
        assert!(!is_profile_file_name(".sealed"));
        assert!(!is_profile_file_name("C:\\hub.sealed"));
    }

    #[test]
    fn each_platform_gets_its_own_lasting_browser_profile() {
        let profile = TestProfile::in_folder(PathBuf::from("/profile"), 1);
        let netflix = profile.0.profile_identifier("netflix");
        assert_eq!(netflix, profile.0.profile_identifier("netflix"));
        assert_ne!(netflix, profile.0.profile_identifier("netflix-work"));
    }

    #[test]
    fn writes_replace_the_file_whole_and_read_back() {
        let profile = TestProfile::in_a_new_folder("replace", 1);
        profile
            .0
            .write_sealed("hub-state.sealed", "{\"a\":1}")
            .unwrap();
        profile
            .0
            .write_sealed("hub-state.sealed", "{\"a\":2}")
            .unwrap();
        assert_eq!(
            profile.0.read_sealed("hub-state.sealed").as_deref(),
            Some("{\"a\":2}")
        );
    }

    #[test]
    fn nothing_written_is_plain_text() {
        let profile = TestProfile::in_a_new_folder("plain", 1);
        profile
            .0
            .write_sealed("hub-state.sealed", "{\"home\":\"https://example.com\"}")
            .unwrap();
        let written = fs::read(profile.0.folder.join("hub-state.sealed")).unwrap();
        assert!(!written.windows(7).any(|window| window == b"example"));
    }

    #[test]
    fn another_key_reads_nothing_and_writes_over_it() {
        let folder = folder_for("another-key");
        let before = TestProfile::in_folder(folder.clone(), 1);
        before.0.write_sealed("hub-state.sealed", "old").unwrap();
        let after = TestProfile::in_folder(folder, 2);
        assert_eq!(after.0.read_sealed("hub-state.sealed"), None);
        after.0.write_sealed("hub-state.sealed", "new").unwrap();
        assert_eq!(
            after.0.read_sealed("hub-state.sealed").as_deref(),
            Some("new")
        );
    }

    #[test]
    fn a_file_moved_to_another_name_does_not_open() {
        let profile = TestProfile::in_a_new_folder("moved", 1);
        profile.0.write_sealed("hub-state.sealed", "state").unwrap();
        fs::copy(
            profile.0.folder.join("hub-state.sealed"),
            profile.0.folder.join("favicon-cache.sealed"),
        )
        .unwrap();
        assert_eq!(profile.0.read_sealed("favicon-cache.sealed"), None);
    }

    #[test]
    fn a_changed_file_does_not_open() {
        let profile = TestProfile::in_a_new_folder("changed", 1);
        profile.0.write_sealed("hub-state.sealed", "state").unwrap();
        let file = profile.0.folder.join("hub-state.sealed");
        let mut written = fs::read(&file).unwrap();
        let last = written.len() - 1;
        written[last] ^= 1;
        fs::write(&file, written).unwrap();
        assert_eq!(profile.0.read_sealed("hub-state.sealed"), None);
    }

    #[test]
    fn refuses_names_that_are_not_profile_files() {
        let profile = TestProfile::in_a_new_folder("names", 1);
        assert!(profile.0.write_sealed("../hub-state.sealed", "x").is_err());
        assert_eq!(profile.0.read_sealed("../hub-state.sealed"), None);
    }

    #[derive(Default)]
    struct KeyStoreInMemory(std::cell::RefCell<std::collections::HashMap<String, Vec<u8>>>);

    impl local_key::KeyStore for KeyStoreInMemory {
        fn read(&self, account: &str) -> Result<local_key::SavedKey, String> {
            Ok(self.0.borrow().get(account).cloned().map(Zeroizing::new))
        }

        fn write(&self, account: &str, key: &[u8]) -> Result<(), String> {
            self.0.borrow_mut().insert(account.into(), key.to_vec());
            Ok(())
        }
    }

    #[test]
    fn a_locked_key_means_vmux_must_unlock_before_it_reads_anything() {
        let store = KeyStoreInMemory::default();
        let folder = PathBuf::from("/profile");
        let key = local_key::secret(&store, LOCAL_DATA_KEY, &folder, None)
            .unwrap()
            .key;
        assert!(!must_unlock_first(&store, &folder, Start::AsSaved));
        let unlocking_key = Zeroizing::new([3; sealed::KEY_LENGTH]);
        local_key::keep(&store, LOCAL_DATA_KEY, &folder, &key, Some(&unlocking_key)).unwrap();
        assert!(must_unlock_first(&store, &folder, Start::AsSaved));
        assert!(!must_unlock_first(&store, &folder, Start::Afresh));
        assert!(!must_unlock_first(
            &store,
            &PathBuf::from("/testing"),
            Start::AsSaved
        ));
    }

    #[test]
    fn nothing_saved_means_nothing_to_unlock() {
        let store = KeyStoreInMemory::default();
        assert!(!must_unlock_first(
            &store,
            &PathBuf::from("/profile"),
            Start::AsSaved
        ));
    }
}
