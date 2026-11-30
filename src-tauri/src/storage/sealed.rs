use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use zeroize::Zeroizing;

pub const KEY_LENGTH: usize = 32;
pub const NONCE_LENGTH: usize = 24;

pub type Key = Zeroizing<[u8; KEY_LENGTH]>;

pub fn random_bytes<const LENGTH: usize>() -> Result<[u8; LENGTH], String> {
    let mut bytes = [0; LENGTH];
    getrandom::fill(&mut bytes).map_err(|error| error.to_string())?;
    Ok(bytes)
}

pub fn random_key() -> Result<Key, String> {
    let mut key = Zeroizing::new([0; KEY_LENGTH]);
    getrandom::fill(key.as_mut_slice()).map_err(|error| error.to_string())?;
    Ok(key)
}

fn cipher_for(key: &Key) -> XChaCha20Poly1305 {
    let key: &[u8; KEY_LENGTH] = key;
    XChaCha20Poly1305::new(key.into())
}

pub fn seal(
    key: &Key,
    associated_data: &[u8],
    nonce: &[u8; NONCE_LENGTH],
    plaintext: &[u8],
) -> Result<Vec<u8>, String> {
    cipher_for(key)
        .encrypt(
            &XNonce::from(*nonce),
            Payload {
                msg: plaintext,
                aad: associated_data,
            },
        )
        .map_err(|_| "the data could not be encrypted".to_string())
}

pub fn open(
    key: &Key,
    associated_data: &[u8],
    nonce: &[u8; NONCE_LENGTH],
    ciphertext: &[u8],
) -> Option<Zeroizing<Vec<u8>>> {
    cipher_for(key)
        .decrypt(
            &XNonce::from(*nonce),
            Payload {
                msg: ciphertext,
                aad: associated_data,
            },
        )
        .ok()
        .map(Zeroizing::new)
}

pub fn seal_into_one_piece(
    key: &Key,
    associated_data: &[u8],
    plaintext: &[u8],
) -> Result<Vec<u8>, String> {
    let nonce = random_bytes::<NONCE_LENGTH>()?;
    let ciphertext = seal(key, associated_data, &nonce, plaintext)?;
    Ok([nonce.as_slice(), &ciphertext].concat())
}

pub fn open_one_piece(
    key: &Key,
    associated_data: &[u8],
    sealed: &[u8],
) -> Option<Zeroizing<Vec<u8>>> {
    let (nonce, ciphertext) = sealed.split_first_chunk::<NONCE_LENGTH>()?;
    open(key, associated_data, nonce, ciphertext)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key_of(byte: u8) -> Key {
        Zeroizing::new([byte; KEY_LENGTH])
    }

    #[test]
    fn opens_what_it_sealed() {
        let sealed = seal_into_one_piece(&key_of(1), b"hub-state", b"{\"a\":1}").unwrap();
        let opened = open_one_piece(&key_of(1), b"hub-state", &sealed).unwrap();
        assert_eq!(opened.as_slice(), b"{\"a\":1}");
    }

    #[test]
    fn seals_the_same_text_differently_each_time() {
        let first = seal_into_one_piece(&key_of(1), b"", b"same").unwrap();
        let second = seal_into_one_piece(&key_of(1), b"", b"same").unwrap();
        assert_ne!(first, second);
        assert!(!first.windows(4).any(|window| window == b"same"));
    }

    #[test]
    fn another_key_does_not_open_it() {
        let sealed = seal_into_one_piece(&key_of(1), b"", b"secret").unwrap();
        assert!(open_one_piece(&key_of(2), b"", &sealed).is_none());
    }

    #[test]
    fn a_changed_byte_does_not_open() {
        let mut sealed = seal_into_one_piece(&key_of(1), b"", b"secret").unwrap();
        let last = sealed.len() - 1;
        sealed[last] ^= 1;
        assert!(open_one_piece(&key_of(1), b"", &sealed).is_none());
        let mut nonce_changed = seal_into_one_piece(&key_of(1), b"", b"secret").unwrap();
        nonce_changed[0] ^= 1;
        assert!(open_one_piece(&key_of(1), b"", &nonce_changed).is_none());
    }

    #[test]
    fn other_associated_data_does_not_open_it() {
        let sealed = seal_into_one_piece(&key_of(1), b"hub-state", b"secret").unwrap();
        assert!(open_one_piece(&key_of(1), b"favicon-cache", &sealed).is_none());
    }

    #[test]
    fn too_short_to_hold_a_nonce_does_not_open() {
        assert!(open_one_piece(&key_of(1), b"", &[0; NONCE_LENGTH - 1]).is_none());
        assert!(open_one_piece(&key_of(1), b"", &[]).is_none());
    }

    #[test]
    fn random_keys_differ() {
        assert_ne!(*random_key().unwrap(), *random_key().unwrap());
    }
}
