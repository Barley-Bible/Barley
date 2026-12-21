//! The study assistant's tab and its part of Settings (PLAN.md D36):
//! a question about a passage, answered by a model (on this device, on a
//! server the user set up, or on their paired computer) from the library's
//! sources, every sentence citing one, and checked.

use std::rc::Rc;

use barley_ai::ModelInfo;
use dioxus_native::prelude::*;

use super::{Place, Ui, View, is_enter, sleep_ms};
use crate::assistant::{self, Asking, Engine, FileState, Paired, Phase, Progress, Server};

/// The assistant's state, shared by every pane it is shown in.
#[derive(Default, Clone)]
pub(super) struct AskUi {
    /// The passage to ask about, as typed (None: the place being read;
    /// empty: the whole Bible).
    pub passage: Option<String>,
    pub question: String,
    /// The last question asked, and what has come of it.
    pub run: Option<AskRun>,
    /// The earlier questions of this conversation and their answers,
    /// oldest first (`run` is the latest).
    pub earlier: Vec<AskRun>,
    /// The follow-up question being typed.
    pub follow: String,
    /// The note the conversation was saved as, and how many of its
    /// questions it holds.
    pub note: Option<(String, usize)>,
    /// The source opened to read in the list, by number.
    pub open: Option<usize>,
    /// The source whose number was tapped in an answer, shown under it: the
    /// question's place in the conversation (0 the first), and the number.
    pub cited: Option<(usize, usize)>,
    /// Show only sentences that cite a source and pass the checks.
    pub strict: bool,
    /// Also give the model lexicon entries and dictionary articles on the
    /// question's words.
    pub words: bool,
    /// Why the last question couldn't be asked.
    pub error: Option<String>,
    /// Settings: the server being set up (None: as saved).
    pub server_form: Option<Server>,
    /// Settings: what the server said it offers, or why it couldn't say.
    pub server_models: Option<Offered>,
    pub finding: bool,
    /// Settings: a new key is being typed (a saved key isn't shown).
    pub editing_key: bool,
    /// Settings: what the paired devices said they answer with.
    pub paired_found: Option<Vec<assistant::Found>>,
    pub finding_paired: bool,
}

#[derive(Clone)]
pub(super) struct AskRun {
    pub label: String,
    pub question: String,
    pub ctx: Rc<barley_ai::Context>,
    pub model: Engine,
    pub asking: Asking,
    pub now: Progress,
}

/// The passage to offer: the verses picked, or the verse being read.
fn here(ui: Ui, place: Place) -> String {
    let pk = ui.picker();
    let picked = *pk.picked.peek();
    let at = *pk.place.peek();
    match picked {
        Some((a, b)) if at.book.osis == place.book.osis && at.chapter == place.chapter => {
            if a == b { format!("{} {}:{a}", at.book.name, at.chapter) } else { format!("{} {}:{a}-{b}", at.book.name, at.chapter) }
        }
        _ => Place { verse: place.verse.or(Some(1)), ..place }.label(),
    }
}

/// The Bibles to quote: those shown in the main reading (two at most),
/// or the first two in English.
fn bibles(ui: Ui) -> Vec<usize> {
    let lib = ui.lib();
    let shown: Vec<usize> = ui.visible.peek().iter().enumerate().filter(|(_, v)| **v).map(|(i, _)| i).take(2).collect();
    if !shown.is_empty() {
        return shown;
    }
    lib.entries.iter().enumerate().filter(|(_, e)| e.language.starts_with("en")).map(|(i, _)| i).take(2).collect()
}

/// Ask the question typed about the passage typed (or the place read).
fn ask(ui: Ui, place: Place) {
    let mut a = ui.ask;
    let (passage, question, words) = {
        let s = a.peek();
        (s.passage.clone().unwrap_or_else(|| here(ui, place)), s.question.trim().to_string(), s.words)
    };
    if question.is_empty() || a.peek().run.as_ref().is_some_and(|r| r.now.phase != Phase::Done) {
        return;
    }
    let store = ui.store();
    // the tab says so beside the question
    let Some(model) = assistant::chosen(&store) else { return };
    let lib = ui.lib();
    let parsed = if passage.trim().is_empty() { Ok(None) } else { barley_ai::parse_passage(&passage).map(Some) };
    let ctx = parsed.and_then(|p| {
        let bibles = bibles(ui);
        let req = barley_ai::Ask { passage: p, question: &question, bibles: &bibles, commentaries: None, budget: 3000, server: model.on_server(), words };
        barley_ai::retrieve(&lib, &req)
    });
    let ctx = match ctx {
        Ok(c) if c.sources.is_empty() => {
            let about = if passage.trim().is_empty() { "the whole Bible".to_string() } else { passage.clone() };
            a.write().error = Some(format!("Nothing in your library on {about} may be used by the assistant (see the licences listed)."));
            return;
        }
        Ok(c) => Rc::new(c),
        Err(e) => {
            a.write().error = Some(e.to_string());
            return;
        }
    };
    let requester = ui.sync.peek().as_ref().map(|s| s.requester());
    let asking = assistant::ask(ui.store(), model.clone(), requester, Vec::new(), (*ctx).clone(), question.clone());
    let now = asking.now();
    {
        let mut w = a.write();
        w.error = None;
        w.open = None;
        w.cited = None;
        w.earlier.clear();
        w.follow.clear();
        w.note = None;
        w.run = Some(AskRun { label: ctx.passage.map_or_else(|| "The Bible".to_string(), |p| p.label()), question, ctx, model, asking: asking.clone(), now });
    }
    watch(ui, asking);
}

/// A follow-up question in the conversation: the sources kept as they were
/// numbered, more found for the whole conversation, and the earlier
/// questions with what passed the checks of their answers given to the
/// model (`barley_ai::follow_up`).
fn follow_up(ui: Ui) {
    let mut a = ui.ask;
    let (question, prev, turns, words) = {
        let s = a.peek();
        let q = s.follow.trim().to_string();
        let Some(r) = s.run.as_ref() else { return };
        if q.is_empty() || r.now.phase != Phase::Done {
            return;
        }
        let Some(Ok(last)) = r.now.answer.as_ref() else { return };
        let mut turns: Vec<barley_ai::Turn> = s
            .earlier
            .iter()
            .filter_map(|e| match e.now.answer.as_ref() {
                Some(Ok(x)) => Some(barley_ai::Turn::from_answer(&e.question, &x.checked)),
                _ => None,
            })
            .collect();
        turns.push(barley_ai::Turn::from_answer(&r.question, &last.checked));
        (q, r.clone(), turns, s.words)
    };
    let store = ui.store();
    let Some(model) = assistant::chosen(&store) else { return };
    if model.on_server() && !prev.model.on_server() {
        a.write().error = Some("The model is now one that passes text on, and this conversation's sources were chosen for one that doesn't. Ask a new question above.".into());
        return;
    }
    let lib = ui.lib();
    let bibles = bibles(ui);
    let req = barley_ai::Ask { passage: prev.ctx.passage, question: &question, bibles: &bibles, commentaries: None, budget: 3000, server: model.on_server(), words };
    let ctx = match barley_ai::follow_up(&lib, &req, &turns, &prev.ctx) {
        Ok(c) => Rc::new(c),
        Err(e) => {
            a.write().error = Some(e.to_string());
            return;
        }
    };
    let requester = ui.sync.peek().as_ref().map(|s| s.requester());
    let asking = assistant::ask(store, model.clone(), requester, turns, (*ctx).clone(), question.clone());
    let now = asking.now();
    {
        let mut w = a.write();
        w.error = None;
        w.open = None;
        w.cited = None;
        w.follow.clear();
        if let Some(old) = w.run.take() {
            w.earlier.push(old);
        }
        w.run = Some(AskRun { label: prev.label.clone(), question, ctx, model, asking: asking.clone(), now });
    }
    watch(ui, asking);
}

/// Follow the answer as it is written.
fn watch(ui: Ui, asking: Asking) {
    let mut a = ui.ask;
    spawn(async move {
        loop {
            sleep_ms(100).await;
            let now = asking.now();
            let done = now.phase == Phase::Done;
            {
                let mut w = a.write();
                match w.run.as_mut() {
                    Some(r) if std::sync::Arc::ptr_eq(&r.asking.progress, &asking.progress) => r.now = now,
                    // a newer question replaced it
                    _ => break,
                }
            }
            if done {
                break;
            }
        }
    });
}

fn status(r: &AskRun) -> String {
    let title = r.model.title();
    match (&r.now.phase, &r.model) {
        (Phase::Checking(n), Engine::Device(m)) => format!("Checking {title} against the catalogue… {}%", n * 100 / m.bytes.max(1)),
        (Phase::Checking(_) | Phase::Loading, _) => format!("Loading {title}…"),
        (Phase::Reading, Engine::Server(s)) => format!("Sent to {}: waiting for {} to read {} sources…", s.host(), s.model, r.ctx.sources.len()),
        (Phase::Reading, Engine::Paired(p)) => format!("Sent to {}: waiting for {} to read {} sources…", p.name, p.model, r.ctx.sources.len()),
        (Phase::Reading, _) => format!("{title} is reading {} sources…", r.ctx.sources.len()),
        (Phase::Writing, _) => format!("{title} is writing…"),
        (Phase::Done, _) => String::new(),
    }
}

#[component]
pub(super) fn AskTab(ui: Ui, place: Place) -> Element {
    let s = ui.ask.read().clone();
    let passage = s.passage.clone().unwrap_or_else(|| here(ui, place));
    let running = s.run.as_ref().is_some_and(|r| r.now.phase != Phase::Done);
    let store = ui.store();
    let model = assistant::chosen(&store);
    let submit = move || ask(ui, place);
    rsx! {
        div { class: "booktab ask", id: "ask-tab",
            div { class: "chapter-title", "Study assistant" }
            p { class: "plan-meta",
                "Answers come from the sources in your library, each sentence citing one, written by a model. Check them against the sources: models make mistakes."
            }
            div { class: "ask-row",
                span { class: "muted small", "About" }
                input {
                    id: "ask-passage",
                    class: "searchfield ask-passage",
                    value: "{passage}",
                    oninput: move |e| {
                        let mut a = ui.ask;
                        a.write().passage = Some(e.value());
                    },
                }
                if !passage.trim().is_empty() {
                    button {
                        id: "ask-whole",
                        title: "Ask about the whole Bible: the verses that say most about it are found",
                        onclick: move |_| {
                            let mut a = ui.ask;
                            a.write().passage = Some(String::new());
                        },
                        "Whole Bible"
                    }
                }
                if s.passage.is_some() {
                    button {
                        id: "ask-here",
                        title: "The verses picked, or the verse being read",
                        onclick: move |_| {
                            let mut a = ui.ask;
                            a.write().passage = None;
                        },
                        "Here"
                    }
                }
            }
            if passage.trim().is_empty() {
                div { class: "muted small", id: "ask-whole-note", "About the whole Bible: the verses that say most about your question are found, with dictionary articles." }
            }
            div { class: "searchbar",
                input {
                    id: "ask-question",
                    class: "searchfield",
                    placeholder: "Ask about this passage",
                    value: "{s.question}",
                    oninput: move |e| {
                        let v = e.value();
                        let mut a = ui.ask;
                        if v.contains(['\n', '\r']) {
                            a.write().question = v.replace(['\n', '\r'], "");
                            submit();
                        } else {
                            a.write().question = v;
                        }
                    },
                    onkeydown: move |e| {
                        if is_enter(&e.key()) {
                            submit();
                        }
                    },
                }
                if running {
                    button {
                        id: "ask-stop",
                        onclick: move |_| {
                            if let Some(r) = ui.ask.peek().run.as_ref() {
                                r.asking.stop();
                            }
                        },
                        "Stop"
                    }
                } else {
                    button { id: "ask-go", disabled: s.question.trim().is_empty() || model.is_none(), onclick: move |_| submit(), "Ask" }
                }
            }
            div { class: "group wrap",
                button {
                    id: "ask-words",
                    class: if s.words { "toggle on" } else { "toggle" },
                    title: "Also give the model the lexicon entries for the passage's words your question names, and dictionary articles on them. Small models answer worse with them more often than better.",
                    onclick: move |_| {
                        let mut a = ui.ask;
                        let w = a.peek().words;
                        a.write().words = !w;
                    },
                    "Word studies"
                }
            }
            match model {
                Some(Engine::Device(m)) => rsx! { div { class: "muted small", id: "ask-model", "Model: {m.title}, on this device" } },
                Some(Engine::Server(sv)) => rsx! {
                    div { class: "muted small", id: "ask-model", "Model: {sv.model} on {sv.host()}" }
                    div { class: "plan-meta", id: "ask-sent",
                        "Your question and the text of the sources are sent to {sv.host()}. Resources whose licence doesn't let their text be passed on are left out."
                    }
                },
                Some(Engine::Paired(p)) => rsx! {
                    div { class: "muted small", id: "ask-model", "Model: {p.model} on {p.name}" }
                    div { class: "plan-meta", id: "ask-sent",
                        if p.server {
                            "Your question and the text of the sources go to {p.name}, your own device, encrypted, and from there to {p.on}. Resources whose licence doesn't let their text be passed on are left out."
                        } else {
                            "Your question and the text of the sources go to {p.name}, your own device, encrypted, and stay there."
                        }
                    }
                },
                None => rsx! {
                    div { class: "note", id: "ask-no-model",
                        if assistant::LOCAL { "No model is downloaded yet. " } else { "No model is set up yet: on this device the assistant uses one on a server, such as your own computer. " }
                        button { class: "link", id: "ask-settings", onclick: move |_| { let mut v = ui.view; v.set(View::Settings); }, "Choose one in Settings…" }
                    }
                },
            }
            if let Some(e) = &s.error {
                div { class: "note bad", id: "ask-error", "{e}" }
            }
            if let Some(r) = &s.run {
                for (i, e) in s.earlier.iter().enumerate() {
                    {earlier_view(ui, i, e, s.strict, s.cited)}
                }
                {answer_view(ui, r, s.earlier.len(), &s)}
            }
        }
    }
}

/// Where a source is read in full, among the Bibles (they come back, at
/// the passage): a Bible at its verses; a commentary's section or a
/// dictionary's article in the panel beside them; a lexicon's entry as
/// the word study of the word it explains.
fn read_in_context(ui: Ui, ctx: &barley_ai::Context, n: usize) {
    let Some(src) = ctx.source(n) else { return };
    let at = |p: &barley_ai::Passage| Place { book: p.book, chapter: p.chapter, verse: Some(p.verses.map_or(1, |v| v.0)) };
    // a Bible at its verses; the rest beside the passage asked about (or,
    // asked about the whole Bible, where the reader is)
    let place = match &src.kind {
        barley_ai::SourceKind::Bible { passage, .. } => at(passage),
        _ => ctx.passage.as_ref().map_or_else(|| *ui.place.peek(), at),
    };
    ui.go_to_bible(place);
    match &src.kind {
        barley_ai::SourceKind::Bible { .. } => {}
        barley_ai::SourceKind::Commentary { hit } => ui.open_entries(hit.label.clone(), vec![barley_core::TextEntry::Commentary(hit.clone())]),
        barley_ai::SourceKind::Dictionary { hit } => ui.open_entries(hit.headword.clone(), vec![barley_core::TextEntry::Dictionary(hit.clone())]),
        barley_ai::SourceKind::Lexicon { word, .. } => ui.select(*word),
    }
}

/// Keep the answer as a note in the notebook collecting new notes, linked
/// to its passage.
fn save_answer(ui: Ui) {
    let (runs, model, strict, note) = {
        let a = ui.ask.peek();
        let Some(r) = a.run.as_ref() else { return };
        let runs: Vec<AskRun> = a.earlier.iter().chain(std::iter::once(r)).cloned().collect();
        (runs, r.model.title(), a.strict, a.note.clone())
    };
    let answered: Vec<(Rc<barley_ai::Context>, String, barley_ai::Checked)> = runs
        .iter()
        .filter_map(|r| match r.now.answer.as_ref() {
            Some(Ok(x)) => Some((r.ctx.clone(), r.question.clone(), x.checked.clone())),
            _ => None,
        })
        .collect();
    if answered.is_empty() {
        return;
    }
    let by = format!("{model}, {}", barley_core::plans::day_label(super::today()));
    let turns: Vec<(&barley_ai::Context, &str, &barley_ai::Checked)> = answered.iter().map(|(c, q, k)| (&**c, q.as_str(), k)).collect();
    let (title, text) = barley_ai::as_conversation_note(&turns, strict, &by);
    // linked to the passage asked about; asked about the whole Bible, to
    // the verses the answers cite
    let lib = ui.lib();
    let anchor = |p: &barley_ai::Passage| {
        let (a, b) = match p.verses {
            Some(v) => v,
            None => {
                let all = lib.verses(p.book, p.chapter);
                (all.first().copied().unwrap_or(1), all.last().copied().unwrap_or(1))
            }
        };
        barley_core::Anchor::verses(p.book, p.chapter, a, b)
    };
    let mut links: Vec<barley_core::Anchor> = Vec::new();
    for (ctx, _, checked) in &answered {
        let found: Vec<barley_core::Anchor> = match &ctx.passage {
            Some(p) => vec![anchor(p)],
            None => checked
                .cited()
                .into_iter()
                .filter_map(|n| match &ctx.source(n)?.kind {
                    barley_ai::SourceKind::Bible { passage, .. } => Some(anchor(passage)),
                    _ => None,
                })
                .collect(),
        };
        for l in found {
            if !links.contains(&l) {
                links.push(l);
            }
        }
    }
    let notebook = ui.collect_notebook();
    // a conversation saved before is brought up to date (unless its note was deleted)
    let existing = note.map(|(id, _)| id).filter(|id| ui.notes.peek().as_ref().is_ok_and(|n| n.get(id).is_some()));
    let id = ui.with_notes(|n| {
        let id = match &existing {
            Some(id) => {
                n.update_note(id, &title, &text)?;
                id.clone()
            }
            None => n.add_note(&title, &text, &notebook)?,
        };
        let have: Vec<barley_core::Anchor> = n.get(&id).map(|x| x.links.clone()).unwrap_or_default();
        for l in links {
            if !have.contains(&l) {
                n.toggle_link(&id, l)?;
            }
        }
        Ok(id)
    });
    if let Some(id) = id {
        let mut a = ui.ask;
        a.write().note = Some((id, runs.len()));
    }
}

/// A sentence with each source number in it to tap.
fn sentence_view(ui: Ui, turn: usize, parts: Vec<barley_ai::Part>, class: &'static str) -> Element {
    rsx! {
        span { class: "{class}",
            for part in parts {
                match part {
                    barley_ai::Part::Text(t) => rsx! { "{t}" },
                    barley_ai::Part::Cite { n, text } => rsx! {
                        button {
                            class: "ask-cite",
                            title: "Show source {n}",
                            onclick: move |_| {
                                let mut a = ui.ask;
                                let c = a.peek().cited;
                                a.write().cited = if c == Some((turn, n)) { None } else { Some((turn, n)) };
                            },
                            "{text}"
                        }
                    },
                }
            }
            " "
        }
    }
}

/// The source tapped in the answer, under it: what the model read, and
/// where to read it in full.
fn cited_view(ui: Ui, ctx: Rc<barley_ai::Context>, n: usize) -> Element {
    let close = move |_| {
        let mut a = ui.ask;
        a.write().cited = None;
    };
    let Some(src) = ctx.source(n) else {
        return rsx! {
            div { class: "ask-cited", id: "ask-cited",
                div { class: "note bad", "There is no source [{n}]: the model cited one it wasn't given." }
                button { id: "ask-cited-close", onclick: close, "Close" }
            }
        };
    };
    let (abbrev, title, label, text) = (src.abbrev.clone(), src.title.clone(), src.label.clone(), src.text.clone());
    let go = match src.kind {
        barley_ai::SourceKind::Bible { .. } => format!("Read {label}"),
        barley_ai::SourceKind::Commentary { .. } => format!("Read all of {abbrev} on {label}"),
        barley_ai::SourceKind::Dictionary { .. } => format!("Read all of {abbrev}: {label}"),
        barley_ai::SourceKind::Lexicon { .. } => "Open the word study".to_string(),
    };
    rsx! {
        div { class: "ask-cited", id: "ask-cited",
            div { class: "ask-cited-head",
                span { "[{n}] {abbrev}  " }
                span { class: "pop-hint", "· {title}, {label}" }
            }
            div { class: "ask-src-text", id: "ask-cited-text", "{text}" }
            div { class: "group wrap",
                button { id: "ask-cited-go", onclick: move |_| read_in_context(ui, &ctx, n), "{go}" }
                button { id: "ask-cited-close", onclick: close, "Close" }
            }
        }
    }
}

/// An answer's sentences to show, each marked as the checks found it;
/// strict mode keeps the sound ones.
fn sentences_of(checked: Option<&barley_ai::Checked>, strict: bool) -> Vec<(Vec<barley_ai::Part>, &'static str)> {
    checked
        .map(|c| {
            c.sentences
                .iter()
                .filter(|x| !strict || x.sound())
                .map(|x| {
                    let class = if !x.bad.is_empty() || !x.misnamed.is_empty() {
                        "ask-s bad"
                    } else if !x.cited() {
                        "ask-s uncited"
                    } else if x.weakly_supported() {
                        "ask-s weak"
                    } else {
                        "ask-s"
                    };
                    (barley_ai::cited_parts(&x.text), class)
                })
                .collect()
        })
        .unwrap_or_default()
}

/// An earlier question of the conversation and its answer, its numbers
/// still to tap.
fn earlier_view(ui: Ui, turn: usize, r: &AskRun, strict: bool, cited: Option<(usize, usize)>) -> Element {
    let answer = r.now.answer.clone();
    let checked = answer.as_ref().and_then(|a| a.as_ref().ok()).map(|a| a.checked.clone());
    let sentences = sentences_of(checked.as_ref(), strict);
    let error = answer.as_ref().and_then(|a| a.as_ref().err().cloned());
    let heading = if turn == 0 { format!("{}: {}", r.label, r.question) } else { r.question.clone() };
    rsx! {
        div { class: "ask-turn", id: "ask-turn-{turn}",
            div { class: "ask-q", "{heading}" }
            if let Some(e) = error {
                div { class: "note bad", "No answer: {e}" }
            } else if sentences.is_empty() {
                p { class: "muted", "No sentence of this answer cites a source and passes the checks." }
            } else {
                p { class: "ask-text",
                    for (parts, class) in sentences {
                        {sentence_view(ui, turn, parts, class)}
                    }
                }
            }
            if let Some((t, n)) = cited && t == turn {
                {cited_view(ui, r.ctx.clone(), n)}
            }
        }
    }
}

fn answer_view(ui: Ui, r: &AskRun, turn: usize, s: &AskUi) -> Element {
    let (strict, open) = (s.strict, s.open);
    let cited = s.cited.filter(|(t, _)| *t == turn).map(|(_, n)| n);
    let follow = s.follow.clone();
    let status = status(r);
    let done = r.now.phase == Phase::Done;
    let answer = r.now.answer.clone();
    let checked = answer.as_ref().and_then(|a| a.as_ref().ok()).map(|a| a.checked.clone());
    let written = answer.as_ref().and_then(|a| a.as_ref().ok()).map(|a| a.written.clone());
    // after the answer: its sentences, marked; strict mode keeps the sound ones
    let sentences = sentences_of(checked.as_ref(), strict);
    let flagged = checked.as_ref().map_or(0, |c| c.sentences.iter().filter(|x| !x.sound() || x.weakly_supported()).count());
    let declined = checked.as_ref().is_some_and(|c| c.declined);
    let ended = match written.as_ref().map(|w| w.ended) {
        Some(barley_ai::Ended::Stopped) => Some("Stopped."),
        Some(barley_ai::Ended::Limit) => Some("Cut off at the longest answer allowed."),
        Some(barley_ai::Ended::Repeating) => Some("The model began repeating itself; the answer ends where it did."),
        _ => None,
    };
    let title = r.model.title();
    let timing = written.as_ref().map(|w| {
        if w.prompt_tokens == 0 {
            // a server that doesn't count tokens
            format!("{title} · first words after {:.0} s, written in {:.0} s", w.prompt_ms / 1000.0, w.write_ms / 1000.0)
        } else {
            format!("{title} · read {} tokens in {:.0} s, wrote {} in {:.0} s", w.prompt_tokens, w.prompt_ms / 1000.0, w.written_tokens, w.write_ms / 1000.0)
        }
    });
    let error = answer.as_ref().and_then(|a| a.as_ref().err().cloned());
    let failed = error.is_some();
    let can_save = checked.as_ref().is_some_and(|c| !c.sentences.is_empty() && !c.declined);
    // a note opened and deleted since: it can be saved again; one saved
    // before the last follow-up can take the rest of the conversation
    let note = s.note.clone().filter(|(id, _)| ui.notes.peek().as_ref().is_ok_and(|n| n.get(id).is_some()));
    let saved = note.as_ref().filter(|(_, k)| *k == turn + 1).map(|(id, _)| id.clone());
    let save_label = if note.is_some() { "Add to the note".to_string() } else { String::new() };
    let heading = if turn == 0 { format!("{}: {}", r.label, r.question) } else { r.question.clone() };
    let long = turn >= barley_ai::LONG;
    let notebook = {
        let nb = ui.collect_notebook();
        ui.notes.peek().as_ref().ok().and_then(|n| n.notebook(&nb).map(|b| b.name.clone())).unwrap_or(nb)
    };
    let sources: Vec<(usize, String, String, String, String)> = r.ctx.sources.iter().map(|x| (x.n, x.abbrev.clone(), x.title.clone(), x.label.clone(), x.text.clone())).collect();
    let left_out: Vec<String> = r.ctx.left_out.iter().map(|l| format!("{} ({})", l.title, l.reason)).collect();
    rsx! {
        div { class: "ask-answer", id: "ask-answer",
            div { class: "ask-q", id: "ask-asked", "{heading}" }
            if !status.is_empty() {
                div { class: "muted small", id: "ask-status", "{status}" }
            }
            if let Some(e) = error {
                div { class: "note bad", id: "ask-failed", "No answer: {e}" }
            } else if done && !sentences.is_empty() {
                p { class: "ask-text", id: "ask-text",
                    for (parts, class) in sentences {
                        {sentence_view(ui, turn, parts, class)}
                    }
                }
            } else if done && strict {
                p { class: "muted", id: "ask-text", "No sentence of this answer cites a source and passes the checks." }
            } else {
                p { class: "ask-text", id: "ask-text", "{r.now.text}" }
            }
            if done {
                if let Some(e) = ended {
                    div { class: "muted small", id: "ask-ended", "{e}" }
                }
                if flagged > 0 && !declined {
                    div { class: "muted small", id: "ask-flagged",
                        if flagged == 1 { "1 sentence is marked: " } else { "{flagged} sentences are marked: " }
                        "it cites no source, cites one that isn't there, names a work it doesn't cite, or shares few words with what it cites. "
                    }
                }
                if let Some(n) = cited {
                    {cited_view(ui, r.ctx.clone(), n)}
                }
                div { class: "group wrap",
                    if saved.is_some() {
                        span { class: "muted small", id: "ask-saved", "Saved in {notebook}." }
                        button {
                            id: "ask-open-note",
                            onclick: move |_| {
                                if let Some(id) = &saved {
                                    ui.open_note_tab(id, false);
                                }
                            },
                            "Open the note"
                        }
                    } else if can_save {
                        button {
                            id: "ask-save",
                            title: "Keep this conversation as a note, linked to {r.label}",
                            onclick: move |_| save_answer(ui),
                            if save_label.is_empty() { "Save to {notebook}" } else { "{save_label}" }
                        }
                    }
                    button {
                        id: "ask-strict",
                        class: if strict { "toggle on" } else { "toggle" },
                        title: "Show only the sentences that cite a source and pass the checks",
                        onclick: move |_| {
                            let mut a = ui.ask;
                            let s = a.peek().strict;
                            a.write().strict = !s;
                        },
                        "Strict"
                    }
                }
                if let Some(t) = timing {
                    div { class: "muted small", id: "ask-timing", "{t}" }
                }
                if !failed {
                    div { class: "ask-row ask-follow-row",
                        span { class: "muted small", "Follow up" }
                        input {
                            id: "ask-follow",
                            class: "searchfield",
                            value: "{follow}",
                            oninput: move |e| {
                                let mut a = ui.ask;
                                a.write().follow = e.value();
                            },
                            onkeydown: move |e| {
                                if is_enter(&e.key()) {
                                    follow_up(ui);
                                }
                            },
                        }
                        button { id: "ask-follow-go", disabled: follow.trim().is_empty(), onclick: move |_| follow_up(ui), "Ask" }
                    }
                    if long {
                        div { class: "muted small", id: "ask-long", "Small models lose track in long conversations. For something new, ask a new question at the top." }
                    }
                }
            }
            div { class: "sheet-group", "SOURCES" }
            for (n, abbrev, title, label, text) in sources {
                button {
                    class: if open == Some(n) { "sheet-item on" } else { "sheet-item" },
                    id: "ask-src-{n}",
                    onclick: move |_| {
                        let mut a = ui.ask;
                        let o = a.peek().open;
                        a.write().open = if o == Some(n) { None } else { Some(n) };
                    },
                    span { "[{n}] {abbrev}  " }
                    span { class: "pop-hint", "· {title}, {label}" }
                }
                if open == Some(n) {
                    div { class: "ask-src-text", id: "ask-src-text-{n}", "{text}" }
                    div { class: "group wrap ask-src-go",
                        button {
                            id: "ask-src-go-{n}",
                            onclick: {
                                let ctx = r.ctx.clone();
                                move |_| read_in_context(ui, &ctx, n)
                            },
                            "Read in context"
                        }
                    }
                }
            }
            if !left_out.is_empty() {
                div { class: "muted small", id: "ask-left-out", "Not used: {left_out.join(\"; \")}" }
            }
        }
    }
}

/// Settings › Study assistant: the models, downloaded, checked and chosen.
pub(super) fn assistant_settings(ui: Ui) -> Element {
    let store = ui.store();
    let engine = assistant::chosen(&store);
    let chosen = match &engine {
        Some(Engine::Device(m)) => Some(m.id),
        _ => None,
    };
    let on_server = matches!(engine, Some(Engine::Server(_)));
    let on_paired = match &engine {
        Some(Engine::Paired(p)) => Some(p.clone()),
        _ => None,
    };
    // redrawn while a download or check runs
    let _tick = (ui.ask_tick)();
    // element ids without the dots of ids like "qwen3.5-4b" (CSS selectors)
    let rows: Vec<(&'static ModelInfo, FileState, String)> = barley_ai::CATALOG.iter().map(|m| (m, assistant::file_state(&store, m), m.id.replace('.', "-"))).collect();
    let gb = |b: u64| format!("{:.1} GB", b as f64 / 1e9);
    rsx! {
        h3 { "Study assistant" }
        p { class: "plan-meta", "Answers questions about a passage from the sources in your library, each sentence citing one. Open it with + on a row of tabs." }
        div { class: "sheet-group ask-group", "ON THIS DEVICE" }
        if !assistant::LOCAL {
            p { class: "plan-meta", id: "no-local", "Not on phones yet: that comes after testing on real devices. Meanwhile, use a model on a server, such as your own computer." }
        } else {
            p { class: "plan-meta",
                "Nothing is sent anywhere. A model is a large download, checked against its fingerprint before it is used."
            }
            for (m, state, key) in rows {
                div { class: "model-row", id: "model-{key}",
                    div {
                        div { "{m.title}" span { class: "pop-hint", " · {gb(m.bytes)} · needs about {gb(m.peak_mb as u64 * 1_000_000)} of memory · {m.license}" } }
                        div { class: "muted small", "{m.note}" }
                        match &state {
                            FileState::Downloading(n) => rsx! { div { class: "muted small", id: "model-{key}-progress", "Downloading… {gb(*n)} of {gb(m.bytes)}" } },
                            FileState::Checking(n) => rsx! { div { class: "muted small", id: "model-{key}-progress", "Checking… {n * 100 / m.bytes.max(1)}%" } },
                            FileState::Failed(e) => rsx! { div { class: "note bad", id: "model-{key}-error", "{e}" } },
                            FileState::Unchecked => rsx! { div { class: "muted small", id: "model-{key}-progress", "Found in the models folder, not yet checked." } },
                            _ => rsx! {},
                        }
                    }
                    div { class: "group",
                        match state {
                            FileState::Ready => rsx! {
                                if chosen == Some(m.id) {
                                    span { class: "muted small", id: "model-{key}-chosen", "In use" }
                                } else {
                                    button {
                                        id: "model-{key}-use",
                                        onclick: move |_| {
                                            let mut sm = ui.settings_msg;
                                            sm.set(assistant::choose(&ui.store(), m).err());
                                            let mut t = ui.ask_tick;
                                            t += 1;
                                        },
                                        "Use"
                                    }
                                }
                                button {
                                    id: "model-{key}-delete",
                                    onclick: move |_| {
                                        let mut sm = ui.settings_msg;
                                        sm.set(assistant::delete(&ui.store(), m).err());
                                        let mut t = ui.ask_tick;
                                        t += 1;
                                    },
                                    "Delete"
                                }
                            },
                            FileState::Downloading(_) | FileState::Checking(_) => rsx! {},
                            FileState::Unchecked => rsx! {
                                button { id: "model-{key}-check", onclick: move |_| start_job(ui, m, assistant::check_file), "Check" }
                            },
                            FileState::Missing | FileState::Failed(_) => rsx! {
                                button { id: "model-{key}-get", onclick: move |_| start_job(ui, m, assistant::download), "Download" }
                            },
                        }
                    }
                }
            }
        }
        {paired_settings(ui, on_paired)}
        {server_settings(ui, on_server)}
    }
}

/// Settings › Study assistant › On your other devices: a paired computer's
/// model used from here, and this one's offered to the others.
fn paired_settings(ui: Ui, using: Option<Paired>) -> Element {
    let st = ui.sync_status.read().clone();
    let a = ui.ask.read();
    let (found, finding) = (a.paired_found.clone(), a.finding_paired);
    drop(a);
    let store = ui.store();
    let serves = assistant::serves(&store);
    let me = crate::syncdata::device_name();
    rsx! {
        div { class: "sheet-group ask-group", id: "paired-section", "ON YOUR OTHER DEVICES" }
        if !st.paired || st.devices.is_empty() {
            p { class: "plan-meta", id: "paired-none",
                "Pair this device with your computer in Settings › Sync, and it can use the computer's model: questions go to it encrypted, on the same network, or through the relay if you turned that on."
            }
        } else {
            p { class: "plan-meta",
                "Use the model on another of your devices, such as your computer, with Barley open there (or syncing in the background) and \"Answer my other devices\" on. Your question and the sources' text go to it encrypted, and nowhere else unless it uses a server."
            }
            if let Some(p) = &using {
                div { class: "group", id: "paired-chosen",
                    span { class: "muted small", "In use: {p.model} on {p.name}" }
                    button {
                        id: "paired-stop",
                        onclick: move |_| {
                            let mut sm = ui.settings_msg;
                            sm.set(assistant::stop_using_paired(&ui.store()).err());
                            let mut t = ui.ask_tick;
                            t += 1;
                        },
                        "Stop using it"
                    }
                }
            }
            div { class: "group",
                button { id: "paired-find", disabled: finding, onclick: move |_| find_paired(ui), if finding { "Asking your devices…" } else { "Look on my devices" } }
            }
            if let Some(found) = found {
                div { class: "paired-found", id: "paired-found",
                    for (i, (id, name, r)) in found.into_iter().enumerate() {
                        match r {
                            Ok(info) => rsx! {
                                div { class: "model-row", id: "paired-{i}",
                                    div {
                                        div { "{info.model}" span { class: "pop-hint", " · on {name}" } }
                                        if info.server {
                                            div { class: "muted small", "{name} passes questions to a server ({info.on}): only resources whose licence lets their text be passed on are used." }
                                        }
                                    }
                                    if using.as_ref().is_some_and(|p| p.id == id && p.model == info.model) {
                                        span { class: "muted small", "In use" }
                                    } else {
                                        button {
                                            id: "paired-{i}-use",
                                            onclick: {
                                                let p = Paired { id: id.clone(), name: name.clone(), model: info.model.clone(), on: info.on.clone(), server: info.server };
                                                move |_| {
                                                    let mut sm = ui.settings_msg;
                                                    sm.set(assistant::use_paired(&ui.store(), p.clone()).err());
                                                    let mut t = ui.ask_tick;
                                                    t += 1;
                                                }
                                            },
                                            "Use"
                                        }
                                    }
                                }
                            },
                            Err(e) => {
                                let said = if e.starts_with(name.as_str()) { e.clone() } else { format!("{name}: {e}") };
                                let said = said.trim_end_matches('.');
                                let hint = if e.contains("could not be reached") {
                                    " Is Barley open there, or syncing in the background? Away from home, both need a relay (Settings › Sync)."
                                } else {
                                    ""
                                };
                                rsx! { div { class: "note", id: "paired-{i}", "{said}.{hint}" } }
                            }
                        }
                    }
                }
            }
        }
        if assistant::LOCAL {
            div { class: "group serve-group",
                button {
                    id: "serve-others",
                    class: if serves { "toggle on" } else { "toggle" },
                    onclick: move |_| {
                        let mut sm = ui.settings_msg;
                        sm.set(assistant::set_serves(&ui.store(), !serves).err());
                        let mut t = ui.ask_tick;
                        t += 1;
                    },
                    "Answer my other devices"
                }
            }
            p { class: "plan-meta", id: "serve-note",
                if serves {
                    "Your paired devices can ask with the model chosen on {me} while Barley is open here, or syncing in the background. Only your paired devices are answered."
                } else {
                    "Let your paired devices (your phone) use the model chosen on {me}."
                }
            }
        }
    }
}

/// Ask the paired devices what models they answer with, off the UI thread.
fn find_paired(ui: Ui) {
    let Some(sync) = ui.sync.peek().clone() else {
        let mut a = ui.ask;
        a.write().paired_found = Some(vec![]);
        return;
    };
    let requester = sync.requester();
    let devices: Vec<(String, String)> = ui.sync_status.peek().devices.iter().map(|d| (d.id.clone(), d.name.clone())).collect();
    let mut a = ui.ask;
    {
        let mut w = a.write();
        w.finding_paired = true;
        w.paired_found = None;
    }
    let out: std::sync::Arc<std::sync::Mutex<Option<Vec<assistant::Found>>>> = Default::default();
    let o = out.clone();
    std::thread::spawn(move || {
        let r = assistant::paired_models(&requester, devices);
        *o.lock().unwrap_or_else(|e| e.into_inner()) = Some(r);
    });
    spawn(async move {
        loop {
            sleep_ms(200).await;
            let r = out.lock().unwrap_or_else(|e| e.into_inner()).take();
            if let Some(r) = r {
                let mut w = a.write();
                w.finding_paired = false;
                w.paired_found = Some(r);
                break;
            }
        }
    });
}

/// Settings › Study assistant › On a server: the address, a key if the
/// server needs one, and the model, found by asking the server.
fn server_settings(ui: Ui, on_server: bool) -> Element {
    let a = ui.ask.read();
    let form = a.server_form.clone().unwrap_or_else(|| assistant::server(&ui.store()));
    let models = a.server_models.clone();
    let finding = a.finding;
    let editing_key = a.editing_key;
    drop(a);
    // a saved key is never shown (the renderer has no masked field)
    let key_hidden = !editing_key && !form.key.trim().is_empty() && form.key == assistant::server(&ui.store()).key;
    let can_use = !form.address.trim().is_empty() && !form.model.trim().is_empty();
    let edit = move |f: fn(&mut Server, String), v: String| {
        let cur = ui.ask.peek().server_form.clone().unwrap_or_else(|| assistant::server(&ui.store()));
        let mut next = cur;
        f(&mut next, v);
        let mut a = ui.ask;
        a.write().server_form = Some(next);
    };
    rsx! {
        div { class: "sheet-group ask-group", id: "server-section", "ON A SERVER" }
        p { class: "plan-meta",
            "Your own computer running a model (llama.cpp's server, Ollama, LM Studio, LocalAI…), or a service you choose. Your question and the sources' text are sent there, only from resources whose licence lets their text be passed on. Plain http only to a computer on your own network; https elsewhere, through Tor when it is on."
        }
        div { class: "server-form",
            label { class: "muted small", r#for: "server-address", "Address" }
            input {
                id: "server-address",
                class: "searchfield",
                placeholder: "Address, e.g. http://192.168.1.20:8080/v1",
                value: "{form.address}",
                oninput: move |e| edit(|s, v| s.address = v, e.value()),
            }
            label { class: "muted small", r#for: "server-key", "Key (only if the server needs one; a computer of your own usually doesn't)" }
            if key_hidden {
                div { class: "group", id: "server-key-saved",
                    span { class: "muted small", "A key is saved (not shown)." }
                    button {
                        id: "server-key-change",
                        onclick: move |_| {
                            edit(|s, v| s.key = v, String::new());
                            let mut a = ui.ask;
                            a.write().editing_key = true;
                        },
                        "Change"
                    }
                    button {
                        id: "server-key-remove",
                        onclick: move |_| {
                            edit(|s, v| s.key = v, String::new());
                            let mut a = ui.ask;
                            a.write().editing_key = true;
                        },
                        "Remove"
                    }
                }
            } else {
                input {
                    id: "server-key",
                    class: "searchfield",
                    value: "{form.key}",
                    oninput: move |e| edit(|s, v| s.key = v, e.value()),
                }
            }
            label { class: "muted small", r#for: "server-model", "Model" }
            input {
                id: "server-model",
                class: "searchfield",
                placeholder: "Its name on the server: Find models lists them",
                value: "{form.model}",
                oninput: move |e| edit(|s, v| s.model = v, e.value()),
            }
        }
        div { class: "group",
            button { id: "server-find", disabled: finding || form.address.trim().is_empty(), onclick: move |_| find_models(ui), if finding { "Asking the server…" } else { "Find models" } }
            if on_server {
                button {
                    id: "server-stop",
                    onclick: move |_| {
                        let mut sm = ui.settings_msg;
                        sm.set(assistant::stop_using_server(&ui.store()).err());
                        let mut t = ui.ask_tick;
                        t += 1;
                    },
                    "Stop using it"
                }
            }
            if !on_server || can_use {
                button {
                    id: "server-use",
                    disabled: !can_use,
                    onclick: move |_| {
                        let form = ui.ask.peek().server_form.clone().unwrap_or_else(|| assistant::server(&ui.store()));
                        let r = assistant::use_server(&ui.store(), form);
                        if r.is_ok() {
                            let mut a = ui.ask;
                            a.write().editing_key = false;
                        }
                        let mut sm = ui.settings_msg;
                        sm.set(r.err());
                        let mut t = ui.ask_tick;
                        t += 1;
                    },
                    if on_server { "Save" } else { "Use" }
                }
            }
            if on_server {
                span { class: "muted small", id: "server-chosen", "In use" }
            }
        }
        match models {
            Some(Ok(names)) if names.is_empty() => rsx! { div { class: "note", id: "server-models", "The server answered, but offers no models." } },
            Some(Ok(names)) => rsx! {
                div { class: "server-models", id: "server-models",
                    span { class: "muted small", "The server offers: " }
                    for (i, n) in names.into_iter().enumerate() {
                        button {
                            class: if n == form.model.trim() { "chip on" } else { "chip" },
                            id: "server-model-{i}",
                            onclick: { let n = n.clone(); move |_| edit(|s, v| s.model = v, n.clone()) },
                            "{n}"
                        }
                    }
                }
            },
            Some(Err(e)) => rsx! { div { class: "note bad", id: "server-error", "{e}" } },
            None => rsx! {},
        }
    }
}

/// What a server said it offers, or why it couldn't say.
type Offered = Result<Vec<String>, String>;

/// Ask the server what it offers (which also shows the address and key
/// work), off the UI thread.
fn find_models(ui: Ui) {
    let form = ui.ask.peek().server_form.clone().unwrap_or_else(|| assistant::server(&ui.store()));
    let mut a = ui.ask;
    {
        let mut w = a.write();
        w.finding = true;
        w.server_models = None;
    }
    let out: std::sync::Arc<std::sync::Mutex<Option<Offered>>> = Default::default();
    let o = out.clone();
    let store = ui.store();
    std::thread::spawn(move || {
        let r = assistant::list_models(&store, &form);
        *o.lock().unwrap_or_else(|e| e.into_inner()) = Some(r);
    });
    spawn(async move {
        loop {
            sleep_ms(200).await;
            let r = out.lock().unwrap_or_else(|e| e.into_inner()).take();
            if let Some(r) = r {
                let mut w = a.write();
                w.finding = false;
                w.server_models = Some(r);
                break;
            }
        }
    });
}

/// Download or check a model, redrawing Settings while it runs.
fn start_job(ui: Ui, m: &'static ModelInfo, job: fn(barley_core::Store, &'static ModelInfo)) {
    job(ui.store(), m);
    let mut t = ui.ask_tick;
    t += 1;
    spawn(async move {
        loop {
            sleep_ms(500).await;
            let mut t = ui.ask_tick;
            t += 1;
            if !assistant::busy() {
                break;
            }
        }
    });
}
