//! A device with no window, for testing sync against a phone:
//! `peer DIR NAME [--notes notes.json]` shows an invitation (written to
//! DIR/invitation.txt too), shares the notes file in Barley's sync payload,
//! and prints a summary of everything it receives. `--relay public` uses
//! the public relay; `--no-addrs` leaves the addresses out of the
//! invitation, so joining has to go through the relay. `--folder DIR` syncs
//! through that folder too; `--no-direct` syncs only through it.

use std::time::Duration;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let dir = std::path::PathBuf::from(&args[0]);
    let name = args.get(1).cloned().unwrap_or_else(|| "Test peer".into());
    let notes = args.iter().position(|a| a == "--notes").and_then(|i| args.get(i + 1)).map(|p| std::fs::read_to_string(p).expect("notes file"));
    let path = dir.join("sync.json");
    if args.iter().any(|a| a == "--relay") {
        let mut st = barley_sync::state::State::load(&path, &name).unwrap();
        st.relay = barley_sync::Relay::Public;
        st.save().unwrap();
    }
    let direct = !args.iter().any(|a| a == "--no-direct");
    let s = barley_sync::Sync::start_with(&path, &name, barley_sync::Options { direct, ..Default::default() }).expect("start");
    if let Some(f) = args.iter().position(|a| a == "--folder").and_then(|i| args.get(i + 1)) {
        s.set_folder(Some(f.clone())).expect("folder");
    }
    if s.status().relay_setting != barley_sync::Relay::Off {
        while s.status().relay.is_none() {
            std::thread::sleep(Duration::from_millis(200));
        }
        println!("relay {:?}", s.status().relay);
    }
    let mut parts = serde_json::Map::new();
    if let Some(n) = notes {
        parts.insert("notes".into(), n.into());
    }
    s.set_local(serde_json::to_vec(&serde_json::json!({ "barley_sync": 1, "parts": parts })).unwrap());
    if !s.status().paired || s.status().devices.is_empty() {
        let mut inv = s.invite().expect("invite");
        if args.iter().any(|a| a == "--no-addrs") {
            let mut i = barley_sync::invite::Invitation::parse(&inv).unwrap();
            i.addrs.clear();
            inv = i.to_text();
        }
        std::fs::write(dir.join("invitation.txt"), &inv).unwrap();
        println!("invitation: {inv}");
    }
    let mut last = String::new();
    loop {
        for r in s.take_received() {
            let v: serde_json::Value = serde_json::from_slice(&r.data).unwrap_or_default();
            let progress: serde_json::Value = v["parts"]["progress"].as_str().and_then(|t| serde_json::from_str(t).ok()).unwrap_or_default();
            let read: Vec<&String> = progress["chapters"].as_object().map(|m| m.iter().filter(|(_, x)| x["read"] == true).map(|(k, _)| k).collect()).unwrap_or_default();
            let notes: serde_json::Value = v["parts"]["notes"].as_str().and_then(|t| serde_json::from_str(t).ok()).unwrap_or_default();
            println!("received from {}: {} notes, chapters read {:?}", r.from, notes["notes"].as_array().map_or(0, |a| a.len()), read);
        }
        let st = s.status();
        let line = format!("paired {} devices {:?} message {:?} folder {:?}", st.paired, st.devices.iter().map(|d| (&d.name, d.last_sync.is_some())).collect::<Vec<_>>(), st.message, st.folder_result.as_ref().map(|r| r.as_ref().map(|_| "ok")));
        if line != last {
            println!("{line}");
            last = line;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}
