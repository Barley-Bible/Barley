//! Choosing files and folders to install from.
//!
//! - Desktop: the desktop's own dialog (xdg-desktop-portal on Linux, via
//!   `rfd`). It blocks, so call it off the UI thread.
//! - Android: the system picker (Storage Access Framework, no Google
//!   services). `MainActivity` copies the choice into the inbox and writes
//!   [`MARKER`]; "Open with" and "Share" arrive the same way. The UI watches
//!   for the marker with [`take_marker`].
//!
//! Nothing chosen here is trusted: every pack is verified before Barley
//! shows it as good, and again in full at install.

use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    Files,
    Folder,
}

/// Written by `MainActivity` into the inbox when a copy finishes. The first
/// line says what finished:
/// - `ok\n<folder>` or `error\n<message>`: packs and keys chosen or received
/// - `notes\n<file>` or `notes-error\n<message>`: a notes file to import
/// - `update\n` or `update-error\n<message>`: files chosen for an update
/// - `exported\n<name>` or `export-error\n<message>`: notes saved
pub const MARKER: &str = ".barley-picked";

/// What `MainActivity` reported.
#[derive(Debug, PartialEq, Eq)]
pub enum Marker {
    /// A folder in the inbox holding the files chosen or received.
    Received(Result<PathBuf, String>),
    /// A copy of a notes file to import, in the inbox.
    Notes(Result<PathBuf, String>),
    /// Notes exported: where to (as the system names it).
    Exported(Result<String, String>),
    /// Files chosen for an update, copied into `update::picked_dir`.
    Update(Result<(), String>),
    /// A folder chosen to sync through: its document tree address.
    SyncFolder(Result<String, String>),
}

/// Read and remove the marker, if something has arrived.
pub fn take_marker(inbox: &Path) -> Option<Marker> {
    let path = inbox.join(MARKER);
    let text = std::fs::read_to_string(&path).ok()?;
    let _ = std::fs::remove_file(&path);
    let (status, rest) = text.split_once('\n').unwrap_or((text.as_str(), ""));
    let rest = rest.trim();
    let failed = |what: &str| if rest.is_empty() { what.to_string() } else { rest.to_string() };
    // only paths inside the inbox are accepted from the marker (resolved,
    // so "inbox/../.." can't leave it)
    let inside = |p: PathBuf, ok: bool| {
        let within = matches!((std::fs::canonicalize(&p), std::fs::canonicalize(inbox)), (Ok(a), Ok(b)) if a.starts_with(&b));
        if within && ok { Ok(p) } else { Err(format!("unexpected location {rest:?}")) }
    };
    Some(match status {
        "ok" => Marker::Received({
            let p = PathBuf::from(rest);
            let d = p.is_dir();
            inside(p, d)
        }),
        "notes" => Marker::Notes({
            let p = PathBuf::from(rest);
            let f = p.is_file();
            inside(p, f)
        }),
        "notes-error" => Marker::Notes(Err(failed("the notes file could not be copied"))),
        "update" => Marker::Update(Ok(())),
        "update-error" => Marker::Update(Err(failed("the files could not be copied"))),
        "exported" => Marker::Exported(Ok(rest.to_string())),
        "export-error" => Marker::Exported(Err(failed("the notes could not be saved"))),
        "syncfolder" if rest.starts_with("content://") && !rest.contains(['\n', '\r']) => Marker::SyncFolder(Ok(rest.to_string())),
        "syncfolder" | "syncfolder-error" => Marker::SyncFolder(Err(failed("the folder could not be used"))),
        _ => Marker::Received(Err(failed("the files could not be copied"))),
    })
}

/// Desktop: show the dialog and return the chosen paths (empty if cancelled).
#[cfg(not(target_os = "android"))]
pub fn pick_blocking(kind: Pick) -> Vec<PathBuf> {
    let d = rfd::FileDialog::new().set_title("Choose Sheaf files or a repository folder");
    match kind {
        Pick::Files => d.add_filter("Sheaf packs, your own .sheaf files, publisher keys", &["sheafpack", "sheaf", "pub"]).pick_files().unwrap_or_default(),
        Pick::Folder => d.pick_folder().into_iter().collect(),
    }
}

/// Desktop: choose the files of an update.
#[cfg(not(target_os = "android"))]
pub fn pick_update_blocking() -> Vec<PathBuf> {
    rfd::FileDialog::new().set_title("Choose barley.release (and the download beside it)").add_filter("Barley update", &["release", "gz"]).pick_files().unwrap_or_default()
}

/// Desktop: ask where to save exported notes.
#[cfg(not(target_os = "android"))]
pub fn save_notes_blocking(name: &str) -> Option<PathBuf> {
    rfd::FileDialog::new().set_title("Export notes").set_file_name(name).add_filter("Barley notes", &["json"]).save_file()
}

/// Desktop: choose where to save a notebook as Markdown.
#[cfg(not(target_os = "android"))]
pub fn save_markdown_blocking(name: &str) -> Option<PathBuf> {
    rfd::FileDialog::new().set_title("Export as Markdown").set_file_name(name).add_filter("Markdown", &["md"]).save_file()
}

/// Desktop: choose where to save a backup.
#[cfg(not(target_os = "android"))]
pub fn save_backup_blocking(name: &str) -> Option<PathBuf> {
    rfd::FileDialog::new().set_title("Save a backup").set_file_name(name).add_filter("Barley backup", &["json"]).save_file()
}

/// Desktop: choose a backup to restore.
#[cfg(not(target_os = "android"))]
pub fn pick_backup_blocking() -> Option<PathBuf> {
    rfd::FileDialog::new().set_title("Restore from a backup").add_filter("Barley backup", &["json"]).pick_file()
}

/// Desktop: choose a folder to sync through.
#[cfg(not(target_os = "android"))]
pub fn pick_sync_folder_blocking() -> Option<PathBuf> {
    rfd::FileDialog::new().set_title("Choose a folder to sync through").pick_folder()
}

/// Desktop: choose a notes file to import.
#[cfg(not(target_os = "android"))]
pub fn pick_notes_blocking() -> Option<PathBuf> {
    rfd::FileDialog::new().set_title("Import notes").add_filter("Barley notes", &["json"]).pick_file()
}

/// Android: choose a notes file to import; it arrives through the marker.
#[cfg(target_os = "android")]
pub fn request_notes() -> Result<(), String> {
    call_activity("pickNotes", None)
}

/// Android: let the user choose where to save this file (in the app's
/// files); the result arrives through the marker.
#[cfg(target_os = "android")]
pub fn export_file(path: &Path) -> Result<(), String> {
    call_activity("exportFile", Some(&path.to_string_lossy()))
}

/// Android: ask `MainActivity` to show the system picker. The result
/// arrives later through the inbox marker.
#[cfg(target_os = "android")]
pub fn request(kind: Pick) -> Result<(), String> {
    call_activity(
        match kind {
            Pick::Files => "pickFiles",
            Pick::Folder => "pickFolder",
        },
        None,
    )
}

/// A failed call's message. A Java exception it threw is logged and cleared:
/// left pending, it would make every later JNI call on this thread fail.
#[cfg(target_os = "android")]
fn failed(env: &mut jni::JNIEnv, method: &str, e: jni::errors::Error) -> String {
    if env.exception_check().unwrap_or(false) {
        let _ = env.exception_describe();
        let _ = env.exception_clear();
    }
    format!("{method}: {e}")
}

/// Call a `MainActivity` method taking nothing or one string.
#[cfg(target_os = "android")]
pub(crate) fn call_activity(method: &str, arg: Option<&str>) -> Result<(), String> {
    use jni::objects::{JObject, JValue};
    let app = dioxus_native::current_android_app();
    // SAFETY: android-activity gives a valid JavaVM pointer and a global
    // reference to the activity for the life of the app; JObject does not
    // delete references when dropped.
    let vm = unsafe { jni::JavaVM::from_raw(app.vm_as_ptr() as *mut jni::sys::JavaVM) }.map_err(|e| e.to_string())?;
    let mut env = vm.attach_current_thread().map_err(|e| e.to_string())?;
    let activity = unsafe { JObject::from_raw(app.activity_as_ptr() as jni::sys::jobject) };
    let r = match arg {
        None => env.call_method(&activity, method, "()V", &[]),
        Some(a) => {
            let s = env.new_string(a).map_err(|e| e.to_string())?;
            env.call_method(&activity, method, "(Ljava/lang/String;)V", &[JValue::Object(&s)])
        }
    };
    r.map_err(|e| failed(&mut env, method, e))?;
    Ok(())
}

/// Call a `MainActivity` method taking a string and returning one.
#[cfg(target_os = "android")]
pub(crate) fn call_activity_string_arg(method: &str, arg: &str) -> Result<String, String> {
    use jni::objects::{JObject, JString, JValue};
    let app = dioxus_native::current_android_app();
    // SAFETY: as in call_activity
    let vm = unsafe { jni::JavaVM::from_raw(app.vm_as_ptr() as *mut jni::sys::JavaVM) }.map_err(|e| e.to_string())?;
    let mut env = vm.attach_current_thread().map_err(|e| e.to_string())?;
    let activity = unsafe { JObject::from_raw(app.activity_as_ptr() as jni::sys::jobject) };
    let a = env.new_string(arg).map_err(|e| e.to_string())?;
    let r = env.call_method(&activity, method, "(Ljava/lang/String;)Ljava/lang/String;", &[JValue::Object(&a)]).and_then(|v| v.l());
    let obj = r.map_err(|e| failed(&mut env, method, e))?;
    if obj.is_null() {
        return Err(format!("{method} returned nothing"));
    }
    let s = JString::from(obj);
    let text: String = env.get_string(&s).map_err(|e| e.to_string())?.into();
    Ok(text)
}

/// Call a `MainActivity` method taking nothing and returning a string.
#[cfg(target_os = "android")]
pub(crate) fn call_activity_string(method: &str) -> Result<String, String> {
    use jni::objects::{JObject, JString};
    let app = dioxus_native::current_android_app();
    // SAFETY: as in call_activity
    let vm = unsafe { jni::JavaVM::from_raw(app.vm_as_ptr() as *mut jni::sys::JavaVM) }.map_err(|e| e.to_string())?;
    let mut env = vm.attach_current_thread().map_err(|e| e.to_string())?;
    let activity = unsafe { JObject::from_raw(app.activity_as_ptr() as jni::sys::jobject) };
    let r = env.call_method(&activity, method, "()Ljava/lang/String;", &[]).and_then(|v| v.l());
    let obj = r.map_err(|e| failed(&mut env, method, e))?;
    if obj.is_null() {
        return Err(format!("{method} returned nothing"));
    }
    let s = JString::from(obj);
    let text: String = env.get_string(&s).map_err(|e| e.to_string())?.into();
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marker() {
        let d = std::env::temp_dir().join(format!("barley-marker-{}", std::process::id()));
        let inbox = d.join("inbox");
        std::fs::create_dir_all(inbox.join("received")).unwrap();
        assert!(take_marker(&inbox).is_none());
        std::fs::write(inbox.join(MARKER), format!("ok\n{}", inbox.join("received").display())).unwrap();
        assert_eq!(take_marker(&inbox), Some(Marker::Received(Ok(inbox.join("received")))));
        assert!(!inbox.join(MARKER).exists(), "consumed");
        std::fs::write(inbox.join(MARKER), "ok\n/etc").unwrap();
        assert!(matches!(take_marker(&inbox), Some(Marker::Received(Err(_)))), "outside the inbox is refused");
        std::fs::write(inbox.join(MARKER), "error\na file is larger than 1 GiB").unwrap();
        assert_eq!(take_marker(&inbox), Some(Marker::Received(Err("a file is larger than 1 GiB".into()))));

        let notes = inbox.join("received").join("notes.json");
        std::fs::write(&notes, "{}").unwrap();
        std::fs::write(inbox.join(MARKER), format!("notes\n{}", notes.display())).unwrap();
        assert_eq!(take_marker(&inbox), Some(Marker::Notes(Ok(notes))));
        std::fs::write(inbox.join(MARKER), "notes\n/etc/passwd").unwrap();
        assert!(matches!(take_marker(&inbox), Some(Marker::Notes(Err(_)))), "outside the inbox is refused");
        std::fs::write(inbox.join(MARKER), format!("notes\n{}/../../../../../../etc/passwd", inbox.display())).unwrap();
        assert!(matches!(take_marker(&inbox), Some(Marker::Notes(Err(_)))), "outside the inbox is refused");
        std::fs::write(inbox.join(MARKER), format!("notes\n{}", inbox.join("received").display())).unwrap();
        assert!(matches!(take_marker(&inbox), Some(Marker::Notes(Err(_)))), "a folder is not a notes file");
        std::fs::write(inbox.join(MARKER), "notes-error\n").unwrap();
        assert_eq!(take_marker(&inbox), Some(Marker::Notes(Err("the notes file could not be copied".into()))));
        std::fs::write(inbox.join(MARKER), "update\n").unwrap();
        assert_eq!(take_marker(&inbox), Some(Marker::Update(Ok(()))));
        std::fs::write(inbox.join(MARKER), "update-error\ntoo many").unwrap();
        assert_eq!(take_marker(&inbox), Some(Marker::Update(Err("too many".into()))));
        std::fs::write(inbox.join(MARKER), "exported\nbarley-notes-2026-12-04.json").unwrap();
        assert_eq!(take_marker(&inbox), Some(Marker::Exported(Ok("barley-notes-2026-12-04.json".into()))));
        std::fs::write(inbox.join(MARKER), "export-error\nno space left").unwrap();
        assert_eq!(take_marker(&inbox), Some(Marker::Exported(Err("no space left".into()))));
    }
}
