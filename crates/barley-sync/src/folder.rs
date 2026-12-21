//! Sync through a shared folder: one that Syncthing, a USB stick, a
//! Nextcloud desktop client or anything else copies between devices.
//!
//! Each device writes only its own file and reads the others', so the tool
//! carrying the folder never sees two devices change the same file (no
//! conflict files). Files are sealed with the group key and bound to their
//! device (see [`crate::bundle`]): the carrier, and anyone who can see the
//! folder, only ever holds ciphertext.
//!
//! Layout: `Barley sync/<group tag>/<device id>.barley-sync`. The tag is a
//! hash of the group key, so groups don't mix and the folder name says
//! nothing about the key.

use sha2::{Digest, Sha256};

use crate::bundle::{GroupKey, hex};
use crate::{Error, Result};

/// The top folder Barley uses inside the chosen one.
pub const TOP: &str = "Barley sync";
pub const EXT: &str = "barley-sync";

/// Where the files are kept: a plain folder, or (on Android) one reached
/// through the system's document access.
pub trait DropBox: Send + std::marker::Sync {
    /// Files in a folder (relative, `/`-separated) and a change stamp for
    /// each (e.g. the modification time); empty if the folder doesn't exist.
    fn list(&self, dir: &str) -> Result<Vec<(String, u64)>>;
    fn read(&self, dir: &str, name: &str) -> Result<Vec<u8>>;
    /// Write a file whole (made if missing; folders made as needed).
    fn write(&self, dir: &str, name: &str, bytes: &[u8]) -> Result<()>;
}

/// The folder for a group.
pub fn group_dir(key: &GroupKey) -> String {
    let mut h = Sha256::new();
    h.update(b"barley-sync group folder");
    h.update(key.0);
    format!("{TOP}/{}", &hex(&h.finalize())[..16])
}

/// A plain folder on this device.
pub struct FsFolder {
    root: std::path::PathBuf,
}

impl FsFolder {
    pub fn new(root: impl Into<std::path::PathBuf>) -> FsFolder {
        FsFolder { root: root.into() }
    }

    fn dir(&self, dir: &str) -> std::path::PathBuf {
        dir.split('/').filter(|p| !p.is_empty() && *p != "." && *p != "..").fold(self.root.clone(), |p, part| p.join(part))
    }
}

/// File names Barley writes: a device id and the extension, nothing else.
pub fn is_safe_name(name: &str) -> bool {
    safe_name(name)
}

pub(crate) fn safe_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= 128 && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_') && !name.starts_with('.')
}

impl DropBox for FsFolder {
    fn list(&self, dir: &str) -> Result<Vec<(String, u64)>> {
        let rd = match std::fs::read_dir(self.dir(dir)) {
            Ok(rd) => rd,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
            Err(e) => return Err(e.into()),
        };
        let mut out = vec![];
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let Ok(meta) = e.metadata() else { continue };
            if meta.is_file() && safe_name(&name) {
                let stamp = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos() as u64 ^ meta.len());
                out.push((name, stamp));
            }
        }
        Ok(out)
    }

    fn read(&self, dir: &str, name: &str) -> Result<Vec<u8>> {
        if !safe_name(name) {
            return Err(Error::Invalid(format!("unexpected file name {name:?}")));
        }
        let p = self.dir(dir).join(name);
        if std::fs::metadata(&p)?.len() as usize > crate::bundle::MAX_BUNDLE {
            return Err(Error::Invalid(format!("{name} is too large")));
        }
        Ok(std::fs::read(p)?)
    }

    fn write(&self, dir: &str, name: &str, bytes: &[u8]) -> Result<()> {
        if !safe_name(name) {
            return Err(Error::Invalid(format!("unexpected file name {name:?}")));
        }
        let d = self.dir(dir);
        std::fs::create_dir_all(&d)?;
        // written whole, then renamed, so a reader never sees half a file
        let tmp = d.join(format!(".{name}.tmp"));
        std::fs::write(&tmp, bytes)?;
        std::fs::rename(&tmp, d.join(name))?;
        Ok(())
    }
}
