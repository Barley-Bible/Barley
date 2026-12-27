//! Two devices that only share a folder (as Syncthing or a USB stick would
//! carry it): no direct connection at all.

use std::time::{Duration, Instant};

use barley_sync::{Options, Sync};

fn wait(what: &str, secs: u64, mut f: impl FnMut() -> bool) {
    let t = Instant::now();
    while !f() {
        assert!(t.elapsed() < Duration::from_secs(secs), "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[test]
fn sync_through_a_shared_folder_only() {
    let d = std::env::temp_dir().join(format!("barley-sync-folder-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let shared = d.join("Sync");
    std::fs::create_dir_all(&shared).unwrap();

    // pairing needs the devices to meet once
    let a = Sync::start(&d.join("a/sync.json"), "Laptop").unwrap();
    let b = Sync::start(&d.join("b/sync.json"), "Phone").unwrap();
    b.join(&a.invite().unwrap()).unwrap();
    wait("pairing", 30, || b.status().paired && !b.status().joining);
    drop((a, b));

    // from now on they never connect; each has its own copy of the folder
    let (fa, fb) = (d.join("a-folder"), d.join("b-folder"));
    let only_folder = Options { direct: false, ..Default::default() };
    let a = Sync::start_with(&d.join("a/sync.json"), "Laptop", only_folder.clone()).unwrap();
    let b = Sync::start_with(&d.join("b/sync.json"), "Phone", only_folder).unwrap();
    assert!(a.set_folder(Some(d.join("nowhere").display().to_string())).is_err(), "a folder that doesn't exist is refused");
    std::fs::create_dir_all(&fa).unwrap();
    std::fs::create_dir_all(&fb).unwrap();
    a.set_folder(Some(fa.display().to_string())).unwrap();
    b.set_folder(Some(fb.display().to_string())).unwrap();

    a.set_local(b"notes from the laptop".to_vec());
    a.sync_now();
    let file_of = |dir: &std::path::Path| -> Vec<std::path::PathBuf> {
        let top = dir.join(barley_sync::folder::TOP);
        std::fs::read_dir(&top).into_iter().flatten().flatten().flat_map(|g| std::fs::read_dir(g.path()).into_iter().flatten().flatten().map(|f| f.path())).collect()
    };
    // the device may be writing again (a temporary beside its file): wait for the folder to settle
    let mut written = Vec::new();
    wait("the laptop's file", 20, || {
        written = file_of(&fa);
        written.iter().any(|p| p.extension().is_some_and(|e| e == "barley-sync")) && written.iter().all(|p| p.extension().is_some_and(|e| e == "barley-sync"))
    });
    assert_eq!(written.len(), 1, "one file per device, no temporary left: {written:?}");
    let bytes = std::fs::read(&written[0]).unwrap();
    assert!(!String::from_utf8_lossy(&bytes).contains("notes from the laptop"), "only ciphertext in the folder");

    // "Syncthing" copies the folder across
    let copy = |from: &std::path::Path, to: &std::path::Path| {
        for f in file_of(from) {
            let rel = f.strip_prefix(from).unwrap();
            std::fs::create_dir_all(to.join(rel).parent().unwrap()).unwrap();
            // a file renamed into place meanwhile (a device's temporary) is gone: skipped, as Syncthing would
            match std::fs::copy(&f, to.join(rel)) {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                r => {
                    r.unwrap();
                }
            }
        }
    };
    b.set_local(b"notes from the phone".to_vec());
    let mut got_b = vec![];
    wait("the phone to read the laptop's file", 30, || {
        // as Syncthing does, whenever a file changes
        copy(&fa, &fb);
        b.sync_now();
        std::thread::sleep(Duration::from_millis(200));
        got_b.extend(b.take_received());
        got_b.iter().any(|r| r.data == b"notes from the laptop")
    });
    assert_eq!(got_b[0].from, "Laptop");
    assert!(b.status().folder_result.as_ref().is_some_and(|r| r.is_ok()), "{:?}", b.status().folder_result);

    // and back
    let mut got_a = vec![];
    wait("the laptop to read the phone's file", 30, || {
        copy(&fb, &fa);
        a.sync_now();
        std::thread::sleep(Duration::from_millis(200));
        got_a.extend(a.take_received());
        got_a.iter().any(|r| r.data == b"notes from the phone")
    });

    // a file changed in the folder is refused, loudly
    let phone_file = file_of(&fa).into_iter().find(|p| p != &written[0]).unwrap();
    let mut bad = std::fs::read(&phone_file).unwrap();
    let n = bad.len() - 5;
    bad[n] ^= 1;
    std::fs::write(&phone_file, bad).unwrap();
    a.sync_now();
    wait("the damaged file to be reported", 30, || a.status().folder_result.as_ref().is_some_and(|r| r.is_err()));
    let e = a.status().folder_result.unwrap().unwrap_err();
    assert!(e.contains("Phone's file") && e.contains("failed its check"), "{e}");
    // the laptop still writes its own file
    a.set_local(b"later notes".to_vec());
    let before = std::fs::read(&written[0]).unwrap();
    a.sync_now();
    wait("the laptop to write again despite the bad file", 20, || std::fs::read(&written[0]).unwrap() != before);
}
