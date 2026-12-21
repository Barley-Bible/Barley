//! Follow-up questions: a conversation about one passage (or the whole
//! Bible), each answer checked against its sources as the first was.
//!
//! - **The numbers keep their meaning.** A follow-up keeps every source the
//!   conversation had, numbered as before, and adds new ones after them
//!   ([`follow_up`]): "[1]" in an earlier answer is still the same text.
//! - **Retrieval looks at the whole conversation:** the earlier questions
//!   and the new one together choose the sources and cut the commentary
//!   excerpts, so "Why were they afraid?" after "Who came to the tomb?"
//!   finds what is said about the women at the tomb.
//! - **The model sees the conversation**, shortened to [`HISTORY_CHARS`]
//!   (the latest turns kept): earlier questions, and of the answers only the
//!   sentences that passed the checks, so a marked sentence can't become a
//!   "fact" the next answer builds on ([`Turn::from_answer`]).

use barley_core::Library;

use crate::model::{Answer, Ended, Flow, MAX_TOKENS, Model, plain_citations};
use crate::note::marked;
use crate::prompt::{Prompt, SYSTEM};
use crate::retrieve::{Ask, Context, retrieve};
use crate::{Checked, check, repeats};

/// Characters of earlier questions and answers given to the model. With
/// 3,000 of sources the prompt stays near 1,500 tokens, as the spike
/// measured for a phone.
pub const HISTORY_CHARS: usize = 1500;

/// After this many follow-ups the reader is told that small models lose
/// track in long conversations.
pub const LONG: usize = 3;

/// An earlier question in the conversation and what it is remembered as.
#[derive(Debug, Clone, PartialEq)]
pub struct Turn {
    pub question: String,
    /// The answer's sentences that passed the checks, with their citations.
    pub answer: String,
}

impl Turn {
    /// The question and the sound part of its answer (a declined answer is
    /// kept as it was: "The sources here don't answer that.").
    pub fn from_answer(question: &str, checked: &Checked) -> Turn {
        let answer = if checked.declined {
            checked.sentences.iter().map(|s| s.text.trim()).collect::<Vec<_>>().join(" ")
        } else {
            checked.sentences.iter().filter(|s| marked(s).is_none()).map(|s| s.text.trim()).collect::<Vec<_>>().join(" ")
        };
        Turn { question: question.trim().to_string(), answer }
    }
}

/// The sources for a follow-up: retrieved for the earlier questions and
/// the new one together (`ask.question` is the new one; `ask.passage`
/// should be `prev.passage`), then merged with `prev`: a source already
/// there keeps its number (its text cut again for the whole conversation),
/// one not found again stays as it was, and new ones follow.
pub fn follow_up(lib: &Library, ask: &Ask, earlier: &[Turn], prev: &Context) -> barley_core::Result<Context> {
    let mut all: Vec<&str> = earlier.iter().map(|t| t.question.as_str()).collect();
    all.push(ask.question);
    let joined = all.join(" ");
    let fresh = retrieve(lib, &Ask { question: &joined, ..*ask })?;
    let same = |a: &crate::Source, b: &crate::Source| a.kind.name() == b.kind.name() && a.abbrev == b.abbrev && a.label == b.label;
    let mut sources = prev.sources.clone();
    for s in fresh.sources {
        match sources.iter_mut().find(|o| same(o, &s)) {
            Some(o) => o.text = s.text,
            None => {
                let n = sources.len() + 1;
                sources.push(crate::Source { n, ..s });
            }
        }
    }
    let mut left_out = prev.left_out.clone();
    for l in fresh.left_out {
        if !left_out.contains(&l) {
            left_out.push(l);
        }
    }
    Ok(Context { passage: prev.passage, sources, left_out })
}

/// The earlier turns that fit in [`HISTORY_CHARS`], the latest kept; the
/// last one is cut at a sentence if it alone is longer.
fn recent(earlier: &[Turn]) -> Vec<Turn> {
    let mut kept: Vec<Turn> = Vec::new();
    let mut used = 0;
    for t in earlier.iter().rev() {
        let len = t.question.len() + t.answer.len();
        if used + len > HISTORY_CHARS {
            if kept.is_empty() {
                let room = HISTORY_CHARS.saturating_sub(t.question.len());
                let mut cut = String::new();
                for s in t.answer.split_inclusive(['.', '!', '?']) {
                    if cut.len() + s.len() > room {
                        break;
                    }
                    cut.push_str(s);
                }
                kept.push(Turn { question: t.question.clone(), answer: cut.trim().to_string() });
            }
            break;
        }
        used += len;
        kept.push(t.clone());
    }
    kept.reverse();
    kept
}

/// The prompt for a follow-up: the sources, the conversation so far (said
/// not to be a source), then the new question.
pub fn prompt_with(ctx: &Context, earlier: &[Turn], question: &str) -> Prompt {
    let mut user = String::from("Sources:\n\n");
    for s in &ctx.sources {
        user.push_str(&format!("[{}] {}: {}, {}:\n{}\n\n", s.n, s.kind.name(), s.title, s.label, s.text));
    }
    let turns = recent(earlier);
    if !turns.is_empty() {
        user.push_str("Earlier in this conversation (to know what the new question refers to; it is not a source, so cite only the sources above):\n\n");
        for t in &turns {
            user.push_str(&format!("Question: {}\nAnswer: {}\n\n", t.question, if t.answer.is_empty() { "(no answer kept)" } else { &t.answer }));
        }
        user.push_str(&format!("New question about {}: {}", ctx.about(), question.trim()));
    } else {
        user.push_str(&format!("Question about {}: {}", ctx.about(), question.trim()));
    }
    Prompt { system: SYSTEM, user }
}

/// [`crate::ask`] with the conversation so far: the same stop for a looping
/// model, the same checks.
pub fn ask_with(model: &dyn Model, ctx: &Context, earlier: &[Turn], question: &str, on_text: &mut dyn FnMut(&str) -> Flow) -> Result<Answer, String> {
    let p = prompt_with(ctx, earlier, question);
    let mut so_far = String::new();
    let mut repeating = false;
    let mut written = model.write(&p, MAX_TOKENS, &mut |piece| {
        let from = so_far.len();
        so_far.push_str(piece);
        let ends: Vec<usize> = so_far[from..].match_indices(['.', '!', '?']).map(|(i, m)| from + i + m.len()).collect();
        for end in ends {
            if let Some(cut) = repeats(&so_far[..end]) {
                so_far.truncate(cut);
                repeating = true;
                on_text(so_far.trim_end());
                return Flow::Stop;
            }
        }
        on_text(&plain_citations(&so_far))
    })?;
    if repeating {
        written.ended = Ended::Repeating;
        written.text = so_far.trim_end().to_string();
    }
    written.text = plain_citations(&written.text);
    if written.text.trim().is_empty() && written.ended == Ended::Limit {
        return Err("The model used all its room thinking and wrote no answer. Ask again, or choose a model that doesn't reason at length.".into());
    }
    let checked = check(&written.text, ctx);
    Ok(Answer { written, checked })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Passage, Source, SourceKind};

    fn ctx() -> Context {
        let book = barley_core::sheaf_refs::book("Luke").unwrap();
        let p = Passage { book, chapter: 24, verses: Some((1, 1)) };
        Context {
            passage: Some(p),
            sources: vec![Source { n: 1, kind: SourceKind::Bible { entry: 0, passage: p }, abbrev: "BSB".into(), title: "Berean Standard Bible".into(), label: "Luke 24:1".into(), text: "On the first day of the week, very early in the morning, the women came to the tomb, bringing the spices they had prepared.".into() }],
            left_out: vec![],
        }
    }

    #[test]
    fn only_the_sound_sentences_are_remembered() {
        let c = ctx();
        let checked = check("The women came to the tomb very early [1]. They were sent by Pilate.", &c);
        let t = Turn::from_answer(" Who came? ", &checked);
        assert_eq!(t, Turn { question: "Who came?".into(), answer: "The women came to the tomb very early [1].".into() });
        let declined = check("The sources here don't answer that.", &c);
        assert_eq!(Turn::from_answer("Why?", &declined).answer, "The sources here don't answer that.");
    }

    #[test]
    fn the_prompt_holds_the_conversation_latest_first_kept() {
        let c = ctx();
        let first = prompt_with(&c, &[], "Who came?");
        assert!(first.user.ends_with("Question about Luke 24:1: Who came?"), "{}", first.user);
        assert!(!first.user.contains("Earlier"));
        assert_eq!(first, crate::prompt(&c, "Who came?"), "a first question is asked as before");

        let t = Turn { question: "Who came?".into(), answer: "The women came [1].".into() };
        let p = prompt_with(&c, &[t], "What did they bring?");
        let u = &p.user;
        assert!(u.contains("Earlier in this conversation"), "{u}");
        assert!(u.contains("Question: Who came?\nAnswer: The women came [1].\n\nNew question about Luke 24:1: What did they bring?"), "{u}");
        assert!(u.find("[1] Bible").unwrap() < u.find("Earlier").unwrap(), "sources first");

        // a long conversation: the latest turns kept, and one long answer cut at a sentence
        let long: Vec<Turn> = (0..10).map(|i| Turn { question: format!("Question {i}?"), answer: "A sentence that goes on for a while [1]. ".repeat(4).trim().to_string() }).collect();
        let kept = recent(&long);
        assert!(kept.len() < 10 && kept.last().unwrap().question == "Question 9?", "{kept:?}");
        assert!(kept.iter().map(|t| t.question.len() + t.answer.len()).sum::<usize>() <= HISTORY_CHARS);
        let huge = Turn { question: "Q?".into(), answer: "One sentence here [1]. ".repeat(200) };
        let cut = recent(&[huge]);
        assert!(cut[0].answer.len() <= HISTORY_CHARS && cut[0].answer.ends_with("[1]."), "{}", cut[0].answer);
    }
}
