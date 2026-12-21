//! Dictionary entries by headword (SPEC.md §13). A headword matches only as a
//! whole, by its search form: "Aaron" never answers for "Aaronites".

use std::collections::HashMap;

use rusqlite::params;
use sheaf_core::text::search_norm;

use crate::Result;
use crate::lexicon::Run;
use crate::library::{Entry, Library};

/// Search form → (headword as printed, first, last) of each entry.
pub(crate) type Headwords = HashMap<String, Vec<(String, i64, i64)>>;

#[derive(Debug, Clone, PartialEq)]
pub struct DictHit {
    /// Index into [`Library::dictionaries`].
    pub dictionary: usize,
    pub title: String,
    pub attribution: Option<String>,
    pub headword: String,
    first: i64,
    last: i64,
}

impl Entry {
    fn headwords(&self) -> Result<&Headwords> {
        if let Some(h) = self.headwords.get() {
            return Ok(h);
        }
        let mut out = Headwords::new();
        if let Some(l) = self.layer("headword") {
            let mut st = self.res.sql().prepare("SELECT value, first_pos, last_pos FROM sheaf_span_attr WHERE lid = ?1 ORDER BY first_pos")?;
            for r in st.query_map(params![l.lid], |r| Ok((r.get::<_, String>(0)?, r.get(1)?, r.get(2)?)))? {
                let (w, f, la) = r?;
                out.entry(search_norm(&w)).or_default().push((w, f, la));
            }
        }
        Ok(self.headwords.get_or_init(|| out))
    }
}

impl Library {
    /// Every entry whose whole headword is `word`, in all dictionaries.
    pub fn look_up(&self, word: &str) -> Result<Vec<DictHit>> {
        let norm = search_norm(word);
        let mut out = Vec::new();
        if norm.is_empty() {
            return Ok(out);
        }
        for i in 0..self.dictionaries.len() {
            out.extend(self.with_headword(i, &norm)?);
        }
        Ok(out)
    }

    /// For a word in running text: also without a possessive `'s`.
    pub fn look_up_in_text(&self, word: &str) -> Result<Vec<DictHit>> {
        let hits = self.look_up(word)?;
        match word.strip_suffix("'s").or_else(|| word.strip_suffix("’s")) {
            Some(base) if hits.is_empty() => self.look_up(base),
            _ => Ok(hits),
        }
    }

    /// What a link inside a dictionary leads to: all entries of that dictionary
    /// with the headword.
    pub fn follow(&self, dictionary: usize, key: &str) -> Result<Vec<DictHit>> {
        self.with_headword(dictionary, &search_norm(key))
    }

    fn with_headword(&self, i: usize, norm: &str) -> Result<Vec<DictHit>> {
        let Some(e) = self.dictionaries.get(i) else { return Ok(vec![]) };
        Ok(e.headwords()?.get(norm).into_iter().flatten().map(|(w, f, l)| hit(i, e, w, *f, *l)).collect())
    }

    pub(crate) fn dictionary_entry(&self, i: usize, key: &str) -> Result<Option<DictHit>> {
        let Some(e) = self.dictionaries.get(i) else { return Ok(None) };
        let Some((first, last)) = e.unit(key)? else { return Ok(None) };
        let word = e.headwords()?.values().flatten().find(|h| h.1 == first).map_or(key, |h| h.0.as_str());
        Ok(Some(hit(i, e, word, first, last)))
    }

    /// Every entry of a dictionary, in its own order (for stepping through
    /// it).
    pub fn dictionary_entries(&self, i: usize) -> Result<Vec<DictHit>> {
        let Some(e) = self.dictionaries.get(i) else { return Ok(vec![]) };
        let mut out: Vec<DictHit> = e.headwords()?.values().flatten().map(|(w, f, l)| hit(i, e, w, *f, *l)).collect();
        out.sort_by_key(|h| h.first);
        out.dedup_by_key(|h| h.first);
        Ok(out)
    }

    /// Entries of a dictionary whose headword starts with `prefix` (as
    /// searched: case and accents aside), whole matches first, at most
    /// `limit`.
    pub fn dictionary_find(&self, i: usize, prefix: &str, limit: usize) -> Result<Vec<DictHit>> {
        let norm = search_norm(prefix);
        let Some(e) = self.dictionaries.get(i) else { return Ok(vec![]) };
        if norm.is_empty() {
            return Ok(vec![]);
        }
        let norm = norm.as_str();
        let mut found: Vec<(bool, &String, DictHit)> = e
            .headwords()?
            .iter()
            .filter(|(k, _)| k.starts_with(norm))
            .flat_map(|(k, v)| v.iter().map(move |(w, f, l)| (k.as_str() != norm, k, hit(i, e, w, *f, *l))))
            .collect();
        found.sort_by(|a, b| (a.0, a.1, a.2.first).cmp(&(b.0, b.1, b.2.first)));
        Ok(found.into_iter().take(limit).map(|x| x.2).collect())
    }

    pub fn dictionary_text(&self, h: &DictHit) -> Result<Vec<Run>> {
        let Some(e) = self.dictionaries.get(h.dictionary) else { return Ok(vec![]) };
        self.prose(e, h.first, h.last)
    }
}

fn hit(dictionary: usize, e: &Entry, word: &str, first: i64, last: i64) -> DictHit {
    DictHit { dictionary, title: e.title.clone(), attribution: e.attribution.clone(), headword: word.to_string(), first, last }
}
