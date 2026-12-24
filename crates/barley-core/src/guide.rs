//! A passage guide: what the library holds on some verses, gathered in one
//! place (the idea of Logos's Passage Guide, from our own data):
//!
//! - the verses in every installed Bible (also the comparison on its own);
//! - the commentaries with an entry on them;
//! - their Hebrew and Greek words, the rarest first, with the lexicon's
//!   gloss and how often each occurs in that text;
//! - names in them that have dictionary articles;
//! - what else cites them (books, dictionaries, commentaries).
//!
//! The user's own notes on the verses are the app's to add (they are in
//! [`crate::Notes`], not in the library).

use std::collections::{BTreeMap, HashSet};

use crate::cited::CiteGroup;
use crate::commentary::CommentaryHit;
use crate::dictionary::DictHit;
use crate::passage::{Cell, Chapter, WordKey};
use crate::{Library, Result};

/// One Bible's text of the verses.
#[derive(Debug, Clone, PartialEq)]
pub struct Compared {
    /// Index into [`Library::entries`].
    pub entry: usize,
    pub text: String,
}

/// A Hebrew or Greek word of the passage.
#[derive(Debug, Clone, PartialEq)]
pub struct GuideWord {
    /// Its first place in the passage, for word study.
    pub key: WordKey,
    /// The Strong's number as the text has it.
    pub strongs: String,
    pub lemma: Option<String>,
    pub translit: Option<String>,
    pub gloss: Option<String>,
    /// Times in the passage.
    pub here: usize,
    /// Times in the whole of that text.
    pub count: usize,
}

/// A name in the passage and its dictionary articles.
#[derive(Debug, Clone)]
pub struct GuideName {
    pub name: String,
    pub articles: Vec<DictHit>,
}

#[derive(Debug, Clone, Default)]
pub struct Guide {
    pub compare: Vec<Compared>,
    pub commentaries: Vec<CommentaryHit>,
    pub words: Vec<GuideWord>,
    pub names: Vec<GuideName>,
    pub cited: Vec<CiteGroup>,
}

/// At most this many words and names: a guide to a whole chapter stays quick.
const MAX_WORDS: usize = 60;

/// A word's first place, its values and its times in the passage.
type Seen = (WordKey, Vec<(String, String)>, usize);
const MAX_NAMES: usize = 30;

impl Library {
    /// The verses `from..=to` (navigation numbering) in every Bible with
    /// text there, in the library's order.
    pub fn compare(&self, ch: &Chapter, from: u32, to: u32) -> Vec<Compared> {
        (0..self.entries.len()).filter_map(|entry| ch.verses_text(entry, from, to).map(|text| Compared { entry, text })).collect()
    }

    /// Everything on verses `from..=to` of a chapter the reader has loaded.
    pub fn passage_guide(&self, ch: &Chapter, from: u32, to: u32) -> Result<Guide> {
        let (from, to) = (from.min(to), from.max(to));
        Ok(Guide {
            compare: self.compare(ch, from, to),
            commentaries: self.commentary_on(ch.book, ch.chapter, from, to)?,
            words: self.guide_words(ch, from, to)?,
            names: self.guide_names(ch, from, to)?,
            cited: self.cited_in(ch.book, ch.chapter, from, to)?,
        })
    }

    fn guide_words(&self, ch: &Chapter, from: u32, to: u32) -> Result<Vec<GuideWord>> {
        // by text and Strong's number: (first word, values, times here)
        let mut found: BTreeMap<(usize, String), Seen> = BTreeMap::new();
        let mut order: Vec<(usize, String)> = Vec::new();
        for (i, e) in self.entries.iter().enumerate() {
            if !matches!(e.language.as_str(), "hbo" | "arc" | "grc") || !e.has_layer("strongs") {
                continue;
            }
            for row in ch.rows.iter().filter(|r| (from..=to).contains(&r.verse)) {
                let Some(Cell::Text(texts)) = row.cells.get(i) else { continue };
                for w in texts.iter().flat_map(|t| t.words.iter()) {
                    let Some(s) = w.strongs().first().map(|s| s.to_string()) else { continue };
                    let k = (i, s);
                    match found.get_mut(&k) {
                        Some(f) => f.2 += 1,
                        None => {
                            let values = w.values.iter().map(|(l, v)| (l.to_string(), v.clone())).collect();
                            found.insert(k.clone(), (w.key, values, 1));
                            order.push(k);
                        }
                    }
                }
            }
        }
        let mut out = Vec::new();
        for k in order.into_iter().take(MAX_WORDS) {
            let (key, values, here) = found.remove(&k).expect("found");
            let lex = self.lexicon_entries(&values)?.into_iter().next();
            let count = self.entries[k.0].positions_with("strongs", &k.1, None)?.len();
            out.push(GuideWord {
                key,
                strongs: k.1,
                lemma: lex.as_ref().and_then(|l| l.lemma.clone()),
                translit: lex.as_ref().and_then(|l| l.translit.clone()),
                gloss: lex.and_then(|l| l.gloss),
                here,
                count: count.max(here),
            });
        }
        // the rarest first: what a reader is least likely to know
        out.sort_by_key(|w| (w.count, w.key.entry));
        Ok(out)
    }

    /// Capitalised words inside sentences (not those that only start one)
    /// in the first translation's text, with their dictionary articles.
    fn guide_names(&self, ch: &Chapter, from: u32, to: u32) -> Result<Vec<GuideName>> {
        if self.dictionaries.is_empty() {
            return Ok(vec![]);
        }
        let Some(text) = (0..self.entries.len())
            .filter(|&i| !matches!(self.entries[i].language.as_str(), "hbo" | "arc" | "grc"))
            .find_map(|i| ch.verses_text(i, from, to))
        else {
            return Ok(vec![]);
        };
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        let mut sentence_start = true;
        for raw in text.split_whitespace() {
            let word = raw.trim_matches(|c: char| !c.is_alphanumeric() && c != '\'' && c != '’');
            let starts = sentence_start;
            sentence_start = raw.ends_with(['.', '?', '!', ':', ';', '“', '"']) || word.chars().all(|c| c.is_ascii_digit());
            let capital = word.chars().next().is_some_and(char::is_uppercase) && word.chars().count() > 2;
            if starts || !capital || !seen.insert(word.to_lowercase()) {
                continue;
            }
            let articles = self.look_up_in_text(word)?;
            if !articles.is_empty() {
                let name = word.strip_suffix("'s").or_else(|| word.strip_suffix("’s")).unwrap_or(word).to_string();
                out.push(GuideName { name, articles });
                if out.len() == MAX_NAMES {
                    break;
                }
            }
        }
        Ok(out)
    }
}
