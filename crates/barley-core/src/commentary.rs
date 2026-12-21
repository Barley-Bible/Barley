//! What installed commentaries say about a verse (SPEC.md §12).
//!
//! An entry is found only through the passage it states. There is no
//! "nearest earlier entry" rule: a verse nobody commented on has no entry.

use std::collections::HashMap;

use rusqlite::params;
use sheaf_refs::Book;

use crate::lexicon::Run;
use crate::library::{Entry, Library, NAV_SCHEME};
use crate::passage::load_words;
use crate::{Place, Result};

/// Book index, chapter, verse; 0 and `u32::MAX` bound whole chapters and books.
type Key = (usize, u32, u32);

#[derive(Debug, Clone)]
pub(crate) struct Passage {
    pub(crate) scheme: String,
    pub(crate) start: Key,
    pub(crate) end: Key,
    osis: String,
    pub(crate) first: i64,
    pub(crate) last: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Scope {
    Verses,
    Chapter,
    Book,
}

/// One entry about the verses asked for. Its text is loaded separately.
#[derive(Debug, Clone, PartialEq)]
pub struct CommentaryHit {
    /// Index into [`Library::commentaries`].
    pub commentary: usize,
    pub title: String,
    pub attribution: Option<String>,
    /// "Genesis 1:3-5", "Genesis 1", "Genesis".
    pub label: String,
    pub scope: Scope,
    first: i64,
    last: i64,
}

fn parse_key(s: &str) -> Option<(usize, Option<u32>, Option<u32>)> {
    let mut it = s.split('.');
    let b = sheaf_refs::book_index(it.next()?)?;
    let mut num = || it.next().map(|x| x.parse::<u32>().ok());
    let (c, v) = (num(), num());
    // a part that is there but isn't a number makes the passage unusable
    if c == Some(None) || v == Some(None) || it.next().is_some() {
        return None;
    }
    Some((b, c.flatten(), v.flatten()))
}

pub(crate) fn parse_passage(value: &str, first: i64, last: i64) -> Option<Passage> {
    let (scheme, osis) = value.split_once(':')?;
    let (a, b) = osis.split_once('-').unwrap_or((osis, osis));
    let ((ab, ac, av), (bb, bc, bv)) = (parse_key(a)?, parse_key(b)?);
    Some(Passage {
        scheme: scheme.into(),
        start: (ab, ac.unwrap_or(0), av.unwrap_or(0)),
        end: (bb, bc.unwrap_or(u32::MAX), bv.unwrap_or(u32::MAX)),
        osis: osis.into(),
        first,
        last,
    })
}

fn label(osis: &str) -> String {
    let (a, b) = osis.split_once('-').map_or((osis, None), |(a, b)| (a, Some(b)));
    let Some((bi, c, v)) = parse_key(a) else { return osis.into() };
    let name = sheaf_refs::BOOKS[bi].name;
    let start = match (c, v) {
        (Some(c), Some(v)) => format!("{name} {c}:{v}"),
        (Some(c), None) => format!("{name} {c}"),
        _ => name.to_string(),
    };
    match b.and_then(parse_key) {
        Some((b2, c2, Some(v2))) if b2 == bi && c2 == c => format!("{start}-{v2}"),
        Some((b2, Some(c2), Some(v2))) if b2 == bi => format!("{start}-{c2}:{v2}"),
        Some((b2, Some(c2), None)) if b2 == bi => format!("{start}-{c2}"),
        Some(_) => osis.into(),
        None => start,
    }
}

impl Entry {
    /// Token range of a unit of this resource by its key.
    pub(crate) fn unit(&self, key: &str) -> Result<Option<(i64, i64)>> {
        use rusqlite::OptionalExtension;
        Ok(self
            .res
            .sql()
            .prepare_cached("SELECT first_pos, last_pos FROM sheaf_verse WHERE scheme = ?1 AND ref = ?2 AND first_pos IS NOT NULL")?
            .query_row(params![self.versification, key], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()?)
    }

    pub(crate) fn passages(&self) -> Result<&[Passage]> {
        if let Some(p) = self.passages.get() {
            return Ok(p);
        }
        let mut out = Vec::new();
        if let Some(l) = self.layer("passage") {
            let mut st = self.res.sql().prepare("SELECT value, first_pos, last_pos FROM sheaf_span_attr WHERE lid = ?1 ORDER BY first_pos, id")?;
            let rows = st.query_map(params![l.lid], |r| Ok((r.get::<_, String>(0)?, r.get(1)?, r.get(2)?)))?;
            for r in rows {
                let (v, f, la) = r?;
                out.extend(parse_passage(&v, f, la));
            }
        }
        Ok(self.passages.get_or_init(|| out))
    }
}

impl Library {
    /// Entries about verses `from..=to` of a chapter (in [`NAV_SCHEME`]):
    /// per commentary, sections first, then chapter and book introductions.
    pub fn commentary_on(&self, book: &'static Book, chapter: u32, from: u32, to: u32) -> Result<Vec<CommentaryHit>> {
        let mut out = Vec::new();
        for (ci, e) in self.commentaries.iter().enumerate() {
            let mut wanted: HashMap<&str, Vec<Key>> = HashMap::new();
            let mut hits: Vec<CommentaryHit> = Vec::new();
            for p in e.passages()? {
                let keys = wanted.entry(p.scheme.as_str()).or_insert_with(|| {
                    (from..=to)
                        .flat_map(|v| {
                            let osis = format!("{}.{chapter}.{v}", book.osis);
                            // through the commentary's own mapping, or not at all
                            e.res.map_ref(NAV_SCHEME, &p.scheme, &osis).map(|m| m.into_iter().map(|m| m.ref_).collect::<Vec<_>>()).unwrap_or_default()
                        })
                        .filter_map(|r| parse_key(&r).and_then(|(b, c, v)| Some((b, c?, v?))))
                        .collect()
                });
                if !keys.iter().any(|k| p.start <= *k && *k <= p.end) {
                    continue;
                }
                let scope = match p.osis.split('-').next().unwrap_or("").matches('.').count() {
                    0 => Scope::Book,
                    1 => Scope::Chapter,
                    _ => Scope::Verses,
                };
                // an entry with several matching passages is listed once
                if !hits.iter().any(|h| h.first == p.first) {
                    hits.push(CommentaryHit { commentary: ci, title: e.title.clone(), attribution: e.attribution.clone(), label: label(&p.osis), scope, first: p.first, last: p.last });
                }
            }
            hits.sort_by_key(|h| (h.scope, h.first));
            out.extend(hits);
        }
        Ok(out)
    }

    /// One commentary's entries on a whole chapter, to read through: its
    /// introduction to the chapter, then its sections in order (and, at a
    /// book's first chapter, the book's introduction first).
    pub fn commentary_chapter(&self, commentary: usize, book: &'static Book, chapter: u32) -> Result<Vec<CommentaryHit>> {
        let verses = self.verses(book, chapter);
        let (Some(&from), Some(&to)) = (verses.first(), verses.last()) else { return Ok(vec![]) };
        let first_chapter = self.chapters(book).first() == Some(&chapter);
        let mut hits: Vec<CommentaryHit> = self
            .commentary_on(book, chapter, from, to)?
            .into_iter()
            .filter(|h| h.commentary == commentary && (h.scope != Scope::Book || first_chapter))
            .collect();
        let rank = |s: Scope| match s {
            Scope::Book => 0,
            Scope::Chapter => 1,
            Scope::Verses => 2,
        };
        hits.sort_by_key(|h| (rank(h.scope), h.first));
        Ok(hits)
    }

    /// The text of an entry.
    pub fn commentary_text(&self, h: &CommentaryHit) -> Result<Vec<Run>> {
        let Some(e) = self.commentaries.get(h.commentary) else { return Ok(vec![]) };
        self.prose(e, h.first, h.last)
    }

    /// Runs of a commentary or dictionary entry, with their links.
    pub(crate) fn prose(&self, e: &Entry, first: i64, last: i64) -> Result<Vec<Run>> {
        let own = format!("{}:", e.versification);
        let mut places: HashMap<String, Option<Place>> = HashMap::new();
        Ok(load_words(usize::MAX, e, first, last)?
            .iter()
            .map(|w| {
                let mut r = Run::of(w);
                r.entry = r.reference.as_ref().and_then(|x| x.strip_prefix(&own)).map(str::to_string);
                if r.entry.is_none() {
                    r.place = r.reference.as_ref().and_then(|x| *places.entry(x.clone()).or_insert_with(|| self.resolve_ref(x)));
                }
                r
            })
            .collect())
    }

    /// The entry of a commentary with this key, e.g. from a search.
    pub(crate) fn commentary_entry(&self, ci: usize, key: &str) -> Result<Option<CommentaryHit>> {
        let Some(e) = self.commentaries.get(ci) else { return Ok(None) };
        let Some((first, last)) = e.unit(key)? else { return Ok(None) };
        // front matter has no passage: its key is its name
        let osis = e.passages()?.iter().find(|p| p.first == first).map(|p| p.osis.clone()).unwrap_or_else(|| key.to_string());
        let scope = match osis.split('-').next().unwrap_or("").matches('.').count() {
            0 => Scope::Book,
            1 => Scope::Chapter,
            _ => Scope::Verses,
        };
        Ok(Some(CommentaryHit { commentary: ci, title: e.title.clone(), attribution: e.attribution.clone(), label: label(&osis), scope, first, last }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_and_bounds() {
        for (o, l) in [("Gen", "Genesis"), ("Gen.1", "Genesis 1"), ("Gen.1.3-Gen.1.5", "Genesis 1:3-5"), ("Gen.1.31-Gen.2.3", "Genesis 1:31-2:3"), ("Jude.1.1", "Jude 1:1")] {
            assert_eq!(label(o), l);
        }
        let p = parse_passage("bible.kjv:Gen.2", 1, 2).unwrap();
        assert!(p.start <= (0, 2, 1) && (0, 2, 25) <= p.end && (0, 3, 1) > p.end);
        assert!(parse_passage("bible.kjv:Gen.x.1", 1, 2).is_none() && parse_passage("Gen.1", 1, 2).is_none());
    }
}
