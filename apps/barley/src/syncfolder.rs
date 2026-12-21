//! The sync folder as Barley reaches it: a plain path on the desktop; on
//! Android a folder chosen in the system picker, read and written through
//! `MainActivity` with the system's document access (apps can't open shared
//! folders by path there).

use std::sync::Arc;

use barley_sync::{DropBox, FsFolder};

/// How the sync service opens the chosen folder, and answers the other
/// devices' questions to the study assistant.
pub fn options(store: &barley_core::Store) -> barley_sync::Options {
    barley_sync::Options { open_folder: Some(Arc::new(open)), responder: Some(crate::assistant::responder(barley_core::Store::new(&store.data_dir))), ..Default::default() }
}

fn open(folder: &str) -> barley_sync::Result<Box<dyn DropBox>> {
    #[cfg(target_os = "android")]
    if folder.starts_with("content://") {
        return Ok(Box::new(android::SafFolder { tree: folder.to_string() }));
    }
    let p = std::path::Path::new(folder);
    if !p.is_dir() {
        return Err(barley_sync::Error::Invalid(format!("{folder} is not a folder")));
    }
    Ok(Box::new(FsFolder::new(p)))
}

/// The folder's name, for showing.
pub fn display(folder: &str) -> String {
    #[cfg(target_os = "android")]
    if folder.starts_with("content://") {
        return crate::picker::call_activity_string_arg("syncFolderName", folder).unwrap_or_else(|_| folder.to_string());
    }
    folder.to_string()
}

#[cfg(target_os = "android")]
mod android {
    use barley_sync::{DropBox, Error, Result};
    use base64::Engine;
    use base64::engine::general_purpose::STANDARD;

    pub struct SafFolder {
        pub tree: String,
    }

    /// "ok\n…" → the rest; "error\n…" → the error.
    fn reply(r: std::result::Result<String, String>) -> Result<String> {
        let r = r.map_err(Error::Invalid)?;
        match r.split_once('\n') {
            Some(("ok", rest)) => Ok(rest.to_string()),
            Some((_, e)) => Err(Error::Invalid(e.to_string())),
            None => Err(Error::Invalid(r)),
        }
    }

    impl DropBox for SafFolder {
        fn list(&self, dir: &str) -> Result<Vec<(String, u64)>> {
            let r = reply(crate::picker::call_activity_string_arg("syncList", &format!("{}\n{dir}", self.tree)))?;
            Ok(r.lines()
                .filter_map(|l| l.split_once('\t'))
                .filter(|(n, _)| barley_sync::folder::is_safe_name(n))
                .map(|(n, s)| (n.to_string(), s.parse::<i64>().unwrap_or(0) as u64))
                .collect())
        }

        fn read(&self, dir: &str, name: &str) -> Result<Vec<u8>> {
            let r = reply(crate::picker::call_activity_string_arg("syncRead", &format!("{}\n{dir}\n{name}", self.tree)))?;
            STANDARD.decode(r.trim()).map_err(|e| Error::Invalid(e.to_string()))
        }

        fn write(&self, dir: &str, name: &str, bytes: &[u8]) -> Result<()> {
            reply(crate::picker::call_activity_string_arg("syncWrite", &format!("{}\n{dir}\n{name}\n{}", self.tree, STANDARD.encode(bytes)))).map(|_| ())
        }
    }
}
