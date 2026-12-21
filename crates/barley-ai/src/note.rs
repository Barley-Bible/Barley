//! An answer kept as a note (D34): the question as its title, the answer
//! with its checks' marks, and the sources its numbers stand for.

use crate::{Checked, Context, Sentence};

/// The longest title a saved answer gets, in characters.
const TITLE_MAX: usize = 100;

/// Why the checks marked a sentence, in a few words; None when they didn't.
pub fn marked(s: &Sentence) -> Option<&'static str> {
    if !s.bad.is_empty() {
        Some("cites a source that isn't there")
    } else if !s.misnamed.is_empty() {
        Some("names a work it doesn't cite")
    } else if !s.cited() {
        Some("cites no source")
    } else if !s.sound() {
        Some("a quotation isn't in what it cites")
    } else if s.weakly_supported() {
        Some("few of its words are in what it cites")
    } else {
        None
    }
}

/// The title and text of a note keeping an answer. `by` says who wrote it
/// and when ("Qwen3.8-27B on api.groq.com, Sunday 20 December 2026").
/// Strict mode keeps only the sentences that pass the checks, as shown;
/// otherwise the marked ones say why they were marked.
pub fn as_note(ctx: &Context, question: &str, checked: &Checked, strict: bool, by: &str) -> (String, String) {
    as_conversation_note(&[(ctx, question, checked)], strict, by)
}

/// A conversation kept as one note: titled by its first question, each
/// question in bold before its answer (one question alone: just the
/// answer, as [`as_note`]), and the sources of the last turn, which holds
/// all of them, numbered as every answer cites them.
pub fn as_conversation_note(turns: &[(&Context, &str, &Checked)], strict: bool, by: &str) -> (String, String) {
    let Some((first_ctx, first_q, _)) = turns.first() else { return (String::new(), String::new()) };
    let full = format!("{}: {}", first_ctx.passage.map_or_else(|| "The Bible".to_string(), |p| p.label()), first_q.trim());
    let title = if full.chars().count() > TITLE_MAX { format!("{}…", full.chars().take(TITLE_MAX - 1).collect::<String>().trim_end()) } else { full };
    let mut text = format!("*Written by a model ({by}) from the sources below; check it against them.");
    if strict {
        text.push_str(" Only the sentences that passed Barley's checks are kept.");
    }
    text.push_str("*\n\n");
    let mut parts = Vec::new();
    for (_, question, checked) in turns {
        let mut answer = Vec::new();
        for s in &checked.sentences {
            match marked(s) {
                None => answer.push(s.text.trim().to_string()),
                Some(_) if strict => {}
                Some(why) => answer.push(format!("{} *(marked: {why})*", s.text.trim())),
            }
        }
        let answer = if answer.is_empty() { "No sentence of this answer passed the checks.".to_string() } else { answer.join(" ") };
        parts.push(if turns.len() > 1 { format!("**{}**\n\n{answer}", question.trim()) } else { answer });
    }
    text.push_str(&parts.join("\n\n"));
    text.push_str("\n\n**Sources**\n");
    let (last_ctx, _, _) = turns[turns.len() - 1];
    for s in &last_ctx.sources {
        text.push_str(&format!("\n- [{}] {}, {}, {}", s.n, s.abbrev, s.title, s.label));
    }
    (title, text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Passage, Source, SourceKind, check};

    fn ctx() -> Context {
        let book = barley_core::sheaf_refs::book("John").unwrap();
        let src = |n, abbrev: &str, text: &str| Source { n, kind: SourceKind::Bible { entry: 0, passage: Passage { book, chapter: 3, verses: Some((16, 16)) } }, abbrev: abbrev.into(), title: format!("The {abbrev} Bible"), label: "John 3:16".into(), text: text.into() };
        Context {
            passage: Some(Passage { book, chapter: 3, verses: Some((16, 16)) }),
            sources: vec![src(1, "BSB", "For God so loved the world that He gave His one and only Son"), src(2, "KJV", "For God so loved the world, that he gave his only begotten Son")],
            left_out: vec![],
        }
    }

    #[test]
    fn an_answer_kept_as_a_note() {
        let c = ctx();
        let checked = check("God gave His one and only Son [1]. He loved the world [2]. This happened in Rome.", &c);
        let (title, text) = as_note(&c, " What did God give? ", &checked, false, "Model X, Sunday 20 December 2026");
        assert_eq!(title, "John 3:16: What did God give?");
        assert!(text.starts_with("*Written by a model (Model X, Sunday 20 December 2026) from the sources below; check it against them.*\n\n"), "{text}");
        assert!(text.contains("God gave His one and only Son [1]. He loved the world [2]. This happened in Rome. *(marked: cites no source)*"), "{text}");
        assert!(text.ends_with("**Sources**\n\n- [1] BSB, The BSB Bible, John 3:16\n- [2] KJV, The KJV Bible, John 3:16"), "{text}");

        // strict mode keeps what it showed
        let (_, strict) = as_note(&c, "What did God give?", &checked, true, "Model X");
        assert!(strict.contains("Only the sentences that passed"), "{strict}");
        assert!(!strict.contains("Rome"), "{strict}");
        let none = check("This happened in Rome.", &c);
        assert!(as_note(&c, "q", &none, true, "Model X").1.contains("No sentence of this answer passed the checks."));

        // a long question is cut, at a character
        let (long, _) = as_note(&c, &"é".repeat(200), &checked, false, "Model X");
        assert_eq!(long.chars().count(), 100);
        assert!(long.ends_with('…'));
    }

    #[test]
    fn a_conversation_kept_as_one_note() {
        let c = ctx();
        let a1 = check("God gave His one and only Son [1].", &c);
        let a2 = check("He loved the world [2]. This happened in Rome.", &c);
        let (title, text) = as_conversation_note(&[(&c, "What did God give?", &a1), (&c, "Why?", &a2)], false, "Model X");
        assert_eq!(title, "John 3:16: What did God give?");
        assert!(text.contains("**What did God give?**\n\nGod gave His one and only Son [1].\n\n**Why?**\n\nHe loved the world [2]. This happened in Rome. *(marked: cites no source)*"), "{text}");
        assert!(text.ends_with("- [2] KJV, The KJV Bible, John 3:16"), "{text}");
    }
}
