//! Barley updating itself (PLAN.md D37): the signed release file is fetched
//! and verified (`barley-release`), and, when the user says so, the download
//! is checked against it and installed.
//!
//! How depends on how Barley was installed ([`kind`]):
//!
//! On Android the system installs it, after asking the user: Barley checks
//! that the APK is Barley and the build the signed file names, and hands it
//! over ([`State::Confirm`]). Android itself refuses one signed with another
//! app key, and closes Barley while it replaces it.
//!
//! From a Debian package (`.deb`), the same: Barley checks that the package is
//! Barley and the version and build the signed file names, runs the program
//! in it once (`--build-info`), and installs it with `pkexec apt-get install`
//! (the system asks for the user's password). Software centres such as COSMIC
//! Store show a package that is already installed as installed, with only
//! Uninstall, so they are used only where there is no `pkexec`.
//!
//! On Windows, Barley runs the checked setup program and closes, so that its
//! files can be replaced.
//!
//! From the Linux tarball, in order (nothing is replaced until the last step):
//! 1. the download must match the size and SHA-256 in the signed file;
//! 2. the program in it is written beside the running one, and must run here
//!    and say it is the build the signed file names (`--build-info`);
//! 3. the running program is kept as `barley.previous`, and the new one is
//!    renamed over it, so there is a whole program there at every moment.
//!
//! A new program that doesn't get as far as a window that stays open twice
//! running is put back ([`on_start`]).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

use barley_core::Store;
use barley_release::{Download, PublicKey, TrustStore, Verified};

/// Whether this build can update itself. Left out (`self-update` off) where
/// something else does it: F-Droid, a Linux distribution's packages.
pub const SUPPORTED: bool = cfg!(all(feature = "self-update", any(target_os = "linux", target_os = "android", target_os = "windows")));

/// How this copy was installed, and so how an update is put in place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The Linux tarball: Barley replaces its own program.
    Program,
    /// Android: the APK goes to the system's installer.
    Apk,
    /// A Debian package: the `.deb` goes to the system's installer.
    Deb,
    /// Windows: Barley's setup program runs after Barley has closed.
    Setup,
}

/// Set by `tools/release-linux.sh` for the program in the `.deb`.
const PACKAGE: Option<&str> = option_env!("BARLEY_PACKAGE");

pub fn kind() -> Kind {
    if cfg!(target_os = "android") {
        Kind::Apk
    } else if cfg!(target_os = "windows") {
        Kind::Setup
    } else if PACKAGE == Some("deb") {
        Kind::Deb
    } else {
        Kind::Program
    }
}
/// Barley's version as people see it: 1.0, 1.1, … (a new major version is
/// 2.0). Cargo needs three parts, so `1.1.0` in `Cargo.toml` is shown as
/// `1.1`. The release file, the download names and `--build-info` use this.
pub fn version() -> &'static str {
    shown_version(env!("CARGO_PKG_VERSION"))
}

fn shown_version(v: &str) -> &str {
    match v.strip_suffix(".0") {
        Some(short) if short.matches('.').count() == 1 => short,
        _ => v,
    }
}
/// Asks a program which build it is; it answers with [`build_info`].
pub const BUILD_INFO: &str = "--build-info";
/// Set for a program started again after an update was undone: the version.
const WENT_BACK: &str = "BARLEY_WENT_BACK";

/// The newest ordinary release (GitHub leaves out pre-releases here).
const LATEST: &str = "https://github.com/Barley-Bible/Barley/releases/latest/download/barley.release";
/// Betas: the newest beta's release file, replaced with each one (the
/// pre-release `beta-updates`). A beta is an ordinary build published as a
/// pre-release; when it is good, the pre-release becomes the latest release,
/// unchanged, and [`LATEST`] has it.
const BETA: &str = "https://github.com/Barley-Bible/Barley/releases/download/beta-updates/barley.release";
/// Test builds follow test builds, signed under the throwaway test root.
const LATEST_TEST: &str = "https://github.com/Barley-Bible/Barley/releases/download/test-updates/barley.release";
/// Another address for a test build, to try an update locally. An address is
/// never trusted: what it serves needs the same signature.
const TEST_ADDRESS: Option<&str> = option_env!("BARLEY_TEST_UPDATES");
/// Set by `tools/release-linux.sh` and `tools/release-apk.sh`: only the
/// builds we publish replace themselves with the ones we publish. A copy
/// built from source is updated where it came from.
const RELEASE_BUILD: bool = option_env!("BARLEY_RELEASE_BUILD").is_some();

/// This build's number: `apps/barley/build-number`, raised for every
/// release, test ones included.
pub fn build() -> u32 {
    include_str!("../build-number").trim().parse().expect("a number in build-number")
}

/// What this device's download is called in a release file.
pub fn platform() -> String {
    let arch = std::env::consts::ARCH;
    match kind() {
        Kind::Apk => format!("android-{arch}"),
        Kind::Setup => format!("windows-{arch}"),
        Kind::Deb => format!("linux-{arch}-deb"),
        Kind::Program => format!("linux-{arch}"),
    }
}

pub fn build_info(version: &str, build: u32) -> String {
    format!("barley {version} build {build}")
}

/// What an update is checked against, and what it replaces.
#[derive(Clone)]
pub struct Config {
    /// Where the signed release file is.
    pub url: String,
    /// Where the newest beta's is, for those who asked for betas.
    pub beta_url: Option<String>,
    /// The roots Barley was shipped with; never the user's own list.
    pub roots: Vec<PublicKey>,
    pub program: PathBuf,
    pub build: u32,
}

static TEST_CONFIG: Mutex<Option<Config>> = Mutex::new(None);

/// For tests: another address, root, program and build number.
#[doc(hidden)]
pub fn configure_for_tests(c: Config) {
    *lock(&TEST_CONFIG) = Some(c);
}

/// `None` if this build wasn't made by our release tools (built from source)
/// or can't update itself.
pub fn config() -> Option<Config> {
    use barley_core::store::defaults;
    if let Some(c) = lock(&TEST_CONFIG).clone() {
        return Some(c);
    }
    let roots: Vec<PublicKey> = TrustStore::parse(&defaults::trust().join("\n")).ok()?.roots().cloned().collect();
    if !SUPPORTED || !RELEASE_BUILD || roots.is_empty() {
        return None;
    }
    let (url, beta) = if defaults::test_build() { (TEST_ADDRESS.unwrap_or(LATEST_TEST), None) } else { (LATEST, Some(BETA)) };
    Some(Config { url: url.into(), beta_url: beta.map(String::from), roots, program: program()?, build: build() })
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

static PROGRAM: OnceLock<Option<PathBuf>> = OnceLock::new();

/// The program file this process was started from. Asked for first thing in
/// `main`: once the file has been replaced, the system names the old one.
pub fn program() -> Option<PathBuf> {
    PROGRAM.get_or_init(|| std::env::current_exe().ok()).clone()
}

/// `barley` → `barley.previous`, beside it.
fn beside(program: &Path, suffix: &str) -> PathBuf {
    let mut name = program.file_name().unwrap_or_default().to_owned();
    name.push(".");
    name.push(suffix);
    program.with_file_name(name)
}

#[derive(Clone, Debug)]
pub struct Found {
    pub release: Verified,
    /// Where the release file came from; downloads may sit beside it.
    pub url: String,
    /// The download itself, if the user chose files (a USB stick, a copy
    /// from someone else). Then nothing is fetched.
    pub file: Option<PathBuf>,
    /// Found among the betas, and not (yet) released to everyone.
    pub beta: bool,
}

#[derive(Clone, Debug, Default)]
pub enum State {
    #[default]
    Idle,
    Checking,
    /// Checked: nothing newer.
    Newest,
    Available(Found),
    /// The file being downloaded, and its full size.
    Downloading(PathBuf, u64),
    Installing,
    /// Checked and handed to the system's installer (Android, a `.deb`) or
    /// Barley's setup (Windows), which asks the user. On Android and Windows
    /// Barley is closed while it is replaced, so this is as far as it sees.
    Confirm(Found),
    /// In place; it runs when Barley next starts.
    Installed(String),
    Failed(String),
}

static STATE: Mutex<State> = Mutex::new(State::Idle);

pub fn state() -> State {
    lock(&STATE).clone()
}

fn set(s: State) {
    *lock(&STATE) = s;
}

pub fn busy() -> bool {
    matches!(*lock(&STATE), State::Checking | State::Downloading(..) | State::Installing)
}

/// How much of a download has arrived.
pub fn downloaded(file: &Path) -> u64 {
    let mut partial = file.as_os_str().to_owned();
    partial.push(".partial");
    std::fs::metadata(partial).map_or(0, |m| m.len())
}

/// Fetch and verify the release file, in the background; [`state`] follows.
pub fn check(store: Store) {
    start_check(store, false);
}

fn start_check(store: Store, by_itself: bool) {
    if busy() || matches!(state(), State::Installed(_)) {
        return;
    }
    let Some(c) = config() else { return };
    set(State::Checking);
    std::thread::spawn(move || {
        let found = look(&store, &c);
        if found.is_ok() {
            let _ = Prefs::change(&store, |p| p.checked = now());
        }
        set(match found {
            Ok(Some(f)) => State::Available(f),
            Ok(None) => State::Newest,
            // offline, perhaps: nobody asked just now, so nobody is told
            Err(_) if by_itself => State::Idle,
            Err(e) => State::Failed(e),
        })
    });
}

/// Look if the user turned that on and it is time: once a day, and after a
/// look that failed (offline) not again for an hour. Leaves alone what the
/// user is in the middle of. True if it started looking.
pub fn check_if_due(store: Store) -> bool {
    static TRIED: Mutex<Option<std::time::Instant>> = Mutex::new(None);
    let free = match state() {
        State::Idle | State::Newest | State::Failed(_) => true,
        State::Available(f) => f.file.is_none(),
        _ => false,
    };
    if !free || config().is_none() || !Prefs::load(&store).due() {
        return false;
    }
    let mut tried = lock(&TRIED);
    if tried.is_some_and(|t| t.elapsed().as_secs() < 60 * 60) {
        return false;
    }
    *tried = Some(std::time::Instant::now());
    start_check(store, true);
    true
}

/// An update from files the user chose: the release file and the download it
/// names, checked just as one from the internet is. Nothing is fetched.
pub fn from_files(store: Store, files: Vec<PathBuf>) {
    if busy() || files.is_empty() || matches!(state(), State::Installed(_)) {
        return;
    }
    let Some(c) = config() else { return };
    set(State::Checking);
    std::thread::spawn(move || {
        set(match open_files(&store, &c, &files) {
            Ok(f) => State::Available(f),
            Err(e) => {
                clear_picked(&store);
                State::Failed(e)
            }
        })
    });
}

/// The release file's name, as published.
const RELEASE_FILE: &str = "barley.release";

fn open_files(store: &Store, c: &Config, files: &[PathBuf]) -> Result<Found, String> {
    use std::io::Read;
    let head = |p: &Path, n: u64| -> std::io::Result<Vec<u8>> {
        let mut b = Vec::new();
        std::fs::File::open(p)?.take(n).read_to_end(&mut b)?;
        Ok(b)
    };
    let is_release = |p: &PathBuf| p.is_file() && head(p, 8).is_ok_and(|b| b == barley_release::MAGIC);
    // chosen, or beside what was chosen (Android gives only what was chosen)
    let path = files
        .iter()
        .cloned()
        .chain(files.iter().filter_map(|f| f.parent()).map(|d| d.join(RELEASE_FILE)))
        .find(is_release)
        .ok_or_else(|| format!("Barley's signed release file isn't there. Choose {RELEASE_FILE} together with the download it came with."))?;
    let bytes = head(&path, barley_release::MAX_FILE as u64 + 1).map_err(|e| format!("{} can't be read: {e}.", path.display()))?;
    let release = barley_release::read(&bytes, &shipped(store, c)?).map_err(|e| format!("Not used: {e}."))?;
    let r = &release.release;
    if !release.is_newer_than(c.build) {
        return Err(format!("That is Barley {} (build {}), and you have build {}, so there is nothing newer to install.", r.version, r.build, c.build));
    }
    let d = release.download(&platform()).ok_or_else(|| no_download(&r.version))?;
    // by its content: copying may have renamed it ("… (1).apk")
    let mut near: Vec<PathBuf> = files.iter().filter(|f| **f != path).cloned().collect();
    near.extend(path.parent().map(|dir| dir.join(&d.name)).filter(|p| p.is_file()));
    if near.is_empty() {
        return Err(format!("The download itself is needed too: choose {} together with {RELEASE_FILE}.", d.name));
    }
    let file = near.into_iter().find(|f| d.check(f).is_ok()).ok_or_else(|| {
        format!("The file that came with it isn't {} as the Barley project signed it: it is another version, incomplete or altered. Nothing was changed.", d.name)
    })?;
    Ok(Found { release: release.clone(), url: String::new(), file: Some(file), beta: false })
}

fn no_download(version: &str) -> String {
    format!("Barley {version} has no download for this device ({}).", platform())
}

/// Where `MainActivity` copies files chosen for an update (Android).
pub fn picked_dir(store: &Store) -> PathBuf {
    store.data_dir.join("update-picked")
}

fn clear_picked(store: &Store) {
    let _ = std::fs::remove_dir_all(picked_dir(store));
}

fn look(store: &Store, c: &Config) -> Result<Option<Found>, String> {
    let trust = shipped(store, c)?;
    let beta = c.beta_url.as_ref().filter(|_| Prefs::load(store).beta);
    let mut found: Vec<(Verified, &String, bool)> = Vec::new();
    let mut unreached = None;
    for (url, is_beta) in std::iter::once((&c.url, false)).chain(beta.map(|u| (u, true))) {
        match fetch_release(store, url, &trust) {
            Ok(Some(r)) => found.push((r, url, is_beta)),
            Ok(None) => {}
            // offline, or one address not there: the other may answer
            Err(Look::Unreached(e)) => unreached = unreached.or(Some(e)),
            // a file that is there but not right is always said
            Err(Look::Refused(e)) => return Err(e),
        }
    }
    // the newest; the same build both as a beta and released is released
    let Some((release, url, beta)) = found.into_iter().max_by_key(|(r, _, b)| (r.release.build, !b)) else {
        return Err(unreached.unwrap_or_else(|| "No update has been published yet.".into()));
    };
    Ok(release.is_newer_than(c.build).then(|| Found { release, url: url.clone(), file: None, beta }))
}

enum Look {
    Unreached(String),
    Refused(String),
}

/// One release file: `None` if nothing is published there.
fn fetch_release(store: &Store, url: &str, trust: &TrustStore) -> Result<Option<Verified>, Look> {
    let bytes = match crate::net::fetcher(store).map_err(Look::Unreached)?.fetch_bytes(url, barley_release::MAX_FILE as u64) {
        Ok(b) => b,
        Err(sheaf_fetch::Error::Status { status: 404, .. }) => return Ok(None),
        Err(e) => return Err(Look::Unreached(format!("Couldn't look for updates: {e}"))),
    };
    barley_release::read(&bytes, trust).map(Some).map_err(|e| Look::Refused(format!("Not used: {e}.")))
}

/// Barley's own roots, less what this device knows to be revoked.
fn shipped(store: &Store, c: &Config) -> Result<TrustStore, String> {
    let device = store.trust().map_err(|e| format!("The list of trusted and revoked keys can't be read, so an update can't be checked: {e}"))?;
    Ok(device.with_only_roots(c.roots.iter().cloned()))
}

/// Download the update and put it in place, in the background.
pub fn install(store: Store, found: Found) {
    if busy() {
        return;
    }
    let Some(c) = config() else { return };
    set(if found.file.is_some() { State::Installing } else { State::Downloading(PathBuf::new(), 0) });
    std::thread::spawn(move || {
        set(match fetch_and_replace(&store, &c, &found) {
            Ok(Handed::ToInstaller) => State::Confirm(found),
            Ok(Handed::Installed) => State::Installed(found.release.release.version),
            Err(e) => {
                clear_picked(&store);
                State::Failed(e)
            }
        })
    });
}

/// How far an update got.
#[derive(Debug)]
enum Handed {
    /// In place: it runs when Barley next starts.
    Installed,
    /// With the system's installer, or Barley's setup, which asks the user.
    ToInstaller,
}

fn fetch_and_replace(store: &Store, c: &Config, found: &Found) -> Result<Handed, String> {
    let program = kind() == Kind::Program;
    // before a large download, not after it
    if program {
        can_replace(&c.program)?;
    }
    let r = &found.release;
    let d = r.download(&platform()).ok_or_else(|| no_download(&r.release.version))?;
    let dir = store.data_dir.join("updates");
    let file = dir.join(&d.name);
    // handed over before, and not installed (yet)
    if !program && d.check(&file).is_ok() {
        set(State::Installing);
        return hand_over(r, d, &file);
    }
    // what an earlier try left behind
    clear_downloads(store);
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let got = if let Some(chosen) = &found.file {
        set(State::Installing);
        copy(chosen, d, &file)
    } else {
        set(State::Downloading(file.clone(), d.size));
        fetch(store, found, d, &file)
    };
    // checked again from here on, in Barley's own copy
    let result = got.and_then(|()| {
        set(State::Installing);
        if program { replace(c, r, d, &file).map(|()| Handed::Installed) } else { hand_over(r, d, &file) }
    });
    // the installer still has to read it
    if result.is_err() || program {
        clear_downloads(store);
    }
    result
}

/// The chosen file into Barley's own folder: what is on a stick could change
/// between being checked and being used.
fn copy(from: &Path, d: &Download, to: &Path) -> Result<(), String> {
    use std::io::Read;
    let result = std::fs::File::open(from).and_then(|f| std::io::copy(&mut f.take(d.size + 1), &mut std::fs::File::create(to)?));
    result.map(|_| ()).map_err(|e| format!("{} can't be read any more ({e}). Nothing was changed.", from.display()))
}

fn clear_downloads(store: &Store) {
    let _ = std::fs::remove_dir_all(store.data_dir.join("updates"));
}

/// Remove what an update left behind, when Barley opens: Android and
/// Windows close it while installing one, and a `.deb` waits for the
/// system's installer.
pub fn clear_leftovers(store: &Store) {
    clear_downloads(store);
    clear_picked(store);
}

/// Check the download again and hand it to what installs it.
fn hand_over(r: &Verified, d: &Download, file: &Path) -> Result<Handed, String> {
    let unchanged = |e: String| format!("{e} Nothing was changed.");
    d.check(file).map_err(|e| unchanged(format!("The update wasn't used: {e}.")))?;
    match kind() {
        Kind::Apk => hand_over_apk(r, file).map(|()| Handed::ToInstaller).map_err(unchanged),
        Kind::Deb => {
            deb::check(file, &r.release.version, r.release.build).map_err(unchanged)?;
            install_deb(file)
        }
        Kind::Setup => run_setup(file).map(|()| Handed::ToInstaller).map_err(unchanged),
        Kind::Program => Err("This copy of Barley replaces its own program.".into()),
    }
}

/// A checked `.deb`: installed by apt as root, after the system asks for
/// the user's password (`pkexec`); without `pkexec`, opened with the
/// desktop's software installer.
fn install_deb(file: &Path) -> Result<Handed, String> {
    use std::process::{Command, Stdio};
    let apt = ["/usr/bin/apt-get", "/bin/apt-get"].into_iter().find(|p| Path::new(p).exists());
    let Some(apt) = apt else { return open_with_system(file).map(|()| Handed::ToInstaller) };
    // -y: there is no terminal to answer in; a path, so apt reads this file
    let out = Command::new("pkexec").arg(apt).args(["install", "-y", "-q"]).arg(file).stdin(Stdio::null()).output();
    match out {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => open_with_system(file).map(|()| Handed::ToInstaller),
        Err(e) => Err(format!("The system's password prompt (pkexec) couldn't be started: {e}. Nothing was changed.")),
        Ok(o) => apt_result(o.status.code(), &String::from_utf8_lossy(&o.stderr), file),
    }
}

/// What `pkexec apt-get install` ended with: pkexec's own codes (126: the
/// prompt was closed, 127: not allowed), else apt's.
fn apt_result(code: Option<i32>, stderr: &str, file: &Path) -> Result<Handed, String> {
    let yourself = format!("You can install it yourself in a terminal: sudo apt install {}", file.display());
    match code {
        Some(0) => Ok(Handed::Installed),
        Some(126) => Err("Installing was cancelled at the password prompt. Nothing was changed.".into()),
        Some(127) => Err(format!("The system didn't allow installing (the password wasn't accepted, or this account may not install software). Nothing was changed. {yourself}")),
        _ => {
            // apt's own messages ("E: …"), not its notes ("N: …", "W: …")
            let said: Vec<&str> = stderr.lines().filter(|l| l.starts_with("E:")).collect();
            let said = if said.is_empty() { stderr.lines().last().unwrap_or("").trim().to_string() } else { said.join(" ") };
            let said = if said.is_empty() { String::new() } else { format!(": {said}") };
            Err(format!("apt couldn't install the update{said}. {yourself}"))
        }
    }
}

/// Android: check the APK and open the system's installer with it.
#[cfg(target_os = "android")]
fn hand_over_apk(r: &Verified, file: &Path) -> Result<(), String> {
    let path = file.to_string_lossy();
    let said = crate::picker::call_activity_string_arg("apkInfo", &path)?;
    is_the_app(&said, r.release.build)?;
    match crate::picker::call_activity_string_arg("installApk", &path) {
        Ok(e) if e.is_empty() => Ok(()),
        Ok(e) | Err(e) => Err(format!("Android's installer couldn't be opened: {e}.")),
    }
}

#[cfg(not(target_os = "android"))]
fn hand_over_apk(_: &Verified, _: &Path) -> Result<(), String> {
    Err("Only Android installs an APK.".into())
}

/// The desktop's own program for this kind of file: for a `.deb`, its
/// software installer (COSMIC Store, GNOME Software, …).
fn open_with_system(file: &Path) -> Result<(), String> {
    use std::process::{Command, Stdio};
    let status = Command::new("xdg-open").arg(file).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
    match status {
        Ok(s) if s.success() => Ok(()),
        Ok(s) => Err(format!("No installer opened the update ({s}). Open {} yourself to install it.", file.display())),
        Err(e) => Err(format!("No installer opened the update ({e}). Open {} yourself to install it.", file.display())),
    }
}

/// Windows: start the checked setup program. Barley closes next, so that
/// its files can be replaced; the setup offers to start it again.
fn run_setup(file: &Path) -> Result<(), String> {
    let mut c = std::process::Command::new(file);
    c.arg("/UPDATE");
    c.spawn().map(|_| ()).map_err(|e| format!("The setup program couldn't be started: {e}."))
}

/// What Android reads in the APK ("package build") must be Barley, and the
/// build the signed file names.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
fn is_the_app(said: &str, build: u32) -> Result<(), String> {
    if said == format!("{} {build}", barley_release::APP) {
        return Ok(());
    }
    Err(match said.split_once(' ') {
        Some((app, n)) if app == barley_release::APP => format!("The app in the update says it is build {n}, not {build}."),
        Some((app, _)) => format!("The app in the update is “{app}”, not Barley."),
        None => "Android can't read the app in the update.".into(),
    })
}

/// Android asks once before an app may install others: true if it may.
/// Otherwise the system's page for allowing it is opened.
pub fn allowed_to_install() -> Result<bool, String> {
    #[cfg(target_os = "android")]
    return match crate::picker::call_activity_string("allowInstalling")?.as_str() {
        "yes" => Ok(true),
        "asked" => Ok(false),
        e => Err(e.to_string()),
    };
    #[cfg(not(target_os = "android"))]
    Ok(true)
}

/// From the addresses in the signed file, then from beside it (a mirror).
fn fetch(store: &Store, found: &Found, d: &Download, file: &Path) -> Result<(), String> {
    let expect = sheaf_fetch::Expect { bytes: d.size, sha256: d.sha256.clone() };
    let beside = url::Url::parse(&found.url).and_then(|u| u.join(&d.name)).map(String::from).ok();
    let fetcher = crate::net::fetcher(store)?;
    let mut last = "it names no address".to_string();
    for url in d.urls.iter().cloned().chain(beside) {
        match fetcher.fetch_to_file(&url, file, d.size, Some(&expect)) {
            Ok(_) => return Ok(()),
            Err(e) => last = e.to_string(),
        }
    }
    Err(format!("The update couldn't be downloaded: {last}. Nothing was changed."))
}

/// Whether the program's folder can be written: not when a package manager
/// or an administrator installed it.
fn can_replace(program: &Path) -> Result<(), String> {
    let probe = beside(program, "new");
    let _ = std::fs::remove_file(&probe);
    std::fs::File::create_new(&probe).map_err(|_| {
        format!("Barley can't change its own program ({}). Update it the way it was installed.", program.display())
    })?;
    let _ = std::fs::remove_file(&probe);
    Ok(())
}

/// Steps 1–3 above. Whatever fails, the running program stays as it was.
fn replace(c: &Config, r: &Verified, d: &Download, file: &Path) -> Result<(), String> {
    let unchanged = |e: String| format!("{e} Nothing was changed.");
    d.check(file).map_err(|e| unchanged(format!("The update wasn't used: {e}.")))?;
    let new = beside(&c.program, "new");
    let _ = std::fs::remove_file(&new);
    let staged = unpack(file, &new).and_then(|()| try_out(&new, &build_info(&r.release.version, r.release.build))).and_then(|()| put_in_place(&c.program, &new, &r.release.version));
    if staged.is_err() {
        let _ = std::fs::remove_file(&new);
    }
    staged.map_err(unchanged)
}

/// No Barley program is larger.
#[cfg(feature = "self-update")]
const MAX_PROGRAM: u64 = 1024 * 1024 * 1024;

/// Write the program in the archive (`Barley-…/barley`) to `new`. Nothing
/// else in it is unpacked.
#[cfg(feature = "self-update")]
fn unpack(archive: &Path, new: &Path) -> Result<(), String> {
    let f = std::fs::File::open(archive).map_err(|e| format!("The update couldn't be unpacked: {e}."))?;
    unpack_from(flate2::read::GzDecoder::new(std::io::BufReader::new(f)), |p| p.components().count() == 2 && p.file_name() == Some("barley".as_ref()), new)
}

/// Write the one file in a tar stream that `wanted` picks to `new`, as a
/// program.
#[cfg(feature = "self-update")]
fn unpack_from(r: impl std::io::Read, wanted: impl Fn(&Path) -> bool, new: &Path) -> Result<(), String> {
    use std::io::{Read, Write};
    let bad = |e: std::io::Error| format!("The update couldn't be unpacked: {e}.");
    let mut tar = tar::Archive::new(r);
    for entry in tar.entries().map_err(bad)? {
        let entry = entry.map_err(bad)?;
        let path = entry.path().map_err(bad)?.into_owned();
        if !entry.header().entry_type().is_file() || !wanted(&path) {
            continue;
        }
        let size = entry.size();
        if size == 0 || size > MAX_PROGRAM {
            break;
        }
        let mut opts = std::fs::OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut opts, 0o755);
        let mut out = opts.open(new).map_err(bad)?;
        let n = std::io::copy(&mut entry.take(size), &mut out).map_err(bad)?;
        out.flush().and_then(|()| out.sync_all()).map_err(bad)?;
        return if n == size { Ok(()) } else { Err("The update's program is cut short.".into()) };
    }
    Err("The update has no program in it.".into())
}

#[cfg(not(feature = "self-update"))]
fn unpack(_: &Path, _: &Path) -> Result<(), String> {
    Err("This build of Barley doesn't update itself.".into())
}

/// Run the new program just far enough to say which build it is: it must
/// start on this computer, and be the build the signed file names.
fn try_out(new: &Path, expected: &str) -> Result<(), String> {
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};
    let t = Instant::now();
    let doesnt = |why: String| format!("The new version doesn't run on this computer ({why}).");
    let mut child = loop {
        match Command::new(new).arg(BUILD_INFO).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() {
            Ok(c) => break c,
            // another thread was starting a program while we wrote the file
            // and briefly holds it open
            Err(e) if e.kind() == std::io::ErrorKind::ExecutableFileBusy && t.elapsed() < Duration::from_secs(5) => std::thread::sleep(Duration::from_millis(50)),
            Err(e) => return Err(doesnt(e.to_string())),
        }
    };
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) if t.elapsed() < Duration::from_secs(20) => std::thread::sleep(Duration::from_millis(50)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(doesnt("it didn't answer".into()));
            }
        }
    };
    let mut said = String::new();
    if let Some(out) = child.stdout.take() {
        let _ = std::io::Read::read_to_string(&mut std::io::Read::take(out, 1000), &mut said);
    }
    if !status.success() {
        return Err(doesnt(status.to_string()));
    }
    if said.trim() != expected {
        return Err(format!("The program in the update says it is “{}”, not “{expected}”.", said.trim()));
    }
    Ok(())
}

fn put_in_place(program: &Path, new: &Path, version: &str) -> Result<(), String> {
    let (previous, marker) = (beside(program, "previous"), beside(program, "starting"));
    let failed = |e: std::io::Error| format!("The new version couldn't be put in place: {e}.");
    // from here the marker speaks of the program put in place, not this one
    COUNTED.store(false, Ordering::Release);
    let _ = std::fs::remove_file(&previous);
    if std::fs::hard_link(program, &previous).is_err() {
        std::fs::copy(program, &previous).map_err(failed)?;
    }
    std::fs::write(&marker, format!("0 {version}")).map_err(failed)?;
    std::fs::rename(new, program).map_err(|e| {
        let _ = std::fs::remove_file(&marker);
        failed(e)
    })
}

/// This process is a new version's counted start, so it is the one to say
/// that the start went well. The old version, closing after it installed the
/// update, is not.
static COUNTED: AtomicBool = AtomicBool::new(false);

/// The program file to look beside.
fn own() -> Option<PathBuf> {
    lock(&TEST_CONFIG).as_ref().map(|c| c.program.clone()).or_else(program)
}

/// First thing when Barley opens its window: if an update was just put in
/// place, count this start; if two didn't get through, bring back the
/// program from before and start that instead.
pub fn on_start() {
    let Some(program) = own() else { return };
    let marker = beside(&program, "starting");
    let Ok(text) = std::fs::read_to_string(&marker) else { return };
    let (tries, version) = text.split_once(' ').unwrap_or(("0", ""));
    let tries: u32 = tries.parse().unwrap_or(0);
    if tries < 2 {
        let _ = std::fs::write(&marker, format!("{} {version}", tries + 1));
        COUNTED.store(true, Ordering::Release);
        return;
    }
    let _ = std::fs::remove_file(&marker);
    if std::fs::rename(beside(&program, "previous"), &program).is_err() {
        return;
    }
    eprintln!("barley: version {version} didn't start twice; going back to the one before");
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        let e = std::process::Command::new(&program).args(std::env::args_os().skip(1)).env(WENT_BACK, version).exec();
        eprintln!("barley: {e}");
    }
}

/// Barley got through its start (its window has been open a while, or was
/// closed in the ordinary way).
pub fn started() {
    if COUNTED.swap(false, Ordering::AcqRel)
        && let Some(p) = own()
    {
        let _ = std::fs::remove_file(beside(&p, "starting"));
    }
}

/// The version that was undone, if this start followed that.
pub fn went_back() -> Option<String> {
    std::env::var(WENT_BACK).ok()
}

static RESTART: AtomicBool = AtomicBool::new(false);

/// Start again (the new program) once the window has closed.
pub fn restart_after_closing() {
    RESTART.store(true, Ordering::Release);
}

pub fn restart_wanted() -> bool {
    RESTART.load(Ordering::Acquire)
}

/// The window has closed: start the program now in place. False if it
/// wasn't asked for, or didn't start.
pub fn restart(library_dir: &Path) -> bool {
    if !restart_wanted() {
        return false;
    }
    let Some(program) = program() else { return false };
    let mut c = std::process::Command::new(program);
    c.arg("--library").arg(library_dir).env_remove(WENT_BACK);
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut c, 0);
    c.spawn().inspect_err(|e| eprintln!("barley: couldn't start again: {e}")).is_ok()
}

/// What the user chose about updates: `update.json` beside the library.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Prefs {
    /// Look once a day while Barley is open. Off unless turned on: each look
    /// shows the server this device's internet address.
    pub auto: bool,
    /// When it last looked (seconds since 1970).
    pub checked: u64,
    /// A build the user said "Not now" to: not mentioned again by itself.
    pub later: u32,
    /// Offer betas too: new versions to try before everyone has them.
    pub beta: bool,
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

impl Prefs {
    pub fn load(store: &Store) -> Prefs {
        let v: serde_json::Value = std::fs::read(store.data_dir.join("update.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Prefs {
            auto: v["auto"].as_bool().unwrap_or(false),
            checked: v["checked"].as_u64().unwrap_or(0),
            later: v["later"].as_u64().and_then(|n| n.try_into().ok()).unwrap_or(0),
            beta: v["beta"].as_bool().unwrap_or(false),
        }
    }

    /// Change what is saved, one change at a time.
    pub fn change(store: &Store, f: impl FnOnce(&mut Prefs)) -> Result<(), String> {
        static ONE: Mutex<()> = Mutex::new(());
        let _one = lock(&ONE);
        let mut p = Prefs::load(store);
        f(&mut p);
        p.save(store)
    }

    pub fn save(&self, store: &Store) -> Result<(), String> {
        let v = serde_json::json!({ "auto": self.auto, "checked": self.checked, "later": self.later, "beta": self.beta });
        let (path, tmp) = (store.data_dir.join("update.json"), store.data_dir.join("update.json.tmp"));
        std::fs::write(&tmp, v.to_string()).and_then(|()| std::fs::rename(&tmp, &path)).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// Whether to look by itself now. A clock set back doesn't stop it.
    pub fn due(&self) -> bool {
        self.auto && now().abs_diff(self.checked) >= 24 * 60 * 60
    }
}

/// "Not now": back to where it was, and not mentioned again by itself.
pub fn not_now(store: &Store, found: &Found) -> Result<(), String> {
    set(State::Idle);
    clear_picked(store);
    Prefs::change(store, |p| p.later = found.release.release.build)
}

/// A Debian package: an `ar` archive of `debian-binary`, `control.tar.gz`
/// and `data.tar.gz` (`tools/release-linux.sh` makes them so).
#[cfg(feature = "self-update")]
pub mod deb {
    use std::io::{Read, Seek, SeekFrom};
    use std::path::Path;

    /// The package must be Barley at this version and build, and the program
    /// in it must run here and say so.
    pub fn check(file: &Path, version: &str, build: u32) -> Result<(), String> {
        let bad = |e: std::io::Error| format!("The package can't be read: {e}.");
        let mut f = std::fs::File::open(file).map_err(bad)?;
        let mut magic = [0u8; 8];
        f.read_exact(&mut magic).map_err(bad)?;
        if &magic != b"!<arch>\n" {
            return Err("The update isn't a Debian package.".into());
        }
        let mut control = None;
        let mut program = None;
        let new = file.with_extension("program");
        let _ = std::fs::remove_file(&new);
        loop {
            let mut head = [0u8; 60];
            match f.read_exact(&mut head) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
                Err(e) => return Err(bad(e)),
            }
            let name = String::from_utf8_lossy(&head[..16]).trim_end().trim_end_matches('/').to_string();
            let size: u64 = String::from_utf8_lossy(&head[48..58]).trim().parse().map_err(|_| "The package is damaged.".to_string())?;
            let start = f.stream_position().map_err(bad)?;
            match name.as_str() {
                "control.tar.gz" => control = Some(read_control(&mut (&mut f).take(size))?),
                "data.tar.gz" => {
                    let wanted = |p: &Path| p.strip_prefix(".").unwrap_or(p) == Path::new("usr/bin/barley");
                    program = Some(super::unpack_from(flate2::read::GzDecoder::new((&mut f).take(size)), wanted, &new));
                }
                _ => {}
            }
            f.seek(SeekFrom::Start(start + size + size % 2)).map_err(bad)?;
        }
        let result = (|| {
            let fields = control.ok_or("The package has no control file.")?;
            let field = |k: &str| fields.lines().find_map(|l| l.strip_prefix(k).and_then(|v| v.strip_prefix(':')).map(|v| v.trim().to_string())).unwrap_or_default();
            if field("Package") != "barley" {
                return Err(format!("The package is “{}”, not Barley.", field("Package")));
            }
            let want = package_version(version, build);
            if field("Version") != want {
                return Err(format!("The package says it is version {}, not {want}.", field("Version")));
            }
            program.unwrap_or_else(|| Err("The package has no program in it.".into()))?;
            super::try_out(&new, &super::build_info(version, build))
        })();
        let _ = std::fs::remove_file(&new);
        result
    }

    /// The package's version for a Barley version and build: `1.1-55`. The
    /// build goes up with every package, so the system takes it as newer.
    pub fn package_version(version: &str, build: u32) -> String {
        format!("{version}-{build}")
    }

    fn read_control(r: &mut impl Read) -> Result<String, String> {
        let bad = |e: std::io::Error| format!("The package's control file can't be read: {e}.");
        let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(r));
        for entry in tar.entries().map_err(bad)? {
            let entry = entry.map_err(bad)?;
            let path = entry.path().map_err(bad)?.into_owned();
            if path.file_name() == Some("control".as_ref()) && entry.size() < 64 * 1024 {
                let mut s = String::new();
                entry.take(64 * 1024).read_to_string(&mut s).map_err(bad)?;
                return Ok(s);
            }
        }
        Err("The package has no control file.".into())
    }
}

#[cfg(not(feature = "self-update"))]
mod deb {
    pub fn check(_: &std::path::Path, _: &str, _: u32) -> Result<(), String> {
        Err("This build of Barley doesn't update itself.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_apt_ended_with_is_said() {
        let f = Path::new("/home/u/.local/share/barley/updates/barley_1.3-57_amd64.deb");
        assert!(matches!(apt_result(Some(0), "N: Download is performed unsandboxed as root", f), Ok(Handed::Installed)));
        assert!(apt_result(Some(126), "", f).unwrap_err().contains("cancelled"));
        assert!(apt_result(Some(127), "", f).unwrap_err().contains("sudo apt install /home/u/.local/share/barley/updates/barley_1.3-57_amd64.deb"));
        let e = apt_result(Some(100), "W: something\nE: Could not get lock /var/lib/dpkg/lock-frontend\nN: note", f).unwrap_err();
        assert!(e.starts_with("apt couldn't install the update: E: Could not get lock"), "{e}");
        assert!(apt_result(None, "", f).unwrap_err().starts_with("apt couldn't install the update. You can"));
    }

    #[test]
    fn an_apk_must_be_barley_and_the_promised_build() {
        let app = barley_release::APP;
        assert_eq!(is_the_app(&format!("{app} 52"), 52), Ok(()));
        assert!(is_the_app(&format!("{app} 1"), 52).unwrap_err().contains("says it is build 1, not 52"));
        assert!(is_the_app("org.example.other 52", 52).unwrap_err().contains("not Barley"));
        assert!(is_the_app("", 52).unwrap_err().contains("can't read"));
        assert!(is_the_app(&format!("{app}.evil 52"), 52).is_err());
    }

    #[test]
    fn versions_are_shown_as_one_point_one() {
        assert_eq!(shown_version("1.0.0"), "1.0");
        assert_eq!(shown_version("1.10.0"), "1.10");
        assert_eq!(shown_version("2.0.0"), "2.0");
        assert_eq!(shown_version("1.0.1"), "1.0.1");
        assert_eq!(shown_version("0.1.0"), "0.1");
        assert_eq!(version(), shown_version(env!("CARGO_PKG_VERSION")));
    }
}
