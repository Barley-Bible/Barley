//! Commentary entries are found by the passage they state, never by nearness.

use barley_core::{Library, Scope};
use sheaf_core::{LayerDef, LayerKind, Writer};
use sheaf_refs::parse_verse;

fn meta(w: &mut Writer, id: &str, profile: &str, vers: &str) {
    for (k, v) in [
        ("resource.id", id), ("resource.version", "1"), ("resource.title", id), ("resource.profile", profile), ("resource.language", "en"),
        ("resource.versification", vers), ("license.spdx", "CC0-1.0"), ("license.permitted_uses", "display"), ("provenance.source", "t"), ("provenance.converter", "t"),
    ] {
        w.set_meta(k, v).unwrap();
    }
}

#[test]
fn entries_by_stated_passage() {
    let d = std::env::temp_dir().join(format!("barley-comm-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let mut w = Writer::create(d.join("b.sheaf")).unwrap();
    meta(&mut w, "test.bible", "bible", "bible.kjv");
    w.add_scheme("bible.kjv", "bible", "KJV").unwrap();
    w.add_stream("main", "", "").unwrap();
    for v in 1..=6 {
        let p = w.push_token("main", "word", " ").unwrap();
        w.add_verse("bible.kjv", &parse_verse(&format!("Gen.1.{v}")).unwrap(), p, p).unwrap();
    }
    w.finish().unwrap();

    let mut w = Writer::create(d.join("c.sheaf")).unwrap();
    meta(&mut w, "test.comm", "commentary", "commentary.t");
    w.add_scheme("commentary.t", "commentary", "").unwrap();
    w.add_scheme("bible.kjv", "bible", "KJV").unwrap();
    w.add_stream("main", "", "").unwrap();
    for id in ["passage", "ref"] {
        w.add_layer(&LayerDef { id, kind: LayerKind::SpanAttr, search: false, value_scheme: None, description: "", license: None, attribution: None }).unwrap();
    }
    for (i, (key, cited)) in [("Gen", None), ("Gen.1", None), ("Gen.1.1-Gen.1.2", Some("bible.kjv:Gen.1")), ("Gen.1.5", Some("bible.kjv:Gen.1.6"))].into_iter().enumerate() {
        let p = w.push_token("main", &format!("About {key}"), "").unwrap();
        w.add_span_attr("passage", p, p, &format!("bible.kjv:{key}")).unwrap();
        if let Some(c) = cited {
            w.add_span_attr("ref", p, p, c).unwrap();
        }
        w.add_unit("commentary.t", key, i as u32 + 1, p, p).unwrap();
    }
    w.finish().unwrap();

    let (lib, problems) = Library::open_dir(&d).unwrap();
    assert!(problems.is_empty(), "{problems:?}");
    let gen_ = sheaf_refs::book("Gen").unwrap();
    let on = |a, b| lib.commentary_on(gen_, 1, a, b).unwrap();
    let labels = |a, b| on(a, b).into_iter().map(|h| h.label).collect::<Vec<_>>();
    assert_eq!(labels(2, 2), ["Genesis 1:1-2", "Genesis 1", "Genesis"]);
    assert_eq!(labels(3, 3), ["Genesis 1", "Genesis"], "verse 3 has no section, and the one before it is not used");
    assert_eq!(labels(2, 5), ["Genesis 1:1-2", "Genesis 1:5", "Genesis 1", "Genesis"]);
    assert_eq!(on(5, 5)[0].scope, Scope::Verses);
    let t = lib.commentary_text(&on(5, 5)[0]).unwrap();
    assert_eq!((t[0].text.as_str(), t[0].place.unwrap().verse), ("About Gen.1.5", Some(6)));
    let t = lib.commentary_text(&on(1, 1)[0]).unwrap();
    assert_eq!(t[0].place.unwrap().verse, None, "a cited chapter opens at its top");
    // a commentary read through, a chapter at a time
    let chapter: Vec<String> = lib.commentary_chapter(0, gen_, 1).unwrap().into_iter().map(|h| h.label).collect();
    assert_eq!(chapter, ["Genesis", "Genesis 1", "Genesis 1:1-2", "Genesis 1:5"]);
    assert!(lib.commentary_chapter(1, gen_, 1).unwrap().is_empty(), "no such commentary");
}

#[test]
fn dictionaries_and_text_search() {
    use barley_core::{Query, TextEntry, TextKind};
    let d = std::env::temp_dir().join(format!("barley-dict-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let mut w = Writer::create(d.join("d.sheaf")).unwrap();
    meta(&mut w, "test.dict", "dictionary", "dictionary.t");
    w.set_meta("text.tokens", "run").unwrap();
    w.add_scheme("dictionary.t", "dictionary", "").unwrap();
    w.add_stream("main", "", "").unwrap();
    for id in ["headword", "ref"] {
        w.add_layer(&LayerDef { id, kind: LayerKind::SpanAttr, search: false, value_scheme: None, description: "", license: None, attribution: None }).unwrap();
    }
    for (i, (key, word, text, link)) in [("AARON", "Aaron", "The brother of Moses—a priest.", Some("MOSES")), ("MOSES", "Moses", "Drawn out of the water.", None), ("MOSES~2", "Moses", "Another of the name.", None), ("AARONITES", "Aaronites", "Sons of the priest.", None)].into_iter().enumerate() {
        let p = w.push_token("main", text, "").unwrap();
        w.add_span_attr("headword", p, p, word).unwrap();
        if let Some(l) = link {
            w.add_span_attr("ref", p, p, &format!("dictionary.t:{l}")).unwrap();
        }
        w.add_unit("dictionary.t", key, i as u32 + 1, p, p).unwrap();
    }
    w.finish().unwrap();
    for indexed in [false, true] {
        if indexed {
            assert!(barley_core::ensure_search_index(&d).unwrap().is_empty());
        }
        let (lib, problems) = Library::open_dir(&d).unwrap();
        assert!(problems.is_empty(), "{problems:?}");
        let words = |s: &str| lib.look_up(s).unwrap().into_iter().map(|h| h.headword).collect::<Vec<_>>();
        assert_eq!(words("aaron"), ["Aaron"], "a longer headword is not offered");
        assert_eq!(words("Moses"), ["Moses", "Moses"]);
        assert!(words("Mose").is_empty() && words("").is_empty());
        assert_eq!(lib.look_up_in_text("Aaron’s").unwrap().len(), 1, "a possessive finds its name");
        let t = lib.dictionary_text(&lib.look_up("Aaron").unwrap()[0]).unwrap();
        let link = t[0].entry.clone().unwrap();
        assert_eq!(lib.follow(0, &link).unwrap().len(), 2, "a link leads to every entry of that name");
        let q = Query::parse("priest moses").unwrap();
        let g = lib.search_texts(&q).unwrap();
        assert_eq!((g.len(), g[0].kind, g[0].keys.clone()), (1, TextKind::Dictionary, vec!["AARON".to_string()]), "indexed: {indexed}");
        let h = lib.text_hits(&g[0], &q, 0, 10).unwrap();
        assert!(matches!(&h[0].entry, TextEntry::Dictionary(x) if x.headword == "Aaron"));
        assert_eq!(h[0].snippet.iter().filter(|s| s.1).count(), 2);
        assert!(lib.search_texts(&Query::parse("G26").unwrap()).unwrap().is_empty());
        // stepping through a dictionary, and finding words in it
        let all: Vec<String> = lib.dictionary_entries(0).unwrap().into_iter().map(|h| h.headword).collect();
        assert_eq!(all, ["Aaron", "Moses", "Moses", "Aaronites"], "in the dictionary's own order");
        let found = |s: &str| lib.dictionary_find(0, s, 10).unwrap().into_iter().map(|h| h.headword).collect::<Vec<_>>();
        assert_eq!(found("aar"), ["Aaron", "Aaronites"]);
        assert_eq!(found("AARON"), ["Aaron", "Aaronites"], "the whole word first");
        assert!(found("").is_empty() && found("zz").is_empty());
    }
}

#[test]
fn where_a_verse_is_cited() {
    use barley_core::TextEntry;
    let d = std::env::temp_dir().join(format!("barley-cited-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let mut w = Writer::create(d.join("c.sheaf")).unwrap();
    meta(&mut w, "test.comm", "commentary", "commentary.t");
    w.add_scheme("commentary.t", "commentary", "").unwrap();
    w.add_scheme("bible.kjv", "bible", "KJV").unwrap();
    w.add_stream("main", "", "").unwrap();
    for id in ["passage", "ref"] {
        w.add_layer(&LayerDef { id, kind: LayerKind::SpanAttr, search: false, value_scheme: None, description: "", license: None, attribution: None }).unwrap();
    }
    // (passage, words, citation on the second word)
    let entries = [
        ("John.3.16", "About this verse itself, Jn 3:16.", Some("John.3.16")),
        ("Rom.5.8", "Compare Jn 3:16 here.", Some("John.3.16")),
        ("Rom.5.9", "Compare Jn 3:14-17 here.", Some("John.3.14-John.3.17")),
        ("Rom.5.10", "Compare Jn 3 here.", Some("John.3")),
        ("Rom.5.11", "Compare Jn 3:17 here.", Some("John.3.17")),
        ("Rom.5.12", "Compare Gen 1:1 here.", Some("Gen.1.1")),
    ];
    for (i, (p, text, cite)) in entries.iter().enumerate() {
        let toks: Vec<i64> = text.split(' ').map(|t| w.push_token("main", t, " ").unwrap()).collect();
        w.add_span_attr("passage", toks[0], *toks.last().unwrap(), &format!("bible.kjv:{p}")).unwrap();
        if let Some(c) = cite {
            w.add_span_attr("ref", toks[1], toks[2], &format!("bible.kjv:{c}")).unwrap();
        }
        w.add_unit("commentary.t", p, i as u32 + 1, toks[0], *toks.last().unwrap()).unwrap();
    }
    w.finish().unwrap();
    let (lib, _) = Library::open_dir(&d).unwrap();
    let john = sheaf_refs::book("John").unwrap();
    let g = lib.cited_in(john, 3, 16, 16).unwrap();
    let keys: Vec<&str> = g[0].entries.iter().map(|e| e.0.as_str()).collect();
    assert_eq!(keys, ["Rom.5.8", "Rom.5.9", "Rom.5.10"], "verse, range and chapter count; the entry on John 3:16 itself and John 3:17 don't");
    let c = lib.citations(&g[0], 0, 10).unwrap();
    assert!(matches!(&c[0].entry, TextEntry::Commentary(h) if h.label == "Romans 5:8"));
    let marked: Vec<&str> = c[0].snippet.iter().filter(|s| s.1).map(|s| s.0.trim()).collect();
    assert_eq!(marked, ["Jn 3:16"]);
    assert!(lib.cited_in(john, 4, 1, 1).unwrap().is_empty());
}
