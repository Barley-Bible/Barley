//! Ask a downloaded model about a passage, from the command line.
//!
//! ```text
//! cargo run --release --example ask -- --library DIR --models DIR [--model gemma-4-e2b] \
//!     [--budget 3000] [--threads N] "John 3:3-8" "What does it mean to be born again?"
//! ```
//!
//! `--models` holds the model files under their catalogue names (searched
//! one folder deep, so a download folder per model works too). The answer
//! streams as it is written, then its sources and the checks follow.

use std::io::Write;
use std::path::{Path, PathBuf};

use barley_ai::Flow;

fn find(dir: &Path, file: &str) -> Option<PathBuf> {
    let direct = dir.join(file);
    if direct.is_file() {
        return Some(direct);
    }
    std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path().join(file)).find(|p| p.is_file())
}

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let (mut library, mut models, mut model, mut budget, mut threads) = (None, None, "gemma-4-e2b".to_string(), 3000, None);
    let mut rest = vec![];
    while let Some(a) = args.next() {
        let mut v = || args.next().ok_or(format!("{a} needs a value"));
        match a.as_str() {
            "--library" => library = Some(PathBuf::from(v()?)),
            "--models" => models = Some(PathBuf::from(v()?)),
            "--model" => model = v()?,
            "--budget" => budget = v()?.parse().map_err(|e| format!("--budget: {e}"))?,
            "--threads" => threads = Some(v()?.parse().map_err(|e| format!("--threads: {e}"))?),
            _ => rest.push(a),
        }
    }
    let [passage, question] = <[String; 2]>::try_from(rest).map_err(|_| "give a passage and a question".to_string())?;
    let info = barley_ai::model_info(&model).ok_or(format!("no model {model}; the catalogue has {:?}", barley_ai::CATALOG.iter().map(|m| m.id).collect::<Vec<_>>()))?;
    let models = models.ok_or("--models DIR")?;
    let file = find(&models, info.file).ok_or(format!("{} not found in {}", info.file, models.display()))?;
    let (lib, _) = barley_core::Library::open_dir(&library.ok_or("--library DIR")?).map_err(|e| e.to_string())?;

    let bibles: Vec<usize> = lib.entries.iter().enumerate().filter(|(_, e)| e.language.starts_with("en")).map(|(i, _)| i).take(2).collect();
    let ask = barley_ai::Ask { passage: barley_ai::parse_passage(&passage).map_err(|e| e.to_string())?, question: &question, bibles: &bibles, commentaries: None, budget, server: false };
    let ctx = barley_ai::retrieve(&lib, &ask).map_err(|e| e.to_string())?;

    if !barley_llm::is_verified(&file, info) {
        eprintln!("checking {} ({:.1} GB) against the catalogue…", info.file, info.bytes as f64 / 1e9);
    }
    let m = barley_llm::LocalModel::load(&file, info, barley_llm::Options { threads, ..Default::default() })?;
    let mut shown = 0;
    let ans = barley_ai::ask(&m, &ctx, &question, &mut |so_far| {
        print!("{}", &so_far[shown.min(so_far.len())..]);
        shown = so_far.len();
        let _ = std::io::stdout().flush();
        Flow::Continue
    })?;
    let w = &ans.written;
    println!("\n");
    for s in &ctx.sources {
        println!("[{}] {} — {}, {}", s.n, s.abbrev, s.title, s.label);
    }
    for l in &ctx.left_out {
        println!("left out: {} ({})", l.title, l.reason);
    }
    let c = &ans.checked;
    println!(
        "\n{:?}; {} sentences, {} uncited, bad citations {:?}; strict mode keeps {}",
        w.ended,
        c.sentences.len(),
        c.uncited(),
        c.bad_citations(),
        c.sentences.iter().filter(|s| s.sound()).count()
    );
    for s in c.sentences.iter().filter(|s| s.weakly_supported()) {
        println!("weakly supported ({:.2}): {}", s.support.unwrap_or(0.0), s.text);
    }
    eprintln!(
        "{}: read {} tokens in {:.1} s, wrote {} in {:.1} s",
        info.title,
        w.prompt_tokens,
        w.prompt_ms / 1000.0,
        w.written_tokens,
        w.write_ms / 1000.0
    );
    Ok(())
}
