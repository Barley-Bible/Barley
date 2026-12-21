//! Notes: anchored to verse ranges, saved safely, never lost to a bad file.

use std::path::PathBuf;

use barley_core::{Anchor, Notes, Style};

fn dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("barley-notes-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn book(b: &str) -> &'static sheaf_refs::Book {
    sheaf_refs::book(b).unwrap()
}

#[test]
fn anchors_label_and_place() {
    let a = Anchor::verses(book("John"), 3, 18, 16);
    assert_eq!((a.start.as_str(), a.end.as_str()), ("John.3.16", "John.3.18"), "given backwards, stored in order");
    assert_eq!(a.label(), "John 3:16–18");
    assert_eq!(Anchor::verses(book("John"), 3, 16, 16).label(), "John 3:16");
    let across = Anchor { scheme: "bible.kjv".into(), start: "John.3.36".into(), end: "John.4.2".into() };
    assert_eq!(across.label(), "John 3:36–4:2");
    assert!(across.touches_chapter(book("John"), 3) && across.touches_chapter(book("John"), 4));
    assert!(!across.touches_chapter(book("John"), 5) && !across.touches_chapter(book("Gen"), 3));
    assert_eq!(across.last_verse_in(book("John"), 3, &[34, 35, 36]), Some(36));
    assert_eq!(across.last_verse_in(book("John"), 4, &[1, 2, 3]), Some(2));
    assert_eq!(a.place().unwrap().label(), "John 3:16");
}

#[test]
fn add_edit_delete_and_reload() {
    let d = dir("crud");
    let path = d.join("notes.json");
    let mut n = Notes::load(&path).unwrap();
    assert!(n.all().is_empty(), "no file yet: no notes");

    let late = n.add(Anchor::verses(book("Rom"), 8, 28, 28), "All things.").unwrap();
    let early = n.add(Anchor::verses(book("Gen"), 1, 1, 3), "Creation by word.\nSee John 1.\n\n").unwrap();
    assert_ne!(late, early);
    let again = Notes::load(&path).unwrap();
    assert_eq!(again.all().iter().map(|x| x.id.as_str()).collect::<Vec<_>>(), [early.as_str(), late.as_str()], "canonical order");
    assert_eq!(again.get(&early).unwrap().text, "Creation by word.\nSee John 1.", "trailing blank lines trimmed");
    assert_eq!(again.in_chapter(book("Gen"), 1).len(), 1);
    assert!(again.in_chapter(book("Gen"), 2).is_empty());

    n.update(&late, "All things work together.").unwrap();
    n.delete(&early).unwrap();
    let again = Notes::load(&path).unwrap();
    assert_eq!(again.all().len(), 1);
    assert_eq!(again.all()[0].text, "All things work together.");
    let raw = std::fs::read_to_string(&path).unwrap();
    assert!(raw.contains(&format!("\"id\": \"{early}\"")), "deleted notes leave a tombstone for merging");
    assert!(d.join("notes.json.bak").exists(), "the previous version is kept");
    assert!(!d.join("notes.json.tmp").exists());
    assert!(n.update("nope", "x").is_err() && n.delete("nope").is_err());
}

#[test]
fn a_bad_file_is_an_error_and_is_not_overwritten() {
    let d = dir("bad");
    let path = d.join("notes.json");
    std::fs::write(&path, "{ this is not json").unwrap();
    assert!(Notes::load(&path).is_err());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "{ this is not json");

    std::fs::write(&path, r#"{"notes_format": 4, "notes": []}"#).unwrap();
    let e = Notes::load(&path).unwrap_err().to_string();
    assert!(e.contains("newer"), "{e}");

    std::fs::write(&path, r#"{"notes_format": 1, "notes": [{"id": "a", "anchor": {"scheme": "bible.kjv", "start": "John.3.18", "end": "John.3.16"}, "text": "x", "created": 0, "modified": 0}]}"#).unwrap();
    assert!(Notes::load(&path).is_err(), "a backwards range is refused");
}

#[test]
fn export_name_is_the_date() {
    assert_eq!(barley_core::notes::export_name_at(0), "barley-notes-1970-01-01.json");
    assert_eq!(barley_core::notes::export_name_at(1_795_000_000), "barley-notes-2026-11-18.json");
    assert_eq!(barley_core::notes::export_name_at(951_782_400), "barley-notes-2000-02-29.json");
}

/// Rewrite the times in an exported file (they are whole seconds, so notes
/// made in one test would otherwise share them).
fn set_times(json: &[u8], f: impl Fn(&mut serde_json::Value)) -> Vec<u8> {
    let mut v: serde_json::Value = serde_json::from_slice(json).unwrap();
    f(&mut v);
    serde_json::to_vec(&v).unwrap()
}

#[test]
fn export_and_merge_between_devices() {
    let d = dir("merge");
    let mut phone = Notes::load(&d.join("phone.json")).unwrap();
    let mut laptop = Notes::load(&d.join("laptop.json")).unwrap();
    let a = phone.add(Anchor::verses(book("John"), 1, 1, 1), "In the beginning.").unwrap();
    let b = phone.add(Anchor::verses(book("Ps"), 23, 1, 6), "The shepherd.").unwrap();
    let c = laptop.add(Anchor::verses(book("Rom"), 8, 28, 28), "All things.").unwrap();

    // phone → laptop: both of the phone's notes arrive
    let m = laptop.merge(&phone.export().unwrap()).unwrap();
    assert_eq!((m.added, m.updated, m.removed, m.unchanged), (2, 0, 0, 1));
    assert_eq!(laptop.all().iter().map(|n| n.id.as_str()).collect::<Vec<_>>(), [b.as_str(), a.as_str(), c.as_str()], "Bible order");
    assert_eq!(Notes::load(&d.join("laptop.json")).unwrap().all().len(), 3, "saved");
    // importing the same file again changes nothing
    let m = laptop.merge(&phone.export().unwrap()).unwrap();
    assert!(!m.changed() && m.unchanged == 3);

    // the laptop edits a later, the phone deletes b; times made distinct
    let mut laptop_copy = set_times(&laptop.export().unwrap(), |v| {
        for n in v["notes"].as_array_mut().unwrap() {
            n["modified"] = 100.into();
            if n["id"] == a.as_str() {
                n["text"] = "In the beginning was the Word.".into();
                n["modified"] = 300.into();
            }
        }
    });
    let phone_copy = set_times(&phone.export().unwrap(), |v| {
        v["notes"].as_array_mut().unwrap().retain(|n| n["id"] != b.as_str());
        for n in v["notes"].as_array_mut().unwrap() {
            n["modified"] = 100.into();
        }
        v["deleted"] = serde_json::json!([{ "id": b, "at": 200 }]);
    });
    let mut phone = Notes::load(&d.join("phone2.json")).unwrap();
    phone.merge(&phone_copy).unwrap();
    let m = phone.merge(&laptop_copy).unwrap();
    assert_eq!((m.added, m.updated, m.removed, m.unchanged), (1, 1, 0, 0), "c arrives, a is newer; b stays deleted");
    assert!(phone.get(&b).is_none(), "a deletion newer than the note wins");
    assert_eq!(phone.get(&a).unwrap().text, "In the beginning was the Word.");

    // the other way: the laptop learns of the deletion
    let mut laptop = Notes::load(&d.join("laptop2.json")).unwrap();
    laptop.merge(&laptop_copy).unwrap();
    let m = laptop.merge(&phone.export().unwrap()).unwrap();
    assert_eq!(m.removed, 1);
    assert!(laptop.get(&b).is_none());

    // but a note changed after it was deleted elsewhere is kept
    laptop_copy = set_times(&laptop_copy, |v| {
        for n in v["notes"].as_array_mut().unwrap() {
            if n["id"] == b.as_str() {
                n["text"] = "The Lord is my shepherd.".into();
                n["modified"] = 250.into();
            }
        }
    });
    let mut fresh = Notes::load(&d.join("fresh.json")).unwrap();
    fresh.merge(&phone.export().unwrap()).unwrap();
    let m = fresh.merge(&laptop_copy).unwrap();
    assert_eq!(m.added, 1);
    assert_eq!(fresh.get(&b).unwrap().text, "The Lord is my shepherd.");
    let raw = std::fs::read_to_string(d.join("fresh.json")).unwrap();
    assert!(!raw.contains(&format!("\"id\": \"{b}\",\n      \"at\"")), "its tombstone is dropped");
}

#[test]
fn a_bad_import_changes_nothing() {
    let d = dir("badimport");
    let path = d.join("notes.json");
    let mut n = Notes::load(&path).unwrap();
    n.add(Anchor::verses(book("Gen"), 1, 1, 1), "Mine.").unwrap();
    let before = std::fs::read(&path).unwrap();
    let good = r#"{"notes_format":1,"notes":[{"id":"x1","anchor":{"scheme":"bible.kjv","start":"John.3.16","end":"John.3.16"},"text":"t","created":1,"modified":1}]}"#;
    let bad = [
        ("", "can't be read"),
        ("{\"notes\": []}", "can't be read"),
        ("[1,2]", "can't be read"),
        (&good.replace("\"notes_format\":1", "\"notes_format\":4")[..], "format 4"),
        (&good.replace("\"notes_format\":1", "\"notes_format\":0")[..], "format 0"),
        (&good.replace("John.3.16\",\"end\":\"John.3.16", "John.3.16\",\"end\":\"John.3.1")[..], "backwards"),
        (&good.replace("John.3.16\",\"end", "Nope.3.16\",\"end")[..], "not a verse"),
        (&good.replace("bible.kjv", "bible.lxx")[..], "bible.lxx"),
        (&good.replace("\"x1\"", "\"\"")[..], "bad id"),
        (&good.replace("}]}", "},{\"id\":\"x1\",\"anchor\":{\"scheme\":\"bible.kjv\",\"start\":\"Gen.1.1\",\"end\":\"Gen.1.1\"},\"text\":\"u\",\"created\":1,\"modified\":1}]}")[..], "two notes or bookmarks"),
        (&good.replace("\"notes\":[", "\"labels\":[{\"id\":\"a\",\"name\":\"A\",\"colour\":\"Red\",\"created\":1,\"modified\":1}],\"notes\":[")[..], "bad colour"),
        (&good.replace("\"notes\":[", "\"labels\":[{\"id\":\"a\",\"name\":\" \",\"colour\":\"red\",\"created\":1,\"modified\":1}],\"notes\":[")[..], "bad name"),
    ];
    for (file, why) in bad {
        let e = n.merge(file.as_bytes()).unwrap_err().to_string();
        assert!(e.contains(why), "{file:?}: {e}");
    }
    assert!(n.merge(b"\xff\xfe{}").unwrap_err().to_string().contains("not text"));
    assert!(n.merge(&vec![b' '; (barley_core::notes::MAX_IMPORT_BYTES + 1) as usize]).unwrap_err().to_string().contains("too large"));
    assert_eq!(std::fs::read(&path).unwrap(), before, "untouched");
    assert_eq!(n.all().len(), 1);
    assert_eq!(n.merge(good.as_bytes()).unwrap().added, 1);
}

#[test]
fn format_1_highlights_become_labelled_bookmarks() {
    let d = dir("v1");
    let path = d.join("notes.json");
    let v1 = r#"{"notes_format":1,"notes":[{"id":"n1","anchor":{"scheme":"bible.kjv","start":"John.3.16","end":"John.3.16"},"text":"Loved.","created":5,"modified":5}],
        "highlights":[{"id":"hl:John.3.16","anchor":{"scheme":"bible.kjv","start":"John.3.16","end":"John.3.16"},"colour":"green","created":6,"modified":6},
                      {"id":"hl:John.3.17","anchor":{"scheme":"bible.kjv","start":"John.3.17","end":"John.3.17"},"colour":"tartan","created":6,"modified":6}],"deleted":[]}"#;
    std::fs::write(&path, v1).unwrap();
    let n = Notes::load(&path).unwrap();
    assert_eq!(n.all().len(), 3);
    assert_eq!(n.get("hl:John.3.16").unwrap().labels, ["green"]);
    assert_eq!(n.labels().iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["Yellow", "Green", "Pink", "Purple"], "the defaults");
    let marks = n.marks_in_chapter(book("John"), 3, &[16, 17]);
    assert_eq!(marks[&16].highlight.as_deref(), Some("green"));
    assert!(!marks.contains_key(&17), "a colour with no label shows nothing");
    assert_eq!(n.in_chapter(book("John"), 3).len(), 1, "only notes with text show as notes");
    // written back as format 3, without the old list
    n.save().unwrap();
    let raw = std::fs::read_to_string(&path).unwrap();
    assert!(raw.contains("\"notes_format\": 3") && !raw.contains("\"highlights\": [") && raw.contains("\"labels\""), "{raw}");
    assert_eq!(Notes::load(&path).unwrap().all().len(), 3);
}

#[test]
fn labels_on_verses() {
    let d = dir("labels");
    let path = d.join("notes.json");
    let mut n = Notes::load(&path).unwrap();
    let prayer = n.add_label("Prayer", "teal", Style::Marker).unwrap();
    let range = Anchor::verses(book("John"), 17, 1, 3);
    n.toggle_label(range.clone(), "yellow").unwrap();
    n.toggle_label(range.clone(), &prayer).unwrap();
    assert_eq!(n.all().len(), 1, "one bookmark with two labels");
    assert_eq!(n.labels_on(&range), ["yellow", prayer.as_str()]);
    let m = n.marks_in_chapter(book("John"), 17, &[1, 2, 3, 4]);
    assert_eq!((m[&2].highlight.as_deref(), m[&2].marker.as_deref()), (Some("yellow"), Some("teal")));
    assert!(!m.contains_key(&4));
    assert!(n.toggle_label(range.clone(), "nope").is_err());
    assert!(n.add_label("", "teal", Style::Marker).is_err() && n.add_label("X", "tartan", Style::Marker).is_err());

    // a note on the same verses keeps its own record; labels go on the bookmark
    let note = n.add(range.clone(), "Jesus prays.").unwrap();
    n.toggle_label(range.clone(), "yellow").unwrap();
    assert_eq!(n.get(&note).unwrap().labels, Vec::<String>::new());
    assert_eq!(n.labels_on(&range), [prayer.as_str()]);
    n.set_labels(&note, vec!["green".into()]).unwrap();

    // search by text, reference and label
    assert_eq!(n.search("prays", None).len(), 1);
    assert_eq!(n.search("john 17", None).len(), 2);
    assert_eq!(n.search("", Some(&prayer)).len(), 1);
    assert_eq!(n.search("", Some("green")).len(), 1);

    // rename and restyle; reload keeps it
    n.update_label(&prayer, "Prayers", "purple", Style::Underline).unwrap();
    let again = Notes::load(&path).unwrap();
    let l = again.label(&prayer).unwrap();
    assert_eq!((l.name.as_str(), l.colour.as_str(), l.style), ("Prayers", "purple", Style::Underline));
    n.move_label(&prayer, -10).unwrap();
    assert_eq!(n.labels()[0].id, prayer);

    // deleting a label: bookmarks left with nothing go only if asked
    assert_eq!(n.only_label_count(&prayer), 1);
    assert_eq!(n.delete_label(&prayer, true).unwrap(), 1);
    assert_eq!(n.all().len(), 1, "the note stays");
    assert!(n.search("", Some("")).is_empty(), "{:?}", n.all());
    // clearing labels on verses
    n.toggle_label(Anchor::verses(book("John"), 17, 2, 2), "pink").unwrap();
    assert!(n.any_labels(book("John"), 17, 2, 2));
    assert_eq!(n.clear_labels(book("John"), 17, 1, 2).unwrap(), 2, "the pink bookmark and the note's label");
    assert_eq!(n.all().len(), 1, "the note stays, without labels");
    assert!(!n.any_labels(book("John"), 17, 1, 3));
    // a deleted default label stays deleted after a reload
    n.delete_label("purple", false).unwrap();
    assert!(Notes::load(&path).unwrap().label("purple").is_none());
}

#[test]
fn labels_merge_between_devices() {
    let d = dir("labelmerge");
    let mut phone = Notes::load(&d.join("phone.json")).unwrap();
    let mut laptop = Notes::load(&d.join("laptop.json")).unwrap();
    let promises = phone.add_label("Promises", "orange", Style::Highlight).unwrap();
    phone.toggle_label(Anchor::verses(book("Rom"), 8, 28, 28), &promises).unwrap();
    laptop.update_label("yellow", "Key verses", "yellow", Style::Highlight).unwrap();
    let m = laptop.merge(&phone.export().unwrap()).unwrap();
    assert_eq!((m.added, m.labels), (1, 1), "the bookmark and the new label");
    assert_eq!(laptop.label(&promises).unwrap().name, "Promises");
    assert_eq!(laptop.marks_in_chapter(book("Rom"), 8, &[28])[&28].highlight.as_deref(), Some("orange"));
    let m = phone.merge(&laptop.export().unwrap()).unwrap();
    assert_eq!(m.labels, 1, "the renamed default");
    assert_eq!(phone.label("yellow").unwrap().name, "Key verses");
}

#[test]
fn a_note_edited_on_two_devices_at_once_keeps_both_versions() {
    let d = dir("conflict");
    let mut phone = Notes::load(&d.join("phone.json")).unwrap();
    let mut laptop = Notes::load(&d.join("laptop.json")).unwrap();
    let tick = || std::thread::sleep(std::time::Duration::from_millis(1100));
    let id = phone.add(Anchor::verses(book("John"), 1, 1, 1), "The Word.").unwrap();
    laptop.merge(&phone.export().unwrap()).unwrap();

    // one edit then another on the phone, synced: a plain update, no copy
    tick();
    phone.update(&id, "The Word was with God.").unwrap();
    tick();
    phone.update(&id, "The Word was God.").unwrap();
    let m = laptop.merge(&phone.export().unwrap()).unwrap();
    assert_eq!((m.updated, m.conflicts), (1, 0));
    assert_eq!(laptop.get(&id).unwrap().text, "The Word was God.");

    // now both edit before syncing
    tick();
    phone.update(&id, "Phone's thought.").unwrap();
    tick();
    laptop.update(&id, "Laptop's thought.").unwrap();
    let m = phone.merge(&laptop.export().unwrap()).unwrap();
    assert_eq!((m.updated, m.conflicts, m.added), (1, 1, 0), "{m:?}");
    let texts = |n: &Notes| {
        let mut v: Vec<(String, bool)> = n.all().iter().map(|x| (x.text.clone(), x.conflict)).collect();
        v.sort();
        v
    };
    assert_eq!(texts(&phone), [("Laptop's thought.".into(), false), ("Phone's thought.".into(), true)], "the newer wins, the other is kept");
    // the laptop makes the same copy, with the same id, so nothing doubles
    let m = laptop.merge(&phone.export().unwrap()).unwrap();
    assert_eq!(m.conflicts, 1);
    assert_eq!(texts(&laptop), texts(&phone));
    assert_eq!(laptop.all().iter().map(|n| &n.id).collect::<Vec<_>>(), phone.all().iter().map(|n| &n.id).collect::<Vec<_>>());
    assert!(!phone.merge(&laptop.export().unwrap()).unwrap().changed(), "settled");

    // editing the copy makes it an ordinary note; deleting it keeps it gone
    let copy = phone.all().iter().find(|n| n.conflict).unwrap().id.clone();
    tick();
    phone.update(&copy, "Phone's thought, kept.").unwrap();
    assert!(!phone.get(&copy).unwrap().conflict);
    phone.delete(&copy).unwrap();
    laptop.merge(&phone.export().unwrap()).unwrap();
    assert_eq!(laptop.all().len(), 1);
    assert_eq!(laptop.all()[0].text, "Laptop's thought.");
}

#[test]
fn notebooks_notes_of_their_own_and_bookmarks() {
    use barley_core::{BOOKMARKS, HIGHLIGHTS, NoteKind, QUICK_NOTES, VERSE_NOTES};
    let d = dir("books");
    let path = d.join("notes.json");
    // a format 2 file: each record goes to the default notebook for its kind
    std::fs::write(
        &path,
        r#"{"notes_format":2,"labels":[],"notes":[
            {"id":"v","anchor":{"scheme":"bible.kjv","start":"John.3.16","end":"John.3.16"},"text":"Loved.","created":5,"modified":5},
            {"id":"h","anchor":{"scheme":"bible.kjv","start":"Rom.8.28","end":"Rom.8.28"},"labels":["yellow"],"text":"","created":6,"modified":6}],"deleted":[]}"#,
    )
    .unwrap();
    let mut n = Notes::load(&path).unwrap();
    assert_eq!(n.notebooks().iter().map(|b| b.name.as_str()).collect::<Vec<_>>(), ["Quick notes", "Verse notes", "Highlights", "Bookmarks"]);
    assert_eq!((n.get("v").unwrap().notebook.as_str(), n.get("h").unwrap().notebook.as_str()), (VERSE_NOTES, HIGHLIGHTS));

    // a note of its own: Quick notes, titled by its first line until given a title
    let q = n.add_note("", "# Sermon outline\n- grace\n", QUICK_NOTES).unwrap();
    assert_eq!(n.get(&q).unwrap().kind(), NoteKind::Note);
    assert_eq!(n.get(&q).unwrap().display_title(), "Sermon outline");
    n.update_note(&q, "Romans 8", "All things.").unwrap();
    assert_eq!(n.get(&q).unwrap().display_title(), "Romans 8");
    assert!(n.in_chapter(book("Rom"), 8).is_empty(), "a note of its own shows on no verse");
    assert!(n.add_note("x", "", "no-such-notebook").is_err());

    // a notebook of the user's, listed after Quick notes; moving into it
    let sermon = n.add_notebook("Sermon: Romans 8").unwrap();
    assert_eq!(n.notebooks()[1].name, "Sermon: Romans 8");
    n.set_notebook(&q, &sermon).unwrap();
    n.set_notebook("h", &sermon).unwrap();
    let inside: Vec<&str> = n.in_notebook(&sermon).iter().map(|x| x.id.as_str()).collect();
    assert_eq!(inside, [q.as_str(), "h"], "notes of their own first, then verses");
    assert_eq!(n.notebook_counts()[&sermon], 2);

    // the active notebook takes new highlights and verse notes
    n.active = Some(sermon.clone());
    n.toggle_label(Anchor::verses(book("Rom"), 8, 1, 1), "green").unwrap();
    assert_eq!(n.in_notebook(&sermon).len(), 3);
    n.active = None;

    // plain bookmarks are their own records: a highlight coming off leaves them
    let ps = Anchor::verses(book("Ps"), 23, 1, 1);
    assert!(n.toggle_bookmark(ps.clone()).unwrap());
    n.toggle_label(ps.clone(), "yellow").unwrap();
    n.toggle_label(ps.clone(), "yellow").unwrap();
    assert!(n.bookmark_on(&ps).is_some(), "the bookmark stays");
    assert_eq!(n.bookmarks_in_chapter(book("Ps"), 23, &[1, 2]), [1]);
    assert_eq!(n.in_notebook(BOOKMARKS).len(), 1);
    let b = n.bookmark_on(&ps).unwrap().id.clone();
    assert!(n.set_labels(&b, vec!["yellow".into()]).is_err() && n.update(&b, "text").is_err());

    // links to passages
    n.toggle_link(&q, Anchor::verses(book("Rom"), 8, 28, 30)).unwrap();
    assert_eq!(n.get(&q).unwrap().links.len(), 1);
    assert_eq!(n.search("rom", None).first().map(|x| x.id.as_str()), Some(q.as_str()));

    // deleting a notebook: its contents go back to their defaults, or with it
    assert!(n.delete_notebook(QUICK_NOTES, false).is_err(), "defaults stay");
    let again = Notes::load(&path).unwrap();
    assert_eq!(again.in_notebook(&sermon).len(), 3, "saved");
    assert_eq!(n.delete_notebook(&sermon, false).unwrap(), 3);
    assert_eq!((n.get(&q).unwrap().notebook.as_str(), n.get("h").unwrap().notebook.as_str()), (QUICK_NOTES, HIGHLIGHTS));
    let other = n.add_notebook("Journal").unwrap();
    let j = n.add_note("Morning", "Psalm 5.", &other).unwrap();
    assert_eq!(n.delete_notebook(&other, true).unwrap(), 1);
    assert!(n.get(&j).is_none());

    // bookmarks: toggled off again
    assert!(!n.toggle_bookmark(ps.clone()).unwrap());
    assert!(n.bookmark_on(&ps).is_none());
}

#[test]
fn notebooks_merge_between_devices() {
    let (a, b) = (dir("nb-a"), dir("nb-b"));
    let mut phone = Notes::load(&a.join("notes.json")).unwrap();
    let mut laptop = Notes::load(&b.join("notes.json")).unwrap();
    let journal = phone.add_notebook("Journal").unwrap();
    let entry = phone.add_note("Monday", "Quiet time.", &journal).unwrap();
    phone.rename_notebook(barley_core::QUICK_NOTES, "Inbox").unwrap();
    let m = laptop.merge(&phone.export().unwrap()).unwrap();
    assert_eq!((m.added, m.notebooks), (1, 2));
    assert_eq!(laptop.notebook_of(laptop.get(&entry).unwrap()), journal);
    assert_eq!(laptop.notebooks()[0].name, "Inbox");
    // deleted on one device, the notebook goes on the other; its note, if
    // not yet moved there too, counts as in the default notebook
    phone.delete_notebook(&journal, false).unwrap();
    laptop.merge(&phone.export().unwrap()).unwrap();
    assert!(laptop.notebook(&journal).is_none());
    assert_eq!(laptop.notebook_of(laptop.get(&entry).unwrap()), barley_core::QUICK_NOTES);
}

#[test]
fn notes_linked_to_or_naming_a_passage() {
    use barley_core::{About, QUICK_NOTES, mentioned};
    let labels = |v: Vec<Anchor>| v.iter().map(Anchor::label).collect::<Vec<_>>();
    assert_eq!(labels(mentioned("See Rom 8:28-30, then 1 Cor 13:4 and Ps 23:3–1.")), ["Romans 8:28–30", "1 Corinthians 13:4", "Psalms 23:3"]);
    assert!(mentioned("at 10:30 we met").is_empty());

    let d = dir("about");
    let mut n = Notes::load(&d.join("notes.json")).unwrap();
    let rom = |a, b| Anchor::verses(book("Rom"), 8, a, b);
    let sermon = n.add_note("Sermon", "All things work together.", QUICK_NOTES).unwrap();
    n.toggle_link(&sermon, rom(28, 30)).unwrap();
    let journal = n.add_note("Morning", "Thinking about Rom 8:29 today.", QUICK_NOTES).unwrap();
    let on_verse = n.add(rom(29, 29), "Foreknew: see Rom 8:29 again.").unwrap();
    let elsewhere = n.add(Anchor::verses(book("John"), 3, 16, 16), "Compare Romans 8:32.").unwrap();
    n.add_note("Other", "Nothing here about John 1:1.", QUICK_NOTES).unwrap();

    let about = |n: &Notes, a, b| n.about(&rom(a, b)).iter().map(|(x, h)| (x.id.clone(), *h)).collect::<Vec<_>>();
    assert_eq!(about(&n, 29, 29), [(sermon.clone(), About::Linked), (journal.clone(), About::Mentions)], "the note on 8:29 itself is shown with the verse");
    assert_eq!(about(&n, 32, 32), [(elsewhere.clone(), About::Mentions)]);
    assert!(about(&n, 1, 27).is_empty());
    assert_eq!(n.own_notes().len(), 3);
    let _ = on_verse;

    // only links mark the verses
    let marks = n.marks_in_chapter(book("Rom"), 8, &(1..=39).collect::<Vec<_>>());
    let linked: Vec<u32> = (1..=39).filter(|v| marks.get(v).is_some_and(|m| m.linked)).collect();
    assert_eq!(linked, [28, 29, 30]);

    // unlinking leaves the mention
    n.toggle_link(&sermon, rom(28, 30)).unwrap();
    assert_eq!(about(&n, 29, 29), [(journal, About::Mentions)]);
    assert!(n.marks_in_chapter(book("Rom"), 8, &[28]).get(&28).is_none_or(|m| !m.linked));
}

#[test]
fn journals_markdown_and_notes_found_by_the_search() {
    use barley_core::{Mode, Query, QUICK_NOTES, note_hits, notes::markdown_name, plans::day_label};
    let d = dir("journal");
    let mut n = Notes::load(&d.join("notes.json")).unwrap();
    let j = n.add_notebook("Journal").unwrap();
    n.set_journal(&j, true).unwrap();
    assert!(n.notebook(&j).unwrap().journal);
    let first = n.add_note("Monday", "Grace upon grace.", &j).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(1100));
    let second = n.add_note("Tuesday", "Hope.", &j).unwrap();
    // changing the older note doesn't move it: a journal is in the order written
    std::thread::sleep(std::time::Duration::from_millis(1100));
    n.update_note(&first, "Monday", "Grace upon grace, and faith.").unwrap();
    assert_eq!(n.in_notebook(&j).iter().map(|x| x.id.clone()).collect::<Vec<_>>(), [second.clone(), first.clone()]);
    n.toggle_link(&first, Anchor::verses(book("John"), 1, 16, 16)).unwrap();
    let again = Notes::load(&d.join("notes.json")).unwrap();
    assert!(again.notebook(&j).unwrap().journal, "kept");

    let md = n.markdown(&j, |_| Some("1 January 2027".into())).unwrap();
    assert!(md.starts_with("# Journal\n\n## Tuesday\n\n*Written 1 January 2027*\n\nHope.\n"), "{md}");
    assert!(md.contains("## Monday\n\n*Written 1 January 2027 · Passages: John 1:16*\n\nGrace upon grace, and faith.\n"), "{md}");
    assert_eq!(n.note_markdown(&second, |_| None).unwrap(), "# Tuesday\n\nHope.\n", "one note alone");
    assert_eq!(markdown_name("Sermon: Romans 8!"), "sermon-romans-8.md");
    assert_eq!(markdown_name("???"), "notebook.md");
    assert_eq!(day_label(0), "Thursday 1 January 1970");
    assert_eq!(day_label(20_800), "Sunday 13 December 2026");

    n.add_note("", "Nothing about it", QUICK_NOTES).unwrap();
    let words = |t: &str, mode| Query::Words { text: t.into(), mode };
    let ids = |q: &Query| note_hits(&n, q).into_iter().map(|h| h.id).collect::<Vec<_>>();
    assert_eq!(ids(&words("grace faith", Mode::All)), std::slice::from_ref(&first));
    assert_eq!(ids(&words("hope faith", Mode::Any)), [first.clone(), second.clone()]);
    assert_eq!(ids(&words("tuesday", Mode::All)), std::slice::from_ref(&second), "titles are searched");
    assert!(ids(&words("grace -faith", Mode::All)).is_empty());
    assert!(ids(&Query::Strongs("G26".into())).is_empty());
    let hit = &note_hits(&n, &words("faith", Mode::All))[0];
    assert!(hit.snippet.iter().any(|(t, m)| *m && t.trim() == "faith."), "{:?}", hit.snippet);
}
