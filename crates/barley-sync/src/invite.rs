//! Invitations: what one device shows (as a QR code or text) so another can
//! join its group.
//!
//! An invitation holds the inviting device's id and addresses and a
//! one-time token, never the group key. The joining device dials the
//! inviter by id (iroh's handshake proves it is that device), shows the
//! token, and receives the group key over that encrypted connection. A token
//! works once and expires after [`VALID_SECS`], so a photo of an old code is
//! no use.
//!
//! Text form: `barley-pair1:` then base64url (no padding) of a small JSON
//! object.

use std::net::SocketAddr;

use iroh::EndpointId;
use serde::{Deserialize, Serialize};

use crate::bundle::{hex, unhex32};
use crate::{Error, Result};

pub const PREFIX: &str = "barley-pair1:";
/// How long an invitation can be used.
pub const VALID_SECS: u64 = 600;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invitation {
    pub inviter: EndpointId,
    pub name: String,
    pub addrs: Vec<SocketAddr>,
    /// The inviter's relay, if it uses one.
    pub relay: Option<String>,
    pub token: [u8; 32],
}

#[derive(Serialize, Deserialize)]
struct Wire {
    id: String,
    name: String,
    addrs: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    relay: Option<String>,
    token: String,
}

impl Invitation {
    pub fn to_text(&self) -> String {
        let w = Wire { id: self.inviter.to_string(), name: self.name.clone(), addrs: self.addrs.iter().map(|a| a.to_string()).collect(), relay: self.relay.clone(), token: hex(&self.token) };
        format!("{PREFIX}{}", b64url(&serde_json::to_vec(&w).expect("serialisable")))
    }

    /// Read an invitation (spaces and line breaks, as from a paste, are
    /// ignored).
    pub fn parse(text: &str) -> Result<Invitation> {
        let t: String = text.chars().filter(|c| !c.is_whitespace()).collect();
        let body = t.strip_prefix(PREFIX).ok_or_else(|| Error::Invalid("this isn't a Barley invitation (it should start with \"barley-pair1:\")".into()))?;
        let bytes = unb64url(body).ok_or_else(|| Error::Invalid("the invitation is damaged or incomplete".into()))?;
        let w: Wire = serde_json::from_slice(&bytes).map_err(|_| Error::Invalid("the invitation is damaged or incomplete".into()))?;
        Ok(Invitation {
            inviter: w.id.parse().map_err(|_| Error::Invalid("the invitation's device id is damaged".into()))?,
            name: w.name.chars().take(80).collect(),
            addrs: w.addrs.iter().filter_map(|a| a.parse().ok()).take(16).collect(),
            relay: w.relay.filter(|r| r.parse::<iroh::RelayUrl>().is_ok()),
            token: unhex32(&w.token).ok_or_else(|| Error::Invalid("the invitation's code is damaged".into()))?,
        })
    }
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

pub(crate) fn b64url(b: &[u8]) -> String {
    let mut out = String::new();
    for chunk in b.chunks(3) {
        let n = chunk.iter().enumerate().fold(0u32, |n, (i, &x)| n | (x as u32) << (16 - 8 * i));
        for i in 0..chunk.len() + 1 {
            out.push(B64[(n >> (18 - 6 * i) & 63) as usize] as char);
        }
    }
    out
}

pub(crate) fn unb64url(s: &str) -> Option<Vec<u8>> {
    let vals: Vec<u32> = s.bytes().map(|c| B64.iter().position(|&x| x == c).map(|p| p as u32)).collect::<Option<_>>()?;
    if vals.len() % 4 == 1 {
        return None;
    }
    let mut out = vec![];
    for chunk in vals.chunks(4) {
        let n = chunk.iter().enumerate().fold(0u32, |n, (i, &v)| n | v << (18 - 6 * i));
        for i in 0..chunk.len() - 1 {
            out.push((n >> (16 - 8 * i)) as u8);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64url() {
        for s in [&b""[..], b"f", b"fo", b"foo", b"foob", b"fooba", b"foobar", &[0xfb, 0xff, 0xfe]] {
            assert_eq!(unb64url(&b64url(s)).unwrap(), s);
        }
        assert_eq!(b64url(b"foobar"), "Zm9vYmFy");
        assert_eq!(b64url(&[0xfb, 0xff]), "-_8");
        assert!(unb64url("Zm9v!").is_none());
    }

    #[test]
    fn text_round_trip() {
        let key = iroh::SecretKey::from_bytes(&[7; 32]);
        let inv = Invitation { inviter: key.public(), name: "Laptop".into(), addrs: vec!["192.168.1.5:4000".parse().unwrap()], relay: Some("https://relay.example.org./".into()), token: [9; 32] };
        let t = inv.to_text();
        assert!(t.starts_with(PREFIX));
        // as pasted, with breaks
        let pasted = format!(" {}\n{} ", &t[..40], &t[40..]);
        assert_eq!(Invitation::parse(&pasted).unwrap(), inv);
        assert!(Invitation::parse("hello").is_err());
        assert!(Invitation::parse(&t[..t.len() - 10]).is_err(), "cut short");
    }
}
