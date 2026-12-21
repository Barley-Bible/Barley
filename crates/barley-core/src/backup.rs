//! Full backup and restore: one readable JSON file with the user's notes,
//! labels, reading plans and progress, settings and reading place, and the
//! lists of trusted publisher keys, repositories and installed resources.
//!
//! - Never in a backup: the sync keys (`sync.json`) and the resources
//!   themselves (large, and installed again from their source, verified).
//! - Restoring merges the notes and the progress with what is here (newer
//!   wins), so nothing made on this device since is lost. Settings and the
//!   reading place are replaced only if asked.
//! - Trust is never restored silently: the backup's keys are listed, and only
//!   the ones the user ticks are added (a backup file could have been
//!   changed; trust decides which packs install).
//! - The whole file is checked before anything changes.

use serde::{Deserialize, Serialize};

use crate::{Error, InstalledResource, KeyInfo, Notes, Progress, Reading, Result, Settings, Store};

const FORMAT: u32 = 1;
/// Larger files are refused.
pub const MAX_BYTES: u64 = 96 << 20;

/// A resource that was installed when the backup was made.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResourceRef {
    pub id: String,
    pub title: String,
    pub version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Backup {
    pub barley_backup: u32,
    /// Unix seconds.
    pub made: u64,
    /// The device it was made on.
    pub device: String,
    #[serde(default)]
    pub notes: Option<String>,
    #[serde(default)]
    pub progress: Option<String>,
    #[serde(default)]
    pub settings: Option<String>,
    #[serde(default)]
    pub reading: Option<String>,
    /// Trust store lines (publisher keys and roots).
    #[serde(default)]
    pub trust: Vec<String>,
    #[serde(default)]
    pub repositories: Vec<String>,
    #[serde(default)]
    pub resources: Vec<ResourceRef>,
}

/// "barley-backup-2026-12-05.json"
pub fn file_name() -> String {
    crate::notes::export_name().replace("barley-notes-", "barley-backup-")
}

/// Make a backup of everything in this store.
pub fn make(store: &Store, device: &str) -> Result<Vec<u8>> {
    let read = |p: std::path::PathBuf| -> Result<Option<String>> {
        match std::fs::read_to_string(&p) {
            Ok(t) => Ok(Some(t)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(Error::Invalid(format!("{} can't be read: {e}", p.display()))),
        }
    };
    // the user's own data must be readable, or the backup would be missing it
    let notes = Notes::load(&store.notes_path())?.export()?;
    let progress = Progress::load(&store.progress_path())?.export()?;
    let b = Backup {
        barley_backup: FORMAT,
        made: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0),
        device: device.into(),
        notes: Some(String::from_utf8_lossy(&notes).into_owned()),
        progress: Some(String::from_utf8_lossy(&progress).into_owned()),
        settings: read(store.settings_path())?,
        reading: read(store.reading_path())?,
        trust: store.keys().map(|k| k.into_iter().map(|k| k.line).collect()).unwrap_or_default(),
        repositories: store.remotes(),
        resources: store.installed().unwrap_or_default().into_iter().map(|r: InstalledResource| ResourceRef { id: r.id, title: r.title, version: r.version }).collect(),
    };
    serde_json::to_vec_pretty(&b).map_err(|e| Error::Invalid(e.to_string()))
}

/// What a backup holds, checked, for showing before restoring.
#[derive(Debug, Clone)]
pub struct Contents {
    pub backup: Backup,
    pub notes: usize,
    pub chapters_read: usize,
    /// The backup's keys, read; those already trusted here are marked so.
    pub keys: Vec<KeyInfo>,
    /// Repositories this device doesn't list yet.
    pub new_repositories: Vec<String>,
    /// Resources the backup's device had that aren't installed here.
    pub missing: Vec<ResourceRef>,
}

/// Whether these bytes look like a backup (rather than a notes export).
pub fn is_backup(bytes: &[u8]) -> bool {
    serde_json::from_slice::<serde_json::Value>(bytes).is_ok_and(|v| v.get("barley_backup").is_some())
}

/// Read and check a backup. Nothing is changed.
pub fn read(store: &Store, bytes: &[u8]) -> Result<Contents> {
    if bytes.len() as u64 > MAX_BYTES {
        return Err(Error::Invalid(format!("the file is larger than {} MiB, too large for a backup", MAX_BYTES >> 20)));
    }
    let b: Backup = serde_json::from_slice(bytes).map_err(|e| Error::Invalid(format!("the backup can't be read: {e}")))?;
    if b.barley_backup != FORMAT {
        return Err(Error::Invalid(format!("the backup is in a newer format ({}); update Barley to restore it", b.barley_backup)));
    }
    let notes = match &b.notes {
        Some(t) => crate::notes::check(t, "the backup's notes")?,
        None => 0,
    };
    let chapters_read = match &b.progress {
        Some(t) => Progress::check(t.as_bytes())?,
        None => 0,
    };
    if let Some(t) = &b.settings {
        Settings::parse(t, "the backup's settings")?;
    }
    if let Some(t) = &b.reading {
        Reading::parse(t, "the backup's reading place")?;
    }
    let mut keys = vec![];
    for line in &b.trust {
        keys.push(store.read_key(line).map_err(|e| Error::Invalid(format!("a trusted key in the backup can't be read: {e}")))?);
    }
    let have = store.remotes();
    let new_repositories = b.repositories.iter().filter(|r| !have.contains(r)).cloned().collect();
    let installed: Vec<String> = store.installed().unwrap_or_default().into_iter().map(|r| r.id).collect();
    let missing = b.resources.iter().filter(|r| !installed.contains(&r.id)).cloned().collect();
    Ok(Contents { backup: b, notes, chapters_read, keys, new_repositories, missing })
}

/// What to restore besides notes and progress.
#[derive(Debug, Clone, Default)]
pub struct Choices {
    /// Replace the settings and the reading place with the backup's.
    pub settings_and_place: bool,
    /// Add the backup's repositories this device doesn't list.
    pub repositories: bool,
    /// Trust these of the backup's keys (their lines, as ticked).
    pub keys: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Restored {
    pub notes: Option<crate::Merged>,
    pub progress: usize,
    pub settings_and_place: bool,
    pub repositories: usize,
    pub keys: usize,
}

/// Restore a checked backup into this store, merging notes and progress
/// into the ones given (which save themselves).
pub fn restore(store: &Store, c: &Contents, choices: &Choices, notes: &mut Notes, progress: &mut Progress) -> Result<Restored> {
    let b = &c.backup;
    let mut r = Restored::default();
    if let Some(t) = &b.notes {
        r.notes = Some(notes.merge(t.as_bytes())?);
    }
    if let Some(t) = &b.progress {
        r.progress = progress.merge(t.as_bytes())?;
    }
    if choices.settings_and_place {
        if let Some(t) = &b.settings {
            Settings::parse(t, "the backup's settings")?.save(&store.settings_path())?;
        }
        if let Some(t) = &b.reading {
            Reading::parse(t, "the backup's reading place")?.save(&store.reading_path())?;
        }
        r.settings_and_place = true;
    }
    if choices.repositories {
        for url in &c.new_repositories {
            store.add_remote(url)?;
            r.repositories += 1;
        }
    }
    for k in c.keys.iter().filter(|k| !k.trusted && choices.keys.contains(&k.line)) {
        store.add_key(k)?;
        r.keys += 1;
    }
    Ok(r)
}
