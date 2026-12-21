//! The reader's place, columns and history are kept.

use barley_core::reading::Pane;
use barley_core::{Reading, parse_place};

#[test]
fn reading_state_is_kept() {
    let d = std::env::temp_dir().join(format!("barley-reading-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let path = d.join("reading.json");
    assert_eq!(Reading::load(&path).unwrap(), Reading::default());

    let mut r = Reading { place: Some(parse_place("John 3:16").unwrap()), hidden: vec!["wlc".into()], interlinear: true, ..Default::default() };
    for p in ["Gen 1", "Ps 23", "Ps 23", "Gen 1:3", "Rom 8"] {
        r.remember(parse_place(p).unwrap());
        r.visit(parse_place(p).unwrap());
    }
    assert_eq!(r.history.len(), 4, "the same place twice in a row once");
    r.history.pop();
    let recent: Vec<String> = r.recent(10).iter().map(|p| p.label()).collect();
    assert_eq!(recent, ["Romans 8", "Genesis 1", "Psalms 23"], "newest first, each chapter once, kept after Back");
    for q in ["grace", "H430", "grace", "  "] {
        r.searched(q);
    }
    assert_eq!(r.searches, ["H430", "grace"], "each once, newest last");
    r.books.insert("org.example.sermons".into(), "2.1".into());
    r.tabs = vec!["bsb".into(), "kjv".into()];
    r.panes = vec![
        Pane { tabs: vec!["tbesh".into(), "note:x".into()], shown: Some("tbesh".into()), size: 25, ..Default::default() },
        // a Bible with a place of its own
        Pane { tabs: vec!["asv".into()], place: Some(parse_place("Ps 119:105").unwrap()), ..Default::default() },
    ];
    r.save(&path).unwrap();
    assert_eq!(Reading::load(&path).unwrap(), r);
    let before = std::fs::read_to_string(&path).unwrap();

    // a tab in two places stays in the first; empty panes, odd sizes and a
    // shown tab not in the pane are dropped
    std::fs::write(&path, r#"{"tabs": ["bsb"], "panes": [{"tabs": ["bsb", "kjv"], "shown": "bsb", "size": 99}, {"tabs": ["bsb"]}, {"tabs": ["kjv", "asv"]}]}"#).unwrap();
    let r2 = Reading::load(&path).unwrap();
    assert_eq!(r2.panes, [Pane { tabs: vec!["kjv".into()], ..Default::default() }, Pane { tabs: vec!["asv".into()], ..Default::default() }]);
    // a pane's place in an unknown book: it follows the reading again
    std::fs::write(&path, r#"{"panes": [{"tabs": ["kjv"], "place": {"book": "Nope", "chapter": 1}}, {"tabs": ["asv"], "place": {"book": "Ps", "chapter": 23}}]}"#).unwrap();
    let r2 = Reading::load(&path).unwrap();
    assert_eq!((r2.panes[0].place, r2.panes[1].place.map(|p| p.label())), (None, Some("Psalms 23".to_string())));
    std::fs::write(&path, before).unwrap();

    for _ in 0..80 {
        r.remember(parse_place("Gen 2").unwrap());
        r.remember(parse_place("Gen 3").unwrap());
    }
    assert_eq!(r.history.len(), barley_core::reading::MAX_HISTORY);

    std::fs::write(&path, r#"{"place": {"book": "Nope", "chapter": 1}, "history": [{"book": "Gen", "chapter": 2}]}"#).unwrap();
    let r = Reading::load(&path).unwrap();
    assert_eq!((r.place, r.history.len()), (None, 1), "unknown books dropped");
    std::fs::write(&path, r#"{"books": {"a.book": "3.2", "b.book": "../x", "c.book": "", "d.book": "1..2"}}"#).unwrap();
    let r = Reading::load(&path).unwrap();
    assert_eq!(r.books.into_iter().collect::<Vec<_>>(), [("a.book".to_string(), "3.2".to_string())], "only section keys");
    std::fs::write(&path, "{").unwrap();
    assert!(Reading::load(&path).is_err());
}

#[test]
fn workspaces_are_saved_layouts_that_change_only_when_saved() {
    use barley_core::reading::MAX_WORKSPACES;
    let place = |s: &str| Some(parse_place(s).unwrap());
    let mut r = Reading { place: place("John 3"), tabs: vec!["bsb".into(), "kjv".into()], ..Default::default() };
    assert!(r.workspace_names().is_empty());
    assert!(!r.workspace_changed(), "nothing saved, nothing changed");

    // saved as it is on the screen
    r.save_new_workspace("  Daily ").unwrap();
    assert_eq!(r.workspace, "Daily");
    r.tabs = vec!["bsb".into(), "mhcc".into()];
    r.panes = vec![Pane { tabs: vec!["note:s1".into()], shown: Some("note:s1".into()), place: place("Rom 8"), ..Default::default() }];
    assert!(r.workspace_changed(), "the screen changed; the workspace didn't");
    assert_eq!(r.workspaces[0].tabs, ["bsb", "kjv"]);
    r.save_new_workspace("Sermon").unwrap();
    assert!(!r.workspace_changed());
    // a pane's own Bible scrolling on is not a change to the layout
    r.panes[0].place = place("Rom 9");
    assert!(!r.workspace_changed());

    // opening one puts its layout on the screen; the place read stays
    r.place = place("Ps 23");
    r.open_workspace("Daily").unwrap();
    assert_eq!((r.tabs.clone(), r.panes.len(), r.place), (vec!["bsb".to_string(), "kjv".to_string()], 0, place("Ps 23")));
    assert_eq!(r.workspace, "Daily");
    r.tabs.push("asv".into());
    assert!(r.workspace_changed());
    // opened again: as saved, not as it was left
    r.open_workspace("Daily").unwrap();
    assert_eq!(r.tabs, ["bsb", "kjv"]);
    // saving over it
    r.tabs.push("asv".into());
    r.save_workspace("Daily").unwrap();
    assert!(!r.workspace_changed());
    r.open_workspace("Sermon").unwrap();
    assert_eq!(r.panes[0].tabs, ["note:s1"]);
    r.open_workspace("Daily").unwrap();
    assert_eq!(r.tabs, ["bsb", "kjv", "asv"]);
    assert!(r.open_workspace("Nowhere").is_err(), "a workspace that isn't there is an error");
    assert!(r.save_workspace("Nowhere").is_err());

    // names: needed, not too long, each once in any case
    assert!(r.save_new_workspace(" ").is_err());
    assert!(r.save_new_workspace(&"x".repeat(61)).is_err());
    assert!(r.save_new_workspace("daily").is_err());
    assert!(r.rename_workspace("Sermon", "DAILY").is_err());
    r.rename_workspace("Daily", "daily").unwrap(); // its own name in another case
    assert_eq!(r.workspace, "daily", "the one opened, renamed");
    assert_eq!(r.workspace_names(), ["daily", "Sermon"]);

    // kept in the file
    let d = std::env::temp_dir().join(format!("barley-workspaces-{}", std::process::id()));
    let path = d.join("reading.json");
    r.save(&path).unwrap();
    assert_eq!(Reading::load(&path).unwrap(), r);
    let _ = std::fs::remove_dir_all(&d);

    // deleted: the screen stays as it is
    let tabs = r.tabs.clone();
    r.delete_workspace("daily").unwrap();
    assert_eq!((r.workspace.as_str(), r.tabs.clone()), ("", tabs));
    assert!(!r.workspace_changed());
    r.delete_workspace("Sermon").unwrap();
    assert!(r.delete_workspace("Gone").is_err());

    // at most MAX_WORKSPACES
    for i in 0..MAX_WORKSPACES {
        r.save_new_workspace(&format!("w{i}")).unwrap();
    }
    assert!(r.save_new_workspace("one more").is_err());
}

#[test]
fn workspaces_read_from_a_file_are_checked() {
    // a duplicate name (in another case), an empty one, a tab in two places
    let text = r#"{
        "tabs": ["bsb"],
        "workspace": "Sermon",
        "workspaces": [
            {"name": "Sermon", "tabs": ["bsb", "kjv"], "panes": [{"tabs": ["kjv", "mhcc"]}]},
            {"name": "SERMON", "tabs": ["x"]},
            {"name": "  ", "tabs": ["x"]},
            {"name": "Study", "place": {"book": "Rom", "chapter": 8}, "tabs": ["x"]}
        ]
    }"#;
    let r = Reading::parse(text, "test").unwrap();
    assert_eq!(r.workspace_names(), ["Sermon", "Study"]);
    assert_eq!(r.workspace, "Sermon");
    let sermon = r.workspaces.iter().find(|w| w.name == "Sermon").unwrap();
    assert_eq!(sermon.panes[0].tabs, ["mhcc"], "a tab in the workspace's main row isn't in a pane too");
    // test build 43: the workspace in use was kept only on the screen; it is saved
    let t43 = Reading::parse(r#"{"tabs": ["bsb", "kjv"], "workspace": "Romans", "workspaces": [{"name": "Main", "place": {"book": "John", "chapter": 3}, "tabs": ["bsb"]}]}"#, "test").unwrap();
    assert_eq!(t43.workspace_names(), ["Main", "Romans"]);
    assert_eq!(t43.workspace, "Romans");
    assert!(!t43.workspace_changed());
    assert_eq!(t43.workspaces.iter().find(|w| w.name == "Romans").unwrap().tabs, ["bsb", "kjv"]);
    // (test build 43's "Main" was its default, never named on the screen)
    let main = Reading::parse(r#"{"tabs": ["bsb"], "workspace": "Main"}"#, "test").unwrap();
    assert!(main.workspace_names().is_empty() && main.workspace.is_empty());
}
