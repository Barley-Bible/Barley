//! Books (SPEC.md §14): sections read in order and found through the
//! contents, whose keys (`1`, `2.1`) give both order and nesting.

use std::collections::HashMap;

use rusqlite::params;

use crate::lexicon::Run;
use crate::library::{Entry, Library};
use crate::{Place, Result};

/// A section of a book.
#[derive(Debug, Clone, PartialEq)]
pub struct BookSection {
    /// Index into [`Library::books`].
    pub book: usize,
    pub key: String,
    pub title: String,
    /// 0 at the top of the contents.
    pub depth: usize,
    first: i64,
    last: i64,
}

/// A section of a book found by search.
#[derive(Debug, Clone, PartialEq)]
pub struct BookHit {
    /// The book's title.
    pub title: String,
    pub section: BookSection,
    pub attribution: Option<String>,
}

/// A piece of note text: plain, or a Bible reference that opens there.
#[derive(Debug, Clone, PartialEq)]
pub struct NotePart {
    pub text: String,
    pub place: Option<Place>,
}

impl Entry {
    fn contents(&self) -> Result<&[(String, String, i64, i64)]> {
        if let Some(c) = self.contents.get() {
            return Ok(c);
        }
        let mut titles: HashMap<i64, String> = HashMap::new();
        if let Some(l) = self.layer("title") {
            let mut st = self.res.sql().prepare("SELECT first_pos, value FROM sheaf_span_attr WHERE lid = ?1")?;
            for r in st.query_map(params![l.lid], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
                let (f, v) = r?;
                titles.entry(f).or_insert(v);
            }
        }
        let mut st = self.res.sql().prepare("SELECT ref, first_pos, last_pos FROM sheaf_verse WHERE scheme = ?1 AND first_pos IS NOT NULL ORDER BY verse")?;
        let mut out = Vec::new();
        for r in st.query_map(params![self.versification], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?)))? {
            let (key, f, l) = r?;
            let title = titles.get(&f).cloned().unwrap_or_else(|| key.clone());
            out.push((key, title, f, l));
        }
        Ok(self.contents.get_or_init(|| out))
    }
}

impl Library {
    /// A book's sections in reading order (its contents).
    pub fn book_contents(&self, i: usize) -> Result<Vec<BookSection>> {
        let Some(e) = self.books.get(i) else { return Ok(vec![]) };
        Ok(e.contents()?
            .iter()
            .map(|(key, title, f, l)| BookSection { book: i, key: key.clone(), title: title.clone(), depth: key.matches('.').count(), first: *f, last: *l })
            .collect())
    }

    /// The section with this key.
    pub fn book_section(&self, i: usize, key: &str) -> Result<Option<BookSection>> {
        Ok(self.book_contents(i)?.into_iter().find(|s| s.key == key))
    }

    /// The section before (`by` = -1) or after (1) this one, in reading order.
    pub fn book_step(&self, s: &BookSection, by: i64) -> Result<Option<BookSection>> {
        let all = self.book_contents(s.book)?;
        let Some(at) = all.iter().position(|x| x.key == s.key) else { return Ok(None) };
        let to = at as i64 + by;
        Ok(usize::try_from(to).ok().and_then(|t| all.get(t)).cloned())
    }

    /// A section's text. A run linking to another section of the book has
    /// its key in `entry`; one citing the Bible, its place.
    pub fn book_text(&self, s: &BookSection) -> Result<Vec<Run>> {
        let Some(e) = self.books.get(s.book) else { return Ok(vec![]) };
        self.prose(e, s.first, s.last)
    }

    /// Note text with the Bible references written in it made into links
    /// (`Romans 10:17`, `Rom. x. 17`), where the library has the verse.
    pub fn note_parts(&self, text: &str) -> Vec<NotePart> {
        let mut out = Vec::new();
        let mut from = 0;
        for f in sheaf_refs::prose::find(text) {
            let Some(place) = self.resolve_ref(&format!("{}:{}", crate::NAV_SCHEME, f.osis)) else { continue };
            if f.start > from {
                out.push(NotePart { text: text[from..f.start].to_string(), place: None });
            }
            out.push(NotePart { text: text[f.start..f.end].to_string(), place: Some(place) });
            from = f.end;
        }
        if from < text.len() {
            out.push(NotePart { text: text[from..].to_string(), place: None });
        }
        out
    }
}
