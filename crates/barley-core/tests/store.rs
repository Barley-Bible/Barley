//! Installing from packs and repositories into a Barley library.

use std::path::{Path, PathBuf};

use barley_core::{Library, OfferState, SourceKind, Store};
use sheaf_core::{LayerDef, LayerKind, Writer};
use sheaf_pack::{SecretKey, repo};
use sheaf_refs::parse_verse;

fn dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("barley-store-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn sample(path: &Path, id: &str, version: &str, text: &str) {
    let mut w = Writer::create(path).unwrap();
    for (k, v) in [
        ("resource.id", id),
        ("resource.version", version),
        ("resource.title", id),
        ("resource.profile", "bible"),
        ("resource.language", "en"),
        ("resource.versification", "bible.kjv"),
        ("license.spdx", "CC0-1.0"),
        ("license.permitted_uses", "display"),
        ("provenance.source", "test"),
        ("provenance.converter", "test"),
    ] {
        w.set_meta(k, v).unwrap();
    }
    w.add_scheme("bible.kjv", "bible", "KJV").unwrap();
    w.add_stream("main", "", "text").unwrap();
    w.add_layer(&LayerDef { id: "strongs", kind: LayerKind::TokenCol, search: true, value_scheme: None, description: "", license: None, attribution: None }).unwrap();
    let ps: Vec<i64> = text.split(' ').map(|t| w.push_token("main", t, " ").unwrap()).collect();
    w.add_verse("bible.kjv", &parse_verse("Gen 1:1").unwrap(), ps[0], *ps.last().unwrap()).unwrap();
    w.finish().unwrap();
}

struct Fx {
    d: PathBuf,
    store: Store,
    publisher: SecretKey,
    repo_key: SecretKey,
}

impl Fx {
    fn new(tag: &str) -> Fx {
        let d = dir(tag);
        let store = Store::new(d.join("data"));
        store.ensure_dirs().unwrap();
        Fx { d, store, publisher: SecretKey::generate("Test Publisher").unwrap(), repo_key: SecretKey::generate("Test Repository").unwrap() }
    }

    fn trust_all(&self) {
        std::fs::write(self.store.trust_path(), format!("{}\n{}\n", self.publisher.public().to_line(), self.repo_key.public().to_line())).unwrap();
    }

    fn pack(&self, id: &str, version: &str, seq: u64, text: &str, key: &SecretKey) -> PathBuf {
        let s = self.d.join(format!("{id}-{seq}.sheaf"));
        sample(&s, id, version, text);
        let p = self.d.join(format!("{id}-{seq}.sheafpack"));
        sheaf_pack::pack(&s, &p, 3, seq, &[key]).unwrap();
        p
    }

    /// A repository folder, e.g. on a USB stick.
    fn repo(&self, name: &str, seq: u64, packs: &[PathBuf]) -> PathBuf {
        let site = self.d.join(format!("usb-{name}-{seq}"));
        repo::build(packs, &site, name, seq, &[&self.repo_key]).unwrap();
        site
    }
}

#[test]
fn nothing_installs_without_a_trusted_key() {
    let fx = Fx::new("untrusted");
    let site = fx.repo("Library", 1, &[fx.pack("test.a", "1", 1, "In the beginning", &fx.publisher)]);
    // no trust.keys at all: the repository can't vouch for itself
    assert!(fx.store.scan(&site).is_err());
    // the repository key alone: listed, but the pack's publisher is unknown
    std::fs::write(fx.store.trust_path(), fx.repo_key.public().to_line()).unwrap();
    let src = fx.store.scan(&site).unwrap();
    assert!(!src.offers[0].trusted() && !src.offers[0].can_install());
    assert_eq!(src.offers[0].unknown_signers.len(), 1, "the unknown key id is shown so a user can check it");
    assert!(fx.store.install(&src.offers[0]).is_err());
    assert!(fx.store.installed().unwrap().is_empty());
}

#[test]
fn install_update_and_replace_a_hand_copied_file() {
    let fx = Fx::new("install");
    fx.trust_all();
    let site = fx.repo("Library", 5, &[fx.pack("test.a", "1", 1, "In the beginning", &fx.publisher), fx.pack("test.b", "1", 1, "For God so loved", &fx.publisher)]);
    let src = fx.store.scan(&site).unwrap();
    assert!(matches!(&src.kind, SourceKind::Repository { name, sequence: 5, signers } if name == "Library" && signers == &["Test Repository".to_string()]));
    assert_eq!(src.offers.len(), 2);
    assert!(src.offers.iter().all(|o| o.state == OfferState::New && o.can_install()));
    fx.store.install(&src.offers[0]).unwrap();

    let inst = fx.store.installed().unwrap();
    assert_eq!(inst.len(), 1);
    assert!(inst[0].verified());
    assert_eq!(inst[0].signers, ["Test Publisher"]);
    let (lib, problems) = Library::open_dir(&fx.store.library_dir()).unwrap();
    assert!(problems.is_empty());
    assert_eq!(lib.entries[0].id, "test.a");
    // the search index was built at install
    let r = lib.search(&barley_core::Query::parse("beginning").unwrap(), 10).unwrap();
    assert_eq!(r.hits.len(), 1);
    drop(lib);

    // a rescan knows it is installed
    let src = fx.store.scan(&site).unwrap();
    assert_eq!(src.offers.iter().find(|o| o.resource_id == "test.a").unwrap().state, OfferState::Installed);

    // a newer pack (a correction) in a folder of loose packs
    let inbox = fx.store.inbox_dir();
    std::fs::copy(fx.pack("test.a", "2", 2, "In the very beginning", &fx.publisher), inbox.join("a2.sheafpack")).unwrap();
    let src = fx.store.scan(&inbox).unwrap();
    assert!(matches!(src.kind, SourceKind::Packs));
    assert_eq!(src.offers[0].state, OfferState::Update { installed_version: "1".into() });
    fx.store.install(&src.offers[0]).unwrap();
    assert_eq!(fx.store.installed().unwrap()[0].version, "2");

    // a hand-copied (unverified) file is replaced by a verified one
    let copied = fx.store.library_dir().join("b.sheaf");
    sample(&copied, "test.b", "0", "copied by hand");
    let src = fx.store.scan(&site).unwrap();
    let b = src.offers.iter().find(|o| o.resource_id == "test.b").unwrap();
    assert_eq!(b.state, OfferState::ReplacesUnverified);
    fx.store.install(b).unwrap();
    assert!(!copied.exists());
    let inst = fx.store.installed().unwrap();
    assert_eq!(inst.len(), 2);
    assert!(inst.iter().all(|r| r.verified()));

    fx.store.remove(&inst[1]).unwrap();
    assert_eq!(fx.store.installed().unwrap().len(), 1);
}

#[test]
fn an_old_catalogue_is_refused_after_a_newer_one_was_seen() {
    let fx = Fx::new("rollback");
    fx.trust_all();
    let a = fx.pack("test.a", "1", 1, "In the beginning", &fx.publisher);
    let new = fx.repo("Library", 7, std::slice::from_ref(&a));
    let old = fx.repo("Library", 3, &[a]);
    fx.store.scan(&new).unwrap();
    let e = fx.store.scan(&old).unwrap_err().to_string();
    assert!(e.contains("old copy"), "{e}");
}

#[test]
fn an_altered_file_is_never_listed_as_good() {
    let fx = Fx::new("altered");
    fx.trust_all();
    let site = fx.repo("Library", 1, &[fx.pack("test.a", "1", 1, "In the beginning", &fx.publisher)]);
    let pack = std::fs::read_dir(site.join("packs")).unwrap().next().unwrap().unwrap().path();
    let mut b = std::fs::read(&pack).unwrap();
    let n = b.len() - 100;
    b[n] ^= 1;
    std::fs::write(&pack, &b).unwrap();
    let src = fx.store.scan(&site).unwrap();
    assert!(src.offers.is_empty());
    assert!(src.problems[0].contains("altered"), "{:?}", src.problems);
    // the same file loose: the payload no longer matches its signed manifest
    let loose = fx.d.join("loose");
    std::fs::create_dir_all(&loose).unwrap();
    std::fs::copy(&pack, loose.join("a.sheafpack")).unwrap();
    let src = fx.store.scan(&loose).unwrap();
    assert!(src.offers.is_empty() && src.problems.len() == 1, "{:?}", src.problems);
}

#[test]
fn a_pack_by_an_unknown_publisher_is_listed_but_refused() {
    let fx = Fx::new("stranger");
    fx.trust_all();
    let stranger = SecretKey::generate("Stranger").unwrap();
    let p = fx.pack("test.x", "1", 1, "someone else's text", &stranger);
    let src = fx.store.scan(&p).unwrap();
    assert!(!src.offers[0].can_install());
    assert!(fx.store.install(&src.offers[0]).is_err());
}

#[test]
fn sources_are_found_in_the_inbox() {
    let fx = Fx::new("find");
    fx.trust_all();
    let site = fx.repo("Library", 1, &[fx.pack("test.a", "1", 1, "In the beginning", &fx.publisher)]);
    // a repository copied into the inbox as a subfolder
    let dest = fx.store.inbox_dir().join("from-usb");
    std::fs::create_dir_all(dest.join("packs")).unwrap();
    for e in walk(&site) {
        let rel = e.strip_prefix(&site).unwrap();
        std::fs::copy(&e, dest.join(rel)).unwrap();
    }
    let found = fx.store.find_sources(&[]);
    assert_eq!(found, std::slice::from_ref(&dest), "the repository, not its packs/ folder");
    // two levels down, as when a whole USB folder is chosen on Android
    let deep = fx.store.inbox_dir().join("BibleStick/Bible library");
    std::fs::create_dir_all(deep.join("packs")).unwrap();
    for e in walk(&site) {
        std::fs::copy(&e, deep.join(e.strip_prefix(&site).unwrap())).unwrap();
    }
    assert_eq!(fx.store.find_sources(&[]), [deep.clone(), dest.clone()]);
    // clearing the inbox removes only the received copies
    fx.store.install(&fx.store.scan(&dest).unwrap().offers[0]).unwrap();
    assert!(fx.store.inbox_bytes() > 0);
    fx.store.clear_inbox().unwrap();
    assert_eq!(fx.store.inbox_bytes(), 0);
    assert!(fx.store.find_sources(&[]).is_empty());
    assert_eq!(fx.store.installed().unwrap().len(), 1, "installed resources stay");
    // a path outside the library can't be "removed"
    let fake = barley_core::InstalledResource {
        id: "x".into(),
        title: "x".into(),
        version: "1".into(),
        license: "".into(),
        file: site.join("index.sheafindex"),
        bytes: 0,
        sequence: None,
        signers: vec![],
    };
    assert!(fx.store.remove(&fake).is_err());
    assert!(site.join("index.sheafindex").exists());
}

fn walk(d: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(d).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            out.extend(walk(&p));
        } else {
            out.push(p);
        }
    }
    out
}

#[test]
fn trust_updates_found_nearby_are_applied_once_and_take_effect() {
    use sheaf_pack::Certificate;
    use sheaf_pack::trust_update::{self, TrustUpdate};
    let fx = Fx::new("trust-update");
    let root = SecretKey::generate("Project Root").unwrap();
    // the device trusts only a root; the publisher and repository keys are certified
    std::fs::write(fx.store.trust_path(), root.public().to_root_line() + "\n").unwrap();
    let pub_cert = Certificate::issue(&root, &fx.publisher.public(), &[sheaf_pack::ROLE_PUBLISHER]).unwrap();
    let repo_cert = Certificate::issue(&root, &fx.repo_key.public(), &[sheaf_pack::ROLE_REPOSITORY]).unwrap();
    let s = fx.d.join("a.sheaf");
    sample(&s, "test.a", "1", "In the beginning");
    let p = fx.d.join("a.sheafpack");
    sheaf_pack::pack_with_certs(&s, &p, 3, 1, &[&fx.publisher], &[pub_cert]).unwrap();
    let site = fx.d.join("usb");
    repo::build_with_certs(&[p], &site, "Library", 1, &[&fx.repo_key], &[repo_cert]).unwrap();
    let offers = fx.store.scan(&site).unwrap().offers;
    assert!(offers[0].can_install(), "trusted through the root");

    // the root revokes the publisher key; the update arrives on the same stick
    let b64 = fx.publisher.public().to_line().split(' ').nth(2).unwrap().to_string();
    let u = TrustUpdate { update_format: 1, sequence: 2, note: "lost laptop".into(), lines: vec![format!("revoked ed25519 {b64} lost laptop")] };
    trust_update::build(&u, &[&root], &site.join(trust_update::FILE_NAME)).unwrap();
    let applied = fx.store.apply_trust_updates_in(std::slice::from_ref(&site));
    assert_eq!(applied.len(), 1);
    assert!(applied[0].as_ref().unwrap().contains("lost laptop"));
    assert!(fx.store.apply_trust_updates_in(std::slice::from_ref(&site)).is_empty(), "applied once");
    assert!(!fx.store.scan(&site).unwrap().offers[0].can_install(), "the revocation took effect");

    // an older update is not applied again (no replay)
    let old = fx.d.join("old");
    std::fs::create_dir_all(&old).unwrap();
    let u1 = TrustUpdate { sequence: 1, note: "older".into(), lines: vec![fx.publisher.public().to_line()], ..u };
    trust_update::build(&u1, &[&root], &old.join(trust_update::FILE_NAME)).unwrap();
    assert!(fx.store.apply_trust_updates_in(std::slice::from_ref(&old)).is_empty());
    assert!(!std::fs::read_to_string(fx.store.trust_path()).unwrap().contains("sheaf-key"));

    // an update signed by a non-root is reported, not applied
    let bad = fx.d.join("bad");
    std::fs::create_dir_all(&bad).unwrap();
    let u3 = TrustUpdate { update_format: 1, sequence: 9, note: "sneaky".into(), lines: vec![fx.publisher.public().to_line()] };
    trust_update::build(&u3, &[&fx.publisher], &bad.join(trust_update::FILE_NAME)).unwrap();
    let r = fx.store.apply_trust_updates_in(std::slice::from_ref(&bad));
    assert!(r.len() == 1 && r[0].is_err());

    // published with a repository, signed by a root this device doesn't
    // trust (another project's, or an old test root): not for this device,
    // so nothing is applied and nothing said
    let other_root = SecretKey::generate("Old Test Root").unwrap();
    let u4 = TrustUpdate { update_format: 1, sequence: 10, note: "for the old test builds".into(), lines: vec![fx.publisher.public().to_line()] };
    let _ = std::fs::remove_file(site.join(trust_update::FILE_NAME));
    trust_update::build(&u4, &[&other_root], &site.join(trust_update::FILE_NAME)).unwrap();
    let before = std::fs::read_to_string(fx.store.trust_path()).unwrap();
    assert!(fx.store.apply_trust_updates_in(std::slice::from_ref(&site)).is_empty());
    assert_eq!(std::fs::read_to_string(fx.store.trust_path()).unwrap(), before);
    // the same file brought by itself is still reported
    let alone = fx.d.join("alone");
    std::fs::create_dir_all(&alone).unwrap();
    std::fs::copy(site.join(trust_update::FILE_NAME), alone.join(trust_update::FILE_NAME)).unwrap();
    let r = fx.store.apply_trust_updates_in(std::slice::from_ref(&alone));
    assert!(r.len() == 1 && r[0].as_ref().unwrap_err().contains("not signed by any trusted key"), "{r:?}");
}

#[test]
fn first_run_defaults_only_on_a_new_device() {
    let root = sheaf_pack::SecretKey::generate("Project Root").unwrap().public().to_root_line();
    let repos = ["https://example.org/library"];

    // nothing to vouch for the repository: nothing is written
    let d = dir("defaults-none");
    let store = Store::new(&d);
    assert!(!store.ensure_defaults_with(&[], &repos).unwrap());
    assert!(!store.trust_path().exists() && store.remotes().is_empty());
    // the shipped defaults: the project's root and library
    assert!(store.ensure_defaults().unwrap());
    assert!(store.trust().unwrap().roots().count() >= 1);
    assert_eq!(store.remotes(), barley_core::store::defaults::REPOSITORIES);

    let d = dir("defaults-new");
    let store = Store::new(&d);
    assert!(store.ensure_defaults_with(&[&root], &repos).unwrap());
    assert_eq!(store.trust().unwrap().roots().count(), 1);
    assert_eq!(store.remotes(), repos);
    // a second start changes nothing, even after the user removed the repository
    store.remove_remote(repos[0]).unwrap();
    assert!(!store.ensure_defaults_with(&[&root], &repos).unwrap());
    assert!(store.remotes().is_empty());

    // a device with its own trust file is left alone
    let d = dir("defaults-own");
    let store = Store::new(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(store.trust_path(), "# mine\n").unwrap();
    assert!(!store.ensure_defaults_with(&[&root], &repos).unwrap());
    assert_eq!(std::fs::read_to_string(store.trust_path()).unwrap(), "# mine\n");

    // a malformed default is an error, not a half-written trust file
    let d = dir("defaults-bad");
    let store = Store::new(&d);
    assert!(store.ensure_defaults_with(&["sheaf-root nonsense"], &repos).is_err());
    assert!(!store.trust_path().exists());
}

// ---- the user's own files and publisher keys ----

use barley_core::PersonalState;

#[test]
fn a_personal_file_is_added_but_never_verified() {
    let fx = Fx::new("personal");
    // no trusted keys at all: the user's own file still works
    let mine = fx.d.join("chosen/mine.sheaf");
    std::fs::create_dir_all(mine.parent().unwrap()).unwrap();
    sample(&mine, "my.bible", "1", "In the beginning");
    assert!(fx.store.personal_files(&[]).is_empty(), "nothing is looked for unless the user chose it");
    assert!(fx.store.find_sources(std::slice::from_ref(&mine)).iter().all(|p| *p != mine), "not treated as a pack");
    let found = fx.store.personal_files(std::slice::from_ref(&mine));
    let f = found[0].1.as_ref().unwrap().clone();
    assert_eq!((f.resource_id.as_str(), &f.state), ("my.bible", &PersonalState::New));
    // a leftover install record must not make it look verified
    let record = fx.store.library_dir().join("personal-my.bible.sheaf.manifest.json");
    std::fs::write(&record, "{}").unwrap();
    let out = fx.store.add_personal(&f).unwrap();
    assert!(!record.exists());
    let inst = fx.store.installed().unwrap();
    assert_eq!(inst.len(), 1);
    assert!(!inst[0].verified() && inst[0].signers.is_empty());
    assert_eq!(Library::open_dir(&fx.store.library_dir()).unwrap().0.entries.len(), 1);
    // a newer file of the user's own replaces it
    let two = fx.d.join("two.sheaf");
    sample(&two, "my.bible", "2", "In the beginning God");
    let f2 = fx.store.personal_files(std::slice::from_ref(&two))[0].1.as_ref().unwrap().clone();
    assert_eq!(f2.state, PersonalState::Replaces);
    assert_eq!(fx.store.add_personal(&f2).unwrap(), out);
    assert_eq!(fx.store.installed().unwrap()[0].version, "2");
    // received on Android: found in the inbox
    let inbox = fx.store.inbox_dir().join("received");
    std::fs::create_dir_all(&inbox).unwrap();
    std::fs::copy(&mine, inbox.join("mine.sheaf")).unwrap();
    assert_eq!(fx.store.personal_files(&[]).len(), 1);
}

#[test]
fn a_personal_file_never_replaces_a_verified_resource() {
    let fx = Fx::new("personal-verified");
    fx.trust_all();
    let pack = fx.pack("test.a", "1", 1, "In the beginning", &fx.publisher);
    let src = fx.store.scan(&pack).unwrap();
    fx.store.install(&src.offers[0]).unwrap();
    // the same id, also with other capital letters
    for (n, id) in [("x", "test.a"), ("y", "Test.A")] {
        let p = fx.d.join(format!("{n}.sheaf"));
        sample(&p, id, "9", "Something else entirely");
        let f = fx.store.personal_files(std::slice::from_ref(&p))[0].1.as_ref().unwrap().clone();
        assert_eq!(f.state, PersonalState::VerifiedInstalled);
        assert!(fx.store.add_personal(&f).is_err());
    }
    let inst = fx.store.installed().unwrap();
    assert_eq!((inst.len(), inst[0].verified(), inst[0].version.as_str()), (1, true, "1"));
    assert!(std::fs::read_dir(fx.store.library_dir()).unwrap().all(|e| !e.unwrap().path().display().to_string().ends_with(".new")), "no leftovers");
    // an id that could leave the folder
    let p = fx.d.join("evil.sheaf");
    sample(&p, "../../evil", "1", "In the beginning");
    assert!(fx.store.personal_files(&[p])[0].1.is_err());
}

/// A pack with no signature at all is the user's own file, like a bare
/// `.sheaf` (D28): added only when chosen, never verified, never installed
/// as a pack. A pack signed by a key nobody trusts stays refused.
#[test]
fn an_unsigned_pack_is_the_users_own_file() {
    let fx = Fx::new("unsigned-pack");
    fx.trust_all();
    let s = fx.d.join("u.sheaf");
    sample(&s, "test.u", "1", "In the beginning");
    let folder = fx.d.join("chosen");
    std::fs::create_dir_all(&folder).unwrap();
    let p = folder.join("u.sheafpack");
    sheaf_pack::pack(&s, &p, 3, 1, &[]).unwrap();
    // never an offer to install
    let src = fx.store.scan(&p).unwrap();
    assert!(!src.offers[0].can_install());
    assert!(fx.store.install(&src.offers[0]).is_err());
    for chosen in [&p, &folder] {
        assert!(fx.store.find_sources(std::slice::from_ref(chosen)).is_empty(), "not listed as packs: {}", chosen.display());
        let found = fx.store.personal_files(std::slice::from_ref(chosen));
        assert_eq!(found.len(), 1, "{}", chosen.display());
        let f = found[0].1.as_ref().unwrap();
        assert_eq!((f.resource_id.as_str(), &f.state, f.bytes), ("test.u", &PersonalState::New, std::fs::metadata(&p).unwrap().len()));
    }
    assert!(fx.store.personal_files(&[]).is_empty(), "nothing is looked for unless the user chose it");
    let f = fx.store.personal_files(std::slice::from_ref(&p))[0].1.as_ref().unwrap().clone();
    fx.store.add_personal(&f).unwrap();
    let inst = fx.store.installed().unwrap();
    assert_eq!(inst.len(), 1);
    assert!(!inst[0].verified() && inst[0].signers.is_empty());
    assert_eq!(Library::open_dir(&fx.store.library_dir()).unwrap().0.entries.len(), 1);
    // received on Android: found in the inbox
    let inbox = fx.store.inbox_dir().join("received");
    std::fs::create_dir_all(&inbox).unwrap();
    std::fs::copy(&p, inbox.join("u.sheafpack")).unwrap();
    assert_eq!(fx.store.personal_files(&[]).len(), 1);

    // signed by a key nobody trusts: a pack to verify, never the user's own
    let stranger = SecretKey::generate("Stranger").unwrap();
    let other = fx.d.join("other");
    std::fs::create_dir_all(&other).unwrap();
    let signed = other.join("s.sheafpack");
    sheaf_pack::pack(&s, &signed, 3, 1, &[&stranger]).unwrap();
    assert!(fx.store.personal_files(std::slice::from_ref(&other)).iter().all(|(p, _)| *p != signed));
    assert_eq!(fx.store.find_sources(std::slice::from_ref(&other)), std::slice::from_ref(&other));
    assert!(!fx.store.scan(&other).unwrap().offers[0].can_install());
}

#[test]
fn publisher_keys_are_read_added_and_removed() {
    let fx = Fx::new("keys");
    let church = SecretKey::generate("Church\u{202E} library").unwrap();
    let k = fx.store.read_key(&format!("# a comment\n{}\n", church.public().to_line())).unwrap();
    assert_eq!((k.name.as_str(), k.trusted), ("Church library", false), "no direction tricks in names");
    assert_eq!(k.fingerprint.replace(' ', "")[..16], k.id, "the fingerprint starts with the key id");
    fx.store.add_key(&k).unwrap();
    fx.store.add_key(&k).unwrap();
    assert_eq!(fx.store.keys().unwrap().len(), 1, "added once");
    // now its packs install
    let pack = fx.pack("test.c", "1", 1, "In the beginning", &church);
    let src = fx.store.scan(&pack).unwrap();
    assert!(src.offers[0].can_install());
    // another key under the same name is pointed out
    let other = SecretKey::generate("church library").unwrap();
    assert!(fx.store.read_key(&other.public().to_line()).unwrap().same_name);
    // removing it keeps comments and other lines
    let text = std::fs::read_to_string(fx.store.trust_path()).unwrap();
    std::fs::write(fx.store.trust_path(), format!("# mine\n{}\n{text}", fx.publisher.public().to_line())).unwrap();
    fx.store.remove_key(&k).unwrap();
    let left = std::fs::read_to_string(fx.store.trust_path()).unwrap();
    assert!(left.contains("# mine") && left.contains("Test Publisher") && !left.contains("Church"));
    assert!(!fx.store.scan(&pack).unwrap().offers[0].can_install());

    // refused: secret keys, roots, several keys, nonsense, revoked keys
    let e = fx.store.read_key(&church.to_line()).unwrap_err().to_string();
    assert!(e.contains("SECRET"), "{e}");
    assert!(fx.store.read_key(&church.public().to_root_line()).is_err());
    assert!(fx.store.read_key(&format!("{}\n{}", church.public().to_line(), other.public().to_line())).is_err());
    assert!(fx.store.read_key("hello").is_err());
    let revoked = church.public().to_line().replace("sheaf-key", "revoked");
    std::fs::write(fx.store.trust_path(), format!("{revoked}\n")).unwrap();
    assert!(fx.store.read_key(&church.public().to_line()).unwrap_err().to_string().contains("revoked"));
    // a .pub file the user chose
    let f = fx.d.join("other.pub");
    std::fs::write(&f, other.public().to_line()).unwrap();
    assert_eq!(fx.store.key_files(&[f])[0].1.as_ref().unwrap().name, "church library");
}
