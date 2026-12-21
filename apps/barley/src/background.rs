//! Syncing after the window closes (desktop; PLAN.md D32).
//!
//! When Barley's window closes and sync is set up with "keep syncing" on,
//! Barley starts itself again as `barley --sync-background --library DIR`:
//! no window, only the sync service, merging what arrives into the notes
//! and progress files. When Barley opens, it first asks that process to stop
//! and waits for it, so only one process ever writes the files and uses the
//! device's sync key.
//!
//! The process writes its id to `sync-background.pid` beside the library
//! data. To stop it, Barley creates `sync-background.stop`; the process
//! checks for it every half second, between merges, removes both files and
//! exits. A process that doesn't stop within five seconds is ended with
//! SIGTERM (files are written by rename, so an interrupted write loses
//! nothing).

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use barley_core::{Notes, Progress, Store};

const PID: &str = "sync-background.pid";
const STOP: &str = "sync-background.stop";
/// The argument that starts the background process.
pub const ARG: &str = "--sync-background";

fn data_dir(library_dir: &Path) -> PathBuf {
    Store::for_library(library_dir).sync_path().parent().map(Path::to_path_buf).unwrap_or_else(|| library_dir.to_path_buf())
}

/// The id of a running background process for this library, if any. The
/// process must be alive and be a Barley in background mode (a stale file
/// naming a reused id is ignored).
fn running(dir: &Path) -> Option<i32> {
    let pid: i32 = std::fs::read_to_string(dir.join(PID)).ok()?.trim().parse().ok()?;
    let cmdline = std::fs::read(format!("/proc/{pid}/cmdline")).ok()?;
    cmdline.split(|&b| b == 0).any(|a| a == ARG.as_bytes()).then_some(pid)
}

/// Stop the background process for this library, if one runs, and wait for
/// it. Call before the app starts syncing.
pub fn stop_running(library_dir: &Path) {
    let dir = data_dir(library_dir);
    let Some(pid) = running(&dir) else {
        let _ = std::fs::remove_file(dir.join(PID));
        let _ = std::fs::remove_file(dir.join(STOP));
        return;
    };
    let _ = std::fs::write(dir.join(STOP), b"");
    let t = Instant::now();
    while running(&dir) == Some(pid) && t.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(100));
    }
    if running(&dir) == Some(pid) {
        // SAFETY: kill only sends a signal to a process we checked is ours.
        unsafe { libc::kill(pid, libc::SIGTERM) };
        let t = Instant::now();
        while running(&dir) == Some(pid) && t.elapsed() < Duration::from_secs(2) {
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    let _ = std::fs::remove_file(dir.join(PID));
    let _ = std::fs::remove_file(dir.join(STOP));
}

/// After the window has closed: start the background process if sync is
/// set up and keeping it running is on.
pub fn start_if_wanted(library_dir: &Path) {
    let path = Store::for_library(library_dir).sync_path();
    let Ok(st) = barley_sync::state::State::load(&path, "") else { return };
    if st.group.is_none() || !st.background {
        return;
    }
    let Some(exe) = crate::update::program() else { return };
    use std::os::unix::process::CommandExt;
    let _ = std::process::Command::new(exe)
        .arg(ARG)
        .arg("--library")
        .arg(library_dir)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        // its own process group, so closing a terminal doesn't end it
        .process_group(0)
        .spawn();
}

/// The background process: sync until asked to stop.
pub fn run(library_dir: &Path) -> Result<(), String> {
    let dir = data_dir(library_dir);
    let store = Store::for_library(library_dir);
    if running(&dir).is_some_and(|p| p != std::process::id() as i32) {
        return Err("another background sync is running for this library".into());
    }
    let _ = std::fs::remove_file(dir.join(STOP));
    std::fs::write(dir.join(PID), std::process::id().to_string()).map_err(|e| e.to_string())?;
    let r = sync_until_stopped(&dir, &store);
    let _ = std::fs::remove_file(dir.join(PID));
    let _ = std::fs::remove_file(dir.join(STOP));
    r
}

fn sync_until_stopped(dir: &Path, store: &Store) -> Result<(), String> {
    // files that can't be read are left alone, as in the app
    let mut notes = Notes::load(&store.notes_path()).map_err(|e| e.to_string())?;
    let mut progress = Progress::load(&store.progress_path()).map_err(|e| e.to_string())?;
    let st = barley_sync::state::State::load(&store.sync_path(), "").map_err(|e| e.to_string())?;
    if st.group.is_none() {
        return Ok(());
    }
    let sync = barley_sync::Sync::start_with(&store.sync_path(), &crate::syncdata::device_name(), crate::syncfolder::options(store)).map_err(|e| e.to_string())?;
    sync.set_local(crate::syncdata::payload(Some(&notes), Some(&progress)));
    sync.sync_now();
    while !dir.join(STOP).exists() {
        std::thread::sleep(Duration::from_millis(500));
        let mut changed = false;
        for r in sync.take_received() {
            let c = crate::syncdata::merge(&r.data, Some(&mut notes), Some(&mut progress));
            changed |= c.notes_changed() || c.progress > 0;
        }
        if changed {
            // pass the merged data on to the other devices
            sync.set_local(crate::syncdata::payload(Some(&notes), Some(&progress)));
            sync.sync_now();
        }
        if !sync.status().paired {
            break;
        }
    }
    Ok(())
}
