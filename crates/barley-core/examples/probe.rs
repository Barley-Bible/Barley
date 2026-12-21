//! Manual check against a real library: `cargo run --release -p barley-core --example probe -- data/out "John 1" [word-entry word-pos]`
use std::time::Instant;

use barley_core::{Cell, Library, Query, parse_place};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let t = Instant::now();
    let (lib, problems) = Library::open_dir(a[1].as_ref()).unwrap();
    println!("opened {} entries in {:?}; problems: {problems:?}", lib.entries.len(), t.elapsed());
    for e in &lib.entries {
        println!("  {} {} [{}] {} aligns={:?}", e.abbrev, e.title, e.language, e.versification, e.aligns);
    }
    println!("books: {}", lib.books().len());
    let p = parse_place(&a[2]).unwrap();
    let t = Instant::now();
    let ch = lib.chapter(p.book, p.chapter).unwrap();
    println!("{} rows in {:?}", ch.rows.len(), t.elapsed());
    for row in ch.rows.iter().take(3) {
        println!("{}", row.nav_ref);
        for (i, c) in row.cells.iter().enumerate() {
            let ab = &lib.entries[i].abbrev;
            match c {
                Cell::Text(v) => {
                    for vt in v {
                        let s: String = vt.words.iter().filter(|w| w.is_main()).map(|w| format!("{}{}", w.text, w.after)).collect();
                        let linked = vt.words.iter().filter(|w| !w.links.is_empty()).count();
                        println!("  {ab} {}{}: {s}  [{} words linked]", vt.own_ref, if vt.partial { " (partial)" } else { "" }, linked);
                    }
                }
                Cell::Empty(r) => println!("  {ab}: (no text: {r:?})"),
                Cell::Absent => println!("  {ab}: —"),
            }
        }
    }
    let first_word = ch.rows[0].cells.iter().flat_map(|c| c.words()).next().unwrap().key;
    let t = Instant::now();
    let st = lib.study(first_word).unwrap();
    println!("study in {:?}: {st:#?}", t.elapsed());
    for q in ["H430", "G26", "λόγος", "loved world", "אלהים"] {
        let t = Instant::now();
        let r = lib.search(&Query::parse(q).unwrap(), 50).unwrap();
        println!("search {q:?}: {:?} truncated={} in {:?}; first {:?}", r.counts, r.truncated, t.elapsed(), r.hits.first().map(|h| (&h.own_ref, h.place.map(|p| p.label()), h.hits.len())));
    }
    if let Some(n) = a.get(3) {
        let t = Instant::now();
        let ch = lib.chapter(parse_place(n).unwrap().book, parse_place(n).unwrap().chapter).unwrap();
        println!("{n}: {} rows in {:?}", ch.rows.len(), t.elapsed());
    }
}
