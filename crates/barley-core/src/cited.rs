//! Where commentaries, dictionaries and books cite a passage: their `ref`
//! spans, looked up through the value index (SPEC.md §12, §13, §14), and in
//! books also the references written in their notes. A citation counts
//! when its verse, range or chapter overlaps the passage. Entries that are
//! themselves about the passage are left out: the commentary panel shows them.

use std::collections::BTreeMap;

use rusqlite::params;
use sheaf_refs::Book;

use crate::Result;
use crate::commentary::parse_passage;
use crate::library::{Entry, Library, NAV_SCHEME};
use crate::passage::load_words;
use crate::search::{TextEntry, TextKind};
use crate::BookHit;

/// The entries of one resource that cite the passage.
#[derive(Debug, Clone, PartialEq)]
pub struct CiteGroup {
    pub kind: TextKind,
    pub index: usize,
    pub title: String,
    /// (entry key, first citing token), in the resource's order.
    pub entries: Vec<(String, i64)>,
    /// The passage cited.
    want: (Key, Key),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Citation {
    pub entry: TextEntry,
    /// The words around the citation; `true` marks the citation itself.
    pub snippet: Vec<(String, bool)>,
    /// In a book: the run of the section's text (see `Library::book_text`)
    /// holding the citation, or the word its note is on.
    pub run: Option<usize>,
    /// When the citation is in one of that word's notes: which (in order).
    pub note: Option<usize>,
}

type Key = (usize, u32, u32);

fn overlaps(a: (Key, Key), b: (Key, Key)) -> bool {
    a.0 <= b.1 && b.0 <= a.1
}

impl Library {
    /// Commentaries, dictionaries and books citing verses `from..=to` of a
    /// chapter.
    pub fn cited_in(&self, book: &'static Book, chapter: u32, from: u32, to: u32) -> Result<Vec<CiteGroup>> {
        let Some(bi) = sheaf_refs::book_index(book.osis) else { return Ok(vec![]) };
        let want = ((bi, chapter, from), (bi, chapter, to));
        let mut out = Vec::new();
        for (kind, list) in [(TextKind::Commentary, &self.commentaries), (TextKind::Dictionary, &self.dictionaries), (TextKind::Book, &self.books)] {
            for (index, e) in list.iter().enumerate() {
                let mut entries = citing(e, book, want, kind == TextKind::Commentary)?;
                if kind == TextKind::Book {
                    in_notes(e, want, &mut entries)?;
                }
                if !entries.is_empty() {
                    out.push(CiteGroup { kind, index, title: e.title.clone(), entries, want });
                }
            }
        }
        Ok(out)
    }

    /// Read the Bible references in book `i`'s notes now (they are read
    /// on the first [`Library::cited_in`] otherwise), so an app can do it a
    /// book at a time while nothing else is happening.
    pub fn prepare_citations(&self, i: usize) -> Result<()> {
        if let Some(e) = self.books.get(i) {
            note_cites(e)?;
        }
        Ok(())
    }

    /// Entries `from..from + n` of a group, with the words around the citation.
    pub fn citations(&self, g: &CiteGroup, from: usize, n: usize) -> Result<Vec<Citation>> {
        let list = match g.kind {
            TextKind::Commentary => &self.commentaries,
            TextKind::Dictionary => &self.dictionaries,
            TextKind::Book => &self.books,
        };
        let Some(e) = list.get(g.index) else { return Ok(vec![]) };
        let mut out = Vec::new();
        for (key, pos) in g.entries.iter().skip(from).take(n) {
            let entry = match g.kind {
                TextKind::Commentary => self.commentary_entry(g.index, key)?.map(TextEntry::Commentary),
                TextKind::Dictionary => self.dictionary_entry(g.index, key)?.map(TextEntry::Dictionary),
                TextKind::Book => self.book_section(g.index, key)?.map(|section| TextEntry::Book(BookHit { title: e.title.clone(), section, attribution: e.attribution.clone() })),
            };
            let Some(entry) = entry else { continue };
            let Some((first, last)) = e.unit(key)? else { continue };
            if g.kind != TextKind::Book {
                out.push(Citation { entry, snippet: around(e, first, last, *pos)?, run: None, note: None });
                continue;
            }
            // runs are the section's words, one each (Library::prose)
            let words = load_words(usize::MAX, e, first, last)?;
            let run = words.iter().position(|w| w.key.pos == *pos);
            let cited_here = run.is_some_and(|i| words[i].get("ref").and_then(|r| parse_passage(r, 0, 0)).is_some_and(|p| overlaps((p.start, p.end), g.want)));
            let (snippet, note) = if cited_here { (around(e, first, last, *pos)?, None) } else { note_snippet(e, *pos, g.want)? };
            out.push(Citation { entry, snippet, run, note });
        }
        Ok(out)
    }
}

/// Entries of `e` with a `ref` overlapping `want`, each with its first such token.
fn citing(e: &Entry, book: &Book, want: (Key, Key), commentary: bool) -> Result<Vec<(String, i64)>> {
    let Some(l) = e.layer("ref") else { return Ok(vec![]) };
    // every reference into the book: "bible.kjv:Gen." up to (not including) "bible.kjv:Gen/"
    let (lo, hi) = (format!("{NAV_SCHEME}:{}.", book.osis), format!("{NAV_SCHEME}:{}/", book.osis));
    let mut st = e.res.sql().prepare_cached("SELECT first_pos, value FROM sheaf_span_attr WHERE lid = ?1 AND value >= ?2 AND value < ?3")?;
    let rows: Vec<(i64, String)> = st.query_map(params![l.lid, lo, hi], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<std::result::Result<_, _>>()?;
    // entries that are about the passage themselves
    let own: Vec<(i64, i64)> = if commentary {
        e.passages()?.iter().filter(|p| p.scheme == NAV_SCHEME && overlaps((p.start, p.end), want)).map(|p| (p.first, p.last)).collect()
    } else {
        vec![]
    };
    let mut found: BTreeMap<i64, (String, i64)> = BTreeMap::new();
    for (pos, value) in rows {
        let Some(p) = parse_passage(&value, pos, pos) else { continue };
        if !overlaps((p.start, p.end), want) {
            continue;
        }
        let Some((f, l, key)) = e.verse_at(pos)?.cloned() else { continue };
        if own.iter().any(|o| o.0 <= f && l <= o.1) {
            continue;
        }
        found.entry(f).and_modify(|x| x.1 = x.1.min(pos)).or_insert((key, pos));
    }
    Ok(found.into_values().collect())
}

/// Add the sections whose notes name the passage (a note's references are
/// written in its text, not marked): each at the word its note is on,
/// unless the section is listed already.
fn in_notes(e: &Entry, want: (Key, Key), entries: &mut Vec<(String, i64)>) -> Result<()> {
    let cites = note_cites(e)?;
    let mut found: BTreeMap<i64, (String, i64)> = BTreeMap::new();
    for &(pos, start, end) in cites {
        if !overlaps((start, end), want) {
            continue;
        }
        let Some((f, _, key)) = e.verse_at(pos)?.cloned() else { continue };
        if entries.iter().any(|(k, _)| *k == key) {
            continue;
        }
        found.entry(f).and_modify(|x| x.1 = x.1.min(pos)).or_insert((key, pos));
    }
    if !found.is_empty() {
        let firsts: Vec<i64> = entries.iter().map(|(k, _)| e.unit(k).ok().flatten().map_or(0, |u| u.0)).collect();
        let mut all: BTreeMap<i64, (String, i64)> = firsts.into_iter().zip(entries.drain(..)).collect();
        all.extend(found);
        entries.extend(all.into_values());
    }
    Ok(())
}

/// Every Bible reference written in a book's notes, read once.
fn note_cites(e: &Entry) -> Result<&[(i64, Key, Key)]> {
    if let Some(c) = e.note_cites.get() {
        return Ok(c);
    }
    let mut out = Vec::new();
    if let Some(l) = e.layer("footnote") {
        let mut st = e.res.sql().prepare("SELECT pos, value FROM sheaf_token_data WHERE lid = ?1")?;
        for r in st.query_map(params![l.lid], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
            let (pos, text) = r?;
            for f in sheaf_refs::prose::find(&text) {
                if let Some(p) = parse_passage(&format!("{NAV_SCHEME}:{}", f.osis), pos, pos) {
                    out.push((pos, p.start, p.end));
                }
            }
        }
    }
    Ok(e.note_cites.get_or_init(|| out))
}

/// Text with the words to mark.
type Snippet = Vec<(String, bool)>;

/// The note on a word that names the passage, with that reference marked.
fn note_snippet(e: &Entry, pos: i64, want: (Key, Key)) -> Result<(Snippet, Option<usize>)> {
    let Some(l) = e.layer("footnote") else { return Ok((vec![], None)) };
    let mut st = e.res.sql().prepare_cached("SELECT value FROM sheaf_token_data WHERE lid = ?1 AND pos = ?2 ORDER BY seq")?;
    let notes: Vec<String> = st.query_map(params![l.lid, pos], |r| r.get(0))?.collect::<std::result::Result<_, _>>()?;
    let names = |f: &sheaf_refs::prose::Found| parse_passage(&format!("{NAV_SCHEME}:{}", f.osis), 0, 0).is_some_and(|p| overlaps((p.start, p.end), want));
    let Some((ni, text, f)) = notes.iter().enumerate().find_map(|(i, t)| sheaf_refs::prose::find(t).into_iter().find(names).map(|f| (i, t, f))) else { return Ok((vec![], None)) };
    let before: Vec<&str> = text[..f.start].split_whitespace().collect();
    let after: Vec<&str> = text[f.end..].split_whitespace().collect();
    let mut out = vec![("Note: ".to_string(), false)];
    if before.len() > 25 {
        out.push(("… ".into(), false));
    }
    let b = before[before.len().saturating_sub(25)..].join(" ");
    if !b.is_empty() {
        out.push((format!("{b} "), false));
    }
    out.push((text[f.start..f.end].to_string(), true));
    let a = after[..after.len().min(25)].join(" ");
    let sep = if text[f.end..].starts_with(char::is_whitespace) { " " } else { "" };
    if !a.is_empty() {
        out.push((format!("{sep}{a}"), false));
    }
    if after.len() > 25 {
        out.push((" …".into(), false));
    }
    Ok((out, Some(ni)))
}

/// About 25 words before and after the citing token.
fn around(e: &Entry, first: i64, last: i64, pos: i64) -> Result<Vec<(String, bool)>> {
    let words = load_words(usize::MAX, e, first.max(pos - 40), last.min(pos + 40))?;
    // a new paragraph or line counts as a space
    let text = |w: &crate::Word| format!("{}{}{}", if w.get("break.before").is_some() { " " } else { "" }, w.text, w.after);
    let at = words.iter().position(|w| w.key.pos == pos).unwrap_or(0);
    let cite = words[at].get("ref").map(str::to_string);
    // the citation may span several tokens ("Jn 3:16" split by formatting)
    let end = at + words[at..].iter().take_while(|w| w.get("ref").map(str::to_string) == cite).count();
    let mut before: Vec<String> = Vec::new();
    for w in words[..at].iter().rev() {
        before.insert(0, text(w));
        if before.iter().map(|x| x.split_whitespace().count()).sum::<usize>() >= 25 {
            break;
        }
    }
    let mut after_ = String::new();
    for w in &words[end..] {
        after_.push_str(&text(w));
        if after_.split_whitespace().count() >= 25 {
            break;
        }
    }
    let mut out = Vec::new();
    let b = before.concat();
    if first < words.first().map_or(first, |w| w.key.pos) || b.split_whitespace().count() >= 25 {
        out.push(("… ".to_string(), false));
    }
    out.push((b, false));
    out.push((words[at..end].iter().map(text).collect(), true));
    out.push((after_, false));
    if last > words.last().map_or(last, |w| w.key.pos) {
        out.push((" …".into(), false));
    }
    Ok(out.into_iter().filter(|x| !x.0.is_empty()).collect())
}
