//! Long commentary notes cut down to what bears on the question.
//!
//! The spike cut sections at a fixed length, and once cut off the very
//! words that answered the question (JFB on Rev 20:2, "a thousand implies
//! perfection", came after the cut). An excerpt keeps the note's opening
//! sentence, then the sentences that mention the question's words, in their
//! order, and marks each gap with " … ".

/// Words too common to tell sentences apart.
const STOP: &[&str] = &[
    "about", "above", "after", "again", "against", "also", "because", "been", "before", "being", "between", "both", "could", "does", "doing", "down", "during",
    "each", "from", "further", "have", "having", "here", "into", "itself", "just", "more", "most", "much", "only", "other", "over", "same", "should", "some",
    "such", "than", "that", "their", "them", "then", "there", "these", "they", "this", "those", "through", "under", "until", "very", "were", "what", "when",
    "where", "which", "while", "whom", "whose", "with", "would", "your", "yours", "said", "says", "mean", "means", "meant", "verse", "verses", "passage",
    "text", "here", "will", "shall", "unto", "upon", "thee", "thou", "thine", "into",
];

/// A word too common to look for ("other", or "others" once stemmed).
pub(crate) fn common(w: &str) -> bool {
    STOP.contains(&w)
}

/// The question's words worth looking for: lower case, four letters or
/// more, not common words, a plural's final "s" dropped.
pub fn terms(question: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for w in question.split(|c: char| !c.is_alphanumeric() && c != '\'') {
        let w = w.trim_matches('\'').to_lowercase();
        let w = w.strip_suffix("'s").unwrap_or(&w).to_string();
        if w.chars().count() < 4 || STOP.contains(&w.as_str()) {
            continue;
        }
        let w = stem(&w);
        if !out.contains(&w) {
            out.push(w);
        }
    }
    out
}

pub(crate) fn stem(w: &str) -> String {
    if w.len() >= 4 && w.ends_with('s') && !w.ends_with("ss") && !w.ends_with("us") { w[..w.len() - 1].to_string() } else { w.to_string() }
}

/// How many of `terms` a piece of text mentions (each counted once).
pub(crate) fn score(text: &str, terms: &[String]) -> usize {
    if terms.is_empty() {
        return 0;
    }
    let words: Vec<String> = text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(|w| stem(&w.to_lowercase())).collect();
    terms.iter().filter(|t| words.iter().any(|w| w == *t)).count()
}

/// Every word of a text, as [`terms`] would have it, for [`covered`].
pub(crate) fn vocabulary(text: &str) -> std::collections::HashSet<String> {
    text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(|w| stem(&w.to_lowercase())).collect()
}

/// The share of `terms` found in `vocab`, a word matching when it is the
/// same or shares its first five letters ("justified" and "justify",
/// "neighbor" and "neighbour").
pub(crate) fn covered(terms: &[String], vocab: &std::collections::HashSet<String>) -> f32 {
    if terms.is_empty() {
        return 1.0;
    }
    let prefix = |w: &str| w.chars().take(5).collect::<String>();
    let prefixes: std::collections::HashSet<String> = vocab.iter().filter(|w| w.chars().count() >= 5).map(|w| prefix(w)).collect();
    let found = terms.iter().filter(|t| vocab.contains(*t) || t.chars().count() >= 5 && prefixes.contains(&prefix(t))).count();
    found as f32 / terms.len() as f32
}

/// Sentences, each with its end punctuation and following space.
fn sentences(text: &str) -> Vec<&str> {
    let b = text.as_bytes();
    let mut out = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        // ". " followed by something that starts a sentence; "--" starts a
        // new comment in the old commentaries (lemma--comment)
        let end = matches!(c, b'.' | b'?' | b'!' | b';') && i + 1 < b.len() && b[i + 1] == b' ' && i + 2 < b.len() && !b[i + 2].is_ascii_lowercase();
        if end {
            out.push(&text[start..=i + 1]);
            start = i + 2;
            i += 2;
            continue;
        }
        i += 1;
    }
    if start < text.len() {
        out.push(&text[start..]);
    }
    out
}

/// A sentence shorter than this is taken for a headword.
const LEMMA: usize = 40;

/// At most `max` bytes of `text`: all of it if it fits; otherwise its first
/// sentences (up to a third of `max`), then the sentences mentioning most of
/// `terms`, then more of the opening, all in their order, with " … " where
/// something was left out. Cut at a word, never
/// inside one, when even one sentence is too long.
pub fn excerpt(text: &str, max: usize, terms: &[String]) -> String {
    let text = text.trim();
    if text.len() <= max {
        return text.to_string();
    }
    let ss = sentences(text);
    let mut keep = vec![false; ss.len()];
    let gap = " … ";
    let mut used = 0usize;
    let cost = |keep: &[bool], i: usize, len: usize| {
        // a gap mark before it unless it follows a kept sentence
        len + if i > 0 && !keep[i - 1] { gap.len() } else { 0 }
    };
    // the opening sentence says what the note is about
    if let Some(first) = ss.first() {
        if first.len() <= max {
            keep[0] = true;
            used += first.len();
        } else {
            return format!("{}{}", cut_at_word(first, max.saturating_sub(gap.len())), gap.trim_end());
        }
    }
    // the opening, up to a third of the room: a note usually says its main
    // point first
    let mut next = 1;
    while next < ss.len() {
        let c = ss[next].len();
        if used + c > max / 3 {
            break;
        }
        keep[next] = true;
        used += c;
        next += 1;
    }
    // the sentences mentioning most of the terms, then the earlier
    let mut order: Vec<usize> = (1..ss.len()).filter(|&i| score(ss[i], terms) > 0).collect();
    order.sort_by_key(|&i| (std::cmp::Reverse(score(ss[i], terms)), i));
    for i in order {
        if keep[i] {
            continue;
        }
        // a short one is a headword ("Be born again."): its comment follows
        let take: Vec<usize> = if ss[i].len() < LEMMA && i + 1 < ss.len() && !keep[i + 1] { vec![i, i + 1] } else { vec![i] };
        let c = cost(&keep, i, take.iter().map(|&k| ss[k].len()).sum());
        if used + c + gap.len() <= max {
            for k in take {
                keep[k] = true;
            }
            used += c;
        }
    }
    // then the opening read on, as far as there is room (never a stray
    // sentence from the middle, which reads as a fragment)
    for i in 1..ss.len() {
        if keep[i] {
            continue;
        }
        let c = cost(&keep, i, ss[i].len());
        if used + c + gap.len() > max {
            break;
        }
        keep[i] = true;
        used += c;
    }
    let mut out = String::new();
    for (i, s) in ss.iter().enumerate() {
        if keep[i] {
            if i > 0 && !keep[i - 1] {
                if out.ends_with(' ') {
                    out.pop();
                }
                out.push_str(gap);
            }
            out.push_str(s.trim_end());
            out.push(' ');
        }
    }
    let mut out = out.trim_end().to_string();
    if !keep.last().copied().unwrap_or(true) {
        out.push_str(gap.trim_end());
    }
    out
}

fn cut_at_word(s: &str, max: usize) -> &str {
    let mut end = max.min(s.len());
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    match s[..end].rfind(' ') {
        Some(i) if i > 0 => &s[..i],
        _ => &s[..end],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terms_leave_out_common_words() {
        assert_eq!(terms("Are the thousand years to be taken literally?"), ["thousand", "year", "taken", "literally"]);
        assert_eq!(terms("What does Satan's question mean?"), ["satan", "question"]);
        // "days" finds "day"; a name like "Jesus" or "Moses" stays whole
        assert_eq!(terms("Were the days of creation ordinary days?"), ["day", "creation", "ordinary"]);
        assert_eq!(score("first day--a natural day", &terms("ordinary days")), 1);
        assert_eq!(terms("Jesus and Moses"), ["jesus", "mose"]);
    }

    #[test]
    fn short_text_is_kept_whole() {
        assert_eq!(excerpt("  One. Two.  ", 100, &[]), "One. Two.");
    }

    #[test]
    fn the_sentences_that_answer_are_kept() {
        let note = "Satan bound. The key of the bottomless pit is now in other hands. The chain was great. \
                    As seven implies universality, so a thousand implies perfection. Others count the years one by one.";
        let t = terms("Are the thousand years to be taken literally?");
        let e = excerpt(note, 110, &t);
        assert!(e.starts_with("Satan bound."), "{e}");
        assert!(e.contains("a thousand implies perfection."), "{e}");
        assert!(e.contains(" … "), "the gap is marked: {e}");
        assert!(e.len() <= 110, "{} > 110: {e}", e.len());
    }

    #[test]
    fn a_long_first_sentence_is_cut_at_a_word() {
        let e = excerpt("Everything in this one sentence goes on and on without a stop", 30, &[]);
        assert!(e.len() <= 30 && e.ends_with('…'), "{e}");
        assert!(!e.contains("withou "), "{e}");
    }
}
