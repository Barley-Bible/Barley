//! Sealed bundles: a device's data, encrypted with the group key.
//!
//! The same sealed bytes travel between devices directly and, later,
//! through drop-box locations (folders, WebDAV), so a carrier only ever
//! holds ciphertext (PLAN.md D32).
//!
//! Format: `BSB1` (4 bytes) | nonce (24 random bytes) | XChaCha20-Poly1305
//! ciphertext with its 16-byte tag. The associated data is `BSB1` followed
//! by the sending device's id, so a bundle can't be passed off as another
//! device's. Every bundle gets a fresh random nonce (192 bits: random
//! nonces never realistically repeat). Opening checks the tag before
//! anything is parsed; a bundle that fails is refused whole.

use chacha20poly1305::aead::{Aead, Payload};
use chacha20poly1305::{KeyInit, XChaCha20Poly1305, XNonce};

use crate::{Error, Result};

const MAGIC: &[u8; 4] = b"BSB1";
const NONCE: usize = 24;
const TAG: usize = 16;
/// The largest bundle accepted (notes and progress are far smaller).
pub const MAX_BUNDLE: usize = 32 << 20;

/// A group key: 32 random bytes shared by the paired devices.
#[derive(Clone, PartialEq, Eq)]
pub struct GroupKey(pub(crate) [u8; 32]);

impl std::fmt::Debug for GroupKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GroupKey(…)")
    }
}

impl GroupKey {
    /// A new random key.
    pub fn generate() -> Result<GroupKey> {
        let mut k = [0u8; 32];
        getrandom::fill(&mut k).map_err(|e| Error::Random(e.to_string()))?;
        Ok(GroupKey(k))
    }

    pub fn from_bytes(b: [u8; 32]) -> GroupKey {
        GroupKey(b)
    }

    pub(crate) fn to_hex(&self) -> String {
        hex(&self.0)
    }

    pub(crate) fn from_hex(s: &str) -> Result<GroupKey> {
        Ok(GroupKey(unhex32(s).ok_or_else(|| Error::Invalid("the group key is not 64 hex digits".into()))?))
    }
}

fn aad(sender: &str) -> Vec<u8> {
    let mut a = MAGIC.to_vec();
    a.extend_from_slice(sender.as_bytes());
    a
}

/// Encrypt `plain` as `sender`'s bundle.
pub fn seal(key: &GroupKey, sender: &str, plain: &[u8]) -> Result<Vec<u8>> {
    if plain.len() > MAX_BUNDLE - 64 {
        return Err(Error::Invalid("the data is too large to sync".into()));
    }
    let mut nonce = [0u8; NONCE];
    getrandom::fill(&mut nonce).map_err(|e| Error::Random(e.to_string()))?;
    seal_with_nonce(key, sender, plain, nonce)
}

fn seal_with_nonce(key: &GroupKey, sender: &str, plain: &[u8], nonce: [u8; NONCE]) -> Result<Vec<u8>> {
    let cipher = XChaCha20Poly1305::new(&key.0.into());
    let ct = cipher.encrypt(&XNonce::from(nonce), Payload { msg: plain, aad: &aad(sender) }).map_err(|_| Error::Invalid("encryption failed".into()))?;
    let mut out = Vec::with_capacity(4 + NONCE + ct.len());
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&ct);
    Ok(out)
}

/// Decrypt a bundle said to come from `sender`. Fails, with nothing
/// returned, if it was changed, sealed with another key, or by another
/// device.
pub fn open(key: &GroupKey, sender: &str, sealed: &[u8]) -> Result<Vec<u8>> {
    if sealed.len() > MAX_BUNDLE {
        return Err(Error::Invalid("the bundle is too large".into()));
    }
    if sealed.len() < 4 + NONCE + TAG || &sealed[..4] != MAGIC {
        return Err(Error::Invalid("not a Barley sync bundle".into()));
    }
    let nonce: [u8; NONCE] = sealed[4..4 + NONCE].try_into().expect("length checked");
    let cipher = XChaCha20Poly1305::new(&key.0.into());
    cipher
        .decrypt(&XNonce::from(nonce), Payload { msg: &sealed[4 + NONCE..], aad: &aad(sender) })
        .map_err(|_| Error::Invalid("the bundle failed its check: changed, from another group, or not from this device".into()))
}

pub(crate) fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

pub(crate) fn unhex32(s: &str) -> Option<[u8; 32]> {
    let s = s.trim();
    if s.len() != 64 || !s.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, o) in out.iter_mut().enumerate() {
        *o = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_refusals() {
        let k = GroupKey::generate().unwrap();
        let s = seal(&k, "dev-a", b"notes").unwrap();
        assert_eq!(open(&k, "dev-a", &s).unwrap(), b"notes");
        // fresh nonce each time
        assert_ne!(seal(&k, "dev-a", b"notes").unwrap(), s);
        // tampered anywhere
        for i in [0, 5, 30, s.len() - 1] {
            let mut t = s.clone();
            t[i] ^= 1;
            assert!(open(&k, "dev-a", &t).is_err(), "byte {i} changed");
        }
        assert!(open(&k, "dev-a", &s[..s.len() - 1]).is_err(), "truncated");
        assert!(open(&GroupKey::generate().unwrap(), "dev-a", &s).is_err(), "another group's key");
        assert!(open(&k, "dev-b", &s).is_err(), "passed off as another device's");
        assert!(open(&k, "dev-a", b"BSB1").is_err());
    }

    /// Fixed test vector: XChaCha20-Poly1305 with a known key and nonce, so
    /// another implementation can check it reads our bundles.
    #[test]
    fn vector() {
        let k = GroupKey::from_bytes(core::array::from_fn(|i| i as u8));
        let nonce: [u8; 24] = core::array::from_fn(|i| 0x40 + i as u8);
        let s = seal_with_nonce(&k, "dev", b"Barley", nonce).unwrap();
        assert_eq!(&s[..4], b"BSB1");
        assert_eq!(&s[4..28], &nonce);
        assert_eq!(s.len(), 4 + 24 + 6 + 16);
        assert_eq!(hex(&s[28..]), VECTOR_CT);
        assert_eq!(open(&k, "dev", &s).unwrap(), b"Barley");
    }

    /// From an independent implementation: HChaCha20 written from
    /// draft-irtf-cfrg-xchacha (checked against its section 2.2.1 vector)
    /// and OpenSSL's ChaCha20-Poly1305 through pyca/cryptography.
    const VECTOR_CT: &str = "9658771cb599228a0bc33559206011e73e20dc4ccd10";
}
