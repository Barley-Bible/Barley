//! Desktop: syncing goes on in `barley --sync-background` after the window
//! closes, and stops when Barley opens again.
#![cfg(all(unix, not(target_os = "android")))]

use std::time::{Duration, Instant};

fn wait(what: &str, secs: u64, mut f: impl FnMut() -> bool) {
    let t = Instant::now();
    while !f() {
        assert!(t.elapsed() < Duration::from_secs(secs), "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[test]
fn background_sync_merges_into_the_files_and_stops_when_asked() {
    let root = std::env::temp_dir().join(format!("barley-bg-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (data, lib, phone_dir) = (root.join("laptop"), root.join("laptop/library"), root.join("phone"));
    std::fs::create_dir_all(&lib).unwrap();
    std::fs::create_dir_all(&phone_dir).unwrap();

    // pair the laptop's identity with a phone, then let the laptop's window "close"
    let laptop = barley_sync::Sync::start(&data.join("sync.json"), "Laptop").unwrap();
    let phone = barley_sync::Sync::start(&phone_dir.join("sync.json"), "Phone").unwrap();
    phone.join(&laptop.invite().unwrap()).unwrap();
    wait("pairing", 30, || phone.status().paired && !phone.status().joining);
    drop(laptop);

    // the phone has a note to share
    let mut notes = barley_core::Notes::load(&phone_dir.join("notes.json")).unwrap();
    notes.add(barley_core::Anchor::verses(barley_core::sheaf_refs::book("Ps").unwrap(), 23, 1, 1), "Written on the phone.").unwrap();
    phone.set_local(barley::syncdata::payload(Some(&notes), None));

    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_barley")).arg("--sync-background").arg("--library").arg(&lib).spawn().unwrap();
    wait("the pid file", 10, || data.join("sync-background.pid").exists());
    wait("the phone's note in the laptop's notes file", 40, || {
        phone.sync_now();
        std::thread::sleep(Duration::from_millis(400));
        std::fs::read_to_string(data.join("notes.json")).is_ok_and(|t| t.contains("Written on the phone."))
    });

    // opening Barley stops it
    let t = Instant::now();
    barley::background::stop_running(&lib);
    let status = child.wait().unwrap();
    assert!(status.success(), "it stopped cleanly: {status:?}");
    assert!(t.elapsed() < Duration::from_secs(5), "within the polite wait");
    assert!(!data.join("sync-background.pid").exists() && !data.join("sync-background.stop").exists());

    // a stale pid file naming some other process is ignored, never killed
    let mut other = std::process::Command::new("sleep").arg("30").spawn().unwrap();
    std::fs::write(data.join("sync-background.pid"), other.id().to_string()).unwrap();
    barley::background::stop_running(&lib);
    assert!(other.try_wait().unwrap().is_none(), "not a Barley: left running");
    assert!(!data.join("sync-background.pid").exists());
    other.kill().unwrap();
    let _ = other.wait();
}
