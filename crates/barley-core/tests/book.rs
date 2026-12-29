//! Books (SPEC.md §14): contents, stepping through sections, links, notes.

use barley_core::{Library, Query, TextEntry, TextKind};
use sheaf_core::Writer;
use sheaf_import_commentary::{Run, Section, write_book};
use sheaf_refs::parse_verse;

fn run(text: &str, refs: &[&str], footnotes: &[&str]) -> Run {
    Run { text: text.into(), space: true, refs: refs.iter().map(|s| s.to_string()).collect(), footnotes: footnotes.iter().map(|s| s.to_string()).collect(), ..Run::default() }
}

#[test]
fn contents_sections_links_and_notes() {
    let d = std::env::temp_dir().join(format!("barley-book-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    // a Bible with Romans 10:17 and Hebrews 11:1
    let mut w = Writer::create(d.join("b.sheaf")).unwrap();
    for (k, v) in [
        ("resource.id", "test.bible"), ("resource.version", "1"), ("resource.title", "Bible"), ("resource.profile", "bible"), ("resource.language", "en"),
        ("resource.versification", "bible.kjv"), ("license.spdx", "CC0-1.0"), ("license.permitted_uses", "display"), ("provenance.source", "t"), ("provenance.converter", "t"),
    ] {
        w.set_meta(k, v).unwrap();
    }
    w.add_scheme("bible.kjv", "bible", "KJV").unwrap();
    w.add_stream("main", "", "").unwrap();
    for r in ["Rom.10.17", "Heb.11.1"] {
        let p = w.push_token("main", "word", " ").unwrap();
        w.add_verse("bible.kjv", &parse_verse(r).unwrap(), p, p).unwrap();
    }
    w.finish().unwrap();

    let sections = vec![
        Section { title: "Part I".into(), depth: 0, runs: vec![], ..Default::default() },
        Section { title: "Hope".into(), depth: 1, runs: vec![run("Hope comes by hearing", &["Rom.10.17"], &["See Romans 10:17 and Heb. xi. 1; also Gen 1:1."]), run("see faith", &["section:2"], &[])], ..Default::default() },
        Section { title: "Faith".into(), depth: 1, runs: vec![run("Faith is the substance.", &[], &[])], ..Default::default() },
        Section { title: "Love".into(), depth: 0, runs: vec![run("The greatest.", &[], &[])], ..Default::default() },
    ];
    let meta: Vec<(String, String)> = [
        ("resource.id", "test.book"), ("resource.version", "1"), ("resource.title", "Sermons"), ("resource.language", "en"),
        ("license.spdx", "LicenseRef-public-domain"), ("license.permitted_uses", "display"), ("provenance.source", "t"), ("provenance.converter", "t"),
    ]
    .map(|(a, b)| (a.to_string(), b.to_string()))
    .to_vec();
    write_book(&sections, &meta, "sermons", &d.join("s.sheaf")).unwrap();

    let (lib, problems) = Library::open_dir(&d).unwrap();
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(lib.books.len(), 1);
    let toc = lib.book_contents(0).unwrap();
    let seen: Vec<(&str, &str, usize)> = toc.iter().map(|s| (s.key.as_str(), s.title.as_str(), s.depth)).collect();
    assert_eq!(seen, [("1", "Part I", 0), ("1.1", "Hope", 1), ("1.2", "Faith", 1), ("2", "Love", 0)]);

    // a part without text of its own shows its title
    let part = lib.book_text(&toc[0]).unwrap();
    assert_eq!((part[0].text.as_str(), part[0].block.as_deref()), ("Part I", Some("heading")));

    let hope = lib.book_text(&toc[1]).unwrap();
    assert_eq!(hope[0].place.map(|p| (p.book.osis, p.chapter, p.verse)), Some(("Rom", 10, Some(17))));
    assert_eq!(hope[1].entry.as_deref(), Some("1.2"), "a link to another section");
    assert!(hope[1].place.is_none());

    // stepping through, and the ends
    assert_eq!(lib.book_step(&toc[1], 1).unwrap().unwrap().title, "Faith");
    assert_eq!(lib.book_step(&toc[0], -1).unwrap(), None);
    assert_eq!(lib.book_step(&toc[3], 1).unwrap(), None);
    assert_eq!(lib.book_section(0, "2").unwrap().unwrap().title, "Love");
    assert!(lib.book_section(0, "9").unwrap().is_none());

    // references in a note become links where the library has the verse
    let parts = lib.note_parts(&hope[0].footnotes[0], hope[0].note_marks(0));
    let linked: Vec<(&str, bool)> = parts.iter().map(|p| (p.text.as_str(), p.place.is_some())).collect();
    assert_eq!(linked, [("See ", false), ("Romans 10:17", true), (" and ", false), ("Heb. xi. 1", true), ("; also Gen 1:1.", false)]);

    // cited elsewhere: by the text's references, and by those written in its notes
    let rom = sheaf_refs::book("Rom").unwrap();
    let g = lib.cited_in(rom, 10, 17, 17).unwrap();
    assert_eq!(g.len(), 1);
    assert_eq!((g[0].kind, g[0].title.as_str(), g[0].entries.len()), (TextKind::Book, "Sermons", 1));
    let c = lib.citations(&g[0], 0, 10).unwrap();
    assert!(matches!(&c[0].entry, TextEntry::Book(b) if b.section.key == "1.1"));
    assert_eq!((c[0].run, c[0].note), (Some(0), None));
    assert!(c[0].snippet.iter().any(|(t, m)| *m && t.contains("Hope comes by hearing")), "{:?}", c[0].snippet);
    let heb = sheaf_refs::book("Heb").unwrap();
    let g = lib.cited_in(heb, 11, 1, 1).unwrap();
    assert_eq!(g.len(), 1, "a reference only in a note counts");
    let c = lib.citations(&g[0], 0, 10).unwrap();
    assert_eq!((c[0].run, c[0].note), (Some(0), Some(0)), "at the word the note is on, in its first note");
    let snip: Vec<(&str, bool)> = c[0].snippet.iter().map(|(t, m)| (t.as_str(), *m)).collect();
    assert_eq!(snip, [("Note: ", false), ("See Romans 10:17 and ", false), ("Heb. xi. 1", true), ("; also Gen 1:1.", false)]);
    assert!(lib.cited_in(sheaf_refs::book("Gen").unwrap(), 2, 1, 1).unwrap().is_empty());

    // search: unified, and in one book; with and without the full-text index
    for indexed in [false, true] {
        if indexed {
            assert!(barley_core::library::ensure_search_index(&d).unwrap().is_empty());
        }
        let (lib, _) = Library::open_dir(&d).unwrap();
        let q = Query::parse("faith").unwrap();
        let groups = lib.search_texts(&q).unwrap();
        let g = groups.iter().find(|g| g.kind == TextKind::Book).expect("the book is searched");
        assert_eq!((g.title.as_str(), g.keys.clone()), ("Sermons", vec!["1.1".to_string(), "1.2".into()]), "indexed: {indexed}");
        assert_eq!(lib.search_book(0, &q).unwrap().as_ref(), Some(g));
        let hits = lib.text_hits(g, &q, 0, 10).unwrap();
        let TextEntry::Book(h) = &hits[1].entry else { panic!("a book hit") };
        assert_eq!((h.title.as_str(), h.section.title.as_str()), ("Sermons", "Faith"));
        assert_eq!(hits[1].snippet.iter().filter(|x| x.1).map(|x| x.0.trim()).collect::<Vec<_>>(), ["Faith"]);
        assert_eq!(lib.search_book(0, &Query::parse("hearing substance").unwrap()).unwrap(), None, "all the words, in one section");
    }
}

#[test]
fn devotionals_by_the_day() {
    let d = std::env::temp_dir().join(format!("barley-devotional-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let day = |title: &str, date: &str, part: Option<&str>| Section {
        title: title.into(),
        runs: vec![run(title, &[], &[])],
        day: Some(date.into()),
        day_part: part.map(String::from),
        ..Default::default()
    };
    let sections = vec![
        Section { title: "Preface".into(), runs: vec![run("Read one a day.", &[], &[])], ..Default::default() },
        day("January 1, Morning", "--01-01", Some("morning")),
        day("January 1, Evening", "--01-01", Some("evening")),
        day("February 28", "--02-28", None),
        day("February 29", "--02-29", None),
    ];
    let meta: Vec<(String, String)> = [
        ("resource.id", "test.daily"), ("resource.version", "1"), ("resource.title", "Daily"), ("resource.language", "en"),
        ("license.spdx", "LicenseRef-public-domain"), ("license.permitted_uses", "display"), ("provenance.source", "t"), ("provenance.converter", "t"),
    ]
    .map(|(a, b)| (a.to_string(), b.to_string()))
    .to_vec();
    write_book(&sections, &meta, "daily", &d.join("daily.sheaf")).unwrap();
    let (lib, _) = Library::open_dir(&d).unwrap();
    assert!(lib.is_devotional(0) && !lib.is_devotional(1));
    let on = |y, m, day| lib.devotionals_on(y, m, day).unwrap().into_iter().map(|(s, p)| (s.title, p)).collect::<Vec<_>>();
    assert_eq!(on(2027, 1, 1), [("January 1, Morning".to_string(), Some("morning".to_string())), ("January 1, Evening".into(), Some("evening".into()))]);
    assert!(on(2027, 1, 2).is_empty());
    assert_eq!(on(2027, 2, 28).len(), 2, "without a 29th, the 28th has both");
    assert_eq!(on(2028, 2, 28).len(), 1);
    assert_eq!(on(2028, 2, 29)[0].0, "February 29");
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn pictures_their_captions_and_the_cover() {
    use sheaf_import_commentary::{Picture, RunBuilder, write_book_with};
    let d = std::env::temp_dir().join(format!("barley-book-pics-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    // a real 2×3 PNG
    const PNG: &[u8] = &[
        0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x02, 0x00, 0x00, 0x00, 0x03, 0x08, 0x02, 0x00, 0x00, 0x00, 0xb8, 0xb4, 0x7a, 0x4f, 0x00, 0x00, 0x00, 0x12, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0xf8, 0xcf, 0xc0, 0x00, 0x42, 0x0c, 0x50, 0x0a, 0x00, 0x2c, 0xf0, 0x05, 0xfb, 0xa5, 0x22, 0x0a, 0x91, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
    ];
    let mut b = RunBuilder::default();
    b.text("Before.", &[], &[], None);
    b.begin_figure("plate");
    b.text("The gate", &[], &[], None);
    b.end_figure("A gate");
    b.text("After.", &[], &[], None);
    let sections = vec![Section { title: "One".into(), depth: 0, runs: b.take(), ..Default::default() }];
    let pics = vec![
        Picture { id: "plate".into(), alt: "A gate".into(), data: PNG.to_vec(), ..Default::default() },
        Picture { id: "front".into(), alt: "The cover".into(), data: PNG.to_vec(), ..Default::default() },
    ];
    let meta: Vec<(String, String)> = [
        ("resource.id", "test.pics"), ("resource.version", "1"), ("resource.title", "Pictures"), ("resource.language", "en"),
        ("license.spdx", "LicenseRef-public-domain"), ("license.permitted_uses", "display"), ("provenance.source", "t"), ("provenance.converter", "t"), ("resource.cover", "front"),
    ]
    .map(|(a, b)| (a.to_string(), b.to_string()))
    .to_vec();
    write_book_with(&sections, &pics, &meta, "pics", &d.join("p.sheaf")).unwrap();

    let (lib, problems) = Library::open_dir(&d).unwrap();
    assert!(problems.is_empty(), "{problems:?}");
    let toc = lib.book_contents(0).unwrap();
    let runs = lib.book_text(&toc[0]).unwrap();
    let seen: Vec<(&str, Option<&str>)> = runs.iter().map(|r| (r.text.as_str(), r.figure.as_deref())).collect();
    assert_eq!(seen, [("Before.", None), ("The gate", Some("plate")), ("After.", None)]);
    let e = &lib.books[0];
    let p = e.picture("plate").unwrap().expect("the picture");
    assert_eq!((p.width, p.height, p.alt.as_str(), p.data.as_slice()), (2, 3, "A gate", PNG));
    assert_eq!(e.cover().unwrap().expect("the cover").id, "front");
    assert!(e.picture("missing").unwrap().is_none());
}

#[test]
fn a_catechism_found_by_its_numbers() {
    use barley_core::ArticleLookup;
    use sheaf_import_commentary::RunBuilder;
    let d = std::env::temp_dir().join(format!("barley-book-articles-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let day = |n: u32, qs: &[(u32, &str)]| {
        let mut b = RunBuilder::default();
        b.text(&format!("{n}. Lord's Day."), &[], &[], Some("heading"));
        for (q, text) in qs {
            b.brk("par");
            b.begin_span("article", &q.to_string());
            b.text(&format!("{q}. {text}?"), &[], &[], Some("question"));
            b.brk("par");
            b.text("The answer.", &[], &[], Some("answer"));
            b.end_span("article");
        }
        Section { title: format!("Lord's Day {n}"), depth: 0, runs: b.take(), article: Some(format!("LD {n}")), ..Default::default() }
    };
    let sections = vec![day(1, &[(1, "What is thy only comfort"), (2, "How many things")]), day(2, &[(3, "Whence knowest thou thy misery")])];
    let meta: Vec<(String, String)> = [
        ("resource.id", "test.hc"), ("resource.version", "1"), ("resource.title", "The Heidelberg Catechism"), ("resource.abbreviation", "HC"), ("resource.language", "en"),
        ("license.spdx", "LicenseRef-public-domain"), ("license.permitted_uses", "display"), ("provenance.source", "t"), ("provenance.converter", "t"),
    ]
    .map(|(a, b)| (a.to_string(), b.to_string()))
    .to_vec();
    write_book(&sections, &meta, "hc", &d.join("hc.sheaf")).unwrap();
    let (lib, problems) = Library::open_dir(&d).unwrap();
    assert!(problems.is_empty(), "{problems:?}");
    let found = |s: &str| match lib.find_article(s).unwrap() {
        ArticleLookup::Found(h) => {
            let toc = lib.book_contents(h.book).unwrap();
            let s = toc.iter().find(|s| s.key == h.key).unwrap();
            let runs = lib.book_text(s).unwrap();
            (h.label, runs[h.run].text.clone(), runs[h.run].block.clone())
        }
        other => panic!("{s}: {other:?}"),
    };
    assert_eq!(found("HC 2"), ("HC 2".into(), "2. How many things?".into(), Some("question".into())));
    assert_eq!(found("hc q. 3").1, "3. Whence knowest thou thy misery?", "case, Q and full stops don't matter");
    assert_eq!(found("HC LD2").1, "2. Lord's Day.");
    assert_eq!(found("HC ld 1").0, "HC LD 1");
    assert!(matches!(lib.find_article("HC 4").unwrap(), ArticleLookup::Missing(_)), "never a neighbouring question");
    assert!(matches!(lib.find_article("HC 1.2").unwrap(), ArticleLookup::Missing(_)), "1.2 is not 12, nor 1 or 2");
    assert_eq!(found("HC 3.").1, "3. Whence knowest thou thy misery?", "a full stop after the number");
    assert_eq!(lib.find_article("John 3:16").unwrap(), ArticleLookup::NotABook);
    assert_eq!(lib.find_article("HC").unwrap(), ArticleLookup::NotABook);
    assert_eq!(lib.find_article("HC comfort").unwrap(), ArticleLookup::NotABook, "words after it are a search");
    assert_eq!(lib.find_article("HCX 1").unwrap(), ArticleLookup::NotABook);
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn marked_notes() {
    use sheaf_import_commentary::NoteMark;
    let d = std::env::temp_dir().join(format!("barley-book-marks-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let mut w = Writer::create(d.join("b.sheaf")).unwrap();
    for (k, v) in [
        ("resource.id", "test.bible"), ("resource.version", "1"), ("resource.title", "Bible"), ("resource.profile", "bible"), ("resource.language", "en"),
        ("resource.versification", "bible.kjv"), ("license.spdx", "CC0-1.0"), ("license.permitted_uses", "display"), ("provenance.source", "t"), ("provenance.converter", "t"),
    ] {
        w.set_meta(k, v).unwrap();
    }
    w.add_scheme("bible.kjv", "bible", "KJV").unwrap();
    w.add_stream("main", "", "").unwrap();
    for r in ["John.1.1", "Rom.10.17"] {
        let p = w.push_token("main", "word", " ").unwrap();
        w.add_verse("bible.kjv", &parse_verse(r).unwrap(), p, p).unwrap();
    }
    w.finish().unwrap();

    // "Augustine, De Civ. Dei xv. 2: ὁ λόγος (cf. ver. 1, Rom. x. 17)."
    let note = "Augustine, De Civ. Dei xv. 2: ὁ λόγος (cf. ver. 1, Rom. x. 17).";
    let at = |s: &str| note[..note.find(s).unwrap()].chars().count();
    let n = |s: &str| s.chars().count();
    let mark = |layer, s: &str, value: &str| NoteMark { layer, start: at(s), len: n(s), value: value.into() };
    let marks = vec![
        mark("style", "De Civ. Dei", "i"),
        mark("lang", "ὁ λόγος", "grc"),
        mark("style", "λόγος", "b"),
        // the note marks "ver. 1" as John 1:1; "Rom. x. 17" is found in its words
        mark("ref", "ver. 1", "John.1.1"),
    ];
    let r = Run { text: "word".into(), space: true, footnotes: vec![note.into(), "plain, Rom. x. 17".into()], note_marks: vec![marks], ..Run::default() };
    let sections = vec![Section { title: "One".into(), depth: 0, runs: vec![r], ..Default::default() }];
    let meta: Vec<(String, String)> = [
        ("resource.id", "test.book"), ("resource.version", "1"), ("resource.title", "Notes"), ("resource.language", "en"),
        ("license.spdx", "LicenseRef-public-domain"), ("license.permitted_uses", "display"), ("provenance.source", "t"), ("provenance.converter", "t"),
    ]
    .map(|(a, b)| (a.to_string(), b.to_string()))
    .to_vec();
    write_book(&sections, &meta, "book", &d.join("s.sheaf")).unwrap();

    let (lib, problems) = Library::open_dir(&d).unwrap();
    assert!(problems.is_empty(), "{problems:?}");
    let toc = lib.book_contents(0).unwrap();
    let runs = lib.book_text(&toc[0]).unwrap();
    assert_eq!(runs[0].footnotes.len(), 2);
    assert_eq!(runs[0].note_marks(0).len(), 4);
    assert!(runs[0].note_marks(1).is_empty(), "the second note has no marks");

    let parts = lib.note_parts(&runs[0].footnotes[0], runs[0].note_marks(0));
    type Seen<'a> = (&'a str, bool, bool, Option<&'a str>, Option<(&'a str, u32, Option<u32>)>);
    let seen: Vec<Seen> = parts.iter().map(|p| (p.text.as_str(), p.italic, p.bold, p.lang.as_deref(), p.place.map(|p| (p.book.osis, p.chapter, p.verse)))).collect();
    assert_eq!(
        seen,
        [
            ("Augustine, ", false, false, None, None),
            ("De Civ. Dei", true, false, None, None),
            (" xv. 2: ", false, false, None, None),
            ("ὁ ", false, false, Some("grc"), None),
            ("λόγος", false, true, Some("grc"), None),
            (" (cf. ", false, false, None, None),
            ("ver. 1", false, false, None, Some(("John", 1, Some(1)))),
            (", ", false, false, None, None),
            ("Rom. x. 17", false, false, None, Some(("Rom", 10, Some(17)))),
            (").", false, false, None, None),
        ]
    );
    assert_eq!(parts.iter().map(|p| p.text.as_str()).collect::<String>(), note, "nothing lost or doubled");
    let plain = lib.note_parts(&runs[0].footnotes[1], runs[0].note_marks(1));
    assert_eq!(plain.iter().filter(|p| p.place.is_some()).count(), 1);
    let _ = std::fs::remove_dir_all(&d);
}
