//! Requests between paired devices (`barley/ask/1`): a phone asking its
//! computer, the replies streamed, stopped, refused to others.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use barley_sync::{Options, Responder, Sync};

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

fn pair(a: &Sync, b: &Sync) {
    b.join(&a.invite().unwrap()).unwrap();
    wait("pairing", || b.status().paired && !b.status().joining);
}

#[test]
fn a_paired_device_answers_requests_and_no_one_else() {
    let d = dir("ask");
    // the computer: answers "slow" after a pause (a model reading its prompt), then in pieces; stops when told
    let asked_by = Arc::new(Mutex::new(vec![]));
    let stopped = Arc::new(AtomicBool::new(false));
    let calls = Arc::new(AtomicUsize::new(0));
    let (who, st, n) = (asked_by.clone(), stopped.clone(), calls.clone());
    let responder: Responder = Arc::new(move |from: &str, req: &[u8], send: &mut dyn FnMut(&[u8]) -> bool| {
        who.lock().unwrap().push(from.to_string());
        n.fetch_add(1, Ordering::Relaxed);
        if req == b"slow" {
            std::thread::sleep(Duration::from_millis(4500));
        }
        for piece in [&b"In the beginning "[..], b"God ", b"created."] {
            if !send(piece) {
                st.store(true, Ordering::Relaxed);
                return;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    });
    let laptop = Sync::start_with(&d.join("a/sync.json"), "Laptop", Options { responder: Some(responder), ..Default::default() }).unwrap();
    let phone = Sync::start(&d.join("b/sync.json"), "Phone").unwrap();
    pair(&laptop, &phone);
    let laptop_id = phone.status().devices[0].id.clone();
    let ask = phone.requester();

    // replies come in order, with "still working" while there is nothing to say
    let mut got: Vec<Vec<u8>> = vec![];
    ask.request(&laptop_id, b"slow", &mut |f| {
        got.push(f.to_vec());
        true
    })
    .unwrap();
    let words: Vec<&[u8]> = got.iter().filter(|f| !f.is_empty()).map(|f| f.as_slice()).collect();
    assert_eq!(words, [&b"In the beginning "[..], b"God ", b"created."]);
    assert!(got.iter().take_while(|f| f.is_empty()).count() >= 2, "still working, before the first word: {got:?}");
    assert_eq!(*asked_by.lock().unwrap(), ["Phone"]);

    // the asker stops: the computer hears it
    let mut n = 0;
    ask.request(&laptop_id, b"fast", &mut |f| {
        n += usize::from(!f.is_empty());
        n < 1
    })
    .unwrap();
    wait("the computer to stop", || stopped.load(Ordering::Relaxed));

    // a device taken out of the group is refused, though it still thinks itself in it
    let tablet = Sync::start(&d.join("c/sync.json"), "Tablet").unwrap();
    pair(&laptop, &tablet);
    let tablet_id = laptop.status().devices.iter().find(|d| d.name == "Tablet").unwrap().id.clone();
    laptop.remove(&tablet_id).unwrap();
    let before = calls.load(Ordering::Relaxed);
    let laptop_seen_by_tablet = tablet.status().devices.iter().find(|d| d.name == "Laptop").unwrap().id.clone();
    let r = tablet.requester().request(&laptop_seen_by_tablet, b"fast", &mut |_| true);
    assert!(r.is_err(), "{r:?}");
    assert_eq!(calls.load(Ordering::Relaxed), before, "never reached the responder");

    // a device that takes no requests says so; one not in the group can't be asked
    let phone_id = laptop.status().devices.iter().find(|d| d.name == "Phone").unwrap().id.clone();
    let e = laptop.requester().request(&phone_id, b"fast", &mut |_| true).unwrap_err().to_string();
    assert!(e.contains("Phone doesn't take requests"), "{e}");
    let e = phone.requester().request(&tablet_id, b"fast", &mut |_| true).unwrap_err().to_string();
    assert!(e.contains("isn't paired"), "{e}");
}
