//! Everything known about one word: its forms, grammar, alignments, how
//! often it occurs and how a translation renders it.

use std::collections::HashMap;

use sheaf_core::resolve_tid;

use crate::library::{Entry, Library};
use crate::passage::{WordKey, load_words};
use crate::{Error, Result, morph};

#[derive(Debug, Clone)]
pub struct Aligned {
    pub key: WordKey,
    pub abbrev: String,
    pub text: String,
    pub rtl: bool,
}

#[derive(Debug, Clone)]
pub struct WordStudy {
    pub key: WordKey,
    pub abbrev: String,
    pub rtl: bool,
    pub text: String,
    pub tid: String,
    /// The verse in the resource's own numbering.
    pub own_ref: String,
    pub lemma: Option<String>,
    pub strongs: Vec<String>,
    /// (layer, code, readable description)
    pub morph: Option<(String, String, Option<String>)>,
    pub gloss: Option<String>,
    pub translit: Option<String>,
    /// Words in other resources aligned to this one (either direction).
    pub aligned: Vec<Aligned>,
    /// Notes worth reading: footnotes, ketiv/qere, editions, supplied words.
    pub notes: Vec<(String, String)>,
    /// Occurrences of the first Strong's number: (abbrev, count of words).
    pub occurrences: Vec<(String, usize)>,
    /// How a translation renders the first Strong's number: (phrase, count),
    /// most frequent first, and the translation's abbreviation.
    pub renderings: Vec<(String, usize)>,
    pub renderings_source: Option<String>,
    /// All other layer values, raw, for the curious.
    pub details: Vec<(String, String)>,
    /// Entries from installed lexicons (SPEC.md §11).
    pub lexicon: Vec<crate::lexicon::LexEntry>,
}

/// (occurrences per resource, renderings, rendering source): see [`WordStudy`].
pub type StrongsProfile = (Vec<(String, usize)>, Vec<(String, usize)>, Option<String>);

const SHOWN: &[&str] = &[
    "strongs", "lemma", "gloss.en", "translit", "footnote", "oshb.ketiv", "editions", "bsb.supplied", "heading.before", "heading.footnote", "crossref.before", "chapter.intro", "book.name.header", "book.name.long", "book.name.short", "book.name.abbr",
    "paragraph.before", "paragraph", "oshb.paragraph", "lang",
];

/// Lowercase and trim punctuation for counting renderings.
fn phrase_key(words: &[String]) -> String {
    words
        .iter()
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric() && c != '\'' && c != '’').to_lowercase())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

impl Library {
    fn own_ref_of(&self, e: &Entry, pos: i64) -> Result<String> {
        e.verse_at(pos)?.map(|v| v.2.clone()).ok_or_else(|| Error::NotFound(format!("token {pos} is not in a verse")))
    }

    fn aligned_words(&self, key: WordKey, tid: &str, own_ref: &str, values: &[(String, String)]) -> Result<Vec<Aligned>> {
        let e = &self.entries[key.entry];
        let mut out: Vec<WordKey> = Vec::new();
        // forward: this word's alignment values
        for (layer, target_id) in &e.aligns {
            let Some(t) = self.entry_by_id(target_id) else { continue };
            for (_, v) in values.iter().filter(|(l, _)| l == layer) {
                // a dangling alignment is a data error worth seeing: `?`
                let p = self.entries[t].res.pos_of_tid(&resolve_tid(v, own_ref))?;
                out.push(WordKey { entry: t, pos: p });
            }
        }
        // reverse: other resources aligned to this one
        let rel = tid.rsplit_once('!').map(|(_, n)| format!("!{n}"));
        for (xi, x) in self.entries.iter().enumerate() {
            for (layer, target_id) in &x.aligns {
                if *target_id != e.id {
                    continue;
                }
                for (p, _) in x.positions_with(layer, tid, None)? {
                    out.push(WordKey { entry: xi, pos: p });
                }
                // relative values (`!n`) only apply within the same verse ref
                if let Some(rel) = &rel
                    && let Ok(v) = x.res.verse_exact(&x.versification, own_ref)
                    && !v.tokens.is_empty()
                {
                    for (p, _) in x.positions_with(layer, rel, Some((v.first_pos, v.last_pos)))? {
                        out.push(WordKey { entry: xi, pos: p });
                    }
                }
            }
        }
        out.sort();
        out.dedup();
        let mut res = Vec::new();
        for k in out {
            let t = &self.entries[k.entry];
            let text = t.res.tokens(k.pos, k.pos)?.pop().map(|t| t.text).unwrap_or_default();
            res.push(Aligned { key: k, abbrev: t.abbrev.clone(), text, rtl: t.rtl });
        }
        Ok(res)
    }

    /// Occurrence counts and translation renderings of a Strong's number.
    pub fn strongs_profile(&self, s: &str) -> Result<StrongsProfile> {
        let mut occ = Vec::new();
        let mut renderings = Vec::new();
        let mut source = None;
        for e in &self.entries {
            if !e.has_layer("strongs") {
                continue;
            }
            let hits = e.positions_with("strongs", s, None)?;
            if hits.is_empty() {
                continue;
            }
            occ.push((e.abbrev.clone(), hits.len()));
            // renderings from the first translation (not an original-language text)
            if source.is_none() && !matches!(e.language.as_str(), "hbo" | "arc" | "grc" | "he") {
                let mut counts: HashMap<String, usize> = HashMap::new();
                let mut group: Vec<String> = Vec::new();
                let mut last = i64::MIN;
                for (p, text) in hits {
                    if p != last + 1 && !group.is_empty() {
                        *counts.entry(phrase_key(&group)).or_default() += 1;
                        group.clear();
                    }
                    group.push(text);
                    last = p;
                }
                if !group.is_empty() {
                    *counts.entry(phrase_key(&group)).or_default() += 1;
                }
                counts.remove("");
                let mut v: Vec<(String, usize)> = counts.into_iter().collect();
                v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
                renderings = v;
                source = Some(e.abbrev.clone());
            }
        }
        Ok((occ, renderings, source))
    }

    /// Study one word.
    pub fn study(&self, key: WordKey) -> Result<WordStudy> {
        let e = self.entries.get(key.entry).ok_or_else(|| Error::NotFound(format!("no resource {}", key.entry)))?;
        let w = load_words(key.entry, e, key.pos, key.pos)?.pop().ok_or_else(|| Error::NotFound(format!("token {} in {}", key.pos, e.abbrev)))?;
        let own_ref = self.own_ref_of(e, key.pos)?;
        let values: Vec<(String, String)> = w.values.iter().map(|(l, v)| (l.to_string(), v.clone())).collect();
        let get = |l: &str| values.iter().find(|(x, _)| x == l).map(|(_, v)| v.clone());
        let strongs: Vec<String> = values.iter().filter(|(l, _)| l == "strongs").map(|(_, v)| v.clone()).collect();
        let morph = values.iter().find(|(l, _)| l.starts_with("morph.")).map(|(l, c)| (l.clone(), c.clone(), morph::describe(l, c)));
        let aligned = self.aligned_words(key, &w.tid, &own_ref, &values)?;

        let mut notes = Vec::new();
        if get("bsb.supplied").as_deref() == Some("1") {
            notes.push(("Supplied".into(), "Added in English; no corresponding word in the original".into()));
        }
        for (_, v) in values.iter().filter(|(l, _)| l == "footnote") {
            notes.push(("Footnote".into(), v.clone()));
        }
        if get("oshb.ketiv").as_deref() == Some("1") {
            let qere: Vec<String> = e.res.readings(key.pos, key.pos)?.into_iter().filter(|r| r.kind == "qere").flat_map(|r| r.alt).map(|t| t.text).collect();
            let q = if qere.is_empty() { String::new() } else { format!("; read (qere): {}", crate::bidi::isolate(&qere.join(" "))) };
            notes.push(("Ketiv".into(), format!("Written form (ketiv){q}")));
        }
        if w.stream == "qere" {
            notes.push(("Qere".into(), "Marginal reading (qere), read in place of the written text".into()));
        }
        // other accentuations of the words (the WLC's two readings of the Decalogue, say)
        for r in e.res.readings(key.pos, key.pos)?.into_iter().filter(|r| r.kind == "accent" && r.base.iter().any(|t| t.pos == key.pos)) {
            let alt: String = r.alt.iter().map(|t| format!("{}{}", t.text, t.after)).collect();
            notes.push(("Accents".into(), format!("Also read with other accents: {}", crate::bidi::isolate(alt.trim()))));
        }
        let editions: Vec<&str> = values.iter().filter(|(l, _)| l == "editions").map(|(_, v)| v.as_str()).collect();
        if !editions.is_empty() {
            notes.push(("Editions".into(), editions.join(", ")));
        } else if e.has_layer("editions") {
            notes.push(("Editions".into(), "in no listed edition".into()));
        }
        let lang = values.iter().filter(|(l, _)| l == "lang").map(|(_, v)| v.as_str()).next();
        if lang == Some("arc") {
            notes.push(("Language".into(), "Aramaic".into()));
        }

        let lexicon = self.lexicon_entries(&values)?;
        let (occurrences, renderings, renderings_source) = match strongs.first() {
            Some(s) => self.strongs_profile(s)?,
            None => (vec![], vec![], None),
        };
        // a translation's word data may sit on the first of the words that render one original
        // word ("In the beginning"): take the details of the whole run, as the phrase shows it
        let aligned_to: Vec<&(String, String)> = values.iter().filter(|(l, _)| e.aligns.iter().any(|(a, _)| a == l)).collect();
        let mut run_values = values.clone();
        if !aligned_to.is_empty()
            && let Some((first, last, _)) = e.verse_at(key.pos)?.cloned()
        {
            let words = load_words(key.entry, e, first, last)?;
            let same = |x: &crate::passage::Word| {
                x.stream == w.stream && aligned_to.iter().all(|(l, v)| x.get(l) == Some(v.as_str())) && x.values.iter().filter(|(l, _)| e.aligns.iter().any(|(a, _)| a == &**l)).count() == aligned_to.len()
            };
            if let Some(i) = words.iter().position(|x| x.key.pos == key.pos) {
                let start = (0..i).rev().take_while(|&j| same(&words[j])).last().unwrap_or(i);
                let end = (i + 1..words.len()).take_while(|&j| same(&words[j])).last().unwrap_or(i);
                for x in words[start..=end].iter().filter(|x| x.key.pos != key.pos) {
                    for (l, v) in &x.values {
                        if !run_values.iter().any(|(rl, rv)| rl == &**l && rv == v) {
                            run_values.push((l.to_string(), v.clone()));
                        }
                    }
                }
            }
        }
        let details: Vec<(String, String)> = run_values
            .iter()
            .filter(|(l, _)| !SHOWN.contains(&l.as_str()) && !l.starts_with("morph.") && !e.aligns.iter().any(|(a, _)| a == l))
            .map(|(l, v)| {
                // a coded value with its meaning, when the resource gives one (SPEC §3: layer.<id>.value.<value>)
                Ok(match e.res.meta(&format!("layer.{l}.value.{v}"))? {
                    Some(m) => (l.clone(), format!("{v}: {m}")),
                    // fields of a tab-separated value (bsb.other_words), the empty ones left out
                    None if v.contains('\t') => (l.clone(), v.split('\t').filter(|f| !f.is_empty()).collect::<Vec<_>>().join(" · ")),
                    None => (l.clone(), v.clone()),
                })
            })
            .collect::<Result<_>>()?;
        Ok(WordStudy {
            key,
            abbrev: e.abbrev.clone(),
            rtl: e.rtl,
            lemma: get("lemma"),
            gloss: get("gloss.en"),
            translit: get("translit"),
            text: w.text,
            tid: w.tid,
            own_ref,
            strongs,
            morph,
            aligned,
            notes,
            occurrences,
            renderings,
            renderings_source,
            details,
            lexicon,
        })
    }
}
