//! Barley's local model engine (D36): llama.cpp running one of the models
//! in [`barley_ai::CATALOG`], as a [`barley_ai::Model`].
//!
//! A model file is untrusted until checked: [`LocalModel::load`] reads only
//! a file whose SHA-256 matches the catalogue. Hashing gigabytes takes a
//! while, so a file once checked gets a stamp beside it (`<file>.verified`:
//! its hash, size and modification time); a file whose size or time has
//! changed since is hashed again.
//!
//! Answers are greedy (the most likely word each time): the same question
//! on the same sources gets the same answer, which is what was measured.

use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Instant;

use barley_ai::{Flow, Ended, ModelInfo, Prompt, Written};
use llama_cpp_2::context::params::LlamaContextParams;
use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::llama_batch::LlamaBatch;
use llama_cpp_2::model::LlamaModel;
use llama_cpp_2::model::params::LlamaModelParams;
use llama_cpp_2::sampling::LlamaSampler;
use sha2::{Digest, Sha256};

/// How to run a model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    /// CPU threads; `None`: two thirds of the processors, at most 12 (the
    /// best on the laptop the spike measured).
    pub threads: Option<i32>,
    /// Tokens of context: the prompt and the answer together.
    pub context: u32,
    /// Layers on the GPU (builds with the `vulkan` feature); 0: CPU only.
    pub gpu_layers: u32,
}

impl Default for Options {
    fn default() -> Options {
        Options { threads: None, context: 4096, gpu_layers: 0 }
    }
}

/// The threads used when none are set.
pub fn default_threads() -> i32 {
    let n = std::thread::available_parallelism().map_or(4, |n| n.get()) as i32;
    (n * 2 / 3).clamp(1, 12)
}

/// llama.cpp's backend may be started once in a process.
fn backend() -> Result<&'static LlamaBackend, String> {
    static BACKEND: OnceLock<Result<LlamaBackend, String>> = OnceLock::new();
    BACKEND
        .get_or_init(|| {
            let mut b = LlamaBackend::init().map_err(|e| format!("starting llama.cpp: {e}"))?;
            b.void_logs();
            Ok(b)
        })
        .as_ref()
        .map_err(Clone::clone)
}

/// The stamp saying `file` was checked.
fn stamp_path(file: &Path) -> PathBuf {
    let mut p = file.as_os_str().to_owned();
    p.push(".verified");
    PathBuf::from(p)
}

/// A file's size and modification time (seconds), as the stamp records them.
fn size_and_time(file: &Path) -> Result<(u64, u64), String> {
    let m = std::fs::metadata(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let t = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
    Ok((m.len(), t))
}

/// Whether `file` carries a stamp saying it is `info`'s file and is
/// unchanged since it was checked.
pub fn is_verified(file: &Path, info: &ModelInfo) -> bool {
    let Ok((size, time)) = size_and_time(file) else { return false };
    std::fs::read_to_string(stamp_path(file)).is_ok_and(|s| s.trim() == format!("{} {size} {time}", info.sha256)) && size == info.bytes
}

/// Hash `file` and compare it with the catalogue; when it matches, stamp
/// it. `progress` gets the bytes read so far. A file that doesn't match is
/// an error naming both hashes (it was altered, or is another file).
pub fn verify(file: &Path, info: &ModelInfo, progress: &mut dyn FnMut(u64)) -> Result<(), String> {
    use std::io::Read;
    let (size, time) = size_and_time(file)?;
    if size != info.bytes {
        return Err(format!("{} is {size} bytes, not the {} bytes of {}: it is not that model's file", file.display(), info.bytes, info.title));
    }
    let mut f = std::fs::File::open(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    let mut done = 0u64;
    loop {
        let n = f.read(&mut buf).map_err(|e| format!("{}: {e}", file.display()))?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
        done += n as u64;
        progress(done);
    }
    let got: String = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if got != info.sha256 {
        let _ = std::fs::remove_file(stamp_path(file));
        return Err(format!("{} does not match {} (SHA-256 {got}, expected {}): it was altered or swapped", file.display(), info.title, info.sha256));
    }
    std::fs::write(stamp_path(file), format!("{} {size} {time}\n", info.sha256)).map_err(|e| format!("{}: {e}", stamp_path(file).display()))
}

/// A model loaded and ready to answer.
pub struct LocalModel {
    model: LlamaModel,
    template: String,
    opts: Options,
    info: ModelInfo,
}

impl LocalModel {
    /// Load `info`'s model from `file`, after checking it (hashed now
    /// unless a stamp shows it was checked and hasn't changed).
    pub fn load(file: &Path, info: &ModelInfo, opts: Options) -> Result<LocalModel, String> {
        if !is_verified(file, info) {
            verify(file, info, &mut |_| {})?;
        }
        let backend = backend()?;
        let params = LlamaModelParams::default().with_n_gpu_layers(opts.gpu_layers);
        let model = LlamaModel::load_from_file(backend, file, &params).map_err(|e| format!("loading {}: {e}", info.title))?;
        let template = model.meta_val_str("tokenizer.chat_template").unwrap_or_default();
        if template.is_empty() {
            return Err(format!("{} has no chat template", info.title));
        }
        Ok(LocalModel { model, template, opts, info: *info })
    }

    pub fn info(&self) -> &ModelInfo {
        &self.info
    }

    /// The prompt as the model expects it, from its own chat template
    /// (rendered here, so that "thinking" can be turned off: the models
    /// that think spend their budget on it).
    pub fn chat(&self, system: &str, user: &str) -> Result<String, String> {
        let mut env = minijinja::Environment::new();
        minijinja_contrib::add_to_environment(&mut env);
        env.set_unknown_method_callback(minijinja_contrib::pycompat::unknown_method_callback);
        env.add_function("raise_exception", |m: String| -> Result<String, minijinja::Error> { Err(minijinja::Error::new(minijinja::ErrorKind::InvalidOperation, m)) });
        env.add_function("strftime_now", |_f: String| today());
        // `{% generation %}` (Hugging Face's, marking what the model writes,
        // for training) changes nothing when rendering: dropped
        let mut template = self.template.clone();
        for tag in ["generation", "endgeneration"] {
            for (open, close) in [("{%-", "-%}"), ("{%-", "%}"), ("{%", "-%}"), ("{%", "%}")] {
                template = template.replace(&format!("{open} {tag} {close}"), "");
            }
        }
        env.add_template_owned("chat", template).map_err(|e| format!("{}'s chat template: {e}", self.info.title))?;
        let v = self.model.vocab();
        let bos = String::from_utf8_lossy(&v.token_to_piece(v.bos(), true, None)).into_owned();
        let eos = String::from_utf8_lossy(&v.token_to_piece(v.eos(), true, None)).into_owned();
        env.get_template("chat")
            .and_then(|t| {
                t.render(minijinja::context! {
                    messages => vec![
                        minijinja::context! { role => "system", content => system },
                        minijinja::context! { role => "user", content => user },
                    ],
                    add_generation_prompt => true,
                    enable_thinking => false,
                    bos_token => bos,
                    eos_token => eos,
                })
            })
            .map_err(|e| format!("{}'s chat template: {e}", self.info.title))
    }
}

/// Today as "19 December 2026" (some chat templates print the date).
fn today() -> String {
    let days = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() / 86_400) as i64;
    // civil date from days since 1970-01-01 (Howard Hinnant's algorithm)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    format!("{d} {} {y}", MONTHS[(m - 1) as usize])
}

/// The longest whole-character start of `bytes` (a token can end inside a
/// character; the rest comes with the next).
fn whole_chars(bytes: &[u8]) -> &str {
    match std::str::from_utf8(bytes) {
        Ok(s) => s,
        Err(e) => std::str::from_utf8(&bytes[..e.valid_up_to()]).unwrap_or_default(),
    }
}

impl barley_ai::Model for LocalModel {
    fn write(&self, prompt: &Prompt, max_tokens: usize, on_text: &mut dyn FnMut(&str) -> Flow) -> Result<Written, String> {
        let text = self.chat(prompt.system, &prompt.user)?;
        let threads = self.opts.threads.unwrap_or_else(default_threads);
        let params = LlamaContextParams::default()
            .with_n_ctx(NonZeroU32::new(self.opts.context))
            .with_n_batch(512)
            .with_n_threads(threads)
            .with_n_threads_batch(threads);
        let backend = backend()?;
        let mut ctx = self.model.new_context(backend, params).map_err(|e| format!("{}: {e}", self.info.title))?;
        let vocab = self.model.vocab();
        // (the template already put in the start token where the model wants it)
        let tokens = vocab.tokenize(text.as_bytes(), false, true);
        if tokens.is_empty() || tokens.len() + max_tokens >= self.opts.context as usize {
            return Err(format!("the sources and question ({} tokens) and an answer don't fit in {} tokens", tokens.len(), self.opts.context));
        }
        let fail = |e: &dyn std::fmt::Display| format!("{}: {e}", self.info.title);
        let start = Instant::now();
        let mut batch = LlamaBatch::new(512, 1);
        let last = tokens.len() - 1;
        let mut ended = Ended::Done;
        for (chunk_at, chunk) in tokens.chunks(512).enumerate() {
            batch.clear();
            for (j, t) in chunk.iter().enumerate() {
                let i = chunk_at * 512 + j;
                batch.add(*t, i as i32, &[0], i == last).map_err(|e| fail(&e))?;
            }
            ctx.decode(&mut batch).map_err(|e| fail(&e))?;
            // reading a long prompt takes seconds: the reader may stop it
            if on_text("") == Flow::Stop {
                ended = Ended::Stopped;
                break;
            }
        }
        let prompt_ms = start.elapsed().as_secs_f64() * 1000.0;
        let mut out: Vec<u8> = vec![];
        let mut sent = 0;
        let mut written = 0;
        let write_start = Instant::now();
        if ended == Ended::Done {
            let mut sampler = LlamaSampler::greedy();
            let mut n_cur = tokens.len() as i32;
            loop {
                if written >= max_tokens {
                    ended = Ended::Limit;
                    break;
                }
                let t = sampler.sample(&ctx, batch.n_tokens() - 1);
                sampler.accept(t);
                written += 1;
                if vocab.is_eog(t) {
                    break;
                }
                out.extend(vocab.token_to_piece(t, false, None));
                let whole = whole_chars(&out);
                if whole.len() > sent {
                    let piece = &whole[sent..];
                    sent = whole.len();
                    if on_text(piece) == Flow::Stop {
                        ended = Ended::Stopped;
                        break;
                    }
                }
                batch.clear();
                batch.add(t, n_cur, &[0], true).map_err(|e| fail(&e))?;
                n_cur += 1;
                ctx.decode(&mut batch).map_err(|e| fail(&e))?;
            }
        }
        let write_ms = write_start.elapsed().as_secs_f64() * 1000.0;
        Ok(Written { text: String::from_utf8_lossy(&out).trim().to_string(), ended, prompt_tokens: tokens.len(), written_tokens: written, prompt_ms, write_ms })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn characters_split_across_tokens_wait_for_the_rest() {
        let s = "a\u{2019}b".as_bytes();
        assert_eq!(whole_chars(&s[..2]), "a");
        assert_eq!(whole_chars(s), "a\u{2019}b");
    }

    #[test]
    fn todays_date_reads_as_a_date() {
        let t = today();
        let parts: Vec<&str> = t.split(' ').collect();
        assert_eq!(parts.len(), 3, "{t}");
        assert!(parts[0].parse::<u32>().is_ok_and(|d| (1..=31).contains(&d)));
        assert!(parts[2].parse::<u32>().is_ok_and(|y| y >= 2026));
    }

    #[test]
    fn a_file_is_checked_against_the_catalogue_and_stamped() {
        let dir = std::env::temp_dir().join(format!("barley-llm-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("model.gguf");
        std::fs::write(&f, b"hello").unwrap();
        // sha256("hello")
        let mut info = barley_ai::CATALOG[0];
        info.bytes = 5;
        info.sha256 = "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824";
        assert!(!is_verified(&f, &info));
        let mut seen = 0;
        verify(&f, &info, &mut |n| seen = n).unwrap();
        assert_eq!(seen, 5);
        assert!(is_verified(&f, &info));

        // another file of the same size: refused, and the stamp goes
        std::fs::write(&f, b"jello").unwrap();
        let e = verify(&f, &info, &mut |_| {}).unwrap_err();
        assert!(e.contains("altered or swapped"), "{e}");
        assert!(!is_verified(&f, &info));
        // the wrong size is refused before hashing
        std::fs::write(&f, b"hi").unwrap();
        assert!(verify(&f, &info, &mut |_| {}).unwrap_err().contains("not that model's file"));
        assert!(LocalModel::load(&f, &info, Options::default()).is_err(), "never loaded unchecked");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
