//! Search: words (any script, by search form) or a Strong's number, in Bibles;
//! and words in commentaries, dictionaries and books ([`Library::search_texts`]).

use std::collections::BTreeMap;

use sheaf_core::text::{run_words, search_norm};
use sheaf_core::{SearchTerm, VerseQuery};

use crate::book::BookHit;
use crate::commentary::CommentaryHit;
use crate::dictionary::DictHit;
use crate::library::Library;
use crate::passage::{Word, load_words};
use crate::{Place, Result, split_ref};
use sheaf_refs::Book;

/// How plain words combine (quoted phrases, `-words` and `word*` work in
/// every mode).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Mode {
    /// Every word, anywhere in the verse.
    #[default]
    All,
    /// At least one of the words.
    Any,
    /// The words together, in this order.
    Phrase,
}

impl Mode {
    pub const ALL: [Mode; 3] = [Mode::All, Mode::Any, Mode::Phrase];

    pub fn name(self) -> &'static str {
        match self {
            Mode::All => "All words",
            Mode::Any => "Any word",
            Mode::Phrase => "Exact phrase",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Query {
    /// `H430`, `G26`, `h0430` (zero padding and case are normalised).
    Strongs(String),
    /// Words as typed: `faith hope`, `"in the beginning"`, `love -hate`,
    /// `believ*`, combined as `mode` says.
    Words { text: String, mode: Mode },
}

/// Split typed words into quoted phrases and single words.
fn tokens(text: &str) -> (Vec<String>, Vec<String>) {
    let mut phrases = vec![];
    let mut words = vec![];
    for (i, part) in text.split('"').enumerate() {
        if i % 2 == 1 {
            phrases.push(part.to_string());
        } else {
            words.extend(part.split_whitespace().map(str::to_string));
        }
    }
    (phrases, words)
}

impl Query {
    /// Words in the default mode (all of them), or a Strong's number.
    pub fn parse(s: &str) -> Option<Query> {
        Query::parse_as(s, Mode::All)
    }

    pub fn parse_as(s: &str, mode: Mode) -> Option<Query> {
        let s = s.trim();
        if s.is_empty() {
            return None;
        }
        let mut c = s.chars();
        if let Some(p @ ('H' | 'G' | 'h' | 'g')) = c.next() {
            let digits = c.as_str();
            if !digits.is_empty() && digits.len() <= 5 && digits.chars().all(|d| d.is_ascii_digit()) {
                let n: u32 = digits.parse().ok()?;
                if n > 0 {
                    return Some(Query::Strongs(format!("{}{n}", p.to_ascii_uppercase())));
                }
            }
        }
        Some(Query::Words { text: s.to_string(), mode })
    }

    pub fn label(&self) -> String {
        match self {
            Query::Strongs(s) => format!("Strong's {s}"),
            Query::Words { text, .. } => text.clone(),
        }
    }

    pub fn mode(&self) -> Mode {
        match self {
            Query::Words { mode, .. } => *mode,
            Query::Strongs(_) => Mode::All,
        }
    }

    /// The same words in another mode.
    pub fn with_mode(&self, mode: Mode) -> Query {
        match self {
            Query::Words { text, .. } => Query::Words { text: text.clone(), mode },
            q => q.clone(),
        }
    }

    /// What to look for in verses; None for a Strong's number.
    pub fn verse_query(&self) -> Option<VerseQuery> {
        let Query::Words { text, mode } = self else { return None };
        let (phrases, words) = tokens(text);
        let mut q = VerseQuery::default();
        let mut plain = vec![];
        for w in &words {
            match w.strip_prefix('-') {
                Some(n) if !n.is_empty() => q.none.extend(SearchTerm::parse(n)),
                _ => plain.extend(SearchTerm::parse(w)),
            }
        }
        match mode {
            Mode::All => q.all = plain,
            Mode::Any => q.any = plain,
            Mode::Phrase => {
                if !plain.is_empty() {
                    q.phrases.push(plain)
                }
            }
        }
        for p in phrases {
            let t: Vec<SearchTerm> = p.split_whitespace().filter_map(SearchTerm::parse).collect();
            if !t.is_empty() {
                q.phrases.push(t);
            }
        }
        Some(q)
    }

    /// The words looked for (not those left out), to mark in results.
    pub fn terms(&self) -> Vec<SearchTerm> {
        self.verse_query().map(|q| q.all.into_iter().chain(q.any).chain(q.phrases.into_iter().flatten()).collect()).unwrap_or_default()
    }
}

/// Which part of the Bible to search.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SearchScope {
    #[default]
    Bible,
    OldTestament,
    NewTestament,
    Book(&'static Book),
}

impl SearchScope {
    pub fn label(&self) -> String {
        match self {
            SearchScope::Bible => "Whole Bible".into(),
            SearchScope::OldTestament => "Old Testament".into(),
            SearchScope::NewTestament => "New Testament".into(),
            SearchScope::Book(b) => b.name.into(),
        }
    }

    /// Is this place in it? (Books beyond the 66 count as neither testament.)
    pub fn holds(&self, p: &Place) -> bool {
        let i = sheaf_refs::book_index(p.book.osis).unwrap_or(usize::MAX);
        match self {
            SearchScope::Bible => true,
            SearchScope::OldTestament => i < 39,
            SearchScope::NewTestament => (39..66).contains(&i),
            SearchScope::Book(b) => b.osis == p.book.osis,
        }
    }
}

/// Where to search.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SearchOptions {
    pub scope: SearchScope,
    /// Only these library entries (indexes); None for every one.
    pub entries: Option<Vec<usize>>,
}

#[derive(Debug, Clone)]
pub struct SearchHit {
    pub entry: usize,
    pub own_ref: String,
    /// Where to go to read it, in the navigation scheme.
    pub place: Option<Place>,
    pub words: Vec<Word>,
    /// Positions of matching words.
    pub hits: Vec<i64>,
}

#[derive(Debug, Clone)]
pub struct SearchResults {
    pub query: Query,
    pub hits: Vec<SearchHit>,
    /// Matching verses per entry (abbrev, count), including ones beyond the limit.
    pub counts: Vec<(String, usize)>,
    pub truncated: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextKind {
    Commentary,
    Dictionary,
    Book,
}

/// The entries of one commentary, dictionary or book (its sections)
/// holding all the words.
#[derive(Debug, Clone, PartialEq)]
pub struct TextGroup {
    pub kind: TextKind,
    /// Index into [`Library::commentaries`], [`Library::dictionaries`] or
    /// [`Library::books`].
    pub index: usize,
    pub title: String,
    /// Entry keys, in the resource's order.
    pub keys: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TextEntry {
    Commentary(CommentaryHit),
    Dictionary(DictHit),
    Book(BookHit),
}

/// An entry with the words around the best match.
#[derive(Debug, Clone, PartialEq)]
pub struct TextHit {
    pub entry: TextEntry,
    /// (text, is a search word).
    pub snippet: Vec<(String, bool)>,
}

impl Library {
    /// Commentaries, dictionaries and books whose entries (a book's
    /// sections) hold all the words. A Strong's number finds nothing here:
    /// these texts have none.
    pub fn search_texts(&self, q: &Query) -> Result<Vec<TextGroup>> {
        let Some(vq) = q.verse_query() else { return Ok(vec![]) };
        let mut out = Vec::new();
        for (kind, list) in [(TextKind::Dictionary, &self.dictionaries), (TextKind::Commentary, &self.commentaries), (TextKind::Book, &self.books)] {
            for (index, e) in list.iter().enumerate() {
                let keys = e.res.search_verses(&vq)?;
                if !keys.is_empty() {
                    out.push(TextGroup { kind, index, title: e.title.clone(), keys });
                }
            }
        }
        Ok(out)
    }

    /// The sections of one book holding the words (None if none do).
    pub fn search_book(&self, book: usize, q: &Query) -> Result<Option<TextGroup>> {
        let (Some(vq), Some(e)) = (q.verse_query(), self.books.get(book)) else { return Ok(None) };
        let keys = e.res.search_verses(&vq)?;
        Ok((!keys.is_empty()).then(|| TextGroup { kind: TextKind::Book, index: book, title: e.title.clone(), keys }))
    }

    /// Load the entries `from..from + n` of a group, with snippets.
    pub fn text_hits(&self, g: &TextGroup, q: &Query, from: usize, n: usize) -> Result<Vec<TextHit>> {
        if !matches!(q, Query::Words { .. }) {
            return Ok(vec![]);
        }
        let terms = q.terms();
        let mut out = Vec::new();
        for key in g.keys.iter().skip(from).take(n) {
            let (entry, runs) = match g.kind {
                TextKind::Commentary => {
                    let Some(h) = self.commentary_entry(g.index, key)? else { continue };
                    let t = self.commentary_text(&h)?;
                    (TextEntry::Commentary(h), t)
                }
                TextKind::Dictionary => {
                    let Some(h) = self.dictionary_entry(g.index, key)? else { continue };
                    let t = self.dictionary_text(&h)?;
                    (TextEntry::Dictionary(h), t)
                }
                TextKind::Book => {
                    let Some(section) = self.book_section(g.index, key)? else { continue };
                    let t = self.book_text(&section)?;
                    let e = &self.books[g.index];
                    (TextEntry::Book(BookHit { title: e.title.clone(), section, attribution: e.attribution.clone() }), t)
                }
            };
            // a run is joined to the next unless a space or a break stands between
            let mut text = String::new();
            for r in &runs {
                if r.break_before.is_some() && !text.ends_with(' ') {
                    text.push(' ');
                }
                text.push_str(&r.text);
                text.push_str(&r.after);
            }
            out.push(TextHit { entry, snippet: snippet(&text, &terms) });
        }
        Ok(out)
    }

    /// Search every entry. At most `limit` verses are loaded for display;
    /// counts cover everything.
    pub fn search(&self, q: &Query, limit: usize) -> Result<SearchResults> {
        self.search_in(q, &SearchOptions::default(), limit)
    }

    /// [`Library::search`] in part of the Bible, and in some entries only.
    pub fn search_in(&self, q: &Query, opts: &SearchOptions, limit: usize) -> Result<SearchResults> {
        let mut found: Vec<(usize, String, Vec<i64>)> = Vec::new();
        let mut counts = Vec::new();
        for (i, e) in self.entries.iter().enumerate() {
            if opts.entries.as_ref().is_some_and(|only| !only.contains(&i)) {
                continue;
            }
            let mut verses: Vec<(String, Vec<i64>)> = Vec::new();
            match q {
                Query::Strongs(s) => {
                    let mut by_verse: BTreeMap<i64, (String, Vec<i64>)> = BTreeMap::new();
                    for (p, _) in e.positions_with("strongs", s, None)? {
                        if let Some((f, _, r)) = e.verse_at(p)? {
                            by_verse.entry(*f).or_insert_with(|| (r.clone(), vec![])).1.push(p);
                        }
                    }
                    verses.extend(by_verse.into_values());
                }
                Query::Words { .. } => {
                    let vq = q.verse_query().unwrap_or_default();
                    for r in e.res.search_verses(&vq)? {
                        verses.push((r, vec![]));
                    }
                }
            }
            if opts.scope != SearchScope::Bible {
                verses.retain(|(r, _)| place_of(e, r).is_some_and(|p| opts.scope.holds(&p)));
            }
            if !verses.is_empty() {
                counts.push((e.abbrev.clone(), verses.len()));
            }
            found.extend(verses.into_iter().map(|(r, p)| (i, r, p)));
        }
        let truncated = found.len() > limit;
        let terms = q.terms();
        let mut hits = Vec::new();
        for (i, own_ref, mut positions) in found.into_iter().take(limit) {
            let e = &self.entries[i];
            let v = e.res.verse_exact(&e.versification, &own_ref)?;
            let words: Vec<Word> = load_words(i, e, v.first_pos, v.last_pos)?.into_iter().filter(Word::is_main).collect();
            if !terms.is_empty() {
                positions = words.iter().filter(|w| { let n = search_norm(&w.text); terms.iter().any(|t| t.matches(&n)) }).map(|w| w.key.pos).collect();
            }
            let place = place_of(e, &own_ref);
            hits.push(SearchHit { entry: i, own_ref, place, words, hits: positions });
        }
        Ok(SearchResults { query: q.clone(), hits, counts, truncated })
    }
}

/// Where a verse of an entry is, in the navigation scheme.
fn place_of(e: &crate::library::Entry, own_ref: &str) -> Option<Place> {
    e.to_nav(own_ref).and_then(|r| split_ref(&r)).map(|(book, chapter, verse)| Place { book, chapter, verse: Some(verse) })
}

/// `text` in pieces, each marked if it is a word looked for. The pieces
/// join to `text` exactly; a word keeps its punctuation (`grace,`).
pub fn mark_words(text: &str, terms: &[SearchTerm]) -> Vec<(String, bool)> {
    let mut out: Vec<(String, bool)> = Vec::new();
    let mut push = |piece: &str, hit: bool| match out.last_mut() {
        Some(l) if l.1 == hit => l.0.push_str(piece),
        _ => out.push((piece.to_string(), hit)),
    };
    let mut rest = text;
    while !rest.is_empty() {
        let space = rest.find(|c: char| !c.is_whitespace()).unwrap_or(rest.len());
        push(&rest[..space], false);
        rest = &rest[space..];
        let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
        let word = &rest[..end];
        if !word.is_empty() {
            push(word, !terms.is_empty() && run_words(word).iter().any(|w| terms.iter().any(|t| t.matches(w))));
        }
        rest = &rest[end..];
    }
    out
}

/// Which of the terms (their indexes) the text holds.
pub fn terms_found(text: &str, terms: &[SearchTerm]) -> Vec<usize> {
    let words = run_words(text);
    terms.iter().enumerate().filter(|(_, t)| words.iter().any(|w| t.matches(w))).map(|(i, _)| i).collect()
}

/// A note found by the search everywhere: its id, title and the words
/// around those found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteHit {
    pub id: String,
    pub title: String,
    pub snippet: Vec<(String, bool)>,
}

/// The notes whose title and text hold the words searched for (as the
/// verses are searched: all, any or the phrase, none of the `-` words),
/// latest changed first. Highlights and bookmarks without text are left
/// out; a Strong's search finds no notes.
pub fn note_hits(notes: &crate::Notes, q: &Query) -> Vec<NoteHit> {
    let Some(vq) = q.verse_query() else { return vec![] };
    let terms = q.terms();
    let mut found: Vec<&crate::Note> = notes
        .all()
        .iter()
        .filter(|n| (n.has_text() || !n.title.trim().is_empty()) && vq.matches(&run_words(&format!("{}\n{}", n.title, n.text))))
        .collect();
    found.sort_by_key(|n| std::cmp::Reverse(n.modified));
    found
        .into_iter()
        .map(|n| NoteHit { id: n.id.clone(), title: n.display_title(), snippet: snippet(&n.text.replace(['#', '*'], ""), &terms) })
        .collect()
}

/// About 30 words around the place where most of the terms stand together.
fn snippet(text: &str, terms: &[SearchTerm]) -> Vec<(String, bool)> {
    const WIDTH: usize = 30;
    let words: Vec<&str> = text.split_whitespace().collect();
    // which terms each word holds ("grace—faith" holds two)
    let found: Vec<Vec<usize>> = words.iter().map(|w| run_words(w).iter().filter_map(|x| terms.iter().position(|t| t.matches(x))).collect()).collect();
    let mut best = (0, 0);
    for (i, f) in found.iter().enumerate().filter(|(_, f)| !f.is_empty()) {
        let mut seen: Vec<usize> = f.clone();
        found[i + 1..(i + WIDTH * 2 / 3).clamp(i + 1, found.len())].iter().flatten().for_each(|t| seen.push(*t));
        seen.sort_unstable();
        seen.dedup();
        if seen.len() > best.0 {
            best = (seen.len(), i);
        }
    }
    let start = best.1.saturating_sub(WIDTH / 5);
    let end = (start + WIDTH).min(words.len());
    let mut out: Vec<(String, bool)> = Vec::new();
    if start > 0 {
        out.push(("… ".into(), false));
    }
    for i in start..end {
        let hit = !found[i].is_empty();
        match out.last_mut() {
            Some(l) if l.1 == hit && !hit => l.0.push_str(&format!("{} ", words[i])),
            _ => out.push((format!("{} ", words[i]), hit)),
        }
    }
    if end < words.len() {
        out.push(("…".into(), false));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snippets_show_the_words_together() {
        let text = format!("grace alone here {} then grace—and faith meet. {}", "filler ".repeat(60), "more ".repeat(60));
        let t = |w: &str| SearchTerm::parse(w).unwrap();
        let s = snippet(&text, &[t("grace"), t("faith")]);
        let marked: Vec<&str> = s.iter().filter(|x| x.1).map(|x| x.0.trim()).collect();
        assert_eq!(marked, ["grace—and", "faith"]);
        assert!(s[0].0.starts_with('…') && s.last().unwrap().0 == "…");
        assert_eq!(snippet("", &[t("x")]), []);
    }

    #[test]
    fn marked_words_keep_the_text() {
        let t = |w: &str| SearchTerm::parse(w).unwrap();
        let m = mark_words("  Grace, mercy—and peace ", &[t("grace"), t("peace")]);
        assert_eq!(m.iter().map(|x| x.0.as_str()).collect::<String>(), "  Grace, mercy—and peace ");
        let hits: Vec<&str> = m.iter().filter(|x| x.1).map(|x| x.0.as_str()).collect();
        assert_eq!(hits, ["Grace,", "peace"]);
        assert!(mark_words("no match here", &[t("grace")]).iter().all(|x| !x.1));
        assert_eq!(terms_found("Peace be with you, by grace", &[t("grace"), t("love"), t("peace")]), [0, 2]);
        assert_eq!(mark_words("", &[t("x")]), []);
    }

    #[test]
    fn parse() {
        assert_eq!(Query::parse("h0430"), Some(Query::Strongs("H430".into())));
        assert_eq!(Query::parse("G26"), Some(Query::Strongs("G26".into())));
        assert_eq!(Query::parse("Hosea").unwrap().label(), "Hosea");
        assert_eq!(Query::parse("  "), None);
        let words = |q: &[SearchTerm]| q.iter().map(|t| format!("{}{}", t.word, if t.prefix { "*" } else { "" })).collect::<Vec<_>>();
        let q = Query::parse(r#"God loved -hate "only begotten" believ*"#).unwrap().verse_query().unwrap();
        assert_eq!((words(&q.all), words(&q.none), q.phrases.iter().map(|p| words(p)).collect::<Vec<_>>()), (vec!["god".to_string(), "loved".into(), "believ*".into()], vec!["hate".to_string()], vec![vec!["only".to_string(), "begotten".into()]]));
        let q = Query::parse_as("faith hope", Mode::Any).unwrap().verse_query().unwrap();
        assert_eq!((words(&q.any), q.all.len()), (vec!["faith".to_string(), "hope".into()], 0));
        let q = Query::parse("faith hope").unwrap().with_mode(Mode::Phrase).verse_query().unwrap();
        assert_eq!(q.phrases.len(), 1);
        assert!(Query::parse("H430").unwrap().verse_query().is_none());
    }
}
