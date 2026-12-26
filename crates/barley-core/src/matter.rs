//! A Bible's text outside its chapters (SPEC.md §4.2): each book's
//! introduction (`<Book>.0.0`: its titles, introduction and outline), and
//! front and back matter (`<PART>.0.0`: a preface, a glossary).
//!
//! Both are given as runs of text, as commentaries' are, with the
//! introduction's USFM paragraph classes as titles (block `title`),
//! headings, paragraphs and indented lines, and the Bible's character styles as bold, italic and
//! small capitals.

use sheaf_refs::Book;

use crate::lexicon::Run;
use crate::library::Library;
use crate::passage::{Word, load_words};
use crate::{Error, Result};

/// A part of front or back matter (SPEC.md §4.2).
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    /// Its id: `FRT`, `INT`, `GLO`, …
    pub id: String,
    /// Its name, as the Bible gives it (`Preface`, `Glossary`), or else
    /// what the id stands for.
    pub name: String,
    /// Before the books (front matter) or after them.
    pub front: bool,
}

/// What a part's id stands for (USFM's names).
pub fn part_kind(id: &str) -> &'static str {
    match id {
        "FRT" => "Front matter",
        "INT" => "Introductions",
        "BAK" => "Back matter",
        "GLO" => "Glossary",
        "CNC" => "Concordance",
        "TDX" => "Topical index",
        "NDX" => "Index of names",
        _ => "Other matter",
    }
}

/// A Bible's character style (`usfm-char`, SPEC.md §6) as Barley shows it:
/// (bold, italic, small capitals).
pub fn char_style(marker: &str) -> (bool, bool, bool) {
    match marker {
        "bd" | "k" => (true, false, false),
        "bdit" => (true, true, false),
        "it" | "em" | "bk" | "tl" | "qs" | "qac" | "sls" | "rq" => (false, true, false),
        "nd" | "sc" => (false, false, true),
        _ => (false, false, false),
    }
}

/// Paragraph classes of introductions: how each is laid out.
fn class_block(class: &str) -> Option<&'static str> {
    let base = class.trim_end_matches(|c: char| c.is_ascii_digit());
    match base {
        "mt" | "mte" | "imt" | "imte" => Some("title"),
        "is" | "ms" | "s" | "periph" | "iot" => Some("heading"),
        "iq" | "q" => Some("verse"),
        _ => None,
    }
}

fn indented(class: &str) -> bool {
    let base = class.trim_end_matches(|c: char| c.is_ascii_digit());
    let level: u32 = class[base.len()..].parse().unwrap_or(1);
    matches!(base, "ili" | "io" | "ipi" | "imi" | "ipq" | "imq" | "iex") && (level > 1 || matches!(base, "ili" | "io" | "ipi" | "imi"))
}

/// A Bible's words as runs of text.
fn runs_of(words: &[Word]) -> Vec<Run> {
    let mut out = Vec::new();
    let mut block: Option<&'static str> = None;
    for w in words.iter().filter(|w| w.is_main()) {
        if let Some(h) = w.get("heading.before") {
            out.push(Run { text: h.to_string(), break_before: Some("par".into()), block: Some("heading".into()), ..Run::default() });
        }
        let class = w.get("paragraph.before");
        let mut r = Run::of(w);
        if let Some(c) = class {
            block = class_block(c);
            r.break_before = Some(if indented(c) { "indent" } else { "par" }.into());
        }
        r.block = block.map(str::to_string);
        for s in w.all("style") {
            let (b, i, sc) = char_style(s);
            r.bold |= b;
            r.italic |= i;
            r.small_caps |= sc;
        }
        r.footnotes.extend(w.all("crossref").map(str::to_string));
        out.push(r);
    }
    // a line of its own after a heading's last word
    for i in 1..out.len() {
        let heading = |r: &Run| matches!(r.block.as_deref(), Some("heading" | "title"));
        if heading(&out[i - 1]) && !heading(&out[i]) && out[i].break_before.is_none() {
            out[i].break_before = Some("par".into());
        }
    }
    out
}

impl Library {
    /// Whether Bible `entry` has an introduction to `book`.
    pub fn has_intro(&self, entry: usize, book: &Book) -> bool {
        self.entries.get(entry).is_some_and(|e| {
            e.res
                .sql()
                .query_row(
                    "SELECT count(*) FROM sheaf_verse WHERE scheme = ?1 AND ref = ?2 AND first_pos IS NOT NULL",
                    [&e.versification, &format!("{}.0.0", book.osis)],
                    |r| r.get::<_, i64>(0),
                )
                .is_ok_and(|n| n > 0)
        })
    }

    /// The introduction to `book` in Bible `entry`, if it has one.
    pub fn intro(&self, entry: usize, book: &Book) -> Result<Option<Vec<Run>>> {
        let e = self.entries.get(entry).ok_or_else(|| Error::NotFound(format!("Bible {entry}")))?;
        let Some(v) = e.res.intro(book.osis)? else { return Ok(None) };
        Ok(Some(runs_of(&load_words(entry, e, v.first_pos, v.last_pos)?)))
    }

    /// Bible `entry`'s front and back matter, in order.
    pub fn parts(&self, entry: usize) -> Result<Vec<Part>> {
        let e = self.entries.get(entry).ok_or_else(|| Error::NotFound(format!("Bible {entry}")))?;
        let first_book = e.res.sql().query_row(
            "SELECT min(first_pos) FROM sheaf_verse WHERE scheme = ?1 AND chapter > 0",
            [&e.versification],
            |r| r.get::<_, Option<i64>>(0),
        )?;
        let mut out = Vec::new();
        for (id, v) in e.res.parts()? {
            let words = load_words(entry, e, v.first_pos, v.first_pos)?;
            let named = words.first().and_then(|w| w.first_of(&["book.name.short", "book.name.long", "book.name.header"]).map(str::to_string));
            let name = named.filter(|n| !n.trim().is_empty()).unwrap_or_else(|| part_kind(&id).to_string());
            out.push(Part { front: first_book.is_none_or(|f| v.first_pos < f), name: name.trim().to_string(), id });
        }
        Ok(out)
    }

    /// The text of part `id` of Bible `entry`.
    pub fn part_text(&self, entry: usize, id: &str) -> Result<Vec<Run>> {
        let e = self.entries.get(entry).ok_or_else(|| Error::NotFound(format!("Bible {entry}")))?;
        let (_, v) = e.res.parts()?.into_iter().find(|(p, _)| p == id).ok_or_else(|| Error::NotFound(format!("{} has no part {id}", e.abbrev)))?;
        Ok(runs_of(&load_words(entry, e, v.first_pos, v.last_pos)?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn styles_and_classes() {
        assert_eq!(char_style("nd"), (false, false, true));
        assert_eq!(char_style("bd"), (true, false, false));
        assert_eq!(char_style("w"), (false, false, false));
        assert_eq!(class_block("mt1"), Some("title"));
        assert_eq!(class_block("is1"), Some("heading"));
        assert_eq!(class_block("ip"), None);
        assert!(indented("ili") && indented("io2") && !indented("ip") && !indented("iq1"));
    }
}
