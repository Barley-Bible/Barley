//! A chapter as parallel rows: one row per verse of the navigation scheme,
//! one cell per resource, with word-level alignment links between cells.

use std::collections::HashMap;
use std::sync::Arc;

use rusqlite::params;
use sheaf_core::{LayerKind, resolve_tid};
use sheaf_refs::{Book, VerseRef};

use crate::library::{Entry, Library, NAV_SCHEME};
use crate::{Error, Result};

/// Identifies a word anywhere in the library.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WordKey {
    pub entry: usize,
    pub pos: i64,
}

#[derive(Debug, Clone)]
pub struct Word {
    pub key: WordKey,
    pub tid: String,
    /// `main`, or another stream (`qere`, `alt`).
    pub stream: String,
    pub text: String,
    pub after: String,
    /// Layer values on this token: (layer id, value), column value first.
    pub values: Vec<(Arc<str>, String)>,
    /// Aligned words in other resources (both directions).
    pub links: Vec<WordKey>,
    /// Marks inside this token's footnotes (SPEC.md §12.3).
    pub marks: Vec<NoteMark>,
}

/// A mark in the text of one of a token's `token-data` values (a footnote):
/// characters `start..start + len` of the `index`-th value of `layer`
/// carry `value` of the span layer `span` (`style`, `lang`, `ref`).
#[derive(Debug, Clone, PartialEq)]
pub struct NoteMark {
    pub layer: Arc<str>,
    pub index: usize,
    pub span: String,
    pub start: usize,
    pub len: usize,
    pub value: String,
}

impl Word {
    pub fn get(&self, layer: &str) -> Option<&str> {
        self.values.iter().find(|(l, _)| &**l == layer).map(|(_, v)| v.as_str())
    }
    pub fn all(&self, layer: &str) -> impl Iterator<Item = &str> {
        self.values.iter().filter(move |(l, _)| &**l == layer).map(|(_, v)| v.as_str())
    }
    /// The first value of the first layer present among `layers`.
    pub fn first_of(&self, layers: &[&str]) -> Option<&str> {
        layers.iter().find_map(|l| self.get(l))
    }
    pub fn is_main(&self) -> bool {
        self.stream == "main"
    }
    pub fn strongs(&self) -> Vec<&str> {
        self.all("strongs").collect()
    }
    pub fn morph(&self) -> Option<&str> {
        self.values.iter().find(|(l, _)| l.starts_with("morph.")).map(|(_, v)| v.as_str())
    }
}

/// One verse of one resource, in that resource's own numbering.
#[derive(Debug, Clone)]
pub struct VerseText {
    pub own_ref: String,
    /// The mapping covers only part of this verse (or only part of the row).
    pub partial: bool,
    pub words: Vec<Word>,
}

#[derive(Debug, Clone)]
pub enum Cell {
    Text(Vec<VerseText>),
    /// The resource has the verse but no text for it (e.g. a verse the
    /// edition omits).
    Empty(Vec<String>),
    /// The resource has nothing for this reference (other testament, or no
    /// mapping). Shown as such; never filled from a neighbouring verse.
    Absent,
}

impl Cell {
    pub fn words(&self) -> impl Iterator<Item = &Word> {
        let v: &[VerseText] = match self {
            Cell::Text(v) => v,
            _ => &[],
        };
        v.iter().flat_map(|t| t.words.iter())
    }
}

#[derive(Debug, Clone)]
pub struct Row {
    pub verse: u32,
    pub nav_ref: String,
    /// One per library entry, in library order.
    pub cells: Vec<Cell>,
}

#[derive(Debug, Clone)]
pub struct Chapter {
    pub book: &'static Book,
    pub chapter: u32,
    pub rows: Vec<Row>,
}

impl Chapter {
    pub fn word(&self, key: WordKey) -> Option<&Word> {
        self.rows.iter().flat_map(|r| r.cells.get(key.entry)).flat_map(|c| c.words()).find(|w| w.key == key)
    }

    /// The phrase a word belongs to, in reading order: the word and its
    /// neighbours in the same verse that render the same original word(s),
    /// so that tapping "My" in "My anointed one" (one Hebrew word) selects all
    /// three. Neighbours belong if they are aligned to exactly the same words,
    /// or, in a resource with no alignment, carry exactly the same Strong's
    /// numbers. Punctuation between two words ends the phrase, so repeated
    /// words ("holy, holy, holy") stay apart. An untagged word is alone.
    pub fn phrase(&self, key: WordKey) -> Vec<WordKey> {
        #[derive(PartialEq)]
        enum Tag {
            Links(Vec<WordKey>),
            Strongs(Vec<String>),
        }
        let tag = |w: &Word| {
            if !w.links.is_empty() {
                let mut l = w.links.clone();
                l.sort();
                Some(Tag::Links(l))
            } else {
                let mut s: Vec<String> = w.strongs().into_iter().map(str::to_string).collect();
                s.sort();
                (!s.is_empty()).then_some(Tag::Strongs(s))
            }
        };
        // the words of the verse (row and resource) holding the word
        let Some(verse) = self.rows.iter().filter_map(|r| r.cells.get(key.entry)).map(|c| c.words().collect::<Vec<&Word>>()).find(|ws| ws.iter().any(|w| w.key == key)) else {
            return vec![key];
        };
        // in the word's own stream (a qere stays apart from the main text)
        let stream = verse.iter().find(|w| w.key == key).map(|w| w.stream.clone()).unwrap_or_default();
        let words: Vec<&Word> = verse.into_iter().filter(|w| w.stream == stream).collect();
        let Some(i) = words.iter().position(|w| w.key == key) else { return vec![key] };
        let Some(t) = tag(words[i]) else { return vec![key] };
        let joined = |a: &Word| a.after.chars().all(char::is_whitespace);
        let mut first = i;
        while first > 0 && joined(words[first - 1]) && tag(words[first - 1]).as_ref() == Some(&t) {
            first -= 1;
        }
        let mut last = i;
        while last + 1 < words.len() && joined(words[last]) && tag(words[last + 1]).as_ref() == Some(&t) {
            last += 1;
        }
        words[first..=last].iter().map(|w| w.key).collect()
    }

    /// A phrase's words as text ("My anointed one").
    pub fn phrase_text(&self, key: WordKey) -> String {
        let keys = self.phrase(key);
        keys.iter()
            .enumerate()
            .filter_map(|(n, k)| self.word(*k).map(|w| if n + 1 < keys.len() { format!("{}{}", w.text, w.after) } else { w.text.clone() }))
            .collect::<String>()
            .trim()
            .to_string()
    }

    /// Which entries have any text in this chapter.
    pub fn entries_with_text(&self) -> Vec<bool> {
        let n = self.rows.first().map_or(0, |r| r.cells.len());
        (0..n).map(|i| self.rows.iter().any(|r| matches!(r.cells[i], Cell::Text(_) | Cell::Empty(_)))).collect()
    }
}

/// Load the tokens and layer values of a token range in bulk.
pub(crate) fn load_words(entry_idx: usize, e: &Entry, first: i64, last: i64) -> Result<Vec<Word>> {
    let tokens = e.res.tokens(first, last)?;
    let conn = e.res.sql();
    let mut by_pos: HashMap<i64, Vec<(Arc<str>, String)>> = HashMap::new();
    let mut marks: HashMap<i64, Vec<NoteMark>> = HashMap::new();
    let cols: Vec<(Arc<str>, &str)> = e.layers.iter().filter_map(|l| l.col.as_deref().map(|c| (Arc::from(l.id.as_str()), c))).collect();
    if !cols.is_empty() {
        // column names were validated when the layers were read
        let sql = format!(
            "SELECT pos, {} FROM sheaf_token WHERE pos BETWEEN ?1 AND ?2",
            cols.iter().map(|(_, c)| *c).collect::<Vec<_>>().join(", ")
        );
        let mut st = conn.prepare_cached(&sql)?;
        let mut rows = st.query(params![first, last])?;
        while let Some(r) = rows.next()? {
            let pos: i64 = r.get(0)?;
            let v = by_pos.entry(pos).or_default();
            for (i, (id, _)) in cols.iter().enumerate() {
                if let Some(s) = r.get::<_, Option<String>>(i + 1)? {
                    v.push((id.clone(), s));
                }
            }
        }
    }
    // per layer, so the (lid, pos) primary key bounds each query
    for l in &e.layers {
        let id: Arc<str> = Arc::from(l.id.as_str());
        let table = match l.kind {
            LayerKind::TokenCol | LayerKind::TokenAttr => "sheaf_token_attr",
            LayerKind::TokenData => "sheaf_token_data",
            LayerKind::SpanAttr => {
                // spans that start up to the layer's longest span before `first`
                let reach = e.span_reach(l.lid)?;
                let mut st = conn.prepare_cached(
                    "SELECT first_pos, last_pos, value FROM sheaf_span_attr
                      WHERE lid = ?1 AND first_pos BETWEEN ?2 AND ?3 AND last_pos >= ?4",
                )?;
                let spans: Vec<(i64, i64, String)> = st
                    .query_map(params![l.lid, first.saturating_sub(reach), last, first], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                    .collect::<std::result::Result<_, _>>()?;
                for (f, la, v) in spans {
                    for p in f.max(first)..=la.min(last) {
                        by_pos.entry(p).or_default().push((id.clone(), v.clone()));
                    }
                }
                continue;
            }
        };
        if l.kind == LayerKind::TokenData && e.res.has_data_spans()? {
            // each mark goes with its value by the value's place among the token's
            let mut st = conn.prepare_cached(
                "SELECT s.pos, (SELECT count(*) FROM sheaf_token_data d2 WHERE d2.lid = s.lid AND d2.pos = s.pos AND d2.seq < s.seq),
                        l.id, s.start, s.len, s.value
                   FROM sheaf_data_span s JOIN sheaf_layer l ON l.lid = s.span_lid AND l.kind = 'span-attr'
                   JOIN sheaf_token_data d ON d.lid = s.lid AND d.pos = s.pos AND d.seq = s.seq
                  WHERE s.lid = ?1 AND s.pos BETWEEN ?2 AND ?3 AND s.start >= 0 AND s.len >= 1 AND s.start + s.len <= length(d.value)",
            )?;
            let mut rows = st.query(params![l.lid, first, last])?;
            while let Some(r) = rows.next()? {
                let m = NoteMark { layer: id.clone(), index: r.get::<_, i64>(1)? as usize, span: r.get(2)?, start: r.get::<_, i64>(3)? as usize, len: r.get::<_, i64>(4)? as usize, value: r.get(5)? };
                marks.entry(r.get(0)?).or_default().push(m);
            }
        }
        let mut st = conn.prepare_cached(&format!("SELECT pos, value FROM {table} WHERE lid = ?1 AND pos BETWEEN ?2 AND ?3 ORDER BY pos, seq"))?;
        let mut rows = st.query(params![l.lid, first, last])?;
        while let Some(r) = rows.next()? {
            by_pos.entry(r.get(0)?).or_default().push((id.clone(), r.get(1)?));
        }
    }
    Ok(tokens
        .into_iter()
        .map(|t| Word {
            key: WordKey { entry: entry_idx, pos: t.pos },
            values: by_pos.remove(&t.pos).unwrap_or_default(),
            tid: t.tid,
            stream: t.stream,
            text: t.text,
            after: t.after,
            links: Vec::new(),
            marks: marks.remove(&t.pos).unwrap_or_default(),
        })
        .collect())
}

fn cell_for(lib: &Library, i: usize, r: &VerseRef) -> Result<Cell> {
    let e = &lib.entries[i];
    let mapped = match e.res.map_ref(NAV_SCHEME, &e.versification, &r.osis()) {
        Ok(m) => m,
        Err(sheaf_core::Error::NoMapping { .. }) => return Ok(Cell::Absent),
        Err(err) => return Err(err.into()),
    };
    let mut texts = Vec::new();
    let mut empty = Vec::new();
    for m in mapped {
        let v = match e.res.verse_exact(&e.versification, &m.ref_) {
            Ok(v) => v,
            // an identity default only applies to verses the resource has
            Err(sheaf_core::Error::VerseNotFound { .. }) if m.kind == "identity" => continue,
            Err(err) => return Err(err.into()),
        };
        if v.tokens.is_empty() {
            empty.push(m.ref_);
            continue;
        }
        texts.push(VerseText { own_ref: m.ref_, partial: m.kind == "partial", words: load_words(i, e, v.first_pos, v.last_pos)? });
    }
    Ok(if !texts.is_empty() {
        Cell::Text(texts)
    } else if !empty.is_empty() {
        Cell::Empty(empty)
    } else {
        Cell::Absent
    })
}

/// Link aligned words within one row, both directions.
fn link_row(lib: &Library, row: &mut Row) {
    // tid → key for every word in the row, per entry
    let index: Vec<HashMap<String, WordKey>> =
        row.cells.iter().map(|c| c.words().map(|w| (w.tid.clone(), w.key)).collect()).collect();
    let mut pairs: Vec<(WordKey, WordKey)> = Vec::new();
    for (i, e) in lib.entries.iter().enumerate() {
        for (layer, target_id) in &e.aligns {
            let Some(t) = lib.entry_by_id(target_id) else { continue };
            let Cell::Text(texts) = &row.cells[i] else { continue };
            for vt in texts {
                for w in &vt.words {
                    for v in w.all(layer) {
                        if let Some(k) = index[t].get(&resolve_tid(v, &vt.own_ref)) {
                            pairs.push((w.key, *k));
                        }
                    }
                }
            }
        }
    }
    for (a, b) in pairs {
        for (from, to) in [(a, b), (b, a)] {
            if let Cell::Text(texts) = &mut row.cells[from.entry]
                && let Some(w) = texts.iter_mut().flat_map(|t| t.words.iter_mut()).find(|w| w.key == from)
                && !w.links.contains(&to)
            {
                w.links.push(to);
            }
        }
    }
}

impl Library {
    /// Assemble a chapter (navigation scheme) across all entries.
    pub fn chapter(&self, book: &'static Book, chapter: u32) -> Result<Chapter> {
        let verses = self.verses(book, chapter);
        if verses.is_empty() {
            return Err(Error::NotFound(format!("{} {chapter} is not in any resource in the library", book.name)));
        }
        let mut rows = Vec::with_capacity(verses.len());
        for v in verses {
            let r = VerseRef { book, chapter, verse: v };
            let cells = (0..self.entries.len()).map(|i| cell_for(self, i, &r)).collect::<Result<Vec<_>>>()?;
            let mut row = Row { verse: v, nav_ref: r.osis(), cells };
            link_row(self, &mut row);
            rows.push(row);
        }
        Ok(Chapter { book, chapter, rows })
    }
}

/// English (or other) words aligned to `w`, in reading order, as a gloss.
pub fn gloss_from_links(ch: &Chapter, w: &Word, lib: &Library) -> Option<String> {
    let mut keys: Vec<WordKey> = w.links.iter().copied().filter(|k| !lib.entries[k.entry].rtl && lib.entries[k.entry].language != lib.entries[w.key.entry].language).collect();
    if keys.is_empty() {
        return None;
    }
    // one target resource only: the first one linked
    let first = keys[0].entry;
    keys.retain(|k| k.entry == first);
    keys.sort();
    let words: Vec<String> = keys.iter().filter_map(|k| ch.word(*k)).map(|x| x.text.trim_matches(|c: char| !c.is_alphanumeric() && c != '\'' && c != '’').to_string()).collect();
    Some(words.join(" "))
}

/// Licenses that ask nothing of people who copy a few verses.
fn needs_attribution(spdx: &str) -> bool {
    !matches!(spdx, "CC0-1.0" | "PD" | "LicenseRef-PD" | "LicenseRef-public-domain" | "Unlicense")
}

impl Chapter {
    /// The plain text of one resource's verses `from..=to` (navigation
    /// numbering), with verse numbers when there is more than one verse.
    /// `None` if the resource has no text there.
    pub fn verses_text(&self, entry: usize, from: u32, to: u32) -> Option<String> {
        let (from, to) = (from.min(to), from.max(to));
        let rows: Vec<&Row> = self.rows.iter().filter(|r| (from..=to).contains(&r.verse)).collect();
        let numbered = rows.len() > 1;
        let mut parts = Vec::new();
        for r in rows {
            let Some(Cell::Text(texts)) = r.cells.get(entry) else { continue };
            let mut s = String::new();
            for vt in texts {
                for w in vt.words.iter().filter(|w| w.is_main()) {
                    s.push_str(&w.text);
                    s.push_str(&w.after);
                }
            }
            let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
            if !s.is_empty() {
                parts.push(if numbered { format!("{} {s}", r.verse) } else { s });
            }
        }
        (!parts.is_empty()).then(|| parts.join(" "))
    }

    /// Text to copy or share: for each resource in `entries` with text in
    /// verses `from..=to`, a heading ("John 3:16–17 (BSB)") and the text,
    /// then the attributions the licenses ask for.
    pub fn copy_text(&self, lib: &Library, from: u32, to: u32, entries: &[usize]) -> String {
        let label = crate::notes::Anchor::verses(self.book, self.chapter, from, to).label();
        let mut blocks = Vec::new();
        let mut credits = Vec::new();
        for &i in entries {
            let Some(text) = self.verses_text(i, from, to) else { continue };
            let e = &lib.entries[i];
            blocks.push(format!("{label} ({})\n{text}", e.abbrev));
            if needs_attribution(&e.license) {
                let who = e.attribution.clone().unwrap_or_else(|| e.title.clone());
                credits.push(format!("{}: {who} ({})", e.abbrev, e.license));
            }
        }
        let mut out = blocks.join("\n\n");
        if !credits.is_empty() {
            out.push_str("\n\n");
            out.push_str(&credits.join("\n"));
        }
        out
    }
}

#[cfg(test)]
mod phrase_tests {
    use super::*;

    fn word(pos: i64, text: &str, after: &str, strongs: &str) -> Word {
        Word {
            key: WordKey { entry: 0, pos },
            tid: String::new(),
            stream: "main".into(),
            text: text.into(),
            after: after.into(),
            values: if strongs.is_empty() { vec![] } else { vec![(Arc::from("strongs"), strongs.to_string())] },
            links: vec![],
            marks: vec![],
        }
    }

    #[test]
    fn strongs_phrases_and_punctuation() {
        // KJV-style tags, no alignment: "Holy, holy is mine anointed."
        let words = vec![
            word(1, "Holy", ", ", "H6918"),
            word(2, "holy", " ", "H6918"),
            word(3, "is", " ", ""),
            word(4, "mine", " ", "H4899"),
            word(5, "anointed", ".", "H4899"),
        ];
        let mut ch = Chapter { book: sheaf_refs::book("Ps").unwrap(), chapter: 1, rows: vec![] };
        ch.rows.push(Row { verse: 1, nav_ref: "Ps.1.1".into(), cells: vec![Cell::Text(vec![VerseText { own_ref: "Ps.1.1".into(), partial: false, words }])] });
        let k = |pos| WordKey { entry: 0, pos };
        assert_eq!(ch.phrase(k(4)), vec![k(4), k(5)], "the same Strong's number, side by side");
        assert_eq!(ch.phrase_text(k(5)), "mine anointed");
        assert_eq!(ch.phrase(k(1)), vec![k(1)], "a comma keeps repeated words apart");
        assert_eq!(ch.phrase(k(3)), vec![k(3)], "an untagged word is alone");
    }
}
