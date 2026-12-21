//! Full backup and restore: everything comes back, merged, and trust only
//! when ticked.

use barley_core::backup::{self, Choices};
use barley_core::{Anchor, Notes, Progress, Reading, Settings, Store};
use sheaf_pack::SecretKey;

fn store(tag: &str) -> Store {
    let d = std::env::temp_dir().join(format!("barley-backup-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let s = Store::new(&d);
    s.ensure_dirs().unwrap();
    s
}

#[test]
fn back_up_and_restore_on_another_device() {
    let old = store("old");
    let ps = barley_core::sheaf_refs::book("Ps").unwrap();
    let mut notes = Notes::load(&old.notes_path()).unwrap();
    notes.add(Anchor::verses(ps, 23, 1, 1), "The shepherd.").unwrap();
    notes.toggle_label(Anchor::verses(ps, 23, 4, 4), "green").unwrap();
    let mut progress = Progress::load(&old.progress_path()).unwrap();
    progress.set_read(ps, 23, true);
    progress.start("psalms-proverbs-31", 20_000);
    progress.save().unwrap();
    Settings { text_size: 130, ..Default::default() }.save(&old.settings_path()).unwrap();
    Reading { place: Some(barley_core::parse_place("Ps 23").unwrap()), ..Default::default() }.save(&old.reading_path()).unwrap();
    old.add_remote("https://example.org/library").unwrap();
    let church = SecretKey::generate("Church library").unwrap();
    old.add_key(&old.read_key(&church.public().to_line()).unwrap()).unwrap();
    std::fs::write(old.sync_path(), b"{\"secret\": \"never in a backup\"}").unwrap();

    let bytes = backup::make(&old, "Old phone").unwrap();
    assert!(backup::is_backup(&bytes));
    assert!(!String::from_utf8_lossy(&bytes).contains("never in a backup"), "no sync keys");
    assert!(backup::file_name().starts_with("barley-backup-") && backup::file_name().ends_with(".json"));

    // a new device with a note of its own
    let new = store("new");
    let mut notes = Notes::load(&new.notes_path()).unwrap();
    notes.add(Anchor::verses(ps, 1, 1, 1), "Made on the new phone.").unwrap();
    let mut progress = Progress::load(&new.progress_path()).unwrap();

    let c = backup::read(&new, &bytes).unwrap();
    assert_eq!((c.notes, c.chapters_read, c.backup.device.as_str()), (2, 1, "Old phone"));
    assert_eq!(c.keys.len(), 1);
    assert!(!c.keys[0].trusted && c.keys[0].name == "Church library");
    assert_eq!(c.new_repositories, ["https://example.org/library"]);

    // restore without ticking the key
    let r = backup::restore(&new, &c, &Choices { settings_and_place: true, repositories: true, keys: vec![] }, &mut notes, &mut progress).unwrap();
    assert_eq!(r.notes.unwrap().added, 2);
    assert_eq!(notes.all().len(), 3, "merged with the new phone's note");
    assert!(progress.is_read(ps, 23) && progress.is_started("psalms-proverbs-31"));
    assert_eq!(Settings::load(&new.settings_path()).unwrap().text_size, 130);
    assert_eq!(Reading::load(&new.reading_path()).unwrap().place.unwrap().label(), "Psalms 23");
    assert_eq!((r.repositories, r.keys), (1, 0));
    assert!(new.keys().unwrap().is_empty(), "trust is never restored unless ticked");
    assert!(!new.sync_path().exists());

    // ticking it trusts it
    let c = backup::read(&new, &bytes).unwrap();
    let r = backup::restore(&new, &c, &Choices { keys: vec![c.keys[0].line.clone()], ..Default::default() }, &mut notes, &mut progress).unwrap();
    assert_eq!(r.keys, 1);
    assert_eq!(new.keys().unwrap().len(), 1);
    assert!(!r.notes.unwrap().changed(), "restoring twice changes nothing more");
}

#[test]
fn a_damaged_backup_changes_nothing() {
    let s = store("bad");
    assert!(backup::read(&s, b"{not json").is_err());
    assert!(backup::read(&s, br#"{"barley_backup": 9, "made": 0, "device": ""}"#).unwrap_err().to_string().contains("newer"));
    let bad_notes = br#"{"barley_backup": 1, "made": 0, "device": "x", "notes": "{broken"}"#;
    assert!(backup::read(&s, bad_notes).is_err());
    let bad_key = br#"{"barley_backup": 1, "made": 0, "device": "x", "trust": ["not a key"]}"#;
    assert!(backup::read(&s, bad_key).is_err());
    assert!(!backup::is_backup(br#"{"notes_format": 2}"#), "a notes export isn't a backup");
}
