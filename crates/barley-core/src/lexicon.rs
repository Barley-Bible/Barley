//! Lexicon entries for a word (SPEC.md §11).

use std::collections::BTreeSet;

use rusqlite::{OptionalExtension, params};

use crate::library::{Entry, Library};
use crate::passage::{NoteMark, Word, load_words};
use crate::{Place, Result, split_ref};

/// One run of definition text with its formatting.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Run {
    pub text: String,
    /// Space (or nothing) after this run.
    pub after: String,
    pub bold: bool,
    pub italic: bool,
    /// `line` or `indent` when a new line starts before this run.
    pub break_before: Option<String>,
    /// The cross-reference this run belongs to, as written (`scheme:OSIS`).
    pub reference: Option<String>,
    /// Where it opens in the reader, if the library can map it.
    pub place: Option<Place>,
    pub small_caps: bool,
    /// `heading`, `passage` or `verse` in a commentary (SPEC.md §12).
    pub block: Option<String>,
    pub footnotes: Vec<String>,
    /// Marks in each of `footnotes` (SPEC.md §12.3), by the same index;
    /// shorter when the last notes have none.
    pub note_marks: Vec<Vec<NoteMark>>,
    /// The dictionary entry this links to, in the same dictionary (its key).
    pub entry: Option<String>,
    /// The picture this run is the caption of (SPEC.md §15): shown before
    /// the first run that names it. See [`crate::library::Entry::picture`].
    pub figure: Option<String>,
    /// The table this run is in (SPEC.md §12.1), told apart from its
    /// neighbours by this value.
    pub table: Option<String>,
    /// Set on the first run of a table's cell.
    pub cell: Option<CellStart>,
    /// In a header cell.
    pub cell_head: bool,
    /// Printed pages that begin at this run, by their labels (SPEC.md §12.2).
    pub pages: Vec<String>,
    /// Its other styles, each drawn by a class of its own: any of [`MARKS`].
    pub marks: Vec<String>,
}

/// Styles beside bold, italic and small capitals (SPEC.md §6 and §12):
/// underline, superscript, subscript, line-through and a line over.
pub const MARKS: [&str; 5] = ["u", "sup", "sub", "strike", "overline"];

/// Where a table cell begins (SPEC.md §12.1).
#[derive(Debug, Clone, PartialEq)]
pub struct CellStart {
    /// It begins a row.
    pub row: bool,
    /// Empty cells before it in its row.
    pub empty_before: u32,
    /// Columns and rows it spans.
    pub cols: u32,
    pub rows: u32,
}

impl CellStart {
    /// From a token's `break.before` values and its `cell.span`; None when
    /// it begins no cell.
    pub fn of(breaks: &[&str], span: Option<&str>) -> Option<CellStart> {
        let row = breaks.first() == Some(&"row");
        let cells = breaks.iter().filter(|b| **b == "cell").count() as u32;
        if !row && cells == 0 {
            return None;
        }
        let n = |s: &str| s.trim().parse::<u32>().ok().filter(|n| (1..=1000).contains(n)).unwrap_or(1);
        let (cols, rows) = match span.map(|s| s.split_once('x').unwrap_or((s, "1"))) {
            Some((c, r)) => (n(c), n(r)),
            None => (1, 1),
        };
        Some(CellStart { row, empty_before: if row { cells } else { cells - 1 }, cols, rows })
    }
}

impl Run {
    /// A run without its link resolved.
    pub(crate) fn of(w: &Word) -> Run {
        Run {
            text: w.text.clone(),
            after: w.after.clone(),
            bold: w.all("style").any(|s| s == "b"),
            italic: w.all("style").any(|s| s == "i"),
            small_caps: w.all("style").any(|s| s == "sc"),
            // a cell's start breaks the line too, for code that only knows lines
            break_before: w.get("break.before").map(|b| if matches!(b, "row" | "cell") { "par" } else { b }.to_string()),
            reference: w.get("ref").map(str::to_string),
            place: None,
            block: w.get("block").map(str::to_string),
            footnotes: w.all("footnote").map(str::to_string).collect(),
            note_marks: note_marks(w, "footnote"),
            entry: None,
            figure: w.get(sheaf_core::media::FIGURE_LAYER).map(str::to_string),
            table: w.get("table").map(str::to_string),
            cell: CellStart::of(&w.all("break.before").collect::<Vec<_>>(), w.get("cell.span")),
            cell_head: w.get("cell.head") == Some("1"),
            pages: w.all("page.before").map(str::to_string).collect(),
            marks: w.all("style").filter(|s| MARKS.contains(s)).map(str::to_string).collect(),
        }
    }
}

/// The marks of each of a word's values of `layer`, by the values' order.
fn note_marks(w: &Word, layer: &str) -> Vec<Vec<NoteMark>> {
    let mut out: Vec<Vec<NoteMark>> = Vec::new();
    for m in w.marks.iter().filter(|m| &*m.layer == layer) {
        if out.len() <= m.index {
            out.resize(m.index + 1, Vec::new());
        }
        out[m.index].push(m.clone());
    }
    out
}

impl Run {
    /// Its `i`-th footnote's marks (none for a plain note).
    pub fn note_marks(&self, i: usize) -> &[NoteMark] {
        self.note_marks.get(i).map_or(&[], Vec::as_slice)
    }
}

#[derive(Debug, Clone)]
pub struct LexEntry {
    /// The lexicon's abbreviation (TBESG, TBESH).
    pub lexicon: String,
    pub key: String,
    pub lemma: Option<String>,
    pub translit: Option<String>,
    pub gloss: Option<String>,
    pub morph: Option<String>,
    pub runs: Vec<Run>,
    pub attribution: Option<String>,
    /// Other senses or people that share this definition: (key, gloss).
    pub also: Vec<(String, String)>,
}

/// Normalise a Strong's value: `G0746` → `G746`; OSHB lemma `b/1254 a` →
/// `H1254a`; others unchanged apart from padding.
fn unpad(s: &str) -> String {
    let s = s.trim();
    let mut chars = s.chars();
    let Some(p) = chars.next() else { return String::new() };
    let rest = chars.as_str();
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        return s.to_string();
    }
    let n = digits.trim_start_matches('0');
    format!("{p}{}{}", if n.is_empty() { "0" } else { n }, &rest[digits.len()..])
}

fn oshb_lemma(v: &str) -> Option<String> {
    let last = v.rsplit('/').next()?.trim();
    let (num, letter) = last.split_once(' ').unwrap_or((last, ""));
    if num.is_empty() || !num.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    Some(format!("H{}{}", num.trim_start_matches('0'), letter.trim()))
}

/// The lookup keys a word offers, most specific first.
pub fn word_keys(values: &[(String, String)]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut push = |k: String| {
        if !k.is_empty() && !out.contains(&k) {
            out.push(k);
        }
    };
    for (l, v) in values {
        if l == "strongs.step" {
            push(unpad(v));
        }
    }
    for (l, v) in values {
        if l == "lemma.oshb"
            && let Some(k) = oshb_lemma(v)
        {
            push(k);
        }
    }
    for (l, v) in values {
        if l == "strongs" {
            push(unpad(v));
        }
    }
    out
}

impl Library {
    /// Resolve a `scheme:OSIS` reference to a place in the reader, through
    /// a Bible that declares that scheme. `None` if none can: the text is
    /// then shown without a link, never sent to a guessed verse.
    pub fn resolve_ref(&self, value: &str) -> Option<Place> {
        let (scheme, osis) = value.split_once(':')?;
        let start = osis.split('-').next()?;
        // a whole chapter opens at its top, found through its first verse
        let whole_chapter = start.matches('.').count() == 1;
        let first_verse = format!("{start}.1");
        let start = if whole_chapter { first_verse.as_str() } else { start };
        for e in &self.entries {
            let own: Vec<String> = if e.versification == scheme {
                vec![start.to_string()]
            } else {
                match e.res.map_ref(scheme, &e.versification, start) {
                    Ok(m) => m.into_iter().map(|m| m.ref_).collect(),
                    Err(_) => continue,
                }
            };
            for r in own {
                if let Some(nav) = e.to_nav(&r)
                    && let Some((book, chapter, verse)) = split_ref(&nav)
                    && !self.verses(book, chapter).is_empty()
                {
                    return Some(Place { book, chapter, verse: (!whole_chapter).then_some(verse) });
                }
            }
        }
        None
    }

    /// Lexicon entries for a word's Strong's values, in the order of
    /// SPEC.md §11: entry key, then extended number, then plain number.
    /// All matches are returned (one number can cover several senses or
    /// people); none is guessed.
    pub fn lexicon_entries(&self, values: &[(String, String)]) -> Result<Vec<LexEntry>> {
        let keys = word_keys(values);
        let mut out = Vec::new();
        for lx in &self.lexicons {
            let mut found: BTreeSet<(i64, i64, String)> = BTreeSet::new();
            for k in &keys {
                // a Hebrew key never matches a Greek lexicon and vice versa
                if !matches!((k.chars().next(), lx.res.meta("lexicon.language")?.as_deref()), (Some('H'), Some("hbo")) | (Some('G'), Some("grc"))) {
                    continue;
                }
                if let Some(r) = lx
                    .res
                    .sql()
                    .prepare_cached("SELECT first_pos, last_pos, ref FROM sheaf_verse WHERE scheme = ?1 AND ref = ?2 AND first_pos IS NOT NULL")?
                    .query_row(params![lx.versification, k], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                    .optional()?
                {
                    found.insert(r);
                    break;
                }
                let plain = k.trim_end_matches(|c: char| c.is_ascii_alphabetic());
                for (layer, v) in [("strongs.extended", k.as_str()), ("strongs", plain)] {
                    let hits = spans_with(lx, layer, v)?;
                    if !hits.is_empty() {
                        found.extend(hits);
                        break;
                    }
                }
                if !found.is_empty() {
                    break;
                }
            }
            for (f, l, key) in found {
                let e = self.load_entry(lx, f, l, key)?;
                // senses sharing one definition are shown once, the others listed
                match out.iter_mut().find(|x: &&mut LexEntry| x.lexicon == e.lexicon && x.runs == e.runs) {
                    Some(first) => first.also.push((e.key, e.gloss.unwrap_or_default())),
                    None => out.push(e),
                }
            }
        }
        Ok(out)
    }

    fn load_entry(&self, lx: &Entry, first: i64, last: i64, key: String) -> Result<LexEntry> {
        let words = load_words(usize::MAX, lx, first, last)?;
        let field = |l: &str| words.first().and_then(|w| w.get(l)).map(str::to_string);
        let runs = words
            .iter()
            .map(|w| {
                let mut r = Run::of(w);
                r.place = r.reference.as_deref().and_then(|x| self.resolve_ref(x));
                r
            })
            .collect();
        Ok(LexEntry {
            lexicon: lx.abbrev.clone(),
            key,
            lemma: field("lemma"),
            translit: field("translit"),
            gloss: field("gloss"),
            morph: field("morph"),
            runs,
            attribution: lx.attribution.clone(),
            also: vec![],
        })
    }
}

/// Entries (first, last, key) whose span layer has this value.
fn spans_with(lx: &Entry, layer: &str, value: &str) -> Result<Vec<(i64, i64, String)>> {
    let Some(l) = lx.layer(layer) else { return Ok(vec![]) };
    let mut st = lx.res.sql().prepare_cached(
        "SELECT v.first_pos, v.last_pos, v.ref FROM sheaf_span_attr s
           JOIN sheaf_verse v ON v.first_pos = s.first_pos AND v.scheme = ?3
          WHERE s.lid = ?1 AND s.value = ?2",
    )?;
    let rows = st.query_map(params![l.lid, value, lx.versification], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keys() {
        let v = |pairs: &[(&str, &str)]| pairs.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect::<Vec<_>>();
        assert_eq!(word_keys(&v(&[("strongs", "G746"), ("strongs.step", "G0746")])), ["G746"]);
        assert_eq!(word_keys(&v(&[("strongs", "H1254"), ("lemma.oshb", "1254 a")])), ["H1254a", "H1254"]);
        assert_eq!(word_keys(&v(&[("strongs", "H7225"), ("lemma.oshb", "b/7225")])), ["H7225"]);
        assert_eq!(word_keys(&v(&[("strongs", "G2264"), ("strongs.step", "G2264G")])), ["G2264G", "G2264"]);
    }
}
