//! The passage guide gathers what the library holds on some verses.

use barley_core::Library;
use sheaf_core::{LayerDef, LayerKind, Writer};
use sheaf_refs::parse_verse;

fn meta(w: &mut Writer, id: &str, profile: &str, lang: &str, vers: &str) {
    for (k, v) in [
        ("resource.id", id), ("resource.version", "1"), ("resource.title", id), ("resource.profile", profile), ("resource.language", lang),
        ("resource.versification", vers), ("license.spdx", "CC0-1.0"), ("license.permitted_uses", "display"), ("provenance.source", "t"), ("provenance.converter", "t"),
    ] {
        w.set_meta(k, v).unwrap();
    }
}

fn layer(w: &mut Writer, id: &'static str, kind: LayerKind) {
    w.add_layer(&LayerDef { id, kind, search: true, value_scheme: None, description: "", license: None, attribution: None }).unwrap();
}

#[test]
fn a_guide_to_john_13_34_35() {
    let d = std::env::temp_dir().join(format!("barley-guide-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();

    // Greek: G25 three times in all (once here), G240 twice (both here), G26 once
    let mut w = Writer::create(d.join("gnt.sheaf")).unwrap();
    meta(&mut w, "test.gnt", "bible", "grc", "bible.kjv");
    w.add_scheme("bible.kjv", "bible", "KJV").unwrap();
    w.add_stream("main", "", "text").unwrap();
    layer(&mut w, "strongs", LayerKind::TokenCol);
    for (v, words) in [(34, &[("ἀγαπᾶτε", "G25"), ("ἀλλήλους", "G240")][..]), (35, &[("ἀγάπην", "G26"), ("ἀλλήλοις", "G240")]), (36, &[("ἠγάπησα", "G25"), ("ἀγαπᾷς", "G25")])] {
        let mut first = None;
        let mut last = 0;
        for (t, s) in words {
            let p = w.push_token("main", t, " ").unwrap();
            w.add_token_value("strongs", p, 0, s).unwrap();
            first.get_or_insert(p);
            last = p;
        }
        w.add_verse("bible.kjv", &parse_verse(&format!("John.13.{v}")).unwrap(), first.unwrap(), last).unwrap();
    }
    w.finish().unwrap();

    // English
    let mut w = Writer::create(d.join("en.sheaf")).unwrap();
    meta(&mut w, "test.en", "bible", "en", "bible.kjv");
    w.add_scheme("bible.kjv", "bible", "KJV").unwrap();
    w.add_stream("main", "", "text").unwrap();
    for (v, text) in [(34, "A new commandment I give unto you, That ye love one another; as Jesus loved you."), (35, "By this shall all men know that ye are my Disciples."), (36, "Simon Peter said unto him.")] {
        let mut first = None;
        let mut last = 0;
        for t in text.split(' ') {
            let p = w.push_token("main", t, " ").unwrap();
            first.get_or_insert(p);
            last = p;
        }
        w.add_verse("bible.kjv", &parse_verse(&format!("John.13.{v}")).unwrap(), first.unwrap(), last).unwrap();
    }
    w.finish().unwrap();

    // a commentary on verse 34
    let mut w = Writer::create(d.join("comm.sheaf")).unwrap();
    meta(&mut w, "test.comm", "commentary", "en", "commentary.t");
    w.add_scheme("commentary.t", "commentary", "").unwrap();
    w.add_scheme("bible.kjv", "bible", "KJV").unwrap();
    w.add_stream("main", "", "").unwrap();
    layer(&mut w, "passage", LayerKind::SpanAttr);
    let p = w.push_token("main", "The new commandment.", "").unwrap();
    w.add_span_attr("passage", p, p, "bible.kjv:John.13.34").unwrap();
    w.add_unit("commentary.t", "John.13.34", 1, p, p).unwrap();
    w.finish().unwrap();

    // a dictionary with Jesus and Disciples (and Peter, who is in verse 36 only)
    let mut w = Writer::create(d.join("dict.sheaf")).unwrap();
    meta(&mut w, "test.dict", "dictionary", "en", "dictionary.t");
    w.set_meta("text.tokens", "run").unwrap();
    w.add_scheme("dictionary.t", "dictionary", "").unwrap();
    w.add_stream("main", "", "").unwrap();
    layer(&mut w, "headword", LayerKind::SpanAttr);
    for (i, word) in ["Jesus", "Disciples", "Peter", "That"].into_iter().enumerate() {
        let p = w.push_token("main", &format!("About {word}."), "").unwrap();
        w.add_span_attr("headword", p, p, word).unwrap();
        w.add_unit("dictionary.t", &word.to_uppercase(), i as u32 + 1, p, p).unwrap();
    }
    w.finish().unwrap();

    let (lib, problems) = Library::open_dir(&d).unwrap();
    assert!(problems.is_empty(), "{problems:?}");
    let john = sheaf_refs::book("John").unwrap();
    let ch = lib.chapter(john, 13).unwrap();

    let compared = lib.compare(&ch, 35, 35);
    let abbrevs: Vec<&str> = compared.iter().map(|c| lib.entries[c.entry].abbrev.as_str()).collect();
    assert_eq!(abbrevs, ["GNT", "EN"], "every Bible, the Greek first as the library orders them");
    assert_eq!(compared[1].text, "By this shall all men know that ye are my Disciples.");

    let g = lib.passage_guide(&ch, 35, 34).unwrap();
    assert!(g.compare[1].text.starts_with("34 A new commandment") && g.compare[1].text.contains(" 35 By this"), "both verses, numbered: {:?}", g.compare[1]);
    assert_eq!(g.commentaries.iter().map(|c| c.label.as_str()).collect::<Vec<_>>(), ["John 13:34"]);
    let words: Vec<(&str, usize, usize)> = g.words.iter().map(|w| (w.strongs.as_str(), w.here, w.count)).collect();
    assert_eq!(words, [("G26", 1, 1), ("G240", 2, 2), ("G25", 1, 3)], "the rarest first");
    assert_eq!(lib.study(g.words[0].key).unwrap().strongs, ["G26"], "each opens word study at its place here");
    let names: Vec<(&str, usize)> = g.names.iter().map(|n| (n.name.as_str(), n.articles.len())).collect();
    // "That" is capitalised mid-sentence and has an article, so it is offered too:
    // a name is whatever the dictionaries have; "A" and "By" start sentences
    assert_eq!(names, [("That", 1), ("Jesus", 1), ("Disciples", 1)], "Peter is in verse 36");
    assert!(g.cited.is_empty());
}
