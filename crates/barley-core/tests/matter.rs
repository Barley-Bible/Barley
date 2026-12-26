//! A Bible's introductions and front and back matter (SPEC.md §4.2), from a
//! small USFM Bible.

use std::path::PathBuf;

use barley_core::Library;
use barley_core::matter::Part;
use sheaf_import_usfm::{Meta, import};

fn library() -> (PathBuf, Library) {
    let d = std::env::temp_dir().join(format!("barley-matter-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("src")).unwrap();
    let verses: String = (1..=25).map(|v| format!("\\v {v} Verse {v} of Jude.\n")).collect();
    let jude = format!(
        "\\id JUD\n\\h Jude\n\\toc1 The Letter of Jude\n\\toc2 Jude\n\\mt1 JUDE\n\\is1 The Writer\n\\ip Jude, the \\bd brother\\bd* of James.\\f + \\ft A note.\\f*\n\\io1 Greeting 1-2\n\\io2 Grace 2\n\\c 1\n\\p\n{verses}"
    );
    let glo = "\\id GLO\n\\h Glossary\n\\toc2 Glossary\n\\mt1 Glossary\n\\ili \\k Abba\\k* Father.\n";
    let frt = "\\id FRT\n\\mt1 Preface\n\\ip To the reader.\n";
    let mut files = vec![];
    for (n, t) in [("00-FRT.usfm", frt), ("66-JUD.usfm", jude.as_str()), ("99-GLO.usfm", glo)] {
        let p = d.join("src").join(n);
        std::fs::write(&p, t).unwrap();
        files.push(p);
    }
    let lib_dir = d.join("lib");
    std::fs::create_dir_all(&lib_dir).unwrap();
    let meta = Meta {
        id: "test.usfm".into(),
        title: "Test Bible".into(),
        abbreviation: "TB".into(),
        language: "en".into(),
        license_spdx: "CC0-1.0".into(),
        license_notes: None,
        attribution: None,
        permitted_uses: "display,redistribute".into(),
        source: "test".into(),
        revision: "1".into(),
        scheme_slug: "tb".into(),
        ref_map: vec![],
        drop_strongs: None,
    };
    import(&files, &meta, &lib_dir.join("tb.sheaf")).unwrap();
    let (lib, problems) = Library::open_dir(&lib_dir).unwrap();
    assert!(problems.is_empty());
    (d, lib)
}

#[test]
fn introductions_and_parts() {
    let (_d, lib) = library();
    let jude = &sheaf_refs::BOOKS[sheaf_refs::book_index("Jude").unwrap()];
    // chapter 0 is no chapter to read
    assert_eq!(lib.chapters(jude), [1]);
    assert!(lib.has_intro(0, jude));
    let runs = lib.intro(0, jude).unwrap().unwrap();
    let text: Vec<&str> = runs.iter().map(|r| r.text.as_str()).collect();
    assert_eq!(text[0], "JUDE");
    assert_eq!(runs[0].block.as_deref(), Some("title"));
    let writer = runs.iter().find(|r| r.text == "The").unwrap();
    assert_eq!(writer.block.as_deref(), Some("heading"), "a section heading");
    let brother = runs.iter().find(|r| r.text == "brother").unwrap();
    assert!(brother.bold && brother.block.is_none());
    assert!(runs.iter().any(|r| r.footnotes == ["A note."]));
    let grace = runs.iter().find(|r| r.text == "Grace").unwrap();
    assert_eq!(grace.break_before.as_deref(), Some("indent"), "an outline's second level");
    // verse search leaves the introduction out
    let q = barley_core::Query::parse("brother").unwrap();
    assert!(lib.search(&q, 10).unwrap().hits.is_empty());
    let parts = lib.parts(0).unwrap();
    assert_eq!(
        parts,
        [Part { id: "FRT".into(), name: "Front matter".into(), front: true }, Part { id: "GLO".into(), name: "Glossary".into(), front: false }]
    );
    let glo = lib.part_text(0, "GLO").unwrap();
    assert!(glo.iter().any(|r| r.text == "Abba" && r.bold));
    assert!(lib.part_text(0, "BAK").is_err());
}
