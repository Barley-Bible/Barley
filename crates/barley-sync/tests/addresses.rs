//! Devices stay reachable at the addresses the others have for them: the
//! same port after a restart, and a new address never dropped for old ones.

use std::time::{Duration, Instant};

use barley_sync::state::{Device, State};
use barley_sync::{Options, Sync};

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

#[test]
fn a_restarted_device_is_found_where_it_was_without_mdns() {
    let d = dir("port");
    // no mDNS: on networks that block it, only the addresses kept from pairing find a device
    let no_mdns = || Options { mdns: false, ..Default::default() };
    let pc = Sync::start_with(&d.join("a/sync.json"), "Computer", no_mdns()).unwrap();
    let phone = Sync::start_with(&d.join("b/sync.json"), "Phone", no_mdns()).unwrap();
    phone.join(&pc.invite().unwrap()).unwrap();
    wait("pairing", || phone.status().paired && !phone.status().joining);
    let port = State::load(&d.join("a/sync.json"), "").unwrap().port;
    assert!(port.is_some(), "the port is kept when the group is made");

    // the computer starts again: the same port, so the phone still reaches it
    drop(pc);
    std::thread::sleep(Duration::from_millis(500));
    let pc = Sync::start_with(&d.join("a/sync.json"), "Computer", no_mdns()).unwrap();
    assert_eq!(State::load(&d.join("a/sync.json"), "").unwrap().port, port);
    pc.set_local(b"after the restart".to_vec());
    phone.sync_now();
    let mut got = vec![];
    wait("the phone to reach the restarted computer", || {
        got.extend(phone.take_received());
        got.iter().any(|r| r.data == b"after the restart")
    });
}

#[test]
fn new_addresses_come_first_and_are_never_dropped() {
    let d = dir("addrs");
    let mut st = State::load(&d.join("sync.json"), "Phone").unwrap();
    let old: Vec<String> = (0..8).map(|i| format!("192.168.1.{i}:4000")).collect();
    let pc = |addrs: Vec<String>| Device { id: "pc".into(), name: "Computer".into(), addrs, added: 0, last_sync: None, relay: None };
    st.group = Some(barley_sync::state::Group { key: barley_sync::bundle::GroupKey::generate().unwrap(), devices: vec![pc(old.clone())], removed: vec![] });
    // eight old addresses known; the computer now says it is somewhere new
    assert!(st.merge_members(&[pc(vec!["10.0.0.5:4000".into()])], &[]));
    let addrs = &st.group.as_ref().unwrap().devices[0].addrs;
    assert_eq!(addrs.len(), 8);
    assert_eq!(addrs[0], "10.0.0.5:4000", "{addrs:?}");
    assert_eq!(addrs[1..], old[..7]);
    // told the same again: nothing changes
    assert!(!st.merge_members(&[pc(vec!["10.0.0.5:4000".into()])], &[]));
}
