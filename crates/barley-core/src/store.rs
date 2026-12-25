//! Installing resources: find signed packs and repositories (a USB stick,
//! an SD card, a folder), show what they offer, and install or update them
//! into the library with every check `sheaf-pack` makes (SPEC §9.3).
//!
//! Layout of the app's data folder:
//! ```text
//! <data>/library/<resource id>.sheaf      installed resources (+ .manifest.json sidecar)
//! <data>/trust.keys                       trusted publisher and repository keys
//! <data>/inbox/                           drop packs or a repository folder here
//! <data>/repos.json                       highest index sequence seen per repository
//! ```
//! The user may also add their own unsigned `.sheaf` files
//! ([`Store::add_personal`]). They are rebuilt like a pack's content but
//! never count as verified, and never replace a verified resource.
//!
//! Trust is never taken from a source: a repository or pack can't make
//! itself trusted. Keys are added to `trust.keys` by the user (or shipped
//! with the app once the project keys exist).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sheaf_pack::repo::{self, INDEX_FILE};
use sheaf_pack::{InstallOptions, Manifest, TrustStore};

use crate::{Error, Result};

const TRUST_FILE: &str = "trust.keys";

/// What a new installation starts with ([`Store::ensure_defaults`]).
pub mod defaults {
    /// Trust store lines: the Barley project's root key, made at the key
    /// ceremony (2026-12-21, `sheaf/docs/key-ceremony.md`). Fingerprint
    /// `f74e 1994 5b45 42ea ed8f c6d8 7f12 27c7`.
    pub const TRUST: &[&str] = &["sheaf-root ed25519 /XUhovTcDNJShmo3Yw2PgCjFuO3FzHYYaO9P/p61ZRw= Barley Project Root"];
    /// A **test build's** extra trust line, given at build time in
    /// `BARLEY_TEST_TRUST` (the throwaway test root, e.g. from
    /// `tools/release-apk.sh --test-trust`). Ordinary builds have none.
    pub const TEST_TRUST: Option<&str> = option_env!("BARLEY_TEST_TRUST");

    /// Whether this is a test build ([`TEST_TRUST`]).
    pub fn test_build() -> bool {
        TEST_TRUST.is_some_and(|l| !l.trim().is_empty())
    }

    /// The trust lines a new installation starts with: the project's root,
    /// and in a test build the test root as well.
    pub fn trust() -> Vec<&'static str> {
        TRUST.iter().copied().chain(TEST_TRUST.filter(|_| test_build())).collect()
    }
    /// Repositories listed on first run. Barley doesn't contact them until
    /// the user presses Refresh.
    pub const REPOSITORIES: &[&str] = &["https://barley-bible.github.io/library"];
}
const STATE_FILE: &str = "repos.json";

fn err(e: sheaf_pack::Error) -> Error {
    Error::NotFound(e.to_string())
}

/// An installed resource.
#[derive(Debug, Clone)]
pub struct InstalledResource {
    pub id: String,
    pub title: String,
    pub version: String,
    pub license: String,
    pub file: PathBuf,
    pub bytes: u64,
    /// Present when installed from a verified pack.
    pub sequence: Option<u64>,
    /// Trusted signers recorded at install; empty for the user's own files.
    pub signers: Vec<String>,
}

impl InstalledResource {
    pub fn verified(&self) -> bool {
        self.sequence.is_some()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OfferState {
    New,
    /// A newer sequence than the installed one.
    Update { installed_version: String },
    /// Same or older than what is installed.
    Installed,
    /// Installed as a hand-copied file with no record; the pack would
    /// replace it with a verified copy.
    ReplacesUnverified,
}

/// Something a source offers to install.
#[derive(Debug, Clone)]
pub struct Offer {
    pub resource_id: String,
    pub title: String,
    pub version: String,
    pub license: String,
    pub sequence: u64,
    pub bytes: u64,
    pub state: OfferState,
    /// Trusted signers of the pack itself; empty means it would be refused.
    pub trusted_signers: Vec<String>,
    /// Key ids of signers not in the trust store, so a user can check them.
    pub unknown_signers: Vec<String>,
    /// What kind of resource it is (`bible`, `commentary`, `book`, ...), as
    /// the repository's catalogue lists it; None for loose packs and older
    /// catalogues.
    pub profile: Option<String>,
    source: SourceRef,
}

#[derive(Debug, Clone)]
enum SourceRef {
    /// Repository folder and its name (for the rollback check).
    Repo(PathBuf, String),
    Pack(PathBuf),
    /// A pack listed by a remote repository's verified catalogue, not yet
    /// downloaded: the local mirror folder, repository name, the pack's
    /// address, and the size and hash the catalogue lists.
    Remote { dir: PathBuf, name: String, url: String, file: String, expect: sheaf_fetch::Expect },
}

impl Offer {
    /// Listed by a remote repository and not downloaded yet.
    pub fn needs_download(&self) -> bool {
        matches!(self.source, SourceRef::Remote { .. })
    }
    pub fn trusted(&self) -> bool {
        !self.trusted_signers.is_empty()
    }
    pub fn can_install(&self) -> bool {
        self.trusted() && matches!(self.state, OfferState::New | OfferState::Update { .. } | OfferState::ReplacesUnverified)
    }
}

#[derive(Debug, Clone)]
pub enum SourceKind {
    /// A signed repository: name, index sequence and trusted index signers.
    Repository { name: String, sequence: u64, signers: Vec<String> },
    /// A folder (or file) of loose packs.
    Packs,
}

#[derive(Debug, Clone)]
pub struct Source {
    pub path: PathBuf,
    /// The address, for a repository fetched over the network.
    pub remote: Option<String>,
    pub kind: SourceKind,
    pub offers: Vec<Offer>,
    /// Packs or entries that failed a check, with the reason.
    pub problems: Vec<String>,
}

#[derive(Default, Serialize, Deserialize)]
struct State {
    /// repository name → highest index sequence seen
    repos: BTreeMap<String, u64>,
    /// addresses of remote repositories the user added
    #[serde(default)]
    remotes: Vec<String>,
    /// fetch through a Tor running on this device (Orbot, tor, Tor Browser)
    #[serde(default)]
    use_tor: bool,
    /// a SOCKS5 proxy to use instead of detecting Tor, e.g. 127.0.0.1:9050
    #[serde(default)]
    proxy: Option<String>,
    /// root key id → highest trust update sequence applied from it
    #[serde(default)]
    trust_updates: BTreeMap<String, u64>,
}

#[derive(Deserialize)]
struct InstallRecord {
    manifest: Manifest,
    trusted_signers: Vec<String>,
}

/// An unsigned `.sheaf` file, or a pack with no signature, that the user
/// chose. Its description comes from the file itself and proves nothing.
#[derive(Debug, Clone)]
pub struct PersonalFile {
    pub path: PathBuf,
    pub resource_id: String,
    pub title: String,
    pub version: String,
    pub license: String,
    pub bytes: u64,
    pub state: PersonalState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PersonalState {
    New,
    /// Replaces another unverified copy of the same resource.
    Replaces,
    /// A verified copy is installed; an unsigned file never replaces it.
    VerifiedInstalled,
}

/// A publisher's public key, offered to the user or already trusted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyInfo {
    /// Chosen by whoever made the key; proves nothing.
    pub name: String,
    pub id: String,
    /// To compare with the publisher over another channel.
    pub fingerprint: String,
    pub line: String,
    pub trusted: bool,
    /// A different key or root with this name is already trusted.
    pub same_name: bool,
}

pub struct Store {
    pub data_dir: PathBuf,
}

impl Store {
    pub fn new(data_dir: impl Into<PathBuf>) -> Store {
        Store { data_dir: data_dir.into() }
    }

    /// The store whose library folder is `library_dir`.
    pub fn for_library(library_dir: &Path) -> Store {
        Store::new(library_dir.parent().unwrap_or(Path::new(".")))
    }

    pub fn library_dir(&self) -> PathBuf {
        self.data_dir.join("library")
    }
    pub fn inbox_dir(&self) -> PathBuf {
        self.data_dir.join("inbox")
    }
    pub fn trust_path(&self) -> PathBuf {
        self.data_dir.join(TRUST_FILE)
    }
    /// The user's notes ([`crate::notes`]).
    pub fn notes_path(&self) -> PathBuf {
        self.data_dir.join(crate::notes::FILE_NAME)
    }
    /// Where the reader is ([`crate::reading`]).
    pub fn reading_path(&self) -> PathBuf {
        self.data_dir.join(crate::reading::FILE_NAME)
    }
    /// Device sync: this device's key and its group (`barley-sync`; holds
    /// secrets, never backed up or synced).
    pub fn sync_path(&self) -> PathBuf {
        self.data_dir.join("sync.json")
    }
    /// Chapters read and reading plans ([`crate::plans`]).
    pub fn progress_path(&self) -> PathBuf {
        self.data_dir.join(crate::plans::FILE_NAME)
    }
    /// The reader's settings ([`crate::settings`]).
    pub fn settings_path(&self) -> PathBuf {
        self.data_dir.join(crate::settings::FILE_NAME)
    }

    /// Create the library and inbox folders if missing.
    pub fn ensure_dirs(&self) -> Result<()> {
        std::fs::create_dir_all(self.library_dir())?;
        std::fs::create_dir_all(self.inbox_dir())?;
        Ok(())
    }

    /// The trust store; empty if the user has none yet. A malformed file
    /// is an error, never silently ignored.
    pub fn trust(&self) -> Result<TrustStore> {
        match std::fs::read_to_string(self.trust_path()) {
            Ok(t) => TrustStore::parse(&t).map_err(err),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(TrustStore::default()),
            Err(e) => Err(e.into()),
        }
    }

    fn state(&self) -> State {
        std::fs::read(self.data_dir.join(STATE_FILE)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    fn save_state(&self, s: &State) -> Result<()> {
        let tmp = self.data_dir.join(format!("{STATE_FILE}.tmp"));
        std::fs::write(&tmp, serde_json::to_vec_pretty(s).map_err(|e| Error::NotFound(e.to_string()))?)?;
        std::fs::rename(tmp, self.data_dir.join(STATE_FILE))?;
        Ok(())
    }

    /// Everything installed, verified or added by the user.
    pub fn installed(&self) -> Result<Vec<InstalledResource>> {
        let mut out = Vec::new();
        let dir = self.library_dir();
        if !dir.is_dir() {
            return Ok(out);
        }
        let mut files: Vec<PathBuf> =
            std::fs::read_dir(&dir)?.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().is_some_and(|x| x == "sheaf")).collect();
        files.sort();
        for file in files {
            let bytes = std::fs::metadata(&file)?.len();
            let rec: Option<InstallRecord> = std::fs::read(sidecar(&file)).ok().and_then(|b| serde_json::from_slice(&b).ok());
            let r = match &rec {
                Some(rec) => InstalledResource {
                    id: rec.manifest.resource_id.clone(),
                    title: rec.manifest.resource_title.clone(),
                    version: rec.manifest.resource_version.clone(),
                    license: rec.manifest.license_spdx.clone(),
                    sequence: Some(rec.manifest.sequence),
                    signers: rec.trusted_signers.clone(),
                    file: file.clone(),
                    bytes,
                },
                None => match sheaf_core::Resource::open(&file) {
                    Ok(res) => InstalledResource {
                        id: res.meta("resource.id")?.unwrap_or_default(),
                        title: res.meta("resource.title")?.unwrap_or_default(),
                        version: res.meta("resource.version")?.unwrap_or_default(),
                        license: res.meta("license.spdx")?.unwrap_or_default(),
                        sequence: None,
                        signers: vec![],
                        file: file.clone(),
                        bytes,
                    },
                    // unreadable files are reported by Library::open_dir
                    Err(_) => continue,
                },
            };
            out.push(r);
        }
        Ok(out)
    }

    /// Folders worth scanning: the inbox, removable media mounted for this
    /// user (`/media/$USER/*`, `/run/media/$USER/*`) and `extra`, plus their
    /// subfolders up to two levels down that hold a repository or packs.
    pub fn find_sources(&self, extra: &[PathBuf]) -> Vec<PathBuf> {
        let mut roots: Vec<PathBuf> = vec![self.inbox_dir()];
        if let Some(user) = std::env::var_os("USER") {
            for base in ["/media", "/run/media"] {
                if let Ok(rd) = std::fs::read_dir(Path::new(base).join(&user)) {
                    roots.extend(rd.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.is_dir()));
                }
            }
        }
        roots.extend(extra.iter().cloned());
        let mut out = Vec::new();
        for r in roots {
            if r.is_file() {
                if !has_ext(&r, "sheaf") && !has_ext(&r, "pub") && !unsigned_pack(&r) {
                    out.push(r);
                }
            } else {
                // .sheaf files, unsigned packs and .pub files are handled by
                // `personal_files` and `key_files`
                // a repository may sit two levels down, e.g. <stick>/<folder>/<repository>
                collect_sources(&r, 2, &mut out);
            }
        }
        out.dedup();
        out
    }

    fn offer_state(&self, installed: &[InstalledResource], id: &str, sequence: u64) -> OfferState {
        match installed.iter().find(|r| r.id == id) {
            None => OfferState::New,
            Some(r) => match r.sequence {
                None => OfferState::ReplacesUnverified,
                Some(s) if sequence > s => OfferState::Update { installed_version: r.version.clone() },
                Some(_) => OfferState::Installed,
            },
        }
    }

    /// Read what a source offers. Signatures are checked here; content is
    /// checked again in full at install.
    pub fn scan(&self, path: &Path) -> Result<Source> {
        self.scan_inner(path, None)
    }

    fn scan_inner(&self, path: &Path, remote: Option<&str>) -> Result<Source> {
        let trust = self.trust()?;
        let installed = self.installed()?;
        if path.is_dir() && path.join(INDEX_FILE).is_file() {
            let v = repo::read_index(path, &trust, 0).map_err(err)?;
            // refuse an index older than one already seen from this repository
            let mut state = self.state();
            let seen = state.repos.get(&v.index.repo_name).copied().unwrap_or(0);
            if v.index.sequence < seen {
                return Err(Error::NotFound(format!(
                    "{} offers catalogue {} but catalogue {} was seen before: an old copy is being served (a correction may be hidden); refusing",
                    v.index.repo_name, v.index.sequence, seen
                )));
            }
            state.repos.insert(v.index.repo_name.clone(), v.index.sequence);
            self.save_state(&state)?;
            // the newest entry per resource
            let mut newest: BTreeMap<&str, &repo::IndexEntry> = BTreeMap::new();
            for e in &v.index.packs {
                if newest.get(e.resource_id.as_str()).is_none_or(|n| e.sequence > n.sequence) {
                    newest.insert(&e.resource_id, e);
                }
            }
            let mut offers = Vec::new();
            let mut problems = Vec::new();
            for e in newest.values() {
                // a remote repository's packs are downloaded only on install
                if let Some(base) = remote
                    && !path.join(&e.file).exists()
                {
                    // the catalogue lists the pack's signers and carries their
                    // certificates; the pack itself is verified for real at install
                    let (trusted_signers, unknown_signers) = match v.pack_signers(e, &trust) {
                        Ok(s) => s,
                        Err(x) => {
                            problems.push(format!("{}: {x}", e.resource_title));
                            continue;
                        }
                    };
                    offers.push(Offer {
                        resource_id: e.resource_id.clone(),
                        title: e.resource_title.clone(),
                        version: e.resource_version.clone(),
                        license: e.license_spdx.clone(),
                        sequence: e.sequence,
                        bytes: e.pack_bytes,
                        state: self.offer_state(&installed, &e.resource_id, e.sequence),
                        trusted_signers,
                        unknown_signers,
                        profile: e.resource_profile.clone(),
                        source: SourceRef::Remote {
                            dir: path.to_path_buf(),
                            name: v.index.repo_name.clone(),
                            url: sheaf_fetch::join(base, &e.file).map_err(|x| Error::NotFound(x.to_string()))?,
                            file: e.file.clone(),
                            expect: sheaf_fetch::Expect { bytes: e.pack_bytes, sha256: e.pack_sha256.clone() },
                        },
                    });
                    continue;
                }
                if let Err(x) = check_entry_file(path, e) {
                    problems.push(format!("{}: {x}", e.resource_title));
                    continue;
                }
                match inspect(&path.join(&e.file), &trust) {
                    Ok(vf) if vf.manifest.resource_id == e.resource_id && vf.manifest.content_sha256 == e.content_sha256 => offers.push(Offer {
                        resource_id: e.resource_id.clone(),
                        title: e.resource_title.clone(),
                        version: e.resource_version.clone(),
                        license: e.license_spdx.clone(),
                        sequence: e.sequence,
                        bytes: e.pack_bytes,
                        state: self.offer_state(&installed, &e.resource_id, e.sequence),
                        trusted_signers: vf.trusted_signers,
                        unknown_signers: vf.unknown_signers,
                        profile: e.resource_profile.clone(),
                        source: SourceRef::Repo(path.to_path_buf(), v.index.repo_name.clone()),
                    }),
                    Ok(_) => problems.push(format!("{}: the pack does not match the catalogue entry", e.resource_title)),
                    Err(x) => problems.push(format!("{}: {x}", e.resource_title)),
                }
            }
            return Ok(Source {
                path: path.to_path_buf(),
                remote: remote.map(str::to_string),
                kind: SourceKind::Repository { name: v.index.repo_name.clone(), sequence: v.index.sequence, signers: v.trusted_signers },
                offers,
                problems,
            });
        }
        let packs: Vec<PathBuf> = if path.is_file() {
            vec![path.to_path_buf()]
        } else {
            let mut v: Vec<PathBuf> = std::fs::read_dir(path)?.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| is_signed_pack(p)).collect();
            v.sort();
            v
        };
        let mut offers = Vec::new();
        let mut problems = Vec::new();
        for p in packs {
            let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            match inspect(&p, &trust) {
                Ok(vf) => offers.push(Offer {
                    state: self.offer_state(&installed, &vf.manifest.resource_id, vf.manifest.sequence),
                    resource_id: vf.manifest.resource_id.clone(),
                    title: vf.manifest.resource_title.clone(),
                    version: vf.manifest.resource_version.clone(),
                    license: vf.manifest.license_spdx.clone(),
                    sequence: vf.manifest.sequence,
                    bytes: std::fs::metadata(&p)?.len(),
                    trusted_signers: vf.trusted_signers,
                    unknown_signers: vf.unknown_signers,
                    profile: None,
                    source: SourceRef::Pack(p),
                }),
                Err(x) => problems.push(format!("{name}: {x}")),
            }
        }
        Ok(Source { path: path.to_path_buf(), remote: None, kind: SourceKind::Packs, offers, problems })
    }

    /// Install or update one offer, then build its search index. Returns
    /// the installed file.
    pub fn install(&self, offer: &Offer) -> Result<PathBuf> {
        self.install_with(offer, None)
    }

    /// Install an offer; one from a remote repository is downloaded first
    /// with `fetcher` (checked against the catalogue's size and hash as it
    /// arrives), then installed like any repository pack.
    pub fn install_with(&self, offer: &Offer, fetcher: Option<&sheaf_fetch::Fetcher>) -> Result<PathBuf> {
        if let SourceRef::Remote { dir, name, url, file, expect } = &offer.source {
            let f = fetcher.ok_or_else(|| Error::NotFound("this resource must be downloaded first: no network connection was given".into()))?;
            let dest = dir.join(file);
            if let Some(parent) = dest.parent() {
                std::fs::create_dir_all(parent)?;
            }
            f.fetch_to_file(url, &dest, sheaf_pack::MAX_PAYLOAD + 64 * 1024 * 1024, Some(expect)).map_err(|e| Error::NotFound(format!("download failed: {e}")))?;
            let mut local = offer.clone();
            local.source = SourceRef::Repo(dir.clone(), name.clone());
            return self.install_with(&local, None);
        }
        self.ensure_dirs()?;
        let trust = self.trust()?;
        let installed = self.installed()?;
        let existing = installed.iter().find(|r| r.id == offer.resource_id);
        let out = self.library_dir().join(format!("{}.sheaf", safe_file_name(&offer.resource_id)));
        // a hand-copied file has no install record; set it aside so the
        // verified copy replaces it, and put it back if installing fails
        let mut set_aside: Option<(PathBuf, PathBuf)> = None;
        if let Some(r) = existing
            && !r.verified()
        {
            let aside = r.file.with_extension("sheaf.unverified");
            std::fs::rename(&r.file, &aside)?;
            set_aside = Some((r.file.clone(), aside));
        }
        let replace = existing.is_some_and(|r| r.verified() && r.file == out);
        let opts = InstallOptions { trust: &trust, allow_unsigned: false, replace };
        let result = match &offer.source {
            SourceRef::Repo(dir, name) => {
                // the catalogue must not be older than any seen from this repository
                let seen = self.state().repos.get(name).copied().unwrap_or(0);
                repo::install_from_repo(dir, &offer.resource_id, &out, &opts, seen).map(|_| ())
            }
            SourceRef::Pack(p) => sheaf_pack::install(p, &out, &opts).map(|i| {
                debug_assert_eq!(i.verified.manifest.resource_id, offer.resource_id);
            }),
            SourceRef::Remote { .. } => unreachable!("downloaded above"),
        };
        match result {
            Ok(()) => {
                if let Some((_, aside)) = set_aside {
                    std::fs::remove_file(aside)?;
                }
            }
            Err(e) => {
                if let Some((orig, aside)) = set_aside {
                    std::fs::rename(aside, orig)?;
                }
                return Err(err(e));
            }
        }
        crate::library::ensure_search_index(&self.library_dir())?;
        Ok(out)
    }

    // ---- the user's own files ----

    /// Files with this extension the user chose: given directly, directly in
    /// a chosen folder, or received into the inbox. USB sticks are not
    /// searched for them: only what the user picked is opened.
    fn chosen(&self, extra: &[PathBuf], ext: &str) -> Vec<PathBuf> {
        fn list(dir: &Path, ext: &str, depth: u32, out: &mut Vec<PathBuf>) {
            let Ok(rd) = std::fs::read_dir(dir) else { return };
            for p in rd.filter_map(|e| e.ok().map(|e| e.path())) {
                if p.is_dir() && depth > 0 {
                    list(&p, ext, depth - 1, out);
                } else if p.is_file() && has_ext(&p, ext) {
                    out.push(p);
                }
            }
        }
        let library = self.library_dir();
        let mut out = Vec::new();
        list(&self.inbox_dir(), ext, 2, &mut out);
        for p in extra {
            if p.is_dir() {
                list(p, ext, 0, &mut out);
            } else if has_ext(p, ext) {
                out.push(p.clone());
            }
        }
        out.retain(|p| p.parent() != Some(library.as_path()));
        out.sort();
        out.dedup();
        out
    }

    /// Unsigned `.sheaf` files, and packs with no signature at all, that the
    /// user chose, or why one can't be used. A pack with signatures is
    /// offered by [`Store::scan`] instead, and verified there.
    pub fn personal_files(&self, extra: &[PathBuf]) -> Vec<(PathBuf, Result<PersonalFile>)> {
        let mut files = self.chosen(extra, "sheaf");
        files.extend(self.chosen(extra, "sheafpack").into_iter().filter(|p| unsigned_pack(p)));
        files.into_iter().map(|p| { let r = self.personal_file(&p); (p, r) }).collect()
    }

    fn personal_file(&self, path: &Path) -> Result<PersonalFile> {
        let meta = sheaf_pack::unsigned::read_meta(path).map_err(err)?;
        let get = |k: &str| plain(meta.get(k).map_or("", String::as_str), 200);
        let resource_id = meta.get("resource.id").cloned().unwrap_or_default();
        if resource_id.is_empty() || resource_id.len() > 200 || safe_file_name(&resource_id) != resource_id {
            return Err(Error::NotFound(format!("the file's resource id {:?} is not usable", plain(&resource_id, 60))));
        }
        let state = match self.installed()?.iter().find(|r| r.id.eq_ignore_ascii_case(&resource_id)) {
            None => PersonalState::New,
            Some(r) if r.verified() => PersonalState::VerifiedInstalled,
            Some(_) => PersonalState::Replaces,
        };
        let title = get("resource.title");
        Ok(PersonalFile {
            path: path.to_path_buf(),
            title: if title.is_empty() { resource_id.clone() } else { title },
            resource_id,
            version: get("resource.version"),
            license: get("license.spdx"),
            bytes: std::fs::metadata(path)?.len(),
            state,
        })
    }

    /// Add an unsigned file the user confirmed. Its content is rebuilt from
    /// the reference schema and validated; no SQL in it is executed. It has
    /// no install record, so it is never shown as verified.
    pub fn add_personal(&self, f: &PersonalFile) -> Result<PathBuf> {
        self.ensure_dirs()?;
        let dir = self.library_dir();
        let tmp = dir.join(format!("personal-{}.new", f.resource_id));
        if tmp.exists() {
            std::fs::remove_file(&tmp)?;
        }
        sheaf_pack::unsigned::install_unsigned(&f.path, &tmp).map_err(err)?;
        let result = self.place_personal(f, &tmp);
        if result.is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
        result
    }

    fn place_personal(&self, f: &PersonalFile, tmp: &Path) -> Result<PathBuf> {
        // the file may have changed since it was listed: check the copy itself
        let now = self.personal_file(tmp)?;
        if now.resource_id != f.resource_id {
            return Err(Error::NotFound("the file changed after it was shown; look at it again".into()));
        }
        if now.state == PersonalState::VerifiedInstalled {
            return Err(Error::NotFound(format!("a verified copy of {} is installed; remove it first if you want your own file instead", f.resource_id)));
        }
        let out = self.library_dir().join(format!("personal-{}.sheaf", f.resource_id));
        // a leftover install record must never make this file look verified
        let record = sidecar(&out);
        if record.exists() {
            std::fs::remove_file(&record)?;
        }
        let old: Vec<PathBuf> =
            self.installed()?.into_iter().filter(|r| !r.verified() && r.id.eq_ignore_ascii_case(&f.resource_id) && r.file != out).map(|r| r.file).collect();
        std::fs::rename(tmp, &out)?;
        for o in old {
            std::fs::remove_file(o)?;
        }
        crate::library::ensure_search_index(&self.library_dir())?;
        Ok(out)
    }

    // ---- publisher keys ----

    /// Read a publisher's public key from text (a `.pub` file or a pasted line).
    pub fn read_key(&self, text: &str) -> Result<KeyInfo> {
        let bad = |m: &str| Err(Error::NotFound(m.to_string()));
        let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
        if lines.iter().any(|l| l.contains("sheaf-secret-key")) {
            return bad("this is a SECRET key. Nothing was added. Never share it or put it on this device; ask for the .pub file instead");
        }
        if lines.iter().any(|l| l.starts_with("sheaf-root")) {
            return bad("this is a root key, which can vouch for any number of publishers. Barley adds only single publisher keys here");
        }
        let [line] = lines[..] else { return bad("expected one line starting with sheaf-key") };
        if !line.starts_with("sheaf-key ") {
            return bad("expected a line starting with sheaf-key");
        }
        let one = TrustStore::parse(line).map_err(err)?;
        let Some(k) = one.trusted_keys().next() else { return bad("no key found") };
        if k.key.is_weak() {
            return bad("this key is not safe to use");
        }
        let trust = self.trust()?;
        if let Some(why) = trust.revocation_reason(&k.id()) {
            return Err(Error::NotFound(format!("this key was revoked: {}", plain(why, 200))));
        }
        let name = plain(&k.name, 80);
        let name = if name.is_empty() { "Unnamed publisher".to_string() } else { name };
        let k = sheaf_pack::PublicKey { name: name.clone(), key: k.key };
        let mut info = key_info(&k);
        info.trusted = trust.trusted_keys().any(|t| t.key == k.key);
        info.same_name = trust.trusted_keys().chain(trust.roots()).any(|t| t.key != k.key && t.name.trim().eq_ignore_ascii_case(&name));
        Ok(info)
    }

    /// Public keys in `.pub` files the user chose or received.
    pub fn key_files(&self, extra: &[PathBuf]) -> Vec<(PathBuf, Result<KeyInfo>)> {
        self.chosen(extra, "pub")
            .into_iter()
            .map(|p| {
                let r = match std::fs::metadata(&p) {
                    Ok(m) if m.len() > 16 * 1024 => Err(Error::NotFound("too large to be a key".into())),
                    Err(e) => Err(e.into()),
                    Ok(_) => std::fs::read_to_string(&p).map_err(Into::into).and_then(|t| self.read_key(&t)),
                };
                (p, r)
            })
            .collect()
    }

    /// Trust a publisher key the user confirmed.
    pub fn add_key(&self, key: &KeyInfo) -> Result<()> {
        let k = self.read_key(&key.line)?;
        if k.trusted {
            return Ok(());
        }
        let mut text = self.trust_text()?;
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(&k.line);
        text.push('\n');
        self.write_trust(&text)
    }

    /// Publisher keys trusted directly (not through a root).
    pub fn keys(&self) -> Result<Vec<KeyInfo>> {
        Ok(self.trust()?.trusted_keys().map(|k| KeyInfo { trusted: true, ..key_info(k) }).collect())
    }

    /// Stop trusting a directly trusted key. Installed resources stay.
    pub fn remove_key(&self, key: &KeyInfo) -> Result<()> {
        let text = self.trust_text()?;
        let mut kept = String::new();
        for l in text.lines() {
            let this = l.trim().starts_with("sheaf-key ") && TrustStore::parse(l).is_ok_and(|t| t.trusted_keys().any(|k| k.fingerprint() == key.fingerprint));
            if !this {
                kept.push_str(l);
                kept.push('\n');
            }
        }
        self.write_trust(&kept)
    }

    fn trust_text(&self) -> Result<String> {
        match std::fs::read_to_string(self.trust_path()) {
            Ok(t) => Ok(t),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
            Err(e) => Err(e.into()),
        }
    }

    fn write_trust(&self, text: &str) -> Result<()> {
        TrustStore::parse(text).map_err(err)?;
        std::fs::create_dir_all(&self.data_dir)?;
        let tmp = self.data_dir.join("trust.keys.new");
        std::fs::write(&tmp, text)?;
        std::fs::rename(&tmp, self.trust_path())?;
        Ok(())
    }

    // ---- trust updates ----

    /// Verify and apply a signed trust update (SPEC §9.2): it must be signed
    /// by a root this device trusts and be newer than any applied from that
    /// root. Its lines are added to `trust.keys`. Returns a description, or
    /// `None` if it was already applied.
    pub fn apply_trust_update(&self, file: &Path) -> Result<Option<String>> {
        let path = self.trust_path();
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        let trust = TrustStore::parse(&text).map_err(err)?;
        let v = sheaf_pack::trust_update::read(file, &trust).map_err(err)?;
        let mut state = self.state();
        let seq = v.update.sequence;
        if v.signers.iter().any(|(id, _)| state.trust_updates.get(id).is_some_and(|&s| seq <= s)) {
            return Ok(None);
        }
        let new = sheaf_pack::trust_update::apply(&text, &v);
        if new != text {
            std::fs::create_dir_all(&self.data_dir)?;
            let tmp = self.data_dir.join("trust.keys.new");
            std::fs::write(&tmp, &new)?;
            std::fs::rename(&tmp, &path)?;
        }
        for (id, _) in &v.signers {
            state.trust_updates.insert(id.clone(), seq);
        }
        self.save_state(&state)?;
        let who = v.signers.iter().map(|(_, n)| n.as_str()).collect::<Vec<_>>().join(", ");
        Ok(Some(format!("Trust update {seq} from {who} applied: {}", v.update.note)))
    }

    /// Apply every trust update found in these folders (and the inbox and
    /// downloaded repositories). Errors are reported, not hidden.
    /// A trust update published with a repository (its own copy here, or a
    /// copy on a USB stick) that no root this device trusts has signed: it
    /// is for devices that trust other roots (a project's old test root, say)
    /// and changes nothing here, so it isn't reported. One the user brought
    /// by itself still is.
    fn not_for_this_device(&self, file: &Path) -> bool {
        let in_repository = file.parent().is_some_and(|d| d.join(INDEX_FILE).is_file());
        let trust = TrustStore::parse(&std::fs::read_to_string(self.trust_path()).unwrap_or_default());
        in_repository && trust.is_ok_and(|t| matches!(sheaf_pack::trust_update::read(file, &t), Err(sheaf_pack::Error::Untrusted(_))))
    }

    pub fn apply_trust_updates_in(&self, dirs: &[PathBuf]) -> Vec<std::result::Result<String, String>> {
        let mut out = Vec::new();
        let mut files: Vec<PathBuf> = dirs.iter().map(|d| if d.is_dir() { d.join(sheaf_pack::trust_update::FILE_NAME) } else { d.clone() }).collect();
        files.push(self.inbox_dir().join(sheaf_pack::trust_update::FILE_NAME));
        for u in self.remotes() {
            files.push(self.remote_dir(&u).join(sheaf_pack::trust_update::FILE_NAME));
        }
        files.sort();
        files.dedup();
        for f in files.into_iter().filter(|f| f.is_file() && f.file_name().is_some_and(|n| n == sheaf_pack::trust_update::FILE_NAME)) {
            match self.apply_trust_update(&f) {
                Ok(Some(msg)) => out.push(Ok(msg)),
                Ok(None) => {}
                Err(_) if self.not_for_this_device(&f) => {}
                Err(e) => out.push(Err(format!("{}: {e}", f.display()))),
            }
        }
        out
    }

    /// First run: start with the default trust store and repositories
    /// ([`defaults`]). Only on a device with no trust file and no repository
    /// state yet, so it never changes what a user has set up or removed.
    /// Returns whether anything was written.
    pub fn ensure_defaults(&self) -> Result<bool> {
        self.ensure_defaults_with(&defaults::trust(), defaults::REPOSITORIES)
    }

    /// [`Store::ensure_defaults`] with given defaults. With no trust lines it
    /// does nothing: a repository nobody vouches for would only show
    /// untrusted packs.
    pub fn ensure_defaults_with(&self, trust: &[&str], repositories: &[&str]) -> Result<bool> {
        if trust.is_empty() || self.trust_path().exists() || self.data_dir.join(STATE_FILE).exists() {
            return Ok(false);
        }
        let text = trust.join("\n") + "\n";
        TrustStore::parse(&text).map_err(err)?;
        std::fs::create_dir_all(&self.data_dir)?;
        std::fs::write(self.trust_path(), text)?;
        for r in repositories {
            self.add_remote(r)?;
        }
        Ok(true)
    }

    // ---- remote repositories ----

    /// Addresses of remote repositories the user added.
    pub fn remotes(&self) -> Vec<String> {
        self.state().remotes
    }

    /// Add a repository address (`https://…`, or `http://….onion`).
    pub fn add_remote(&self, url: &str) -> Result<String> {
        let url = url.trim().trim_end_matches('/').to_string();
        // validates the address (and its index path) without touching the network
        sheaf_fetch::join(&url, INDEX_FILE).map_err(|e| Error::NotFound(e.to_string()))?;
        if !(url.starts_with("https://") || url.starts_with("http://")) {
            return Err(Error::NotFound(format!("{url}: use an https:// or http://….onion address")));
        }
        let mut s = self.state();
        if !s.remotes.contains(&url) {
            s.remotes.push(url.clone());
            self.save_state(&s)?;
        }
        Ok(url)
    }

    /// Forget a repository address and its downloaded catalogue and packs.
    pub fn remove_remote(&self, url: &str) -> Result<()> {
        let mut s = self.state();
        s.remotes.retain(|u| u != url);
        self.save_state(&s)?;
        let dir = self.remote_dir(url);
        if dir.starts_with(self.data_dir.join("remote")) && dir.is_dir() {
            std::fs::remove_dir_all(dir)?;
        }
        Ok(())
    }

    pub fn use_tor(&self) -> bool {
        self.state().use_tor
    }

    pub fn set_use_tor(&self, on: bool) -> Result<()> {
        let mut s = self.state();
        s.use_tor = on;
        self.save_state(&s)
    }

    /// A SOCKS5 proxy the user set (used instead of detecting Tor).
    pub fn proxy(&self) -> Option<String> {
        self.state().proxy
    }

    /// Set or clear the proxy address (`127.0.0.1:9050`).
    pub fn set_proxy(&self, addr: Option<&str>) -> Result<()> {
        let addr = addr.map(str::trim).filter(|a| !a.is_empty());
        if let Some(a) = addr {
            a.parse::<std::net::SocketAddr>().map_err(|_| Error::NotFound(format!("{a}: expected an address like 127.0.0.1:9050")))?;
        }
        let mut s = self.state();
        s.proxy = addr.map(str::to_string);
        self.save_state(&s)
    }

    /// The fetch options the user chose: direct, or through Tor (their
    /// proxy, or a Tor found running on this device). A loud error if Tor
    /// was chosen but isn't running, never a silent direct connection.
    pub fn fetch_options(&self) -> Result<sheaf_fetch::Options> {
        let s = self.state();
        let proxy = if !s.use_tor {
            None
        } else if let Some(p) = &s.proxy {
            Some(p.parse().map_err(|_| Error::NotFound(format!("bad proxy address {p}")))?)
        } else {
            Some(sheaf_fetch::detect_tor().ok_or_else(|| {
                Error::NotFound(
                    "Tor is on, but no Tor is running on this device. Start Orbot (Android) or Tor Browser / the tor service (computer), or turn Tor off. With Orbot in VPN mode, turn Tor off here: Orbot already covers Barley.".into(),
                )
            })?)
        };
        Ok(sheaf_fetch::Options { proxy, ..Default::default() })
    }

    /// The local mirror folder of a remote repository.
    fn remote_dir(&self, url: &str) -> PathBuf {
        self.data_dir.join("remote").join(&sha256_hex(url.as_bytes())[..16])
    }

    /// What a remote repository offers, from its last downloaded catalogue
    /// (works offline). `None` if it has never been fetched.
    pub fn remote_source(&self, url: &str) -> Option<Result<Source>> {
        let dir = self.remote_dir(url);
        dir.join(INDEX_FILE).is_file().then(|| self.scan_inner(&dir, Some(url)))
    }

    /// Download a remote repository's catalogue, verify it (signature,
    /// trusted signer, no rollback) and only then replace the local copy.
    pub fn refresh_remote(&self, url: &str, fetcher: &sheaf_fetch::Fetcher) -> Result<Source> {
        let dir = self.remote_dir(url);
        let incoming = dir.join(".incoming");
        std::fs::create_dir_all(&incoming)?;
        let index_url = sheaf_fetch::join(url, INDEX_FILE).map_err(|e| Error::NotFound(e.to_string()))?;
        fetcher.fetch_to_file(&index_url, &incoming.join(INDEX_FILE), 4 * 1024 * 1024, None).map_err(|e| Error::NotFound(format!("{url}: {e}")))?;
        // the same checks as a USB copy, including the rollback memory
        if let Err(e) = self.scan_inner(&incoming, Some(url)) {
            // a new key may be vouched for by a trust update published with
            // the catalogue (a root signs it, so the device's own roots
            // decide); applied only if it is new, then checked again
            let tu = incoming.join(sheaf_pack::trust_update::FILE_NAME);
            let applied = sheaf_fetch::join(url, sheaf_pack::trust_update::FILE_NAME).is_ok_and(|u| fetcher.fetch_to_file(&u, &tu, 1024 * 1024, None).is_ok())
                && matches!(self.apply_trust_update(&tu), Ok(Some(_)));
            let _ = std::fs::remove_file(&tu);
            if !applied {
                return Err(Error::NotFound(format!("{url}: {e}")));
            }
            self.scan_inner(&incoming, Some(url)).map_err(|e| Error::NotFound(format!("{url}: {e}")))?;
        }
        std::fs::rename(incoming.join(INDEX_FILE), dir.join(INDEX_FILE))?;
        let _ = std::fs::remove_dir(&incoming);
        // an optional signed trust update published with the repository
        if let Ok(tu) = sheaf_fetch::join(url, sheaf_pack::trust_update::FILE_NAME)
            && fetcher.fetch_to_file(&tu, &dir.join(sheaf_pack::trust_update::FILE_NAME), 1024 * 1024, None).is_ok()
        {
            // applied by apply_trust_updates_in, with the others
        }
        std::fs::write(dir.join("address.txt"), url)?;
        self.scan_inner(&dir, Some(url))
    }

    /// Bytes held in the inbox (copies of received files and folders).
    pub fn inbox_bytes(&self) -> u64 {
        fn size(p: &Path) -> u64 {
            match std::fs::symlink_metadata(p) {
                Ok(m) if m.is_dir() => std::fs::read_dir(p).map(|rd| rd.filter_map(|e| e.ok()).map(|e| size(&e.path())).sum()).unwrap_or(0),
                Ok(m) => m.len(),
                Err(_) => 0,
            }
        }
        size(&self.inbox_dir())
    }

    /// Delete everything in the inbox: Barley's own copies of received
    /// files. Installed resources are not affected.
    pub fn clear_inbox(&self) -> Result<()> {
        let inbox = self.inbox_dir();
        let Ok(rd) = std::fs::read_dir(&inbox) else { return Ok(()) };
        for e in rd {
            let p = e?.path();
            // only direct children of the inbox, never following links
            if p.parent() != Some(inbox.as_path()) {
                continue;
            }
            if std::fs::symlink_metadata(&p)?.is_dir() {
                std::fs::remove_dir_all(&p)?;
            } else {
                std::fs::remove_file(&p)?;
            }
        }
        Ok(())
    }

    /// Remove an installed resource and its install record.
    pub fn remove(&self, r: &InstalledResource) -> Result<()> {
        if r.file.parent() != Some(self.library_dir().as_path()) {
            return Err(Error::NotFound(format!("{} is not in the library folder", r.file.display())));
        }
        std::fs::remove_file(&r.file)?;
        let _ = std::fs::remove_file(sidecar(&r.file));
        Ok(())
    }
}

fn sha256_hex(b: &[u8]) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect()
}

/// Check a pack for listing: signatures, and that the payload matches the
/// signed manifest (so an altered file is never shown as good). A failed
/// signature by a trusted key is an error; a pack with no trusted signer is
/// returned, and the UI shows it as untrusted. Installing re-checks
/// everything and rebuilds the content.
fn inspect(p: &Path, trust: &TrustStore) -> sheaf_pack::Result<sheaf_pack::Verified> {
    let env = sheaf_pack::read_envelope(p)?;
    let v = sheaf_pack::check_signatures(&env, trust)?;
    if sha256_hex(&env.payload) != env.manifest.payload_sha256 {
        return Err(sheaf_pack::Error::PayloadMismatch);
    }
    Ok(v)
}

/// A repository entry's file must be exactly the one the signed catalogue lists.
fn check_entry_file(repo: &Path, e: &repo::IndexEntry) -> std::result::Result<(), String> {
    let bytes = std::fs::read(repo.join(&e.file)).map_err(|x| x.to_string())?;
    if bytes.len() as u64 != e.pack_bytes || sha256_hex(&bytes) != e.pack_sha256 {
        return Err("the file differs from the signed catalogue: it was altered or swapped".into());
    }
    Ok(())
}

fn has_ext(p: &Path, ext: &str) -> bool {
    p.extension().is_some_and(|x| x.eq_ignore_ascii_case(ext))
}

fn key_info(k: &sheaf_pack::PublicKey) -> KeyInfo {
    KeyInfo { name: k.name.clone(), id: sheaf_pack::key_id_hex(&k.id()), fingerprint: k.fingerprint(), line: k.to_line(), trusted: false, same_name: false }
}

/// Text from an unproven source, for display: one line, no control or
/// direction-changing characters, limited length.
fn plain(s: &str, max: usize) -> String {
    let s: String = s
        .chars()
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .filter(|c| !c.is_control() && !matches!(*c, '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2069}' | '\u{FEFF}'))
        .take(max)
        .collect();
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn sidecar(file: &Path) -> PathBuf {
    let mut s = file.as_os_str().to_owned();
    s.push(".manifest.json");
    PathBuf::from(s)
}

/// Folders under `dir` (itself included) holding a repository or packs,
/// down to `depth` levels. A repository's own `packs/` folder is not listed
/// separately.
fn collect_sources(dir: &Path, depth: u32, out: &mut Vec<PathBuf>) {
    if has_content(dir) && !out.contains(&dir.to_path_buf()) {
        out.push(dir.to_path_buf());
    }
    if depth == 0 || dir.join(INDEX_FILE).is_file() {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut subs: Vec<PathBuf> = rd.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.is_dir()).collect();
    subs.sort();
    for s in subs {
        collect_sources(&s, depth - 1, out);
    }
}

/// A folder holds a repository, a trust update or at least one signed pack.
fn has_content(p: &Path) -> bool {
    p.join(INDEX_FILE).is_file()
        || p.join(sheaf_pack::trust_update::FILE_NAME).is_file()
        || std::fs::read_dir(p).is_ok_and(|rd| rd.filter_map(|e| e.ok()).any(|e| is_signed_pack(&e.path())))
}

/// A `.sheafpack` with no signature at all: the user's own file
/// ([`Store::personal_files`]), never offered as a pack.
fn unsigned_pack(p: &Path) -> bool {
    has_ext(p, "sheafpack") && sheaf_pack::signature_count(p).is_ok_and(|n| n == 0)
}

/// A `.sheafpack` that isn't [`unsigned_pack`]. A damaged one counts, so
/// that scanning reports what is wrong with it.
fn is_signed_pack(p: &Path) -> bool {
    has_ext(p, "sheafpack") && !unsigned_pack(p)
}

/// Resource ids are reverse-DNS; keep only safe characters for a file name.
fn safe_file_name(id: &str) -> String {
    id.chars().map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' { c } else { '_' }).collect::<String>().trim_start_matches('.').to_string()
}
