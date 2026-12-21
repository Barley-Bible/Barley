//! A log of crashes (Rust panics), kept beside the library so that after a
//! crash the next start can show what happened (Settings › Crash log). It
//! holds the panic message, where it happened, and a backtrace; nothing
//! else about the user. Only the newest entries are kept.

use std::io::Write;
use std::path::{Path, PathBuf};

const FILE_NAME: &str = "crash.log";
/// The most the log keeps; older entries are dropped.
const MAX_BYTES: usize = 64 * 1024;

/// Where the log is kept for a library.
pub fn path(library_dir: &Path) -> PathBuf {
    barley_core::Store::for_library(library_dir).settings_path().with_file_name(FILE_NAME)
}

/// Record panics in the log (then let the earlier hook run, so a crash
/// still ends the app as before).
pub fn install(library_dir: &Path) {
    let file = path(library_dir);
    let previous = std::panic::take_hook();
    #[cfg(target_os = "android")]
    let main = std::thread::current().id();
    std::panic::set_hook(Box::new(move |info| {
        let backtrace = std::backtrace::Backtrace::force_capture();
        let thread = std::thread::current().name().unwrap_or("unnamed").to_string();
        let entry = format!("== {} · Barley {} · thread {thread}\n{info}\n{backtrace}\n\n", now_utc(), env!("CARGO_PKG_VERSION"));
        let _ = append(&file, &entry);
        previous(info);
        // Android keeps the process after the app's thread unwinds and starts
        // it again in the same process, where the shell can't start twice:
        // end the process, so the next launch is a fresh one.
        #[cfg(target_os = "android")]
        if std::thread::current().id() == main {
            std::process::abort();
        }
    }));
}

fn append(file: &Path, entry: &str) -> std::io::Result<()> {
    let mut text = std::fs::read_to_string(file).unwrap_or_default();
    text.push_str(entry);
    if text.len() > MAX_BYTES {
        // keep the newest, from the start of an entry
        let cut = text.len() - MAX_BYTES;
        let from = text[cut..].find("== ").map_or(cut, |i| cut + i);
        text = text[from..].to_string();
    }
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut f = std::fs::File::create(file)?;
    f.write_all(text.as_bytes())
}

/// The log's text (empty if there is none).
pub fn read(library_dir: &Path) -> String {
    std::fs::read_to_string(path(library_dir)).unwrap_or_default()
}

pub fn clear(library_dir: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(path(library_dir)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// The time now, as `2026-12-13 10:30:12 UTC`.
fn now_utc() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let (days, rest) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // days since 1970-01-01 to a civil date (Howard Hinnant's algorithm)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02} UTC", rest / 3600, rest % 3600 / 60, rest % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_are_kept_newest_last_and_trimmed() {
        let d = std::env::temp_dir().join(format!("barley-crashlog-{}", std::process::id()));
        let lib = d.join("library");
        let file = path(&lib);
        append(&file, "== one\nfirst\n\n").unwrap();
        append(&file, "== two\nsecond\n\n").unwrap();
        assert_eq!(read(&lib), "== one\nfirst\n\n== two\nsecond\n\n");
        let big = format!("== big\n{}\n\n", "x".repeat(MAX_BYTES));
        append(&file, &big).unwrap();
        append(&file, "== last\n\n").unwrap();
        let text = read(&lib);
        assert!(text.len() <= MAX_BYTES && text.starts_with("== ") && text.ends_with("== last\n\n"), "{}", &text[..40]);
        clear(&lib).unwrap();
        assert_eq!(read(&lib), "");
        clear(&lib).unwrap();
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_time_is_written_as_a_date() {
        let t = now_utc();
        assert!(t.len() == 23 && t.ends_with(" UTC") && t.starts_with("20"), "{t}");
    }
}
