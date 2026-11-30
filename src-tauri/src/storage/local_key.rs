use std::path::Path;

use zeroize::Zeroizing;

use crate::storage::sealed::{self, KEY_LENGTH, Key};

pub const SERVICE: &str = "dev.atahf.vmux";
pub const LOCAL_DATA_KEY: &str = "local-data-key";
const LOCKED_FORM_PREFIX: &[u8] = b"locked:";

pub type SavedKey = Option<Zeroizing<Vec<u8>>>;

pub trait KeyStore {
    fn read(&self, account: &str) -> Result<SavedKey, String>;
    fn write(&self, account: &str, key: &[u8]) -> Result<(), String>;
}

pub struct SecretFound {
    pub key: Key,
    #[cfg_attr(windows, allow(dead_code))]
    pub is_new: bool,
}

enum Saved {
    Missing,
    Plain(Key),
    Locked(Vec<u8>),
}

pub fn folder_hash(folder: &Path) -> String {
    let name = format!("vmux|{}", folder.display());
    uuid::Uuid::new_v5(&uuid::Uuid::NAMESPACE_URL, name.as_bytes())
        .simple()
        .to_string()
}

pub fn account_for(secret_name: &str, folder: &Path) -> String {
    format!("{secret_name}/{}", folder_hash(folder))
}

fn key_from(saved: &[u8]) -> Option<Key> {
    let saved: &[u8; KEY_LENGTH] = saved.try_into().ok()?;
    Some(Zeroizing::new(*saved))
}

fn saved(store: &impl KeyStore, account: &str) -> Result<Saved, String> {
    let read = store
        .read(account)
        .map_err(|error| format!("the key could not be read ({error})"))?;
    let Some(bytes) = read else {
        return Ok(Saved::Missing);
    };
    if let Some(key) = key_from(&bytes) {
        return Ok(Saved::Plain(key));
    }
    Ok(match bytes.strip_prefix(LOCKED_FORM_PREFIX) {
        Some(locked) => Saved::Locked(locked.to_vec()),
        None => Saved::Missing,
    })
}

fn locked_form(unlocking_key: &Key, account: &str, key: &Key) -> Result<Vec<u8>, String> {
    let sealed = sealed::seal_into_one_piece(unlocking_key, account.as_bytes(), key.as_slice())?;
    Ok([LOCKED_FORM_PREFIX, &sealed].concat())
}

fn unlocked(unlocking_key: &Key, account: &str, locked: &[u8]) -> Option<Key> {
    key_from(&sealed::open_one_piece(
        unlocking_key,
        account.as_bytes(),
        locked,
    )?)
}

pub fn is_locked(store: &impl KeyStore, secret_name: &str, folder: &Path) -> bool {
    matches!(
        saved(store, &account_for(secret_name, folder)),
        Ok(Saved::Locked(_))
    )
}

pub fn keep(
    store: &impl KeyStore,
    secret_name: &str,
    folder: &Path,
    key: &Key,
    unlocking_key: Option<&Key>,
) -> Result<(), String> {
    let account = account_for(secret_name, folder);
    match unlocking_key {
        None => store.write(&account, key.as_slice()),
        Some(unlocking_key) => store.write(&account, &locked_form(unlocking_key, &account, key)?),
    }
}

pub fn new_secret(
    store: &impl KeyStore,
    secret_name: &str,
    folder: &Path,
    unlocking_key: Option<&Key>,
) -> Result<SecretFound, String> {
    let key = sealed::random_key()?;
    keep(store, secret_name, folder, &key, unlocking_key)
        .map_err(|error| format!("a new {secret_name} could not be kept ({error})"))?;
    Ok(SecretFound { key, is_new: true })
}

pub fn secret(
    store: &impl KeyStore,
    secret_name: &str,
    folder: &Path,
    unlocking_key: Option<&Key>,
) -> Result<SecretFound, String> {
    let account = account_for(secret_name, folder);
    let key = match (saved(store, &account)?, unlocking_key) {
        (Saved::Missing, _) => return new_secret(store, secret_name, folder, unlocking_key),
        (Saved::Plain(key), None) => key,
        (Saved::Plain(key), Some(unlocking_key)) => {
            if let Err(error) = keep(store, secret_name, folder, &key, Some(unlocking_key)) {
                eprintln!("[local key] {secret_name} could not be locked: {error}");
            }
            key
        }
        (Saved::Locked(locked), Some(unlocking_key)) => unlocked(unlocking_key, &account, &locked)
            .ok_or_else(|| format!("the {secret_name} could not be unlocked"))?,
        (Saved::Locked(_), None) => return Err(format!("the {secret_name} is locked")),
    };
    Ok(SecretFound { key, is_new: false })
}

#[cfg(target_os = "macos")]
pub use keychain::Keychain as KeyStoreOfThisSystem;

#[cfg(windows)]
pub use credential_manager::CredentialManager as KeyStoreOfThisSystem;

#[cfg(target_os = "macos")]
pub mod keychain {
    use security_framework::passwords::{
        PasswordOptions, delete_generic_password_options, generic_password,
        set_generic_password_options,
    };
    use zeroize::Zeroizing;

    use super::{KeyStore, SERVICE, SavedKey};

    const ERR_SEC_ITEM_NOT_FOUND: i32 = -25300;

    pub struct Keychain;

    fn item_on_this_mac_only(account: &str) -> PasswordOptions {
        let mut options = PasswordOptions::new_generic_password(SERVICE, account);
        options.set_access_synchronized(Some(false));
        options
    }

    impl Keychain {
        pub fn forget(&self, account: &str) {
            let _ = delete_generic_password_options(item_on_this_mac_only(account));
        }
    }

    impl KeyStore for Keychain {
        fn read(&self, account: &str) -> Result<SavedKey, String> {
            match generic_password(item_on_this_mac_only(account)) {
                Ok(saved) => Ok(Some(Zeroizing::new(saved))),
                Err(error) if error.code() == ERR_SEC_ITEM_NOT_FOUND => Ok(None),
                Err(error) => Err(error.to_string()),
            }
        }

        fn write(&self, account: &str, key: &[u8]) -> Result<(), String> {
            set_generic_password_options(key, item_on_this_mac_only(account))
                .map_err(|error| error.to_string())
        }
    }
}

#[cfg(windows)]
mod credential_manager {
    use windows::Win32::Foundation::ERROR_NOT_FOUND;
    use windows::Win32::Security::Credentials::{
        CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredFree, CredReadW, CredWriteW,
    };
    use windows::core::{PCWSTR, PWSTR};
    use zeroize::{Zeroize, Zeroizing};

    use super::{KeyStore, SERVICE, SavedKey};

    pub struct CredentialManager;

    fn target_name(account: &str) -> Vec<u16> {
        format!("{SERVICE}/{account}")
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect()
    }

    impl KeyStore for CredentialManager {
        fn read(&self, account: &str) -> Result<SavedKey, String> {
            let target = target_name(account);
            let mut credential: *mut CREDENTIALW = std::ptr::null_mut();
            let found = unsafe {
                CredReadW(
                    PCWSTR(target.as_ptr()),
                    CRED_TYPE_GENERIC,
                    None,
                    &mut credential,
                )
            };
            match found {
                Err(error) if error.code() == ERROR_NOT_FOUND.to_hresult() => return Ok(None),
                Err(error) => return Err(error.to_string()),
                Ok(()) if credential.is_null() => return Ok(None),
                Ok(()) => {}
            }
            let saved = unsafe {
                let found = &*credential;
                let key = if found.CredentialBlob.is_null() {
                    Zeroizing::new(Vec::new())
                } else {
                    let blob = std::slice::from_raw_parts_mut(
                        found.CredentialBlob,
                        found.CredentialBlobSize as usize,
                    );
                    let key = Zeroizing::new(blob.to_vec());
                    blob.zeroize();
                    key
                };
                CredFree(credential.cast());
                key
            };
            Ok(Some(saved))
        }

        fn write(&self, account: &str, key: &[u8]) -> Result<(), String> {
            let mut target = target_name(account);
            let mut blob = Zeroizing::new(key.to_vec());
            let credential = CREDENTIALW {
                Type: CRED_TYPE_GENERIC,
                TargetName: PWSTR(target.as_mut_ptr()),
                CredentialBlobSize: blob.len() as u32,
                CredentialBlob: blob.as_mut_ptr(),
                Persist: CRED_PERSIST_LOCAL_MACHINE,
                ..Default::default()
            };
            unsafe { CredWriteW(&credential, 0) }.map_err(|error| error.to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::path::PathBuf;

    use super::*;

    const ENGINE_DATA_PASSWORD: &str = "engine-data-password";

    #[derive(Default)]
    struct KeyStoreInMemory {
        keys: RefCell<HashMap<String, Vec<u8>>>,
        refuses_to_keep_keys: bool,
        refuses_to_be_read: bool,
    }

    impl KeyStore for KeyStoreInMemory {
        fn read(&self, account: &str) -> Result<SavedKey, String> {
            if self.refuses_to_be_read {
                return Err("denied".into());
            }
            Ok(self.keys.borrow().get(account).cloned().map(Zeroizing::new))
        }

        fn write(&self, account: &str, key: &[u8]) -> Result<(), String> {
            if self.refuses_to_keep_keys {
                return Err("refused".into());
            }
            self.keys.borrow_mut().insert(account.into(), key.to_vec());
            Ok(())
        }
    }

    fn unlocking_key_of(byte: u8) -> Key {
        Zeroizing::new([byte; KEY_LENGTH])
    }

    fn local_data_key(store: &KeyStoreInMemory, folder: &Path, unlocking_key: Option<&Key>) -> Key {
        secret(store, LOCAL_DATA_KEY, folder, unlocking_key)
            .unwrap()
            .key
    }

    fn lock(store: &KeyStoreInMemory, folder: &Path, key: &Key, unlocking_key: &Key) {
        keep(store, LOCAL_DATA_KEY, folder, key, Some(unlocking_key)).unwrap();
    }

    #[test]
    fn makes_a_key_once_and_reads_it_back_later() {
        let store = KeyStoreInMemory::default();
        let folder = PathBuf::from("/profile");
        let first = secret(&store, LOCAL_DATA_KEY, &folder, None).unwrap();
        let second = secret(&store, LOCAL_DATA_KEY, &folder, None).unwrap();
        assert!(first.is_new);
        assert!(!second.is_new);
        assert_eq!(*first.key, *second.key);
        assert_eq!(store.keys.borrow().len(), 1);
    }

    #[test]
    fn each_data_folder_and_secret_gets_its_own_key() {
        let store = KeyStoreInMemory::default();
        let profile = PathBuf::from("/profile");
        let real = local_data_key(&store, &profile, None);
        let testing = local_data_key(&store, &PathBuf::from("/testing"), None);
        let password = secret(&store, ENGINE_DATA_PASSWORD, &profile, None)
            .unwrap()
            .key;
        assert_ne!(*real, *testing);
        assert_ne!(*real, *password);
        assert_eq!(store.keys.borrow().len(), 3);
    }

    #[test]
    fn replaces_a_key_that_is_not_a_key() {
        let store = KeyStoreInMemory::default();
        let folder = PathBuf::from("/profile");
        let account = account_for(LOCAL_DATA_KEY, &folder);
        store.keys.borrow_mut().insert(account.clone(), vec![7; 5]);
        let found = secret(&store, LOCAL_DATA_KEY, &folder, None).unwrap();
        assert!(found.is_new);
        assert_eq!(
            store.keys.borrow()[&account].as_slice(),
            found.key.as_slice()
        );
    }

    #[test]
    fn gives_no_key_it_could_not_keep() {
        let store = KeyStoreInMemory {
            refuses_to_keep_keys: true,
            ..Default::default()
        };
        assert!(secret(&store, LOCAL_DATA_KEY, &PathBuf::from("/profile"), None).is_err());
    }

    #[test]
    fn leaves_the_saved_key_alone_when_it_cannot_be_read() {
        let folder = PathBuf::from("/profile");
        let mut store = KeyStoreInMemory::default();
        let saved = local_data_key(&store, &folder, None);
        store.refuses_to_be_read = true;
        assert!(secret(&store, LOCAL_DATA_KEY, &folder, None).is_err());
        assert_eq!(
            store.keys.borrow()[&account_for(LOCAL_DATA_KEY, &folder)].as_slice(),
            saved.as_slice()
        );
    }

    #[test]
    fn the_account_names_no_folder() {
        let account = account_for(LOCAL_DATA_KEY, &PathBuf::from("C:\\Users\\someone\\vmux"));
        assert!(account.starts_with("local-data-key/"));
        assert!(!account.contains("someone"));
    }

    #[test]
    fn a_locked_key_is_kept_only_in_its_locked_form() {
        let store = KeyStoreInMemory::default();
        let folder = PathBuf::from("/profile");
        let key = local_data_key(&store, &folder, None);
        lock(&store, &folder, &key, &unlocking_key_of(9));
        let kept = store.keys.borrow()[&account_for(LOCAL_DATA_KEY, &folder)].clone();
        assert!(kept.starts_with(LOCKED_FORM_PREFIX));
        assert!(
            !kept
                .windows(KEY_LENGTH)
                .any(|window| window == key.as_slice())
        );
        assert!(is_locked(&store, LOCAL_DATA_KEY, &folder));
    }

    #[test]
    fn the_unlocking_key_opens_a_locked_key() {
        let store = KeyStoreInMemory::default();
        let folder = PathBuf::from("/profile");
        let key = local_data_key(&store, &folder, None);
        lock(&store, &folder, &key, &unlocking_key_of(9));
        let found = secret(&store, LOCAL_DATA_KEY, &folder, Some(&unlocking_key_of(9))).unwrap();
        assert!(!found.is_new);
        assert_eq!(*found.key, *key);
    }

    #[test]
    fn another_unlocking_key_opens_nothing_and_changes_nothing() {
        let store = KeyStoreInMemory::default();
        let folder = PathBuf::from("/profile");
        let key = local_data_key(&store, &folder, None);
        lock(&store, &folder, &key, &unlocking_key_of(9));
        assert!(secret(&store, LOCAL_DATA_KEY, &folder, Some(&unlocking_key_of(8))).is_err());
        let found = secret(&store, LOCAL_DATA_KEY, &folder, Some(&unlocking_key_of(9))).unwrap();
        assert_eq!(*found.key, *key);
    }

    #[test]
    fn a_locked_key_moved_to_another_account_does_not_open() {
        let store = KeyStoreInMemory::default();
        let folder = PathBuf::from("/profile");
        let key = local_data_key(&store, &folder, None);
        lock(&store, &folder, &key, &unlocking_key_of(9));
        let locked = store.keys.borrow()[&account_for(LOCAL_DATA_KEY, &folder)].clone();
        store
            .keys
            .borrow_mut()
            .insert(account_for(ENGINE_DATA_PASSWORD, &folder), locked);
        let found = secret(
            &store,
            ENGINE_DATA_PASSWORD,
            &folder,
            Some(&unlocking_key_of(9)),
        );
        assert!(found.is_err());
    }

    #[test]
    fn without_unlocking_a_locked_key_is_not_used_or_replaced() {
        let store = KeyStoreInMemory::default();
        let folder = PathBuf::from("/profile");
        let key = local_data_key(&store, &folder, None);
        lock(&store, &folder, &key, &unlocking_key_of(9));
        assert!(secret(&store, LOCAL_DATA_KEY, &folder, None).is_err());
        assert!(is_locked(&store, LOCAL_DATA_KEY, &folder));
    }

    #[test]
    fn a_plain_key_found_while_unlocked_is_kept_locked_from_then_on() {
        let store = KeyStoreInMemory::default();
        let folder = PathBuf::from("/profile");
        let key = local_data_key(&store, &folder, None);
        let found = secret(&store, LOCAL_DATA_KEY, &folder, Some(&unlocking_key_of(9))).unwrap();
        assert_eq!(*found.key, *key);
        assert!(is_locked(&store, LOCAL_DATA_KEY, &folder));
    }

    #[test]
    fn turning_the_lock_off_keeps_the_key_plain_again() {
        let store = KeyStoreInMemory::default();
        let folder = PathBuf::from("/profile");
        let key = local_data_key(&store, &folder, None);
        lock(&store, &folder, &key, &unlocking_key_of(9));
        keep(&store, LOCAL_DATA_KEY, &folder, &key, None).unwrap();
        assert!(!is_locked(&store, LOCAL_DATA_KEY, &folder));
        assert_eq!(*local_data_key(&store, &folder, None), *key);
    }

    #[test]
    fn a_new_secret_replaces_the_saved_one() {
        let store = KeyStoreInMemory::default();
        let folder = PathBuf::from("/profile");
        let key = local_data_key(&store, &folder, None);
        lock(&store, &folder, &key, &unlocking_key_of(9));
        let fresh = new_secret(&store, LOCAL_DATA_KEY, &folder, None).unwrap();
        assert!(!is_locked(&store, LOCAL_DATA_KEY, &folder));
        assert_eq!(*local_data_key(&store, &folder, None), *fresh.key);
    }
}
