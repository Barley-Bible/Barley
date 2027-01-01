//! The real app, driven headlessly: taps, typing and what appears on screen.
//! Uses a small synthetic library so the tests need no downloaded data.

use std::path::{Path, PathBuf};

use barley::{AppProps, Start, headless_document};
use blitz_test_harness::Harness;
use dioxus_native::DioxusDocument;
use dioxus_native::prelude::keyboard_types::{Key, NamedKey};
use sheaf_core::{LayerDef, LayerKind, Writer};
use sheaf_refs::parse_verse;

fn dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("barley-ui-{tag}-{}", std::process::id()));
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

fn verse(w: &mut Writer, scheme: &str, r: &str, words: &[(&str, &str)]) -> Vec<i64> {
    let ps: Vec<i64> = words
        .iter()
        .map(|(t, s)| {
            let p = w.push_token("main", t, " ").unwrap();
            if !s.is_empty() {
                w.add_token_value("strongs", p, 0, s).unwrap();
            }
            p
        })
        .collect();
    w.add_verse(scheme, &parse_verse(r).unwrap(), ps[0], *ps.last().unwrap()).unwrap();
    ps
}

fn layer(id: &str) -> LayerDef<'_> {
    LayerDef { id, kind: LayerKind::TokenCol, search: true, value_scheme: None, description: "", license: None, attribution: None }
}

/// A test library in its own folder, so what the app keeps beside it
/// (reading place, notes, settings) stays with this test.
fn library(tag: &str) -> PathBuf {
    let d = dir(tag).join("library");
    std::fs::create_dir_all(&d).unwrap();
    let mut w = Writer::create(d.join("orig.sheaf")).unwrap();
    meta(&mut w, "test.orig", "hbo", "bible.x", &[("refmap.bible.x.bible.kjv.default", "identity"), ("text.direction", "rtl")]);
    w.add_scheme("bible.x", "bible", "X").unwrap();
    w.add_scheme("bible.kjv", "bible", "KJV").unwrap();
    w.add_stream("main", "", "text").unwrap();
    w.add_layer(&layer("strongs")).unwrap();
    w.add_layer(&layer("morph.oshb")).unwrap();
    let p = verse(&mut w, "bible.x", "Gen.1.1", &[("בְּרֵאשִׁית", "H7225"), ("בָּרָא", "H1254"), ("אֱלֹהִים", "H430")]);
    w.add_token_value("morph.oshb", p[1], 0, "HVqp3ms").unwrap();
    verse(&mut w, "bible.x", "Mal.3.18", &[("וְשַׁבְתֶּם", "H7725")]);
    w.finish().unwrap();

    let mut w = Writer::create(d.join("trans.sheaf")).unwrap();
    meta(&mut w, "test.trans", "en", "bible.kjv", &[("layer.align.orig.target", "test.orig")]);
    w.add_scheme("bible.kjv", "bible", "KJV").unwrap();
    w.add_stream("main", "", "text").unwrap();
    w.add_layer(&layer("strongs")).unwrap();
    w.add_layer(&layer("align.orig")).unwrap();
    let p = verse(&mut w, "bible.kjv", "Gen.1.1", &[("In", "H7225"), ("the", "H7225"), ("beginning", "H7225"), ("God", "H430"), ("created", "H1254")]);
    for (i, v) in ["!1", "!1", "!1", "!3", "!2"].iter().enumerate() {
        w.add_token_value("align.orig", p[i], 0, v).unwrap();
    }
    verse(&mut w, "bible.kjv", "Gen.1.2", &[("And", ""), ("God", "H430"), ("said", "H559")]);
    verse(&mut w, "bible.kjv", "Mal.3.18", &[("Then", "H7725")]);
    verse(&mut w, "bible.kjv", "Mal.4.1", &[("For", "")]);
    w.finish().unwrap();
    d
}

fn app(dir: &Path, start: Start) -> Harness<DioxusDocument> {
    // the test window is wide: books open in place of the Bibles unless a
    // test asks for them beside (its own settings)
    let settings = barley_core::Store::for_library(dir).settings_path();
    if !settings.exists() {
        barley_core::Settings { beside: false, ..Default::default() }.save(&settings).unwrap();
    }
    app_as_is(dir, start)
}

/// The app with its settings as they are (a new installation: the defaults).
fn app_as_is(dir: &Path, start: Start) -> Harness<DioxusDocument> {
    let mut h = Harness::wrap(headless_document(AppProps { library_dir: dir.to_path_buf(), start }, 1200, 800, 1.0));
    h.pump();
    h.pump();
    h
}

fn type_into(h: &mut Harness<DioxusDocument>, sel: &str, text: &str) {
    h.click(sel);
    h.type_text(text);
    h.press(Key::Named(NamedKey::Enter));
    h.pump();
}

#[test]
fn opens_navigates_and_reports_problems() {
    let d = library("nav");
    std::fs::write(d.join("broken.sheaf"), b"not a database").unwrap();
    let mut h = app(&d, Start { place: Some("Gen 1".into()), ..Default::default() });
    assert_eq!(h.text_content("#title"), "Genesis 1");
    assert!(h.text_content(".app").contains("Not loaded"), "a broken file is shown to the user");
    // both columns, with the original's own text
    assert!(h.text_content("#v1").contains("בָּרָא"));
    assert!(h.text_content("#v1").contains("created"));
    h.click("#next");
    assert_eq!(h.text_content("#title"), "Malachi 3");
    h.click("#prev");
    assert_eq!(h.text_content("#title"), "Genesis 1");
    // hide a column: one Bible left, shown as paragraphs
    h.click("#col-ORIG");
    h.pump();
    assert!(!h.text_content(".paras").contains("בָּרָא"));
    assert!(h.text_content(".paras").contains("created"));
}

#[test]
fn bad_input_is_explained_not_guessed() {
    let d = library("bad");
    let mut h = app(&d, Start { place: Some("Gen 1".into()), ..Default::default() });
    // references are typed in search; one that can't be gone to says why
    let typed = |h: &mut Harness<DioxusDocument>, t: &str| {
        h.click("#search-open");
        h.pump();
        assert_eq!(h.focused(), h.query("#search"), "the search box has the focus");
        h.type_text(t);
        h.pump();
    };
    typed(&mut h, "Hezekiah 3");
    assert!(h.text_content("#goto-note").contains("unknown book"), "{}", h.text_content("#goto-note"));
    assert!(h.query("#goto-row").is_none());
    let mut h = app(&d, Start { place: Some("Gen 1".into()), ..Default::default() });
    typed(&mut h, "John 3");
    assert!(h.text_content("#goto-note").contains("not in any resource"));
    let mut h = app(&d, Start { place: Some("Gen 1".into()), ..Default::default() });
    typed(&mut h, "Mal 3");
    h.press(Key::Named(NamedKey::Enter));
    h.pump();
    assert_eq!(h.text_content("#title"), "Malachi 3");
    assert!(h.query("#search-page").is_none(), "search closes on going");
    assert!(h.query("#message").is_none());
    // a missing library folder is created, and the app opens on the Library screen
    let h = app(&d.join("missing/library"), Start::default());
    assert!(d.join("missing/library").is_dir());
    assert!(h.text_content("#shelf").contains("Nothing installed yet"));
}

#[test]
fn tapping_a_word_opens_its_study_and_lights_its_alignment() {
    let d = library("tap");
    // interlinear cards are blocks, so the harness can tap them by selector
    let mut h = app(&d, Start { place: Some("Gen 1".into()), interlinear: true, ..Default::default() });
    // (in Genesis 1: the chapters after it may be loaded below already)
    let cards = h.query_all("#v1 .card");
    assert_eq!(cards.len(), 3, "the original's words as cards");
    // the gloss of an original word comes from the aligned translation
    assert!(h.text_content(".card").contains("In the beginning"));
    h.click(".card");
    assert_eq!(h.text_content("#study-word"), "בְּרֵאשִׁית");
    let panel = h.text_content("#panel");
    assert!(panel.contains("H7225") && panel.contains("in the beginning"), "{panel}");
    assert_eq!(h.query_all(".w.lit").len(), 3, "In / the / beginning are highlighted");
    // tapping the Strong's number searches for it
    h.click("#strongs-H7225");
    assert!(h.text_content("#results-head").contains("2 verses"), "{}", h.text_content("#results-head"));
    h.click("#close");
    assert!(h.query("#panel").is_none());
}

#[test]
fn search_a_words_form_from_word_study() {
    let d = library("form");
    let mut h = app(&d, Start { place: Some("Gen 1".into()), interlinear: true, ..Default::default() });
    let bara = h.base().get_client_bounding_rect(h.query_all("#v1 .card")[1]).unwrap();
    h.click_at((bara.x + bara.width / 2.0) as f32, (bara.y + bara.height / 2.0) as f32);
    assert_eq!(h.text_content("#study-word"), "בָּרָא");
    h.click("#search-form");
    let head = |h: &Harness<DioxusDocument>| h.text_content("#results-head");
    assert!(head(&h).contains("1 verses for “@HVqp3ms”"), "{}", head(&h));
    assert!(h.text_content("#search-options").contains("@aorist+imperative"), "the tip for forms");
    assert!(h.query("#mode-Any").is_none(), "no word modes for a form");
    search_for(&mut h, "@qal+perfect");
    assert!(head(&h).contains("1 verses"), "{}", head(&h));
    search_for(&mut h, "H430@qal");
    assert!(head(&h).contains("0 verses"), "{}", head(&h));
    search_for(&mut h, "H430 H1254");
    assert!(head(&h).contains("2 verses"), "the original's and the translation's Genesis 1:1: {}", head(&h));
    search_for(&mut h, "creatd~");
    assert!(head(&h).contains("1 verses") && h.text_content(".hit").contains("created"), "{}", head(&h));
    assert!(h.text_content("#search-options").contains("recieve~"), "the tip for words");
    search_for(&mut h, "\"created beginning\"~2");
    assert!(head(&h).contains("1 verses"), "{}", head(&h));
}

#[test]
fn search_then_open_a_result() {
    let d = library("search");
    let mut h = app(&d, Start { place: Some("Mal 3".into()), ..Default::default() });
    search_for(&mut h, "god said");
    assert!(h.text_content("#results-head").contains("1 verses"), "{}", h.text_content("#results-head"));
    h.click(".hit .link");
    assert_eq!(h.text_content("#title"), "Genesis 1:2");
    assert!(h.query("#results-head").is_none());
    assert!(h.query(".row.target").is_some(), "the verse is marked");
}

#[test]
fn search_modes_scope_and_recent() {
    let (_data, lib) = data_dir("searchopts");
    let mut h = app(&lib, Start { place: Some("Mal 3".into()), ..Default::default() });
    let head = |h: &Harness<DioxusDocument>| h.text_content("#results-head");
    search_for(&mut h, "said god");
    assert!(head(&h).contains("1 verses"), "{}", head(&h));
    h.click("#mode-Phrase");
    h.pump();
    assert!(head(&h).contains("0 verses"), "the words in this order: {}", head(&h));
    h.click("#mode-Any");
    h.pump();
    assert!(head(&h).contains("2 verses"), "{}", head(&h));
    h.click("#scope-book");
    h.pump();
    assert!(h.text_content("#scope-book").contains("Malachi") && head(&h).contains("0 verses"), "{}", head(&h));
    h.click("#scope-ot");
    h.pump();
    assert!(head(&h).contains("2 verses"), "{}", head(&h));
    h.click("#mode-All");
    h.click("#scope-bible");
    h.pump();

    // syntax: a phrase in quotes, a word left out
    search_for(&mut h, "god -said");
    assert!(head(&h).contains("1 verses") && h.text_content(".hit").contains("Genesis 1:1"), "{}", head(&h));
    // only the Bibles shown: hiding the translation leaves the original's Strong's
    h.click("#col-TRANS");
    search_for(&mut h, "H430");
    assert!(head(&h).contains("3 verses"), "{}", head(&h));
    h.click("#search-shown");
    h.pump();
    assert!(head(&h).contains("1 verses"), "{}", head(&h));
    // earlier searches are a tap away
    assert!(h.text_content("#search-options").contains("god -said"), "{}", h.text_content("#search-options"));
}

/// Show a single Bible a verse per line (paragraphs are the default).
/// Open a screen from the ☰ menu, or, when it is open, go back to reading.
fn screen(h: &mut Harness<DioxusDocument>, name: &str) {
    if h.query(&format!("#screen-{name}")).is_some() {
        h.click("#to-reader");
    } else {
        h.click("#menu-btn");
        h.click(&format!("#menu-{name}"));
    }
    h.pump();
}

/// Search (or go to a reference) from the search screen (which keeps the
/// last search's text: cleared first).
fn search_for(h: &mut Harness<DioxusDocument>, text: &str) {
    h.click("#search-open");
    h.pump();
    h.click("#search");
    for _ in 0..40 {
        h.press(Key::Named(NamedKey::Backspace));
    }
    type_into(h, "#search", text);
}

/// Back (Escape). A document with no window gets keys only through the
/// app's element, so focus it first.
fn escape(h: &mut Harness<DioxusDocument>) {
    let app = h.node(".app");
    h.base_mut().set_focus_to(app);
    h.press(Key::Named(NamedKey::Escape));
}

fn verse_rows(h: &mut Harness<DioxusDocument>) {
    screen(h, "settings");
    h.click("#paragraphs");
    screen(h, "settings");
    h.pump();
}

fn settle(h: &mut Harness<DioxusDocument>, until: impl Fn(&Harness<DioxusDocument>) -> bool) {
    for _ in 0..300 {
        h.pump();
        if until(h) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    panic!("timed out{}", h.query("#player").map(|_| format!(": player says {:?}", h.text_content("#player"))).unwrap_or_default());
}

/// Pump until `until` holds, for up to `limit`.
fn settle_for(h: &mut Harness<DioxusDocument>, limit: std::time::Duration, until: impl Fn(&Harness<DioxusDocument>) -> bool) {
    let t = std::time::Instant::now();
    while !until(h) {
        assert!(t.elapsed() < limit, "timed out");
        h.pump();
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

#[test]
fn install_from_a_usb_stick_through_the_library_screen() {
    use sheaf_pack::SecretKey;
    let src = library("usb-src");
    let d = dir("usb");
    let (publisher, repo_key) = (SecretKey::generate("Test Publisher").unwrap(), SecretKey::generate("Test Repository").unwrap());
    let packs: Vec<PathBuf> = ["orig", "trans"]
        .iter()
        .map(|n| {
            let p = d.join(format!("{n}.sheafpack"));
            sheaf_pack::pack(&src.join(format!("{n}.sheaf")), &p, 3, 1, &[&publisher]).unwrap();
            p
        })
        .collect();
    let usb = d.join("usb/Bible library");
    sheaf_pack::repo::build(&packs, &usb, "Test library", 1, &[&repo_key]).unwrap();
    let data = d.join("data");
    std::fs::create_dir_all(&data).unwrap();
    std::fs::write(data.join("trust.keys"), format!("{}\n{}\n", publisher.public().to_line(), repo_key.public().to_line())).unwrap();

    // an empty library opens on the Library screen
    let mut h = app(&data.join("library"), Start::default());
    assert!(h.query("#shelf").is_some());
    assert!(h.text_content("#shelf").contains("Test Publisher"));
    type_into(&mut h, "#source-path", &d.join("usb").display().to_string());
    assert!(h.text_content("#shelf").contains("Test library (catalogue 1"), "{}", h.text_content("#shelf"));
    h.click(r#"[id="install-test.orig"]"#);
    settle(&mut h, |h| h.query(r#"[id="installed-test.orig"]"#).is_some());
    h.click(r#"[id="install-test.trans"]"#);
    settle(&mut h, |h| h.query(r#"[id="installed-test.trans"]"#).is_some());
    assert!(h.text_content(r#"[id="offer-note-test.trans"]"#).contains("verified"));
    // back to reading: both texts are there, aligned
    screen(&mut h, "library");
    h.pump();
    assert!(h.text_content("#v1").contains("בָּרָא") && h.text_content("#v1").contains("created"));
    // remove takes two steps
    screen(&mut h, "library");
    h.pump();
    h.click(r#"[id="remove-test.trans"]"#);
    h.click(r#"[id="confirm-remove-test.trans"]"#);
    h.pump();
    assert!(h.query(r#"[id="installed-test.trans"]"#).is_none());
    assert!(h.query(r#"[id="install-test.trans"]"#).is_some(), "offered again");
}

#[test]
fn files_received_from_another_app_open_on_the_library_screen() {
    use sheaf_pack::SecretKey;
    let src = library("recv-src");
    let d = dir("recv");
    let publisher = SecretKey::generate("Test Publisher").unwrap();
    let data = d.join("data");
    // as MainActivity does after "Open with": copy into the inbox, then write the marker
    let got = data.join("inbox/received");
    std::fs::create_dir_all(&got).unwrap();
    sheaf_pack::pack(&src.join("trans.sheaf"), &got.join("trans.sheafpack"), 3, 1, &[&publisher]).unwrap();
    std::fs::write(data.join("trust.keys"), publisher.public().to_line()).unwrap();
    std::fs::write(data.join("inbox").join(barley::picker::MARKER), format!("ok\n{}", got.display())).unwrap();
    // a library that already has something, so the reader would normally open
    std::fs::create_dir_all(data.join("library")).unwrap();
    std::fs::copy(src.join("orig.sheaf"), data.join("library/orig.sheaf")).unwrap();

    let mut h = app(&data.join("library"), Start { place: Some("Gen 1".into()), ..Default::default() });
    h.pump();
    assert!(h.query("#shelf").is_some(), "the Library screen opens for received files");
    assert!(h.text_content("#shelf-note").contains("Received 1 file"), "{}", h.text_content("#shelf-note"));
    assert!(h.query(r#"[id="install-test.trans"]"#).is_some(), "{}", h.text_content("#shelf"));
    assert!(!data.join("inbox").join(barley::picker::MARKER).exists());
    assert!(h.query("#pick-files").is_some() && h.query("#pick-folder").is_some());
    h.click("#clear-inbox");
    h.pump();
    assert!(h.query(r#"[id="install-test.trans"]"#).is_none());
    assert!(h.text_content("#shelf-note").contains("cleared"));
}

/// A minimal web server for `root` on 127.0.0.1 (plain http is allowed
/// only for the local machine). Returns the port.
fn serve(root: PathBuf) -> u16 {
    use std::io::{Read, Write};
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for s in l.incoming() {
            let Ok(mut s) = s else { continue };
            let root = root.clone();
            std::thread::spawn(move || {
                let mut req = Vec::new();
                let mut buf = [0u8; 1024];
                while !req.windows(4).any(|w| w == b"\r\n\r\n") {
                    match s.read(&mut buf) {
                        Ok(0) | Err(_) => return,
                        Ok(n) => req.extend_from_slice(&buf[..n]),
                    }
                }
                let line = String::from_utf8_lossy(&req).lines().next().unwrap_or("").to_string();
                let path = line.split(' ').nth(1).unwrap_or("/").trim_start_matches('/').to_string();
                let resp = match std::fs::read(root.join(&path)) {
                    Ok(body) if !path.contains("..") => {
                        let mut r = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).into_bytes();
                        r.extend_from_slice(&body);
                        r
                    }
                    _ => b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec(),
                };
                let _ = s.write_all(&resp);
            });
        }
    });
    port
}

#[test]
fn install_from_an_online_repository() {
    use sheaf_pack::SecretKey;
    let src = library_with_a_book("net-src");
    let d = dir("net");
    let (publisher, repo_key) = (SecretKey::generate("Test Publisher").unwrap(), SecretKey::generate("Test Repository").unwrap());
    let packs: Vec<PathBuf> = ["orig", "trans", "sermons"]
        .iter()
        .map(|n| {
            let p = d.join(format!("{n}.sheafpack"));
            sheaf_pack::pack(&src.join(format!("{n}.sheaf")), &p, 3, 1, &[&publisher]).unwrap();
            p
        })
        .collect();
    let site = d.join("site");
    sheaf_pack::repo::build(&packs, &site, "Online test library", 1, &[&repo_key]).unwrap();
    let port = serve(site);
    let data = d.join("data");
    std::fs::create_dir_all(&data).unwrap();
    std::fs::write(data.join("trust.keys"), format!("{}\n{}\n", publisher.public().to_line(), repo_key.public().to_line())).unwrap();

    let mut h = app(&data.join("library"), Start::default());
    assert!(h.text_content("#shelf").contains("No online repositories yet"));
    type_into(&mut h, "#remote-url", &format!("http://127.0.0.1:{port}/"));
    settle(&mut h, |h| h.text_content("#shelf").contains("Online test library (catalogue 1"));
    assert!(h.text_content("#shelf").contains("Download and install"));
    // filter by kind: the catalogue says which packs are Bibles and which a book
    assert!(h.query("#kind-bible").is_some() && h.query("#kind-book").is_some());
    h.click("#kind-book");
    h.pump();
    assert!(h.query(r#"[id="install-test.orig"]"#).is_none() && h.query(r#"[id="install-test.sermons"]"#).is_some());
    h.click("#kind-all");
    h.pump();
    assert!(h.query(r#"[id="install-test.orig"]"#).is_some());
    // installing keeps the page where it was (not back at the top), and says
    // how it went by the resource
    let scroll = |h: &Harness<DioxusDocument>| h.base().get_node(h.node("#reader-pane")).unwrap().scroll_offset().y;
    // where a resource is on screen (client rects don't follow scrolling)
    let on_screen = |h: &Harness<DioxusDocument>, sel: &str| {
        let y = |s: &str| h.base().get_client_bounding_rect(h.node(s)).unwrap().y;
        y(sel) - y("#shelf") - scroll(h)
    };
    let orig = r#"[id="offer-test.orig"]"#;
    // from the top (clicks above may have scrolled the page to reach their buttons)
    let pane = h.node("#reader-pane");
    h.base_mut().scroll_to(pane, 0.0, 0.0, blitz_dom::ScrollBehavior::Instant);
    h.pump();
    h.wheel_at(400.0, 400.0, 0.0, -400.0);
    settle(&mut h, |h| scroll(h) > 300.0);
    let before = on_screen(&h, orig);
    assert!((0.0..700.0).contains(&before), "in view: {before}");
    h.click(r#"[id="install-test.orig"]"#);
    settle(&mut h, |h| h.query(r#"[id="installed-test.orig"]"#).is_some() && h.query(r#"[id="offer-note-test.orig"]"#).is_some());
    for _ in 0..10 {
        h.pump();
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(scroll(&h) > 200.0, "not back at the top");
    assert!((on_screen(&h, orig) - before).abs() < 2.0, "the resource stays where it was: {} vs {before}", on_screen(&h, orig));
    assert!(h.text_content(r#"[id="offer-note-test.orig"]"#).contains("verified"));
    h.click(r#"[id="install-test.trans"]"#);
    settle(&mut h, |h| h.query(r#"[id="installed-test.trans"]"#).is_some());
    screen(&mut h, "library");
    h.pump();
    assert!(h.text_content("#v1").contains("בָּרָא") && h.text_content("#v1").contains("created"));
}

/// A data folder laid out as on a device: `<data>/library/*.sheaf`.
fn data_dir(tag: &str) -> (PathBuf, PathBuf) {
    let data = dir(&format!("{tag}-data"));
    let lib = data.join("library");
    std::fs::rename(library(tag), &lib).unwrap();
    (data, lib)
}

#[test]
fn pick_verses_and_copy_them() {
    let (_data, lib) = data_dir("copy");
    let mut h = app(&lib, Start { place: Some("Gen 1".into()), ..Default::default() });
    // picking by verse number, a verse per line (the harness can't tap a
    // verse number inside a paragraph, only the paragraph's start)
    verse_rows(&mut h);
    assert!(h.query("#pickbar").is_none());
    h.click("#vn1");
    h.click("#vn2");
    h.pump();
    assert!(h.text_content("#pickbar").contains("Genesis 1:1–2"), "{}", h.text_content("#pickbar"));
    assert_eq!(h.query_all(".row.picked").len(), 2);
    h.click("#copy");
    h.pump();
    assert_eq!(h.text_content("#notice"), "Copied Genesis 1:1–2.");
    assert!(h.query("#pickbar").is_none(), "the pick is cleared after copying");
    let copied = barley::share::headless_copied().unwrap();
    assert!(copied.starts_with("Genesis 1:1–2 (ORIG)\n1 בְּרֵאשִׁית"), "{copied}");
    assert!(copied.contains("Genesis 1:1–2 (TRANS)\n1 In the beginning God created 2 And God said"), "{copied}");

    // hidden columns are not copied; tapping the only picked verse unpicks it
    h.click("#col-ORIG");
    h.click("#vn2");
    h.click("#copy");
    h.pump();
    assert_eq!(barley::share::headless_copied().unwrap(), "Genesis 1:2 (TRANS)\nAnd God said");
    h.click("#vn1");
    h.click("#vn1");
    h.pump();
    assert!(h.query("#pickbar").is_none());
}

#[test]
fn notes_are_written_shown_kept_changed_and_deleted() {
    let (data, lib) = data_dir("notes");
    let mut h = app(&lib, Start { place: Some("Gen 1".into()), ..Default::default() });
    h.click("#vn1");
    h.click("#vn2");
    h.click("#note-add");
    h.pump();
    assert!(h.text_content("#panel").contains("New note on Genesis 1:1–2"), "{}", h.text_content("#panel"));
    h.click("#note-text");
    h.type_text("Creation by the word.");
    h.click("#note-save");
    h.pump();
    assert!(h.query("#panel").is_none());
    assert_eq!(h.query_all(".note-row").len(), 1);
    assert!(h.text_content(".note-row").contains("Genesis 1:1–2") && h.text_content(".note-row").contains("Creation by the word."));
    assert!(data.join("notes.json").exists());

    // a fresh start shows it, and the Notes list has it
    drop(h);
    let mut h = app(&lib, Start { place: Some("Gen 1".into()), ..Default::default() });
    assert!(h.text_content(".note-row").contains("Creation by the word."));
    screen(&mut h, "notes");
    h.pump();
    // the notebooks, with a note on verses in Verse notes
    assert!(h.text_content("#nb-verse-notes").contains("Verse notes · 1"), "{}", h.text_content("#notes"));
    h.click("#nb-verse-notes");
    h.pump();
    assert!(h.text_content("#notes").contains("Genesis 1:1–2"), "{}", h.text_content("#notes"));
    h.click(".notes-edit");
    h.pump();
    assert_eq!(h.text_content("#title"), "Genesis 1:1");
    assert!(h.text_content("#panel").contains("Note on Genesis 1:1–2"));
    assert_eq!(h.text_content("#note-text"), "Creation by the word.", "the text is there to change");
    h.click("#note-text");
    h.press(Key::Named(NamedKey::End));
    h.type_text(" See John 1.");
    h.click("#note-save");
    h.pump();
    assert!(h.text_content(".note-row").contains("Creation by the word. See John 1."), "{}", h.text_content(".note-row"));

    // deleting asks once more
    h.click(".note-row");
    h.click("#note-delete");
    h.pump();
    assert!(h.query(".note-row").is_some());
    h.click("#note-delete-confirm");
    h.pump();
    assert!(h.query(".note-row").is_none());
    assert!(barley_core::Notes::load(&data.join("notes.json")).unwrap().all().is_empty());

    // an empty new note is not kept
    h.click("#vn1");
    h.click("#note-add");
    h.click("#note-save");
    h.pump();
    assert!(h.query(".note-row").is_none());

    // references in a note open their verse, not the note
    h.click("#vn1");
    h.click("#note-add");
    h.click("#note-text");
    h.type_text("**Compare**");
    h.press(Key::Named(NamedKey::Enter));
    h.type_text("Mal 3:18, the end.");
    h.click("#note-save");
    h.pump();
    assert_eq!(h.text_content(".note-row .b"), "Compare");
    // (the harness gives inline spans no box of their own, so it taps the
    // start of the line; the link starts the second line)
    assert_eq!(h.text_content(".note-ref-link"), "Mal 3:18");
    h.click(".note-ref-link");
    h.pump();
    assert_eq!(h.text_content("#title"), "Malachi 3:18");
    assert!(h.query("#panel").is_none(), "the editor didn't open");
}

#[test]
fn label_verses_filter_and_manage_labels() {
    let (data, lib) = data_dir("labels");
    let mut h = app(&lib, Start { place: Some("Gen 1".into()), ..Default::default() });
    h.click("#vn1");
    h.click("#vn2");
    h.click("#label-btn");
    h.pump();
    assert!(h.query("#lb-clear").is_none(), "nothing to remove yet");
    h.click("#lb-green");
    h.pump();
    assert!(h.query("#pickbar").is_none(), "unpicked, so the colour shows");
    assert_eq!(h.query_all(".row.hl-green").len(), 2);
    let saved = barley_core::Notes::load(&data.join("notes.json")).unwrap();
    assert_eq!((saved.all().len(), saved.all()[0].labels.clone()), (1, vec!["green".to_string()]), "one bookmark over both verses");

    // a second label on the same verses is ticked in the menu
    h.click("#vn1");
    h.click("#vn2");
    h.click("#label-btn");
    h.pump();
    assert!(h.text_content("#lb-green").starts_with('✓'));
    h.click("#lb-pink");
    h.pump();

    // make a label that marks rather than highlights
    h.click("#vn1");
    h.click("#label-btn");
    h.click("#lb-manage");
    h.pump();
    h.click("#label-new");
    h.pump();
    type_into(&mut h, "#label-name", "Promises");
    h.click("#label-colour-orange");
    h.click("#label-style-Marker");
    h.click("#label-save");
    h.pump();
    assert!(h.text_content("#labels").contains("Promises"), "{}", h.text_content("#labels"));
    escape(&mut h);
    h.pump();
    assert!(h.query("#pickbar").is_some(), "back in the reader, verse 1 still picked");
    h.click("#label-btn");
    h.pump();
    assert_eq!(h.query_all(".swatches .swatch").len(), 5, "four defaults and Promises");
    h.click(".swatches .hl-orange");
    h.pump();
    assert!(h.query("#v1.mk-orange").is_some(), "verse 1 has the marker");

    // the Notes screen lists them; filter by label, search, and take labels off
    screen(&mut h, "notes");
    h.pump();
    assert!(h.text_content("#nb-highlights").contains("Highlights · 2"), "{}", h.text_content("#notes"));
    h.click("#filter-green");
    h.pump();
    assert_eq!(h.text_content("#notes-count"), "1 found");
    h.click("#filter-all");
    type_into(&mut h, "#notes-search", "Genesis 1:1–");
    h.pump();
    assert_eq!(h.text_content("#notes-count"), "1 found", "the reference matches");
    h.click(".notes-item .item-title");
    h.pump();
    h.click("#vn1");
    h.click("#vn2");
    h.click("#label-btn");
    h.click("#lb-clear");
    h.pump();
    assert!(h.query(".row.hl-green").is_none() && h.query("#v1.mk-orange").is_none());
    assert!(barley_core::Notes::load(&data.join("notes.json")).unwrap().all().is_empty(), "bookmarks with nothing left are gone");

    // deleting a label asks what to do with its bookmarks
    h.click("#vn2");
    h.click("#label-btn");
    h.click("#lb-yellow");
    screen(&mut h, "notes");
    h.click("#labels-btn");
    h.pump();
    h.click("#label-edit-yellow");
    h.click("#label-delete");
    h.pump();
    h.click("#label-delete-all");
    h.pump();
    assert!(!h.text_content("#labels").contains("Yellow"));
    let saved = barley_core::Notes::load(&data.join("notes.json")).unwrap();
    assert!(saved.all().is_empty() && saved.label("yellow").is_none());
}

#[test]
fn an_unreadable_notes_file_is_left_alone() {
    let (data, lib) = data_dir("badnotes");
    std::fs::write(data.join("notes.json"), "{ broken").unwrap();
    let mut h = app(&lib, Start { place: Some("Gen 1".into()), ..Default::default() });
    h.click("#vn1");
    h.click("#note-add");
    h.pump();
    assert!(h.query("#panel").is_none());
    assert!(h.text_content("#message").contains("Notes can't be saved"), "{}", h.text_content("#message"));
    screen(&mut h, "notes");
    h.pump();
    assert!(h.text_content("#notes").contains("untouched"));
    assert_eq!(std::fs::read_to_string(data.join("notes.json")).unwrap(), "{ broken");
}

#[test]
fn add_my_own_file_after_a_warning() {
    let src = library("own-src");
    let d = dir("own");
    let data = d.join("data");
    std::fs::create_dir_all(data.join("library")).unwrap();
    let mut h = app(&data.join("library"), Start::default());
    type_into(&mut h, "#source-path", &src.join("trans.sheaf").display().to_string());
    let shelf = h.text_content("#shelf");
    assert!(shelf.contains("not signed by anyone"), "{shelf}");
    assert!(h.query(r#"[id="confirm-personal-test.trans"]"#).is_none(), "the warning comes first");
    h.click(r#"[id="add-personal-test.trans"]"#);
    h.pump();
    assert!(h.text_content("#shelf").contains("Nobody has signed this file"));
    h.click(r#"[id="confirm-personal-test.trans"]"#);
    settle(&mut h, |h| h.query(r#"[id="installed-test.trans"]"#).is_some());
    let item = h.text_content(r#"[id="installed-test.trans"]"#);
    assert!(item.contains("your own file, not verified") && !item.contains("verified, signed"), "{item}");
    assert!(h.query(r#"[id="personal-test.trans"]"#).is_none(), "no longer offered");
    screen(&mut h, "library");
    h.pump();
    assert!(h.text_content(".main").contains("created"), "it opens for reading");
}

/// A pack nobody signed, as Sheaf Converter makes, is added the same way.
#[test]
fn add_my_own_pack_after_a_warning() {
    let src = library("ownpack-src");
    let d = dir("ownpack");
    let pack = d.join("trans.sheafpack");
    sheaf_pack::pack(&src.join("trans.sheaf"), &pack, 3, 1, &[]).unwrap();
    let data = d.join("data");
    std::fs::create_dir_all(data.join("library")).unwrap();
    let mut h = app(&data.join("library"), Start::default());
    type_into(&mut h, "#source-path", &pack.display().to_string());
    let shelf = h.text_content("#shelf");
    assert!(shelf.contains("trans.sheafpack") && shelf.contains("not signed by anyone"), "{shelf}");
    assert!(!shelf.contains(&pack.display().to_string()), "not offered as a pack to install: {shelf}");
    h.click(r#"[id="add-personal-test.trans"]"#);
    h.pump();
    assert!(h.text_content("#shelf").contains("Nobody has signed this file"));
    h.click(r#"[id="confirm-personal-test.trans"]"#);
    settle(&mut h, |h| h.query(r#"[id="installed-test.trans"]"#).is_some());
    let item = h.text_content(r#"[id="installed-test.trans"]"#);
    assert!(item.contains("your own file, not verified"), "{item}");
    screen(&mut h, "library");
    h.pump();
    assert!(h.text_content(".main").contains("created"), "it opens for reading");
}

#[test]
fn add_and_remove_a_publisher_key() {
    use sheaf_pack::SecretKey;
    let d = dir("pubkey");
    let data = d.join("data");
    std::fs::create_dir_all(data.join("library")).unwrap();
    let k = SecretKey::generate("Grace Church").unwrap();
    let id = sheaf_pack::key_id_hex(&k.public().id());
    let mut h = app(&data.join("library"), Start::default());
    // a new installation starts with the project's root only
    let trusted = || std::fs::read_to_string(data.join("trust.keys")).unwrap_or_default();
    assert!(trusted().contains("Barley Project Root") && !trusted().contains("Grace Church"));
    // a secret key is refused and not left on the screen
    type_into(&mut h, "#key-text", &k.to_line());
    assert!(h.text_content("#shelf-note").contains("SECRET"), "{}", h.text_content("#shelf"));
    assert!(!trusted().contains("Grace Church"));
    type_into(&mut h, "#key-text", &k.public().to_line());
    let card = h.text_content(&format!(r#"[id="new-key-{id}"]"#));
    assert!(card.contains("Grace Church") && card.contains(&k.public().fingerprint()), "{card}");
    assert!(!trusted().contains("Grace Church"), "nothing is trusted before the user confirms");
    h.click(&format!(r#"[id="trust-key-{id}"]"#));
    h.pump();
    assert!(trusted().contains("Grace Church"));
    assert!(h.query(&format!(r#"[id="key-{id}"]"#)).is_some());
    h.click(&format!(r#"[id="remove-key-{id}"]"#));
    h.click(&format!(r#"[id="confirm-key-{id}"]"#));
    h.pump();
    assert!(!trusted().contains("Grace Church") && trusted().contains("Barley Project Root"));
    // the same key as a .pub file
    let f = d.join("grace.pub");
    std::fs::write(&f, k.public().to_line()).unwrap();
    type_into(&mut h, "#source-path", &f.display().to_string());
    assert!(h.query(&format!(r#"[id="trust-key-{id}"]"#)).is_some(), "{}", h.text_content("#shelf"));
}

#[test]
fn commentary_on_a_picked_verse() {
    let d = library("comm");
    let mut w = Writer::create(d.join("comm.sheaf")).unwrap();
    meta(&mut w, "test.comm", "en", "commentary.t", &[]);
    w.set_meta("resource.profile", "commentary").unwrap();
    w.add_scheme("commentary.t", "commentary", "").unwrap();
    w.add_scheme("bible.kjv", "bible", "KJV").unwrap();
    w.add_stream("main", "", "").unwrap();
    for id in ["passage", "block", "style", "lang", "ref"] {
        w.add_layer(&LayerDef { kind: LayerKind::SpanAttr, ..layer(id) }).unwrap();
    }
    w.add_layer(&LayerDef { kind: LayerKind::TokenData, ..layer("footnote") }).unwrap();
    let a = w.push_token("main", "Introduction to Genesis.", "").unwrap();
    w.add_span_attr("passage", a, a, "bible.kjv:Gen").unwrap();
    w.add_unit("commentary.t", "Gen", 1, a, a).unwrap();
    let q = w.push_token("main", "1 Quoted verse text", "").unwrap();
    let t = w.push_token("main", "On the first verse.", "").unwrap();
    w.add_span_attr("block", q, q, "passage").unwrap();
    w.add_span_attr("passage", q, t, "bible.kjv:Gen.1.1").unwrap();
    w.add_unit("commentary.t", "Gen.1.1", 2, q, t).unwrap();
    // a note with marks (SPEC §12.3): a title in italics, Greek, a reference
    w.add_token_value("footnote", t, 0, "Philo, De Opificio, ἀρχή; see ver. 2.").unwrap();
    w.add_data_span("footnote", t, 0, "style", 7, 11, "i").unwrap();
    w.add_data_span("footnote", t, 0, "lang", 20, 4, "grc").unwrap();
    w.add_data_span("footnote", t, 0, "ref", 30, 6, "bible.kjv:Gen.1.2").unwrap();
    w.finish().unwrap();

    let mut h = app(&d, Start { place: Some("Gen 1".into()), ..Default::default() });
    h.click("#vn1");
    h.click("#commentary");
    h.pump();
    let panel = h.text_content("#panel");
    assert!(panel.contains("Genesis 1:1") && panel.contains("+ Genesis"), "{panel}");
    // the note, after its word, with its marks
    assert!(panel.contains("On the first verse. [Philo, De Opificio, ἀρχή; see ver. 2.]"), "{panel}");
    assert_eq!(h.text_content("#panel .lex-run.i"), "De Opificio");
    assert_eq!(h.text_content("#panel [lang=grc]"), "ἀρχή");
    assert_eq!(h.text_content("#panel .xref"), "ver. 2");
    assert!(panel.contains("On the first verse.") && !panel.contains("Quoted verse text"), "{panel}");
    assert!(!panel.contains("Introduction to Genesis."), "only the section is open");
    h.click("#comm-1");
    h.pump();
    assert!(h.text_content("#panel").contains("Introduction to Genesis."));
    h.click("#close");
    h.pump();
    assert!(h.query("#panel").is_none());
}

#[test]
fn dictionaries_are_searched_looked_up_and_linked() {
    let d = library("dicts");
    let mut w = Writer::create(d.join("dict.sheaf")).unwrap();
    meta(&mut w, "test.dict", "en", "dictionary.t", &[]);
    w.set_meta("resource.profile", "dictionary").unwrap();
    w.set_meta("text.tokens", "run").unwrap();
    w.add_scheme("dictionary.t", "dictionary", "").unwrap();
    w.add_stream("main", "", "").unwrap();
    for id in ["headword", "ref"] {
        w.add_layer(&LayerDef { kind: LayerKind::SpanAttr, ..layer(id) }).unwrap();
    }
    for (i, (word, text, link)) in [("God", "See CREATION", Some("CREATION")), ("Creation", "The making of the world.", None)].into_iter().enumerate() {
        let p = w.push_token("main", text, "").unwrap();
        w.add_span_attr("headword", p, p, word).unwrap();
        if let Some(l) = link {
            w.add_span_attr("ref", p, p, &format!("dictionary.t:{l}")).unwrap();
        }
        w.add_unit("dictionary.t", &word.to_uppercase(), i as u32 + 1, p, p).unwrap();
    }
    w.finish().unwrap();
    let mut h = app(&d, Start { place: Some("Gen 1".into()), search: Some("creation".into()), ..Default::default() });
    let texts = h.text_content("#texts");
    assert!(texts.contains("Dictionary: creation (1)") && texts.contains("test.dict (1)"), "{texts}");
    h.click("#text-group-0");
    h.pump();
    h.click("#text-hit-0-0");
    h.pump();
    assert!(h.text_content("#panel").contains("See CREATION"), "{}", h.text_content("#panel"));
    h.click("#comm-text-0 .xref");
    h.pump();
    assert!(h.text_content("#panel").contains("The making of the world."), "a link opens the other entry: {}", h.text_content("#panel"));
    h.click("#close");
    h.pump();
    // a word in the text leads to its entry
    let mut h = app(&d, Start { place: Some("Gen 1".into()), word: Some(("TRANS".into(), "Gen.1.1!4".into())), ..Default::default() });
    assert_eq!(h.text_content("#study-word"), "God");
    h.click("#look-up");
    h.pump();
    assert!(h.text_content("#panel").contains("See CREATION"), "{}", h.text_content("#panel"));
}

#[test]
fn settings_change_text_size_and_theme_and_are_kept() {
    let (data, lib) = data_dir("settings");
    let mut h = app(&lib, Start { place: Some("Gen 1".into()), ..Default::default() });
    screen(&mut h, "settings");
    h.pump();
    assert!(h.query("#size-100.on").is_some() && h.query("#theme-light.on").is_some(), "defaults");
    assert!(h.query("#theme-system").is_none(), "no system theme to follow on the desktop");
    h.click("#size-130");
    h.click("#theme-dark");
    h.pump();
    assert!(h.query("#size-130.on").is_some() && h.query("#theme-dark.on").is_some());
    let saved = barley_core::Settings::load(&data.join("settings.json")).unwrap();
    assert_eq!((saved.text_size, saved.theme), (130, barley_core::Theme::Dark));
    let style = h.text_content("style");
    assert!(style.contains("background: #1f1c18") && style.contains("font-size: 22px"), "the dark, larger stylesheet is in use");

    drop(h);
    let h = app(&lib, Start { place: Some("Gen 1".into()), ..Default::default() });
    assert!(h.text_content("style").contains("background: #1f1c18"), "kept across a restart");
    std::fs::write(data.join("settings.json"), "{ broken").unwrap();
    drop(h);
    let mut h = app(&lib, Start { place: Some("Gen 1".into()), ..Default::default() });
    screen(&mut h, "settings");
    h.pump();
    assert!(h.text_content("#settings-msg").contains("using the defaults"), "{}", h.text_content("#settings"));
    assert!(h.query("#size-100.on").is_some());
}

/// Drag a divider with a finger to a point, letting the app measure first.
fn drag_divider(h: &mut Harness<DioxusDocument>, sel: &str, to: (f32, f32)) {
    let (x, y) = h.center_of(sel);
    h.touch_down(0, x, y);
    settle(h, |h| h.query(&format!("{sel}.dragging")).is_some());
    for _ in 0..3 {
        h.pump();
    }
    h.touch_move(0, (x + to.0) / 2.0, (y + to.1) / 2.0);
    h.touch_move(0, to.0, to.1);
    h.touch_up(0, to.0, to.1);
    // (the size kept, and saved)
    for _ in 0..3 {
        h.pump();
    }
}

#[test]
fn dividers_size_the_word_study_and_what_is_beside() {
    let (data, d) = data_dir("dividers");
    let mut h = app(&d, Start { place: Some("Gen 1".into()), interlinear: true, ..Default::default() });
    h.click(".card");
    assert!(h.query("#panel").is_some() && h.query("#panel-divider").is_some());
    let usual = h.layout_rect("#panel").width;
    // a quarter of the window for the Bible, three quarters for the study
    drag_divider(&mut h, "#panel-divider", (300.0, 400.0));
    let settings = || std::fs::read_to_string(data.join("settings.json")).unwrap();
    assert!(settings().contains("\"panel_width\": 75"), "{}", settings());
    let w = h.layout_rect("#panel").width;
    assert!((w - 900.0).abs() < 12.0 && w > usual, "{usual} → {w}");
    // kept when the panel opens again, and on the next start
    h.click("#close");
    drop(h);
    let mut h = app(&d, Start { place: Some("Gen 1".into()), interlinear: true, ..Default::default() });
    h.click(".card");
    assert!((h.layout_rect("#panel").width - w).abs() < 1.0);
    // dragged too far: no pane goes below a tenth
    drag_divider(&mut h, "#panel-divider", (1195.0, 400.0));
    assert!(settings().contains("\"panel_width\": 10"), "{}", settings());
    // a double click: the usual size again
    h.click("#panel-divider");
    h.click("#panel-divider");
    settle(&mut h, |h| (h.layout_rect("#panel").width - usual).abs() < 1.0);
    assert!(settings().contains("\"panel_width\": 0"), "{}", settings());
    drag_divider(&mut h, "#panel-divider", (1195.0, 400.0));
    drop(h);

    // a phone: the panel is under the text, sized by its height
    let mut h = Harness::wrap(headless_document(AppProps { library_dir: d.clone(), start: Start { place: Some("Gen 1".into()), interlinear: true, ..Default::default() } }, 400, 760, 1.0));
    for _ in 0..4 {
        h.pump();
    }
    h.click(".card");
    let body = h.layout_rect(".body");
    let low = h.layout_rect("#panel").height;
    drag_divider(&mut h, "#panel-divider", (200.0, (body.y + body.height * 0.25) as f32));
    let high = h.layout_rect("#panel").height;
    assert!(settings().contains("\"panel_height\": 75"), "{}", settings());
    assert!(high > low && (high - body.height * 0.75).abs() < 24.0, "{low} → {high} of {}", body.height);
    assert!(settings().contains("\"panel_width\": 10"), "the wide size is kept apart");
}

#[test]
fn choose_a_chapter_go_back_and_resume_where_left_off() {
    let (data, lib) = data_dir("getaround");
    let mut h = app(&lib, Start { place: Some("Gen 1".into()), ..Default::default() });
    h.click("#title");
    h.pump();
    assert!(h.query("#book-Gen.on").is_some() && h.query("#book-Mal").is_some(), "{}", h.text_content("#chooser"));
    h.click("#book-Mal");
    h.pump();
    assert_eq!(h.query_all(".chapters .cell-btn").len(), 2, "Malachi 3 and 4");
    // a chapter goes on to its verses; Back returns to the chapters
    h.click("#chapter-3");
    h.pump();
    assert_eq!(h.text_content(".chooser-book"), "Malachi 3");
    assert!(h.query("#verse-18").is_some() && h.query("#chapter-3").is_none());
    escape(&mut h);
    h.pump();
    assert!(h.query("#chapter-4").is_some() && h.query("#verse-18").is_none());
    h.click("#chapter-4");
    h.pump();
    h.click("#whole-chapter");
    h.pump();
    assert_eq!(h.text_content("#title"), "Malachi 4");
    assert!(h.query("#next-chapter").is_none(), "the last chapter");

    // Back returns to where the jump came from; stepping chapters isn't a jump
    h.click("#prev");
    h.pump();
    assert_eq!(h.text_content("#title"), "Malachi 3");
    escape(&mut h);
    h.pump();
    assert_eq!(h.text_content("#title"), "Genesis 1");
    h.click("#next");
    h.pump();
    assert_eq!(h.text_content("#title"), "Malachi 3");

    // Back closes things first: a picked verse, then the chooser
    h.click("#vn18");
    h.pump();
    assert!(h.query("#pickbar").is_some());
    escape(&mut h);
    h.pump();
    assert!(h.query("#pickbar").is_none());
    assert_eq!(h.text_content("#title"), "Malachi 3", "only the pick was closed");

    // a hidden column and the place are kept; Recent lists where we were
    h.click("#col-ORIG");
    h.pump();
    drop(h);
    let mut h = app(&lib, Start::default());
    assert_eq!(h.text_content("#title"), "Malachi 3");
    assert!(h.query("#col-ORIG.on").is_none(), "still hidden");
    h.click("#title");
    h.pump();
    assert!(h.text_content("#chooser").contains("Recent") && h.text_content("#chooser").contains("Malachi 4"), "Back doesn't empty Recent: {}", h.text_content("#chooser"));
    h.click("#book-Gen");
    h.pump();
    assert_eq!(h.text_content("#choose-chapters"), "‹ Books", "a one-chapter book goes straight to its verses");
    h.click("#verse-2");
    h.pump();
    assert_eq!(h.text_content("#title"), "Genesis 1:2");
    // without the verse step a chapter, and a one-chapter book, open at once
    screen(&mut h, "settings");
    h.click("#choose-verse");
    h.pump();
    screen(&mut h, "settings");
    h.click("#title");
    h.pump();
    h.click("#book-Mal");
    h.pump();
    h.click("#chapter-3");
    h.pump();
    assert_eq!(h.text_content("#title"), "Malachi 3");
    h.click("#title");
    h.pump();
    h.click("#book-Gen");
    h.pump();
    assert_eq!(h.text_content("#title"), "Genesis 1", "a one-chapter book opens at once");
    h.click("#title");
    h.pump();
    assert!(h.text_content("#chooser").contains("Malachi 3"), "{}", h.text_content("#chooser"));
    assert!(data.join("reading.json").exists());
}

#[test]
fn paragraphs_when_one_bible_is_shown() {
    let (_data, lib) = data_dir("paras");
    let mut h = app(&lib, Start { place: Some("Gen 1".into()), ..Default::default() });
    // paragraphs are the default
    assert!(h.query(".para").is_none(), "two Bibles shown: verse rows");
    h.click("#col-ORIG");
    h.pump();
    assert!(h.query(".para").is_some() && h.query(".row").is_none(), "one Bible: paragraphs");
    // and can be turned off
    verse_rows(&mut h);
    assert!(h.query(".para").is_none() && h.query(".row").is_some(), "a verse per line");
    screen(&mut h, "settings");
    h.click("#paragraphs");
    screen(&mut h, "settings");
    h.pump();
    assert!(h.query(".para").is_some());
    assert!(h.text_content(".paras").contains("In the beginning God created"), "{}", h.text_content(".paras"));
    // verse numbers still pick verses, for copying, notes and labels (the
    // harness taps an inline element at its paragraph's start: verse 1)
    h.click("#vn1");
    h.pump();
    assert!(h.text_content("#pickbar").contains("Genesis 1:1"), "{}", h.text_content("#pickbar"));
    assert!(h.query(".seg.picked").is_some());
}

#[test]
fn listen_reads_the_chapter_in_a_translation() {
    let (_data, lib) = data_dir("listen");
    let mut h = app(&lib, Start { place: Some("Gen 1".into()), ..Default::default() });
    h.click("#menu-btn");
    h.click("#menu-listen");
    h.pump();
    let spoken = barley::speech::headless_spoken();
    let texts: Vec<&str> = spoken.iter().map(|(_, t)| t.as_str()).collect();
    assert_eq!(texts, ["Genesis chapter 1", "In the beginning God created", "And God said"], "the English column, with the chapter announced");
    assert_eq!(spoken[1].0, "Gen.1.1");
    assert!(h.text_content("#player").contains("Reading Genesis 1"), "{}", h.text_content("#player"));
    h.click("#menu-btn");
    assert!(h.query("#menu-listen").is_none(), "not offered while reading aloud");
    h.click("#shade");
    h.click("#listen-faster");
    h.pump();
    assert!(h.text_content("#player").contains("1.25×"));
    h.click("#listen-sleep");
    h.pump();
    assert!(h.text_content("#listen-sleep").contains("Stops in 15 min"), "{}", h.text_content("#listen-sleep"));
    h.click("#listen-stop");
    h.pump();
    assert!(h.query("#player").is_none() && barley::speech::headless_spoken().is_empty());
    // from a picked verse
    h.click("#vn2");
    h.click("#listen-from");
    h.pump();
    assert_eq!(barley::speech::headless_spoken().iter().map(|(id, _)| id.as_str()).collect::<Vec<_>>(), ["Gen.1.2"]);
    let ids = || barley::speech::headless_spoken().into_iter().map(|(id, _)| id).collect::<Vec<_>>();
    let session = barley::speech::headless_session;
    settle(&mut h, |h| h.text_content("#player").contains("Reading Genesis 1:2"));
    assert!(session().starts_with("playing\tGenesis 1:2\t"), "the notification and lock screen say what is read: {}", session());

    // pause, and play on from the verse being read
    h.click("#listen-pause");
    h.pump();
    assert!(h.text_content("#player").contains("Paused at Genesis 1:2"), "{}", h.text_content("#player"));
    assert!(ids().is_empty(), "nothing is spoken while paused");
    assert!(session().starts_with("paused\tGenesis 1:2"), "{}", session());
    h.click("#listen-faster");
    h.pump();
    assert!(ids().is_empty(), "a new speed waits for Play");
    h.click("#listen-play");
    h.pump();
    assert_eq!(ids(), ["Gen.1.2"]);
    assert!(session().starts_with("playing\t"), "{}", session());

    // a headset's or the notification's buttons do the same
    use barley::speech::{Command, headless_finish, headless_press};
    headless_press(Command::Toggle);
    settle(&mut h, |h| h.text_content("#player").contains("Paused at"));
    headless_press(Command::Play);
    settle(&mut h, |h| h.text_content("#player").contains("Reading Genesis 1:2"));
    // Previous goes back to the chapter's start (a verse in), Stop stops
    headless_press(Command::Previous);
    settle(&mut h, |_| ids().first().is_some_and(|id| id == "title:Gen.1"));
    headless_press(Command::Stop);
    settle(&mut h, |h| h.query("#player").is_none());
    assert_eq!(session(), "stopped");

    // several picked verses are read as a passage, which ends there…
    verse_rows(&mut h);
    h.click("#vn1");
    h.click("#vn2");
    h.click("#listen-from");
    h.pump();
    assert_eq!(ids(), ["Gen.1.1", "Gen.1.2"]);
    assert!(h.text_content("#player").contains("(verses 1–2)"), "{}", h.text_content("#player"));
    headless_finish();
    settle(&mut h, |h| h.query("#player").is_none());
    assert_eq!(h.text_content("#title"), "Genesis 1", "a passage doesn't go on to the next chapter");
    // …or, with Repeat, starts again
    h.click("#vn1");
    h.click("#vn2");
    h.click("#listen-from");
    h.click("#listen-repeat");
    h.pump();
    assert!(h.query("#listen-repeat.on").is_some());
    headless_finish();
    settle(&mut h, |h| barley::speech::headless_spoken().len() == 2 && !matches!(barley::speech::state(), barley::speech::State::Done(_)) && h.query("#player").is_some());
    assert_eq!(ids(), ["Gen.1.1", "Gen.1.2"], "read again");
    h.click("#listen-stop");
    h.pump();

    // at a chapter's end the next one follows; Next and Previous step chapters
    h.click("#menu-btn");
    h.click("#menu-listen");
    h.pump();
    headless_finish();
    settle(&mut h, |h| h.text_content("#title") == "Malachi 3");
    assert_eq!(ids(), ["title:Mal.3", "Mal.3.18"]);
    headless_press(Command::Next);
    settle(&mut h, |h| h.text_content("#title") == "Malachi 4");
    headless_press(Command::Previous);
    settle(&mut h, |h| h.text_content("#title") == "Malachi 3");
    assert!(session().starts_with("playing\tMalachi 3"), "{}", session());
    h.click("#listen-stop");
    h.pump();
}

/// A car's screen (Android Auto, Gearslip): what it offers to play, a
/// chapter chosen there, a passage asked for by voice, and Play with
/// nothing being read.
#[test]
fn listen_from_a_cars_screen() {
    use barley::speech::{Command, headless_browse, headless_press, headless_session, headless_spoken};
    let (_data, lib) = data_dir("car");
    let mut h = app(&lib, Start { place: Some("Gen 1".into()), ..Default::default() });
    let ids = || headless_spoken().into_iter().map(|(id, _)| id).collect::<Vec<_>>();
    settle(&mut h, |_| headless_browse() == "Gen.1\tGenesis 1\tContinue reading");
    // a reading plan's next chapters follow the place being read
    screen(&mut h, "plans");
    h.click("#plan-start-bible-year");
    screen(&mut h, "plans");
    settle(&mut h, |_| headless_browse().lines().count() == 3);
    assert_eq!(
        headless_browse(),
        "Gen.1\tGenesis 1\tContinue reading\nGen.2\tGenesis 2\tThe Bible in a year, day 1\nGen.3\tGenesis 3\tThe Bible in a year, day 1",
        "Genesis 1 is offered once"
    );

    // Play with nothing read: the chapter being read
    headless_press(Command::Play);
    settle(&mut h, |h| h.query("#player").is_some());
    assert!(h.text_content("#player").contains("Reading Genesis 1"), "{}", h.text_content("#player"));
    assert_eq!(ids().first().map(String::as_str), Some("title:Gen.1"));
    headless_press(Command::Stop);
    settle(&mut h, |h| h.query("#player").is_none());

    // a chapter chosen on the car's screen
    headless_press(Command::Open("Mal.4".into()));
    settle(&mut h, |h| h.text_content("#title") == "Malachi 4" && h.query("#player").is_some());
    assert_eq!(ids().first().map(String::as_str), Some("title:Mal.4"));
    assert!(headless_session().starts_with("playing\tMalachi 4"), "{}", headless_session());
    settle(&mut h, |_| headless_browse().starts_with("Mal.4"));
    // asked for by voice, while reading
    headless_press(Command::Search("Malachi chapter 3 verse 18".into()));
    settle(&mut h, |_| ids() == ["Mal.3.18"]);
    assert_eq!(h.text_content("#title"), "Malachi 3:18");
    h.click("#listen-stop");
    h.pump();
    // what can't be read is said on the car's screen, and nothing is read
    headless_press(Command::Open("Gen.2".into()));
    settle(&mut h, |_| headless_session().starts_with("error\t"));
    assert_eq!(headless_session(), "error\tGenesis 2 is not in your library.");
    assert!(ids().is_empty() && h.query("#player").is_none());
    headless_press(Command::Search("Hezekiah 4".into()));
    settle(&mut h, |_| headless_session().contains("Hezekiah"));
    assert_eq!(headless_session(), "error\tBarley didn't find “Hezekiah 4”. Ask for a book and chapter, such as John 3.");
    // "play Barley": from where reading stopped
    headless_press(Command::Search(String::new()));
    settle(&mut h, |h| h.query("#player").is_some());
    assert_eq!(ids(), ["Mal.3.18"], "where it stopped in Malachi 3");
    h.click("#listen-stop");
    h.pump();
}

#[test]
fn fullscreen_font_and_margins() {
    let (_data, lib) = data_dir("fullscreen");
    let mut h = app(&lib, Start { place: Some("Gen 1".into()), ..Default::default() });
    h.click("#menu-btn");
    h.click("#menu-fullscreen");
    h.pump();
    assert!(h.query("#menu-btn").is_none() && h.query("#tabs").is_none(), "no header or tabs");
    assert!(h.text_content(".main").contains("In the beginning"), "the reading stays");
    // Back (Escape) shows them again, as does the button
    escape(&mut h);
    h.pump();
    assert!(h.query("#menu-btn").is_some() && h.query("#tabs").is_some() && h.query("#fullscreen-exit").is_none());
    h.click("#menu-btn");
    h.click("#menu-fullscreen");
    h.click("#fullscreen-exit");
    h.pump();
    assert!(h.query("#menu-btn").is_some());

    // the font and margins are kept
    screen(&mut h, "settings");
    assert!(h.query("#font-gentium.on").is_some() && h.query("#margins-12.on").is_some(), "Gentium and normal margins at first");
    h.click("#font-sans");
    h.click("#margins-28");
    h.pump();
    assert!(h.query("#font-sans.on").is_some() && h.query("#margins-28.on").is_some());
    let st = barley_core::Settings::load(&barley_core::Store::for_library(&lib).settings_path()).unwrap();
    assert_eq!((st.font, st.margins), (barley_core::Font::Sans, 28));
}

#[test]
fn reading_plans_and_chapters_read() {
    let (data, lib) = data_dir("plans");
    let mut h = app(&lib, Start { place: Some("Gen 1".into()), ..Default::default() });
    // mark Genesis 1 read at its end
    assert_eq!(h.text_content("#mark-read"), "Mark as read");
    h.click("#mark-read");
    h.pump();
    assert_eq!(h.text_content("#mark-read"), "✓ Read");
    // plans count chapters read after they start (times are in seconds)
    std::thread::sleep(std::time::Duration::from_millis(1100));

    screen(&mut h, "plans");
    h.pump();
    let plans = h.text_content("#plans");
    assert!(plans.contains("Start a plan") && plans.contains("Old Testament: 1 of 929"), "{plans}");
    h.click("#plan-start-bible-year");
    h.pump();
    let status = h.text_content("#plan-bible-year-status");
    assert!(status.starts_with("Day 1 of 365 · on schedule · started "), "{status}");
    assert_eq!(h.text_content("#read-bible-year-0"), "Genesis 1–3");
    assert!(h.text_content("#plan-bible-year").contains("0 of 1189 chapters"), "Genesis 1 was read before the plan began");

    // ticking the day's reading moves on to the next day, ahead of schedule
    h.click("#tick-bible-year-0");
    h.pump();
    assert!(h.text_content("#plan-bible-year").contains("Day 2"), "{}", h.text_content("#plan-bible-year"));
    assert_eq!(h.text_content("#read-bible-year-0"), "Genesis 4–6");
    assert!(h.text_content("#plan-bible-year-status").contains("on schedule"), "today's reading is done");
    h.click("#tick-bible-year-0");
    h.pump();
    assert!(h.text_content("#plan-bible-year-status").contains("1 day ahead"), "{}", h.text_content("#plan-bible-year-status"));
    // a day ticked by mistake: go back to it and undo
    h.click("#plan-prev-bible-year");
    h.pump();
    assert_eq!(h.text_content("#plan-day-bible-year"), "Day 2 · done");
    h.click("#tick-bible-year-0");
    h.pump();
    assert_eq!(h.text_content("#plan-day-bible-year"), "Day 2", "still shown after undoing");
    assert_eq!(h.text_content("#read-bible-year-0"), "Genesis 4–6");
    assert!(h.text_content("#plan-bible-year-status").contains("on schedule"));
    assert!(h.text_content("#plans").contains("Genesis3 of 50"), "progress by book: {}", h.text_content("#plans"));

    // a reading opens its first chapter
    h.click("#read-bible-year-0");
    h.pump();
    assert_eq!(h.text_content("#title"), "Genesis 4");
    // not in this library, which is said
    assert!(h.text_content("#reader-pane").contains("Genesis 4"), "{}", h.text_content("#reader-pane"));

    // already part way through another plan
    screen(&mut h, "plans");
    h.pump();
    h.click("#plan-from-nt-90");
    h.pump();
    type_into(&mut h, "#plan-from-day", "11");
    h.click("#plan-from-start");
    h.pump();
    assert!(h.text_content("#plan-nt-90-status").starts_with("Day 11 of 90 · on schedule"), "{}", h.text_content("#plan-nt-90"));
    let first_ten: u32 = barley_core::plans::plan("nt-90").unwrap().days[..10].iter().flatten().map(|p| p.last - p.first + 1).sum();
    assert!(h.text_content("#read-totals").contains(&format!("New Testament: {first_ten} of 260")), "days 1–10 marked read: {}", h.text_content("#read-totals"));

    // stopping asks first
    h.click("#plan-stop-nt-90");
    h.pump();
    h.click("#plan-stop-yes");
    h.pump();
    assert!(h.query("#plan-nt-90-status").is_none() && h.query("#plan-start-nt-90").is_some());

    // kept, and shown in the chooser
    let saved = barley_core::Progress::load(&data.join("progress.json")).unwrap();
    assert!(saved.is_started("bible-year") && !saved.is_started("nt-90"));
    assert!(saved.is_read(barley_core::sheaf_refs::book("Gen").unwrap(), 1));
    drop(h);
    let mut h = app(&lib, Start { place: Some("Mal 3".into()), ..Default::default() });
    h.click("#mark-read");
    h.click("#next");
    h.pump();
    h.click("#title");
    h.pump();
    h.click("#book-Mal");
    h.pump();
    assert!(h.query("#chapter-3.read").is_some() && h.query("#chapter-4.on").is_some(), "{}", h.text_content("#chooser"));
}

/// Pump two apps until a condition holds (sync goes over real sockets).
fn settle_both(a: &mut Harness<DioxusDocument>, b: &mut Harness<DioxusDocument>, what: &str, until: impl Fn(&Harness<DioxusDocument>, &Harness<DioxusDocument>) -> bool) {
    let t = std::time::Instant::now();
    while !until(a, b) {
        assert!(t.elapsed() < std::time::Duration::from_secs(40), "timed out waiting for {what}");
        a.pump();
        b.pump();
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

#[test]
fn two_devices_pair_and_sync_labels_and_progress() {
    let (_da, lib_a) = data_dir("sync-a");
    let (data_b, lib_b) = data_dir("sync-b");
    let mut a = app(&lib_a, Start { place: Some("Gen 1".into()), ..Default::default() });
    let mut b = app(&lib_b, Start { place: Some("Gen 1".into()), ..Default::default() });

    // A shows an invitation
    screen(&mut a, "settings");
    a.pump();
    a.click("#sync-btn");
    a.pump();
    a.click("#sync-add");
    a.pump();
    assert!(a.query("#sync-qr").is_some());
    let inv = a.text_content("#sync-invite-text");
    assert!(inv.starts_with("barley-pair1:"), "{inv}");

    // B pastes it and joins
    screen(&mut b, "settings");
    b.pump();
    b.click("#sync-btn");
    b.pump();
    type_into(&mut b, "#sync-join-field", &inv);
    b.click("#sync-join");
    settle_both(&mut a, &mut b, "B to join", |_, b| b.query("#sync-this").is_some());
    assert!(b.text_content("#sync-status-msg").starts_with("Joined "), "{}", b.text_content("#sync"));
    settle_both(&mut a, &mut b, "A to list B", |a, _| a.query("#sync-this").is_some() && a.query(".device-row").is_some());

    // a label on A and a chapter read on B reach the other device
    for h in [&mut a, &mut b] {
        // Sync, then Settings, then back to the reader
        screen(h, "settings");
        h.pump();
        screen(h, "settings");
        h.pump();
    }
    a.click("#vn1");
    a.click("#label-btn");
    a.pump();
    a.click("#lb-green");
    a.pump();
    b.click("#mark-read");
    b.pump();
    settle_both(&mut a, &mut b, "the label to reach B and the read chapter to reach A", |a, b| {
        b.query_all(".row.hl-green").len() == 1 && a.text_content("#mark-read") == "✓ Read"
    });
    let saved = barley_core::Notes::load(&data_b.join("notes.json")).unwrap();
    assert_eq!(saved.all().len(), 1, "saved on B");
    assert!(std::fs::read_to_string(data_b.join("sync.json")).unwrap().contains("\"group\""));

    // choosing a relay starts sync again; the same network still works
    // (this relay doesn't exist, so it never connects)
    screen(&mut b, "settings");
    b.pump();
    b.click("#sync-btn");
    b.pump();
    b.click("#relay-own");
    b.pump();
    type_into(&mut b, "#relay-url-field", "https://127.0.0.1:9");
    b.click("#relay-own-save");
    b.pump();
    assert!(b.query("#relay-state").is_some_and(|_| b.text_content("#relay-state").contains("Not connected")), "{}", b.text_content("#sync"));
    assert!(b.query("#sync-this").is_some(), "still paired");
    a.click("#vn1");
    a.click("#label-btn");
    a.pump();
    a.click("#lb-green");
    a.pump();
    settle_both(&mut a, &mut b, "the removed label to reach B after the restart", |_, _| {
        barley_core::Notes::load(&data_b.join("notes.json")).unwrap().all().is_empty()
    });
}

#[test]
fn relay_setting_is_off_until_chosen_and_kept() {
    let (data, lib) = data_dir("relay");
    let mut h = app(&lib, Start { place: Some("Gen 1".into()), ..Default::default() });
    screen(&mut h, "settings");
    h.pump();
    h.click("#sync-btn");
    h.pump();
    assert!(h.query("#relay-off.on").is_some(), "same network only by default");
    h.click("#relay-public");
    h.pump();
    assert!(h.query("#relay-public.on").is_some());
    assert!(h.text_content("#sync-msg").contains("public relay"));
    let saved = || barley_sync::state::State::load(&data.join("sync.json"), "").unwrap().relay;
    assert_eq!(saved(), barley_sync::Relay::Public);

    // an own relay must be https
    h.click("#relay-own");
    h.pump();
    type_into(&mut h, "#relay-url-field", "http://relay.example.org");
    h.click("#relay-own-save");
    h.pump();
    assert!(h.text_content("#sync-msg").contains("https://"), "{}", h.text_content("#sync"));
    assert_eq!(saved(), barley_sync::Relay::Public, "unchanged");
    h.click("#relay-url-field");
    for _ in 0.."http://relay.example.org".len() {
        h.press(Key::Named(NamedKey::Backspace));
    }
    type_into(&mut h, "#relay-url-field", "https://relay.example.org");
    h.click("#relay-own-save");
    h.pump();
    assert_eq!(saved(), barley_sync::Relay::Own { url: "https://relay.example.org".into(), cert_pem: None });
    assert!(h.text_content("#relay-own-url").contains("https://relay.example.org"));

    h.click("#relay-off");
    h.pump();
    assert_eq!(saved(), barley_sync::Relay::Off);
}

#[test]
fn a_conflict_copy_says_what_it_is() {
    let (data, lib) = data_dir("conflict");
    let mut n = barley_core::Notes::load(&data.join("notes.json")).unwrap();
    let book = barley_core::sheaf_refs::book("Gen").unwrap();
    n.add(barley_core::Anchor::verses(book, 1, 1, 1), "The newer version.").unwrap();
    n.add(barley_core::Anchor::verses(book, 1, 1, 1), "The other version.").unwrap();
    let mut v: serde_json::Value = serde_json::from_slice(&n.export().unwrap()).unwrap();
    for note in v["notes"].as_array_mut().unwrap() {
        if note["text"] == "The other version." {
            note["conflict"] = true.into();
        }
    }
    std::fs::write(data.join("notes.json"), serde_json::to_vec(&v).unwrap()).unwrap();
    let mut h = app(&lib, Start { place: Some("Gen 1".into()), ..Default::default() });
    assert_eq!(h.query_all(".note-row .conflict").len(), 1, "shown under the verse");
    screen(&mut h, "notes");
    h.click("#nb-verse-notes");
    h.pump();
    assert_eq!(h.query_all(".notes-item .conflict").len(), 1, "and in the Notes list");
    assert!(h.text_content(".notes-item .conflict").contains("edited on two devices"));
}

#[test]
fn restore_a_backup_choosing_what_to_trust() {
    use sheaf_pack::SecretKey;
    // the old device's data, backed up
    let (old_data, old_lib) = data_dir("backup-old");
    let old = barley_core::Store::for_library(&old_lib);
    let genesis = barley_core::sheaf_refs::book("Gen").unwrap();
    let mut n = barley_core::Notes::load(&old.notes_path()).unwrap();
    n.add(barley_core::Anchor::verses(genesis, 1, 1, 1), "From the old phone.").unwrap();
    let mut p = barley_core::Progress::load(&old.progress_path()).unwrap();
    p.set_read(genesis, 1, true);
    p.save().unwrap();
    barley_core::Settings { text_size: 130, ..Default::default() }.save(&old.settings_path()).unwrap();
    let publisher = SecretKey::generate("Old Publisher").unwrap();
    old.add_key(&old.read_key(&publisher.public().to_line()).unwrap()).unwrap();
    let bytes = barley_core::backup::make(&old, "Old phone").unwrap();
    drop(old_data);

    // chosen in the picker on the new device (as MainActivity delivers it)
    let (data, lib) = data_dir("backup-new");
    let got = data.join("inbox/picked");
    std::fs::create_dir_all(&got).unwrap();
    std::fs::write(got.join("barley-backup.json"), &bytes).unwrap();
    std::fs::write(data.join("inbox").join(barley::picker::MARKER), format!("notes\n{}", got.join("barley-backup.json").display())).unwrap();
    let mut h = app(&lib, Start { place: Some("Gen 1".into()), ..Default::default() });
    h.pump();
    assert!(h.query("#restore-panel").is_some(), "the backup is shown before anything changes");
    let panel = h.text_content("#restore-panel");
    assert!(panel.contains("Old phone") && panel.contains("1 notes and bookmarks"), "{panel}");
    assert!(panel.contains("Old Publisher"));
    assert!(barley_core::Notes::load(&data.join("notes.json")).unwrap().all().is_empty(), "nothing yet");

    // restore, trusting the key
    h.click("#restore-key-0");
    h.pump();
    h.click("#restore-go");
    h.pump();
    assert!(h.query("#restore-panel").is_none());
    assert!(h.text_content("#backup-msg").contains("1 publisher key trusted"), "{}", h.text_content("#backup-msg"));
    assert_eq!(barley_core::Notes::load(&data.join("notes.json")).unwrap().all()[0].text, "From the old phone.");
    assert!(barley_core::Progress::load(&data.join("progress.json")).unwrap().is_read(genesis, 1));
    assert!(h.text_content("style").contains("font-size: 22px"), "the larger text size is in use");
    assert_eq!(barley_core::Store::for_library(&lib).keys().unwrap().len(), 1);
}

#[test]
fn sync_folder_is_shown_used_and_can_be_stopped() {
    let (data, lib) = data_dir("syncfolder");
    let peer_dir = dir("syncfolder-peer");
    // paired with another device beforehand
    {
        let me = barley_sync::Sync::start(&data.join("sync.json"), "Laptop").unwrap();
        let peer = barley_sync::Sync::start(&peer_dir.join("sync.json"), "Phone").unwrap();
        peer.join(&me.invite().unwrap()).unwrap();
        let t = std::time::Instant::now();
        while !peer.status().paired {
            assert!(t.elapsed() < std::time::Duration::from_secs(30), "pairing");
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }
    let folder = dir("syncfolder-shared");
    let mut st = barley_sync::state::State::load(&data.join("sync.json"), "").unwrap();
    st.folder = Some(folder.display().to_string());
    st.save().unwrap();

    let mut h = app(&lib, Start { place: Some("Gen 1".into()), ..Default::default() });
    screen(&mut h, "settings");
    h.pump();
    h.click("#sync-btn");
    h.pump();
    assert!(h.text_content("#sync-folder").contains(&folder.display().to_string()));
    settle(&mut h, |h| h.text_content("#sync-folder-state").starts_with("Checked"));
    let top = folder.join(barley_sync::folder::TOP);
    let files: Vec<_> = std::fs::read_dir(&top).unwrap().flatten().flat_map(|g| std::fs::read_dir(g.path()).unwrap().flatten()).collect();
    assert_eq!(files.len(), 1, "this device's file");

    h.click("#sync-folder-stop");
    h.pump();
    assert!(h.text_content("#sync-msg").contains("no longer syncs through the folder"));
    assert!(barley_sync::state::State::load(&data.join("sync.json"), "").unwrap().folder.is_none());
    assert!(h.query("#sync-folder").is_none() && h.query("#sync-folder-choose").is_some());
}

#[test]
fn the_scrolling_test_runs_over_the_reader_and_reports() {
    let (_data, lib) = data_dir("scrolltest");
    let mut h = app(&lib, Start { place: Some("Gen 1".into()), ..Default::default() });
    screen(&mut h, "settings");
    h.pump();
    h.click("#scroll-test-start");
    h.pump();
    assert!(h.query("#settings").is_none(), "the reader is shown for the test");
    assert!(h.text_content("#scroll-test").contains("drag the text up and down"));
    // headless there is no GPU renderer: the test says it couldn't measure
    let t = std::time::Instant::now();
    while h.query("#scroll-test-close").is_none() && t.elapsed() < std::time::Duration::from_secs(15) {
        h.pump();
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(h.text_content("#scroll-test").contains("Too few frames"), "{}", h.text_content("#scroll-test"));
    h.click("#scroll-test-close");
    h.pump();
    assert!(h.query("#scroll-test").is_none());
}

/// Two English Bibles of Genesis 1:1–40, one with short verses and one with
/// long ones, so that the same verse sits at different heights in each.
fn two_bibles(tag: &str) -> PathBuf {
    let d = dir(tag).join("library");
    std::fs::create_dir_all(&d).unwrap();
    for (id, words) in [("test.short", 3usize), ("test.long", 40)] {
        let mut w = Writer::create(d.join(format!("{id}.sheaf"))).unwrap();
        meta(&mut w, id, "en", "bible.kjv", &[]);
        w.add_scheme("bible.kjv", "bible", "KJV").unwrap();
        w.add_stream("main", "", "text").unwrap();
        w.add_layer(&layer("strongs")).unwrap();
        for v in 1..=40 {
            let text: Vec<String> = (0..words).map(|i| format!("word{v}x{i}")).collect();
            let pairs: Vec<(&str, &str)> = text.iter().map(|t| (t.as_str(), "")).collect();
            verse(&mut w, "bible.kjv", &format!("Gen.1.{v}"), &pairs);
        }
        w.finish().unwrap();
    }
    d
}

#[test]
fn a_phone_held_upright_shows_two_bibles_as_panes_that_follow_each_other() {
    let lib = two_bibles("split");
    // a phone held upright
    let mut h = Harness::wrap(headless_document(AppProps { library_dir: lib.clone(), start: Start { place: Some("Gen 1".into()), ..Default::default() } }, 400, 760, 1.0));
    for _ in 0..4 {
        h.pump();
    }
    // at first side by side, verse by verse, each verse starting with its number
    assert!(h.query(".split-pane").is_none(), "side by side unless chosen");
    let (c0, c1) = (h.layout_rect("#v1 .cell:first-child"), h.layout_rect("#v1 .cell:last-child"));
    assert!(c1.x > c0.x + 100.0 && c0.y == c1.y, "two columns: {c0:?} {c1:?}");
    assert_eq!(h.layout_rect("#v1 > .vnum").width, 0.0, "no number column");
    // (an inline span: Blitz gives it a client rect, not a layout box)
    let n = h.base().get_client_bounding_rect(h.node("#v1 .cell:last-child .vn-cell")).unwrap();
    assert!(n.width > 0.0, "the number starts each column's verse");
    h.click_at((n.x + n.width / 2.0) as f32, (n.y + n.height / 2.0) as f32);
    h.pump();
    assert_eq!(h.query_all(".row.picked").len(), 1, "tapping it picks the verse");
    h.click_at((n.x + n.width / 2.0) as f32, (n.y + n.height / 2.0) as f32);

    // chosen in Settings: a pane for each Bible
    screen(&mut h, "settings");
    h.click("#upright-panes");
    screen(&mut h, "settings");
    for _ in 0..4 {
        h.pump();
    }
    assert_eq!(h.query_all(".split-pane").len(), 2, "a pane per Bible");
    assert_eq!(h.text_content(".split-pane .pane-label"), "LONG");
    verse_rows(&mut h);

    // scroll the top pane so verse 20 is at its top
    let y = |h: &Harness<DioxusDocument>, sel: &str| h.layout_rect(sel).y as f64;
    let at20 = |h: &Harness<DioxusDocument>, k: usize| y(h, &format!("#split-{k} #v20")) - y(h, &format!("#split-{k} .pane-top"));
    let (top0, top1) = (at20(&h, 0), at20(&h, 1));
    assert!(top0 > 1000.0 && top1 > 100.0 && top1 < top0 / 3.0, "verse 20 at different heights: {top0}, {top1}");
    h.wheel_at(200.0, 300.0, 0.0, -top0);
    let scroll = |h: &Harness<DioxusDocument>, k: usize| h.base().get_node(h.node(&format!("#split-{k}"))).unwrap().scroll_offset().y;
    let t = std::time::Instant::now();
    while (scroll(&h, 1) - top1).abs() > 2.0 && t.elapsed() < std::time::Duration::from_secs(5) {
        h.pump();
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!((scroll(&h, 0) - top0).abs() < 2.0, "the top pane scrolled: {} vs {top0}", scroll(&h, 0));
    assert!((scroll(&h, 1) - top1).abs() < 2.0, "the other pane followed to verse 20: {} vs {top1}", scroll(&h, 1));

    // and the other way: scrolling the lower pane moves the upper one
    let at30 = |h: &Harness<DioxusDocument>, k: usize| y(h, &format!("#split-{k} #v30")) - y(h, &format!("#split-{k} .pane-top"));
    let (to0, to1) = (at30(&h, 0), at30(&h, 1));
    // (a point in the lower half of the window: the harness gives layout
    // positions relative to the parent)
    h.wheel_at(200.0, 700.0, 0.0, -(to1 - scroll(&h, 1)));
    let t = std::time::Instant::now();
    while (scroll(&h, 0) - to0).abs() > 2.0 && t.elapsed() < std::time::Duration::from_secs(5) {
        h.pump();
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!((scroll(&h, 0) - to0).abs() < 2.0, "the upper pane followed to verse 30: {} vs {to0}", scroll(&h, 0));

    // in paragraphs a verse has no box of its own: the panes follow by the
    // share of the paragraph's text before the verse (every verse here is as
    // long as the next, so verse 20 starts 19/40 of the way through)
    screen(&mut h, "settings");
    h.click("#paragraphs");
    screen(&mut h, "settings");
    for _ in 0..4 {
        h.pump();
    }
    let para = |h: &Harness<DioxusDocument>, k: usize| {
        let r = h.layout_rect(&format!("#split-{k} .para"));
        (r.y as f64 - y(h, &format!("#split-{k} .pane-top")), r.height as f64)
    };
    let ((p0, h0), (p1, h1)) = (para(&h, 0), para(&h, 1));
    let (want0, want1) = (p0 + h0 * 19.0 / 40.0, p1 + h1 * 19.0 / 40.0);
    // (back from Settings, the panes return to their verse first)
    for _ in 0..15 {
        h.pump();
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    h.wheel_at(200.0, 300.0, 0.0, -(want0 - scroll(&h, 0)));
    let t = std::time::Instant::now();
    while (scroll(&h, 1) - want1).abs() > 2.0 && t.elapsed() < std::time::Duration::from_secs(5) {
        h.pump();
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!((scroll(&h, 1) - want1).abs() < 2.0, "paragraphs: the lower pane followed to verse 20: {} vs {want1}", scroll(&h, 1));

    // wide (or turned sideways): side by side again
    let mut h = Harness::wrap(headless_document(AppProps { library_dir: lib, start: Start { place: Some("Gen 1".into()), ..Default::default() } }, 1000, 700, 1.0));
    for _ in 0..4 {
        h.pump();
    }
    assert!(h.query(".split-pane").is_none(), "side by side");
}

#[test]
fn a_word_selects_its_whole_phrase() {
    let d = library("phrase");
    // "the" in "In the beginning", three English words for one Hebrew word
    let mut h = app(&d, Start { place: Some("Gen 1".into()), word: Some(("TRANS".into(), "Gen.1.1!2".into())), ..Default::default() });
    h.pump();
    assert_eq!(h.text_content("#study-word"), "In the beginning", "the panel names the phrase");
    let sel: Vec<String> = h.query_all(".w.sel").into_iter().map(|n| h.base().get_node(n).unwrap().text_content()).collect();
    assert_eq!(sel.len(), 3, "In, the and beginning are all selected: {sel:?}");
    assert!(h.text_content("#panel").contains("H7225"));
    // a word of its own ("God") is alone
    let mut h = app(&d, Start { place: Some("Gen 1".into()), word: Some(("TRANS".into(), "Gen.1.1!4".into())), ..Default::default() });
    h.pump();
    assert_eq!(h.text_content("#study-word"), "God");
    assert_eq!(h.query_all(".w.sel").len(), 1);
}

/// One Bible with Genesis 1 to 4, each chapter a few screens long.
fn four_chapters(tag: &str) -> PathBuf {
    let d = dir(tag).join("library");
    std::fs::create_dir_all(&d).unwrap();
    let mut w = Writer::create(d.join("long.sheaf")).unwrap();
    meta(&mut w, "test.long", "en", "bible.kjv", &[]);
    w.add_scheme("bible.kjv", "bible", "KJV").unwrap();
    w.add_stream("main", "", "text").unwrap();
    w.add_layer(&layer("strongs")).unwrap();
    for c in 1..=4 {
        for v in 1..=40 {
            let text: Vec<String> = (0..20).map(|i| format!("word{c}x{v}x{i}")).collect();
            let pairs: Vec<(&str, &str)> = text.iter().map(|t| (t.as_str(), "")).collect();
            verse(&mut w, "bible.kjv", &format!("Gen.{c}.{v}"), &pairs);
        }
    }
    w.finish().unwrap();
    d
}

#[test]
fn reading_runs_on_into_the_chapters_before_and_after() {
    let lib = four_chapters("continuous");
    let mut h = app(&lib, Start { place: Some("Gen 2".into()), ..Default::default() });
    verse_rows(&mut h);
    let scroll = |h: &Harness<DioxusDocument>| h.base().get_node(h.node("#reader-pane")).unwrap().scroll_offset().y;
    // a mark's place in the text (client rects of the pane's content share its scroll)
    let at = |h: &Harness<DioxusDocument>, sel: &str| {
        let y = |s: &str| h.base().get_client_bounding_rect(h.node(s)).unwrap().y;
        y(sel) - y("#reader-pane .pane-top")
    };
    let exists = |h: &Harness<DioxusDocument>, sel: &str| h.query(sel).is_some();

    // the chapter before is loaded above, and Genesis 2 stays where it was
    settle(&mut h, |h| exists(h, "#ch-Gen-1"));
    // (until the layout after the load, which takes longer on a busy machine)
    settle(&mut h, |h| at(h, "#ch-Gen-2") > 1000.0 && (scroll(h) - at(h, "#ch-Gen-2")).abs() < 2.0);
    assert!(at(&h, "#ch-Gen-2") > 1000.0, "Genesis 1 is above");
    assert!((scroll(&h) - at(&h, "#ch-Gen-2")).abs() < 2.0, "Genesis 2 still at the top: {} vs {}", scroll(&h), at(&h, "#ch-Gen-2"));
    assert_eq!(h.text_content("#title"), "Genesis 2");

    // read on: near the end of Genesis 2, Genesis 3 follows
    let end = at(&h, "#ch-Gen-2") + (at(&h, "#ch-Gen-2") - at(&h, "#ch-Gen-1"));
    h.wheel_at(600.0, 400.0, 0.0, -(end - 900.0 - scroll(&h)));
    settle(&mut h, |h| exists(h, "#ch-Gen-3"));
    assert_eq!(h.text_content("#title"), "Genesis 2");
    // scrolled into Genesis 3, it becomes the current chapter
    std::thread::sleep(std::time::Duration::from_millis(300));
    h.wheel_at(600.0, 400.0, 0.0, -(at(&h, "#ch-Gen-3") + 50.0 - scroll(&h)));
    settle(&mut h, |h| h.text_content("#title") == "Genesis 3");
    // its verses can be picked: what is offered acts on Genesis 3
    assert!(exists(&h, "#vn5"), "the chapter jumped to keeps plain ids");
    h.click("#vn5-3");
    h.pump();
    assert!(h.query_all(".row.picked").len() == 1);
    assert_eq!(h.text_content("#title"), "Genesis 3");

    // back up to the top: Genesis 1 becomes current again
    h.click("#vn5-3");
    std::thread::sleep(std::time::Duration::from_millis(300));
    h.wheel_at(600.0, 400.0, 0.0, scroll(&h) + 100.0);
    settle(&mut h, |h| h.text_content("#title") == "Genesis 1");
    assert_eq!(scroll(&h), 0.0);
}

/// Two Bibles of Genesis 1 (40 verses), each verse a paragraph of its own.
fn two_bibles_in_paragraphs(tag: &str) -> PathBuf {
    let d = dir(tag).join("library");
    std::fs::create_dir_all(&d).unwrap();
    for (id, words) in [("test.short", 3usize), ("test.long", 40)] {
        let mut w = Writer::create(d.join(format!("{id}.sheaf"))).unwrap();
        meta(&mut w, id, "en", "bible.kjv", &[]);
        w.add_scheme("bible.kjv", "bible", "KJV").unwrap();
        w.add_stream("main", "", "text").unwrap();
        w.add_layer(&layer("strongs")).unwrap();
        w.add_layer(&layer("paragraph.before")).unwrap();
        for v in 1..=40 {
            let text: Vec<String> = (0..words).map(|i| format!("word{v}x{i}")).collect();
            let pairs: Vec<(&str, &str)> = text.iter().map(|t| (t.as_str(), "")).collect();
            let ps = verse(&mut w, "bible.kjv", &format!("Gen.1.{v}"), &pairs);
            w.add_token_value("paragraph.before", ps[0], 0, "p").unwrap();
        }
        w.finish().unwrap();
    }
    d
}

#[test]
fn the_reader_stays_at_its_verse_when_bibles_are_hidden_or_another_screen_shown() {
    let lib = two_bibles_in_paragraphs("keep");
    let mut h = app(&lib, Start { place: Some("Gen 1".into()), ..Default::default() });
    let scroll = |h: &Harness<DioxusDocument>| h.base().get_node(h.node("#reader-pane")).unwrap().scroll_offset().y;
    let at = |h: &Harness<DioxusDocument>, sel: &str| {
        let y = |s: &str| h.base().get_client_bounding_rect(h.node(s)).unwrap().y;
        y(sel) - y("#reader-pane .pane-top")
    };
    // two Bibles: a row per verse
    settle(&mut h, |h| h.query("#v20").is_some());
    std::thread::sleep(std::time::Duration::from_millis(100));
    h.wheel_at(600.0, 400.0, 0.0, -(at(&h, "#v20") - scroll(&h)));
    settle(&mut h, |h| (scroll(h) - at(h, "#v20")).abs() < 2.0);
    // wait for the scroll to be taken in (the reader notes its top verse)
    for _ in 0..10 {
        h.pump();
        std::thread::sleep(std::time::Duration::from_millis(20));
    }

    // one Bible left: paragraphs instead of rows, verse 20 still at the top
    h.click("#col-SHORT");
    settle(&mut h, |h| h.query(".para").is_some() && h.query("#vn20").is_some() && (scroll(h) - at(h, "#vn20")).abs() < 30.0);
    assert!(at(&h, "#vn20") > 1000.0, "verse 20 is far down: {}", at(&h, "#vn20"));

    // another screen and back
    let before = scroll(&h);
    screen(&mut h, "settings");
    screen(&mut h, "settings");
    settle(&mut h, |h| h.query("#vn20").is_some() && (scroll(h) - before).abs() < 2.0);
}

/// One Bible with 40 short chapters (Psalm-like: three verses each).
fn short_chapters(tag: &str) -> PathBuf {
    let d = dir(tag).join("library");
    std::fs::create_dir_all(&d).unwrap();
    let mut w = Writer::create(d.join("short.sheaf")).unwrap();
    meta(&mut w, "test.short", "en", "bible.kjv", &[]);
    w.add_scheme("bible.kjv", "bible", "KJV").unwrap();
    w.add_stream("main", "", "text").unwrap();
    w.add_layer(&layer("strongs")).unwrap();
    for c in 1..=40 {
        for v in 1..=3 {
            let text: Vec<String> = (0..12).map(|i| format!("w{c}x{v}x{i}")).collect();
            let pairs: Vec<(&str, &str)> = text.iter().map(|t| (t.as_str(), "")).collect();
            verse(&mut w, "bible.kjv", &format!("Ps.{c}.{v}"), &pairs);
        }
    }
    w.finish().unwrap();
    d
}

/// Short chapters: the reader loads enough of them around the place and
/// then stays still (it once loaded one and dropped another for ever).
#[test]
fn with_short_chapters_the_reader_settles() {
    let lib = short_chapters("short");
    let mut h = app(&lib, Start { place: Some("Ps 20".into()), ..Default::default() });
    let scroll = |h: &Harness<DioxusDocument>| h.base().get_node(h.node("#reader-pane")).unwrap().scroll_offset().y;
    let shown = |h: &Harness<DioxusDocument>| h.query_all(".chapter-top").len();
    for _ in 0..100 {
        h.pump();
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let (s, n) = (scroll(&h), shown(&h));
    assert!(n > 5, "enough short chapters to fill a few screens each way: {n}");
    for _ in 0..50 {
        h.pump();
        std::thread::sleep(std::time::Duration::from_millis(20));
        assert_eq!((scroll(&h), shown(&h)), (s, n), "nothing moves once loaded");
    }
    assert_eq!(h.text_content("#title"), "Psalms 20");
}

/// Hold a tab half a second (its menu opens).
fn hold(h: &mut Harness<DioxusDocument>, sel: &str) {
    let r = h.base().get_client_bounding_rect(h.node(sel)).unwrap();
    let (x, y) = ((r.x + r.width / 2.0) as f32, (r.y + r.height / 2.0) as f32);
    h.touch_down(1, x, y);
    for _ in 0..35 {
        h.pump();
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    h.touch_up(1, x, y);
    h.pump();
}

/// The main row's tabs (not the panes', nor +).
fn main_tabs(h: &Harness<DioxusDocument>) -> Vec<String> {
    h.query_all("#tabs .tab:not(.plus)").into_iter().map(|n| h.base().get_node(n).unwrap().text_content()).collect()
}

/// The Bibles shown: their tabs that are on, in order (the header doesn't name them).
fn shown_bibles(h: &Harness<DioxusDocument>) -> String {
    h.query_all("#tabs .tab.on:not(.book)").into_iter().map(|n| h.base().get_node(n).unwrap().text_content()).collect::<Vec<_>>().join(" · ")
}

fn tab_names(h: &Harness<DioxusDocument>) -> Vec<String> {
    h.query_all(".tab").into_iter().map(|n| h.base().get_node(n).unwrap().text_content()).collect()
}

#[test]
fn the_header_tabs_menu_and_search() {
    let (data, lib) = data_dir("header");
    let mut h = app(&lib, Start { place: Some("Gen 1".into()), ..Default::default() });
    assert_eq!(tab_names(&h), ["ORIG", "TRANS", "+"], "a tab per Bible, and + to open more");
    assert_eq!(shown_bibles(&h), "ORIG · TRANS");

    // tap: hide and show
    h.click("#col-ORIG");
    h.pump();
    assert_eq!(shown_bibles(&h), "TRANS");
    h.click("#col-ORIG");
    h.pump();
    assert_eq!(shown_bibles(&h), "ORIG · TRANS");

    // hold: the tab's menu; Interlinear for the Hebrew one
    hold(&mut h, "#col-ORIG");
    assert!(h.query("#tab-menu").is_some(), "holding opens the menu");
    assert_eq!(shown_bibles(&h), "ORIG · TRANS", "the hold isn't also a tap");
    h.click("#tab-interlinear");
    h.pump();
    assert!(h.query("#tab-menu").is_none());
    assert_eq!(h.query_all("#v1 .card").len(), 3, "the Hebrew as word cards");
    hold(&mut h, "#col-ORIG");
    assert!(h.text_content("#tab-interlinear").contains("✓"));
    h.click("#tab-interlinear");
    h.pump();
    assert!(h.query(".card").is_none());

    // close, then open again with +: at the end
    hold(&mut h, "#col-ORIG");
    h.click("#tab-close");
    h.pump();
    assert_eq!(tab_names(&h), ["TRANS", "+"]);
    h.click("#add-tab");
    h.pump();
    assert!(h.text_content("#add-list").contains("ORIG"));
    h.click("#add-ORIG");
    h.pump();
    assert!(h.query("#add-list").is_none());
    assert_eq!(tab_names(&h), ["TRANS", "ORIG", "+"]);
    assert_eq!(shown_bibles(&h), "TRANS · ORIG", "side by side in tab order");
    // and back to the left
    hold(&mut h, "#col-ORIG");
    assert!(h.query("#tab-right").is_none(), "already last");
    h.click("#tab-left");
    h.pump();
    assert_eq!(tab_names(&h), ["ORIG", "TRANS", "+"]);
    h.click("#shade");
    h.pump();
    assert!(h.query("#tab-menu").is_none(), "tapping outside closes the menu");

    // ☰: the other screens; back to reading from the header
    h.click("#menu-btn");
    assert!(h.query("#menu").is_some());
    h.click("#menu-notes");
    h.pump();
    assert!(h.query("#menu").is_none() && h.query("#screen-notes").is_some());
    assert!(h.query("#tabs").is_none(), "tabs belong to the reader");
    h.click("#to-reader");
    h.pump();
    assert!(h.query("#tabs").is_some());

    // search: a reference goes there; words are searched
    h.click("#search-open");
    h.pump();
    h.click("#search");
    h.type_text("mal 3:18");
    h.pump();
    assert_eq!(h.text_content("#goto-row"), "Go to Malachi 3:18 ›");
    h.press(Key::Named(NamedKey::Enter));
    h.pump();
    assert_eq!(h.text_content("#title"), "Malachi 3:18");
    search_for(&mut h, "god said");
    assert!(h.text_content("#results-head").contains("1 verses"), "{}", h.text_content("#results-head"));

    // the tabs are remembered
    drop(h);
    let r = barley_core::Reading::load(&data.join("reading.json")).unwrap();
    assert_eq!(r.tabs, ["test.orig", "test.trans"]);
}

/// The two-Bible library, with a commentary on Genesis 1 and a dictionary.
fn library_with_books(tag: &str) -> PathBuf {
    let d = library(tag);
    let span = |id| LayerDef { id, kind: LayerKind::SpanAttr, search: false, value_scheme: None, description: "", license: None, attribution: None };
    let meta2 = |w: &mut Writer, id: &str, profile: &str, vers: &str, abbrev: &str| {
        meta(w, id, "en", vers, &[("resource.abbreviation", abbrev)]);
        w.set_meta("resource.profile", profile).unwrap();
    };
    let mut w = Writer::create(d.join("comm.sheaf")).unwrap();
    meta2(&mut w, "test.comm", "commentary", "commentary.t", "COMM");
    w.add_scheme("commentary.t", "commentary", "").unwrap();
    w.add_scheme("bible.kjv", "bible", "KJV").unwrap();
    w.add_stream("main", "", "").unwrap();
    w.add_layer(&span("passage")).unwrap();
    for (i, (key, text)) in [("Gen.1", "About the first chapter"), ("Gen.1.1-Gen.1.2", "About the beginning")].into_iter().enumerate() {
        let p = w.push_token("main", text, "").unwrap();
        w.add_span_attr("passage", p, p, &format!("bible.kjv:{key}")).unwrap();
        w.add_unit("commentary.t", key, i as u32 + 1, p, p).unwrap();
    }
    w.finish().unwrap();
    let mut w = Writer::create(d.join("dict.sheaf")).unwrap();
    meta2(&mut w, "test.dict", "dictionary", "dictionary.t", "DICT");
    w.set_meta("text.tokens", "run").unwrap();
    w.add_scheme("dictionary.t", "dictionary", "").unwrap();
    w.add_stream("main", "", "").unwrap();
    for id in ["headword", "ref"] {
        w.add_layer(&span(id)).unwrap();
    }
    for (i, (key, word, text, link)) in [("AARON", "Aaron", "The brother of Moses.", Some("MOSES")), ("MOSES", "Moses", "Drawn out of the water.", None), ("AARONITES", "Aaronites", "Sons of the priest.", None)].into_iter().enumerate() {
        let p = w.push_token("main", text, "").unwrap();
        w.add_span_attr("headword", p, p, word).unwrap();
        if let Some(l) = link {
            w.add_span_attr("ref", p, p, &format!("dictionary.t:{l}")).unwrap();
        }
        w.add_unit("dictionary.t", key, i as u32 + 1, p, p).unwrap();
    }
    w.finish().unwrap();
    d
}

/// Compare (the picked verses in every Bible) and the Passage Guide.
#[test]
fn compare_and_the_passage_guide() {
    let lib = library_with_books("guide");
    let mut h = app(&lib, Start { place: Some("Gen 1".into()), ..Default::default() });
    verse_rows(&mut h);
    h.click("#vn1");
    h.click("#compare");
    h.pump();
    assert_eq!(h.text_content("#guide-title"), "Compare · Genesis 1:1");
    assert!(h.text_content("#cmp-ORIG").contains("בְּרֵאשִׁית"), "{}", h.text_content("#cmp-ORIG"));
    assert!(h.text_content("#cmp-TRANS").contains("In the beginning God created"));
    assert!(h.query("#guide-word-0").is_none() && h.query("#pickbar").is_none(), "only the comparison; the pick is done");
    // hidden Bibles are compared too
    h.click("#col-ORIG");
    h.pump();
    assert!(h.query("#cmp-ORIG").is_some());

    // the whole guide
    h.click("#guide-more");
    h.pump();
    assert_eq!(h.text_content("#guide-title"), "Passage Guide · Genesis 1:1");
    assert!(h.text_content("#guide-comm-0").contains("Genesis 1:1-2"), "{}", h.text_content("#guide-comm-0"));
    assert_eq!(h.query_all("[id^=guide-word-]").len(), 3, "the Hebrew words with Strong's numbers");
    assert!(h.text_content("#guide-word-0").contains("only here in ORIG"), "{}", h.text_content("#guide-word-0"));
    assert!(h.query("#guide-notes-none").is_some());
    // its commentaries open in the commentary panel
    h.click("#guide-comm");
    h.pump();
    assert!(h.query("#guide-title").is_none());
    assert!(h.text_content("#comm-about").contains("Genesis 1:1"), "{}", h.text_content("#comm-about"));
    escape(&mut h);
    h.pump();

    // a word opens word study in its place; Back (Escape) closes the guide
    h.click("#col-ORIG");
    verse_rows(&mut h);
    h.click("#vn1");
    h.click("#guide");
    h.pump();
    h.click("#guide-word-0");
    h.pump();
    assert!(h.query("#guide-title").is_none() && h.query("#panel").is_some(), "word study instead");
    escape(&mut h);
    h.click("#vn1");
    h.click("#guide");
    h.pump();
    assert!(h.query("#guide-title").is_some());
    escape(&mut h);
    h.pump();
    assert!(h.query("#guide-title").is_none());
}

#[test]
fn commentaries_and_dictionaries_open_as_tabs() {
    let lib = library_with_books("books");
    let mut h = app(&lib, Start { place: Some("Gen 1".into()), ..Default::default() });

    // + lists them by kind, with a chip for each kind
    h.click("#add-tab");
    h.pump();
    assert!(h.query("#chip-commentaries").is_some() && h.query("#chip-dictionaries").is_some());
    h.click("#chip-dictionaries");
    h.pump();
    assert!(h.query("#add-DICT").is_some() && h.query("#add-COMM").is_none(), "only dictionaries");
    h.click("#chip-all");
    h.pump();

    // a commentary: alone, on the chapter being read
    h.click("#add-COMM");
    h.pump();
    assert!(h.query("#col-COMM.on").is_some() && shown_bibles(&h).is_empty());
    let text = h.text_content("#comm-tab");
    assert!(text.contains("About the first chapter") && text.contains("About the beginning"), "{text}");
    assert!(text.find("first chapter") < text.find("beginning"), "the chapter's introduction first");
    assert!(h.query(".row").is_none() && h.query(".para").is_none(), "in place of the Bibles");
    h.click("#next");
    h.pump();
    assert_eq!(h.text_content("#title"), "Malachi 3");
    assert!(h.query("#comm-none").is_some(), "nothing on Malachi 3");
    // a Bible tab brings the Bibles back, that one shown
    h.click("#col-TRANS");
    h.pump();
    assert!(h.query("#comm-tab").is_none());
    assert!(shown_bibles(&h).contains("TRANS"));

    // a dictionary: an entry, the next one, a word found, a link followed
    h.click("#add-tab");
    h.click("#add-DICT");
    h.pump();
    assert_eq!(h.text_content("#title"), "Aaron");
    assert!(h.text_content("#dict-text").contains("brother of Moses"));
    h.click("#next");
    h.pump();
    assert_eq!(h.text_content("#dict-headword"), "Moses");
    h.click("#prev");
    h.pump();
    assert_eq!(h.text_content("#title"), "Aaron");
    h.click("#dict-word");
    h.type_text("aaron");
    h.pump();
    assert_eq!(h.text_content("#dict-hit-0"), "Aaron");
    assert_eq!(h.text_content("#dict-hit-1"), "Aaronites");
    h.click("#dict-hit-1");
    h.pump();
    assert_eq!(h.text_content("#dict-headword"), "Aaronites");

    // their menu: no Interlinear; closing one shows the Bibles again
    hold(&mut h, "#col-DICT");
    assert!(h.query("#tab-interlinear").is_none());
    h.click("#tab-close");
    h.pump();
    assert!(h.query("#dict-tab").is_none() && h.query("#col-DICT").is_none());
}

#[test]
fn interlinear_from_a_translation_with_the_original_closed() {
    let lib = library("interlinear");
    let mut h = app(&lib, Start { place: Some("Gen 1".into()), ..Default::default() });
    hold(&mut h, "#col-ORIG");
    h.click("#tab-close");
    h.pump();
    hold(&mut h, "#col-TRANS");
    assert!(h.text_content("#tab-interlinear").contains("Hebrew"), "{}", h.text_content("#tab-interlinear"));
    h.click("#tab-interlinear");
    h.pump();
    assert_eq!(h.query_all("#v1 .card").len(), 3, "the Hebrew as cards, though its tab is closed");
    assert!(h.text_content("#v1 .card").contains("In the beginning"), "glossed from the translation");
}

#[test]
fn the_crash_log_is_shown_copied_and_cleared() {
    let (data, lib) = data_dir("crashlog");
    std::fs::write(data.join("crash.log"), "== 2026-12-13 10:30:12 UTC · Barley 0.1.0 · thread main\npanicked at src/app.rs:1:1:\nsomething broke\n\n").unwrap();
    let mut h = app(&lib, Start { place: Some("Gen 1".into()), ..Default::default() });
    screen(&mut h, "settings");
    assert!(h.text_content("#crash-log").contains("something broke"));
    h.click("#crash-copy");
    h.pump();
    assert!(barley::share::headless_copied().is_some_and(|c| c.contains("something broke")));
    h.click("#crash-clear");
    h.pump();
    assert!(h.query("#crash-log").is_none() && h.query("#crash-log-empty").is_some());
    assert!(!data.join("crash.log").exists());
}

/// Click the middle of an inline span (which has no layout box of its own
/// here; its client rect is right while the page is at its top).
fn click_span(h: &mut Harness<DioxusDocument>, sel: &str) {
    let r = h.base().get_client_bounding_rect(h.node(sel)).unwrap();
    h.click_at((r.x + r.width / 2.0) as f32, (r.y + r.height / 2.0) as f32);
}

/// The test library with a book (SPEC.md §14): a part with two sermons, and
/// a last section.
fn library_with_a_book(tag: &str) -> PathBuf {
    use sheaf_import_commentary::{NoteMark, Run, Section, write_book};
    let d = library(tag);
    let run = |text: &str, refs: &[&str], notes: &[&str]| Run {
        text: text.into(),
        space: true,
        refs: refs.iter().map(|s| s.to_string()).collect(),
        footnotes: notes.iter().map(|s| s.to_string()).collect(),
        break_before: Some("par"),
        ..Run::default()
    };
    // a note with marks (SPEC §12.3): a title in italics, a Greek word
    let note = "See Mal. iii. 18 and Romans 10:17; Augustine, De Civitate Dei, on ἐλπίς.";
    let at = |s: &str| note[..note.find(s).unwrap()].chars().count();
    let mark = |layer, s: &str, value: &str| NoteMark { layer, start: at(s), len: s.chars().count(), value: value.into() };
    let hope = Run { note_marks: vec![vec![mark("style", "De Civitate Dei", "i"), mark("lang", "ἐλπίς", "grc")]], ..run("Hope comes by hearing.", &["Gen.1.2"], &[note]) };
    let sections = vec![
        Section { title: "Part I".into(), depth: 0, runs: vec![], ..Default::default() },
        Section { title: "Hope".into(), depth: 1, runs: vec![hope], ..Default::default() },
        Section { title: "Faith".into(), depth: 1, runs: vec![run("Faith is the substance;", &[], &[]), run("on love, see the last sermon.", &["section:3"], &[])], ..Default::default() },
        Section { title: "Love".into(), depth: 0, runs: vec![run("The greatest of these.", &[], &[])], ..Default::default() },
    ];
    let meta: Vec<(String, String)> = [
        ("resource.id", "test.sermons"), ("resource.version", "1"), ("resource.title", "Sermons on Hope"), ("resource.abbreviation", "SERM"), ("resource.language", "en"),
        ("license.spdx", "LicenseRef-public-domain"), ("license.permitted_uses", "display"), ("provenance.source", "t"), ("provenance.converter", "t"), ("book.author", "A. Writer"),
    ]
    .map(|(a, b)| (a.to_string(), b.to_string()))
    .to_vec();
    write_book(&sections, &meta, "sermons", &d.join("sermons.sheaf")).unwrap();
    d
}

/// A book with a cover and a picture larger than Barley shows in the text.
fn library_with_a_picture_book(tag: &str) -> PathBuf {
    use sheaf_import_commentary::{Picture, Run, RunBuilder, Section, write_book_with};
    let d = library(tag);
    let png = |w: u32, h: u32| {
        let img = image::RgbImage::from_fn(w, h, |x, y| image::Rgb([(x % 256) as u8, (y % 256) as u8, 128]));
        let mut out = Vec::new();
        img.write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png).unwrap();
        out
    };
    let mut b = RunBuilder::default();
    b.text("Before the picture.", &[], &[], None);
    b.begin_figure("plate1");
    b.text("The pilgrim at the gate", &[], &[], None);
    b.end_figure("A man knocking at a gate");
    b.text("After the picture.", &[], &[], None);
    let runs: Vec<Run> = b.take();
    let sections = vec![Section { title: "The Gate".into(), depth: 0, runs, ..Default::default() }];
    let pics = vec![
        Picture { id: "cover".into(), alt: "The cover".into(), data: png(300, 450), ..Default::default() },
        Picture { id: "plate1".into(), alt: "A man knocking at a gate".into(), attribution: Some("H. Copping".into()), data: png(1600, 1000), ..Default::default() },
    ];
    let meta: Vec<(String, String)> = [
        ("resource.id", "test.pictures"), ("resource.version", "1"), ("resource.title", "A Book of Pictures"), ("resource.abbreviation", "PICS"), ("resource.language", "en"),
        ("license.spdx", "LicenseRef-public-domain"), ("license.permitted_uses", "display"), ("provenance.source", "t"), ("provenance.converter", "t"), ("resource.cover", "cover"),
    ]
    .map(|(a, b)| (a.to_string(), b.to_string()))
    .to_vec();
    write_book_with(&sections, &pics, &meta, "pictures", &d.join("pictures.sheaf")).unwrap();
    d
}

#[test]
fn pictures_are_shown_before_their_captions_and_open_full_screen() {
    let lib = library_with_a_picture_book("pictures");
    let mut h = app(&lib, Start { place: Some("Gen 1".into()), ..Default::default() });
    h.click("#add-tab");
    h.pump();
    h.click("#add-PICS");
    h.pump();
    // the picture, made smaller for the text, before its caption
    let text = h.text_content("#book-text");
    assert!(text.contains("Before the picture.") && text.contains("The pilgrim at the gate"), "{text}");
    assert_eq!(h.attr("#pic-plate1", "width").as_deref(), Some("1200"));
    assert_eq!(h.attr("#pic-plate1", "height").as_deref(), Some("750"));
    assert!(h.attr("#pic-plate1", "src").unwrap().starts_with("data:image/png;base64,"));
    assert_eq!(h.query_all("#book-text .caption").len(), 1);
    assert!(h.text_content("#book-text .caption").contains("The pilgrim at the gate"));
    // nothing else is a caption
    assert!(!h.text_content("#book-text .caption").contains("After"));

    // a tap shows it full screen, at full size; another enlarges it
    assert!(h.query("#pic-view").is_none());
    h.click("#pic-plate1");
    h.pump();
    assert_eq!(h.attr("#pic-full", "width").as_deref(), Some("1600"));
    let view = h.text_content("#pic-view");
    assert!(view.contains("A man knocking at a gate") && view.contains("H. Copping"), "{view}");
    h.click("#pic-full");
    h.pump();
    assert!(h.query("#pic-stage.zoomed").is_some());
    // Back closes it, and nothing else
    escape(&mut h);
    h.pump();
    assert!(h.query("#pic-view").is_none());
    assert!(h.query("#book-text").is_some());
    // and × too
    h.click("#pic-plate1");
    h.pump();
    h.click("#pic-close");
    h.pump();
    assert!(h.query("#pic-view").is_none());

    // the cover, above the contents
    h.click("#title-btn");
    h.pump();
    assert_eq!(h.attr("#book-toc .toc-cover img", "width").as_deref(), Some("300"));
}

#[test]
fn books_open_as_tabs_with_contents_notes_and_links() {
    let lib = library_with_a_book("book-tab");
    let mut h = app(&lib, Start { place: Some("Gen 1".into()), ..Default::default() });
    h.click("#add-tab");
    h.pump();
    h.click("#add-SERM");
    h.pump();
    // the first section; a part without text shows its title
    assert_eq!(h.text_content("#title"), "Part I");
    assert!(h.text_content("#book-text").contains("Part I"));
    h.click("#next");
    h.pump();
    assert_eq!(h.text_content("#title"), "Hope");

    // a note opens under its paragraph; its references open the Bibles
    assert!(h.query("#note-open").is_none());
    click_span(&mut h, "#mark-0-0");
    h.pump();
    let note = h.text_content("#note-open");
    assert!(note.contains("Mal. iii. 18"), "{note}");
    // Malachi 3:18 is in the library, Romans 10:17 is not: only one link
    assert_eq!(h.query_all("#note-open .xref").len(), 1);
    // its marks: the title in italics, the Greek word marked as Greek
    assert_eq!(h.text_content("#note-open .lex-run.i"), "De Civitate Dei");
    assert_eq!(h.text_content("#note-open [lang=grc]"), "ἐλπίς");
    assert!(note.ends_with("De Civitate Dei, on ἐλπίς."), "{note}");
    click_span(&mut h, "#note-open .xref");
    h.pump();
    assert_eq!(h.text_content("#title"), "Malachi 3:18", "the Bibles at the verse");

    // back to the book, where it was
    h.click("#col-SERM");
    h.pump();
    assert_eq!(h.text_content("#title"), "Hope");
    // the contents: every section, the current one marked
    h.click("#title-btn");
    h.pump();
    assert!(h.text_content("#book-toc").contains("A. Writer"));
    assert_eq!(h.query_all("#book-toc .toc-item").len(), 4);
    assert_eq!(h.text_content("#book-toc .toc-item.on"), "Hope");
    h.click("#toc-2");
    h.pump();
    assert_eq!(h.text_content("#title"), "Faith");
    // a link to another section of the book
    click_span(&mut h, "#book-text .xref");
    h.pump();
    assert_eq!(h.text_content("#title"), "Love");
    assert!(h.query("#book-next").is_none(), "the last section");
    h.click("#prev");
    h.pump();
    assert_eq!(h.text_content("#title"), "Faith");
    h.click("#book-next");
    h.pump();
    assert_eq!(h.text_content("#title"), "Love");

    // the place in the book is kept for the next start
    drop(h);
    let mut h = app(&lib, Start::default());
    h.click("#col-SERM");
    h.pump();
    assert_eq!(h.text_content("#title"), "Love");
}

/// A book with a long section: the words looked for are far down it, and
/// in a later section too.
fn library_with_a_long_book(tag: &str) -> PathBuf {
    let d = library(tag);
    add_long_book(&d);
    d
}

/// A book (TREA) of three sections, the second long, added to a library.
fn add_long_book(d: &Path) {
    use sheaf_import_commentary::{Run, Section, write_book};
    let par = |text: String| Run { text, space: true, break_before: Some("par"), ..Run::default() };
    let long: Vec<Run> = (0..80)
        .map(|i| match i {
            40 => par("Here grace abounds, and mercy with it.".into()),
            45 => par("Grace again, near the end.".into()),
            _ => par(format!("Paragraph {i} of a long chapter, with nothing to find in it but filler words.")),
        })
        .collect();
    let sections = vec![
        Section { title: "Opening".into(), depth: 0, runs: vec![par("A short beginning.".into())], ..Default::default() },
        Section { title: "The Long Chapter".into(), depth: 0, runs: long, ..Default::default() },
        Section { title: "Later".into(), depth: 0, runs: vec![par("Nothing here.".into()), par("Grace and mercy at last.".into())], ..Default::default() },
    ];
    let meta: Vec<(String, String)> = [
        ("resource.id", "test.treatise"), ("resource.version", "1"), ("resource.title", "A Treatise"), ("resource.abbreviation", "TREA"), ("resource.language", "en"),
        ("license.spdx", "LicenseRef-public-domain"), ("license.permitted_uses", "display"), ("provenance.source", "t"), ("provenance.converter", "t"),
    ]
    .map(|(a, b)| (a.to_string(), b.to_string()))
    .to_vec();
    write_book(&sections, &meta, "treatise", &d.join("treatise.sheaf")).unwrap();
}

/// Two Bibles (LONG and OTHER) with Genesis 1 to 4, each chapter a few screens long.
fn two_bibles_four_chapters(tag: &str) -> PathBuf {
    let d = four_chapters(tag);
    let mut w = Writer::create(d.join("other.sheaf")).unwrap();
    meta(&mut w, "test.other", "en", "bible.kjv", &[]);
    w.add_scheme("bible.kjv", "bible", "KJV").unwrap();
    w.add_stream("main", "", "text").unwrap();
    w.add_layer(&layer("strongs")).unwrap();
    for c in 1..=4 {
        for v in 1..=40 {
            let text: Vec<String> = (0..12).map(|i| format!("other{c}x{v}x{i}")).collect();
            let pairs: Vec<(&str, &str)> = text.iter().map(|t| (t.as_str(), "")).collect();
            verse(&mut w, "bible.kjv", &format!("Gen.{c}.{v}"), &pairs);
        }
    }
    w.finish().unwrap();
    d
}

#[test]
fn a_bible_in_a_pane_can_keep_a_place_of_its_own() {
    let lib = two_bibles_four_chapters("ownplace");
    // a row per verse (a verse number in a paragraph has no box to tap in the test document)
    barley_core::Settings { beside: false, paragraphs: false, ..Default::default() }.save(&barley_core::Store::for_library(&lib).settings_path()).unwrap();
    let mut h = app(&lib, Start { place: Some("Gen 2".into()), ..Default::default() });
    hold(&mut h, "#col-OTHER");
    h.click("#tab-new-pane");
    h.pump();
    assert!(h.query("#work-0 #wtab-OTHER.on").is_some());
    assert!(h.query("#work-ref-0").is_none(), "it follows the reading");
    // the main tabs move down beside the pane's, level with them
    let (main_row, pane_row) = (h.layout_rect("#tabs"), h.layout_rect("#work-0 .work-tabs"));
    assert_eq!((main_row.y, main_row.height), (pane_row.y, pane_row.height));
    assert!(main_row.x + main_row.width <= pane_row.x, "the main tabs over the reading only");
    // and so are the headers: the reading's, and the pane's own
    let (main_head, pane_head) = (h.layout_rect(".hbar.col-head:not(.work-head)"), h.layout_rect("#work-0 .work-head"));
    assert_eq!((main_head.y, main_head.height), (pane_head.y, pane_head.height));
    assert!(h.text_content("#work-follows-0").contains("Genesis 2"), "the place it follows");
    let scroll = |h: &Harness<DioxusDocument>, sel: &str| h.base().get_node(h.node(sel)).unwrap().scroll_offset().y;
    let wait = |h: &mut Harness<DioxusDocument>, n: usize| {
        for _ in 0..n {
            h.pump();
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    };

    // a place of its own: it starts where the reading is
    hold(&mut h, "#wtab-OTHER");
    assert!(h.query("#tab-follow").is_none());
    h.click("#tab-own-place");
    wait(&mut h, 10);
    assert_eq!(h.text_content("#work-ref-0"), "Genesis 2");
    // turned on its own: the main reading stays
    h.click("#work-next-0");
    wait(&mut h, 10);
    assert_eq!(h.text_content("#work-ref-0"), "Genesis 3");
    assert_eq!(h.text_content("#title"), "Genesis 2");
    assert!(h.text_content("#work-scroll-0").contains("other3x1x0"), "the pane shows Genesis 3");

    // verses picked in it: the bar acts on its place
    // (once the chapters around it have loaded: the pane stays still)
    let mut still = 0;
    let mut last = (-1.0, 0.0);
    for _ in 0..300 {
        h.pump();
        std::thread::sleep(std::time::Duration::from_millis(20));
        let now = (scroll(&h, "#work-scroll-0"), h.layout_rect("#work-scroll-0 #vn2").y as f64);
        still = if now == last { still + 1 } else { 0 };
        last = now;
        if still >= 15 {
            break;
        }
    }
    h.click("#work-scroll-0 #vn2");
    h.pump();
    assert_eq!(h.text_content("#pickbar .pick-label"), "Genesis 3:2");
    h.click("#note-add");
    h.pump();
    assert!(h.text_content(".app").contains("Genesis 3:2"), "a note on the pane's verse");
    escape(&mut h);
    h.pump();
    // scrolled on its own, both ways
    let main0 = scroll(&h, "#reader-pane");
    h.wheel_at(900.0, 400.0, 0.0, -600.0);
    wait(&mut h, 15);
    assert!(scroll(&h, "#work-scroll-0") > 100.0, "the pane scrolled");
    assert_eq!(scroll(&h, "#reader-pane"), main0, "the reading didn't follow");
    let pane0 = scroll(&h, "#work-scroll-0");
    h.wheel_at(200.0, 400.0, 0.0, -500.0);
    wait(&mut h, 15);
    assert!(scroll(&h, "#reader-pane") > main0 + 100.0);
    assert_eq!(scroll(&h, "#work-scroll-0"), pane0, "the pane didn't follow");


    // the chooser, opened from its place, chooses for it
    h.click("#work-ref-0");
    h.pump();
    h.click("#book-Gen");
    h.pump();
    h.click("#chapter-4");
    h.pump();
    h.click("#whole-chapter");
    wait(&mut h, 10);
    assert_eq!(h.text_content("#work-ref-0"), "Genesis 4");
    assert_eq!(h.text_content("#title"), "Genesis 2", "not the main reading");

    // kept for the next start
    drop(h);
    let reading = std::fs::read_to_string(barley_core::Store::for_library(&lib).reading_path()).unwrap();
    assert!(reading.contains("\"chapter\": 4"), "{reading}");
    let mut h = app(&lib, Start::default());
    wait(&mut h, 10);
    assert_eq!(h.text_content("#work-ref-0"), "Genesis 4");
    assert!(h.text_content("#work-scroll-0").contains("other4x1x0"));

    // following the reading again
    hold(&mut h, "#wtab-OTHER");
    h.click("#tab-follow");
    wait(&mut h, 10);
    assert!(h.query("#work-ref-0").is_none());
    assert!(h.text_content("#work-scroll-0").contains("other2x"), "back on the reading's chapter: {}", &h.text_content("#work-scroll-0")[..80]);
}

#[test]
fn workspaces_are_saved_layouts_opened_as_saved() {
    let lib = two_bibles_four_chapters("workspaces");
    let mut h = app(&lib, Start { place: Some("Gen 2".into()), ..Default::default() });
    let wait = |h: &mut Harness<DioxusDocument>, n: usize| {
        for _ in 0..n {
            h.pump();
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    };
    let names = |h: &Harness<DioxusDocument>| -> Vec<String> { h.query_all("#workspaces .item-title").into_iter().map(|n| h.base().get_node(n).unwrap().text_content()).collect() };
    h.click("#menu-btn");
    h.pump();
    assert!(h.query("#menu-workspace").is_none(), "none open");
    h.click("#menu-workspaces");
    h.pump();
    assert!(h.query("#ws-none").is_some());

    // the layout as it is: saved under a name (one is needed)
    h.click("#ws-new");
    h.pump();
    h.click("#ws-save");
    h.pump();
    assert!(h.text_content("#ws-msg").contains("needs a name"));
    type_into(&mut h, "#ws-name", "Reading"); // (Enter saves it)
    assert_eq!(names(&h), ["Reading"]);
    assert_eq!(h.text_content("#ws-sub-0"), "2 tabs · open");
    assert!(h.query("#ws-use-0").is_none() && h.query("#ws-update-0").is_none(), "nothing to open or save: it is as saved");

    // another: a pane with a Bible at a place of its own
    screen(&mut h, "workspaces");
    hold(&mut h, "#col-OTHER");
    h.click("#tab-new-pane");
    h.pump();
    hold(&mut h, "#wtab-OTHER");
    h.click("#tab-own-place");
    wait(&mut h, 5);
    h.click("#work-next-0");
    wait(&mut h, 5);
    assert_eq!(h.text_content("#work-ref-0"), "Genesis 3");
    screen(&mut h, "workspaces");
    assert!(h.text_content("#ws-sub-0").contains("changed since saved"));
    h.click("#ws-new");
    h.pump();
    type_into(&mut h, "#ws-name", "Study");
    assert_eq!(names(&h), ["Reading", "Study"]);
    assert_eq!(h.text_content("#ws-sub-1"), "2 tabs · 1 pane · open");
    assert_eq!(h.text_content("#ws-sub-0"), "2 tabs", "the first as it was saved");

    // opening one sets it out as saved; the place read stays
    screen(&mut h, "workspaces");
    h.click("#next");
    h.click("#next");
    wait(&mut h, 5);
    assert_eq!(h.text_content("#title"), "Genesis 4");
    screen(&mut h, "workspaces");
    h.click("#ws-use-0");
    wait(&mut h, 10);
    assert!(h.query("#screen-workspaces").is_none(), "back to reading");
    assert_eq!(h.text_content("#title"), "Genesis 4");
    assert!(h.query("#work-0").is_none());
    h.click("#menu-btn");
    h.pump();
    assert_eq!(h.text_content("#menu-workspace"), "Open: Reading");
    h.click("#menu-workspaces");
    h.pump();
    h.click("#ws-use-1");
    wait(&mut h, 10);
    assert_eq!(h.text_content("#title"), "Genesis 4");
    assert_eq!(h.text_content("#work-ref-0"), "Genesis 3", "the pane's own Bible where it was saved");
    assert!(h.text_content("#work-scroll-0").contains("other3x1x0"));

    // changed on the screen: the workspace isn't, until saved
    h.click("#work-close-0");
    h.pump();
    h.click("#menu-btn");
    h.pump();
    assert_eq!(h.text_content("#menu-workspace"), "Open: Study, changed");
    h.click("#menu-workspaces");
    h.pump();
    assert!(h.text_content("#ws-sub-1").contains("changed since saved"));
    h.click("#ws-use-1"); // Undo changes
    wait(&mut h, 10);
    assert_eq!(h.text_content("#work-ref-0"), "Genesis 3", "back as saved");
    h.click("#work-close-0");
    h.pump();
    screen(&mut h, "workspaces");
    h.click("#ws-update-1"); // Save changes
    h.pump();
    assert_eq!(h.text_content("#ws-sub-1"), "2 tabs · open");
    h.click("#ws-use-0");
    wait(&mut h, 5);
    screen(&mut h, "workspaces");
    h.click("#ws-use-1");
    wait(&mut h, 5);
    assert!(h.query("#work-0").is_none(), "saved without the pane");

    // renamed (a name taken is refused, in any case)
    screen(&mut h, "workspaces");
    h.click("#ws-rename-1");
    h.pump();
    let retype = |h: &mut Harness<DioxusDocument>, text: &str| {
        h.click("#ws-name");
        for _ in 0..20 {
            h.press(Key::Named(NamedKey::Backspace));
        }
        type_into(h, "#ws-name", text);
    };
    retype(&mut h, "reading");
    assert!(h.text_content("#ws-msg").contains("already a workspace called reading"));
    retype(&mut h, "Sermon");
    assert_eq!(names(&h), ["Reading", "Sermon"]);
    assert!(h.text_content("#ws-sub-1").contains("open"));

    // kept for the next start
    drop(h);
    let mut h = app(&lib, Start::default());
    wait(&mut h, 10);
    screen(&mut h, "workspaces");
    assert_eq!(names(&h), ["Reading", "Sermon"]);
    assert_eq!(h.text_content("#ws-sub-1"), "2 tabs · open");

    // deleted: what is on the screen stays
    h.click("#ws-delete-1");
    h.pump();
    h.click("#ws-delete-yes");
    h.pump();
    assert_eq!(names(&h), ["Reading"]);
    assert_eq!(h.text_content("#ws-sub-0"), "2 tabs");
    screen(&mut h, "workspaces");
    assert_eq!(h.text_content("#title"), "Genesis 4");
}

#[test]
fn a_bible_alone_in_a_pane_goes_back_to_the_main_tabs() {
    for (w, h0, scale) in [(400u32, 800u32, 1.0f32), (1200, 800, 1.0)] {
        let lib = two_bibles_in_paragraphs(&format!("back{w}"));
        let mut h = Harness::wrap(headless_document(AppProps { library_dir: lib.clone(), start: Start { place: Some("Gen 1".into()), ..Default::default() } }, w, h0, scale));
        for _ in 0..3 {
            h.pump();
        }
        hold(&mut h, "#col-LONG");
        h.click("#tab-new-pane");
        h.pump();
        h.pump();
        assert!(h.query("#work-0 #wtab-LONG.on").is_some());
        hold(&mut h, "#wtab-LONG");
        h.click("#tab-to-main");
        for _ in 0..5 {
            h.pump();
        }
        assert!(h.query("#work-0").is_none(), "the empty pane is gone");
        assert_eq!(main_tabs(&h), ["SHORT", "LONG"]);
        assert!(h.query("#col-LONG.on").is_some());
    }
}

#[test]
fn a_book_goes_beside_the_bibles_only_with_room_for_it_and_the_panes() {
    // a phone turned sideways (900 wide): room for two columns
    let lib = two_bibles_in_paragraphs("room");
    add_long_book(&lib);
    let open = |width: u32| {
        let mut h = Harness::wrap(headless_document(AppProps { library_dir: lib.clone(), start: Start { place: Some("Gen 1".into()), ..Default::default() } }, width, 420, 1.0));
        for _ in 0..3 {
            h.pump();
        }
        h
    };
    let mut h = open(900);
    h.click("#add-tab");
    h.pump();
    h.click("#add-TREA");
    h.pump();
    assert!(h.query("#side-pane").is_some(), "the book beside the Bibles");
    hold(&mut h, "#col-LONG");
    h.click("#tab-new-pane");
    h.pump();
    h.pump();
    assert!(h.query("#work-0 #wtab-LONG.on").is_some());
    assert!(h.query("#side-pane").is_none(), "no room for three: the book in place of the Bibles");
    assert!(h.text_content("#reader-pane").contains("A short beginning."), "{}", h.text_content("#reader-pane"));
    // the Bible tab brings the Bibles back, beside the pane
    h.click("#col-SHORT");
    h.pump();
    assert!(!h.text_content("#reader-pane").contains("A short beginning.") && h.query("#side-pane").is_none());
    assert_eq!(h.text_content("#title"), "Genesis 1");
    // the pane closed: room again
    h.click("#col-TREA");
    h.pump();
    h.click("#work-close-0");
    h.pump();
    h.pump();
    assert!(h.query("#side-pane").is_some(), "beside again");

    // a wider window has room for all three
    let mut h = open(1200);
    hold(&mut h, "#col-LONG");
    h.click("#tab-new-pane");
    h.pump();
    h.click("#col-TREA");
    h.pump();
    h.pump();
    assert!(h.query("#side-pane").is_some() && h.query("#work-0").is_some(), "the book beside, and the pane");
}

#[test]
fn work_panes_hold_tabs_of_their_own_and_follow_the_reading() {
    let lib = two_bibles_in_paragraphs("work");
    add_long_book(&lib);
    let mut h = app(&lib, Start { place: Some("Gen 1".into()), ..Default::default() });
    h.click("#add-tab");
    h.pump();
    h.click("#add-TREA");
    h.pump();
    // a book moved to a pane of its own: the Bibles come back beside it
    hold(&mut h, "#col-TREA");
    assert!(h.query("#tab-to-main").is_none() && h.query("#tab-to-pane-0").is_none());
    h.click("#tab-new-pane");
    h.pump();
    assert!(h.query("#work-0 #wtab-TREA.on").is_some() && h.query("#col-TREA").is_none());
    assert_eq!(main_tabs(&h), ["LONG", "SHORT"]);
    assert!(h.query("#v1").is_some(), "the Bibles are shown");
    assert_eq!(h.text_content("#work-0 .work-head #side-title-text"), "Opening", "the book's place in the pane's header, as a Bible's");
    h.click("#work-0 #side-next");
    h.pump();
    assert_eq!(h.text_content("#work-0 #side-title-text"), "The Long Chapter");
    assert_eq!(h.text_content("#title"), "Genesis 1", "the header stays the Bibles'");

    // a Bible moved to the same pane is shown there, and follows the reading
    hold(&mut h, "#col-LONG");
    h.click("#tab-to-pane-0");
    h.pump();
    assert!(h.query("#work-0 #wtab-LONG.on").is_some() && h.query("#work-0 #wtab-TREA.on").is_none());
    assert_eq!(main_tabs(&h), ["SHORT"]);
    verse_rows(&mut h);
    // (until the reader is back at its verse)
    for _ in 0..25 {
        h.pump();
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let y = |h: &Harness<DioxusDocument>, sel: &str| h.layout_rect(sel).y as f64;
    let main_at = |h: &Harness<DioxusDocument>, v: u32| y(h, &format!("#reader-pane #v{v}")) - y(h, "#reader-pane .pane-top");
    let work_at = |h: &Harness<DioxusDocument>, v: u32| y(h, &format!("#work-scroll-0 #v{v}")) - y(h, "#work-scroll-0 .pane-top");
    let scroll = |h: &Harness<DioxusDocument>, sel: &str| h.base().get_node(h.node(sel)).unwrap().scroll_offset().y;
    let (m20, w20) = (main_at(&h, 20), work_at(&h, 20));
    assert!(w20 > m20 * 3.0, "the long Bible's verse 20 is further down: {m20} {w20}");
    h.wheel_at(200.0, 400.0, 0.0, -m20);
    let near = |h: &mut Harness<DioxusDocument>, sel: &str, want: f64| {
        let t = std::time::Instant::now();
        while (scroll(h, sel) - want).abs() >= 4.0 {
            assert!(t.elapsed() < std::time::Duration::from_secs(5), "{sel} at {}, not {want} (the other at {} {})", scroll(h, sel), scroll(h, "#reader-pane"), scroll(h, "#work-scroll-0"));
            h.pump();
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    };
    near(&mut h, "#work-scroll-0", w20);
    assert!((scroll(&h, "#reader-pane") - m20).abs() < 2.0, "{} {m20}", scroll(&h, "#reader-pane"));
    // and the pane leads too
    // (verse 24: the short Bible can't scroll much further)
    let (m24, w24) = (main_at(&h, 24), work_at(&h, 24));
    // (a point in the pane: the harness's rects move with scrolling)
    h.wheel_at(900.0, 400.0, 0.0, -(w24 - scroll(&h, "#work-scroll-0")));
    near(&mut h, "#reader-pane", m24);

    // its book is where it was left
    h.click("#wtab-TREA");
    h.pump();
    assert_eq!(h.text_content("#work-0 #side-title-text"), "The Long Chapter");
    // back to the main tabs, shown there
    hold(&mut h, "#wtab-LONG");
    h.click("#tab-to-main");
    h.pump();
    assert_eq!(main_tabs(&h), ["SHORT", "LONG"]);
    assert!(h.query("#col-LONG.on").is_some() && h.query("#wtab-LONG").is_none());

    // kept for the next start
    drop(h);
    let mut h = app(&lib, Start { place: Some("Gen 1".into()), ..Default::default() });
    assert!(h.query("#work-0 #wtab-TREA.on").is_some(), "{}", h.text_content("#work-0"));
    assert_eq!(h.text_content("#work-0 #side-title-text"), "The Long Chapter");
    // its divider gives it a quarter of the window, kept with the pane
    drag_divider(&mut h, "#work-divider-0", (900.0, 400.0));
    let w = h.layout_rect("#work-0").width;
    assert!((w - 300.0).abs() < 12.0, "{w}");
    let reading = std::fs::read_to_string(barley_core::Store::for_library(&lib).reading_path()).unwrap();
    assert!(reading.contains("\"size\": 25"), "{reading}");
    // closing the pane brings its tabs back to the main row
    h.click("#work-close-0");
    h.pump();
    assert!(h.query("#work-0").is_none());
    assert_eq!(main_tabs(&h), ["SHORT", "LONG", "TREA"]);
}

#[test]
fn a_pane_has_its_own_button_to_open_a_book_in_it() {
    let lib = two_bibles_in_paragraphs("paneadd");
    add_long_book(&lib);
    let mut h = app(&lib, Start { place: Some("Gen 1".into()), ..Default::default() });
    h.click("#add-tab");
    h.pump();
    h.click("#add-TREA");
    h.pump();
    hold(&mut h, "#col-TREA");
    h.click("#tab-new-pane");
    h.pump();
    // the pane's + lists what isn't in it; one open in the main tabs moves
    h.click("#work-add-0");
    h.pump();
    assert!(h.query("#add-list").is_some() && h.query("#add-TREA").is_none());
    assert!(h.text_content("#add-SHORT").contains("moves here"));
    h.click("#add-SHORT");
    h.pump();
    assert!(h.query("#add-list").is_none());
    assert!(h.query("#work-0 #wtab-SHORT.on").is_some(), "shown in the pane");
    assert_eq!(main_tabs(&h), ["LONG"]);
    // the main + is for the main tabs, as before
    h.click("#add-tab");
    h.pump();
    assert!(!h.text_content("#add-list").contains("moves here"));
    escape(&mut h);
    h.pump();
    // a new note made from the pane's list is written there
    h.click("#work-add-0");
    h.pump();
    h.click("#add-new-note");
    h.pump();
    assert!(h.query("#work-0 [id^=wtab-note-].on").is_some(), "{}", h.text_content("#work-0 .work-tabs"));
    assert_eq!(main_tabs(&h), ["LONG"]);
    // a pane in a window of its own gets its list there
    h.click("#work-pop-0");
    h.pump();
    let mut w = Harness::wrap(barley::headless_windows(560, 800, 1.0).remove(0));
    for _ in 0..3 {
        w.pump();
    }
    w.click("#work-add-0");
    w.pump();
    h.pump();
    assert!(w.query("#add-list").is_some() && h.query("#add-list").is_none());
    w.click("#add-LONG");
    w.pump();
    h.pump();
    assert!(w.query("#wtab-LONG.on").is_some());
    assert!(main_tabs(&h).is_empty());
}

#[test]
fn a_pane_popped_out_into_a_window_of_its_own_follows_the_main_one() {
    let lib = two_bibles_in_paragraphs("popped");
    add_long_book(&lib);
    let mut h = app(&lib, Start { place: Some("Gen 1".into()), ..Default::default() });
    h.click("#add-tab");
    h.pump();
    h.click("#add-TREA");
    h.pump();
    hold(&mut h, "#col-TREA");
    h.click("#tab-new-pane");
    h.pump();
    // popped out: the main window no longer shows it; its window does
    h.click("#work-pop-0");
    h.pump();
    assert!(h.query("#work-0").is_none() && h.query("#work-divider-0").is_none());
    let mut docs = barley::headless_windows(560, 800, 1.0);
    assert_eq!(docs.len(), 1);
    let mut w = Harness::wrap(docs.remove(0));
    for _ in 0..3 {
        w.pump();
    }
    assert_eq!(w.text_content("#work-0 #side-title-text"), "Opening");
    // it reads on by itself; the main window keeps its place
    w.click("#work-0 #side-next");
    w.pump();
    assert_eq!(w.text_content("#work-0 #side-title-text"), "The Long Chapter");
    assert_eq!(h.text_content("#title"), "Genesis 1");
    // a tab moved to it from the main window shows there at once
    hold(&mut h, "#col-LONG");
    h.click("#tab-to-pane-0");
    h.pump();
    w.pump();
    assert!(w.query("#wtab-LONG.on").is_some() && w.query("#work-scroll-0 .pane-top").is_some(), "{}", w.text_content("#work-0"));
    assert_eq!(main_tabs(&h), ["SHORT"]);
    // back into the main window
    w.click("#work-dock-0");
    w.pump();
    h.pump();
    assert!(h.query("#work-0 #wtab-LONG.on").is_some());
    // popped again, its window closed: back again
    h.click("#work-pop-0");
    h.pump();
    let w = Harness::wrap(barley::headless_windows(560, 800, 1.0).remove(0));
    drop(w);
    h.pump();
    assert!(h.query("#work-0 #wtab-LONG.on").is_some(), "closing its window brings the pane back");
}

#[test]
fn a_catechism_question_is_found_by_its_number() {
    use sheaf_import_commentary::{RunBuilder, Section, write_book};
    let lib = library("articles");
    let mut b = RunBuilder::default();
    for q in 1..=40 {
        b.brk("par");
        b.begin_span("article", &q.to_string());
        b.text(&format!("{q}. Question number {q}?"), &[], &[], Some("question"));
        b.brk("par");
        b.text(&format!("Answer number {q}, with filler words enough to take room."), &[], &[], Some("answer"));
        b.brk("par");
        b.text("Rom. 8;28.—All things work together for good.", &[], &["Rom.8.28".to_string()], Some("proof"));
        b.end_span("article");
    }
    let sections = vec![Section { title: "The questions".into(), depth: 0, runs: b.take(), ..Default::default() }];
    let meta: Vec<(String, String)> = [
        ("resource.id", "test.cat"), ("resource.version", "1"), ("resource.title", "A Catechism"), ("resource.abbreviation", "CAT"), ("resource.language", "en"),
        ("license.spdx", "LicenseRef-public-domain"), ("license.permitted_uses", "display"), ("provenance.source", "t"), ("provenance.converter", "t"),
    ]
    .map(|(a, b)| (a.to_string(), b.to_string()))
    .to_vec();
    write_book(&sections, &meta, "cat", &lib.join("cat.sheaf")).unwrap();
    let mut h = app(&lib, Start { place: Some("Gen 1".into()), ..Default::default() });
    let scroll = |h: &Harness<DioxusDocument>| h.base().get_node(h.node("#reader-pane")).unwrap().scroll_offset().y;
    // a number the book doesn't have is said, never a neighbour shown
    search_for(&mut h, "cat 41");
    h.pump();
    assert!(h.text_content("#goto-note").contains("no part numbered 41"), "{}", h.text_content("#goto-note"));
    // the question opens, scrolled to and standing out (the search is still open)
    h.click("#search");
    for _ in 0..10 {
        h.press(Key::Named(NamedKey::Backspace));
    }
    type_into(&mut h, "#search", "CAT Q. 30");
    settle(&mut h, |h| h.query(".found-here").is_some() && scroll(h) > 200.0);
    assert_eq!(h.text_content(".found-here").trim(), "30. Question number 30?");
    assert!(h.query(".bk-q.found-here").is_some(), "drawn as a question");
    assert!(h.query(".bk-a").is_some() && h.query(".bk-proof").is_some(), "answers and proofs have their own look");
}

#[test]
fn books_cited_elsewhere_open_at_the_paragraph() {
    use sheaf_import_commentary::{Run, Section, write_book};
    let lib = library("cited-books");
    let par = |text: &str| Run { text: text.into(), space: true, break_before: Some("par"), ..Run::default() };
    let runs: Vec<Run> = (0..60)
        .map(|i| match i {
            30 => Run { refs: vec!["Gen.1.1".into()], ..par("In the beginning God made all things.") },
            40 => Run { footnotes: vec!["Compare Gen 1:2 on the deep.".into()], ..par("The waters were dark.") },
            _ => par(&format!("Paragraph {i}, filler words only.")),
        })
        .collect();
    let sections = vec![Section { title: "On Creation".into(), depth: 0, runs, ..Default::default() }];
    let meta: Vec<(String, String)> = [
        ("resource.id", "test.creation"), ("resource.version", "1"), ("resource.title", "On Creation"), ("resource.abbreviation", "CREA"), ("resource.language", "en"),
        ("license.spdx", "LicenseRef-public-domain"), ("license.permitted_uses", "display"), ("provenance.source", "t"), ("provenance.converter", "t"),
    ]
    .map(|(a, b)| (a.to_string(), b.to_string()))
    .to_vec();
    write_book(&sections, &meta, "creation", &lib.join("creation.sheaf")).unwrap();
    let mut h = app(&lib, Start { place: Some("Gen 1".into()), ..Default::default() });
    verse_rows(&mut h);
    let scroll = |h: &Harness<DioxusDocument>| h.base().get_node(h.node("#reader-pane")).unwrap().scroll_offset().y;

    // no commentary installed: the button says what it shows
    h.click("#vn1");
    h.pump();
    assert_eq!(h.text_content("#commentary"), "Cited elsewhere");
    h.click("#commentary");
    h.pump();
    assert!(h.query("#cited").is_some());
    assert!(h.text_content("#cited-0").contains("On Creation (1)"), "{}", h.text_content("#cited-0"));
    h.click("#cited-0");
    h.pump();
    assert!(h.text_content("#panel").contains("In the beginning God made all things."));
    // it opens at the paragraph, which stands out
    h.click("#cite-0-0");
    settle(&mut h, |h| h.query(".found-here").is_some() && scroll(h) > 200.0);
    assert_eq!(h.text_content(".found-here").trim(), "In the beginning God made all things.");
    assert!(h.query("#panel").is_none(), "the panel closed, to leave the book the room");

    // a reference only in a note counts, opening at the word the note is on
    h.click("#col-TRANS");
    h.pump();
    h.click("#vn2");
    h.click("#commentary");
    h.pump();
    h.click("#cited-0");
    h.pump();
    assert!(h.text_content("#panel").contains("Note: Compare Gen 1:2 on the deep."), "{}", h.text_content("#panel"));
    h.click("#cite-0-0");
    settle(&mut h, |h| h.query(".found-here").is_some_and(|_| h.text_content(".found-here").starts_with("The waters were dark.")));
    assert!(h.text_content("#note-open").contains("Compare Gen 1:2 on the deep."), "the note citing it is shown open");

    // a verse nothing cites says so
    h.click("#col-TRANS");
    h.pump();
    h.click("#next");
    h.pump();
    h.click("#vn18");
    h.click("#commentary");
    h.pump();
    assert!(h.query("#comm-none").is_some());
}

#[test]
fn books_are_searched_and_open_at_the_words_found() {
    let lib = library_with_a_long_book("book-search");
    let mut h = app(&lib, Start { place: Some("Gen 1".into()), ..Default::default() });
    let scroll = |h: &Harness<DioxusDocument>| h.base().get_node(h.node("#reader-pane")).unwrap().scroll_offset().y;
    // where a line is in the pane (client rects don't follow scrolling)
    let on_screen = |h: &Harness<DioxusDocument>, sel: &str| {
        let y = |s: &str| h.base().get_client_bounding_rect(h.node(s)).unwrap().y;
        y(sel) - y("#book-text") - scroll(h)
    };

    // the search everywhere has a group for the book, with its sections
    search_for(&mut h, "grace");
    let group = (0..10).find(|i| h.query(&format!("#text-group-{i}")).is_some_and(|_| h.text_content(&format!("#text-group-{i}")).contains("A Treatise"))).expect("a group for the book");
    assert!(h.text_content(&format!("#text-group-{group}")).contains("(2)"), "two sections: {}", h.text_content("#texts"));
    h.click(&format!("#text-group-{group}"));
    h.pump();
    assert_eq!(h.text_content(&format!("#text-hit-{group}-0")), "The Long Chapter");

    // it opens there, scrolled to the paragraph, with the words marked
    h.click(&format!("#text-hit-{group}-0"));
    settle(&mut h, |h| scroll(h) > 500.0);
    assert_eq!(h.text_content("#title"), "The Long Chapter");
    let y = on_screen(&h, "#line-40");
    assert!((-2.0..200.0).contains(&y), "the paragraph found is at the top: {y}");
    assert_eq!(h.text_content("#find-label"), "“grace” 1 of 2 here");
    let marked: Vec<String> = h.query_all(".found").iter().map(|n| h.base().get_node(*n).unwrap().text_content()).collect();
    assert_eq!(marked, ["grace", "Grace"]);
    assert!(h.query("#line-40.found-here").is_some());

    // › steps through the paragraphs, then on into the next section that has them
    h.click("#find-next");
    settle(&mut h, |h| h.query("#line-45.found-here").is_some());
    assert_eq!(h.text_content("#find-label"), "“grace” 2 of 2 here");
    h.click("#find-next");
    h.pump();
    assert_eq!(h.text_content("#title"), "Later");
    assert!(h.query("#line-1.found-here").is_some());
    // the last place found: › goes no further
    h.click("#find-next");
    h.pump();
    assert_eq!((h.text_content("#title"), h.text_content("#find-label")), ("Later".to_string(), "“grace” 1 of 1 here".to_string()));
    // ‹ goes back into the long chapter, at its last place
    h.click("#find-prev");
    settle(&mut h, |h| h.query("#line-45.found-here").is_some());
    assert_eq!(h.text_content("#title"), "The Long Chapter");

    // Results: back to the search
    h.click("#find-results");
    h.pump();
    assert!(h.query("#texts").is_some(), "the results again");

    // a search in the book itself, above its contents
    h.click(&format!("#text-group-{group}"));
    h.pump();
    h.click(&format!("#text-hit-{group}-0"));
    h.pump();
    h.click("#find-close");
    h.pump();
    assert!(h.query("#find-bar").is_none() && h.query(".found").is_none());
    h.click("#title-btn");
    h.pump();
    assert!(h.query("#book-toc").is_some());
    type_into(&mut h, "#book-search", "mercy");
    assert_eq!(h.text_content("#book-found"), "2 sections have “mercy”");
    assert_eq!(h.text_content("#book-hit-1"), "Later");
    assert!(h.text_content("#book-toc").contains("Grace and mercy at last"));
    h.click("#book-hit-1");
    h.pump();
    assert_eq!(h.text_content("#title"), "Later");
    assert_eq!(h.text_content("#find-label"), "“mercy” 1 of 1 here");
    // Results goes back to the book's own search
    h.click("#find-results");
    h.pump();
    assert_eq!(h.text_content("#book-found"), "2 sections have “mercy”");
    type_into(&mut h, "#book-search", " nowhere");
    assert!(h.text_content("#book-found-none").contains("No section of A Treatise"), "{}", h.text_content("#book-toc"));
    h.click("#book-search-clear");
    h.pump();
    assert!(h.query("#toc-0").is_some(), "the contents again");
}

#[test]
fn notes_of_their_own_in_notebooks_and_bookmarks() {
    let (data, lib) = data_dir("notebooks");
    let notes = || barley_core::Notes::load(&data.join("notes.json")).unwrap();
    let mut h = app(&lib, Start { place: Some("Gen 1".into()), ..Default::default() });

    // + › New note: a blank note in Quick notes, opened to write
    h.click("#add-tab");
    h.pump();
    h.click("#add-new-note");
    h.pump();
    assert!(h.query("#note-body").is_some());
    assert_eq!(h.text_content("#title"), "Untitled note");
    assert!(h.text_content("#note-notebook").contains("Quick notes"), "{}", h.text_content("#note-notebook"));
    let id = notes().all()[0].id.clone();
    assert!(h.query(&format!("#col-note-{id}")).is_some(), "it has a tab");
    h.click("#note-title-input");
    h.type_text("Sermon on Genesis 1");
    h.click("#note-body");
    h.type_text("In the beginning. See Mal 3:18.");
    // saved a moment after typing stops
    settle(&mut h, |_| notes().get(&id).is_some_and(|n| n.text == "In the beginning. See Mal 3:18."));
    assert_eq!(notes().get(&id).unwrap().title, "Sermon on Genesis 1");
    h.click("#note-done");
    h.pump();
    assert_eq!(h.text_content("#title"), "Sermon on Genesis 1");
    assert!(h.text_content("#note-read").contains("In the beginning."));
    assert_eq!(h.text_content("#note-read .note-ref-link"), "Mal 3:18", "the reference is a link");

    // the title opens its notebook; a new notebook; the note moved into it
    h.click("#title-btn");
    h.pump();
    assert_eq!(h.text_content("#nb-title"), "Quick notes");
    assert!(h.text_content(&format!("#open-{id}")).contains("Sermon on Genesis 1"));
    h.click("#nb-back");
    h.click("#nb-new");
    type_into(&mut h, "#nb-name", "Sermons");
    assert_eq!(h.text_content("#nb-title"), "Sermons");
    assert!(h.query("#nb-empty").is_some());
    let sermons = notes().notebooks().iter().find(|b| b.name == "Sermons").unwrap().id.clone();
    // + › Open a note: the notebooks, then the note
    h.click("#to-reader");
    h.pump();
    h.click("#add-tab");
    h.pump();
    h.click("#add-open-note");
    h.pump();
    h.click("#nb-quick-notes");
    h.pump();
    h.click(&format!("#open-{id}"));
    h.pump();
    assert!(h.query("#note-read").is_some());
    h.click("#note-notebook");
    h.pump();
    h.click(&format!("#move-to-{sermons}"));
    h.pump();
    assert!(h.text_content("#note-notebook").contains("Sermons"), "{}", h.text_content("#note-notebook"));
    assert_eq!(notes().get(&id).unwrap().notebook, sermons);

    // a fresh start keeps the note's tab
    drop(h);
    let mut h = app(&lib, Start { place: Some("Gen 1".into()), ..Default::default() });
    assert!(h.query(&format!("#col-note-{id}")).is_some());

    // a bookmark: its own record, in Bookmarks, marking the verse
    h.click("#vn1");
    h.click("#bookmark");
    h.pump();
    assert!(h.query(".bmk").is_some(), "the verse shows it");
    assert_eq!(notes().in_notebook(barley_core::BOOKMARKS).len(), 1);
    h.click("#vn1");
    assert_eq!(h.text_content("#bookmark"), "Remove bookmark");
    h.click("#bookmark");
    h.pump();
    assert!(h.query(".bmk").is_none());

    // a new note left empty is not kept
    h.click("#add-tab");
    h.pump();
    h.click("#add-new-note");
    h.pump();
    assert_eq!(notes().all().len(), 2);
    h.click("#note-done");
    h.pump();
    assert_eq!(notes().all().len(), 1);
    assert!(h.query("#note-tab").is_none());

    // deleting the note asks once more, and closes its tab
    h.click(&format!("#col-note-{id}"));
    h.pump();
    h.click("#note-edit");
    h.pump();
    h.click("#note-tab-delete");
    h.pump();
    h.click("#note-tab-delete-confirm");
    h.pump();
    assert!(h.query(&format!("#col-note-{id}")).is_none());
    assert!(notes().get(&id).is_none());
}

#[test]
fn notes_linked_to_passages_and_collected_in_a_notebook() {
    let (data, lib) = data_dir("linked");
    let notes = || barley_core::Notes::load(&data.join("notes.json")).unwrap();
    let mut h = app(&lib, Start { place: Some("Gen 1".into()), ..Default::default() });
    verse_rows(&mut h);

    // a note of its own, with a passage typed into its Passages line
    h.click("#add-tab");
    h.pump();
    h.click("#add-new-note");
    h.pump();
    h.click("#note-title-input");
    h.type_text("Creation");
    h.click("#note-body");
    h.type_text("Light, then see Gen 1:2.");
    type_into(&mut h, "#passage-input", "not a passage");
    assert!(h.text_content("#message").contains("is not a passage"), "a bad passage is refused aloud");
    h.click("#passage-input");
    for _ in 0.."not a passage".len() {
        h.press(Key::Named(NamedKey::Backspace));
    }
    h.type_text("Gen 1:1");
    h.click("#passage-add");
    h.pump();
    let id = notes().own_notes()[0].id.clone();
    assert_eq!(notes().get(&id).unwrap().links.iter().map(|a| a.label()).collect::<Vec<_>>(), ["Genesis 1:1"]);
    assert_eq!(h.text_content("#passage-0"), "Genesis 1:1");
    h.click("#note-done");
    h.pump();
    assert_eq!(h.text_content("#passage-0"), "Genesis 1:1", "shown when reading too");
    assert!(h.query("#unlink-0").is_none());

    // the linked verses are marked; a verse only named in the text is not
    h.click("#passage-0");
    h.pump();
    assert_eq!(h.query_all(".row.lnk").len(), 1);

    // Notes… on a picked verse: linked, or named in the text
    h.click("#vn1");
    h.click("#notes-about");
    h.pump();
    assert_eq!(h.text_content("#about-title"), "Your notes · Genesis 1:1");
    assert!(h.text_content(&format!("#about-{id}")).contains("Linked · Quick notes"));
    h.click("#close");
    h.click("#vn2");
    h.click("#notes-about");
    h.pump();
    assert!(h.text_content(&format!("#about-{id}")).contains("Names it"));
    // link it from here, and unlink it again
    assert_eq!(h.text_content(&format!("#link-{id}")), "Creation");
    h.click(&format!("#link-{id}"));
    h.pump();
    assert_eq!(h.text_content(&format!("#link-{id}")), "✓ Creation");
    assert_eq!(notes().get(&id).unwrap().links.len(), 2);
    assert_eq!(h.query_all(".row.lnk").len(), 2);
    h.click(&format!("#link-{id}"));
    h.pump();
    assert_eq!(notes().get(&id).unwrap().links.len(), 1);
    // a new note on it, linked, kept even before anything is written
    h.click("#link-new");
    h.pump();
    assert!(h.query("#note-body").is_some());
    assert_eq!(h.text_content("#passage-0"), "Genesis 1:2");
    h.click("#note-done");
    h.pump();
    assert_eq!(notes().own_notes().len(), 2);

    // collecting in a notebook: new notes and bookmarks go there, after a restart too
    screen(&mut h, "notes");
    h.click("#nb-new");
    type_into(&mut h, "#nb-name", "Sermon");
    h.click("#nb-collect");
    h.pump();
    assert_eq!(h.text_content("#nb-collect"), "✓ Collecting here");
    let sermon = notes().notebooks().iter().find(|b| b.name == "Sermon").unwrap().id.clone();
    drop(h);
    let mut h = app(&lib, Start { place: Some("Gen 1".into()), ..Default::default() });
    h.click("#vn1");
    h.pump();
    assert_eq!(h.text_content("#pick-collect"), "→ Sermon");
    h.click("#bookmark");
    h.pump();
    assert_eq!(notes().in_notebook(&sermon).len(), 1, "the bookmark went to Sermon");
    h.click("#add-tab");
    h.pump();
    h.click("#add-new-note");
    h.pump();
    h.click("#note-body");
    h.type_text("Outline");
    h.click("#note-done");
    h.pump();
    assert_eq!(notes().in_notebook(&sermon).len(), 2, "the new note too");
    screen(&mut h, "notes");
    assert!(h.text_content("#nb-active").contains("Collecting in Sermon"));
    h.click("#nb-stop");
    h.pump();
    assert!(h.query("#nb-active").is_none());
    screen(&mut h, "notes");
    h.click("#col-TRANS");
    h.pump();
    h.click("#vn2");
    h.click("#bookmark");
    h.pump();
    assert_eq!(notes().in_notebook(barley_core::BOOKMARKS).len(), 1, "back to the usual notebook");
}

#[test]
fn journals_passage_text_and_notes_in_the_search() {
    let (data, lib) = data_dir("journal");
    let notes = || barley_core::Notes::load(&data.join("notes.json")).unwrap();
    let mut h = app(&lib, Start { place: Some("Gen 1".into()), ..Default::default() });

    // a journal: its new notes are titled with the day
    screen(&mut h, "notes");
    h.click("#nb-new");
    type_into(&mut h, "#nb-name", "Journal");
    h.click("#nb-journal");
    h.pump();
    assert_eq!(h.text_content("#nb-journal"), "✓ Journal");
    let j = notes().notebooks().iter().find(|b| b.name == "Journal").unwrap().id.clone();
    assert!(notes().notebook(&j).unwrap().journal);
    assert!(h.query("#nb-export").is_none(), "nothing to export yet");
    h.click("#notes-new-note");
    h.pump();
    let title = notes().all()[0].title.clone();
    assert!(title.ends_with(" 2026") || title.ends_with(" 2027") || title.split(' ').count() == 4, "{title}");
    assert_eq!(notes().all()[0].notebook, j);
    // left as it was made, it isn't kept
    h.click("#note-done");
    h.pump();
    assert!(notes().all().is_empty());

    // a passage's text put into the note
    screen(&mut h, "notes");
    assert_eq!(h.text_content("#nb-title"), "Journal", "the notebook stays open");
    h.click("#notes-new-note");
    h.pump();
    h.click("#note-body");
    h.type_text("Grace and truth.");
    type_into(&mut h, "#passage-input", "Gen 1:1");
    h.click("#insert-0");
    h.pump();
    let id = notes().all()[0].id.clone();
    let text = notes().get(&id).unwrap().text.clone();
    assert!(text.starts_with("Grace and truth.\n\nGenesis 1:1 ("), "{text}");
    assert!(h.text_content("#note-body").contains("Genesis 1:1 ("), "the box shows it");
    // and writing goes on in it
    h.click("#note-body");
    h.type_text(" Amen");
    settle(&mut h, |_| notes().get(&id).is_some_and(|n| n.text.contains("Amen") && n.text.contains("Genesis 1:1 (")));
    h.click("#note-done");
    h.pump();
    assert!(h.text_content("#note-read").contains("Grace and truth."));
    // one note, copied as Markdown
    assert!(h.query("#note-export").is_some());
    h.click("#note-copy");
    h.pump();
    assert_eq!(h.text_content("#notice"), "Copied the note.");
    let copied = barley::share::headless_copied().unwrap();
    assert!(copied.starts_with(&format!("# {}\n\n*Written ", notes().get(&id).unwrap().title)), "{copied}");
    assert!(copied.contains("Passages: Genesis 1:1*") && copied.contains("Grace and truth."), "{copied}");
    // a notice goes by itself
    settle_for(&mut h, std::time::Duration::from_secs(8), |h| h.query("#notice").is_none());

    // the notebook can be exported now
    screen(&mut h, "notes");
    assert_eq!(h.text_content("#nb-title"), "Journal", "the notebook stays open");
    assert!(h.query("#nb-export").is_some());
    assert_eq!(h.text_content(&format!("#share-{id}")), "Export…", "each note can be sent on its own (Share… on Android)");
    screen(&mut h, "notes");

    // the search everywhere finds it
    search_for(&mut h, "grace truth");
    assert_eq!(h.text_content("#notes-group"), "− Your notes (1)");
    assert!(h.text_content("#note-hits .hit-text").contains("truth"));
    h.click(&format!("#note-hit-{id}"));
    h.pump();
    assert!(h.text_content("#note-read").contains("Grace and truth."));
    search_for(&mut h, "nowhere");
    assert!(h.query("#note-hits").is_none());
}

#[test]
fn books_and_notes_sit_beside_the_bibles_on_a_wide_window() {
    let lib = library_with_a_long_book("beside");
    // a new installation: the defaults, so a wide window puts books beside
    let mut h = app_as_is(&lib, Start { place: Some("Gen 1".into()), ..Default::default() });
    let side_scroll = |h: &Harness<DioxusDocument>| h.base().get_node(h.node("#side-pane")).unwrap().scroll_offset().y;
    h.click("#add-tab");
    h.pump();
    h.click("#add-TREA");
    h.pump();
    // the book in its pane, the Bibles still there, the header theirs
    assert!(h.query("#side-pane #book-text").is_some());
    assert!(h.text_content("#v1").contains("created"));
    assert_eq!(h.text_content("#title"), "Genesis 1");
    assert_eq!(h.text_content("#side-title-text"), "Opening");
    // its divider gives it a quarter of the window
    drag_divider(&mut h, "#side-divider", (900.0, 300.0));
    let w = h.layout_rect(".side").width;
    assert!((w - 300.0).abs() < 12.0, "{w}");
    h.click("#side-next");
    h.pump();
    assert_eq!(h.text_content("#side-title-text"), "The Long Chapter");
    // the Bibles step on; the book stays where it is
    h.click("#next");
    h.pump();
    assert_eq!((h.text_content("#title"), h.text_content("#side-title-text")), ("Malachi 3".to_string(), "The Long Chapter".to_string()));
    // a Bible's tab hides or shows that Bible, not the book
    h.click("#col-ORIG");
    h.pump();
    assert!(h.query("#side-pane").is_some());

    // words found open beside, scrolled in their pane
    search_for(&mut h, "grace");
    let group = (0..10).find(|i| h.query(&format!("#text-group-{i}")).is_some_and(|_| h.text_content(&format!("#text-group-{i}")).contains("A Treatise"))).unwrap();
    h.click(&format!("#text-group-{group}"));
    h.pump();
    h.click(&format!("#text-hit-{group}-0"));
    settle(&mut h, |h| h.query("#side-pane").is_some() && side_scroll(h) > 500.0);
    assert!(h.query("#line-40.found-here").is_some());
    assert!(h.text_content("#reader-pane").contains("Malachi 3"), "the Bibles are back beside it");

    // a new note opens beside too; × closes the pane, the tab stays
    h.click("#add-tab");
    h.pump();
    h.click("#add-new-note");
    h.pump();
    assert!(h.query("#side-pane #note-body").is_some() && h.text_content("#reader-pane").contains("Malachi 3"));
    h.click("#note-body");
    h.type_text("Beside the text.");
    h.click("#note-done");
    h.pump();
    h.click("#side-close");
    h.pump();
    assert!(h.query("#side-pane").is_none() && h.query("[id^=\"col-note-\"]").is_some());

    // with the setting off, a book takes the Bibles' place again
    screen(&mut h, "settings");
    h.click("#beside");
    screen(&mut h, "settings");
    h.click("#col-TREA");
    h.pump();
    assert!(h.query("#side-pane").is_none() && h.query("#book-text").is_some() && !h.text_content("#reader-pane").contains("Malachi 3"));

    // with the largest text, one Bible beside a book still fits its pane
    // (its column is at least 34em wide when it has the window to itself)
    drop(h);
    let settings = barley_core::Store::for_library(&lib).settings_path();
    barley_core::Settings { text_size: 175, ..Default::default() }.save(&settings).unwrap();
    let mut h = app_as_is(&lib, Start { place: Some("Gen 1".into()), ..Default::default() });
    h.click("#col-TREA");
    h.pump();
    assert!(h.query("#side-pane").is_some() && h.query(".reading.single").is_some());
    let (col, pane) = (h.layout_rect(".reading.single"), h.layout_rect("#reader-pane"));
    assert!(col.width <= pane.width, "the column ({}) is wider than its pane ({})", col.width, pane.width);
}

#[test]
fn the_study_assistant_says_what_it_needs_and_refuses_a_wrong_file() {
    let (data, lib) = data_dir("ask");
    let mut h = app(&lib, Start { place: Some("Gen 1:1".into()), ..Default::default() });
    h.click("#add-tab");
    h.pump();
    h.click("#add-ask");
    h.pump();
    assert!(h.query("#ask-tab").is_some());
    if !barley::assistant::LOCAL {
        return;
    }
    assert!(h.text_content("#ask-no-model").contains("No model is downloaded yet"));
    type_into(&mut h, "#ask-question", "Who created?");
    assert!(h.query("#ask-stop").is_none() && h.query("#ask-error").is_none(), "no model: nothing starts, and the tab already says why");

    // a file of the right size put in the models folder by hand: checked
    // before use, and refused when it isn't the model
    let m = barley_ai::model_info("qwen3.5-4b").unwrap();
    let models = data.join("models");
    std::fs::create_dir_all(&models).unwrap();
    std::fs::File::create(models.join(m.file)).unwrap().set_len(m.bytes).unwrap();
    screen(&mut h, "settings");
    assert!(h.text_content("#model-qwen3-5-4b").contains("not yet checked"));
    h.click("#model-qwen3-5-4b-check");
    settle_for(&mut h, std::time::Duration::from_secs(120), |h| h.query("#model-qwen3-5-4b-error").is_some());
    assert!(h.text_content("#model-qwen3-5-4b-error").contains("altered or swapped"), "{}", h.text_content("#model-qwen3-5-4b-error"));
    assert!(h.query("#model-qwen3-5-4b-use").is_none(), "a refused file can't be used");
    assert!(!models.join(format!("{}.verified", m.file)).exists());
}

/// A pretend model server speaking the OpenAI-style API: lists one model
/// and streams a fixed answer; keeps each request it gets.
fn model_server(seen: std::sync::Arc<std::sync::Mutex<Vec<String>>>) -> u16 {
    use std::io::{Read, Write};
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for s in l.incoming() {
            let Ok(mut s) = s else { continue };
            let seen = seen.clone();
            std::thread::spawn(move || {
                let mut req = Vec::new();
                let mut buf = [0u8; 4096];
                let head_end = loop {
                    if let Some(i) = req.windows(4).position(|w| w == b"\r\n\r\n") {
                        break i + 4;
                    }
                    match s.read(&mut buf) {
                        Ok(0) | Err(_) => return,
                        Ok(n) => req.extend_from_slice(&buf[..n]),
                    }
                };
                let head = String::from_utf8_lossy(&req[..head_end]).to_string();
                let len = head.lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").and_then(|v| v.trim().parse::<usize>().ok())).unwrap_or(0);
                while req.len() < head_end + len {
                    match s.read(&mut buf) {
                        Ok(0) | Err(_) => return,
                        Ok(n) => req.extend_from_slice(&buf[..n]),
                    }
                }
                seen.lock().unwrap().push(String::from_utf8_lossy(&req).to_string());
                let path = head.lines().next().unwrap_or("").split(' ').nth(1).unwrap_or("").to_string();
                let resp = if path == "/v1/models" {
                    let body = r#"{"object":"list","data":[{"id":"home-model","object":"model"}]}"#;
                    format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len())
                } else if path == "/v1/chat/completions" {
                    let mut r = String::from("HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n");
                    for piece in ["In the beginning ", "God created [1]."] {
                        r.push_str(&format!("data: {{\"choices\":[{{\"delta\":{{\"content\":\"{piece}\"}}}}]}}\n\n"));
                    }
                    r.push_str("data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}],\"usage\":{\"prompt_tokens\":120,\"completion_tokens\":8}}\n\ndata: [DONE]\n\n");
                    r
                } else {
                    "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_string()
                };
                let _ = s.write_all(resp.as_bytes());
            });
        }
    });
    port
}

#[test]
fn a_phone_uses_its_paired_computers_model() {
    // the same Bible on both, its licence allowing AI use and passing the text on
    let open_bible = |lib: &std::path::Path| {
        std::fs::create_dir_all(lib).unwrap();
        let mut w = Writer::create(lib.join("open.sheaf")).unwrap();
        meta(&mut w, "test.open", "en", "bible.kjv", &[("license.permitted_uses", "display,redistribute,ai-ingest")]);
        w.add_scheme("bible.kjv", "bible", "KJV").unwrap();
        w.add_stream("main", "", "text").unwrap();
        w.add_layer(&layer("strongs")).unwrap();
        verse(&mut w, "bible.kjv", "Gen.1.1", &[("In", ""), ("the", ""), ("beginning", ""), ("God", "H430"), ("created", "H1254")]);
        w.finish().unwrap();
    };
    let (pc, phone) = (dir("paired-pc"), dir("paired-phone"));
    open_bible(&pc.join("library"));
    open_bible(&phone.join("library"));
    // paired beforehand
    {
        let a = barley_sync::Sync::start(&pc.join("sync.json"), "Computer").unwrap();
        let b = barley_sync::Sync::start(&phone.join("sync.json"), "Phone").unwrap();
        b.join(&a.invite().unwrap()).unwrap();
        let t = std::time::Instant::now();
        while !b.status().paired {
            assert!(t.elapsed() < std::time::Duration::from_secs(30), "pairing");
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }
    // the computer uses a model server of its own (Ollama, say) and answers its other devices
    let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let port = model_server(seen.clone());
    std::fs::write(
        pc.join("assistant.json"),
        format!(r#"{{"use":"server","server":{{"address":"http://127.0.0.1:{port}/v1","key":"","model":"home-model"}},"serve":true}}"#),
    )
    .unwrap();
    let mut a = app(&pc.join("library"), Start { place: Some("Gen 1:1".into()), ..Default::default() });
    let mut b = app(&phone.join("library"), Start { place: Some("Gen 1:1".into()), ..Default::default() });

    // the phone looks on its devices and finds the computer's model
    screen(&mut b, "settings");
    assert!(b.query("#paired-section").is_some() && b.query("#paired-none").is_none());
    b.click("#paired-find");
    b.pump();
    settle_both(&mut a, &mut b, "the computer to say what it has", |_, b| b.query("#paired-found").is_some());
    let found = b.text_content("#paired-found");
    assert!(found.contains("home-model") && found.contains("passes questions to a server (127.0.0.1"), "{found}");
    b.click("#paired-0-use");
    b.pump();
    assert!(b.text_content("#paired-chosen").contains("In use: home-model on"), "{}", b.text_content("#settings-msg"));

    // asked from the phone, answered by the computer
    screen(&mut b, "settings");
    b.click("#add-tab");
    b.pump();
    b.click("#add-ask");
    b.pump();
    assert!(b.text_content("#ask-model").contains("home-model on"));
    assert!(b.text_content("#ask-sent").contains("your own device, encrypted, and from there to 127.0.0.1"), "{}", b.text_content("#ask-sent"));
    type_into(&mut b, "#ask-question", "Who created?");
    settle_both(&mut a, &mut b, "the answer", |_, b| b.query("#ask-timing").is_some() || b.query("#ask-failed").is_some());
    assert_eq!(b.text_content("#ask-text").trim(), "In the beginning God created [1].", "{}", b.text_content("#ask-answer"));
    let chat = seen.lock().unwrap().iter().find(|r| r.starts_with("POST /v1/chat/completions")).cloned().expect("the computer asked its server");
    assert!(chat.contains("Who created?") && chat.contains("In the beginning God created"), "{chat}");

    // answering turned off on the computer: the phone is told, not given an answer
    screen(&mut a, "settings");
    assert!(a.query("#serve-others.on").is_some());
    a.click("#serve-others");
    a.pump();
    assert!(a.query("#serve-others.on").is_none());
    // (the phone is still on its Ask tab)
    b.click("#ask-go");
    b.pump();
    settle_both(&mut a, &mut b, "the refusal", |_, b| b.query("#ask-failed").is_some() || b.query("#ask-error").is_some());
    let e = b.text_content("#ask-failed");
    assert!(e.contains("doesn't answer other devices' questions"), "{e}");
}

#[test]
fn the_study_assistant_can_use_a_model_on_a_server() {
    // a Bible whose licence allows AI use and passing the text on
    let data = dir("srv-data");
    let lib = data.join("library");
    std::fs::create_dir_all(&lib).unwrap();
    let mut w = Writer::create(lib.join("open.sheaf")).unwrap();
    meta(&mut w, "test.open", "en", "bible.kjv", &[("license.permitted_uses", "display,redistribute,ai-ingest")]);
    w.add_scheme("bible.kjv", "bible", "KJV").unwrap();
    w.add_stream("main", "", "text").unwrap();
    w.add_layer(&layer("strongs")).unwrap();
    verse(&mut w, "bible.kjv", "Gen.1.1", &[("In", ""), ("the", ""), ("beginning", ""), ("God", "H430"), ("created", "H1254")]);
    w.finish().unwrap();
    let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let port = model_server(seen.clone());

    let mut h = app(&lib, Start { place: Some("Gen 1:1".into()), ..Default::default() });
    screen(&mut h, "settings");
    assert!(h.query("#server-section").is_some());
    // plain http to a computer that isn't on one's own network is refused
    type_into(&mut h, "#server-address", "http://example.com/v1");
    type_into(&mut h, "#server-model", "m");
    h.click("#server-use");
    h.pump();
    assert!(h.text_content("#settings-msg").contains("isn't on your own network"), "{}", h.text_content("#settings-msg"));
    // the computer at home: its models found, one chosen, used
    h.click("#server-address");
    for _ in 0.."http://example.com/v1".len() {
        h.press(Key::Named(NamedKey::Backspace));
    }
    type_into(&mut h, "#server-address", &format!("http://127.0.0.1:{port}/v1"));
    h.click("#server-find");
    settle_for(&mut h, std::time::Duration::from_secs(20), |h| h.query("#server-models").is_some() || h.query("#server-error").is_some());
    assert!(h.text_content("#server-models").contains("home-model"), "{}", h.text_content("#server-error"));
    h.click("#server-model-0");
    h.click("#server-use");
    h.pump();
    assert!(h.query("#server-chosen").is_some(), "{}", h.text_content("#settings-msg"));
    let saved = std::fs::read_to_string(data.join("assistant.json")).unwrap();
    assert!(saved.contains("home-model") && saved.contains("\"server\""), "{saved}");
    #[cfg(unix)]
    assert_eq!(std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(data.join("assistant.json")).unwrap().permissions()) & 0o777, 0o600);

    // asked from the Ask tab, which says where the question goes
    screen(&mut h, "settings");
    h.click("#add-tab");
    h.pump();
    h.click("#add-ask");
    h.pump();
    assert!(h.text_content("#ask-model").contains("home-model on 127.0.0.1"));
    assert!(h.text_content("#ask-sent").contains("sent to 127.0.0.1"));
    // word studies are the reader's choice, off at first (they crowd a small model)
    assert!(h.query("#ask-words").is_some() && h.query("#ask-words.on").is_none());
    h.click("#ask-words");
    h.pump();
    assert!(h.query("#ask-words.on").is_some());
    h.click("#ask-words");
    h.pump();
    type_into(&mut h, "#ask-question", "Who created?");
    settle_for(&mut h, std::time::Duration::from_secs(20), |h| h.query("#ask-timing").is_some() || h.query("#ask-failed").is_some());
    assert_eq!(h.text_content("#ask-text").trim(), "In the beginning God created [1].", "{}", h.text_content("#ask-answer"));
    assert!(h.query(".ask-s.uncited").is_none() && h.query(".ask-s.bad").is_none());
    assert!(h.text_content("#ask-timing").contains("read 120 tokens"));
    // what was sent: the question and the source's text, and no key
    let chat = seen.lock().unwrap().iter().find(|r| r.starts_with("POST /v1/chat/completions")).cloned().unwrap();
    assert!(chat.contains("Who created?") && chat.contains("In the beginning God created"), "{chat}");
    assert!(chat.contains("\"model\":\"home-model\""));
    assert!(!chat.to_ascii_lowercase().contains("authorization:"));

    // a source number tapped: what the model read, under the answer
    assert_eq!(h.query_all(".ask-cite").len(), 1);
    h.click(".ask-cite");
    h.pump();
    assert!(h.text_content("#ask-cited").contains("[1] OPEN"), "{}", h.text_content("#ask-cited"));
    assert!(h.text_content("#ask-cited-text").contains("In the beginning God created"));
    h.click("#ask-cited-close");
    h.pump();
    assert!(h.query("#ask-cited").is_none());

    // kept as a note, in the notebook collecting new notes, linked to the passage
    assert!(h.text_content("#ask-save").contains("Quick notes"), "{}", h.text_content("#ask-save"));
    h.click("#ask-save");
    h.pump();
    assert!(h.text_content("#ask-saved").contains("Saved in Quick notes"));
    let notes = barley_core::Notes::load(&data.join("notes.json")).unwrap();
    let note = notes.all().iter().find(|n| n.title == "Genesis 1:1: Who created?").expect("the answer is kept");
    assert!(note.text.contains("In the beginning God created [1].") && note.text.contains("home-model on 127.0.0.1"), "{}", note.text);
    assert!(note.text.contains("- [1] OPEN"), "{}", note.text);
    assert_eq!(note.links.iter().map(|l| l.label()).collect::<Vec<_>>(), ["Genesis 1:1"]);
    h.click("#ask-open-note");
    h.pump();
    assert!(h.text_content("#note-tab").contains("Who created?"), "the note opens in its tab");

    // back to the answer: its source read in context, among the Bibles
    h.click("#col-Ask");
    h.pump();
    assert!(h.query("#ask-saved").is_some(), "the answer is still there");

    // a follow-up: the earlier question and answer stay above, and are given to the model
    type_into(&mut h, "#ask-follow", "And then?");
    settle_for(&mut h, std::time::Duration::from_secs(20), |h| h.query("#ask-turn-0").is_some() && (h.query("#ask-timing").is_some() || h.query("#ask-failed").is_some()));
    assert!(h.text_content("#ask-turn-0").contains("Genesis 1:1: Who created?"), "{}", h.text_content("#ask-turn-0"));
    assert!(h.text_content("#ask-turn-0").contains("In the beginning God created [1]."));
    assert_eq!(h.text_content("#ask-asked"), "And then?");
    assert_eq!(h.text_content("#ask-text").trim(), "In the beginning God created [1].", "{}", h.text_content("#ask-answer"));
    let chat = seen.lock().unwrap().iter().rev().find(|r| r.starts_with("POST /v1/chat/completions")).cloned().unwrap();
    assert!(chat.contains("Earlier in this conversation") && chat.contains("Question: Who created?") && chat.contains("And then?"), "{chat}");
    // the earlier answer's numbers still open its sources
    h.click("#ask-turn-0 .ask-cite");
    h.pump();
    assert!(h.query("#ask-turn-0 #ask-cited").is_some(), "{}", h.text_content("#ask-turn-0"));
    h.click("#ask-cited-close");
    h.pump();
    // the note saved before takes the rest of the conversation
    assert_eq!(h.text_content("#ask-save"), "Add to the note");
    h.click("#ask-save");
    h.pump();
    assert!(h.query("#ask-saved").is_some());
    let notes = barley_core::Notes::load(&data.join("notes.json")).unwrap();
    let kept: Vec<_> = notes.all().iter().filter(|n| n.title == "Genesis 1:1: Who created?").collect();
    assert_eq!(kept.len(), 1, "the same note, brought up to date");
    assert!(kept[0].text.contains("**Who created?**") && kept[0].text.contains("**And then?**"), "{}", kept[0].text);
    assert_eq!(kept[0].links.iter().map(|l| l.label()).collect::<Vec<_>>(), ["Genesis 1:1"]);
    h.click(".ask-cite");
    h.pump();
    h.click("#ask-cited-go");
    h.pump();
    assert!(h.query("#ask-tab").is_none(), "the Bibles come back");
    assert_eq!(h.text_content("#title"), "Genesis 1:1");

    // about the whole Bible: the verses holding the question's words
    h.click("#col-Ask");
    h.pump();
    h.click("#ask-whole");
    h.pump();
    assert!(h.query("#ask-whole-note").is_some());
    h.click("#ask-question");
    for _ in 0.."Who created?".len() {
        h.press(Key::Named(NamedKey::Backspace));
    }
    type_into(&mut h, "#ask-question", "What does the Bible say about creation?");
    settle_for(&mut h, std::time::Duration::from_secs(20), |h| h.query("#ask-error").is_some() || h.text_content("#ask-asked").starts_with("The Bible:") && h.query("#ask-timing").is_some());
    assert!(h.query("#ask-error").is_none(), "{}", h.text_content("#ask-error"));
    assert!(h.text_content("#ask-src-1").contains("Genesis 1:1"), "{}", h.text_content("#ask-answer"));
    h.click("#ask-save");
    h.pump();
    let notes = barley_core::Notes::load(&data.join("notes.json")).unwrap();
    let note = notes.all().iter().find(|n| n.title == "The Bible: What does the Bible say about creation?").expect("kept");
    assert_eq!(note.links.iter().map(|l| l.label()).collect::<Vec<_>>(), ["Genesis 1:1"], "linked to the verse it cites");

    // a key, once saved, is sent but never shown
    screen(&mut h, "settings");
    type_into(&mut h, "#server-key", "sk-secret-123");
    h.click("#server-use");
    h.pump();
    assert!(h.query("#server-key").is_none() && h.query("#server-key-saved").is_some());
    assert!(!h.text_content("#settings").contains("sk-secret-123"));
    seen.lock().unwrap().clear();
    h.click("#server-find");
    let s2 = seen.clone();
    settle_for(&mut h, std::time::Duration::from_secs(20), move |_| !s2.lock().unwrap().is_empty());
    assert!(seen.lock().unwrap().iter().any(|r| r.to_ascii_lowercase().contains("authorization: bearer sk-secret-123")), "{:?}", seen.lock().unwrap());
    // Remove: the field comes back empty
    h.click("#server-key-remove");
    h.pump();
    assert!(h.query("#server-key").is_some());
    assert!(!h.text_content("#settings").contains("sk-secret-123"));
}

#[test]
fn todays_devotional_from_reading_plans() {
    use sheaf_import_commentary::{Run, Section, write_book};
    let lib = library("devotional");
    // yesterday, today and tomorrow in UTC: the app's local day is one of them
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64;
    let utc_day = barley_core::plans::day_number(now, 0);
    let sections: Vec<Section> = (-1..=1)
        .map(|i| {
            let (_, m, d) = barley_core::plans::date(utc_day + i);
            let title = format!("Reading {m}/{d}");
            Section { runs: vec![Run { text: format!("The text for {title}."), ..Run::default() }], title, day: Some(format!("--{m:02}-{d:02}")), day_part: Some("morning".into()), ..Default::default() }
        })
        .collect();
    let meta: Vec<(String, String)> = [
        ("resource.id", "test.daily"), ("resource.version", "1"), ("resource.title", "Daily Readings"), ("resource.abbreviation", "DAILY"), ("resource.language", "en"),
        ("license.spdx", "LicenseRef-public-domain"), ("license.permitted_uses", "display"), ("provenance.source", "t"), ("provenance.converter", "t"),
    ]
    .map(|(a, b)| (a.to_string(), b.to_string()))
    .to_vec();
    write_book(&sections, &meta, "daily", &lib.join("daily.sheaf")).unwrap();
    let mut h = app(&lib, Start { place: Some("Gen 1".into()), ..Default::default() });
    screen(&mut h, "plans");
    assert!(h.text_content("#today").contains("Daily Readings"), "{}", h.text_content("#today"));
    assert!(h.query("#devotional-0-1").is_none() && h.query("#devotional-1-0").is_none(), "only today's");
    assert_eq!(h.text_content("#devotional-0-0"), "Morning", "under today's date, its part of the day");
    h.click("#devotional-0-0");
    h.pump();
    let text = h.text_content("#book-text");
    let shown: Vec<String> = (-1..=1).map(|i| { let (_, m, d) = barley_core::plans::date(utc_day + i); format!("The text for Reading {m}/{d}.") }).filter(|t| text.contains(t.as_str())).collect();
    assert_eq!(shown.len(), 1, "one day's reading: {text}");
}

#[test]
fn a_reading_reminder_each_day() {
    let lib = library("reminder");
    let mut h = app(&lib, Start { place: Some("Gen 1".into()), ..Default::default() });
    screen(&mut h, "settings");
    assert!(h.query("#reminder-time").is_none(), "off at first");
    h.click("#reminder-on");
    h.pump();
    assert_eq!(h.text_content("#reminder-time"), "07:30");
    let spec = barley::reminder::headless_spec();
    let lines: Vec<&str> = spec.lines().collect();
    assert_eq!((lines[0], lines.len()), ("07:30", 1 + barley::reminder::DAYS), "{spec}");
    assert!(lines[1].ends_with("\tToday's reading\tTime for today's reading."), "no plan followed: {}", lines[1]);
    h.click("#reminder-back-hour");
    h.click("#reminder-on-15");
    h.pump();
    assert_eq!(h.text_content("#reminder-time"), "06:45");
    assert!(barley::reminder::headless_spec().starts_with("06:45\n"));
    assert!(barley_core::Settings::load(&barley_core::Store::for_library(&lib).settings_path()).unwrap().reminder == Some(405), "kept in settings.json");

    // a plan started: the reminders name its readings, and today's goes once it is done
    screen(&mut h, "plans");
    h.click("#plan-start-gospels-30");
    h.pump();
    let spec = barley::reminder::headless_spec();
    assert!(spec.lines().nth(1).unwrap().ends_with("\tThe Gospels in 30 days: Matthew 1–5"), "{spec}");
    h.click("#tick-gospels-30-0");
    h.pump();
    let spec = barley::reminder::headless_spec();
    assert!(spec.lines().nth(1).unwrap().ends_with("\tThe Gospels in 30 days: Matthew 6–8"), "today's reading done: tomorrow's comes first: {spec}");
    screen(&mut h, "settings");
    h.click("#reminder-off");
    h.pump();
    assert_eq!(barley::reminder::headless_spec(), "off");
}

#[test]
fn a_psalm_titles_notes_are_shown_under_it() {
    let d = dir("heading-notes").join("library");
    std::fs::create_dir_all(&d).unwrap();
    let mut w = Writer::create(d.join("web.sheaf")).unwrap();
    meta(&mut w, "test.web", "en", "bible.kjv", &[]);
    w.add_scheme("bible.kjv", "bible", "KJV").unwrap();
    w.add_stream("main", "", "text").unwrap();
    w.add_layer(&layer("strongs")).unwrap();
    for id in ["heading.before", "heading.footnote"] {
        w.add_layer(&LayerDef { kind: LayerKind::TokenData, search: false, ..layer(id) }).unwrap();
    }
    let p = verse(&mut w, "bible.kjv", "Ps.46.1", &[("God", ""), ("is", ""), ("our", ""), ("refuge", "")]);
    w.add_token_value("heading.before", p[0], 0, "According to Alamoth.").unwrap();
    w.add_token_value("heading.footnote", p[0], 0, "Alamoth is a musical term.").unwrap();
    verse(&mut w, "bible.kjv", "Ps.46.2", &[("Therefore", "")]);
    w.finish().unwrap();
    let mut h = app(&d, Start { place: Some("Ps 46".into()), ..Default::default() });
    // paragraphs (one Bible), then a verse per line
    for rows in [false, true] {
        assert_eq!(h.query(".row").is_some(), rows);
        assert_eq!(h.text_content(".heading"), "According to Alamoth.", "the note is not in the title");
        assert_eq!(h.text_content(".heading-note"), "Alamoth is a musical term.", "but under it");
        verse_rows(&mut h);
    }
}

/// A Bible with an introduction to Genesis, a glossary and the divine name
/// in small capitals (SPEC.md §4.2, §6).
#[test]
fn a_bibles_introduction_and_glossary_open_over_the_reading() {
    let d = dir("matter").join("library");
    std::fs::create_dir_all(&d).unwrap();
    let mut w = Writer::create(d.join("tb.sheaf")).unwrap();
    meta(&mut w, "test.tb", "en", "bible.kjv", &[("resource.abbreviation", "TB")]);
    w.add_scheme("bible.kjv", "bible", "KJV").unwrap();
    w.add_stream("main", "", "text").unwrap();
    w.add_layer(&layer("strongs")).unwrap();
    for id in ["paragraph.before", "style", "book.name.short"] {
        w.add_layer(&LayerDef { kind: LayerKind::TokenAttr, search: false, ..layer(id) }).unwrap();
    }
    let genesis = &sheaf_refs::BOOKS[sheaf_refs::book_index("Gen").unwrap()];
    let words = |w: &mut Writer, ws: &[&str]| -> Vec<i64> { ws.iter().map(|t| w.push_token("main", t, " ").unwrap()).collect() };
    let intro = words(&mut w, &["Genesis", "The", "book", "of", "beginnings."]);
    w.add_token_value("paragraph.before", intro[0], 0, "mt1").unwrap();
    w.add_token_value("paragraph.before", intro[1], 0, "ip").unwrap();
    w.add_verse("bible.kjv", &sheaf_refs::VerseRef { book: genesis, chapter: 0, verse: 0 }, intro[0], intro[4]).unwrap();
    let v = verse(&mut w, "bible.kjv", "Gen.1.1", &[("In", ""), ("the", ""), ("beginning", ""), ("the", ""), ("LORD", "")]);
    w.add_token_value("style", v[4], 0, "nd").unwrap();
    let glo = words(&mut w, &["Glossary", "Abba:", "father."]);
    w.add_token_value("paragraph.before", glo[0], 0, "mt1").unwrap();
    w.add_token_value("book.name.short", glo[0], 0, "Glossary").unwrap();
    w.add_token_value("paragraph.before", glo[1], 0, "ili").unwrap();
    w.add_part("bible.kjv", "GLO", glo[0], glo[2]).unwrap();
    w.finish().unwrap();

    let mut h = app(&d, Start { place: Some("Gen 1".into()), ..Default::default() });
    assert_eq!(h.text_content(".w.sc"), "LORD", "the divine name in small capitals");
    assert!(!h.text_content(".reading").contains("beginnings"), "the introduction is not in the chapter");
    h.click("#intro-0");
    h.pump();
    assert_eq!(h.text_content(".matter-title"), "TB: introduction to Genesis");
    assert_eq!(h.text_content("#matter-text .intro-title").trim(), "Genesis");
    assert!(h.text_content("#matter-text").contains("The book of beginnings."));
    escape(&mut h);
    assert!(h.query("#matter-view").is_none(), "Escape closes it");
    // the glossary, from the tab's menu
    hold(&mut h, "#col-TB");
    assert!(h.query("#tab-intro").is_some());
    h.click("#tab-part-GLO");
    h.pump();
    assert!(h.query("#tab-menu").is_none());
    assert_eq!(h.text_content(".matter-title"), "TB: Glossary");
    assert!(h.text_content("#matter-text").contains("Abba: father."));
    h.click("#matter-close");
    h.pump();
    assert!(h.query("#matter-view").is_none());
}

/// A book with a table and the printed edition's page numbers (SPEC.md
/// §12.1, §12.2).
#[test]
fn tables_and_page_numbers_in_a_book() {
    use sheaf_import_commentary::{RunBuilder, Section, write_book};
    let mut b = RunBuilder::default();
    b.text("The kings of Judah:", &[], &[], None);
    b.page("12");
    b.begin_table();
    b.row();
    b.cell(true, None);
    b.text("King", &[], &[], None);
    b.cell(true, None);
    b.text("Years", &[], &[], None);
    b.row();
    b.cell(false, None);
    b.text("Asa", &[], &[], None);
    b.cell(false, None);
    b.text("41", &[], &[], None);
    b.row();
    b.cell(false, Some("2".into()));
    b.text("All good kings.", &[], &[], None);
    b.end_table();
    b.text("After the table.", &[], &[], None);
    let sections = vec![Section { title: "Kings".into(), depth: 0, runs: b.take(), ..Default::default() }];
    let meta: Vec<(String, String)> = [
        ("resource.id", "test.kings"), ("resource.version", "1"), ("resource.title", "Kings"), ("resource.abbreviation", "KINGS"), ("resource.language", "en"),
        ("license.spdx", "LicenseRef-public-domain"), ("license.permitted_uses", "display"), ("provenance.source", "t"), ("provenance.converter", "t"),
    ]
    .map(|(a, b)| (a.to_string(), b.to_string()))
    .to_vec();
    for pages in [false, true] {
        // a library each: the book's tab, once opened, stays open
        let d = library(&format!("tables-{pages}"));
        write_book(&sections, &meta, "kings", &d.join("kings.sheaf")).unwrap();
        let settings = barley_core::Store::for_library(&d).settings_path();
        barley_core::Settings { beside: false, page_numbers: pages, ..Default::default() }.save(&settings).unwrap();
        let mut h = app(&d, Start { place: Some("Gen 1".into()), ..Default::default() });
        h.click("#add-tab");
        h.pump();
        h.click("#add-KINGS");
        h.pump();
        // (page 12 begins with the table's first word)
        let cells: Vec<String> = h.query_all("#book-text .tcell").into_iter().map(|n| h.base().get_node(n).unwrap().text_content().replace("[p. 12] ", "")).collect();
        assert_eq!(cells, ["King", "Years", "Asa", "41", "All good kings."]);
        assert_eq!(h.query_all("#book-text .tcell.head").len(), 2);
        let style = |n| h.base().get_node(n).unwrap().attrs().and_then(|a| a.iter().find(|a| &*a.name.local == "style").map(|a| a.value.clone())).unwrap_or_default();
        let spans: Vec<String> = h.query_all("#book-text .tcell").into_iter().map(style).collect();
        assert!(spans[4].contains("grid-row: 3") && spans[4].contains("grid-column: 1 / span 2"), "{spans:?}");
        assert!(h.text_content("#book-text").contains("After the table."));
        assert_eq!(h.query("#book-text .pgnum").is_some(), pages, "page numbers only when asked for");
        if pages {
            assert_eq!(h.text_content("#book-text .pgnum").trim(), "[p. 12]");
        }
    }
}

#[test]
fn a_poems_lines_and_the_lines_it_sets_in() {
    use sheaf_import_commentary::{RunBuilder, Section, write_book};
    let mut b = RunBuilder::default();
    b.text("I", &[], &[], Some("heading"));
    b.brk("indent");
    b.text("Which to enjoy", &[], &[], Some("verse"));
    b.brk("line");
    b.text("Reaches the soul, with love all set afire;", &[], &[], Some("verse"));
    b.brk("indent");
    b.text("Becoming blind,", &[], &[], Some("verse"));
    b.brk("par");
    b.text("After the poem.", &[], &[], None);
    let sections = vec![Section { title: "Poem".into(), depth: 0, runs: b.take(), ..Default::default() }];
    let meta: Vec<(String, String)> = [
        ("resource.id", "test.poem"), ("resource.version", "1"), ("resource.title", "Poems"), ("resource.abbreviation", "POEM"), ("resource.language", "en"),
        ("license.spdx", "LicenseRef-public-domain"), ("license.permitted_uses", "display"), ("provenance.source", "t"), ("provenance.converter", "t"),
    ]
    .map(|(a, b)| (a.to_string(), b.to_string()))
    .to_vec();
    let d = library("poem-indent");
    write_book(&sections, &meta, "poem", &d.join("poem.sheaf")).unwrap();
    let settings = barley_core::Store::for_library(&d).settings_path();
    barley_core::Settings { beside: false, ..Default::default() }.save(&settings).unwrap();
    let mut h = app(&d, Start { place: Some("Gen 1".into()), ..Default::default() });
    h.click("#add-tab");
    h.pump();
    h.click("#add-POEM");
    h.pump();
    let lines = |sel: &str| -> Vec<String> { h.query_all(sel).into_iter().map(|n| h.base().get_node(n).unwrap().text_content().trim().to_string()).collect() };
    assert_eq!(lines("#book-text .bk-verse"), ["Which to enjoy", "Reaches the soul, with love all set afire;", "Becoming blind,"]);
    // set in: the stanza's first line after its heading, and a line within it
    assert_eq!(lines("#book-text .bk-verse.ind"), ["Which to enjoy", "Becoming blind,"]);
    assert_eq!(lines("#book-text .bk-verse.cont"), ["Reaches the soul, with love all set afire;", "Becoming blind,"]);
    assert_eq!(lines("#book-text .bk-par"), ["After the poem."]);
}
