//! The study assistant (PLAN.md D36) in the app: the model files (downloaded
//! from the catalogue's fixed addresses, checked by SHA-256 before a model is
//! read), a model on a server the user chose instead, and the worker that
//! answers, off the UI thread.
//!
//! Retrieval and checking are `barley-ai`'s; running a model on the device
//! is `barley-llm`'s (llama.cpp), built with the `local-ai` feature. Without
//! it (and on Android until the phone measurements are in) only a server
//! can answer.
//!
//! A server is the user's choice, set in Settings, never preset (D22): their
//! own computer (llama.cpp's server, Ollama, LM Studio…) or a service. Plain
//! http only to a computer on their own network; https elsewhere, through
//! Tor when it is on. What is sent (the question and the sources' text,
//! only from resources whose licence lets the text be passed on) is said
//! beside the question.
//!
//! A phone may use the model of the user's own computer instead, paired in
//! Settings › Sync: the phone retrieves and checks as always and the
//! computer only writes (`barley_ai::paired`, over `barley-sync`'s
//! connection between paired devices: end-to-end encrypted, the same
//! network or the relay chosen for sync). The computer answers only when
//! "Answer my other devices" is on there ([`responder`]).

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use barley_ai::{Answer, Context, ModelInfo};
use barley_core::Store;

/// Whether this build can run a model on the device.
pub const LOCAL: bool = cfg!(all(feature = "local-ai", not(target_os = "android")));

/// Where model files are kept: beside the library's data, never synced or
/// backed up (gigabytes, and downloadable again).
pub fn models_dir(store: &Store) -> PathBuf {
    store.data_dir.join("models")
}

fn model_file(store: &Store, info: &ModelInfo) -> PathBuf {
    models_dir(store).join(info.file)
}

fn partial_file(store: &Store, info: &ModelInfo) -> PathBuf {
    models_dir(store).join(format!("{}.partial", info.file))
}

/// Where a model file stands.
#[derive(Debug, Clone, PartialEq)]
pub enum FileState {
    Missing,
    /// Downloading: bytes so far.
    Downloading(u64),
    /// Being checked against the catalogue: bytes hashed so far.
    Checking(u64),
    /// The right size but not yet checked (put there by hand, or the
    /// check was cut short): checked before it can be used.
    Unchecked,
    /// Downloaded and checked.
    Ready,
    /// The last download or check failed.
    Failed(String),
}

/// Downloads and checks running or finished in this session, by model id.
static JOBS: Mutex<Vec<(&'static str, FileState)>> = Mutex::new(Vec::new());

fn set_job(id: &'static str, s: FileState) {
    let mut j = JOBS.lock().unwrap_or_else(|e| e.into_inner());
    j.retain(|(i, _)| *i != id);
    j.push((id, s));
}

fn job(id: &str) -> Option<FileState> {
    JOBS.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(i, _)| *i == id).map(|(_, s)| s.clone())
}

/// The state of `info`'s file.
pub fn file_state(store: &Store, info: &ModelInfo) -> FileState {
    match job(info.id) {
        Some(FileState::Downloading(_)) => FileState::Downloading(std::fs::metadata(partial_file(store, info)).map_or(0, |m| m.len())),
        Some(s @ (FileState::Checking(_) | FileState::Failed(_))) => s,
        _ if verified(store, info) => FileState::Ready,
        _ if std::fs::metadata(model_file(store, info)).is_ok_and(|m| m.len() == info.bytes) => FileState::Unchecked,
        _ => FileState::Missing,
    }
}

/// Whether a download or check is running.
pub fn busy() -> bool {
    JOBS.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|(_, s)| matches!(s, FileState::Downloading(_) | FileState::Checking(_)))
}

#[cfg(all(feature = "local-ai", not(target_os = "android")))]
fn verified(store: &Store, info: &ModelInfo) -> bool {
    barley_llm::is_verified(&model_file(store, info), info)
}

#[cfg(not(all(feature = "local-ai", not(target_os = "android"))))]
fn verified(_: &Store, _: &ModelInfo) -> bool {
    false
}

/// Download `info`'s file (through Tor when it is on, as every download),
/// then check it. Runs in the background; [`file_state`] follows it.
pub fn download(store: Store, info: &'static ModelInfo) {
    if matches!(job(info.id), Some(FileState::Downloading(_) | FileState::Checking(_))) {
        return;
    }
    set_job(info.id, FileState::Downloading(0));
    std::thread::spawn(move || {
        let r = (|| -> Result<(), String> {
            std::fs::create_dir_all(models_dir(&store)).map_err(|e| e.to_string())?;
            let f = crate::net::fetcher(&store)?;
            let expect = sheaf_fetch::Expect { bytes: info.bytes, sha256: info.sha256.to_string() };
            f.fetch_to_file(info.url, &model_file(&store, info), info.bytes, Some(&expect)).map_err(|e| e.to_string())?;
            check(&store, info)
        })();
        match r {
            Ok(()) => set_job(info.id, FileState::Ready),
            Err(e) => set_job(info.id, FileState::Failed(e)),
        }
    });
}

/// Check a file that is already there ([`FileState::Unchecked`]), in the
/// background.
pub fn check_file(store: Store, info: &'static ModelInfo) {
    if matches!(job(info.id), Some(FileState::Downloading(_) | FileState::Checking(_))) {
        return;
    }
    set_job(info.id, FileState::Checking(0));
    std::thread::spawn(move || match check(&store, info) {
        Ok(()) => set_job(info.id, FileState::Ready),
        Err(e) => set_job(info.id, FileState::Failed(e)),
    });
}

/// Hash the downloaded file and stamp it (the download checked the hash as
/// it came; this stamp is what lets the engine read it without hashing it
/// again on every start).
#[cfg(all(feature = "local-ai", not(target_os = "android")))]
fn check(store: &Store, info: &'static ModelInfo) -> Result<(), String> {
    set_job(info.id, FileState::Checking(0));
    barley_llm::verify(&model_file(store, info), info, &mut |n| set_job(info.id, FileState::Checking(n)))
}

#[cfg(not(all(feature = "local-ai", not(target_os = "android"))))]
fn check(_: &Store, _: &'static ModelInfo) -> Result<(), String> {
    Err("this build of Barley can't run a model".into())
}

/// Delete `info`'s file (and its stamp, and any half download).
pub fn delete(store: &Store, info: &ModelInfo) -> Result<(), String> {
    #[cfg(all(feature = "local-ai", not(target_os = "android")))]
    unload(info.id);
    let file = model_file(store, info);
    let mut stamp = file.as_os_str().to_owned();
    stamp.push(".verified");
    for p in [file.clone(), PathBuf::from(stamp), partial_file(store, info)] {
        match std::fs::remove_file(&p) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("{}: {e}", p.display())),
        }
    }
    JOBS.lock().unwrap_or_else(|e| e.into_inner()).retain(|(i, _)| *i != info.id);
    Ok(())
}

/// A model on a server, as set in Settings.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Server {
    /// e.g. `http://192.168.1.20:8080/v1`
    pub address: String,
    /// A service's key (empty for a server of one's own).
    pub key: String,
    /// The model's name on that server.
    pub model: String,
}

impl Server {
    /// The host (and port) the address names, for saying where things go.
    pub fn host(&self) -> String {
        url::Url::parse(self.address.trim()).ok().and_then(|u| Some(match u.port() {
            Some(p) => format!("{}:{p}", u.host_str()?),
            None => u.host_str()?.to_string(),
        }))
        .unwrap_or_else(|| self.address.trim().to_string())
    }

    /// Whether the address is usable: http(s), and plain http only to a
    /// computer on the user's own network (or a .onion address).
    pub fn check(&self) -> Result<(), String> {
        let u = url::Url::parse(self.address.trim()).map_err(|e| format!("“{}” isn't an address ({e}). It looks like http://192.168.1.20:8080/v1", self.address.trim()))?;
        let host = u.host_str().ok_or("the address has no host")?;
        match u.scheme() {
            "https" => Ok(()),
            "http" if is_private(host) || host.ends_with(".onion") => Ok(()),
            "http" => Err(format!("{host} isn't on your own network: plain http would send your questions unprotected. Use https.")),
            s => Err(format!("{s}: addresses start with http:// or https://")),
        }
    }
}

/// A computer on the user's own network (or this one): a private or
/// link-local address, a Tailscale-style 100.64/10 address, or a local
/// name. Reached directly, never through Tor (which can't reach it).
pub fn is_private(host: &str) -> bool {
    use std::net::IpAddr;
    let h = host.trim_start_matches('[').trim_end_matches(']');
    match h.parse::<IpAddr>() {
        Ok(IpAddr::V4(a)) => a.is_private() || a.is_loopback() || a.is_link_local() || (a.octets()[0] == 100 && (a.octets()[1] & 0xc0) == 64),
        Ok(IpAddr::V6(a)) => a.is_loopback() || (a.segments()[0] & 0xfe00) == 0xfc00 || (a.segments()[0] & 0xffc0) == 0xfe80,
        Err(_) => {
            let h = h.to_ascii_lowercase();
            h == "localhost" || [".local", ".lan", ".home.arpa", ".internal"].iter().any(|s| h.ends_with(s))
        }
    }
}

/// A model on another of the user's devices, as it last said.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Paired {
    /// The device's id in the sync group, and its name.
    pub id: String,
    pub name: String,
    pub model: String,
    /// Where the model runs there ("this computer", or a server's host).
    pub on: String,
    /// It runs on a server the device uses, not in Barley.
    pub server: bool,
}

/// What answers: a model on this device, one on a server, or one on a
/// paired device.
#[derive(Debug, Clone, PartialEq)]
pub enum Engine {
    Device(&'static ModelInfo),
    Server(Server),
    Paired(Paired),
}

impl Engine {
    pub fn title(&self) -> String {
        match self {
            Engine::Device(m) => m.title.to_string(),
            Engine::Server(s) => format!("{} on {}", s.model.trim(), s.host()),
            Engine::Paired(p) => format!("{} on {}", p.model, p.name),
        }
    }
    /// Whether the sources' text reaches a server, so only resources whose
    /// licence lets it be passed on may be used.
    pub fn on_server(&self) -> bool {
        match self {
            Engine::Device(_) => false,
            Engine::Server(_) => true,
            Engine::Paired(p) => p.server,
        }
    }
}

/// The choice saved in `assistant.json` beside the library's data (this
/// device's; not synced or backed up, and readable only by its owner,
/// since it may hold a service's key).
#[derive(Debug, Clone, Default)]
struct Choice {
    model: Option<String>,
    use_server: bool,
    server: Server,
    use_paired: bool,
    paired: Paired,
    /// Answer the other paired devices' questions with this one's model.
    serve: bool,
}

const CHOICE_FILE: &str = "assistant.json";

fn load_choice(store: &Store) -> Choice {
    let Some(v) = std::fs::read(store.data_dir.join(CHOICE_FILE)).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()) else {
        return Choice::default();
    };
    let text = |v: Option<&serde_json::Value>| v.and_then(|x| x.as_str()).unwrap_or_default().to_string();
    let sv = v.get("server");
    let pd = v.get("paired");
    let used = v.get("use").and_then(|x| x.as_str());
    Choice {
        model: v.get("model").and_then(|x| x.as_str()).map(str::to_string),
        use_server: used == Some("server"),
        server: Server { address: text(sv.and_then(|s| s.get("address"))), key: text(sv.and_then(|s| s.get("key"))), model: text(sv.and_then(|s| s.get("model"))) },
        use_paired: used == Some("paired"),
        paired: Paired {
            id: text(pd.and_then(|s| s.get("id"))),
            name: text(pd.and_then(|s| s.get("name"))),
            model: text(pd.and_then(|s| s.get("model"))),
            on: text(pd.and_then(|s| s.get("on"))),
            server: pd.and_then(|s| s.get("server")).and_then(|x| x.as_bool()).unwrap_or(false),
        },
        serve: v.get("serve").and_then(|x| x.as_bool()).unwrap_or(false),
    }
}

fn save_choice(store: &Store, c: &Choice) -> Result<(), String> {
    let path = store.data_dir.join(CHOICE_FILE);
    let tmp = store.data_dir.join(format!("{CHOICE_FILE}.tmp"));
    let v = serde_json::json!({
        "model": c.model,
        "use": if c.use_paired { "paired" } else if c.use_server { "server" } else { "device" },
        "server": { "address": c.server.address, "key": c.server.key, "model": c.server.model },
        "paired": { "id": c.paired.id, "name": c.paired.name, "model": c.paired.model, "on": c.paired.on, "server": c.paired.server },
        "serve": c.serve,
    });
    let write = || -> std::io::Result<()> {
        let mut o = std::fs::OpenOptions::new();
        o.write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
        std::io::Write::write_all(&mut o.open(&tmp)?, serde_json::to_string_pretty(&v).unwrap_or_default().as_bytes())?;
        std::fs::rename(&tmp, &path)
    };
    write().map_err(|e| format!("{}: {e}", path.display()))
}

/// What answers, as chosen in Settings: a paired device's model or the
/// server when chosen and set up; otherwise the model on this device
/// chosen, or the first in the catalogue that is downloaded.
pub fn chosen(store: &Store) -> Option<Engine> {
    let c = load_choice(store);
    if c.use_paired && !c.paired.id.is_empty() {
        return Some(Engine::Paired(c.paired));
    }
    if c.use_server && !c.server.address.trim().is_empty() && !c.server.model.trim().is_empty() {
        return Some(Engine::Server(c.server));
    }
    if !LOCAL {
        return None;
    }
    let ready = |m: &&ModelInfo| file_state(store, m) == FileState::Ready;
    c.model.and_then(|id| barley_ai::model_info(&id)).filter(ready).or_else(|| barley_ai::CATALOG.iter().find(ready)).map(Engine::Device)
}

/// Use `info`, a model on this device.
pub fn choose(store: &Store, info: &ModelInfo) -> Result<(), String> {
    let mut c = load_choice(store);
    c.model = Some(info.id.to_string());
    c.use_server = false;
    c.use_paired = false;
    save_choice(store, &c)
}

/// The server as last set up (used or not).
pub fn server(store: &Store) -> Server {
    load_choice(store).server
}

/// Use a model on `server` (checked first).
pub fn use_server(store: &Store, server: Server) -> Result<(), String> {
    server.check()?;
    if server.model.trim().is_empty() {
        return Err("Choose the model to use on that server (Find models lists them).".into());
    }
    let mut c = load_choice(store);
    c.server = Server { address: server.address.trim().to_string(), key: server.key.trim().to_string(), model: server.model.trim().to_string() };
    c.use_server = true;
    c.use_paired = false;
    save_choice(store, &c)
}

/// Stop using the server (it stays set up).
pub fn stop_using_server(store: &Store) -> Result<(), String> {
    let mut c = load_choice(store);
    c.use_server = false;
    save_choice(store, &c)
}

/// Use the model of a paired device, as it said.
pub fn use_paired(store: &Store, p: Paired) -> Result<(), String> {
    let mut c = load_choice(store);
    c.paired = p;
    c.use_paired = true;
    c.use_server = false;
    save_choice(store, &c)
}

/// Stop using a paired device's model.
pub fn stop_using_paired(store: &Store) -> Result<(), String> {
    let mut c = load_choice(store);
    c.use_paired = false;
    save_choice(store, &c)
}

/// Whether this device answers its other devices' questions.
pub fn serves(store: &Store) -> bool {
    load_choice(store).serve
}

pub fn set_serves(store: &Store, on: bool) -> Result<(), String> {
    let mut c = load_choice(store);
    c.serve = on;
    save_choice(store, &c)
}

/// What answers the other devices here, and how it is described to them:
/// the model chosen on this device, or the server it uses when that is on
/// its own network (a computer of the user's, such as Ollama on it). Not a
/// service on the internet, and not another device's model.
fn serving(store: &Store) -> Result<(Engine, barley_ai::paired::Info), String> {
    let me = crate::syncdata::device_name();
    match chosen(store) {
        Some(Engine::Device(m)) => Ok((Engine::Device(m), barley_ai::paired::Info { model: m.title.to_string(), on: "this computer".into(), server: false })),
        Some(Engine::Server(s)) => {
            let host = url::Url::parse(s.address.trim()).ok().and_then(|u| u.host_str().map(str::to_string)).unwrap_or_default();
            if !is_private(&host) {
                return Err(format!("{me} uses a service on the internet, not a model of its own. Set that service up on this device instead, if you want to use it."));
            }
            let info = barley_ai::paired::Info { model: s.model.trim().to_string(), on: s.host(), server: true };
            Ok((Engine::Server(s), info))
        }
        Some(Engine::Paired(p)) => Err(format!("{me} itself uses the model on {}.", p.name)),
        None => Err(format!("No model is set up on {me} yet: download one in Settings › Study assistant there.")),
    }
}

/// Answers the other paired devices' questions (`barley_ai::paired`) with
/// this device's model, when that is turned on. Given to the sync service.
pub fn responder(store: Store) -> barley_sync::Responder {
    use barley_ai::paired::{Reply, Request};
    Arc::new(move |_from: &str, req: &[u8], send: &mut dyn FnMut(&[u8]) -> bool| {
        let me = crate::syncdata::device_name();
        let r = (|| -> Result<Option<Reply>, String> {
            if !serves(&store) {
                return Err(format!("{me} doesn't answer other devices' questions: turn that on in Settings › Study assistant there."));
            }
            let req = Request::parse(req)?;
            let (engine, info) = serving(&store)?;
            match req {
                Request::Info => Ok(Some(Reply::Info(info))),
                Request::Write { server_ok: false, .. } if info.server => {
                    Err(format!("{me} now passes questions to a server ({}). Look for models on your devices again in Settings › Study assistant, so the sources are chosen for a server.", info.on))
                }
                Request::Write { prompt, max_tokens, .. } => {
                    match engine {
                        Engine::Device(m) => with_model(&store, m, &|_| {}, &mut |model| barley_ai::paired::serve(model, &prompt, max_tokens, send))?,
                        Engine::Server(s) => {
                            let f = connection(&store, &s)?;
                            let post = |url: &str, headers: &[(&str, &str)], body: Vec<u8>, on: &mut dyn FnMut(&[u8]) -> bool| -> Result<(), String> {
                                f.call(&sheaf_fetch::Call { method: "POST", url, headers, body }, 4 << 20, on).map_err(|e| e.to_string())
                            };
                            let model = barley_ai::server::ServerModel { address: s.address.clone(), key: Some(s.key.clone()), model: s.model.clone(), send: &post };
                            barley_ai::paired::serve(&model, &prompt, max_tokens, send);
                        }
                        Engine::Paired(_) => return Err("no model here".into()),
                    }
                    Ok(None)
                }
            }
        })();
        match r {
            Ok(Some(reply)) => {
                send(&reply.to_bytes());
            }
            Ok(None) => {}
            Err(e) => {
                send(&Reply::Error(e).to_bytes());
            }
        }
    })
}

/// What a paired device said it has, or why it couldn't say.
pub type Found = (String, String, Result<barley_ai::paired::Info, String>);

/// Ask each paired device what model it answers with (blocking: call from
/// a thread). Devices are asked at once; one that can't be reached says so.
pub fn paired_models(requester: &barley_sync::Requester, devices: Vec<(String, String)>) -> Vec<Found> {
    std::thread::scope(|sc| {
        let asks: Vec<_> = devices
            .into_iter()
            .map(|(id, name)| {
                sc.spawn(move || {
                    let carrier = |req: &[u8], on: &mut dyn FnMut(&[u8]) -> bool| requester.request(&id, req, on).map_err(|e| e.to_string());
                    let r = barley_ai::paired::info(&carrier);
                    (id, name, r)
                })
            })
            .collect();
        asks.into_iter().filter_map(|h| h.join().ok()).collect()
    })
}

/// A connection to `server`: through Tor when it is on, except to the
/// user's own network; long waits allowed (a computer reading a long
/// prompt may take minutes before its first word).
fn connection(store: &Store, server: &Server) -> Result<sheaf_fetch::Fetcher, String> {
    server.check()?;
    let mut o = store.fetch_options().map_err(|e| e.to_string())?;
    let host = url::Url::parse(server.address.trim()).ok().and_then(|u| u.host_str().map(str::to_string)).unwrap_or_default();
    if is_private(&host) {
        o.proxy = None;
        o.allow_http = true;
    }
    o.timeout = Some(std::time::Duration::from_secs(300));
    sheaf_fetch::Fetcher::new(o).map_err(|e| e.to_string())
}

fn auth(server: &Server) -> Option<String> {
    Some(server.key.trim()).filter(|k| !k.is_empty()).map(|k| format!("Bearer {k}"))
}

/// The models `server` offers (blocking: call from a thread). Also shows
/// the address and key work.
pub fn list_models(store: &Store, server: &Server) -> Result<Vec<String>, String> {
    let f = connection(store, server)?;
    let a = auth(server);
    let headers: Vec<(&str, &str)> = a.as_deref().map(|a| ("authorization", a)).into_iter().collect();
    let url = barley_ai::server::endpoint(&server.address, "models");
    let mut body = Vec::new();
    f.call(&sheaf_fetch::Call { method: "GET", url: &url, headers: &headers, body: Vec::new() }, 4 << 20, &mut |d| {
        body.extend_from_slice(d);
        true
    })
    .map_err(|e| e.to_string())?;
    barley_ai::server::model_names(&body)
}

/// Where an answer is.
#[derive(Debug, Clone, PartialEq)]
pub enum Phase {
    /// Checking the model file (bytes hashed).
    Checking(u64),
    Loading,
    /// Reading the sources (the wait before the first word).
    Reading,
    Writing,
    Done,
}

/// An answer as it comes.
#[derive(Debug, Clone)]
pub struct Progress {
    pub phase: Phase,
    /// The answer so far.
    pub text: String,
    /// When done: the answer, checked, or why there is none.
    pub answer: Option<Result<Answer, String>>,
}

/// An answer being written: what it has so far, and a switch to stop it.
#[derive(Clone)]
pub struct Asking {
    pub progress: Arc<Mutex<Progress>>,
    pub stop: Arc<AtomicBool>,
}

impl Asking {
    pub fn now(&self) -> Progress {
        self.progress.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// The loaded model, kept between questions (loading takes seconds).
#[cfg(all(feature = "local-ai", not(target_os = "android")))]
static LOADED: Mutex<Option<barley_llm::LocalModel>> = Mutex::new(None);

#[cfg(all(feature = "local-ai", not(target_os = "android")))]
fn unload(id: &str) {
    let mut l = LOADED.lock().unwrap_or_else(|e| e.into_inner());
    if l.as_ref().is_some_and(|m| m.info().id == id) {
        *l = None;
    }
}

/// Ask the question about `ctx`'s sources, in the background, after the
/// conversation's `earlier` turns (none for a first question). One answer
/// is written on the device at a time: a second waits. `requester` reaches
/// the paired devices (when sync runs).
pub fn ask(store: Store, engine: Engine, requester: Option<barley_sync::Requester>, earlier: Vec<barley_ai::Turn>, ctx: Context, question: String) -> Asking {
    let first = if matches!(engine, Engine::Device(_)) { Phase::Loading } else { Phase::Reading };
    let asking = Asking { progress: Arc::new(Mutex::new(Progress { phase: first, text: String::new(), answer: None })), stop: Arc::new(AtomicBool::new(false)) };
    let a = asking.clone();
    std::thread::spawn(move || {
        let r = match engine {
            Engine::Device(info) => run(&a, &store, info, &earlier, &ctx, &question),
            Engine::Server(s) => run_server(&a, &store, &s, &earlier, &ctx, &question),
            Engine::Paired(p) => match requester {
                Some(r) => run_paired(&a, &r, &p, &earlier, &ctx, &question),
                None => Err(format!("Sync isn't running on this device, so {} can't be reached. Check Settings › Sync.", p.name)),
            },
        };
        let mut p = a.progress.lock().unwrap_or_else(|e| e.into_inner());
        p.phase = Phase::Done;
        p.answer = Some(r);
    });
    asking
}

fn run(a: &Asking, store: &Store, info: &'static ModelInfo, earlier: &[barley_ai::Turn], ctx: &Context, question: &str) -> Result<Answer, String> {
    let set = |phase: Phase| a.progress.lock().unwrap_or_else(|e| e.into_inner()).phase = phase;
    let mut r = Err("no model loaded".to_string());
    with_model(store, info, &set, &mut |model| {
        set(Phase::Reading);
        r = barley_ai::ask_with(model, ctx, earlier, question, &mut follow(a));
    })?;
    r
}

/// Run `f` with `info`'s model, loaded (and checked first, if it hasn't
/// been) unless it already is. One at a time: the next waits for the lock.
#[cfg(all(feature = "local-ai", not(target_os = "android")))]
fn with_model(store: &Store, info: &'static ModelInfo, set: &dyn Fn(Phase), f: &mut dyn FnMut(&dyn barley_ai::Model)) -> Result<(), String> {
    let file = model_file(store, info);
    let mut loaded = LOADED.lock().unwrap_or_else(|e| e.into_inner());
    if loaded.as_ref().is_none_or(|m| m.info().id != info.id) {
        *loaded = None;
        if !barley_llm::is_verified(&file, info) {
            set(Phase::Checking(0));
            barley_llm::verify(&file, info, &mut |n| set(Phase::Checking(n)))?;
        }
        set(Phase::Loading);
        *loaded = Some(barley_llm::LocalModel::load(&file, info, barley_llm::Options::default())?);
    }
    let model = loaded.as_ref().ok_or("no model loaded")?;
    f(model);
    Ok(())
}

#[cfg(not(all(feature = "local-ai", not(target_os = "android"))))]
fn with_model(_: &Store, _: &'static ModelInfo, _: &dyn Fn(Phase), _: &mut dyn FnMut(&dyn barley_ai::Model)) -> Result<(), String> {
    Err("This build of Barley can't run a model yet.".into())
}

fn run_paired(a: &Asking, requester: &barley_sync::Requester, p: &Paired, earlier: &[barley_ai::Turn], ctx: &Context, question: &str) -> Result<Answer, String> {
    let carrier = |req: &[u8], on: &mut dyn FnMut(&[u8]) -> bool| requester.request(&p.id, req, on).map_err(|e| e.to_string());
    let model = barley_ai::paired::PairedModel { device: p.name.clone(), server_ok: p.server, carrier: &carrier };
    barley_ai::ask_with(&model, ctx, earlier, question, &mut follow(a))
}

/// Passes the answer so far to the tab, and the reader's Stop back.
fn follow(a: &Asking) -> impl FnMut(&str) -> barley_ai::Flow + '_ {
    move |so_far| {
        let mut p = a.progress.lock().unwrap_or_else(|e| e.into_inner());
        if !so_far.is_empty() {
            p.phase = Phase::Writing;
            p.text = so_far.to_string();
        }
        if a.stop.load(Ordering::Relaxed) { barley_ai::Flow::Stop } else { barley_ai::Flow::Continue }
    }
}

fn run_server(a: &Asking, store: &Store, server: &Server, earlier: &[barley_ai::Turn], ctx: &Context, question: &str) -> Result<Answer, String> {
    let f = connection(store, server)?;
    let send = |url: &str, headers: &[(&str, &str)], body: Vec<u8>, on: &mut dyn FnMut(&[u8]) -> bool| -> Result<(), String> {
        f.call(&sheaf_fetch::Call { method: "POST", url, headers, body }, 4 << 20, on).map_err(|e| e.to_string())
    };
    let model = barley_ai::server::ServerModel { address: server.address.clone(), key: Some(server.key.clone()), model: server.model.clone(), send: &send };
    barley_ai::ask_with(&model, ctx, earlier, question, &mut follow(a))
}

