use std::path::Path;

use crate::storage::sealed::Key;

#[derive(Debug, PartialEq, Eq)]
pub enum NotUnlocked {
    Refused,
    Unavailable(String),
}

pub trait UserPresence {
    fn unlocking_key(&self, folder: &Path) -> Result<Key, NotUnlocked>;
    fn new_unlocking_key(&self, folder: &Path) -> Result<Key, NotUnlocked>;
    fn forget_unlocking_key(&self, folder: &Path);
}

#[cfg(any(windows, test))]
pub fn unlocking_key_from_signature(signature: &[u8]) -> Key {
    let mut key = zeroize::Zeroizing::new([0; crate::storage::sealed::KEY_LENGTH]);
    hkdf::Hkdf::<sha2::Sha256>::new(Some(b"vmux unlocking key"), signature)
        .expand(b"vmux local secrets", key.as_mut_slice())
        .expect("32 bytes is a length HKDF-SHA256 can give");
    key
}

#[cfg(any(windows, test))]
pub fn challenge_for(folder: &Path) -> Vec<u8> {
    format!(
        "vmux unlock challenge|{}",
        crate::storage::local_key::folder_hash(folder)
    )
    .into_bytes()
}

#[cfg(windows)]
pub use windows_hello::WindowsHello as UserPresenceOfThisSystem;

#[cfg(target_os = "macos")]
pub use touch_id_or_password::TouchIdOrPassword as UserPresenceOfThisSystem;

#[cfg(windows)]
mod windows_hello {
    use std::path::Path;
    use std::time::Duration;

    use windows::Security::Credentials::{
        KeyCredential, KeyCredentialCreationOption, KeyCredentialManager,
        KeyCredentialRetrievalResult, KeyCredentialStatus,
    };
    use windows::Security::Cryptography::CryptographicBuffer;
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, SetForegroundWindow};
    use windows::core::{Array, HSTRING, PCWSTR, w};
    use zeroize::Zeroize;

    use super::{NotUnlocked, UserPresence, challenge_for, unlocking_key_from_signature};
    use crate::storage::local_key::{SERVICE, folder_hash};
    use crate::storage::sealed::Key;

    const LOOKS_FOR_THE_HELLO_DIALOG_TIMES: u32 = 50;
    const LOOKS_FOR_THE_HELLO_DIALOG_EVERY: Duration = Duration::from_millis(100);

    pub struct WindowsHello;

    fn hello_key_name(folder: &Path) -> HSTRING {
        HSTRING::from(format!("{SERVICE}.unlock.{}", folder_hash(folder)))
    }

    fn unavailable(error: windows::core::Error) -> NotUnlocked {
        NotUnlocked::Unavailable(format!("Windows Hello failed: {}", error.message()))
    }

    fn not_unlocked(status: KeyCredentialStatus) -> NotUnlocked {
        match status {
            KeyCredentialStatus::UserCanceled | KeyCredentialStatus::UserPrefersPassword => {
                NotUnlocked::Refused
            }
            KeyCredentialStatus::NotFound => {
                NotUnlocked::Unavailable("the Windows Hello key that unlocks vmux is gone".into())
            }
            KeyCredentialStatus::SecurityDeviceLocked => NotUnlocked::Unavailable(
                "the security chip that holds Windows Hello keys is locked for now".into(),
            ),
            other => NotUnlocked::Unavailable(format!("Windows Hello answered {}", other.0)),
        }
    }

    fn hello_is_set_up() -> Result<(), NotUnlocked> {
        let supported = KeyCredentialManager::IsSupportedAsync()
            .and_then(|asked| asked.join())
            .map_err(unavailable)?;
        if supported {
            Ok(())
        } else {
            Err(NotUnlocked::Unavailable(
                "Windows Hello is not set up on this PC".into(),
            ))
        }
    }

    fn bring_the_hello_dialog_forward() {
        std::thread::spawn(|| {
            for _ in 0..LOOKS_FOR_THE_HELLO_DIALOG_TIMES {
                let dialog =
                    unsafe { FindWindowW(w!("Credential Dialog Xaml Host"), PCWSTR::null()) };
                if let Ok(dialog) = dialog
                    && !dialog.is_invalid()
                {
                    let _ = unsafe { SetForegroundWindow(dialog) };
                    return;
                }
                std::thread::sleep(LOOKS_FOR_THE_HELLO_DIALOG_EVERY);
            }
        });
    }

    fn unlocking_key_signed_by(
        credential: &KeyCredential,
        folder: &Path,
    ) -> Result<Key, NotUnlocked> {
        let challenge = CryptographicBuffer::CreateFromByteArray(&challenge_for(folder))
            .map_err(unavailable)?;
        let asked = credential
            .RequestSignAsync(&challenge)
            .map_err(unavailable)?;
        bring_the_hello_dialog_forward();
        let signed = asked.join().map_err(unavailable)?;
        let status = signed.Status().map_err(unavailable)?;
        if status != KeyCredentialStatus::Success {
            return Err(not_unlocked(status));
        }
        let mut signature = Array::<u8>::new();
        CryptographicBuffer::CopyToByteArray(
            &signed.Result().map_err(unavailable)?,
            &mut signature,
        )
        .map_err(unavailable)?;
        let key = unlocking_key_from_signature(&signature);
        signature.zeroize();
        Ok(key)
    }

    fn credential_from(
        retrieved: windows::core::Result<KeyCredentialRetrievalResult>,
    ) -> Result<KeyCredential, NotUnlocked> {
        let retrieved = retrieved.map_err(unavailable)?;
        let status = retrieved.Status().map_err(unavailable)?;
        if status != KeyCredentialStatus::Success {
            return Err(not_unlocked(status));
        }
        retrieved.Credential().map_err(unavailable)
    }

    impl UserPresence for WindowsHello {
        fn unlocking_key(&self, folder: &Path) -> Result<Key, NotUnlocked> {
            hello_is_set_up()?;
            let credential = credential_from(
                KeyCredentialManager::OpenAsync(&hello_key_name(folder)).and_then(|asked| {
                    bring_the_hello_dialog_forward();
                    asked.join()
                }),
            )?;
            unlocking_key_signed_by(&credential, folder)
        }

        fn new_unlocking_key(&self, folder: &Path) -> Result<Key, NotUnlocked> {
            hello_is_set_up()?;
            let credential = credential_from(
                KeyCredentialManager::RequestCreateAsync(
                    &hello_key_name(folder),
                    KeyCredentialCreationOption::ReplaceExisting,
                )
                .and_then(|asked| {
                    bring_the_hello_dialog_forward();
                    asked.join()
                }),
            )?;
            unlocking_key_signed_by(&credential, folder)
        }

        fn forget_unlocking_key(&self, folder: &Path) {
            let _ = KeyCredentialManager::DeleteAsync(&hello_key_name(folder))
                .and_then(|asked| asked.join());
        }
    }
}

#[cfg(target_os = "macos")]
mod touch_id_or_password {
    use std::path::Path;
    use std::sync::mpsc;

    use block2::RcBlock;
    use objc2::runtime::Bool;
    use objc2_foundation::{NSError, NSString};
    use objc2_local_authentication::{LAContext, LAPolicy};

    use super::{NotUnlocked, UserPresence};
    use crate::storage::local_key::keychain::Keychain;
    use crate::storage::local_key::{self, KeyStore};
    use crate::storage::sealed::{self, KEY_LENGTH, Key};

    const UNLOCKING_KEY: &str = "unlocking-key";
    const USER_CANCELLED: isize = -2;
    const SYSTEM_CANCELLED: isize = -4;
    const APP_CANCELLED: isize = -9;

    pub struct TouchIdOrPassword;

    fn reason_from(error: &NSError) -> NotUnlocked {
        match error.code() {
            USER_CANCELLED | SYSTEM_CANCELLED | APP_CANCELLED => NotUnlocked::Refused,
            _ => NotUnlocked::Unavailable(error.localizedDescription().to_string()),
        }
    }

    fn the_owner_is_here(reason: &str) -> Result<(), NotUnlocked> {
        let context = unsafe { LAContext::new() };
        unsafe { context.canEvaluatePolicy_error(LAPolicy::DeviceOwnerAuthentication) }
            .map_err(|error| reason_from(&error))?;
        let (answer, answered) = mpsc::channel();
        let reply = RcBlock::new(move |success: Bool, error: *mut NSError| {
            let outcome = if success.as_bool() {
                Ok(())
            } else {
                match unsafe { error.as_ref() } {
                    Some(error) => Err(reason_from(error)),
                    None => Err(NotUnlocked::Refused),
                }
            };
            let _ = answer.send(outcome);
        });
        unsafe {
            context.evaluatePolicy_localizedReason_reply(
                LAPolicy::DeviceOwnerAuthentication,
                &NSString::from_str(reason),
                &reply,
            );
        }
        answered.recv().unwrap_or(Err(NotUnlocked::Refused))
    }

    impl UserPresence for TouchIdOrPassword {
        fn unlocking_key(&self, folder: &Path) -> Result<Key, NotUnlocked> {
            the_owner_is_here("open vmux")?;
            let saved = Keychain
                .read(&local_key::account_for(UNLOCKING_KEY, folder))
                .map_err(NotUnlocked::Unavailable)?;
            let key = saved.and_then(|saved| {
                let saved: &[u8; KEY_LENGTH] = saved.as_slice().try_into().ok()?;
                Some(zeroize::Zeroizing::new(*saved))
            });
            key.ok_or_else(|| NotUnlocked::Unavailable("the key that unlocks vmux is gone".into()))
        }

        fn new_unlocking_key(&self, folder: &Path) -> Result<Key, NotUnlocked> {
            the_owner_is_here("lock vmux")?;
            let key = sealed::random_key().map_err(NotUnlocked::Unavailable)?;
            Keychain
                .write(
                    &local_key::account_for(UNLOCKING_KEY, folder),
                    key.as_slice(),
                )
                .map_err(NotUnlocked::Unavailable)?;
            Ok(key)
        }

        fn forget_unlocking_key(&self, folder: &Path) {
            Keychain.forget(&local_key::account_for(UNLOCKING_KEY, folder));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    #[test]
    fn the_same_signature_gives_the_same_unlocking_key() {
        let signature = [5u8; 256];
        assert_eq!(
            *unlocking_key_from_signature(&signature),
            *unlocking_key_from_signature(&signature)
        );
    }

    #[test]
    fn another_signature_gives_another_unlocking_key() {
        let mut other = [5u8; 256];
        other[255] ^= 1;
        assert_ne!(
            *unlocking_key_from_signature(&[5u8; 256]),
            *unlocking_key_from_signature(&other)
        );
    }

    #[test]
    fn the_unlocking_key_is_not_the_signature() {
        let signature = [5u8; 256];
        let key = unlocking_key_from_signature(&signature);
        assert!(!signature.windows(8).any(|window| window == &key[..8]));
    }

    #[test]
    fn derives_the_unlocking_key_with_hkdf_sha256() {
        let derived: String = unlocking_key_from_signature(b"signature")
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        assert_eq!(
            derived,
            "9b63c056671be5a98823bda9f6912aa670baaa689df3d5c5cbcf9f11e018cb29"
        );
    }

    #[test]
    fn each_data_folder_signs_its_own_challenge() {
        let real = challenge_for(&PathBuf::from("/profile"));
        assert_eq!(real, challenge_for(&PathBuf::from("/profile")));
        assert_ne!(real, challenge_for(&PathBuf::from("/testing")));
        assert!(!String::from_utf8(real).unwrap().contains("profile"));
    }
}
