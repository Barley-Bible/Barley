//! What Barley shares through device sync (`barley-sync` carries the bytes;
//! this decides what they hold): the notes and the reading progress, each
//! as its export file, in a small JSON envelope. Unknown parts are ignored,
//! so newer Barleys can add some.

use barley_core::{Merged, Notes, Progress};

const VERSION: u64 = 1;

/// This device's name, as other devices show it.
pub fn device_name() -> String {
    #[cfg(target_os = "android")]
    {
        crate::picker::call_activity_string("deviceName").ok().filter(|s| !s.trim().is_empty()).unwrap_or_else(|| "Android device".into())
    }
    #[cfg(target_os = "windows")]
    {
        std::env::var("COMPUTERNAME").ok().filter(|s| !s.trim().is_empty()).unwrap_or_else(|| "This computer".into())
    }
    #[cfg(not(any(target_os = "android", target_os = "windows")))]
    {
        std::fs::read_to_string("/etc/hostname").ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| "This computer".into())
    }
}

/// The data this device shares.
pub fn payload(notes: Option<&Notes>, progress: Option<&Progress>) -> Vec<u8> {
    let mut parts = serde_json::Map::new();
    if let Some(b) = notes.and_then(|n| n.export().ok()) {
        parts.insert("notes".into(), String::from_utf8_lossy(&b).into_owned().into());
    }
    if let Some(b) = progress.and_then(|p| p.export().ok()) {
        parts.insert("progress".into(), String::from_utf8_lossy(&b).into_owned().into());
    }
    serde_json::to_vec(&serde_json::json!({ "barley_sync": VERSION, "parts": parts })).unwrap_or_default()
}

/// What merging another device's data changed here.
#[derive(Debug, Default)]
pub struct Changes {
    pub notes: Option<Merged>,
    /// Chapters and plans changed.
    pub progress: usize,
    pub errors: Vec<String>,
}

impl Changes {
    pub fn notes_changed(&self) -> bool {
        self.notes.as_ref().is_some_and(Merged::changed)
    }

    /// "2 notes or bookmarks", "labels", "reading progress", … for a notice.
    pub fn describe(&self) -> Vec<String> {
        let mut out = vec![];
        if let Some(m) = &self.notes {
            let k = m.added + m.updated + m.removed;
            if k > 0 {
                out.push(if k == 1 { "1 note or bookmark".to_string() } else { format!("{k} notes or bookmarks") });
            }
            if m.labels > 0 {
                out.push("labels".into());
            }
            if m.conflicts > 0 {
                out.push(if m.conflicts == 1 { "1 note edited on both devices (both versions kept)".to_string() } else { format!("{} notes edited on both devices (both versions kept)", m.conflicts) });
            }
        }
        if self.progress > 0 {
            out.push("reading progress".into());
        }
        out
    }
}

/// Merge another device's data into these notes and this progress (each
/// saves itself when it changes).
pub fn merge(data: &[u8], notes: Option<&mut Notes>, progress: Option<&mut Progress>) -> Changes {
    let mut c = Changes::default();
    let v: serde_json::Value = match serde_json::from_slice(data) {
        Ok(v) => v,
        Err(_) => {
            c.errors.push("its data can't be read".into());
            return c;
        }
    };
    if v["barley_sync"] != VERSION {
        c.errors.push("it runs a newer Barley; update this one to sync with it".into());
        return c;
    }
    if let (Some(t), Some(n)) = (v["parts"]["notes"].as_str(), notes) {
        match n.merge(t.as_bytes()) {
            Ok(m) => c.notes = Some(m),
            Err(e) => c.errors.push(format!("its notes could not be merged: {e}")),
        }
    }
    if let (Some(t), Some(p)) = (v["parts"]["progress"].as_str(), progress) {
        match p.merge(t.as_bytes()) {
            Ok(k) => c.progress = k,
            Err(e) => c.errors.push(format!("its reading progress could not be merged: {e}")),
        }
    }
    c
}
