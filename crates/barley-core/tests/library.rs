//! barley-core against a small synthetic library: an "original" text in its
//! own versification and a translation aligned to it.

use std::path::{Path, PathBuf};

use barley_core::{Mode, SearchOptions, SearchScope, Cell, Library, Query, WordKey, ensure_search_index};
use sheaf_core::{LayerDef, LayerKind, Writer};
use sheaf_refs::parse_verse;

fn dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("barley-core-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn meta(w: &mut Writer, id: &str, lang: &str, vers: &str, extra: &[(&str, &str)]) {
    for (k, v) in [
        ("resource.id", id),
        ("resource.version", "1"),
        ("resource.title", id),
        ("resource.profile", "bible"),
        ("resource.language", lang),
        ("resource.versification", vers),
        ("license.spdx", "CC0-1.0"),
        ("license.permitted_uses", "display"),
        ("provenance.source", "test"),
        ("provenance.converter", "test"),
    ]
    .iter()
    .chain(extra)
    {
        w.set_meta(k, v).unwrap();
    }
}

fn layer<'a>(id: &'a str, kind: LayerKind) -> LayerDef<'a> {
    LayerDef { id, kind, search: true, value_scheme: None, description: "", license: None, attribution: None }
}

/// Words: (text, strongs)
fn verse(w: &mut Writer, scheme: &str, r: &str, words: &[(&str, &str)]) -> Vec<i64> {
    let mut ps = Vec::new();
    for (t, s) in words {
        let p = w.push_token("main", t, " ").unwrap();
        if !s.is_empty() {
            w.add_token_value("strongs", p, 0, s).unwrap();
        }
        ps.push(p);
    }
    w.add_verse(scheme, &parse_verse(r).unwrap(), ps[0], *ps.last().unwrap()).unwrap();
    ps
}

/// The original: own scheme `bible.x`; its Mal.3.19 is KJV Mal.4.1.
fn original(path: &Path) {
    let mut w = Writer::create(path).unwrap();
    meta(
        &mut w,
        "test.orig",
        "hbo",
        "bible.x",
        &[("refmap.bible.x.bible.kjv.default", "identity"), ("text.direction", "rtl"), ("layer.oshb.note.value.c", "We read the accents differently")],
    );
    w.add_scheme("bible.x", "bible", "X").unwrap();
    w.add_scheme("bible.kjv", "bible", "KJV").unwrap();
    w.add_stream("main", "", "text").unwrap();
    w.add_stream("accent", "c", "other accentuations").unwrap();
    w.add_layer(&layer("strongs", LayerKind::TokenCol)).unwrap();
    w.add_layer(&layer("morph.oshb", LayerKind::TokenCol)).unwrap();
    w.add_layer(&layer("oshb.note", LayerKind::TokenAttr)).unwrap();
    // Gen 1:1 with another accentuation of its second word, after the verse's words
    let mut p = Vec::new();
    for (t, s) in [("בְּרֵאשִׁית", "H7225"), ("בָּרָא", "H1254"), ("אֱלֹהִים", "H430")] {
        let pos = w.push_token("main", t, " ").unwrap();
        w.add_token_value("strongs", pos, 0, s).unwrap();
        p.push(pos);
    }
    let other = w.push_token("accent", "בָּרָ֖א", " ").unwrap();
    w.add_verse("bible.x", &parse_verse("Gen.1.1").unwrap(), p[0], other).unwrap();
    w.add_reading("accent", Some((p[1], p[1])), Some((other, other))).unwrap();
    w.add_token_value("oshb.note", p[2], 0, "c").unwrap();
    w.add_token_value("morph.oshb", p[1], 0, "HVqp3ms").unwrap();
    verse(&mut w, "bible.x", "Gen.1.2", &[("וְהָאָרֶץ", "H776")]);
    w.add_empty_verse("bible.x", &parse_verse("Gen.1.3").unwrap()).unwrap();
    let p = verse(&mut w, "bible.x", "Mal.3.18", &[("וְשַׁבְתֶּם", "H7725")]);
    w.add_token_value("morph.oshb", p[0], 0, "HC/Vqq2mp").unwrap();
    let p = verse(&mut w, "bible.x", "Mal.3.19", &[("הַיּוֹם", "H3117"), ("בָּא", "H935")]);
    w.add_token_value("morph.oshb", p[1], 0, "HVqp3ms").unwrap();
    w.add_ref_map("bible.x", "Mal.3.19", "bible.kjv", "Mal.4.1", "full").unwrap();
    w.finish().unwrap();
}

/// The translation: KJV numbering, aligned to the original.
fn translation(path: &Path) {
    let mut w = Writer::create(path).unwrap();
    meta(&mut w, "test.trans", "en", "bible.kjv", &[("layer.align.orig.target", "test.orig")]);
    w.add_scheme("bible.kjv", "bible", "KJV").unwrap();
    w.add_stream("main", "", "text").unwrap();
    w.add_layer(&layer("strongs", LayerKind::TokenCol)).unwrap();
    w.add_layer(&layer("align.orig", LayerKind::TokenCol)).unwrap();
    w.add_layer(&layer("bsb.translit", LayerKind::TokenCol)).unwrap();
    w.add_layer(&layer("bsb.other_words", LayerKind::TokenData)).unwrap();
    let p = verse(&mut w, "bible.kjv", "Gen.1.1", &[("In", "H7225"), ("the", "H7225"), ("beginning", "H7225"), ("God", "H430"), ("created", "H1254")]);
    for (i, v) in ["!1", "!1", "!1", "!3", "!2"].iter().enumerate() {
        w.add_token_value("align.orig", p[i], 0, v).unwrap();
    }
    // the original word's data on the first of the words rendering it
    w.add_token_value("bsb.translit", p[0], 0, "bə·rê·šîṯ").unwrap();
    w.add_token_value("bsb.other_words", p[4], 0, "-\tאֵת\t’êṯ\tDirObjM\tH853\t!4\t\t").unwrap();
    verse(&mut w, "bible.kjv", "Gen.1.2", &[("And", ""), ("the", ""), ("earth", "H776")]);
    verse(&mut w, "bible.kjv", "Gen.1.3", &[("And", ""), ("God", "H430"), ("said", "H559")]);
    verse(&mut w, "bible.kjv", "Mal.3.18", &[("Then", "H7725")]);
    let p = verse(&mut w, "bible.kjv", "Mal.4.1", &[("the", "H3117"), ("day", "H3117"), ("cometh", "H935")]);
    // across a versification difference the alignment is absolute
    for (i, v) in ["Mal.3.19!1", "Mal.3.19!1", "Mal.3.19!2"].iter().enumerate() {
        w.add_token_value("align.orig", p[i], 0, v).unwrap();
    }
    verse(&mut w, "bible.kjv", "John.1.1", &[("In", "G1722")]);
    w.finish().unwrap();
}

fn library(tag: &str) -> (PathBuf, Library) {
    let d = dir(tag);
    original(&d.join("orig.sheaf"));
    translation(&d.join("trans.sheaf"));
    std::fs::write(d.join("broken.sheaf"), b"not a database").unwrap();
    let (lib, problems) = Library::open_dir(&d).unwrap();
    assert_eq!(problems.len(), 1, "a broken file is reported, not hidden");
    assert!(problems[0].path.ends_with("broken.sheaf"));
    (d, lib)
}

#[test]
fn navigation_follows_declared_mappings() {
    let (_d, lib) = library("nav");
    assert_eq!(lib.entries.iter().map(|e| e.abbrev.as_str()).collect::<Vec<_>>(), ["ORIG", "TRANS"]);
    let mal = sheaf_refs::book("Mal").unwrap();
    // original Mal.3.19 appears as KJV Mal.4.1, not as Mal.3.19
    assert_eq!(lib.chapters(mal), [3, 4]);
    assert_eq!(lib.verses(mal, 3), [18]);
    let gen_ = sheaf_refs::book("Gen").unwrap();
    assert_eq!(lib.step_chapter(gen_, 1, true).map(|(b, c)| (b.osis, c)), Some(("Mal", 3)));
    assert_eq!(lib.step_chapter(mal, 3, false).map(|(b, c)| (b.osis, c)), Some(("Gen", 1)));
    assert_eq!(lib.step_chapter(sheaf_refs::book("John").unwrap(), 1, true), None);
}

#[test]
fn chapter_rows_cells_and_links() {
    let (_d, lib) = library("chapter");
    let ch = lib.chapter(sheaf_refs::book("Gen").unwrap(), 1).unwrap();
    assert_eq!(ch.rows.len(), 3);
    // Gen 1:3 exists in the original but has no text; never borrowed from a neighbour
    assert!(matches!(&ch.rows[2].cells[0], Cell::Empty(r) if r == &["Gen.1.3".to_string()]));
    let orig: Vec<_> = ch.rows[0].cells[0].words().collect();
    let trans: Vec<_> = ch.rows[0].cells[1].words().collect();
    // "In the beginning" → בְּרֵאשִׁית, both directions
    assert_eq!(orig[0].links, vec![trans[0].key, trans[1].key, trans[2].key]);
    assert_eq!(trans[3].links, vec![orig[2].key]);
    assert_eq!(barley_core::passage::gloss_from_links(&ch, orig[0], &lib).as_deref(), Some("In the beginning"));
    assert_eq!(orig[1].morph(), Some("HVqp3ms"));

    // tapping any word of "In the beginning" (one Hebrew word) gives the whole phrase
    let phrase = vec![trans[0].key, trans[1].key, trans[2].key];
    for w in &trans[..3] {
        assert_eq!(ch.phrase(w.key), phrase);
    }
    assert_eq!(ch.phrase_text(trans[1].key), "In the beginning");
    // a word rendering another Hebrew word stands alone, as does each Hebrew word
    assert_eq!(ch.phrase(trans[3].key), vec![trans[3].key]);
    assert_eq!(ch.phrase(orig[0].key), vec![orig[0].key]);

    let mal = lib.chapter(sheaf_refs::book("Mal").unwrap(), 4).unwrap();
    let Cell::Text(t) = &mal.rows[0].cells[0] else { panic!("Mal 4:1 should show the original's Mal 3:19") };
    assert_eq!(t[0].own_ref, "Mal.3.19");
    let tw: Vec<_> = mal.rows[0].cells[1].words().collect();
    assert_eq!(tw[2].links.len(), 1, "absolute alignment across versifications links");

    let john = lib.chapter(sheaf_refs::book("John").unwrap(), 1).unwrap();
    assert!(matches!(john.rows[0].cells[0], Cell::Absent));
    assert!(lib.chapter(sheaf_refs::book("Rev").unwrap(), 1).is_err());
}

#[test]
fn word_study_both_directions() {
    let (_d, lib) = library("study");
    let ch = lib.chapter(sheaf_refs::book("Gen").unwrap(), 1).unwrap();
    let bara = ch.rows[0].cells[0].words().nth(1).unwrap().key;
    let s = lib.study(bara).unwrap();
    assert_eq!(s.strongs, ["H1254"]);
    assert_eq!(s.morph.as_ref().and_then(|m| m.2.as_deref()), Some("Hebrew: verb Qal perfect 3rd person masculine singular"));
    assert_eq!(s.aligned.iter().map(|a| a.text.as_str()).collect::<Vec<_>>(), ["created"]);
    assert_eq!(s.occurrences, [("ORIG".to_string(), 1), ("TRANS".to_string(), 1)]);
    assert_eq!(s.renderings_source.as_deref(), Some("TRANS"));

    assert!(s.notes.iter().any(|(k, v)| k == "Accents" && v.contains("בָּרָ֖א")), "{:?}", s.notes);
    let elohim = ch.rows[0].cells[0].words().nth(2).unwrap().key;
    let s = lib.study(elohim).unwrap();
    assert!(s.details.contains(&("oshb.note".to_string(), "c: We read the accents differently".to_string())), "a code with its meaning: {:?}", s.details);
    assert!(s.notes.iter().all(|(k, _)| k != "Accents"));

    let reshit = ch.rows[0].cells[0].words().next().unwrap().key;
    let s = lib.study(reshit).unwrap();
    // three adjacent English words with one Strong's number count as one phrase
    assert_eq!(s.renderings, [("in the beginning".to_string(), 1)]);

    // a word's data on the first word of its phrase is shown for any word of it, and only there
    let beginning = ch.rows[0].cells[1].words().nth(2).unwrap().key;
    assert!(lib.study(beginning).unwrap().details.contains(&("bsb.translit".to_string(), "bə·rê·šîṯ".to_string())));
    let created = ch.rows[0].cells[1].words().nth(4).unwrap().key;
    let s = lib.study(created).unwrap();
    assert!(!s.details.iter().any(|(l, _)| l == "bsb.translit"));
    assert!(s.details.contains(&("bsb.other_words".to_string(), "- · אֵת · ’êṯ · DirObjM · H853 · !4".to_string())), "{:?}", s.details);

    let god = ch.rows[0].cells[1].words().nth(3).unwrap().key;
    let s = lib.study(god).unwrap();
    assert_eq!(s.aligned.iter().map(|a| (a.abbrev.as_str(), a.rtl)).collect::<Vec<_>>(), [("ORIG", true)]);
    assert_eq!(s.renderings, [("god".to_string(), 2)]);

    // a word with an absolute alignment into another verse number
    let mal = lib.chapter(sheaf_refs::book("Mal").unwrap(), 4).unwrap();
    let cometh = mal.rows[0].cells[1].words().nth(2).unwrap().key;
    assert_eq!(lib.study(cometh).unwrap().aligned[0].text, "בָּא");
    let ba = mal.rows[0].cells[0].words().nth(1).unwrap().key;
    assert_eq!(lib.study(ba).unwrap().aligned[0].text, "cometh");
    assert!(lib.study(WordKey { entry: 0, pos: 9999 }).is_err());
}

#[test]
fn search_words_and_strongs() {
    let (d, lib) = library("search");
    let r = lib.search(&Query::parse("H430").unwrap(), 100).unwrap();
    assert_eq!(r.counts, [("ORIG".to_string(), 1), ("TRANS".to_string(), 2)]);
    let r = lib.search(&Query::parse("god said").unwrap(), 100).unwrap();
    assert_eq!(r.hits.len(), 1);
    assert_eq!(r.hits[0].place.map(|p| p.label()), Some("Genesis 1:3".into()));
    assert_eq!(r.hits[0].hits.len(), 2);
    // the original's Mal 3:19 is found and opens at KJV Mal 4:1
    let r = lib.search(&Query::parse("H935").unwrap(), 100).unwrap();
    let places: Vec<_> = r.hits.iter().map(|h| (h.own_ref.as_str(), h.place.unwrap().label())).collect();
    assert_eq!(places, [("Mal.3.19", "Malachi 4:1".to_string()), ("Mal.4.1", "Malachi 4:1".to_string())]);
    let r = lib.search(&Query::parse("H1254").unwrap(), 1).unwrap();
    assert!(r.truncated && r.hits.len() == 1);

    // the full-text index changes speed, not results
    drop(lib);
    assert!(ensure_search_index(&d).unwrap().is_empty());
    let (lib, _) = Library::open_dir(&d).unwrap();
    let r = lib.search(&Query::parse("god said").unwrap(), 100).unwrap();
    assert_eq!(r.hits[0].own_ref, "Gen.1.3");

    // modes, syntax and scope
    let refs = |q: Query, o: SearchOptions| lib.search_in(&q, &o, 100).unwrap().hits.iter().map(|h| h.own_ref.clone()).collect::<Vec<_>>();
    let all = SearchOptions::default();
    assert_eq!(refs(Query::parse("god said").unwrap().with_mode(Mode::Phrase), all.clone()), ["Gen.1.3"]);
    assert!(refs(Query::parse("said god").unwrap().with_mode(Mode::Phrase), all.clone()).is_empty());
    assert_eq!(refs(Query::parse(r#""god said""#).unwrap(), all.clone()), ["Gen.1.3"]);
    assert_eq!(refs(Query::parse("god -said").unwrap(), all.clone()), ["Gen.1.1"]);
    assert_eq!(refs(Query::parse("cre*").unwrap(), all.clone()), ["Gen.1.1"]);
    let any = refs(Query::parse_as("created said", Mode::Any).unwrap(), all.clone());
    assert_eq!(any, ["Gen.1.1", "Gen.1.3"]);
    let nt = SearchOptions { scope: SearchScope::NewTestament, ..Default::default() };
    assert!(refs(Query::parse("god").unwrap(), nt).is_empty());
    let mal = SearchOptions { scope: SearchScope::Book(sheaf_refs::book("Mal").unwrap()), ..Default::default() };
    let r = lib.search_in(&Query::parse("H935").unwrap(), &mal, 100).unwrap();
    assert_eq!(r.counts.iter().map(|c| c.1).sum::<usize>(), 2);
    let r = lib.search_in(&Query::parse("H935").unwrap(), &SearchOptions { entries: Some(vec![1]), ..Default::default() }, 100).unwrap();
    assert_eq!(r.counts, [("TRANS".to_string(), 1)], "only the chosen entries");

    // near spellings and words near one another
    assert_eq!(refs(Query::parse("creatd~").unwrap(), all.clone()), ["Gen.1.1"]);
    assert_eq!(refs(Query::parse(r#""created beginning"~2"#).unwrap(), all.clone()), ["Gen.1.1"]);
    assert!(refs(Query::parse(r#""created beginning"~1"#).unwrap(), all.clone()).is_empty());
    let r = lib.search(&Query::parse("creatd~ sayd~").unwrap().with_mode(Mode::Any), 100).unwrap();
    assert_eq!(r.hits.iter().map(|h| (h.own_ref.as_str(), h.hits.len())).collect::<Vec<_>>(), [("Gen.1.1", 1), ("Gen.1.3", 1)], "the words found are marked");
}

#[test]
fn search_by_form_and_strongs() {
    let (_d, lib) = library("tagged");
    let found = |q: &str| lib.search(&Query::parse(q).unwrap(), 100).unwrap().hits.iter().map(|h| format!("{} {}", lib.entries[h.entry].abbrev, h.own_ref)).collect::<Vec<_>>();
    assert_eq!(found("@Vqp*"), ["ORIG Gen.1.1", "ORIG Mal.3.19"], "a part of a code with prefixes");
    assert_eq!(found("@HC/Vqq2mp"), ["ORIG Mal.3.18"]);
    assert_eq!(found("@qal+perfect"), ["ORIG Gen.1.1", "ORIG Mal.3.18", "ORIG Mal.3.19"], "words of the description");
    assert_eq!(found("@sequential"), ["ORIG Mal.3.18"]);
    assert_eq!(found("H935@qal+perfect"), ["ORIG Mal.3.19"], "the number and the form on one word");
    assert!(found("H430@qal").is_empty());
    assert!(found("@aorist").is_empty());
    assert_eq!(found("H430 H1254"), ["ORIG Gen.1.1", "TRANS Gen.1.1"]);
    assert_eq!(found("H430 H559"), ["TRANS Gen.1.3"]);
    let r = lib.search(&Query::parse("H1254@Vqp3ms").unwrap(), 100).unwrap();
    let words = &r.hits[0].words;
    assert_eq!(r.hits[0].hits.iter().map(|p| words.iter().find(|w| w.key.pos == *p).unwrap().text.as_str()).collect::<Vec<_>>(), ["בָּרָא"]);
}

#[test]
fn copy_text_per_resource_with_credits() {
    let (_d, mut lib) = library("copy");
    let ch = lib.chapter(sheaf_refs::book("Gen").unwrap(), 1).unwrap();
    assert_eq!(ch.verses_text(1, 1, 1).as_deref(), Some("In the beginning God created"));
    assert_eq!(ch.verses_text(1, 1, 2).as_deref(), Some("1 In the beginning God created 2 And the earth"));
    // Gen 1:3 has no text in the original: skipped, never filled from a neighbour
    assert_eq!(ch.verses_text(0, 3, 3), None);
    assert_eq!(ch.copy_text(&lib, 3, 3, &[0, 1]), "Genesis 1:3 (TRANS)\nAnd God said");

    lib.entries[1].license = "CC-BY-4.0".into();
    lib.entries[1].attribution = Some("Test Translators".into());
    let t = ch.copy_text(&lib, 2, 1, &[0, 1]);
    assert_eq!(
        t,
        "Genesis 1:1–2 (ORIG)\n1 בְּרֵאשִׁית בָּרָא אֱלֹהִים 2 וְהָאָרֶץ\n\nGenesis 1:1–2 (TRANS)\n1 In the beginning God created 2 And the earth\n\nTRANS: Test Translators (CC-BY-4.0)"
    );
}
