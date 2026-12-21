//! `cargo run --release -p barley-core --example lexprobe -- <library dir>`
use barley_core::{Cell, Library, parse_place};

fn main() {
    let dir = std::env::args().nth(1).expect("library dir");
    barley_core::ensure_search_index(dir.as_ref()).unwrap();
    let (lib, problems) = Library::open_dir(dir.as_ref()).unwrap();
    println!("bibles {:?}, lexicons {:?}, problems {problems:?}", lib.entries.iter().map(|e| &e.abbrev).collect::<Vec<_>>(), lib.lexicons.iter().map(|e| &e.abbrev).collect::<Vec<_>>());
    for (place, entry, nth) in [("John 1", "NA28", 4), ("Gen 1", "WLC", 1), ("Gen 1", "BSB", 3), ("Matt 2", "NA28", 0)] {
        let p = parse_place(place).unwrap();
        let ch = lib.chapter(p.book, p.chapter).unwrap();
        let ei = lib.entries.iter().position(|e| e.abbrev == entry).unwrap();
        let Cell::Text(t) = &ch.rows[0].cells[ei] else { panic!() };
        let w = &t[0].words[nth];
        let t0 = std::time::Instant::now();
        let st = lib.study(w.key).unwrap();
        let t1 = std::time::Instant::now();
        let _ = lib.study(w.key).unwrap();
        println!("(second study {:?})", t1.elapsed());
        println!("\n{} {} ({:?}):", entry, w.text, t0.elapsed());
        for e in &st.lexicon {
            let linked = e.runs.iter().filter(|r| r.place.is_some()).count();
            let refs = e.runs.iter().filter(|r| r.reference.is_some()).count();
            let text: String = e.runs.iter().take(40).map(|r| format!("{}{}", r.text, r.after)).collect();
            println!("  [{} {}] {:?} {:?} {:?} {:?} also {:?} — {} runs, {refs} in refs, {linked} linked\n    {text}", e.lexicon, e.key, e.lemma, e.translit, e.gloss, e.morph, e.also, e.runs.len());
        }
    }
}
