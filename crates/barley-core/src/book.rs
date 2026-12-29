//! Books (SPEC.md §14): sections read in order and found through the
//! contents, whose keys (`1`, `2.1`) give both order and nesting.

use std::collections::HashMap;

use rusqlite::params;

use crate::lexicon::Run;
use crate::passage::NoteMark;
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

/// A numbered part of a confession or catechism (SPEC.md §14.1), found by
/// its citation (`WCF 1.6`, `HC 21`).
#[derive(Debug, Clone, PartialEq)]
pub struct ArticleHit {
    /// Index into [`Library::books`].
    pub book: usize,
    /// The section that holds it, and its first run there.
    pub key: String,
    pub run: usize,
    /// The citation as Barley shows it: `WCF 1.6`.
    pub label: String,
}

/// What a typed citation names.
#[derive(Debug, Clone, PartialEq)]
pub enum ArticleLookup {
    /// It doesn't begin with the abbreviation of a book that numbers its parts.
    NotABook,
    Found(ArticleHit),
    /// The book is there but has no such part: what to say.
    Missing(String),
}

/// A citation's number as compared: no case or spaces, no full stops but
/// those between numbers (`1.6` is not `16`), and no leading `Q` (`Q. 21`
/// is `21`).
fn article_form(s: &str) -> String {
    let c: Vec<char> = s.chars().filter(|c| !c.is_whitespace()).flat_map(char::to_lowercase).collect();
    let f: String = c
        .iter()
        .enumerate()
        .filter(|(i, ch)| **ch != '.' || (*i > 0 && c[i - 1].is_ascii_digit() && c.get(i + 1).is_some_and(char::is_ascii_digit)))
        .map(|(_, ch)| *ch)
        .collect();
    match f.strip_prefix('q') {
        Some(rest) if rest.starts_with(|c: char| c.is_ascii_digit()) => rest.to_string(),
        _ => f,
    }
}

/// A piece of note text: plain or styled, or a Bible reference that opens
/// there.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NotePart {
    pub text: String,
    pub place: Option<Place>,
    pub bold: bool,
    pub italic: bool,
    pub small_caps: bool,
    /// Its other styles: any of [`crate::MARKS`].
    pub marks: Vec<String>,
    /// Its language where the note says (ISO 639-3, SPEC.md §12.3).
    pub lang: Option<String>,
}

impl NotePart {
    /// Drawn the same way, leading to the same place.
    fn looks_like(&self, o: &NotePart) -> bool {
        (self.place, self.bold, self.italic, self.small_caps, &self.marks, &self.lang) == (o.place, o.bold, o.italic, o.small_caps, &o.marks, &o.lang)
    }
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

    /// Is this book read by the calendar (a devotional, SPEC.md §14)?
    pub fn is_devotional(&self, i: usize) -> bool {
        self.books.get(i).is_some_and(|e| e.has_layer("day"))
    }

    /// The sections of every devotional for a day (`month`, `day`), in
    /// library order and then the book's order, with each one's part of the
    /// day if the book names it. In a year without 29 February, the 28th
    /// also has the 29th's.
    pub fn devotionals_on(&self, year: i64, month: u32, day: u32) -> Result<Vec<(BookSection, Option<String>)>> {
        let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
        let mut days = vec![format!("--{month:02}-{day:02}")];
        if !leap && (month, day) == (2, 28) {
            days.push("--02-29".into());
        }
        let mut out = Vec::new();
        for (i, e) in self.books.iter().enumerate() {
            let Some(l) = e.layer("day") else { continue };
            let mut starts: Vec<i64> = Vec::new();
            let mut st = e.res.sql().prepare_cached("SELECT first_pos FROM sheaf_span_attr WHERE lid = ?1 AND value = ?2")?;
            for d in &days {
                for r in st.query_map(params![l.lid, d], |r| r.get::<_, i64>(0))? {
                    starts.push(r?);
                }
            }
            if starts.is_empty() {
                continue;
            }
            let mut parts: HashMap<i64, String> = HashMap::new();
            if let Some(p) = e.layer("day.part") {
                let mut st = e.res.sql().prepare_cached("SELECT first_pos, value FROM sheaf_span_attr WHERE lid = ?1")?;
                for r in st.query_map(params![p.lid], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
                    let (f, v) = r?;
                    parts.insert(f, v);
                }
            }
            for s in self.book_contents(i)? {
                if starts.contains(&s.first) {
                    let part = parts.get(&s.first).cloned();
                    out.push((s, part));
                }
            }
        }
        Ok(out)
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

    /// A typed citation of a numbered part: a book's abbreviation, then the
    /// number its `article` layer holds (`WCF 1.6`, `HC 21`, `HC LD 7`, `LC
    /// Q. 21`). Only an exact match is found, never the nearest part.
    pub fn find_article(&self, input: &str) -> Result<ArticleLookup> {
        let input = input.trim();
        let mut best: Option<(usize, &str)> = None;
        for (i, e) in self.books.iter().enumerate() {
            let Some(rest) = input.get(e.abbrev.len()..) else { continue };
            if e.abbrev.is_empty() || !input[..e.abbrev.len()].eq_ignore_ascii_case(&e.abbrev) || !rest.starts_with(char::is_whitespace) || !e.has_layer("article") {
                continue;
            }
            if best.is_none_or(|(b, _)| self.books[b].abbrev.len() < e.abbrev.len()) {
                best = Some((i, rest.trim()));
            }
        }
        let Some((bi, rest)) = best else { return Ok(ArticleLookup::NotABook) };
        let e = &self.books[bi];
        // a citation has a number: `HC comfort` is a search
        let want = article_form(rest);
        if !want.chars().any(|c| c.is_ascii_digit()) {
            return Ok(ArticleLookup::NotABook);
        }
        let l = e.layer("article").expect("checked");
        let mut st = e.res.sql().prepare_cached("SELECT first_pos, value FROM sheaf_span_attr WHERE lid = ?1 ORDER BY first_pos")?;
        let mut at = None;
        for r in st.query_map(params![l.lid], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
            let (f, v) = r?;
            if article_form(&v) == want {
                at = Some((f, v));
                break;
            }
        }
        let Some((pos, value)) = at else {
            return Ok(ArticleLookup::Missing(format!("{} has no part numbered {rest}.", e.title)));
        };
        let Some(s) = self.book_contents(bi)?.into_iter().find(|s| s.first <= pos && pos <= s.last) else {
            return Ok(ArticleLookup::Missing(format!("{} {rest} is outside the book's sections.", e.abbrev)));
        };
        Ok(ArticleLookup::Found(ArticleHit { book: bi, run: (pos - s.first) as usize, key: s.key, label: format!("{} {value}", e.abbrev) }))
    }

    /// Note text with its marks (SPEC.md §12.3: styles, languages and
    /// references) and the Bible references written in it made into links
    /// (`Romans 10:17`, `Rom. x. 17`), where the library has the verse. A
    /// reference the note marks wins over one found in its words.
    pub fn note_parts(&self, text: &str, marks: &[NoteMark]) -> Vec<NotePart> {
        // character offsets, as marks count them, to byte offsets
        let bytes: Vec<usize> = text.char_indices().map(|(b, _)| b).chain(std::iter::once(text.len())).collect();
        let chars = bytes.len() - 1;
        let char_at = |b: usize| bytes.partition_point(|&x| x < b);
        let marks: Vec<&NoteMark> = marks.iter().filter(|m| m.len > 0 && m.start + m.len <= chars).collect();
        // links: (start, end, place, which), marked ones first
        let mut links: Vec<(usize, usize, Option<Place>, usize)> = Vec::new();
        for (i, m) in marks.iter().enumerate().filter(|(_, m)| m.span == "ref") {
            links.push((m.start, m.start + m.len, self.resolve_ref(&m.value), i));
        }
        for (i, f) in sheaf_refs::prose::find(text).into_iter().enumerate() {
            let (a, b) = (char_at(f.start), char_at(f.end));
            if links.iter().any(|l| l.0 < b && a < l.1) {
                continue;
            }
            if let Some(place) = self.resolve_ref(&format!("{}:{}", crate::NAV_SCHEME, f.osis)) {
                links.push((a, b, Some(place), marks.len() + i));
            }
        }
        let mut cuts: Vec<usize> = vec![0, chars];
        for m in &marks {
            cuts.extend([m.start, m.start + m.len]);
        }
        for l in &links {
            cuts.extend([l.0, l.1]);
        }
        cuts.sort_unstable();
        cuts.dedup();
        let mut out: Vec<NotePart> = Vec::new();
        let mut last_link = None;
        for w in cuts.windows(2) {
            let (a, b) = (w[0], w[1]);
            let mut part = NotePart { text: text[bytes[a]..bytes[b]].to_string(), ..NotePart::default() };
            for m in marks.iter().filter(|m| m.start <= a && b <= m.start + m.len) {
                match (m.span.as_str(), m.value.as_str()) {
                    ("style", "b") => part.bold = true,
                    ("style", "i") => part.italic = true,
                    ("style", "sc") => part.small_caps = true,
                    ("style", v) if crate::MARKS.contains(&v) && !part.marks.iter().any(|x| x == v) => part.marks.push(v.to_string()),
                    ("lang", v) => part.lang = Some(v.to_string()),
                    _ => {}
                }
            }
            let link = links.iter().find(|l| l.0 <= a && b <= l.1);
            part.place = link.and_then(|l| l.2);
            let which = link.map(|l| l.3);
            // one piece for runs alike, a link kept apart from its neighbours
            match out.last_mut() {
                Some(prev) if which == last_link && prev.looks_like(&part) => prev.text.push_str(&part.text),
                _ => out.push(part),
            }
            last_link = which;
        }
        out.retain(|p| !p.text.is_empty());
        out
    }
}
