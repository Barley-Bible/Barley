//! How a note's text is shown: light Markdown and Bible references
//! (PLAN.md D31).
//!
//! Notes are stored as the plain text the user typed. When shown:
//! - a line starting `# ` is a heading, `- ` or `* ` a bullet;
//! - `**bold**` and `*italic*` (or `_italic_`) style their words;
//! - references such as `John 3:16`, `1 Cor 13:4-7` or `Ps 23:1` become
//!   links to the verse. A word only counts as a book if it names one
//!   (no guessing), and lowercase words of one or two letters ("is 3:4")
//!   are not taken for books.

use crate::{Place, parse_place};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
    Text,
    Heading,
    Bullet,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    /// The verse a reference points at.
    pub place: Option<Place>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub kind: LineKind,
    pub spans: Vec<Span>,
}

/// The note's text as lines of styled spans, with references linked.
pub fn format(text: &str) -> Vec<Line> {
    text.lines()
        .map(|line| {
            let (kind, rest) = if let Some(r) = line.strip_prefix("# ") {
                (LineKind::Heading, r.trim_start_matches('#').trim_start())
            } else if let Some(r) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) {
                (LineKind::Bullet, r)
            } else {
                (LineKind::Text, line)
            };
            Line { kind, spans: inline(rest).into_iter().flat_map(link).collect() }
        })
        .collect()
}

/// Split on `**`, `*` and `_` markers into styled spans. A marker with no
/// partner later in the line is kept as text.
fn inline(s: &str) -> Vec<Span> {
    let mut out: Vec<Span> = vec![];
    let (mut bold, mut italic) = (false, false);
    let mut cur = String::new();
    let mut rest = s;
    let push = |out: &mut Vec<Span>, cur: &mut String, bold: bool, italic: bool| {
        if !cur.is_empty() {
            out.push(Span { text: std::mem::take(cur), bold, italic, place: None });
        }
    };
    while let Some(c) = rest.chars().next() {
        if rest.starts_with("**") && (bold || rest[2..].contains("**")) {
            push(&mut out, &mut cur, bold, italic);
            bold = !bold;
            rest = &rest[2..];
        } else if (c == '*' || c == '_') && (italic || rest[1..].contains(c)) && !is_inner_underscore(&cur, rest, c) {
            push(&mut out, &mut cur, bold, italic);
            italic = !italic;
            rest = &rest[1..];
        } else {
            cur.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    push(&mut out, &mut cur, bold, italic);
    out
}

/// `snake_case` words keep their underscores.
fn is_inner_underscore(before: &str, rest: &str, c: char) -> bool {
    c == '_' && before.chars().last().is_some_and(char::is_alphanumeric) && rest[1..].chars().next().is_some_and(char::is_alphanumeric)
}

/// Split a span where it holds Bible references.
fn link(span: Span) -> Vec<Span> {
    let s = span.text.as_str();
    let mut out = vec![];
    let mut done = 0;
    for (start, end, place) in references(s) {
        if start > done {
            out.push(Span { text: s[done..start].to_string(), place: None, ..span.clone() });
        }
        out.push(Span { text: s[start..end].to_string(), place: Some(place), ..span.clone() });
        done = end;
    }
    if done < s.len() {
        out.push(Span { text: s[done..].to_string(), place: None, ..span });
    }
    out
}

/// References in a string: (start, end, place). Each is a book name (one to
/// three words, maybe a leading number) then `chapter:verse`, optionally
/// `-verse` or `–verse`.
pub fn references(s: &str) -> Vec<(usize, usize, Place)> {
    let b = s.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    while i < b.len() {
        // a chapter:verse at i
        let Some(cv_end) = chapter_verse(b, i) else {
            i += 1;
            continue;
        };
        if i > 0 && b[i - 1].is_ascii_digit() {
            i += 1;
            continue;
        }
        let mut end = cv_end;
        // a verse range
        for dash in ["-", "–"] {
            if s[end..].starts_with(dash) {
                let after = end + dash.len();
                let n = b[after..].iter().take_while(|c| c.is_ascii_digit()).count();
                if n > 0 {
                    end = after + n;
                }
            }
        }
        // the book: try the longest run of up to three words before it
        let words = words_before(s, i);
        let found = words.iter().find_map(|&ws| {
            let name = s[ws..i].trim();
            let first = name.split_whitespace().next().unwrap_or("");
            let lowercase_short = name.chars().all(|c| c.is_lowercase() || c.is_whitespace()) && name.chars().filter(|c| c.is_alphabetic()).count() <= 2;
            if name.is_empty() || lowercase_short || first.chars().all(|c| c.is_ascii_digit()) && name.split_whitespace().count() == 1 {
                return None;
            }
            parse_place(&s[ws..cv_end]).ok().filter(|p| p.verse.is_some()).map(|p| (ws, p))
        });
        if let Some((ws, place)) = found
            && out.last().is_none_or(|(_, e, _)| *e <= ws)
        {
            out.push((ws, end, place));
            i = end;
        } else {
            i = cv_end;
        }
    }
    out
}

/// `12:34` at i: where it ends.
fn chapter_verse(b: &[u8], i: usize) -> Option<usize> {
    let c = b[i..].iter().take_while(|c| c.is_ascii_digit()).count();
    if c == 0 || b.get(i + c) != Some(&b':') {
        return None;
    }
    let v = b[i + c + 1..].iter().take_while(|c| c.is_ascii_digit()).count();
    (v > 0).then_some(i + c + 1 + v)
}

/// Starts of the last one, two and three words before `i` (longest first),
/// each word letters (and dots), or a leading 1–3 number.
fn words_before(s: &str, i: usize) -> Vec<usize> {
    let mut starts = vec![];
    let mut j = s[..i].trim_end().len();
    if j == i {
        // the book must be followed by a space
        return starts;
    }
    for _ in 0..3 {
        let word_start = s[..j].rfind(|c: char| !(c.is_alphanumeric() || c == '.')).map_or(0, |k| k + s[k..].chars().next().map_or(1, char::len_utf8));
        if word_start == j {
            break;
        }
        starts.push(word_start);
        if word_start == 0 || !s[..word_start].ends_with(' ') {
            break;
        }
        j = word_start - 1;
    }
    starts.reverse();
    starts
}

#[cfg(test)]
mod tests {
    use super::*;

    fn refs(s: &str) -> Vec<(String, String)> {
        references(s).into_iter().map(|(a, b, p)| (s[a..b].to_string(), p.label())).collect()
    }

    #[test]
    fn finds_references() {
        assert_eq!(refs("See John 3:16 and 1 Cor 13:4-7."), [("John 3:16".into(), "John 3:16".into()), ("1 Cor 13:4-7".into(), "1 Corinthians 13:4".into())]);
        assert_eq!(refs("Song of Solomon 2:4, Ps 23:1–3"), [("Song of Solomon 2:4".into(), "Song of Songs 2:4".into()), ("Ps 23:1–3".into(), "Psalms 23:1".into())]);
        assert_eq!(refs("(cf. Rom 8:28)"), [("Rom 8:28".into(), "Romans 8:28".into())]);
        assert!(refs("is 3:4, at 10:30 pm, ratio 16:9, Nope 3:16").is_empty(), "{:?}", refs("is 3:4, at 10:30 pm, ratio 16:9, Nope 3:16"));
        assert_eq!(refs("john 3:16"), [("john 3:16".into(), "John 3:16".into())], "typed in lowercase");
        assert!(refs("John3:16").is_empty(), "the book is followed by a space");
    }

    #[test]
    fn light_markdown() {
        let l = format("# Grace\n- **saved** through *faith*, see Eph 2:8\nplain snake_case text");
        assert_eq!(l[0].kind, LineKind::Heading);
        assert_eq!(l[0].spans[0].text, "Grace");
        assert_eq!(l[1].kind, LineKind::Bullet);
        let s: Vec<(&str, bool, bool, bool)> = l[1].spans.iter().map(|s| (s.text.as_str(), s.bold, s.italic, s.place.is_some())).collect();
        assert_eq!(s, [("saved", true, false, false), (" through ", false, false, false), ("faith", false, true, false), (", see ", false, false, false), ("Eph 2:8", false, false, true)]);
        assert_eq!(l[2].spans.len(), 1, "an inner underscore is text: {:?}", l[2].spans);
        assert_eq!(format("2 * 3 = 6")[0].spans[0].text, "2 * 3 = 6", "a lone marker is text");
    }
}
