//! Retrieval, the prompt and the checker on a small library written here.

use barley_ai::{Ask, QuoteFound, SourceKind, check, parse_passage, prompt, retrieve};
use barley_core::Library;
use sheaf_core::{LayerDef, LayerKind, Writer};
use sheaf_refs::parse_verse;

fn meta(w: &mut Writer, id: &str, abbrev: &str, title: &str, profile: &str, vers: &str, uses: &str) {
    for (k, v) in [
        ("resource.id", id),
        ("resource.version", "1"),
        ("resource.title", title),
        ("resource.abbreviation", abbrev),
        ("resource.profile", profile),
        ("resource.language", "en"),
        ("resource.versification", vers),
        ("license.spdx", "CC0-1.0"),
        ("license.permitted_uses", uses),
        ("provenance.source", "t"),
        ("provenance.converter", "t"),
    ] {
        w.set_meta(k, v).unwrap();
    }
}

const ALL: &str = "display,redistribute,modify,commercial,ai-ingest";

fn bible(path: &std::path::Path, id: &str, abbrev: &str, title: &str, uses: &str, verses: &[(&str, &str)]) {
    let mut w = Writer::create(path).unwrap();
    meta(&mut w, id, abbrev, title, "bible", "bible.kjv", uses);
    w.add_scheme("bible.kjv", "bible", "KJV").unwrap();
    w.add_stream("main", "", "").unwrap();
    for (r, text) in verses {
        let words: Vec<&str> = text.split(' ').collect();
        let mut first = None;
        let mut last = 0;
        for word in &words {
            let p = w.push_token("main", word, " ").unwrap();
            first.get_or_insert(p);
            last = p;
        }
        w.add_verse("bible.kjv", &parse_verse(r).unwrap(), first.unwrap(), last).unwrap();
    }
    w.finish().unwrap();
}

fn commentary(path: &std::path::Path, id: &str, abbrev: &str, title: &str, uses: &str, notes: &[(&str, &str)]) {
    let mut w = Writer::create(path).unwrap();
    meta(&mut w, id, abbrev, title, "commentary", &format!("commentary.{id}"), uses);
    w.set_meta("text.tokens", "run").unwrap();
    w.add_scheme(&format!("commentary.{id}"), "commentary", "").unwrap();
    w.add_scheme("bible.kjv", "bible", "KJV").unwrap();
    w.add_stream("main", "", "").unwrap();
    w.add_layer(&LayerDef { id: "passage", kind: LayerKind::SpanAttr, search: false, value_scheme: None, description: "", license: None, attribution: None }).unwrap();
    for (i, (key, text)) in notes.iter().enumerate() {
        let p = w.push_token("main", text, "").unwrap();
        w.add_span_attr("passage", p, p, &format!("bible.kjv:{key}")).unwrap();
        w.add_unit(&format!("commentary.{id}"), key, i as u32 + 1, p, p).unwrap();
    }
    w.finish().unwrap();
}

fn library(tag: &str) -> Library {
    let d = std::env::temp_dir().join(format!("barley-ai-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let rev = [
        ("Rev.20.1", "And I saw an angel come down from heaven."),
        ("Rev.20.2", "And he laid hold on the dragon, and bound him a thousand years."),
        ("Rev.20.3", "And cast him into the bottomless pit."),
    ];
    bible(&d.join("a.sheaf"), "t.kjv", "KJV", "King James (Authorized) Version", ALL, &rev);
    bible(&d.join("b.sheaf"), "t.closed", "CLOSED", "A Bible Not For AI", "display", &rev);
    let long = format!(
        "Satan bound. The key of the bottomless pit is now in other hands. {} As seven implies universality, so a thousand implies perfection. The rest follows.",
        "The chain was great and strong and heavy. ".repeat(60)
    );
    commentary(&d.join("c.sheaf"), "jfb", "JFB", "Jamieson Fausset Brown Bible Commentary", ALL, &[("Rev.20", "The chapter in brief."), ("Rev.20.1", "The angel is Christ."), ("Rev.20.2", &long), ("Rev.20.3", "Verse 3. No JFB text on this verse.")]);
    commentary(&d.join("d.sheaf"), "wesley", "Wesley", "John Wesley's Notes on the Bible", "display,ai-ingest", &[("Rev.20", "Wesley's introduction to the chapter.")]);
    commentary(&d.join("e.sheaf"), "closedc", "CC", "A Closed Commentary", "display,redistribute", &[("Rev.20.2", "Not to be given to a model.")]);
    let (lib, problems) = Library::open_dir(&d).unwrap();
    assert!(problems.is_empty(), "{problems:?}");
    lib
}

fn index(lib: &Library, abbrev: &str) -> usize {
    lib.entries.iter().position(|e| e.abbrev == abbrev).unwrap()
}

#[test]
fn passages_are_parsed_strictly() {
    assert_eq!(parse_passage("John 3:3-8").unwrap().label(), "John 3:3-8");
    assert_eq!(parse_passage("John 3:16").unwrap().verses, Some((16, 16)));
    assert_eq!(parse_passage("Ps 23:1\u{2013}4").unwrap().label(), "Psalms 23:1-4");
    assert_eq!(parse_passage("John 3").unwrap().verses, None);
    assert!(parse_passage("John 3:8-3").is_err(), "backwards");
    assert!(parse_passage("John 3:36-4:2").is_err(), "across chapters");
    assert!(parse_passage("Hezekiah 3:3").is_err(), "never a guessed book");
}

#[test]
fn sources_come_from_resources_that_allow_ai_use() {
    let lib = library("allow");
    let bibles = [index(&lib, "KJV"), index(&lib, "CLOSED")];
    let ask = Ask { passage: Some(parse_passage("Rev 20:1-3").unwrap()), question: "Are the thousand years to be taken literally?", bibles: &bibles, commentaries: None, budget: 3000, server: false, words: false };
    let ctx = retrieve(&lib, &ask).unwrap();
    let list: Vec<(usize, &str, &str)> = ctx.sources.iter().map(|s| (s.n, s.abbrev.as_str(), s.label.as_str())).collect();
    // the Bible; JFB's notes on the verses, the one on the question's words
    // first, its chapter introduction left out, its placeholder skipped;
    // Wesley's introduction, since it has nothing on the verses
    assert_eq!(list, [(1, "KJV", "Revelation 20:1-3"), (2, "JFB", "Revelation 20:2"), (3, "Wesley", "Revelation 20"), (4, "JFB", "Revelation 20:1")]);
    assert!(matches!(ctx.sources[0].kind, SourceKind::Bible { .. }));
    assert!(ctx.sources[0].text.starts_with("1 And I saw an angel"), "{}", ctx.sources[0].text);
    // what's left out is said, not hidden
    let out: Vec<&str> = ctx.left_out.iter().map(|l| l.title.as_str()).collect();
    assert_eq!(out, ["A Bible Not For AI", "A Closed Commentary"]);
    assert!(ctx.left_out.iter().all(|l| l.reason.contains("licence")));
    assert!(!ctx.sources.iter().any(|s| s.text.contains("Not to be given")));
    // the long note keeps its opening and the sentence that answers
    let jfb = &ctx.sources[1].text;
    assert!(jfb.starts_with("Satan bound.") && jfb.contains("a thousand implies perfection.") && jfb.contains(" … "), "{jfb}");
    assert!(jfb.len() <= 1800, "{}", jfb.len());

    // chosen commentaries only; a Bible that isn't there is an error
    let only = [lib.commentaries.iter().position(|c| c.abbrev == "Wesley").unwrap()];
    let ctx = retrieve(&lib, &Ask { commentaries: Some(&only), ..ask.clone() }).unwrap();
    assert_eq!(ctx.sources.iter().map(|s| s.abbrev.as_str()).collect::<Vec<_>>(), ["KJV", "Wesley"]);
    assert!(retrieve(&lib, &Ask { bibles: &[99], ..ask.clone() }).is_err());

    // to a model on a server, only what may be passed on: Wesley's licence
    // allows AI use but not passing the text on
    let srv = retrieve(&lib, &Ask { server: true, ..ask.clone() }).unwrap();
    assert_eq!(srv.sources.iter().map(|s| s.abbrev.as_str()).collect::<Vec<_>>(), ["KJV", "JFB", "JFB"]);
    let wesley = srv.left_out.iter().find(|l| l.title.contains("Wesley")).unwrap();
    assert_eq!(wesley.reason, "its licence doesn't allow sending its text to a server");

    // the prompt numbers them with their kind and full title
    let p = prompt(&ctx, " What is the chain? ");
    assert!(p.user.starts_with("Sources:\n\n[1] Bible: King James (Authorized) Version, Revelation 20:1-3:\n1 And I saw"), "{}", p.user);
    assert!(p.user.contains("[2] Commentary: John Wesley's Notes on the Bible, Revelation 20:\n"));
    assert!(p.user.ends_with("Question about Revelation 20:1-3: What is the chain?"));
    assert!(p.system.contains("cite the sources it is based on by number"));
}

#[test]
fn answers_are_checked_against_their_sources() {
    let lib = library("check");
    let bibles = [index(&lib, "KJV")];
    let ask = Ask { passage: Some(parse_passage("Rev 20:1-3").unwrap()), question: "Are the thousand years to be taken literally?", bibles: &bibles, commentaries: None, budget: 3000, server: false, words: false };
    let ctx = retrieve(&lib, &ask).unwrap();

    let c = check(
        "The dragon was \u{201c}bound him a thousand years\u{201d} [1]. A thousand implies perfection [2]. \
         Wesley says the angel is Christ [4]. It was a literal thousand years. Some say more [9].",
        &ctx,
    );
    assert_eq!(c.sentences.len(), 5);
    assert_eq!(c.cited(), [1, 2, 4]);
    assert_eq!(c.bad_citations(), [9], "a citation to no source is an error");
    assert_eq!(c.uncited(), 2, "a sentence citing only a missing source cites nothing");
    assert_eq!(c.sentences[0].quotes[0].found, QuoteFound::Cited(1));
    assert_eq!(c.sentences[2].misnamed, ["Wesley"], "[4] is JFB");
    assert!(!c.declined);
    assert_eq!(c.strict().unwrap(), "The dragon was \u{201c}bound him a thousand years\u{201d} [1]. A thousand implies perfection [2].");

    // a quotation found only in another source, or nowhere
    let c = check("He bound him \u{201c}the angel is Christ\u{201d} [1]. It says \u{201c}a thousand happy golden years\u{201d} [1].", &ctx);
    assert_eq!(c.sentences[0].quotes[0].found, QuoteFound::Other(4));
    assert_eq!(c.sentences[1].quotes[0].found, QuoteFound::Nowhere);
    assert_eq!(c.strict(), None, "nothing sound is left");

    // naming a work correctly is fine; declining is recognised
    let c = check("The King James Version says he was bound [1].", &ctx);
    assert!(c.sentences[0].misnamed.is_empty());
    let c = check("The King James Version says he was bound [2].", &ctx);
    assert_eq!(c.sentences[0].misnamed, ["KJV"]);
    assert!(check("The sources here don\u{2019}t answer that.", &ctx).declined);
    // a trailing citation after the full stop counts for the sentence
    let c = check("He was bound. [1] The pit was sealed [1].", &ctx);
    assert_eq!((c.sentences.len(), c.uncited()), (2, 0));
}

#[test]
fn support_and_the_verifier_prompt() {
    let lib = library("support");
    let bibles = [index(&lib, "KJV")];
    let ask = Ask { passage: Some(parse_passage("Rev 20:1-3").unwrap()), question: "Are the thousand years to be taken literally?", bibles: &bibles, commentaries: None, budget: 3000, server: false, words: false };
    let ctx = retrieve(&lib, &ask).unwrap();
    let c = check("He laid hold on the dragon and bound him [1]. Seven implies universality and a thousand perfection [1].", &ctx);
    let s0 = c.sentences[0].support.unwrap();
    let s1 = c.sentences[1].support.unwrap();
    assert!(s0 > 0.9 && s1 < 0.5, "{s0} {s1}");
    assert_eq!(c.sentences[1].elsewhere.map(|e| e.0), Some(2), "JFB [2] says it");
    assert!(!c.sentences[0].weakly_supported() && c.sentences[1].weakly_supported());
    let p = barley_ai::verify_prompt(&ctx, &c.sentences[1]);
    assert!(p.user.starts_with("Sources cited:\n\n[1] Bible: King James"), "{}", p.user);
    assert!(p.user.contains("Sentence: Seven implies universality and a thousand perfection.\n"), "{}", p.user);
    assert_eq!((barley_ai::verdict(" yes."), barley_ai::verdict("NO"), barley_ai::verdict("Maybe")), (Some(true), Some(false), None));
}

/// A model that writes what it is given, a few characters at a time.
struct Scripted(&'static str);

impl barley_ai::Model for Scripted {
    fn write(&self, p: &barley_ai::Prompt, max: usize, on_text: &mut dyn FnMut(&str) -> barley_ai::Flow) -> Result<barley_ai::Written, String> {
        assert!(p.user.contains("[1] Bible: King James"), "the prompt has the sources");
        let mut ended = barley_ai::Ended::Done;
        let chars: Vec<char> = self.0.chars().collect();
        let mut text = String::new();
        for (n, piece) in chars.chunks(7).enumerate() {
            if n >= max {
                ended = barley_ai::Ended::Limit;
                break;
            }
            let piece: String = piece.iter().collect();
            text.push_str(&piece);
            if on_text(&piece) == barley_ai::Flow::Stop {
                ended = barley_ai::Ended::Stopped;
                break;
            }
        }
        Ok(barley_ai::Written { text, ended, prompt_tokens: 100, written_tokens: 10, prompt_ms: 1.0, write_ms: 1.0 })
    }
}

#[test]
fn a_model_is_asked_stopped_when_it_loops_and_checked() {
    let lib = library("ask");
    let bibles = [index(&lib, "KJV")];
    let a = Ask { passage: Some(parse_passage("Rev 20:1-3").unwrap()), question: "Are the thousand years to be taken literally?", bibles: &bibles, commentaries: None, budget: 3000, server: false, words: false };
    let ctx = retrieve(&lib, &a).unwrap();

    let mut seen = vec![];
    let ans = barley_ai::ask(&Scripted("The dragon was bound a thousand years [1]. A thousand implies perfection [2]."), &ctx, a.question, &mut |t| {
        seen.push(t.to_string());
        barley_ai::Flow::Continue
    })
    .unwrap();
    assert_eq!(ans.written.ended, barley_ai::Ended::Done);
    assert_eq!(seen.last().unwrap(), &ans.written.text, "the reader sees the whole answer as it grows");
    assert!(seen.windows(2).all(|w| w[1].starts_with(&w[0])));
    assert_eq!(ans.checked.cited(), [1, 2]);

    // a loop is cut where the repeated sentence begins
    let looping = "A thousand implies perfection in good or evil [2]. A thousand implies perfection in good or evil [2]. A thousand";
    let ans = barley_ai::ask(&Scripted(looping), &ctx, a.question, &mut |_| barley_ai::Flow::Continue).unwrap();
    assert_eq!(ans.written.ended, barley_ai::Ended::Repeating);
    assert_eq!(ans.written.text, "A thousand implies perfection in good or evil [2].");

    // the reader stops it
    let ans = barley_ai::ask(&Scripted("The dragon was bound a thousand years [1]. More follows here."), &ctx, a.question, &mut |t| {
        if t.len() > 20 { barley_ai::Flow::Stop } else { barley_ai::Flow::Continue }
    })
    .unwrap();
    assert_eq!(ans.written.ended, barley_ai::Ended::Stopped);
}

#[test]
fn the_words_asked_about_bring_their_lexicon_entries_and_dictionary_articles() {
    let d = std::env::temp_dir().join(format!("barley-ai-words-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    // John 3:16, its words tagged with Strong's numbers
    let mut w = Writer::create(d.join("kjv.sheaf")).unwrap();
    meta(&mut w, "t.kjv", "KJV", "King James Version", "bible", "bible.kjv", ALL);
    w.add_scheme("bible.kjv", "bible", "KJV").unwrap();
    w.add_stream("main", "", "text").unwrap();
    w.add_layer(&LayerDef { id: "strongs", kind: LayerKind::TokenCol, search: true, value_scheme: None, description: "", license: None, attribution: None }).unwrap();
    let mut first = None;
    let mut last = 0;
    for (word, s) in [("For", ""), ("God", "G2316"), ("so", ""), ("loved", "G25"), ("the", ""), ("world,", "G2889")] {
        let p = w.push_token("main", word, " ").unwrap();
        if !s.is_empty() {
            w.add_token_value("strongs", p, 0, s).unwrap();
        }
        first.get_or_insert(p);
        last = p;
    }
    w.add_verse("bible.kjv", &parse_verse("John.3.16").unwrap(), first.unwrap(), last).unwrap();
    w.finish().unwrap();
    // a Greek lexicon
    let src = d.join("src");
    std::fs::create_dir_all(&src).unwrap();
    let tb = src.join("TBESG - sample.txt");
    std::fs::write(
        &tb,
        "h\n\neStrong\tdStrong\tuStrong\tWord\tTransliteration\tMorph\tGloss\tMeaning\n\
G0025\tG0025 =\tG0025\tἀγαπάω\tagapaō\tG:V\tto love\t<b>to love</b>, to regard with strong affection.\n\
G2889\tG2889 =\tG2889\tκόσμος\tkosmos\tG:N-M\tworld\tthe ordered universe; the world of men.\n",
    )
    .unwrap();
    sheaf_import_stepbible::lexicon::import_lexicon(&sheaf_import_stepbible::lexicon::LexiconSource { tbes: &tb, revision: "t", hebrew_strongs: None }, &d.join("tbesg.sheaf")).unwrap();
    std::fs::remove_dir_all(&src).unwrap();
    // a dictionary that may not be sent to a server: an article in prose,
    // and one that is only a list of references
    let mut w = Writer::create(d.join("dict.sheaf")).unwrap();
    meta(&mut w, "t.dict", "DICT", "A Bible Dictionary", "dictionary", "dictionary.t", "display,ai-ingest");
    w.set_meta("text.tokens", "run").unwrap();
    w.add_scheme("dictionary.t", "dictionary", "").unwrap();
    w.add_stream("main", "", "").unwrap();
    w.add_layer(&LayerDef { id: "headword", kind: LayerKind::SpanAttr, search: false, value_scheme: None, description: "", license: None, attribution: None }).unwrap();
    for (i, (key, word, text)) in [
        ("LOVE", "Love", "Love is the affection that moves God toward his creatures; the gospel shows it in the gift of his Son for the world."),
        ("WORLD", "World", "Joh 1:9; 3:16, 17; 4:42; 6:33; 8:12; 9:5; 12:46, 47; 17:21, 23; 1Jo 2:2; 4:9, 14."),
    ]
    .into_iter()
    .enumerate()
    {
        let p = w.push_token("main", text, "").unwrap();
        w.add_span_attr("headword", p, p, word).unwrap();
        w.add_unit("dictionary.t", key, i as u32 + 1, p, p).unwrap();
    }
    w.finish().unwrap();

    let (lib, problems) = Library::open_dir(&d).unwrap();
    assert!(problems.is_empty(), "{problems:?}");
    let bibles = [index(&lib, "KJV")];
    let ask = Ask { passage: Some(parse_passage("John 3:16").unwrap()), question: "What does it mean that God loved the world?", bibles: &bibles, commentaries: None, budget: 3000, server: false, words: true };
    let ctx = retrieve(&lib, &ask).unwrap();
    let list: Vec<(&str, &str, &str)> = ctx.sources.iter().map(|s| (s.kind.name(), s.abbrev.as_str(), s.label.as_str())).collect();
    // "loved" and "world" in the passage, in the question's order; the
    // dictionary's prose article, not its list of references
    assert_eq!(list, [("Bible", "KJV", "John 3:16"), ("Lexicon", "TBESG", "G25 ἀγαπάω agapaō"), ("Lexicon", "TBESG", "G2889 κόσμος kosmos"), ("Dictionary", "DICT", "Love")]);
    assert!(ctx.sources[1].text.starts_with("G25 ἀγαπάω agapaō, \"to love\", the word behind \"loved\" in KJV. to love, to regard with strong affection."), "{}", ctx.sources[1].text);
    assert!(matches!(&ctx.sources[1].kind, SourceKind::Lexicon { key, .. } if key == "G25"));
    assert!(ctx.sources[3].text.contains("the gift of his Son"));
    let p = prompt(&ctx, ask.question);
    assert!(p.user.contains("[2] Lexicon: ") && p.user.contains("[4] Dictionary: A Bible Dictionary, Love:"), "{}", p.user);

    // asked without them, as before
    let plain = retrieve(&lib, &Ask { words: false, ..ask.clone() }).unwrap();
    assert_eq!(plain.sources.len(), 1);
    // to a server: the dictionary that may not be passed on is left out, and said to be
    let srv = retrieve(&lib, &Ask { server: true, ..ask.clone() }).unwrap();
    assert!(srv.sources.iter().all(|s| s.abbrev != "DICT"));
    assert!(srv.left_out.iter().any(|l| l.title == "A Bible Dictionary" && l.reason.contains("server")), "{:?}", srv.left_out);
    // a question naming no word of the passage brings no lexicon entry
    let none = retrieve(&lib, &Ask { question: "What does it mean, and to whom?", ..ask.clone() }).unwrap();
    assert!(none.sources.iter().all(|s| s.kind.name() != "Lexicon"));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_question_about_the_whole_bible_finds_its_verses() {
    let d = std::env::temp_dir().join(format!("barley-ai-topic-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    bible(
        &d.join("kjv.sheaf"),
        "t.kjv",
        "KJV",
        "King James Version",
        ALL,
        &[
            ("Gen.50.17", "forgive the trespass of thy brethren"),
            ("Exod.10.17", "forgive I pray thee my sin only this once"),
            ("Exod.32.32", "if thou wilt forgive their sin and if not blot me"),
            ("Exod.34.7", "forgiving iniquity and transgression and sin"),
            ("Ps.32.1", "Blessed is he whose transgression is forgiven"),
            ("Ps.86.5", "thou Lord art good and ready to forgive"),
            ("Matt.6.12", "And forgive us our debts as we forgive our debtors"),
            ("Matt.6.14", "For if ye forgive men their trespasses your heavenly Father will also forgive you"),
            ("Matt.6.15", "But if ye forgive not men their trespasses neither will your Father forgive your trespasses"),
            ("Eph.4.32", "forgiving one another even as God for Christ's sake hath forgiven you"),
            ("1John.1.9", "he is faithful and just to forgive us our sins"),
            ("John.1.1", "In the beginning was the Word"),
        ],
    );
    let (lib, problems) = Library::open_dir(&d).unwrap();
    assert!(problems.is_empty(), "{problems:?}");
    let bibles = [index(&lib, "KJV")];
    let ask = Ask { passage: None, question: "What does the Bible say about forgiveness?", bibles: &bibles, commentaries: None, budget: 3000, server: false, words: true };
    let ctx = retrieve(&lib, &ask).unwrap();
    assert_eq!(ctx.about(), "the whole Bible");
    // "others" is no topic
    let others = retrieve(&lib, &Ask { question: "What does the Bible say about forgiving others?", ..ask.clone() }).unwrap();
    assert_eq!(others.sources.iter().map(|s| s.label.as_str()).collect::<Vec<_>>(), ctx.sources.iter().map(|s| s.label.as_str()).collect::<Vec<_>>());
    let labels: Vec<&str> = ctx.sources.iter().map(|s| s.label.as_str()).collect();
    // every form of the word; the verses saying it most often, then the
    // shortest; two from a book at most; in Bible order
    assert_eq!(labels, ["Genesis 50:17", "Exodus 10:17", "Exodus 34:7", "Psalms 32:1", "Psalms 86:5", "Matthew 6:12", "Matthew 6:14", "Ephesians 4:32"]);
    assert!(matches!(&ctx.sources[6].kind, SourceKind::Bible { passage, .. } if passage.label() == "Matthew 6:14"));
    assert!(prompt(&ctx, ask.question).user.contains("Question about the whole Bible: What does the Bible say about forgiveness?"));
    // nothing to look for is said, not guessed at
    let err = retrieve(&lib, &Ask { question: "What does the Bible teach?", ..ask.clone() }).unwrap_err();
    assert!(err.to_string().contains("Say what to look for"), "{err}");
    // words no verse has: said, with what was looked for
    let err = retrieve(&lib, &Ask { question: "What does the Bible say about creation?", ..ask.clone() }).unwrap_err();
    assert!(err.to_string().contains("No verse in KJV has creat*"), "{err}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_verse_found_that_asks_comes_with_the_verse_that_answers() {
    let d = std::env::temp_dir().join(format!("barley-ai-asks-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    bible(
        &d.join("kjv.sheaf"),
        "t.kjv",
        "KJV",
        "King James Version",
        ALL,
        &[
            ("Matt.18.21", "Then came Peter to him, and said, Lord, how oft shall my brother sin against me, and I forgive him? till seven times?"),
            ("Matt.18.22", "Jesus saith unto him, I say not unto thee, Until seven times: but, Until seventy times seven."),
            ("Luke.5.21", "Who can forgive sins, but God alone?"),
        ],
    );
    let (lib, problems) = Library::open_dir(&d).unwrap();
    assert!(problems.is_empty(), "{problems:?}");
    let bibles = [index(&lib, "KJV")];
    let ask = Ask { passage: None, question: "How often should we forgive?", bibles: &bibles, commentaries: None, budget: 3000, server: false, words: true };
    let ctx = retrieve(&lib, &ask).unwrap();
    let got: Vec<(&str, &str)> = ctx.sources.iter().map(|s| (s.label.as_str(), s.text.as_str())).collect();
    // Peter's question brings Jesus's answer, which doesn't say "forgive";
    // a question that ends its chapter comes alone
    assert_eq!(got.len(), 2, "{got:?}");
    assert_eq!(got[0].0, "Matthew 18:21-22");
    assert!(got[0].1.contains("seventy times seven"), "{}", got[0].1);
    assert_eq!(got[1].0, "Luke 5:21");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_follow_up_keeps_the_sources_numbered_and_finds_more() {
    let lib = library("follow");
    let bibles = [index(&lib, "KJV")];
    let ask = Ask { passage: Some(parse_passage("Rev 20:1-3").unwrap()), question: "Who comes down from heaven?", bibles: &bibles, commentaries: None, budget: 3000, server: false, words: false };
    let first = retrieve(&lib, &ask).unwrap();
    let jfb_first = first.sources.iter().find(|s| s.label == "Revelation 20:2").unwrap().text.clone();
    assert!(!jfb_first.contains("a thousand implies perfection"), "cut for the first question: {jfb_first}");
    let answered = check("An angel comes down from heaven [1].", &first);
    let earlier = [barley_ai::Turn::from_answer("Who comes down from heaven?", &answered)];

    let next = barley_ai::follow_up(&lib, &Ask { question: "Are the thousand years literal?", ..ask.clone() }, &earlier, &first).unwrap();
    // every earlier source keeps its number
    for s in &first.sources {
        let again = next.source(s.n).unwrap();
        assert_eq!((again.abbrev.as_str(), again.label.as_str()), (s.abbrev.as_str(), s.label.as_str()));
    }
    assert!(next.sources.iter().enumerate().all(|(i, s)| s.n == i + 1), "numbered without gaps");
    // the long note is cut again for the whole conversation
    let jfb = &next.sources.iter().find(|s| s.label == "Revelation 20:2").unwrap().text;
    assert!(jfb.contains("a thousand implies perfection."), "{jfb}");
    // the prompt gives the conversation, then the new question
    let p = barley_ai::prompt_with(&next, &earlier, "Are the thousand years literal?");
    assert!(p.user.contains("Question: Who comes down from heaven?\nAnswer: An angel comes down from heaven [1]."), "{}", p.user);
    assert!(p.user.ends_with("New question about Revelation 20:1-3: Are the thousand years literal?"));
}
