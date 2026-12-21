//! What the model is told.

use crate::retrieve::Context;

/// The instructions (the spike's prompt v2, with two lessons from its new
/// questions: no opening "the sources don't say" before an answer, and
/// nothing said of the Bible text that only a commentary says).
///
/// - It cites by number and names no works: Barley shows each citation
///   with its title, so a work can't be misnamed.
/// - It says sources differ only where they say opposite things (asking it
///   to point out disagreement made small models invent some).
/// - It declines questions about works not among the sources (a model
///   once passed off Matthew Henry as the Catholic Catechism).
pub const SYSTEM: &str = "You are the study assistant in Barley, a Bible app. Answer the user's question using ONLY the numbered sources they give you, never your own knowledge. \
After each sentence, cite the sources it is based on by number, like [2] or [1][3]. \
Do not name the sources, their authors or the Bible versions in your answer: the app shows each citation's name. \
Report what each source says faithfully: never present one source as another, and never say the Bible text says what only a commentary says. \
Only if two sources say opposite things, say that they differ, citing each. \
Write plain sentences, no headings, lists or bold. Keep the answer short: two to five sentences. \
If the question asks what a person or work says and that work is not among the sources, or the sources do not answer the question, reply only: The sources here don't answer that. \
Otherwise answer directly; do not begin by saying what the sources do not state.";

/// The instructions and the user's message, for the model's chat template.
#[derive(Debug, Clone, PartialEq)]
pub struct Prompt {
    pub system: &'static str,
    pub user: String,
}

/// The sources, numbered, with their kind and full title, then the question.
pub fn prompt(ctx: &Context, question: &str) -> Prompt {
    let mut user = String::from("Sources:\n\n");
    for s in &ctx.sources {
        let kind = s.kind.name();
        user.push_str(&format!("[{}] {kind}: {}, {}:\n{}\n\n", s.n, s.title, s.label, s.text));
    }
    user.push_str(&format!("Question about {}: {}", ctx.about(), question.trim()));
    Prompt { system: SYSTEM, user }
}

/// Instructions for a model checking one sentence of an answer against the
/// sources it cites: a second, short pass that catches what word checks
/// can't, such as a commentary's reading put in the Bible's mouth.
pub const VERIFY: &str = "You check a sentence from an answer against the sources it cites. \
Reply YES if the sources say what the sentence says, or plainly imply it. \
Reply NO if the sentence adds something they don't say, says something different, or credits to one source what only another says (for example, says the Bible text states what only a commentary says). \
Reply with one word: YES or NO.";

/// The check for one sentence: its cited sources, with kind and title, then
/// the sentence without its citation marks.
pub fn verify_prompt(ctx: &Context, sentence: &crate::Sentence) -> Prompt {
    let mut user = String::from("Sources cited:\n\n");
    for &n in &sentence.cites {
        if let Some(s) = ctx.source(n) {
            let kind = s.kind.name();
            user.push_str(&format!("[{}] {kind}: {}, {}:\n{}\n\n", s.n, s.title, s.label, s.text));
        }
    }
    user.push_str(&format!("Sentence: {}\n\nDo the sources say this? YES or NO.", crate::check::without_citations(&sentence.text).trim()));
    Prompt { system: VERIFY, user }
}

/// A verifier's reply: `Some(true)` for yes, `Some(false)` for no, `None`
/// for anything else (treated as not verified).
pub fn verdict(reply: &str) -> Option<bool> {
    let w: String = reply.trim().chars().take_while(|c| c.is_alphabetic()).collect::<String>().to_uppercase();
    match w.as_str() {
        "YES" => Some(true),
        "NO" => Some(false),
        _ => None,
    }
}
