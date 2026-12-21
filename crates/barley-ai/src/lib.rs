//! Barley's study assistant, everything but the model (D36): Barley
//! retrieves, the model writes, Barley checks.
//!
//! - [`retrieve`]: the passage in the chosen Bibles and the commentary
//!   notes on it, within a budget, from resources whose licence allows AI
//!   use (others are listed in [`Context::left_out`], never used quietly).
//! - [`prompt`]: what the model is told, with the numbered sources.
//! - [`check`]: an answer's citations resolved against the sources (a
//!   citation that doesn't resolve is an error, D6), sentences without one
//!   marked, quotes checked against the source text, works named but not
//!   cited, and the strict text that keeps only cited sentences.
//! - [`repeats`]: where a model has started writing the same sentence again.
//! - [`ask`]: any [`Model`] asked about the sources, stopped if it loops,
//!   its answer checked; [`CATALOG`]: the models offered, pinned by hash.
//! - [`follow_up`], [`ask_with`]: follow-up questions, the sources kept
//!   numbered as before and the conversation given to the model.
//! - [`server`]: a model on a server the user chose; [`paired`]: a model
//!   on another of the user's own devices.
//!
//! The engine that runs a model is not here (`barley-llm` is Barley's), so
//! all of this is tested without one. Measured in `ai-spike/` (REPORT.md).

mod check;
mod excerpt;
mod model;
mod note;
mod prompt;
mod retrieve;
mod thread;
pub mod paired;
pub mod server;

pub use check::{Checked, Part, Quote, QuoteFound, Sentence, WEAK_SUPPORT, check, cited_parts, repeats, without_citations};
pub use excerpt::{excerpt, terms};
pub use model::{Answer, CATALOG, Ended, Flow, MAX_TOKENS, Model, ModelInfo, Written, ask, model_info, plain_citations};
pub use note::{as_conversation_note, as_note, marked};
pub use thread::{HISTORY_CHARS, LONG, Turn, ask_with, follow_up, prompt_with};
pub use prompt::{Prompt, SYSTEM, VERIFY, prompt, verdict, verify_prompt};
pub use retrieve::{Ask, Context, LeftOut, Passage, Source, SourceKind, ai_allowed, parse_passage, refused, retrieve};

/// What a model says when the sources don't answer; [`check`] recognises
/// it (and the usual rewordings).
pub const NO_ANSWER: &str = "The sources here don't answer that.";
