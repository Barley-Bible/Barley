//! Three devices on one machine: pair, sync both ways, and pass the group on.

use std::time::{Duration, Instant};

use barley_sync::{Received, Sync};

fn dir(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("barley-sync-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn wait(what: &str, mut f: impl FnMut() -> bool) {
    let t = Instant::now();
    while !f() {
        assert!(t.elapsed() < Duration::from_secs(30), "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Wait until a device has received this data.
fn receives(s: &Sync, data: &[u8], got: &mut Vec<Received>) {
    wait(&format!("{:?}", String::from_utf8_lossy(data)), || {
        got.extend(s.take_received());
        got.iter().any(|r| r.data == data)
    });
}

#[test]
fn pair_sync_and_pass_the_group_on() {
    let d = dir("three");
    let a = Sync::start(&d.join("a/sync.json"), "Laptop").unwrap();
    let b = Sync::start(&d.join("b/sync.json"), "Phone").unwrap();
    assert!(!a.status().paired && !b.status().paired);

    // A invites, B joins
    let inv = a.invite().unwrap();
    assert!(a.status().inviting.is_some());
    b.join(&inv).unwrap();
    wait("B to join", || b.status().paired && !b.status().joining);
    assert_eq!(b.status().message, Some(Ok("Joined Laptop. Syncing now.".into())), "{:?}", b.status());
    assert_eq!(a.status().devices.iter().map(|d| d.name.as_str()).collect::<Vec<_>>(), ["Phone"]);
    assert!(a.status().inviting.is_none(), "an invitation works once");

    // the same invitation can't be used again
    let c0 = Sync::start(&d.join("c0/sync.json"), "Thief").unwrap();
    c0.join(&inv).unwrap();
    wait("the second use to fail", || !c0.status().joining && c0.status().message.is_some());
    assert!(matches!(c0.status().message, Some(Err(ref e)) if e.contains("already used")), "{:?}", c0.status());
    assert!(!c0.status().paired);

    // both ways
    a.set_local(b"from the laptop".to_vec());
    b.set_local(b"from the phone".to_vec());
    b.sync_now();
    let (mut got_a, mut got_b) = (vec![], vec![]);
    receives(&a, b"from the phone", &mut got_a);
    receives(&b, b"from the laptop", &mut got_b);
    assert_eq!(got_a.iter().find(|r| r.data == b"from the phone").unwrap().from, "Phone");

    // the same data isn't handed over twice
    b.sync_now();
    std::thread::sleep(Duration::from_secs(2));
    assert!(a.take_received().is_empty());

    // a third device joins through the phone, and the laptop learns of it
    let c = Sync::start(&d.join("c/sync.json"), "Tablet").unwrap();
    c.join(&b.invite().unwrap()).unwrap();
    wait("C to join", || c.status().paired);
    assert_eq!(c.status().devices.len(), 2, "the phone told it about the laptop: {:?}", c.status().devices);
    b.sync_now();
    wait("the laptop to learn of the tablet", || a.status().devices.iter().any(|d| d.name == "Tablet"));
    c.set_local(b"from the tablet".to_vec());
    c.sync_now();
    let mut got = vec![];
    receives(&a, b"from the tablet", &mut got);

    // kept across a restart
    drop(a);
    let a = Sync::start(&d.join("a/sync.json"), "Laptop").unwrap();
    assert!(a.status().paired && a.status().devices.len() == 2);

    // a removed device is no longer synced with
    let tablet = a.status().devices.iter().find(|x| x.name == "Tablet").unwrap().id.clone();
    a.remove(&tablet).unwrap();
    assert_eq!(a.status().devices.len(), 1);
    c.set_local(b"after removal".to_vec());
    c.sync_now();
    std::thread::sleep(Duration::from_secs(3));
    assert!(!a.take_received().iter().any(|r| r.data == b"after removal"), "the laptop refuses the removed tablet");

    // sync.json holds secrets: owner-only
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(d.join("a/sync.json")).unwrap().permissions().mode() & 0o777, 0o600);
    }
}
