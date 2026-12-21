//! What this device knows about sync, kept in `sync.json` beside the
//! library: its own secret key, its name, and its group (the group key and
//! the devices in it). The file holds secrets, so on Unix it is readable by
//! its owner only, and it is never part of a backup or a bundle.

use std::path::{Path, PathBuf};

use iroh::{EndpointId, SecretKey};
use serde::{Deserialize, Serialize};

use crate::bundle::{GroupKey, hex, unhex32};
use crate::{Error, Result};

pub const FILE_NAME: &str = "sync.json";
const FORMAT: u32 = 1;

/// Another device in the group.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Device {
    /// Its id (public key), as iroh writes it.
    pub id: String,
    pub name: String,
    /// Addresses it was last reached at or reported.
    #[serde(default)]
    pub addrs: Vec<String>,
    /// When it joined (Unix seconds).
    pub added: u64,
    /// When this device last synced with it.
    #[serde(default)]
    pub last_sync: Option<u64>,
    /// The relay it can be reached through, if it uses one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relay: Option<String>,
}

/// How this device reaches devices on other networks (D32: off unless the
/// user turns it on).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Relay {
    /// Same network only: nothing leaves it.
    #[default]
    Off,
    /// The public relays run by iroh's makers (n0).
    Public,
    /// The user's own relay, with its certificate if it is self-signed.
    Own {
        url: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cert_pem: Option<String>,
    },
}

impl Relay {
    /// Check an own relay's address and certificate.
    pub fn check(&self) -> Result<()> {
        if let Relay::Own { url, cert_pem } = self {
            let u: iroh::RelayUrl = url.trim().parse().map_err(|_| Error::Invalid(format!("\"{url}\" is not a web address")))?;
            if u.scheme() != "https" {
                return Err(Error::Invalid("a relay's address starts with https://".into()));
            }
            if let Some(pem) = cert_pem {
                crate::service::certificates(pem)?;
            }
        }
        Ok(())
    }
}

/// A device taken out of the group, so others stop syncing with it too.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Removed {
    pub id: String,
    pub at: u64,
}

#[derive(Debug, Clone)]
pub struct Group {
    pub key: GroupKey,
    /// The other devices (never this one).
    pub devices: Vec<Device>,
    pub removed: Vec<Removed>,
}

#[derive(Serialize, Deserialize)]
struct GroupFile {
    key: String,
    devices: Vec<Device>,
    #[serde(default)]
    removed: Vec<Removed>,
}

#[derive(Serialize, Deserialize)]
struct File {
    sync_format: u32,
    secret: String,
    name: String,
    group: Option<GroupFile>,
    #[serde(default)]
    relay: Relay,
    #[serde(default = "yes")]
    background: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    folder: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    port: Option<u16>,
}

fn yes() -> bool {
    true
}

/// This device's sync state.
#[derive(Debug, Clone)]
pub struct State {
    path: PathBuf,
    pub secret: SecretKey,
    pub name: String,
    pub group: Option<Group>,
    pub relay: Relay,
    /// Keep syncing after the app's window closes (desktop).
    pub background: bool,
    /// A folder to sync through as well (a path, or on Android a document
    /// tree address).
    pub folder: Option<String>,
    /// The UDP port this device last listened on, used again so the
    /// addresses the other devices have for it stay right (on networks
    /// where they can't find it by mDNS).
    pub port: Option<u16>,
}

pub(crate) fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

impl State {
    /// Read the state, or make a new device key (not saved until there is
    /// something to keep).
    pub fn load(path: &Path, name: &str) -> Result<State> {
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let mut b = [0u8; 32];
                getrandom::fill(&mut b).map_err(|e| Error::Random(e.to_string()))?;
                return Ok(State { path: path.into(), secret: SecretKey::from_bytes(&b), name: name.into(), group: None, relay: Relay::Off, background: true, folder: None, port: None });
            }
            Err(e) => return Err(e.into()),
        };
        let f: File = serde_json::from_str(&text).map_err(|e| Error::Invalid(format!("{} can't be read: {e}", path.display())))?;
        if f.sync_format != FORMAT {
            return Err(Error::Invalid(format!("{} is in a newer format; update Barley", path.display())));
        }
        let secret = SecretKey::from_bytes(&unhex32(&f.secret).ok_or_else(|| Error::Invalid("the device key in sync.json is damaged".into()))?);
        let group = match f.group {
            None => None,
            Some(g) => Some(Group { key: GroupKey::from_hex(&g.key)?, devices: g.devices, removed: g.removed }),
        };
        Ok(State { path: path.into(), secret, name: f.name, group, relay: f.relay, background: f.background, folder: f.folder, port: f.port })
    }

    pub fn save(&self) -> Result<()> {
        let f = File {
            sync_format: FORMAT,
            secret: hex(&self.secret.to_bytes()),
            name: self.name.clone(),
            group: self.group.as_ref().map(|g| GroupFile { key: g.key.to_hex(), devices: g.devices.clone(), removed: g.removed.clone() }),
            relay: self.relay.clone(),
            background: self.background,
            folder: self.folder.clone(),
            port: self.port,
        };
        let json = serde_json::to_vec_pretty(&f).map_err(|e| Error::Invalid(e.to_string()))?;
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = self.path.with_extension("json.tmp");
        {
            use std::io::Write;
            let mut o = std::fs::OpenOptions::new();
            o.write(true).create(true).truncate(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                o.mode(0o600);
            }
            let mut out = o.open(&tmp)?;
            out.write_all(&json)?;
            out.sync_all()?;
        }
        std::fs::rename(&tmp, &self.path)?;
        Ok(())
    }

    pub fn id(&self) -> EndpointId {
        self.secret.public()
    }

    /// Whether a device may sync with this one.
    pub fn is_member(&self, id: &str) -> bool {
        self.group.as_ref().is_some_and(|g| g.devices.iter().any(|d| d.id == id) && !g.removed.iter().any(|r| r.id == id))
    }

    /// Merge what another device says about the group: devices it knows that
    /// this one doesn't (except this device itself), newer names and
    /// addresses, and removals. Returns whether anything changed.
    pub fn merge_members(&mut self, devices: &[Device], removed: &[Removed]) -> bool {
        let me = self.id().to_string();
        let Some(g) = &mut self.group else { return false };
        let mut changed = false;
        for r in removed {
            if !g.removed.iter().any(|x| x.id == r.id) {
                g.removed.push(r.clone());
                changed = true;
            }
        }
        for d in devices {
            if d.id == me || g.removed.iter().any(|r| r.id == d.id) {
                continue;
            }
            match g.devices.iter_mut().find(|x| x.id == d.id) {
                Some(x) => {
                    if x.name != d.name && !d.name.is_empty() {
                        x.name = d.name.clone();
                        changed = true;
                    }
                    if d.relay.is_some() && x.relay != d.relay {
                        x.relay = d.relay.clone();
                        changed = true;
                    }
                    // what it says now first, then what was known before
                    // (the oldest dropped), so a new address is never lost
                    let mut addrs: Vec<String> = d.addrs.iter().take(8).cloned().collect();
                    for a in &x.addrs {
                        if !addrs.contains(a) {
                            addrs.push(a.clone());
                        }
                    }
                    addrs.truncate(8);
                    if addrs != x.addrs {
                        x.addrs = addrs;
                        changed = true;
                    }
                }
                None => {
                    g.devices.push(Device { last_sync: None, ..d.clone() });
                    changed = true;
                }
            }
        }
        let before = g.devices.len();
        g.devices.retain(|d| !g.removed.iter().any(|r| r.id == d.id));
        changed || g.devices.len() != before
    }
}
