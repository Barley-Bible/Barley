//! What the model is given: the passage in the chosen Bibles, the lexicon
//! entries and dictionary articles for the words the question asks about,
//! then the commentary notes on it, each commentary in turn so that every
//! view is heard, within a budget of characters.

use barley_core::sheaf_refs::Book;
use barley_core::{Chapter, CommentaryHit, DictHit, Entry, Error, Library, Mode, Query, Result, Scope, SearchOptions, WordKey};
use serde::Serialize;

use crate::excerpt::{excerpt, score, terms};

/// Verses `from..=to` of one chapter (navigation numbering); `None` for
/// the whole chapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Passage {
    pub book: &'static Book,
    pub chapter: u32,
    pub verses: Option<(u32, u32)>,
}

impl Passage {
    pub fn label(&self) -> String {
        match self.verses {
            None => format!("{} {}", self.book.name, self.chapter),
            Some((f, t)) if f == t => format!("{} {}:{f}", self.book.name, self.chapter),
            Some((f, t)) => format!("{} {}:{f}-{t}", self.book.name, self.chapter),
        }
    }
}

/// "John 3", "John 3:16", "John 3:3-8" (or with an en dash). A passage
/// across chapters, a range that runs backwards or an unknown book is an
/// error, never a guess.
pub fn parse_passage(s: &str) -> Result<Passage> {
    let s = s.trim();
    let (start, end) = match s.rsplit_once(['-', '–']) {
        Some((a, b)) if s.contains(':') => {
            let b = b.trim();
            let end = b.parse::<u32>().map_err(|_| Error::Invalid(format!("{s}: a passage must stay in one chapter")))?;
            (a.trim(), Some(end))
        }
        _ => (s, None),
    };
    let p = barley_core::parse_place(start)?;
    let verses = match (p.verse, end) {
        (None, _) => None,
        (Some(v), None) => Some((v, v)),
        (Some(v), Some(e)) if e >= v => Some((v, e)),
        (Some(_), Some(_)) => return Err(Error::Invalid(format!("{s}: the range runs backwards"))),
    };
    Ok(Passage { book: p.book, chapter: p.chapter, verses })
}

/// A question about a passage (or the whole Bible), and what to look in.
#[derive(Debug, Clone)]
pub struct Ask<'a> {
    /// `None`: the whole Bible, searched for the question's words.
    pub passage: Option<Passage>,
    pub question: &'a str,
    /// Bibles to quote, by index into [`Library::entries`], in order.
    pub bibles: &'a [usize],
    /// Commentaries to use, by index into [`Library::commentaries`]; `None`
    /// for all of them.
    pub commentaries: Option<&'a [usize]>,
    /// Characters of sources, about four to a token. The spike measured
    /// 3,000 (about 1,050 prompt tokens) as good for a phone.
    pub budget: usize,
    /// The model is on a server, not this device: only resources whose
    /// licence also lets their text be passed on are given ([`refused`]).
    pub server: bool,
    /// Also give the lexicon entries for the passage's words the question
    /// names, and dictionary articles on them. The reader's choice: for a
    /// small model they crowd out commentary and lead it astray more often
    /// than they help (ai-spike REPORT, 2026-12-20).
    pub words: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SourceKind {
    /// [`Library::entries`] index, and the verses given
    Bible { entry: usize, passage: Passage },
    /// the commentary section, to open where the reader taps
    Commentary { hit: CommentaryHit },
    /// a lexicon's entry for the original of a word in the passage (`word`,
    /// to open its word study)
    Lexicon { word: WordKey, key: String },
    /// a dictionary article on a word of the question
    Dictionary { hit: DictHit },
}

impl SourceKind {
    /// What the model is told it is.
    pub fn name(&self) -> &'static str {
        match self {
            SourceKind::Bible { .. } => "Bible",
            SourceKind::Commentary { .. } => "Commentary",
            SourceKind::Lexicon { .. } => "Lexicon",
            SourceKind::Dictionary { .. } => "Dictionary",
        }
    }
}

/// A numbered source: its number is how the model cites it.
#[derive(Debug, Clone, PartialEq)]
pub struct Source {
    pub n: usize,
    pub kind: SourceKind,
    pub abbrev: String,
    pub title: String,
    /// "John 3:14-15"
    pub label: String,
    /// what the model is given: the whole text, or an excerpt marked with " … "
    pub text: String,
}

/// A resource asked for that isn't in the sources, and why.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LeftOut {
    pub title: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Context {
    /// `None` for a question about the whole Bible.
    pub passage: Option<Passage>,
    pub sources: Vec<Source>,
    pub left_out: Vec<LeftOut>,
}

impl Context {
    /// What the question is about: "John 3:16", or the whole Bible.
    pub fn about(&self) -> String {
        self.passage.map_or_else(|| "the whole Bible".to_string(), |p| p.label())
    }

    pub fn source(&self, n: usize) -> Option<&Source> {
        self.sources.get(n.checked_sub(1)?)
    }
}

/// The most of one commentary section given while others wait their turn.
const SECTION_MAX: usize = 1800;
/// The least of a section given (a note's opening and a sentence or two).
const SECTION_MIN: usize = 300;
/// Less room than this left isn't worth a section.
const SLIVER: usize = 200;
/// Lexicon entries and dictionary articles given, at most, and the most of
/// each; together they take at most a third of the room the Bibles leave.
const LEXICON_MAX: usize = 2;
const LEXICON_CHARS: usize = 500;
const DICTIONARY_MAX: usize = 2;
const DICTIONARY_CHARS: usize = 600;

/// Whether a resource's licence lets it be given to a model (D7: the
/// `ai-ingest` permitted use). A resource that doesn't say is not.
pub fn ai_allowed(e: &Entry) -> Result<bool> {
    Ok(refused(e, false)?.is_none())
}

/// Why a resource may not be given to the model, or None if it may. On
/// this device that needs `ai-ingest`; to a model on a server (one the
/// user chose: their own computer, or a service) its text leaves the
/// device, so it also needs `redistribute`: a licence that lets anyone
/// pass the text on lets it be sent there.
pub fn refused(e: &Entry, server: bool) -> Result<Option<&'static str>> {
    let uses = e.res.meta("license.permitted_uses")?.unwrap_or_default();
    let has = |u: &str| uses.split(',').any(|x| x.trim() == u);
    Ok(if !has("ai-ingest") {
        Some("its licence doesn't allow AI use")
    } else if server && !has("redistribute") {
        Some("its licence doesn't allow sending its text to a server")
    } else {
        None
    })
}

/// The sources for a question: the passage in each Bible asked for, then
/// the commentaries' notes on those verses, one note from each commentary
/// in turn. In each commentary the notes on the verses come first (its
/// introduction to the chapter only when it has none), the ones mentioning
/// more of the question's words first; placeholders ("No Barnes text on
/// this verse") are skipped; a long note is cut to the sentences that bear
/// on the question ([`excerpt`]).
pub fn retrieve(lib: &Library, ask: &Ask) -> Result<Context> {
    let Some(p) = ask.passage else { return retrieve_topic(lib, ask) };
    let (from, to) = match p.verses {
        Some(v) => v,
        None => {
            let vs = lib.verses(p.book, p.chapter);
            match (vs.first(), vs.last()) {
                (Some(&f), Some(&t)) => (f, t),
                _ => return Err(Error::NotFound(format!("{} is not in the library", p.label()))),
            }
        }
    };
    let label = p.label();
    let want = terms(ask.question);
    let mut sources = Vec::new();
    let mut left_out = Vec::new();
    let mut used = 0;

    let ch = lib.chapter(p.book, p.chapter)?;
    for &i in ask.bibles {
        let e = lib.entries.get(i).ok_or_else(|| Error::Invalid(format!("no Bible {i} in the library")))?;
        if let Some(why) = refused(e, ask.server)? {
            left_out.push(LeftOut { title: e.title.clone(), reason: why.into() });
            continue;
        }
        match ch.verses_text(i, from, to) {
            Some(t) => {
                used += t.len();
                sources.push(Source { n: sources.len() + 1, kind: SourceKind::Bible { entry: i, passage: p }, abbrev: e.abbrev.clone(), title: e.title.clone(), label: label.clone(), text: t });
            }
            None => left_out.push(LeftOut { title: e.title.clone(), reason: format!("it has no text for {label}") }),
        }
    }

    if ask.words {
        let room = ask.budget.saturating_sub(used) / 3;
        for mut s in word_sources(lib, &ch, (from, to), ask, &want, room, &mut left_out)? {
            used += s.text.len();
            s.n = sources.len() + 1;
            sources.push(s);
        }
    }

    // each commentary's notes, best first
    let chosen = |ci: usize| ask.commentaries.is_none_or(|c| c.contains(&ci));
    let mut allowed = vec![None; lib.commentaries.len()];
    let mut by: Vec<Vec<(CommentaryHit, String)>> = Vec::new();
    for h in lib.commentary_on(p.book, p.chapter, from, to)? {
        if h.scope == Scope::Book || !chosen(h.commentary) {
            continue;
        }
        let ok = match allowed[h.commentary] {
            Some(ok) => ok,
            None => {
                let c = &lib.commentaries[h.commentary];
                let why = refused(c, ask.server)?;
                let ok = why.is_none();
                if let Some(why) = why {
                    left_out.push(LeftOut { title: c.title.clone(), reason: why.into() });
                }
                allowed[h.commentary] = Some(ok);
                ok
            }
        };
        if !ok {
            continue;
        }
        let text = runs_text(&lib.commentary_text(&h)?);
        if text.is_empty() || text.len() < 150 && text.contains("text on this verse") {
            continue;
        }
        match by.iter_mut().find(|v| v[0].0.commentary == h.commentary) {
            Some(v) => v.push((h, text)),
            None => by.push(vec![(h, text)]),
        }
    }
    for notes in &mut by {
        if notes.iter().any(|(h, _)| h.scope == Scope::Verses) {
            notes.retain(|(h, _)| h.scope == Scope::Verses);
        }
        // (commentary_on lists them in order; a stable sort keeps it for ties)
        notes.sort_by_key(|(_, t)| std::cmp::Reverse(score(t, &want)));
        notes.reverse();
    }
    // the room shared among the notes worth giving: each that mentions the
    // question's words, and at least one from each commentary
    let worth: usize = by.iter().map(|notes| notes.iter().filter(|(_, t)| score(t, &want) > 0).count().max(1)).sum();
    let share = (ask.budget.saturating_sub(used) / worth.max(1)).clamp(SECTION_MIN, SECTION_MAX);
    'rounds: loop {
        let mut any = false;
        for notes in &mut by {
            let Some((h, text)) = notes.pop() else { continue };
            any = true;
            let room = ask.budget.saturating_sub(used);
            if room < SLIVER {
                break 'rounds;
            }
            let text = excerpt(&text, share.min(room), &want);
            used += text.len();
            let c = &lib.commentaries[h.commentary];
            sources.push(Source {
                n: sources.len() + 1,
                abbrev: c.abbrev.clone(),
                title: c.title.clone(),
                label: h.label.clone(),
                kind: SourceKind::Commentary { hit: h },
                text,
            });
        }
        if !any {
            break;
        }
    }
    Ok(Context { passage: Some(p), sources, left_out })
}

/// Verses given for a question about the whole Bible, at most, and from
/// any one book.
const TOPIC_VERSES: usize = 8;
const TOPIC_PER_BOOK: usize = 2;
/// The share of the room the verses may take; dictionary articles have the rest.
const TOPIC_VERSE_SHARE: usize = 60;
const TOPIC_DICTIONARY_CHARS: usize = 900;

/// The question's words that name what to look for ("What does the Bible
/// say about forgiveness?": forgiveness).
fn topic_terms(question: &str) -> Vec<String> {
    const NOT: &[&str] = &["bible", "scriptur", "teach", "tell", "talk", "say", "said", "speak", "spoke"];
    terms(question).into_iter().filter(|t| !crate::excerpt::common(t) && !NOT.iter().any(|n| t.starts_with(n))).collect()
}

/// A word without its ending, to find every form ("forgiveness": forgiv,
/// for forgive, forgiving, forgiven; "creation": creat).
fn root(t: &str) -> &str {
    let mut r = t;
    for suffix in ["ness", "ion", "ing", "eth", "ed", "es", "s"] {
        if let Some(x) = r.strip_suffix(suffix)
            && x.chars().count() >= 4
        {
            r = x;
            break;
        }
    }
    match r.strip_suffix('e') {
        Some(x) if x.chars().count() >= 3 => x,
        _ => r,
    }
}

/// The sources for a question about the whole Bible: the verses of the
/// first Bible asked for that hold most of the question's words (those
/// holding a word most often, then the shortest, first; at most two from a
/// book, so one book doesn't fill the room), in Bible order; then
/// dictionary articles on its words.
fn retrieve_topic(lib: &Library, ask: &Ask) -> Result<Context> {
    let want = topic_terms(ask.question);
    if want.is_empty() {
        return Err(Error::Invalid("Say what to look for in the Bible (\"What does the Bible say about forgiveness?\"), or ask about a passage.".into()));
    }
    let mut left_out = Vec::new();
    let mut bible = None;
    for &i in ask.bibles {
        let e = lib.entries.get(i).ok_or_else(|| Error::Invalid(format!("no Bible {i} in the library")))?;
        match refused(e, ask.server)? {
            Some(why) => left_out.push(LeftOut { title: e.title.clone(), reason: why.into() }),
            None => {
                bible.get_or_insert(i);
            }
        }
    }
    let mut sources = Vec::new();
    let Some(bi) = bible else { return Ok(Context { passage: None, sources, left_out }) };
    let e = &lib.entries[bi];
    let words: Vec<String> = want.iter().map(|t| format!("{}*", root(t))).collect();
    let q = Query::parse_as(&words.join(" "), Mode::Any).ok_or_else(|| Error::Invalid(format!("nothing to search for in {:?}", ask.question)))?;
    let found = lib.search_in(&q, &SearchOptions { entries: Some(vec![bi]), ..Default::default() }, usize::MAX)?;
    let terms = q.terms();
    let mut verses: Vec<(usize, usize, usize, usize, barley_core::Place, String)> = found
        .hits
        .iter()
        .enumerate()
        .filter_map(|(k, h)| {
            let place = h.place?;
            let text = h.words.iter().map(|w| format!("{}{}", w.text, w.after)).collect::<String>().trim().to_string();
            Some((barley_core::terms_found(&text, &terms).len(), h.hits.len(), h.words.len(), k, place, text))
        })
        .collect();
    verses.sort_by_key(|(terms, hits, len, k, ..)| (std::cmp::Reverse(*terms), std::cmp::Reverse(*hits), *len, *k));
    let mut chosen: Vec<(usize, barley_core::Place, String)> = Vec::new();
    for (_, _, _, k, place, text) in verses {
        if chosen.len() == TOPIC_VERSES {
            break;
        }
        if chosen.iter().filter(|(_, p, _)| p.book.osis == place.book.osis).count() < TOPIC_PER_BOOK {
            chosen.push((k, place, text));
        }
    }
    if chosen.is_empty() {
        return Err(Error::NotFound(format!("No verse in {} has {}.", e.abbrev, words.join(" or "))));
    }
    chosen.sort_by_key(|(k, ..)| *k);
    let verse_room = ask.budget * TOPIC_VERSE_SHARE / 100;
    let mut used = 0;
    for (_, place, text) in chosen {
        if used + text.len() > verse_room && !sources.is_empty() {
            break;
        }
        let v = place.verse.unwrap_or(1);
        // a verse that asks is given with the next, which usually answers
        // ("How many times shall I forgive?" and "seventy-seven times",
        // which doesn't say "forgive" and so isn't found itself)
        let (to, text) = match asks(&text).then(|| answered_by_next(lib, bi, place.book, place.chapter, v)).flatten() {
            Some(both) => (v + 1, both),
            None => (v, text),
        };
        used += text.len();
        let passage = Passage { book: place.book, chapter: place.chapter, verses: Some((v, to)) };
        sources.push(Source { n: sources.len() + 1, kind: SourceKind::Bible { entry: bi, passage }, abbrev: e.abbrev.clone(), title: e.title.clone(), label: passage.label(), text });
    }
    // what the dictionaries say of the topic, in prose
    let mut articles = 0;
    for t in &want {
        let room = ask.budget.saturating_sub(used);
        if articles == DICTIONARY_MAX || room < SLIVER {
            break;
        }
        let mut hits = lib.look_up(t)?;
        if hits.is_empty() {
            hits = lib.look_up(root(t))?;
        }
        for h in hits {
            let d = &lib.dictionaries[h.dictionary];
            if let Some(why) = refused(d, ask.server)? {
                if !left_out.iter().any(|l| l.title == d.title) {
                    left_out.push(LeftOut { title: d.title.clone(), reason: why.into() });
                }
                continue;
            }
            let text = runs_text(&lib.dictionary_text(&h)?);
            if text.len() < 80 || references_mostly(&text) {
                continue;
            }
            let text = excerpt(&text, TOPIC_DICTIONARY_CHARS.min(room), &want);
            used += text.len();
            sources.push(Source { n: sources.len() + 1, abbrev: d.abbrev.clone(), title: d.title.clone(), label: h.headword.clone(), kind: SourceKind::Dictionary { hit: h }, text });
            articles += 1;
            break;
        }
    }
    Ok(Context { passage: None, sources, left_out })
}

/// Whether a verse ends by asking (before any closing quotation marks).
fn asks(text: &str) -> bool {
    text.trim_end().trim_end_matches(['"', '\'', '\u{201d}', '\u{2019}', ')']).ends_with('?')
}

/// The verse and the next together, when the chapter has a next.
fn answered_by_next(lib: &Library, entry: usize, book: &'static barley_core::sheaf_refs::Book, chapter: u32, v: u32) -> Option<String> {
    if !lib.verses(book, chapter).contains(&(v + 1)) {
        return None;
    }
    lib.chapter(book, chapter).ok()?.verses_text(entry, v, v + 1)
}

/// Whether a word of the text is a form of a question's term ("wrestled"
/// for "wrestle", "sons" for "son").
fn form_of(word: &str, term: &str) -> bool {
    let w = word.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
    match w.strip_prefix(term) {
        Some(rest) => ["", "s", "es", "d", "ed", "ing", "eth", "est", "ness"].contains(&rest),
        None => crate::excerpt::stem(&w) == term,
    }
}

/// Lexicon entries for the passage's words that the question names (in the
/// order of its words), then dictionary articles whose headword is one of
/// those words; within `room` characters.
fn word_sources(lib: &Library, ch: &Chapter, (from, to): (u32, u32), ask: &Ask, want: &[String], room: usize, left_out: &mut Vec<LeftOut>) -> Result<Vec<Source>> {
    let mut out = Vec::new();
    let mut left = room;
    let mut refusals = Vec::new();
    let mut allowed = |e: &Entry| -> Result<bool> {
        let why = refused(e, ask.server)?;
        if let Some(why) = why
            && !refusals.contains(&e.title)
        {
            refusals.push(e.title.clone());
            left_out.push(LeftOut { title: e.title.clone(), reason: why.into() });
        }
        Ok(why.is_none())
    };
    let bibles: Vec<bool> = lib.entries.iter().map(|e| Ok(refused(e, ask.server)?.is_none())).collect::<Result<_>>()?;
    let rows: Vec<_> = ch.rows.iter().filter(|r| (from..=to).contains(&r.verse)).collect();
    let mut seen: Vec<String> = Vec::new();
    let mut lexicon = 0;
    'terms: for t in want {
        for r in &rows {
            for (i, cell) in r.cells.iter().enumerate() {
                if !bibles.get(i).copied().unwrap_or(false) {
                    continue;
                }
                for w in cell.words() {
                    if lexicon == LEXICON_MAX || left < SLIVER {
                        break 'terms;
                    }
                    if !form_of(&w.text, t) {
                        continue;
                    }
                    let values: Vec<(String, String)> = w.values.iter().map(|(l, v)| (l.to_string(), v.clone())).collect();
                    let keys = barley_core::lexicon::word_keys(&values);
                    if keys.is_empty() || keys.iter().any(|k| seen.contains(k)) {
                        continue;
                    }
                    seen.extend(keys);
                    for le in lib.lexicon_entries(&values)? {
                        let Some(lx) = lib.lexicons.iter().find(|x| x.abbrev == le.lexicon) else { continue };
                        if !allowed(lx)? {
                            continue;
                        }
                        let mut head = le.key.clone();
                        for x in [&le.lemma, &le.translit].into_iter().flatten() {
                            head.push(' ');
                            head.push_str(x);
                        }
                        let gloss = le.gloss.as_deref().map(|g| format!(", \"{g}\"")).unwrap_or_default();
                        let full = format!("{head}{gloss}, the word behind \"{}\" in {}. {}", w.text.trim(), lib.entries[i].abbrev, runs_text(&le.runs));
                        let text = excerpt(&full, LEXICON_CHARS.min(left), want);
                        left = left.saturating_sub(text.len());
                        out.push(Source {
                            n: 0,
                            kind: SourceKind::Lexicon { word: w.key, key: le.key.clone() },
                            abbrev: lx.abbrev.clone(),
                            title: lx.title.clone(),
                            label: head,
                            text,
                        });
                        lexicon += 1;
                        continue 'terms;
                    }
                }
            }
        }
    }
    // a dictionary article for a word of the question that the passage
    // has too ("list" in "List what love is" is no topic): the first
    // dictionary that has one in prose (not a list of references)
    let in_passage = |t: &str| rows.iter().any(|r| r.cells.iter().enumerate().any(|(i, c)| bibles.get(i).copied().unwrap_or(false) && c.words().any(|w| form_of(&w.text, t))));
    let mut articles = 0;
    for t in want {
        if articles == DICTIONARY_MAX || left < SLIVER {
            break;
        }
        if !in_passage(t) {
            continue;
        }
        // the word as asked, then its base form ("loved": love)
        let mut hits = lib.look_up(t)?;
        if hits.is_empty() {
            for suffix in ["d", "ed", "ing", "eth", "es"] {
                if let Some(base) = t.strip_suffix(suffix).filter(|b| b.chars().count() >= 3) {
                    hits = lib.look_up(base)?;
                    if !hits.is_empty() {
                        break;
                    }
                }
            }
        }
        for h in hits {
            if !allowed(&lib.dictionaries[h.dictionary])? {
                continue;
            }
            let text = runs_text(&lib.dictionary_text(&h)?);
            if text.len() < 80 || references_mostly(&text) {
                continue;
            }
            let text = excerpt(&text, DICTIONARY_CHARS.min(left), want);
            left = left.saturating_sub(text.len());
            let d = &lib.dictionaries[h.dictionary];
            out.push(Source { n: 0, abbrev: d.abbrev.clone(), title: d.title.clone(), label: h.headword.clone(), kind: SourceKind::Dictionary { hit: h }, text });
            articles += 1;
            break;
        }
    }
    Ok(out)
}

/// A topical index's entry, mostly verse references, says little in words.
fn references_mostly(text: &str) -> bool {
    let digits = text.chars().filter(char::is_ascii_digit).count();
    digits * 6 > text.chars().filter(|c| !c.is_whitespace()).count()
}

/// A commentary note's text on one line.
fn runs_text(runs: &[barley_core::Run]) -> String {
    let mut s = String::new();
    for r in runs {
        if r.break_before.is_some() && !s.is_empty() && !s.ends_with(' ') {
            s.push(' ');
        }
        s.push_str(&r.text);
        s.push_str(&r.after);
    }
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}
