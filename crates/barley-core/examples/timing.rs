use std::time::Instant;
use barley_core::Library;
fn main() {
    let (lib, _) = Library::open_dir("data/out".as_ref()).unwrap();
    let e = &lib.entries[2]; // BSB
    let refs: Vec<String> = (1..=51).map(|v| format!("John.1.{v}")).collect();
    let t = Instant::now();
    for r in &refs { e.res.map_ref("bible.kjv", &e.versification, r).unwrap(); }
    println!("map_ref same scheme x51 {:?}", t.elapsed());
    let g = &lib.entries[1];
    let t = Instant::now();
    for r in &refs { g.res.map_ref("bible.kjv", &g.versification, r).unwrap(); }
    println!("map_ref kjv->nrsv x51 {:?}", t.elapsed());
    let t = Instant::now();
    let vs: Vec<_> = refs.iter().map(|r| e.res.verse_exact(&e.versification, r).unwrap()).collect();
    println!("verse_exact (incl tokens) x51 {:?}", t.elapsed());
    let t = Instant::now();
    for v in &vs { e.res.tokens(v.first_pos, v.last_pos).unwrap(); }
    println!("tokens x51 {:?}", t.elapsed());
}
