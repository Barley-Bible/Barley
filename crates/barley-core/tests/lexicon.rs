//! Word study with a lexicon installed (SPEC.md §11).

use std::path::PathBuf;

use barley_core::{Cell, Library};
use sheaf_core::{LayerDef, LayerKind, Writer};
use sheaf_import_stepbible::lexicon::{LexiconSource, import_lexicon};
use sheaf_refs::parse_verse;

fn dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("barley-lex-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// A tiny Greek NT: John 13:35 "ἀγάπην" (G0026) and John 13:34.
fn bible(path: &std::path::Path) {
    let mut w = Writer::create(path).unwrap();
    for (k, v) in [
        ("resource.id", "test.gnt"),
        ("resource.version", "1"),
        ("resource.title", "Test GNT"),
        ("resource.profile", "bible"),
        ("resource.language", "grc"),
        ("resource.versification", "bible.nrsv"),
        ("refmap.bible.nrsv.bible.kjv.default", "identity"),
        ("refmap.bible.nrsv.bible.na28.default", "identity"),
        ("license.spdx", "CC0-1.0"),
        ("license.permitted_uses", "display"),
        ("provenance.source", "test"),
        ("provenance.converter", "test"),
    ] {
        w.set_meta(k, v).unwrap();
    }
    for s in ["bible.nrsv", "bible.kjv", "bible.na28"] {
        w.add_scheme(s, "bible", s).unwrap();
    }
    w.add_stream("main", "", "text").unwrap();
    for id in ["strongs", "strongs.step"] {
        w.add_layer(&LayerDef { id, kind: LayerKind::TokenCol, search: true, value_scheme: None, description: "", license: None, attribution: None }).unwrap();
    }
    let a = w.push_token("main", "ἐντολὴν", " ").unwrap();
    w.add_verse("bible.nrsv", &parse_verse("John.13.34").unwrap(), a, a).unwrap();
    let b = w.push_token("main", "ἀγάπην", "").unwrap();
    w.add_token_value("strongs", b, 0, "G26").unwrap();
    w.add_token_value("strongs.step", b, 0, "G0026").unwrap();
    w.add_verse("bible.nrsv", &parse_verse("John.13.35").unwrap(), b, b).unwrap();
    w.finish().unwrap();
}

#[test]
fn a_word_finds_its_entry_and_references_open_only_when_they_can() {
    let d = dir("study");
    bible(&d.join("gnt.sheaf"));
    let tb = dir("src").join("TBESG - sample.txt");
    std::fs::write(
        &tb,
        "h\n\neStrong\tdStrong\tuStrong\tWord\tTransliteration\tMorph\tGloss\tMeaning\n\
G0026\tG0026 =\tG0026\tἀγάπη\tagapē\tG:N-F\tlove\t<b>love</b>, <ref='Jhn.13.35'>Jhn.13:35</ref>; LXX <ref='Psa.88.12'>Ps 88:12</ref>.\n",
    )
    .unwrap();
    import_lexicon(&LexiconSource { tbes: &tb, revision: "t", hebrew_strongs: None }, &d.join("tbesg.sheaf")).unwrap();

    let (lib, problems) = Library::open_dir(&d).unwrap();
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(lib.entries.len(), 1, "a lexicon is not a reader column");
    assert_eq!(lib.lexicons.len(), 1);

    let ch = lib.chapter(sheaf_refs::book("John").unwrap(), 13).unwrap();
    let Cell::Text(t) = &ch.rows[1].cells[0] else { panic!() };
    let st = lib.study(t[0].words[0].key).unwrap();
    assert_eq!(st.lexicon.len(), 1);
    let e = &st.lexicon[0];
    assert_eq!((e.lexicon.as_str(), e.key.as_str()), ("TBESG", "G26"));
    assert_eq!((e.lemma.as_deref(), e.gloss.as_deref(), e.morph.as_deref()), (Some("ἀγάπη"), Some("love"), Some("G:N-F")));
    assert!(e.runs[0].bold);
    // the NT reference maps through the Bible's own NA28 declaration
    let jn = e.runs.iter().find(|r| r.text == "Jhn.13:35").unwrap();
    assert_eq!(jn.place.map(|p| p.label()), Some("John 13:35".into()));
    // the LXX reference has no mapping in this library: shown, not linked
    let ps = e.runs.iter().find(|r| r.text == "88:12").unwrap();
    assert_eq!(ps.reference.as_deref(), Some("bible.lxx:Ps.88.12"));
    assert_eq!(ps.place, None);
}
