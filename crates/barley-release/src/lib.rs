//! Barley's signed release file (PLAN.md D37): which version is current,
//! what is new in it, and the size and SHA-256 of the download for each
//! platform. It decides what code a device may run, so nothing in it is
//! believed before its signature checks out.
//!
//! ```text
//! "BARLEYR" 0x01 | u32 LE JSON length (<= 1 MiB) | JSON [`Release`] |
//! u32 LE signature count (<= 16) | [8-byte key id | 64-byte ed25519 sig]*
//! ```
//! Signatures cover `"barley-release-v1\0" || JSON bytes`, so a signature
//! made for a pack, a catalogue or a trust update is never one for a release.
//! The signing key needs a `release` certificate (SPEC §9.2), carried in the
//! JSON, from a root Barley was *shipped* with: pass [`read`] a trust store
//! from [`TrustStore::with_only_roots`], not the user's own.
//!
//! The file can come from anywhere (GitHub, a mirror, a USB stick), and so
//! can the downloads: [`Download::check`] compares each with the signed file.
//! Nothing here uses the network or installs anything.

use std::io::Read;
use std::path::Path;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sheaf_pack::keys::{self, KeyId};
pub use sheaf_pack::{Certificate, PublicKey, SecretKey, TrustStore};
use sheaf_pack::{ROLE_RELEASE, key_id_hex};

pub const MAGIC: &[u8; 8] = b"BARLEYR\x01";
pub const APP: &str = "io.github.barley_bible.barley";
const SIG_CONTEXT: &[u8] = b"barley-release-v1\0";
const MAX_JSON: usize = 1024 * 1024;
const MAX_SIGNATURES: usize = 16;
/// The longest release file there can be: what a downloader should allow.
pub const MAX_FILE: usize = 8 + 4 + MAX_JSON + 4 + MAX_SIGNATURES * 72;
/// No download may claim to be larger.
pub const MAX_DOWNLOAD: u64 = 1024 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("not a Barley release file")]
    NotARelease,
    #[error("the release file is damaged: {0}")]
    Damaged(String),
    #[error("the release file was altered: {0}")]
    BadSignature(String),
    #[error("the release file isn't signed by the Barley project ({0})")]
    Untrusted(String),
    #[error("the release file is not usable: {0}")]
    Invalid(String),
    #[error("the download is not the one the release names: {0}")]
    WrongDownload(String),
    #[error("{0}")]
    Key(String),
    #[error("{0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

/// One release, as signed. Unknown fields are ignored, so later versions can
/// add some.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Release {
    pub release_format: u32,
    /// [`APP`]: a release of something else signed by the same root is refused.
    pub app: String,
    /// For people: "0.2.0".
    pub version: String,
    /// Goes up with every release; it alone says which is newer. Android's
    /// `versionCode` is the same number.
    pub build: u32,
    /// When it was published, for people (`2027-01-15`). Not checked against
    /// a clock: devices may be offline for years or have the wrong date.
    pub published: String,
    /// What is new, for people.
    pub notes: String,
    pub downloads: Vec<Download>,
    /// `sheaf-cert` lines for the signing keys.
    #[serde(default)]
    pub certificates: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Download {
    /// `linux-x86_64`, `android-arm64`…
    pub platform: String,
    /// A plain file name, never a path.
    pub name: String,
    pub size: u64,
    /// 64 lower-case hex digits.
    pub sha256: String,
    /// Where it can be fetched (https). May be empty: a copy from anywhere
    /// that matches the size and hash will do.
    #[serde(default)]
    pub urls: Vec<String>,
}

/// A release whose signature checked out, and who signed it.
#[derive(Debug, Clone)]
pub struct Verified {
    pub release: Release,
    pub signers: Vec<String>,
}

impl Verified {
    /// Whether this is newer than the build that is running. An older or
    /// equal one must not be installed: it could bring back a mended fault.
    pub fn is_newer_than(&self, build: u32) -> bool {
        self.release.build > build
    }

    pub fn download(&self, platform: &str) -> Option<&Download> {
        self.release.downloads.iter().find(|d| d.platform == platform)
    }
}

impl Release {
    fn check(&self) -> Result<()> {
        let bad = |why: String| Err(Error::Invalid(why));
        if self.release_format != 1 {
            return bad(format!("it is in format {}, which this version of Barley can't read", self.release_format));
        }
        if self.app != APP {
            return bad(format!("it is for {:?}, not Barley", self.app));
        }
        if self.build == 0 || self.build > 2_100_000_000 {
            return bad(format!("build number {}", self.build)); // Android's limit
        }
        if self.version.trim().is_empty() || self.version.chars().any(char::is_control) {
            return bad("it has no proper version".into());
        }
        if self.downloads.is_empty() {
            return bad("it has no downloads".into());
        }
        for (i, d) in self.downloads.iter().enumerate() {
            d.check_entry()?;
            if self.downloads[..i].iter().any(|o| o.platform == d.platform) {
                return bad(format!("two downloads for {}", d.platform));
            }
        }
        Ok(())
    }
}

impl Download {
    /// Describe a file for a release.
    pub fn of(platform: &str, file: &Path, urls: Vec<String>) -> Result<Download> {
        let name = file.file_name().and_then(|n| n.to_str()).ok_or_else(|| Error::Invalid(format!("no file name in {}", file.display())))?;
        let (size, sha256) = measure(file)?;
        let d = Download { platform: platform.into(), name: name.into(), size, sha256, urls };
        d.check_entry()?;
        Ok(d)
    }

    fn check_entry(&self) -> Result<()> {
        let bad = |why: &str| Err(Error::Invalid(format!("the download {:?}: {why}", self.name)));
        let plain = |s: &str| !s.is_empty() && s.len() <= 120 && !s.starts_with(['.', '-']) && s.chars().all(|c| c.is_ascii_alphanumeric() || "._-+".contains(c));
        if !plain(&self.name) {
            return bad("not a plain file name");
        }
        if !plain(&self.platform) {
            return bad("no proper platform");
        }
        if self.size == 0 || self.size > MAX_DOWNLOAD {
            return bad("its size is out of range");
        }
        if self.sha256.len() != 64 || !self.sha256.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) {
            return bad("no proper SHA-256");
        }
        if self.urls.iter().any(|u| !u.starts_with("https://") || u.chars().any(|c| c.is_whitespace() || c.is_control())) {
            return bad("an address that isn't https");
        }
        Ok(())
    }

    /// Whether a file is this download: same size, same SHA-256. Check the
    /// very file that will be installed, after the last time it is written.
    pub fn check(&self, file: &Path) -> Result<()> {
        let have = std::fs::metadata(file)?.len();
        if have != self.size {
            return Err(Error::WrongDownload(format!("{have} bytes instead of {}", self.size)));
        }
        let (size, sha256) = measure(file)?;
        if size != self.size || sha256 != self.sha256 {
            return Err(Error::WrongDownload(format!("its SHA-256 is {sha256}, not {}", self.sha256)));
        }
        Ok(())
    }
}

fn measure(file: &Path) -> Result<(u64, String)> {
    let mut f = std::fs::File::open(file)?;
    let mut hash = Sha256::new();
    let (mut buf, mut size) = (vec![0u8; 64 * 1024], 0u64);
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        size += n as u64;
        hash.update(&buf[..n]);
    }
    Ok((size, hash.finalize().iter().map(|b| format!("{b:02x}")).collect()))
}

fn message(json: &[u8]) -> Vec<u8> {
    let mut m = SIG_CONTEXT.to_vec();
    m.extend_from_slice(json);
    m
}

/// Write and sign a release file. The certificate goes inside, replacing
/// whatever `release.certificates` held.
pub fn sign(release: &Release, key: &SecretKey, cert: &Certificate) -> Result<Vec<u8>> {
    if cert.subject.key != key.public().key {
        return Err(Error::Key(format!("the certificate is for {:?}, not for this key", cert.subject.name)));
    }
    if cert.roles != [ROLE_RELEASE] {
        return Err(Error::Key(format!("the certificate is for {}, not {ROLE_RELEASE}", cert.roles.join(", "))));
    }
    let release = Release { certificates: vec![cert.to_line()], ..release.clone() };
    release.check()?;
    let json = serde_json::to_vec_pretty(&release).map_err(|e| Error::Invalid(e.to_string()))?;
    if json.len() > MAX_JSON {
        return Err(Error::Invalid("it is too long".into()));
    }
    let mut out = MAGIC.to_vec();
    out.extend_from_slice(&(json.len() as u32).to_le_bytes());
    out.extend_from_slice(&json);
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&key.public().id());
    out.extend_from_slice(&key.sign(&message(&json)).to_bytes());
    Ok(out)
}

/// Read and verify a release file: at least one valid signature by a key a
/// shipped root certified for releases, and none that fails. `shipped` holds
/// Barley's own roots and the device's revocations
/// ([`TrustStore::with_only_roots`]).
pub fn read(bytes: &[u8], shipped: &TrustStore) -> Result<Verified> {
    let short = || Error::Damaged("it ends early".into());
    let mut rest = bytes.strip_prefix(MAGIC.as_slice()).ok_or(Error::NotARelease)?;
    let mut take = |n: usize| -> Result<&[u8]> {
        let (a, b) = rest.split_at_checked(n).ok_or_else(short)?;
        rest = b;
        Ok(a)
    };
    let u32le = |b: &[u8]| u32::from_le_bytes(b.try_into().expect("4 bytes")) as usize;
    let len = u32le(take(4)?);
    if len == 0 || len > MAX_JSON {
        return Err(Error::Damaged(format!("a length of {len}")));
    }
    let json = take(len)?;
    let count = u32le(take(4)?);
    if count > MAX_SIGNATURES {
        return Err(Error::Damaged("too many signatures".into()));
    }
    let mut sigs: Vec<(KeyId, [u8; 64])> = Vec::new();
    for _ in 0..count {
        let id = take(8)?.try_into().expect("8 bytes");
        sigs.push((id, take(64)?.try_into().expect("64 bytes")));
    }
    if !rest.is_empty() {
        return Err(Error::Damaged("something follows the signatures".into()));
    }

    // only the certificates are read before the signatures check out; each
    // stands on its own root signature
    #[derive(Deserialize)]
    struct CertsOnly {
        #[serde(default)]
        certificates: Vec<String>,
    }
    let certs: CertsOnly = serde_json::from_slice(json).map_err(|e| Error::Damaged(e.to_string()))?;
    let certs = certs.certificates.iter().map(|l| Certificate::from_line(l)).collect::<sheaf_pack::Result<Vec<_>>>().map_err(|e| Error::Damaged(e.to_string()))?;
    let msg = message(json);
    let (mut signers, mut others) = (Vec::new(), Vec::new());
    for (id, sig) in &sigs {
        match shipped.resolve(id, ROLE_RELEASE, &certs).map_err(|e| Error::BadSignature(e.to_string()))? {
            Some(k) if keys::verify(&k.key, &msg, sig) => signers.push(k.name),
            Some(k) => return Err(Error::BadSignature(format!("the signature by {} doesn't match", k.name))),
            None if shipped.is_revoked(id) => others.push(format!("key {} was withdrawn", key_id_hex(id))),
            None => others.push(format!("key {} isn't certified for releases", key_id_hex(id))),
        }
    }
    if signers.is_empty() {
        return Err(Error::Untrusted(if others.is_empty() { "no signature".into() } else { others.join(", ") }));
    }
    let release: Release = serde_json::from_slice(json).map_err(|e| Error::Damaged(e.to_string()))?;
    release.check()?;
    Ok(Verified { release, signers })
}
