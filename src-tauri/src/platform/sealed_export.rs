use argon2::{Algorithm, Argon2, Params, Version};
use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use zeroize::Zeroizing;

use crate::storage::sealed::{self, Key, NONCE_LENGTH};

pub const FILE_KIND: &str = "vmux platform data";
pub const NEWEST_FORMAT_THIS_VERSION_READS: u64 = 1;
pub const SHORTEST_PASSPHRASE: usize = 8;
const KEY_DERIVATION: &str = "argon2id";
const CIPHER: &str = "xchacha20poly1305";
const SALT_LENGTH: usize = 16;
const SHORTEST_SALT_READ: usize = 16;
const LONGEST_SALT_READ: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Argon2idCost {
    pub memory_kib: u32,
    pub iterations: u32,
    pub parallelism: u32,
}

pub const COST_OF_NEW_EXPORTS: Argon2idCost = Argon2idCost {
    memory_kib: 64 * 1024,
    iterations: 3,
    parallelism: 1,
};

const HIGHEST_COST_READ: Argon2idCost = Argon2idCost {
    memory_kib: 1024 * 1024,
    iterations: 64,
    parallelism: 16,
};

impl Argon2idCost {
    fn is_at_most(&self, highest: &Self) -> bool {
        self.memory_kib <= highest.memory_kib
            && self.iterations <= highest.iterations
            && self.parallelism <= highest.parallelism
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum ImportProblem {
    NotAVmuxFile,
    FromANewerVersion,
    WrongPassphrase,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct KeyDerivation {
    name: String,
    memory_kib: u32,
    iterations: u32,
    parallelism: u32,
    salt: String,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Header {
    kind: String,
    format: u64,
    platform_id: String,
    key_derivation: KeyDerivation,
    cipher: String,
    nonce: String,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Envelope {
    #[serde(flatten)]
    header: Header,
    ciphertext: String,
}

fn associated_data_of(header: &Header) -> Result<Vec<u8>, String> {
    serde_json::to_vec(header).map_err(|error| error.to_string())
}

fn key_from_passphrase(passphrase: &str, salt: &[u8], cost: Argon2idCost) -> Result<Key, String> {
    let params = Params::new(
        cost.memory_kib,
        cost.iterations,
        cost.parallelism,
        Some(sealed::KEY_LENGTH),
    )
    .map_err(|error| error.to_string())?;
    let mut key = Zeroizing::new([0; sealed::KEY_LENGTH]);
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(passphrase.as_bytes(), salt, key.as_mut_slice())
        .map_err(|error| error.to_string())?;
    Ok(key)
}

pub fn seal_with_passphrase(
    payload: &[u8],
    platform_id: &str,
    passphrase: &str,
    cost: Argon2idCost,
) -> Result<String, String> {
    let salt = sealed::random_bytes::<SALT_LENGTH>()?;
    let nonce = sealed::random_bytes::<NONCE_LENGTH>()?;
    let key = key_from_passphrase(passphrase, &salt, cost)?;
    let header = Header {
        kind: FILE_KIND.into(),
        format: NEWEST_FORMAT_THIS_VERSION_READS,
        platform_id: platform_id.into(),
        key_derivation: KeyDerivation {
            name: KEY_DERIVATION.into(),
            memory_kib: cost.memory_kib,
            iterations: cost.iterations,
            parallelism: cost.parallelism,
            salt: BASE64.encode(salt),
        },
        cipher: CIPHER.into(),
        nonce: BASE64.encode(nonce),
    };
    let ciphertext = sealed::seal(&key, &associated_data_of(&header)?, &nonce, payload)?;
    let envelope = Envelope {
        header,
        ciphertext: BASE64.encode(ciphertext),
    };
    serde_json::to_string_pretty(&envelope).map_err(|error| error.to_string())
}

fn envelope_from(text: &str) -> Result<Envelope, ImportProblem> {
    let read: Value = serde_json::from_str(text).map_err(|_| ImportProblem::NotAVmuxFile)?;
    if read.get("kind").and_then(Value::as_str) != Some(FILE_KIND) {
        return Err(ImportProblem::NotAVmuxFile);
    }
    let is_from_a_newer_version = read
        .get("format")
        .and_then(Value::as_u64)
        .is_none_or(|format| format > NEWEST_FORMAT_THIS_VERSION_READS);
    if is_from_a_newer_version {
        return Err(ImportProblem::FromANewerVersion);
    }
    serde_json::from_value(read).map_err(|_| ImportProblem::NotAVmuxFile)
}

pub fn open_with_passphrase(
    text: &str,
    passphrase: &str,
) -> Result<Zeroizing<String>, ImportProblem> {
    let envelope = envelope_from(text)?;
    let header = &envelope.header;
    let derivation = &header.key_derivation;
    if derivation.name != KEY_DERIVATION || header.cipher != CIPHER {
        return Err(ImportProblem::FromANewerVersion);
    }
    let cost = Argon2idCost {
        memory_kib: derivation.memory_kib,
        iterations: derivation.iterations,
        parallelism: derivation.parallelism,
    };
    if !cost.is_at_most(&HIGHEST_COST_READ) {
        return Err(ImportProblem::NotAVmuxFile);
    }
    let salt = BASE64
        .decode(&derivation.salt)
        .ok()
        .filter(|salt| (SHORTEST_SALT_READ..=LONGEST_SALT_READ).contains(&salt.len()))
        .ok_or(ImportProblem::NotAVmuxFile)?;
    let nonce: [u8; NONCE_LENGTH] = BASE64
        .decode(&header.nonce)
        .ok()
        .and_then(|nonce| nonce.try_into().ok())
        .ok_or(ImportProblem::NotAVmuxFile)?;
    let ciphertext = BASE64
        .decode(&envelope.ciphertext)
        .map_err(|_| ImportProblem::NotAVmuxFile)?;
    let associated_data = associated_data_of(header).map_err(|_| ImportProblem::NotAVmuxFile)?;
    let key =
        key_from_passphrase(passphrase, &salt, cost).map_err(|_| ImportProblem::NotAVmuxFile)?;
    let payload = sealed::open(&key, &associated_data, &nonce, &ciphertext)
        .ok_or(ImportProblem::WrongPassphrase)?;
    String::from_utf8(payload.to_vec())
        .map(Zeroizing::new)
        .map_err(|_| ImportProblem::WrongPassphrase)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHEAP_FOR_TESTS: Argon2idCost = Argon2idCost {
        memory_kib: 8,
        iterations: 1,
        parallelism: 1,
    };
    const PAYLOAD: &str = r#"{"kind":"vmux platform data","format":1,"cookies":[{"name":"session","value":"abc123"}]}"#;

    fn sealed_for_tests() -> String {
        seal_with_passphrase(
            PAYLOAD.as_bytes(),
            "netflix",
            "correct horse",
            CHEAP_FOR_TESTS,
        )
        .unwrap()
    }

    fn edited(text: &str, edit: impl FnOnce(&mut Value)) -> String {
        let mut envelope: Value = serde_json::from_str(text).unwrap();
        edit(&mut envelope);
        serde_json::to_string(&envelope).unwrap()
    }

    #[test]
    fn opens_with_the_passphrase_it_was_sealed_with() {
        let opened = open_with_passphrase(&sealed_for_tests(), "correct horse").unwrap();
        assert_eq!(opened.as_str(), PAYLOAD);
    }

    #[test]
    fn keeps_the_cookies_out_of_sight() {
        let text = sealed_for_tests();
        assert!(!text.contains("abc123"));
        assert!(!text.contains("session"));
    }

    #[test]
    fn says_how_it_was_sealed() {
        let envelope: Value = serde_json::from_str(&sealed_for_tests()).unwrap();
        assert_eq!(envelope["kind"], FILE_KIND);
        assert_eq!(envelope["format"], 1);
        assert_eq!(envelope["platformId"], "netflix");
        assert_eq!(envelope["cipher"], CIPHER);
        assert_eq!(envelope["keyDerivation"]["name"], KEY_DERIVATION);
        assert_eq!(envelope["keyDerivation"]["memoryKib"], 8);
        assert_eq!(envelope["keyDerivation"]["iterations"], 1);
        assert_eq!(envelope["keyDerivation"]["parallelism"], 1);
    }

    #[test]
    fn new_exports_cost_what_was_chosen() {
        assert_eq!(
            COST_OF_NEW_EXPORTS,
            Argon2idCost {
                memory_kib: 65536,
                iterations: 3,
                parallelism: 1
            }
        );
        assert!(COST_OF_NEW_EXPORTS.is_at_most(&HIGHEST_COST_READ));
    }

    #[test]
    fn another_passphrase_does_not_open_it() {
        assert_eq!(
            open_with_passphrase(&sealed_for_tests(), "wrong horse"),
            Err(ImportProblem::WrongPassphrase)
        );
    }

    #[test]
    fn an_edited_header_does_not_open() {
        let text = sealed_for_tests();
        let other_platform = edited(&text, |envelope| envelope["platformId"] = "hulu".into());
        assert_eq!(
            open_with_passphrase(&other_platform, "correct horse"),
            Err(ImportProblem::WrongPassphrase)
        );
        let other_cost = edited(&text, |envelope| {
            envelope["keyDerivation"]["iterations"] = 2.into();
        });
        assert_eq!(
            open_with_passphrase(&other_cost, "correct horse"),
            Err(ImportProblem::WrongPassphrase)
        );
    }

    #[test]
    fn an_edited_ciphertext_does_not_open() {
        let text = sealed_for_tests();
        let tampered = edited(&text, |envelope| {
            let mut ciphertext = BASE64
                .decode(envelope["ciphertext"].as_str().unwrap())
                .unwrap();
            ciphertext[0] ^= 1;
            envelope["ciphertext"] = BASE64.encode(ciphertext).into();
        });
        assert_eq!(
            open_with_passphrase(&tampered, "correct horse"),
            Err(ImportProblem::WrongPassphrase)
        );
    }

    #[test]
    fn refuses_other_files_and_files_from_a_newer_vmux() {
        assert_eq!(
            open_with_passphrase("not json", "correct horse"),
            Err(ImportProblem::NotAVmuxFile)
        );
        assert_eq!(
            open_with_passphrase(PAYLOAD, "correct horse"),
            Err(ImportProblem::NotAVmuxFile)
        );
        let text = sealed_for_tests();
        let newer = edited(&text, |envelope| envelope["format"] = 2.into());
        assert_eq!(
            open_with_passphrase(&newer, "correct horse"),
            Err(ImportProblem::FromANewerVersion)
        );
        let other_cipher = edited(&text, |envelope| envelope["cipher"] = "other".into());
        assert_eq!(
            open_with_passphrase(&other_cipher, "correct horse"),
            Err(ImportProblem::FromANewerVersion)
        );
    }

    #[test]
    fn refuses_a_cost_that_would_tie_up_the_computer() {
        let text = edited(&sealed_for_tests(), |envelope| {
            envelope["keyDerivation"]["memoryKib"] = u32::MAX.into();
        });
        assert_eq!(
            open_with_passphrase(&text, "correct horse"),
            Err(ImportProblem::NotAVmuxFile)
        );
    }
}
