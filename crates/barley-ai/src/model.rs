//! What runs a model, seen from here: a [`Model`] writes an answer to a
//! prompt, a piece at a time, and stops when asked. Barley's local engine
//! (`barley-llm`, llama.cpp) is one; [`ask`] drives any of them: it stops a
//! model that starts repeating itself and checks the answer when it ends.
//!
//! [`CATALOG`] lists the models Barley offers to download, each pinned to
//! one file by size and SHA-256 (D36: a model is checked before the engine
//! reads it).

use crate::{Checked, Context, Prompt};

/// Whether to go on writing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flow {
    Continue,
    Stop,
}

/// Why an answer ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ended {
    /// The model finished.
    Done,
    /// It reached the most it may write.
    Limit,
    /// The reader stopped it.
    Stopped,
    /// It began writing a sentence it had already written; cut there.
    Repeating,
}

/// What a model wrote, and how long it took.
#[derive(Debug, Clone, PartialEq)]
pub struct Written {
    pub text: String,
    pub ended: Ended,
    /// Tokens in the prompt and written.
    pub prompt_tokens: usize,
    pub written_tokens: usize,
    /// Reading the prompt (the wait before the first word), and writing.
    pub prompt_ms: f64,
    pub write_ms: f64,
}

/// A model that answers prompts.
pub trait Model {
    /// Write an answer to `prompt`, at most `max_tokens`, passing each new
    /// piece of text to `on_text` as it comes; stop when it returns
    /// [`Flow::Stop`]. Errors (a model that can't run) are loud: never a
    /// made-up answer.
    fn write(&self, prompt: &Prompt, max_tokens: usize, on_text: &mut dyn FnMut(&str) -> Flow) -> Result<Written, String>;
}

/// The most an answer may run to: about 300 words, more than any good
/// answer in the spike needed.
pub const MAX_TOKENS: usize = 400;

/// An answer, checked against its sources.
#[derive(Debug, Clone, PartialEq)]
pub struct Answer {
    pub written: Written,
    pub checked: Checked,
}

/// Ask `model` the question about `ctx`'s sources. `on_text` gets the
/// answer so far each time it grows (the whole text, cut where the model
/// started to repeat itself), and returns [`Flow::Stop`] to stop it.
pub fn ask(model: &dyn Model, ctx: &Context, question: &str, on_text: &mut dyn FnMut(&str) -> Flow) -> Result<Answer, String> {
    crate::thread::ask_with(model, ctx, &[], question, on_text)
}

/// Citations in the usual form: some models (OpenAI's gpt-oss) cite in
/// full-width brackets, 【1】, as their makers' apps do; written [1] here,
/// where the checker and the reader expect them. The place within a source
/// that they sometimes add, 【1†L4-L7】, is dropped.
pub fn plain_citations(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find('【') {
        out.push_str(&rest[..i]);
        let after = &rest[i + '【'.len_utf8()..];
        match after.find('】') {
            Some(j) if is_citation(after[..j].split('†').next().unwrap_or("")) => {
                out.push('[');
                out.push_str(after[..j].split('†').next().unwrap_or(""));
                out.push(']');
                rest = &after[j + '】'.len_utf8()..];
            }
            _ => {
                out.push('【');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

fn is_citation(s: &str) -> bool {
    s.starts_with(|c: char| c.is_ascii_digit()) && s.chars().all(|c| c.is_ascii_digit() || matches!(c, ',' | ' ' | '-' | '–'))
}

/// A model Barley offers, pinned to one file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModelInfo {
    /// Stable id (settings name the chosen model by it).
    pub id: &'static str,
    pub title: &'static str,
    /// What it is good for, in a line.
    pub note: &'static str,
    /// The file name it is saved under.
    pub file: &'static str,
    /// Where it comes from: a URL at a fixed revision.
    pub url: &'static str,
    pub bytes: u64,
    /// Lower-case hex SHA-256 of the whole file.
    pub sha256: &'static str,
    /// SPDX licence of the weights.
    pub license: &'static str,
    /// Peak memory measured while answering (MB), to warn small devices.
    pub peak_mb: u32,
}

/// The models Barley offers, best first for most devices. Measured on 53
/// study questions in `ai-spike/` (REPORT.md): answers right, cited and
/// declined where the sources say nothing.
pub const CATALOG: &[ModelInfo] = &[
    ModelInfo {
        id: "gemma-4-e2b",
        title: "Gemma 4 E2B",
        note: "Fewest mistakes for its size and quick: the choice for phones and most computers.",
        file: "gemma-4-E2B-it-Q4_K_M.gguf",
        url: "https://huggingface.co/unsloth/gemma-4-E2B-it-GGUF/resolve/0314792d7f1f7e229411f620751375812bb9faf2/gemma-4-E2B-it-Q4_K_M.gguf",
        bytes: 3_106_738_272,
        sha256: "740185b21d22ceb83a11c3aa62ad5842ef32c70f6096d756bbee85a1e4ec34b8",
        license: "Apache-2.0",
        peak_mb: 4341,
    },
    ModelInfo {
        id: "qwen3.5-4b",
        title: "Qwen3.5 4B",
        note: "The fullest answers, about half as fast.",
        file: "Qwen3.5-4B-Q4_K_M.gguf",
        url: "https://huggingface.co/unsloth/Qwen3.5-4B-GGUF/resolve/e87f176479d0855a907a41277aca2f8ee7a09523/Qwen3.5-4B-Q4_K_M.gguf",
        bytes: 2_740_937_888,
        sha256: "00fe7986ff5f6b463e62455821146049db6f9313603938a70800d1fb69ef11a4",
        license: "Apache-2.0",
        peak_mb: 4313,
    },
    ModelInfo {
        id: "gemma-4-e4b",
        title: "Gemma 4 E4B",
        note: "Larger and slower; for computers with memory to spare.",
        file: "gemma-4-E4B-it-Q4_K_M.gguf",
        url: "https://huggingface.co/unsloth/gemma-4-E4B-it-GGUF/resolve/bfc15c382204943c3a8fff0c750b94ae2364d7a3/gemma-4-E4B-it-Q4_K_M.gguf",
        bytes: 4_977_171_584,
        sha256: "85a896a047553e842f25297ee5b031d64ff30147d9c4af17b1e4b394cd1fab87",
        license: "Apache-2.0",
        peak_mb: 7376,
    },
];

/// The catalogue entry with this id.
pub fn model_info(id: &str) -> Option<&'static ModelInfo> {
    CATALOG.iter().find(|m| m.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_width_citations_are_read() {
        assert_eq!(plain_citations("God gave His Son【1】【2】. Love【3, 5】; 【note】 and 【"), "God gave His Son[1][2]. Love[3, 5]; 【note】 and 【");
        assert_eq!(plain_citations("Love is kind【1†L4-L7】【2†L4】. 【†L1】【note†x】"), "Love is kind[1][2]. 【†L1】【note†x】");
    }

    #[test]
    fn the_catalog_is_pinned() {
        for m in CATALOG {
            assert_eq!(m.sha256.len(), 64, "{}", m.id);
            assert!(m.sha256.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()), "{}", m.id);
            assert!(m.url.starts_with("https://") && m.url.ends_with(m.file), "{}", m.id);
            // a fixed revision, not a branch that can move
            assert!(!m.url.contains("/resolve/main/"), "{}", m.id);
            assert!(model_info(m.id) == Some(m));
        }
    }
}
