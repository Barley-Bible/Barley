//! An answer checked against the sources it was given.

use barley_core::sheaf_refs;

use crate::retrieve::Context;

/// Where a quotation in an answer was found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuoteFound {
    /// in a source the sentence cites
    Cited(usize),
    /// only in a source the sentence doesn't cite
    Other(usize),
    /// in no source: the model's own wording, or another version's
    Nowhere,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Quote {
    pub text: String,
    pub found: QuoteFound,
}

/// One sentence of an answer.
#[derive(Debug, Clone, PartialEq)]
pub struct Sentence {
    /// as written, citations included
    pub text: String,
    /// the sources it cites that exist
    pub cites: Vec<usize>,
    /// numbers it cites that no source has (an error, D6)
    pub bad: Vec<usize>,
    /// resources it names that it doesn't cite (by abbreviation), when it
    /// cites something: "Barnes says … [4]" where [4] is Wesley
    pub misnamed: Vec<String>,
    pub quotes: Vec<Quote>,
    /// The share of the sentence's words found in what it cites (`None`
    /// when it cites nothing): a low share means it says more than its
    /// sources, or cites the wrong one.
    pub support: Option<f32>,
    /// The most of its words found in one source it doesn't cite, and
    /// which: a sentence much better supported elsewhere is likely miscited.
    pub elsewhere: Option<(usize, f32)>,
}

impl Sentence {
    pub fn cited(&self) -> bool {
        !self.cites.is_empty()
    }

    /// Nothing wrong found: it cites, every citation resolves, it names no
    /// work it doesn't cite, and its quotations are in what it cites.
    pub fn sound(&self) -> bool {
        self.cited() && self.bad.is_empty() && self.misnamed.is_empty() && self.quotes.iter().all(|q| matches!(q.found, QuoteFound::Cited(_)))
    }

    /// Cited, but with too few of its words in what it cites
    /// ([`WEAK_SUPPORT`]): worth asking a model whether the sources say it
    /// ([`crate::verify_prompt`]). Judging only these sentences caught 7 of
    /// the 8 wrong Qwen answers in the spike while judging a third of the
    /// sentences (Gemma's: 6 of 176).
    pub fn weakly_supported(&self) -> bool {
        self.support.is_some_and(|s| s < WEAK_SUPPORT)
    }
}

/// Below this share of its words in what it cites, a sentence is
/// [`Sentence::weakly_supported`].
pub const WEAK_SUPPORT: f32 = 0.6;

#[derive(Debug, Clone, PartialEq)]
pub struct Checked {
    pub sentences: Vec<Sentence>,
    /// it said the sources don't answer
    pub declined: bool,
}

impl Checked {
    /// Every source cited, in order, once.
    pub fn cited(&self) -> Vec<usize> {
        let mut v: Vec<usize> = self.sentences.iter().flat_map(|s| s.cites.iter().copied()).collect();
        v.sort_unstable();
        v.dedup();
        v
    }

    pub fn bad_citations(&self) -> Vec<usize> {
        self.sentences.iter().flat_map(|s| s.bad.iter().copied()).collect()
    }

    pub fn uncited(&self) -> usize {
        self.sentences.iter().filter(|s| !s.cited()).count()
    }

    /// Strict mode: only the sentences with nothing wrong found. `None`
    /// when none are left.
    pub fn strict(&self) -> Option<String> {
        let kept: Vec<&str> = self.sentences.iter().filter(|s| s.sound()).map(|s| s.text.as_str()).collect();
        (!kept.is_empty()).then(|| kept.join(" "))
    }
}

/// Words that talk about the sources rather than say what they say (stemmed
/// as `terms` stems them).
const META: &[&str] = &[
    "bible", "text", "verse", "passage", "chapter", "commentary", "commentarie", "commentator", "note", "noted", "source", "state", "stated", "say", "said",
    "explain", "explained", "describe", "described", "suggest", "argue", "mention", "according", "indicate", "clarifie", "clarify", "interpret", "interpretation",
    "refer", "directly", "explicitly", "addresse", "address", "translate", "translation", "word", "term", "define", "defined",
];

/// Check an answer against the sources it was given.
pub fn check(answer: &str, ctx: &Context) -> Checked {
    let names = names(ctx);
    let norm_sources: Vec<String> = ctx.sources.iter().map(|s| normalise(&s.text)).collect();
    let vocab: Vec<_> = ctx.sources.iter().map(|s| crate::excerpt::vocabulary(&s.text)).collect();
    let mut framing: std::collections::HashSet<String> = crate::excerpt::vocabulary(&ctx.about());
    for s in &ctx.sources {
        framing.extend(crate::excerpt::vocabulary(&s.title));
        framing.extend(crate::excerpt::vocabulary(&s.abbrev));
    }
    let mut sentences = Vec::new();
    for raw in split_sentences(answer) {
        let (cited_nums, _) = citations(&raw);
        let mut cites = Vec::new();
        let mut bad = Vec::new();
        for n in cited_nums {
            if ctx.source(n).is_some() {
                if !cites.contains(&n) {
                    cites.push(n);
                }
            } else if !bad.contains(&n) {
                bad.push(n);
            }
        }
        let words = word_list(&strip_citations(&raw));
        let cited_res: Vec<&str> = cites.iter().filter_map(|&n| ctx.source(n)).map(|s| s.abbrev.as_str()).collect();
        let mut misnamed = Vec::new();
        if !cites.is_empty() {
            for (abbrev, forms) in &names {
                let named = forms.iter().any(|f| match f {
                    Name::Exact(a) => raw.split(|c: char| !c.is_alphanumeric()).any(|w| w == a),
                    Name::Words(ws) => contains_seq(&words, ws),
                });
                if named && !cited_res.contains(&abbrev.as_str()) && !misnamed.contains(abbrev) {
                    misnamed.push(abbrev.clone());
                }
            }
        }
        let quotes = quotations(&raw)
            .into_iter()
            .map(|q| {
                let nq = normalise(&q);
                let in_source = |n: usize| norm_sources.get(n - 1).is_some_and(|t| t.contains(&nq));
                let found = if let Some(&n) = cites.iter().find(|&&n| in_source(n)) {
                    QuoteFound::Cited(n)
                } else if let Some(n) = (1..=ctx.sources.len()).find(|&n| in_source(n)) {
                    QuoteFound::Other(n)
                } else {
                    QuoteFound::Nowhere
                };
                Quote { text: q, found }
            })
            .collect();
        // the claim's own words: not the works' names, the passage or words
        // about sources ("commentary", "explains"), which no source contains
        let claim: Vec<String> = crate::excerpt::terms(&strip_citations(&raw)).into_iter().filter(|t| !framing.contains(t) && !META.contains(&t.as_str())).collect();
        let support = (!cites.is_empty()).then(|| {
            let mut v = std::collections::HashSet::new();
            for &n in &cites {
                v.extend(vocab[n - 1].iter().cloned());
            }
            crate::excerpt::covered(&claim, &v)
        });
        let elsewhere = (1..=ctx.sources.len())
            .filter(|n| !cites.contains(n))
            .map(|n| (n, crate::excerpt::covered(&claim, &vocab[n - 1])))
            .max_by(|a, b| a.1.total_cmp(&b.1));
        sentences.push(Sentence { text: raw, cites, bad, misnamed, quotes, support, elsewhere });
    }
    let lower = answer.to_lowercase().replace('\u{2019}', "'");
    let declined = ["don't answer", "do not answer", "doesn't answer", "does not answer", "cannot be answered", "can't be answered"].iter().any(|p| lower.contains(p));
    Checked { sentences, declined }
}

/// Where the model has begun writing a sentence (of some length) it has
/// already written: the byte to cut at, when `text` has just finished one.
/// Small models loop; the engine stops there.
pub fn repeats(text: &str) -> Option<usize> {
    let body = text.trim_end();
    if !body.ends_with(['.', '!', '?']) || body.len() < 2 {
        return None;
    }
    let start = body[..body.len() - 1].rfind(['.', '!', '?', '\n']).map_or(0, |i| i + 1);
    let last = body[start..].trim();
    (last.len() >= 30 && body[..start].contains(last)).then_some(start)
}

/// Sentences, with citations written after the full stop ("… works. [1]")
/// kept with the sentence before.
fn split_sentences(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in text.lines() {
        let chars: Vec<(usize, char)> = line.char_indices().collect();
        let mut start = 0;
        for (k, &(_, c)) in chars.iter().enumerate() {
            if !matches!(c, '.' | '!' | '?') {
                continue;
            }
            // closing quotes and brackets stay with the sentence
            let mut j = k + 1;
            while j < chars.len() && matches!(chars[j].1, '"' | '\u{201d}' | '\'' | '\u{2019}' | ')') {
                j += 1;
            }
            if j >= chars.len() || !chars[j].1.is_whitespace() {
                continue;
            }
            let next = chars[j..].iter().find(|(_, c)| !c.is_whitespace()).map(|&(_, c)| c);
            if next.is_some_and(|c| c.is_uppercase() || matches!(c, '[' | '"' | '\u{201c}' | '*')) {
                let end = chars.get(j).map_or(line.len(), |&(b, _)| b);
                push_sentence(&mut out, &line[start..end]);
                start = end;
            }
        }
        push_sentence(&mut out, &line[start..]);
    }
    out
}

fn push_sentence(out: &mut Vec<String>, s: &str) {
    let s = s.trim();
    if s.is_empty() {
        return;
    }
    // leading citations belong to the sentence before
    let lead_len = leading_citations(s);
    if lead_len > 0
        && let Some(prev) = out.last_mut()
    {
        prev.push(' ');
        prev.push_str(s[..lead_len].trim());
        let rest = s[lead_len..].trim();
        if !rest.is_empty() {
            out.push(rest.to_string());
        }
        return;
    }
    out.push(s.to_string());
}

/// Bytes of citation markers ("[1][2] ", "[3]–[11]") at the start.
fn leading_citations(s: &str) -> usize {
    let mut i = 0;
    loop {
        let rest = &s[i..];
        let t = rest.trim_start();
        let skipped = rest.len() - t.len();
        if let Some(close) = t.strip_prefix('[').and_then(|r| r.find(']')) {
            let inner = &t[1..=close];
            if !inner.is_empty() && inner.chars().all(|c| c.is_ascii_digit() || matches!(c, ',' | ' ' | '-' | '\u{2013}')) {
                i += skipped + close + 2;
                continue;
            }
        }
        if let Some(r) = t.strip_prefix('\u{2013}').or_else(|| t.strip_prefix('-'))
            && r.starts_with('[')
        {
            i += skipped + (t.len() - r.len());
            continue;
        }
        return i;
    }
}

/// The source numbers a sentence cites: `[2]`, `[1][3]`, `[1, 3]`, `[3-5]`,
/// `[3]–[5]`. Also returns the byte ranges of the markers.
fn citations(s: &str) -> (Vec<usize>, Vec<(usize, usize)>) {
    let mut nums = Vec::new();
    let mut spans = Vec::new();
    let mut last_end: Option<(usize, usize)> = None; // (end byte, last number)
    let mut i = 0;
    while let Some(open) = s[i..].find('[') {
        let open = i + open;
        let Some(close) = s[open..].find(']') else { break };
        let close = open + close;
        let inner = &s[open + 1..close];
        i = close + 1;
        if inner.is_empty() || !inner.chars().all(|c| c.is_ascii_digit() || matches!(c, ',' | ' ' | '-' | '\u{2013}')) {
            continue;
        }
        let mut first_here = None;
        let before = nums.len();
        for part in inner.split(',') {
            let part = part.trim();
            let range = part.split_once(['-', '\u{2013}']);
            match range {
                Some((a, b)) => {
                    if let (Ok(a), Ok(b)) = (a.trim().parse::<usize>(), b.trim().parse::<usize>())
                        && a <= b
                        && b - a < 50
                    {
                        first_here.get_or_insert(a);
                        nums.extend(a..=b);
                    }
                }
                None => {
                    if let Ok(n) = part.parse::<usize>() {
                        first_here.get_or_insert(n);
                        nums.push(n);
                    }
                }
            }
        }
        // "[3]–[11]": a range written across two markers
        if let (Some((end, prev)), Some(first)) = (last_end, first_here) {
            let between = s[end..open].trim();
            if (between == "\u{2013}" || between == "-") && prev < first && first - prev < 50 {
                nums.splice(before..before, prev + 1..first);
            }
        }
        if let Some(&n) = nums.last() {
            last_end = Some((close + 1, n));
        }
        spans.push((open, close + 1));
    }
    (nums, spans)
}

/// A piece of a sentence as the reader sees it: words, or part of a
/// citation mark standing for one source, to tap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Part {
    Text(String),
    /// "[2]", or in a mark citing several, the part for one: "[1, " and "3]"
    Cite { n: usize, text: String },
}

/// A sentence in pieces: each citation mark split into a part per number
/// it shows (`[1, 3]` is "[1, " for 1 and "3]" for 3), the rest as written.
pub fn cited_parts(s: &str) -> Vec<Part> {
    let mut out = Vec::new();
    let mut at = 0;
    for (a, b) in citations(s).1 {
        if a > at {
            out.push(Part::Text(s[at..a].to_string()));
        }
        // the numbers shown in the mark, by where they start and end
        let mark = &s[a..b];
        let mut nums: Vec<(usize, usize)> = Vec::new();
        for (i, c) in mark.char_indices() {
            if c.is_ascii_digit() {
                match nums.last_mut() {
                    Some(last) if last.1 == i => last.1 = i + 1,
                    _ => nums.push((i, i + 1)),
                }
            }
        }
        for (k, &(from, to)) in nums.iter().enumerate() {
            let start = if k == 0 { 0 } else { from };
            let stop = nums.get(k + 1).map_or(mark.len(), |next| next.0);
            if let Ok(n) = mark[from..to].parse() {
                out.push(Part::Cite { n, text: mark[start..stop].to_string() });
            }
        }
        at = b;
    }
    if at < s.len() {
        out.push(Part::Text(s[at..].to_string()));
    }
    out
}

/// A sentence without its citation marks.
pub fn without_citations(s: &str) -> String {
    strip_citations(s).replace(" .", ".").replace("  ", " ")
}

fn strip_citations(s: &str) -> String {
    let (_, spans) = citations(s);
    let mut out = String::new();
    let mut at = 0;
    for (a, b) in spans {
        out.push_str(&s[at..a]);
        at = b;
    }
    out.push_str(&s[at..]);
    out
}

/// Quotations of four words or more, in straight or curly double quotes.
fn quotations(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let close = match chars[i] {
            '"' => '"',
            '\u{201c}' => '\u{201d}',
            _ => {
                i += 1;
                continue;
            }
        };
        let Some(len) = chars[i + 1..].iter().position(|&c| c == close) else { break };
        let q: String = chars[i + 1..i + 1 + len].iter().collect();
        if q.split_whitespace().count() >= 4 {
            out.push(q.trim().to_string());
        }
        i += len + 2;
    }
    out
}

/// Lower case, letters and digits only, one space between words: so
/// quotation marks, punctuation and spacing don't hide a match.
fn normalise(s: &str) -> String {
    word_list(s).join(" ")
}

fn word_list(s: &str) -> Vec<String> {
    s.replace(['\u{2019}', '\''], "")
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(|w| w.to_lowercase())
        .collect()
}

fn contains_seq(words: &[String], seq: &[String]) -> bool {
    !seq.is_empty() && words.windows(seq.len()).any(|w| w == seq)
}

/// How a resource may be named in an answer.
enum Name {
    /// its abbreviation, as a word, case and all ("KJV", "Wesley")
    Exact(String),
    /// words of its title (lower case, possessives dropped)
    Words(Vec<String>),
}

/// Words in titles that name nothing in particular.
const GENERIC: &[&str] = &[
    "the", "of", "on", "and", "a", "an", "to", "notes", "note", "bible", "commentary", "commentaries", "version", "standard", "new", "old", "testament", "whole",
    "concise", "authorized", "authorised", "king", "holy", "english", "revised", "american", "translation", "edition", "complete", "exposition", "critical",
    "explanatory", "family", "study", "literal", "modern", "world", "works", "scriptures", "scripture", "book", "books", "treasury", "dictionary",
];

/// For each resource in the sources (once, by abbreviation), how it may be
/// named: its abbreviation; the distinctive words of its title (names, not
/// "Bible" or "Commentary", nor a Bible book like "James"); the title
/// without parentheses, and its first two words ("King James", "Matthew
/// Henry"), when it is longer.
fn names(ctx: &Context) -> Vec<(String, Vec<Name>)> {
    let mut out: Vec<(String, Vec<Name>)> = Vec::new();
    for s in &ctx.sources {
        if out.iter().any(|(a, _)| a == &s.abbrev) {
            continue;
        }
        let mut forms = Vec::new();
        if s.abbrev.chars().count() >= 2 && s.abbrev.chars().any(char::is_alphabetic) {
            forms.push(Name::Exact(s.abbrev.clone()));
        }
        let mut plain = String::new();
        let mut depth = 0;
        for c in s.title.chars() {
            match c {
                '(' => depth += 1,
                ')' => depth -= 1,
                _ if depth == 0 => plain.push(c),
                _ => {}
            }
        }
        let words = word_list(&plain);
        let originals: Vec<&str> = plain.split_whitespace().collect();
        for (w, orig) in words.iter().zip(originals.iter()) {
            let capital = orig.chars().next().is_some_and(char::is_uppercase);
            let is_book = sheaf_refs::book(w).is_some();
            if capital && w.len() >= 3 && !GENERIC.contains(&w.as_str()) && !is_book {
                forms.push(Name::Words(vec![w.clone()]));
            }
        }
        if words.len() >= 3 {
            forms.push(Name::Words(words[..2].to_vec()));
        }
        if words.len() >= 2 {
            forms.push(Name::Words(words.clone()));
        }
        out.push((s.abbrev.clone(), forms));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn citations_come_apart_into_numbers_to_tap() {
        let t = |x: &str| Part::Text(x.into());
        let c = |n, x: &str| Part::Cite { n, text: x.into() };
        assert_eq!(cited_parts("Love is kind [1][2]."), vec![t("Love is kind "), c(1, "[1]"), c(2, "[2]"), t(".")]);
        assert_eq!(cited_parts("He rose [1, 3-5]"), vec![t("He rose "), c(1, "[1, "), c(3, "3-"), c(5, "5]")]);
        assert_eq!(cited_parts("Not a citation [note] or [a1]."), vec![t("Not a citation [note] or [a1].")]);
        assert_eq!(cited_parts(""), vec![]);
    }

    #[test]
    fn sentences_and_trailing_citations() {
        let s = split_sentences("Love is patient [1]. It is kind [1][2]! Works follow. [3][4] Faith works [2].\nThe sources here don\u{2019}t answer that.");
        assert_eq!(s, ["Love is patient [1].", "It is kind [1][2]!", "Works follow. [3][4]", "Faith works [2].", "The sources here don\u{2019}t answer that."]);
        // abbreviations and verse numbers inside a sentence don't split it
        assert_eq!(split_sentences("See Num. 21:8 and v. 9 [3]."), ["See Num. 21:8 and v. 9 [3]."]);
    }

    #[test]
    fn citation_forms() {
        assert_eq!(citations("a [2] b [1][3] c [4, 5] d [6-7]").0, [2, 1, 3, 4, 5, 6, 7]);
        assert_eq!(citations("[3]\u{2013}[6]").0, [3, 4, 5, 6]);
        assert_eq!(citations("the [Messiah] said [x] [10]").0, [10]);
        assert_eq!(strip_citations("Love is kind [1][2]."), "Love is kind .");
    }

    #[test]
    fn quotations_of_four_words() {
        assert_eq!(quotations("He said \u{201c}you must be born again\u{201d} and \"staff of life\" [1]."), ["you must be born again"]);
    }

    #[test]
    fn a_looping_model_is_caught() {
        let t = "God gave His Son to the whole world [1]. The world was lost. God gave His Son to the whole world [1].";
        let cut = repeats(t).unwrap();
        assert_eq!(&t[..cut], "God gave His Son to the whole world [1]. The world was lost.");
        assert_eq!(repeats("God gave His Son to the whole world [1]. The world was lost."), None);
        assert_eq!(repeats("Short. Short."), None, "a short sentence may come twice");
    }
}
