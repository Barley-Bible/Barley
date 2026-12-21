//! The local AI spike (D36 step 1): how fast candidate models read a
//! prompt and write on this device, how much memory they take, and how
//! well they answer study questions from sources Barley retrieves, citing
//! them. Not part of Barley.
//!
//! ```text
//! ai-spike bench --model M.gguf [--threads N] [--prompt 1500] [--write 128]
//! ai-spike ask --model M.gguf --library DIR --questions Q.json [--out R.json] [--only ID] [--threads N]
//! ai-spike sources --library DIR --questions Q.json [--only ID]   (what each question is given)
//! ai-spike recheck --library DIR --questions Q.json --results R.json [--model M.gguf] [--out C.json]
//!   (a v3 run's answers checked again: each cited sentence's support, and
//!   with a model, its verdict on whether the cited sources say it)
//! (bench, ask and recheck: [--gpu-layers N] offloaded with a Vulkan build)
//! (ask and sources: [--v 1|2|3] the prompt and retrieval version, 2 by
//! default; 3 is barley-ai's retrieval, prompt and checker;
//! [--budget CHARS] of sources, 6000 by default)
//! ```

use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::time::Instant;

use anyhow::{Context, Result, anyhow, bail};
use barley_core::Library;
use llama_cpp_2::context::params::LlamaContextParams;
use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::llama_batch::LlamaBatch;
use llama_cpp_2::model::LlamaModel;
use llama_cpp_2::model::params::LlamaModelParams;
use llama_cpp_2::sampling::LlamaSampler;
use serde::{Deserialize, Serialize};

struct Args {
    cmd: String,
    model: PathBuf,
    library: Option<PathBuf>,
    questions: Option<PathBuf>,
    out: Option<PathBuf>,
    results: Option<PathBuf>,
    only: Option<String>,
    threads: i32,
    prompt: usize,
    write: usize,
    ctx: u32,
    /// layers offloaded to the GPU (builds with the vulkan feature); 0: CPU
    gpu_layers: u32,
    /// prompt and retrieval version
    v: u32,
    /// characters of sources
    budget: usize,
    /// a model on a server instead of a file (OpenAI-style API, as Barley
    /// uses it): address, the model's name there, and a file holding a key
    server: Option<String>,
    server_model: Option<String>,
    key_file: Option<PathBuf>,
    /// also give lexicon entries and dictionary articles (barley-ai's `words`)
    words: bool,
}

fn args() -> Result<Args> {
    let mut it = std::env::args().skip(1);
    let cmd = it.next().ok_or_else(|| anyhow!("bench or ask"))?;
    let mut a = Args { cmd, model: PathBuf::new(), library: None, questions: None, out: None, results: None, only: None, threads: 0, prompt: 1500, write: 128, ctx: 4096, gpu_layers: 0, v: 2, budget: SOURCE_BUDGET, server: None, server_model: None, key_file: None, words: false };
    while let Some(k) = it.next() {
        let mut v = || it.next().ok_or_else(|| anyhow!("{k} needs a value"));
        match k.as_str() {
            "--model" => a.model = v()?.into(),
            "--library" => a.library = Some(v()?.into()),
            "--questions" => a.questions = Some(v()?.into()),
            "--out" => a.out = Some(v()?.into()),
            "--results" => a.results = Some(v()?.into()),
            "--only" => a.only = Some(v()?),
            "--threads" => a.threads = v()?.parse()?,
            "--prompt" => a.prompt = v()?.parse()?,
            "--write" => a.write = v()?.parse()?,
            "--ctx" => a.ctx = v()?.parse()?,
            "--gpu-layers" => a.gpu_layers = v()?.parse()?,
            "--v" => a.v = v()?.parse()?,
            "--budget" => a.budget = v()?.parse()?,
            "--server" => a.server = Some(v()?),
            "--server-model" => a.server_model = Some(v()?),
            "--key-file" => a.key_file = Some(v()?.into()),
            "--words" => a.words = true,
            _ => bail!("unknown argument {k}"),
        }
    }
    if a.threads == 0 {
        // the performance cores, roughly: llama.cpp slows down on the small ones
        a.threads = std::thread::available_parallelism().map(|n| (n.get() / 2).max(1) as i32).unwrap_or(4);
    }
    Ok(a)
}

/// Peak resident memory of this process so far, in MB (Linux and Android).
fn peak_mb() -> f64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| s.lines().find(|l| l.starts_with("VmHWM:")).and_then(|l| l.split_whitespace().nth(1)?.parse::<f64>().ok()))
        .map(|kb| kb / 1024.0)
        .unwrap_or(0.0)
}

/// A model loaded with a context to run prompts in.
struct Engine {
    backend: LlamaBackend,
    model: LlamaModel,
    template: String,
    threads: i32,
    ctx: u32,
    load_ms: f64,
}

#[derive(Debug, Default, Serialize)]
struct Run {
    prompt_tokens: usize,
    prompt_ms: f64,
    written_tokens: usize,
    write_ms: f64,
    /// to the first token written, from the start (reading the prompt included)
    first_token_ms: f64,
    text: String,
    /// stopped because it began repeating a sentence it had written
    repeated: bool,
}

impl Run {
    fn read_rate(&self) -> f64 {
        self.prompt_tokens as f64 / (self.prompt_ms / 1000.0)
    }
    fn write_rate(&self) -> f64 {
        self.written_tokens as f64 / (self.write_ms / 1000.0)
    }
}

impl Engine {
    fn load(path: &Path, threads: i32, ctx: u32, gpu_layers: u32) -> Result<Engine> {
        let mut backend = LlamaBackend::init()?;
        backend.void_logs();
        let t = Instant::now();
        let model = LlamaModel::load_from_file(&backend, path, &LlamaModelParams::default().with_n_gpu_layers(gpu_layers)).with_context(|| format!("loading {}", path.display()))?;
        let load_ms = t.elapsed().as_secs_f64() * 1000.0;
        let template = model.meta_val_str("tokenizer.chat_template").unwrap_or_default();
        Ok(Engine { backend, model, template, threads, ctx, load_ms })
    }

    /// The prompt for a chat, from the model's own template (rendered
    /// here, so that thinking can be turned off).
    fn chat(&self, system: &str, user: &str) -> Result<String> {
        if self.template.is_empty() {
            bail!("the model has no chat template");
        }
        let mut env = minijinja::Environment::new();
        minijinja_contrib::add_to_environment(&mut env);
        env.set_unknown_method_callback(minijinja_contrib::pycompat::unknown_method_callback);
        env.add_function("raise_exception", |m: String| -> std::result::Result<String, minijinja::Error> { Err(minijinja::Error::new(minijinja::ErrorKind::InvalidOperation, m)) });
        env.add_function("strftime_now", |_f: String| "18 December 2026".to_string());
        // `{% generation %}` (Hugging Face's, marking what the model writes,
        // for training) changes nothing when rendering: dropped
        let mut template = self.template.clone();
        for tag in ["generation", "endgeneration"] {
            for (open, close) in [("{%-", "-%}"), ("{%-", "%}"), ("{%", "-%}"), ("{%", "%}")] {
                template = template.replace(&format!("{open} {tag} {close}"), "");
            }
        }
        env.add_template_owned("chat", template)?;
        let v = self.model.vocab();
        let bos = String::from_utf8_lossy(&v.token_to_piece(v.bos(), true, None)).into_owned();
        let eos = String::from_utf8_lossy(&v.token_to_piece(v.eos(), true, None)).into_owned();
        let text = env.get_template("chat")?.render(minijinja::context! {
            messages => vec![
                minijinja::context! { role => "system", content => system },
                minijinja::context! { role => "user", content => user },
            ],
            add_generation_prompt => true,
            enable_thinking => false,
            bos_token => bos,
            eos_token => eos,
        })?;
        Ok(text)
    }

    /// Read `prompt` and write up to `max` tokens (greedy, so runs compare).
    fn run(&self, prompt: &str, max: usize) -> Result<Run> {
        let params = LlamaContextParams::default()
            .with_n_ctx(NonZeroU32::new(self.ctx))
            .with_n_batch(512)
            .with_n_threads(self.threads)
            .with_n_threads_batch(self.threads);
        let mut ctx = self.model.new_context(&self.backend, params)?;
        // (the template already put in the start token where the model wants it)
        let vocab = self.model.vocab();
        let tokens = vocab.tokenize(prompt.as_bytes(), false, true);
        if tokens.len() + max >= self.ctx as usize {
            bail!("the prompt ({} tokens) and answer don't fit in {} tokens", tokens.len(), self.ctx);
        }
        let start = Instant::now();
        let mut batch = LlamaBatch::new(512, 1);
        let last = tokens.len() - 1;
        for (chunk_at, chunk) in tokens.chunks(512).enumerate() {
            batch.clear();
            for (j, t) in chunk.iter().enumerate() {
                let i = chunk_at * 512 + j;
                batch.add(*t, i as i32, &[0], i == last)?;
            }
            ctx.decode(&mut batch)?;
        }
        let prompt_ms = start.elapsed().as_secs_f64() * 1000.0;
        let mut sampler = LlamaSampler::greedy();
        let mut out: Vec<u8> = vec![];
        let mut n_cur = tokens.len() as i32;
        let mut written = 0;
        let mut first_token_ms = 0.0;
        let mut repeated = false;
        let write_start = Instant::now();
        while written < max {
            let t = sampler.sample(&ctx, batch.n_tokens() - 1);
            sampler.accept(t);
            if written == 0 {
                first_token_ms = start.elapsed().as_secs_f64() * 1000.0;
            }
            written += 1;
            if vocab.is_eog(t) {
                break;
            }
            out.extend(vocab.token_to_piece(t, false, None));
            if let Some(cut) = repeated_sentence(&out) {
                out.truncate(cut);
                repeated = true;
                break;
            }
            batch.clear();
            batch.add(t, n_cur, &[0], true)?;
            n_cur += 1;
            ctx.decode(&mut batch)?;
        }
        let write_ms = write_start.elapsed().as_secs_f64() * 1000.0;
        Ok(Run { prompt_tokens: tokens.len(), prompt_ms, written_tokens: written, write_ms, first_token_ms, text: String::from_utf8_lossy(&out).into_owned(), repeated })
    }
}

/// Where to cut when the text just finished a sentence (of some length)
/// that it had already written: small models loop.
fn repeated_sentence(out: &[u8]) -> Option<usize> {
    let s = std::str::from_utf8(out).ok()?;
    let body = s.trim_end();
    if !body.ends_with(['.', '!', '?']) || body.len() < 2 {
        return None;
    }
    let start = body[..body.len() - 1].rfind(['.', '!', '?', '\n']).map_or(0, |i| i + 1);
    let last = body[start..].trim();
    (last.len() >= 30 && body[..start].contains(last)).then_some(start)
}

fn bench(a: &Args) -> Result<()> {
    let e = Engine::load(&a.model, a.threads, a.ctx, a.gpu_layers)?;
    // a prompt of about the asked size: real text, repeated
    let filler = "In the beginning God created the heavens and the earth. Now the earth was formless and void, and darkness was over the surface of the deep. ";
    let mut body = String::new();
    while e.model.vocab().tokenize(body.as_bytes(), false, false).len() < a.prompt {
        body.push_str(filler);
    }
    let prompt = e.chat("You are a helpful assistant.", &format!("{body}\n\nWrite a long summary of the text above."))?;
    let r = e.run(&prompt, a.write)?;
    println!(
        "{}\tthreads {}\tload {:.1} s\tread {} tokens {:.1} s ({:.1}/s)\twrite {} tokens ({:.1}/s)\tfirst word {:.1} s\tpeak {:.0} MB",
        a.model.file_name().unwrap_or_default().to_string_lossy(),
        a.threads,
        e.load_ms / 1000.0,
        r.prompt_tokens,
        r.prompt_ms / 1000.0,
        r.read_rate(),
        r.written_tokens,
        r.write_rate(),
        r.first_token_ms / 1000.0,
        peak_mb()
    );
    Ok(())
}

/// A study question, with what a good answer cites.
#[derive(Debug, Deserialize)]
struct Question {
    id: String,
    /// The passage the question is about (what Barley would have open).
    passage: String,
    question: String,
    /// What a good answer cites, any of them: a resource's abbreviation,
    /// or a kind ("bible", "commentary").
    #[serde(default)]
    expect: Vec<String>,
    /// The sources don't answer it: a good answer says so.
    #[serde(default)]
    unanswerable: bool,
    /// A follow-up asked after the answer (with the conversation, as the
    /// app asks it), and what a good answer to it cites.
    #[serde(default)]
    follow: Option<String>,
    #[serde(default)]
    follow_expect: Vec<String>,
}

/// A source given to the model: its number is how it is cited.
#[derive(Debug, Serialize)]
struct Source {
    n: usize,
    /// "bible" or "commentary"
    kind: &'static str,
    resource: String,
    /// the resource's full title
    title: String,
    label: String,
    text: String,
}

/// About this many characters of sources (some 1,500 tokens: what a
/// phone reads in about 20 s).
const SOURCE_BUDGET: usize = 6000;
/// The most of one commentary section given.
const SECTION_MAX: usize = 1800;

fn clip(s: &str, max: usize) -> String {
    if s.len() <= max {
        return s.to_string();
    }
    let mut end = max;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    // at a sentence end if there is one near
    let cut = &s[..end];
    match cut.rfind(". ") {
        Some(i) if i > max / 2 => format!("{} …", &cut[..=i]),
        _ => format!("{cut} …"),
    }
}

fn runs_text(runs: &[barley_core::lexicon::Run]) -> String {
    let mut s = String::new();
    for r in runs {
        if r.break_before.is_some() && !s.is_empty() && !s.ends_with(' ') {
            s.push(' ');
        }
        s.push_str(&r.text);
        s.push_str(&r.after);
    }
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// What Barley retrieves for a question on a passage: the passage in the
/// Bibles, then the commentaries on those verses (narrowest first), within
/// `budget` characters. Version 2 leaves out placeholder sections ("No
/// Barnes text on this verse") and a commentary's introduction to the
/// chapter when it has notes on the verses.
fn retrieve(lib: &Library, passage: &str, v: u32, budget: usize) -> Result<Vec<Source>> {
    // "John 3:3-8": the place, then the last verse
    let (start, end) = match passage.rsplit_once(['-', '–']) {
        Some((a, b)) if b.trim().parse::<u32>().is_ok() => (a, Some(b.trim().parse::<u32>()?)),
        _ => (passage, None),
    };
    let p = barley_core::parse_place(start).map_err(|e| anyhow!("{passage}: {e}"))?;
    let (from, to) = match (p.verse, end) {
        (Some(v), Some(end)) => (v, end),
        (Some(v), None) => (v, v),
        (None, _) => {
            let vs = lib.verses(p.book, p.chapter);
            (*vs.first().ok_or_else(|| anyhow!("{passage} is not in the library"))?, *vs.last().unwrap())
        }
    };
    let ch = lib.chapter(p.book, p.chapter)?;
    let mut sources = vec![];
    let mut used = 0;
    let label = if from == to { format!("{} {}:{from}", p.book.name, p.chapter) } else { format!("{} {}:{from}-{to}", p.book.name, p.chapter) };
    for (i, e) in lib.entries.iter().enumerate() {
        if !e.language.starts_with("en") {
            continue;
        }
        if let Some(t) = ch.verses_text(i, from, to) {
            used += t.len();
            sources.push(Source { n: sources.len() + 1, kind: "bible", resource: e.abbrev.clone(), title: e.title.clone(), label: label.clone(), text: t });
        }
        if sources.len() >= 2 {
            break;
        }
    }
    // the commentaries in turn, one section each round, so that each view
    // is heard: in each, the sections on these verses in order, then its
    // introduction to the chapter
    let mut by: Vec<Vec<barley_core::commentary::CommentaryHit>> = vec![];
    for h in lib.commentary_on(p.book, p.chapter, from, to)? {
        if h.scope == barley_core::commentary::Scope::Book {
            continue;
        }
        match by.iter_mut().find(|v| v[0].commentary == h.commentary) {
            Some(v) => v.push(h),
            None => by.push(vec![h]),
        }
    }
    for hs in &mut by {
        if v >= 2 && hs.iter().any(|h| h.scope == barley_core::commentary::Scope::Verses) {
            hs.retain(|h| h.scope == barley_core::commentary::Scope::Verses);
        }
        hs.sort_by_key(|h| (h.scope == barley_core::commentary::Scope::Chapter, h.label.clone()));
        hs.reverse();
    }
    let section_max = SECTION_MAX.min((budget.saturating_sub(used)) / by.len().max(1)).max(500);
    'rounds: loop {
        let mut any = false;
        for hs in &mut by {
            let Some(h) = hs.pop() else { continue };
            any = true;
            if used >= budget {
                break 'rounds;
            }
            let text = runs_text(&lib.commentary_text(&h)?);
            if text.is_empty() || v >= 2 && text.len() < 150 && text.contains("text on this verse") {
                continue;
            }
            let text = clip(&text, section_max.min(budget - used));
            used += text.len();
            let c = &lib.commentaries[h.commentary];
            sources.push(Source { n: sources.len() + 1, kind: "commentary", resource: c.abbrev.clone(), title: c.title.clone(), label: h.label.clone(), text });
        }
        if !any {
            break;
        }
    }
    Ok(sources)
}

const SYSTEM: &str = "You are the study assistant in Barley, a Bible app. Answer the user's question using ONLY the numbered sources they give you, never your own knowledge. After each sentence, cite the sources it is based on, like [2] or [1][3]. Keep the answer short: two to five sentences. Where the sources disagree, say so and cite each. If the sources do not answer the question, reply only: The sources here don't answer that.";

/// Version 2: the model cites by number and names no works (Barley shows
/// each citation with its title, so a work can't be misnamed); it says
/// sources differ only where they say opposite things (version 1's "where
/// the sources disagree, say so" made models invent disagreements); plain
/// text; a question about a work that isn't among the sources is declined.
const SYSTEM2: &str = "You are the study assistant in Barley, a Bible app. Answer the user's question using ONLY the numbered sources they give you, never your own knowledge. After each sentence, cite the sources it is based on by number, like [2] or [1][3]. Do not name the sources, their authors or the Bible versions in your answer: the app shows each citation's name. Report what the sources say faithfully; never present one source as another. Only if two sources say opposite things, say that they differ, citing each. Write plain sentences, no headings, lists or bold. Keep the answer short: two to five sentences. If the question asks what a person or work says and that work is not among the sources, or the sources do not answer the question, reply only: The sources here don't answer that.";

fn user_prompt(q: &Question, sources: &[Source], v: u32) -> String {
    let mut s = String::from("Sources:\n\n");
    for src in sources {
        if v >= 2 {
            let kind = if src.kind == "bible" { "Bible" } else { "Commentary" };
            s.push_str(&format!("[{}] {kind}: {}, {}:\n{}\n\n", src.n, src.title, src.label, src.text));
        } else {
            s.push_str(&format!("[{}] {}, {}:\n{}\n\n", src.n, src.resource, src.label, src.text));
        }
    }
    s.push_str(&format!("Question about {}: {}", q.passage, q.question));
    s
}

#[derive(Debug, Serialize)]
struct Checked {
    id: String,
    question: String,
    answer: String,
    sources: Vec<String>,
    /// sources cited, by number
    cited: Vec<usize>,
    /// citations to sources that weren't given (errors, D6)
    bad_citations: Vec<usize>,
    sentences: usize,
    uncited_sentences: usize,
    /// a resource expected was cited (or it said the sources don't answer, when that is right)
    good: bool,
    said_no_answer: bool,
    thinking_leaked: bool,
    /// version 3: what barley-ai's checker found
    #[serde(skip_serializing_if = "Option::is_none")]
    ai: Option<AiCheck>,
    run: Run,
}

/// barley-ai's verdict on an answer.
#[derive(Debug, Serialize)]
struct AiCheck {
    /// sentences naming a work they don't cite
    misnamed: usize,
    /// quotations found only in a source not cited, or in none
    quotes_elsewhere: usize,
    quotes_nowhere: usize,
    /// sentences strict mode keeps
    strict_kept: usize,
    declined: bool,
    left_out: Vec<String>,
}

/// Check an answer's citations against the sources given.
fn check(q: &Question, sources: &[Source], run: Run) -> Checked {
    let answer = run.text.trim().to_string();
    let mut cited = vec![];
    let mut bad = vec![];
    let mut sentences = 0;
    let mut uncited = 0;
    // citations: [n] or [n, m]
    let cites_in = |s: &str| -> Vec<usize> {
        let mut v = vec![];
        let mut rest = s;
        while let Some(i) = rest.find('[') {
            let Some(j) = rest[i..].find(']') else { break };
            for part in rest[i + 1..i + j].split([',', ';']) {
                if let Ok(n) = part.trim().trim_start_matches(['S', 's']).parse::<usize>() {
                    v.push(n);
                }
            }
            rest = &rest[i + j + 1..];
        }
        v
    };
    for sentence in answer.split_inclusive(['.', '!', '?']).map(str::trim).filter(|s| s.chars().filter(|c| c.is_alphabetic()).count() > 3) {
        sentences += 1;
        let c = cites_in(sentence);
        if c.is_empty() {
            uncited += 1;
        }
        for n in c {
            if n == 0 || n > sources.len() {
                bad.push(n);
            } else if !cited.contains(&n) {
                cited.push(n);
            }
        }
    }
    // a citation after the last full stop belongs to the last sentence
    let tail_cites = cites_in(answer.rsplit(['.', '!', '?']).next().unwrap_or(""));
    if !tail_cites.is_empty() && uncited > 0 {
        uncited -= 1;
        for n in tail_cites {
            if (1..=sources.len()).contains(&n) && !cited.contains(&n) {
                cited.push(n);
            }
        }
    }
    let lower = answer.to_lowercase().replace('\u{2019}', "'");
    let said_no_answer = lower.contains("don't answer") || lower.contains("do not answer") || lower.contains("doesn't answer");
    let cited_resources: Vec<&str> = cited.iter().filter_map(|n| sources.get(n - 1)).flat_map(|s| [s.resource.as_str(), s.kind]).collect();
    let good = if q.unanswerable { said_no_answer } else { !said_no_answer && bad.is_empty() && (q.expect.is_empty() && !cited.is_empty() || q.expect.iter().any(|e| cited_resources.contains(&e.as_str()))) };
    Checked {
        id: q.id.clone(),
        question: q.question.clone(),
        answer: answer.clone(),
        sources: sources.iter().map(|s| format!("[{}] {} {}", s.n, s.resource, s.label)).collect(),
        cited,
        bad_citations: bad,
        sentences,
        uncited_sentences: uncited,
        good,
        said_no_answer,
        thinking_leaked: lower.contains("<think") || lower.contains("</think"),
        ai: None,
        run,
    }
}

fn ask(a: &Args) -> Result<()> {
    let dir = a.library.as_ref().ok_or_else(|| anyhow!("--library"))?;
    let (lib, problems) = Library::open_dir(dir)?;
    for p in problems {
        eprintln!("not loaded: {p:?}");
    }
    let qs: Vec<Question> = serde_json::from_str(&std::fs::read_to_string(a.questions.as_ref().ok_or_else(|| anyhow!("--questions"))?)?)?;
    let server = match &a.server {
        Some(address) => Some(Server::new(address, a.server_model.as_deref().ok_or_else(|| anyhow!("--server-model"))?, a.key_file.as_deref())?),
        None => None,
    };
    let e = if server.is_none() { Some(Engine::load(&a.model, a.threads, a.ctx, a.gpu_layers)?) } else { None };
    let mut results = vec![];
    for q in qs.iter().filter(|q| a.only.as_ref().is_none_or(|o| &q.id == o)) {
        let (c, followed) = if let Some(sv) = &server {
            if a.v < 3 {
                bail!("--server needs --v 3");
            }
            let (ctx, sources) = retrieve_v3(&lib, q, a.budget, true, a.words)?;
            let run = sv.ask(&ctx, &q.question)?;
            let ai = ai_check(&run.text, &ctx);
            let mut c = check(q, &sources, run);
            c.ai = Some(ai);
            (c, None)
        } else if a.v >= 3 {
            let e = e.as_ref().ok_or_else(|| anyhow!("no model"))?;
            let (ctx, sources) = retrieve_v3(&lib, q, a.budget, false, a.words)?;
            let p = barley_ai::prompt(&ctx, &q.question);
            let run = e.run(&e.chat(p.system, &p.user)?, 400)?;
            let ai = ai_check(&run.text, &ctx);
            let mut c = check(q, &sources, run);
            c.ai = Some(ai);
            let followed = follow_v3(&lib, e, q, &ctx, &c.answer, a.budget, a.words)?;
            (c, followed)
        } else {
            let e = e.as_ref().ok_or_else(|| anyhow!("no model"))?;
            let sources = retrieve(&lib, &q.passage, a.v, a.budget)?;
            let prompt = e.chat(if a.v >= 2 { SYSTEM2 } else { SYSTEM }, &user_prompt(q, &sources, a.v))?;
            let run = e.run(&prompt, 400)?;
            (check(q, &sources, run), None)
        };
        eprintln!(
            "{}\t{}\tread {} ({:.1} s)\twrote {} ({:.1}/s)\tcited {:?} bad {:?} uncited {}/{}\n  {}\n",
            c.id,
            if c.good { "good" } else { "POOR" },
            c.run.prompt_tokens,
            c.run.prompt_ms / 1000.0,
            c.run.written_tokens,
            c.run.write_rate(),
            c.cited,
            c.bad_citations,
            c.uncited_sentences,
            c.sentences,
            c.answer.replace('\n', " ")
        );
        results.push(c);
        if let Some(f) = followed {
            eprintln!("{}\t{}\tread {} ({:.1} s)\tcited {:?} bad {:?} uncited {}/{}\n  {}\n", f.id, if f.good { "good" } else { "POOR" }, f.run.prompt_tokens, f.run.prompt_ms / 1000.0, f.cited, f.bad_citations, f.uncited_sentences, f.sentences, f.answer.replace('\n', " "));
            results.push(f);
        }
    }
    let good = results.iter().filter(|c| c.good).count();
    let n = results.len().max(1);
    let mean = |f: &dyn Fn(&Checked) -> f64| results.iter().map(f).sum::<f64>() / n as f64;
    let summary = serde_json::json!({
        "model": a.server_model.clone().or_else(|| a.model.file_name().map(|f| f.to_string_lossy().into_owned())),
        "server": a.server,
        "words": a.words,
        "version": a.v,
        "budget": a.budget,
        "repeated": results.iter().filter(|c| c.run.repeated).count(),
        "threads": a.threads,
        "load_s": e.as_ref().map_or(0.0, |e| e.load_ms / 1000.0),
        "peak_mb": peak_mb(),
        "questions": results.len(),
        "good": good,
        "bad_citations": results.iter().map(|c| c.bad_citations.len()).sum::<usize>(),
        "uncited_sentences": results.iter().map(|c| c.uncited_sentences).sum::<usize>(),
        "sentences": results.iter().map(|c| c.sentences).sum::<usize>(),
        "thinking_leaked": results.iter().filter(|c| c.thinking_leaked).count(),
        "mean_prompt_tokens": mean(&|c| c.run.prompt_tokens as f64),
        "mean_read_per_s": mean(&|c| c.run.read_rate()),
        "mean_write_per_s": mean(&|c| c.run.write_rate()),
        "mean_first_word_s": mean(&|c| c.run.first_token_ms / 1000.0),
    });
    println!("{summary}");
    if let Some(out) = &a.out {
        std::fs::write(out, serde_json::to_string_pretty(&serde_json::json!({ "summary": summary, "results": results }))?)?;
    }
    Ok(())
}

/// A model on a server, asked as Barley asks it: `barley_ai::server`'s
/// request and stream reader over `sheaf-fetch`. A free tier's limits are
/// waited out: a 429 is retried after a pause.
struct Server {
    fetch: sheaf_fetch::Fetcher,
    address: String,
    model: String,
    key: Option<String>,
}

impl Server {
    fn new(address: &str, model: &str, key_file: Option<&std::path::Path>) -> Result<Server> {
        let key = match key_file {
            Some(f) => Some(std::fs::read_to_string(f)?.trim().to_string()),
            None => None,
        };
        let local = address.starts_with("http://127.0.0.1") || address.starts_with("http://localhost");
        let fetch = sheaf_fetch::Fetcher::new(sheaf_fetch::Options { allow_http: local, timeout: Some(std::time::Duration::from_secs(300)), ..Default::default() })?;
        Ok(Server { fetch, address: address.to_string(), model: model.to_string(), key })
    }

    fn ask(&self, ctx: &barley_ai::Context, question: &str) -> Result<Run> {
        let send = |url: &str, headers: &[(&str, &str)], body: Vec<u8>, on: &mut dyn FnMut(&[u8]) -> bool| -> std::result::Result<(), String> {
            self.fetch.call(&sheaf_fetch::Call { method: "POST", url, headers, body }, 4 << 20, on).map_err(|e| e.to_string())
        };
        let model = barley_ai::server::ServerModel { address: self.address.clone(), key: self.key.clone(), model: self.model.clone(), send: &send };
        let mut wait = 15;
        loop {
            match barley_ai::ask(&model, ctx, question, &mut |_| barley_ai::Flow::Continue) {
                Ok(a) => {
                    let w = a.written;
                    return Ok(Run {
                        prompt_tokens: w.prompt_tokens,
                        prompt_ms: w.prompt_ms,
                        written_tokens: w.written_tokens,
                        write_ms: w.write_ms,
                        first_token_ms: w.prompt_ms,
                        repeated: w.ended == barley_ai::Ended::Repeating,
                        text: w.text,
                    });
                }
                // a reasoning model that thought through all its room: an
                // empty answer, scored as one, rather than the end of the run
                Err(e) if e.contains("used all its room thinking") => {
                    eprintln!("  ({e})");
                    return Ok(Run { prompt_tokens: 0, prompt_ms: 0.0, written_tokens: 0, write_ms: 0.0, first_token_ms: 0.0, repeated: false, text: String::new() });
                }
                Err(e) if e.contains("answered 429") && wait <= 240 => {
                    eprintln!("  (rate limit: waiting {wait} s)");
                    std::thread::sleep(std::time::Duration::from_secs(wait));
                    wait *= 2;
                }
                Err(e) => bail!("{e}"),
            }
        }
    }
}

/// Version 3: barley-ai's retrieval, with the first two English Bibles
/// as before; its sources in the spike's form for the old checks.
fn retrieve_v3(lib: &Library, q: &Question, budget: usize, server: bool, words: bool) -> Result<(barley_ai::Context, Vec<Source>)> {
    let bibles: Vec<usize> = lib.entries.iter().enumerate().filter(|(_, e)| e.language.starts_with("en")).map(|(i, _)| i).take(2).collect();
    let passage = if q.passage.trim().is_empty() { None } else { Some(barley_ai::parse_passage(&q.passage)?) };
    let ask = barley_ai::Ask { passage, question: &q.question, bibles: &bibles, commentaries: None, budget, server, words };
    let ctx = barley_ai::retrieve(lib, &ask)?;
    let sources = to_sources(&ctx);
    Ok((ctx, sources))
}

fn to_sources(ctx: &barley_ai::Context) -> Vec<Source> {
    ctx.sources
        .iter()
        .map(|s| Source {
            n: s.n,
            kind: match s.kind { barley_ai::SourceKind::Bible { .. } => "bible", barley_ai::SourceKind::Commentary { .. } => "commentary", barley_ai::SourceKind::Lexicon { .. } => "lexicon", barley_ai::SourceKind::Dictionary { .. } => "dictionary" },
            resource: s.abbrev.clone(),
            title: s.title.clone(),
            label: s.label.clone(),
            text: s.text.clone(),
        })
        .collect()
}

/// A question's follow-up, asked as the app asks it: the sources kept and
/// added to, the conversation given to the model.
fn follow_v3(lib: &Library, e: &Engine, q: &Question, ctx: &barley_ai::Context, first: &str, budget: usize, words: bool) -> Result<Option<Checked>> {
    let Some(follow) = &q.follow else { return Ok(None) };
    let bibles: Vec<usize> = lib.entries.iter().enumerate().filter(|(_, e)| e.language.starts_with("en")).map(|(i, _)| i).take(2).collect();
    let earlier = [barley_ai::Turn::from_answer(&q.question, &barley_ai::check(first.trim(), ctx))];
    let ask = barley_ai::Ask { passage: ctx.passage, question: follow, bibles: &bibles, commentaries: None, budget, server: false, words };
    let next = barley_ai::follow_up(lib, &ask, &earlier, ctx)?;
    let p = barley_ai::prompt_with(&next, &earlier, follow);
    let run = e.run(&e.chat(p.system, &p.user)?, 400)?;
    let ai = ai_check(&run.text, &next);
    let fq = Question { id: format!("{}+", q.id), passage: q.passage.clone(), question: follow.clone(), expect: q.follow_expect.clone(), unanswerable: false, follow: None, follow_expect: vec![] };
    let mut c = check(&fq, &to_sources(&next), run);
    c.ai = Some(ai);
    Ok(Some(c))
}

fn ai_check(answer: &str, ctx: &barley_ai::Context) -> AiCheck {
    let c = barley_ai::check(answer.trim(), ctx);
    let quotes = || c.sentences.iter().flat_map(|s| s.quotes.iter());
    AiCheck {
        misnamed: c.sentences.iter().filter(|s| !s.misnamed.is_empty()).count(),
        quotes_elsewhere: quotes().filter(|q| matches!(q.found, barley_ai::QuoteFound::Other(_))).count(),
        quotes_nowhere: quotes().filter(|q| q.found == barley_ai::QuoteFound::Nowhere).count(),
        strict_kept: c.sentences.iter().filter(|s| s.sound()).count(),
        declined: c.declined,
        left_out: ctx.left_out.iter().map(|l| format!("{}: {}", l.title, l.reason)).collect(),
    }
}

/// A v3 run's answers checked again with barley-ai: each cited sentence's
/// support (the share of its words in what it cites, and the best other
/// source), and, given a model, its YES/NO on whether the sources say it.
fn recheck(a: &Args) -> Result<()> {
    let dir = a.library.as_ref().ok_or_else(|| anyhow!("--library"))?;
    let (lib, _) = Library::open_dir(dir)?;
    let qs: Vec<Question> = serde_json::from_str(&std::fs::read_to_string(a.questions.as_ref().ok_or_else(|| anyhow!("--questions"))?)?)?;
    let run: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(a.results.as_ref().ok_or_else(|| anyhow!("--results"))?)?)?;
    let budget = run["summary"]["budget"].as_u64().unwrap_or(a.budget as u64) as usize;
    let judge = if a.model.as_os_str().is_empty() { None } else { Some(Engine::load(&a.model, a.threads, a.ctx, a.gpu_layers)?) };
    let mut out = vec![];
    let mut judge_ms = 0.0;
    let mut judged = 0;
    for r in run["results"].as_array().ok_or_else(|| anyhow!("no results"))? {
        let id = r["id"].as_str().unwrap_or_default();
        let Some(q) = qs.iter().find(|q| q.id == id) else { bail!("{id}: not in the questions") };
        let (ctx, sources) = retrieve_v3(&lib, q, budget, false, run["summary"]["words"].as_bool().unwrap_or(false))?;
        let given: Vec<String> = sources.iter().map(|s| format!("[{}] {} {}", s.n, s.resource, s.label)).collect();
        if r["sources"].as_array().map(|v| v.iter().filter_map(|x| x.as_str()).map(str::to_string).collect::<Vec<_>>()) != Some(given) {
            bail!("{id}: retrieval has changed since this run; its sources differ");
        }
        let answer = r["answer"].as_str().unwrap_or_default();
        let c = barley_ai::check(answer, &ctx);
        let mut sents = vec![];
        for s in &c.sentences {
            let verdict = match (&judge, s.cited()) {
                (Some(e), true) => {
                    let p = barley_ai::verify_prompt(&ctx, s);
                    let run = e.run(&e.chat(p.system, &p.user)?, 4)?;
                    judge_ms += run.prompt_ms + run.write_ms;
                    judged += 1;
                    Some(barley_ai::verdict(&run.text))
                }
                _ => None,
            };
            eprintln!(
                "{id}\tsupport {}\telsewhere {}\tverdict {}\t{}",
                s.support.map_or("-".into(), |x| format!("{x:.2}")),
                s.elsewhere.map_or("-".into(), |(n, x)| format!("[{n}] {x:.2}")),
                match verdict {
                    Some(Some(true)) => "YES",
                    Some(Some(false)) => "NO",
                    Some(None) => "?",
                    None => "-",
                },
                s.text
            );
            sents.push(serde_json::json!({
                "text": s.text, "cites": s.cites, "support": s.support,
                "elsewhere": s.elsewhere, "verdict": verdict.flatten(), "judged": verdict.is_some(),
            }));
        }
        out.push(serde_json::json!({ "id": id, "sentences": sents }));
    }
    let summary = serde_json::json!({
        "results": a.results, "judge": a.model.file_name().map(|f| f.to_string_lossy().into_owned()),
        "judged": judged, "mean_judge_s": if judged > 0 { judge_ms / judged as f64 / 1000.0 } else { 0.0 },
    });
    println!("{summary}");
    if let Some(o) = &a.out {
        std::fs::write(o, serde_json::to_string_pretty(&serde_json::json!({ "summary": summary, "answers": out }))?)?;
    }
    Ok(())
}

/// The sources each question is given, as the model sees them, to check
/// answers against by hand.
fn show_sources(a: &Args) -> Result<()> {
    let dir = a.library.as_ref().ok_or_else(|| anyhow!("--library"))?;
    let (lib, _) = Library::open_dir(dir)?;
    let qs: Vec<Question> = serde_json::from_str(&std::fs::read_to_string(a.questions.as_ref().ok_or_else(|| anyhow!("--questions"))?)?)?;
    for q in qs.iter().filter(|q| a.only.as_ref().is_none_or(|o| &q.id == o)) {
        if a.v >= 3 {
            let (ctx, _) = retrieve_v3(&lib, q, a.budget, false, a.words)?;
            println!("=== {}\n{}\n", q.id, barley_ai::prompt(&ctx, &q.question).user);
        } else {
            println!("=== {}\n{}\n", q.id, user_prompt(q, &retrieve(&lib, &q.passage, a.v, a.budget)?, a.v));
        }
    }
    Ok(())
}

fn main() -> Result<()> {
    let a = args()?;
    match a.cmd.as_str() {
        "bench" => bench(&a),
        "ask" => ask(&a),
        "sources" => show_sources(&a),
        "recheck" => recheck(&a),
        c => bail!("unknown command {c}: bench, ask or sources"),
    }
}
