//! Barley updating itself (PLAN.md D37), driven through Settings › Updates in
//! the real app, with a local server and throwaway keys.
#![cfg(all(target_os = "linux", feature = "self-update"))]

use std::collections::HashMap;
use std::io::{BufRead, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use barley::update::{self, Config, Prefs, State};
use barley::{AppProps, Start, headless_document};
use barley_release::{APP, Certificate, Download, Release, SecretKey, sign};
use blitz_test_harness::Harness;
use dioxus_native::DioxusDocument;

type Files = Arc<Mutex<HashMap<String, Vec<u8>>>>;

/// Serves `files` by path; anything else is a 404. Counts requests.
fn serve(files: Files, asked: Arc<Mutex<Vec<String>>>) -> u16 {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for s in l.incoming() {
            let mut s = s.unwrap();
            let mut r = std::io::BufReader::new(s.try_clone().unwrap());
            let mut first = String::new();
            let _ = r.read_line(&mut first);
            let mut line = String::new();
            while r.read_line(&mut line).is_ok_and(|n| n > 2) {
                line.clear();
            }
            let path = first.split(' ').nth(1).unwrap_or("").to_string();
            asked.lock().unwrap().push(path.clone());
            let (status, body) = match files.lock().unwrap().get(&path) {
                Some(b) => ("200 OK", b.clone()),
                None => ("404 Not Found", b"no".to_vec()),
            };
            let _ = write!(s, "HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", body.len());
            let _ = s.write_all(&body);
        }
    });
    port
}

/// A release archive as `tools/release-linux.sh` makes them.
fn archive(program: &str) -> Vec<u8> {
    let mut tar = tar::Builder::new(flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast()));
    for (path, text) in [("Barley-x/install.sh", "echo no"), ("Barley-x/licenses/barley", "not the program"), ("Barley-x/barley", program)] {
        let mut h = tar::Header::new_gnu();
        h.set_size(text.len() as u64);
        h.set_mode(0o644);
        h.set_cksum();
        tar.append_data(&mut h, path, text.as_bytes()).unwrap();
    }
    tar.into_inner().unwrap().finish().unwrap()
}

fn script(says: &str) -> String {
    format!("#!/bin/sh\necho \"{says}\"\n")
}

struct Fx {
    d: PathBuf,
    root: SecretKey,
    key: SecretKey,
    cert: Certificate,
    files: Files,
    asked: Arc<Mutex<Vec<String>>>,
}

impl Fx {
    /// Offer build `build`, holding `program`, signed with `key`.
    fn offer(&self, version: &str, build: u32, program: &str, key: &SecretKey, cert: &Certificate) {
        self.offer_at("up", version, build, program, key, cert);
    }
    /// The same at `/{at}/`: `up` for everyone, `beta` for betas.
    fn offer_at(&self, at: &str, version: &str, build: u32, program: &str, key: &SecretKey, cert: &Certificate) {
        let file = self.d.join("Barley-x.tar.gz");
        std::fs::write(&file, archive(program)).unwrap();
        let r = Release {
            release_format: 1,
            app: APP.into(),
            version: version.into(),
            build,
            published: "2027-01-15".into(),
            notes: "Barley can update itself.\n\nAnd more.".into(),
            // no address: found beside the release file, as on a mirror
            downloads: vec![Download::of(&format!("linux-{}", std::env::consts::ARCH), &file, vec![]).unwrap()],
            certificates: vec![],
        };
        let mut f = self.files.lock().unwrap();
        f.insert(format!("/{at}/barley.release"), sign(&r, key, cert).unwrap());
        f.insert(format!("/{at}/Barley-x.tar.gz"), std::fs::read(&file).unwrap());
    }
    fn program(&self) -> PathBuf {
        self.d.join("bin/barley")
    }
    fn beside(&self) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(self.d.join("bin")).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        v.sort();
        v
    }
}

fn settle(h: &mut Harness<DioxusDocument>, what: &str) {
    let t = Instant::now();
    h.pump(); // what the last click changed, before looking
    while h.query(what).is_none() {
        assert!(t.elapsed() < Duration::from_secs(20), "timed out waiting for {what}: {}", h.text_content("#settings"));
        h.pump();
        std::thread::sleep(Duration::from_millis(30));
    }
}

fn open(lib: &Path) -> Harness<DioxusDocument> {
    let mut h = Harness::wrap(headless_document(AppProps { library_dir: lib.to_path_buf(), start: Start::default() }, 1200, 800, 1.0));
    h.pump();
    h.pump();
    h
}

fn settings(h: &mut Harness<DioxusDocument>) {
    h.click("#menu-btn");
    h.click("#menu-settings");
    h.pump();
}

/// Check, press install, and expect a refusal that leaves everything alone.
fn refused(fx: &Fx, h: &mut Harness<DioxusDocument>, why: &str) {
    h.click("#update-check");
    settle(h, "#update-install");
    h.click("#update-install");
    settle(h, "#update-error");
    let said = h.text_content("#update-error");
    assert!(said.contains(why) && said.contains("Nothing was changed"), "{said}");
    assert_eq!(std::fs::read_to_string(fx.program()).unwrap(), "the old program");
    assert_eq!(fx.beside(), ["barley"], "nothing left behind");
}

#[test]
fn an_update_is_found_checked_and_put_in_place() {
    let d = std::env::temp_dir().join(format!("barley-update-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let lib = d.join("data/library");
    std::fs::create_dir_all(&lib).unwrap();
    std::fs::create_dir_all(d.join("bin")).unwrap();
    let store = barley_core::Store::for_library(&lib);
    let root = SecretKey::generate("Root").unwrap();
    let key = SecretKey::generate("Releases").unwrap();
    let cert = Certificate::issue(&root, &key.public(), &["release"]).unwrap();
    let fx = Fx { d, root, key, cert, files: Files::default(), asked: Default::default() };
    std::fs::write(fx.program(), "the old program").unwrap();
    let port = serve(fx.files.clone(), fx.asked.clone());

    // built from source: no root to check against, so nothing to press
    let mut h = open(&lib);
    settings(&mut h);
    assert!(h.query("#update-none").is_some() && h.query("#update-check").is_none());
    assert!(h.text_content("#update-version").contains(&format!("build {}", update::build())));
    drop(h);

    update::configure_for_tests(Config { url: format!("http://127.0.0.1:{port}/up/barley.release"), beta_url: Some(format!("http://127.0.0.1:{port}/beta/barley.release")), roots: vec![fx.root.public()], program: fx.program(), build: 50 });
    let mut h = open(&lib);
    settings(&mut h);
    // nothing is contacted until asked
    std::thread::sleep(Duration::from_millis(300));
    assert!(fx.asked.lock().unwrap().is_empty());
    h.click("#update-check");
    settle(&mut h, "#update-error");
    assert!(h.text_content("#update-error").contains("No update has been published yet"));

    // the same build, and an older one, are no updates
    for build in [50, 49] {
        fx.offer("0.1.0", build, &script("x"), &fx.key, &fx.cert);
        h.click("#update-check");
        settle(&mut h, "#update-newest");
        assert!(h.query("#update-install").is_none());
    }
    // betas only for those who asked for them
    fx.offer_at("beta", "0.3", 52, &script("barley 0.3 build 52"), &fx.key, &fx.cert);
    h.click("#update-check");
    settle(&mut h, "#update-newest");
    assert!(!fx.asked.lock().unwrap().iter().any(|p| p.starts_with("/beta/")), "not asked for betas: not looked at");
    h.click("#update-beta");
    h.pump();
    assert!(update::Prefs::load(&store).beta && h.query("#update-beta.on").is_some());
    h.click("#update-check");
    settle(&mut h, "#update-available");
    assert!(h.text_content("#update-available").contains("Barley 0.3 beta is available"), "{}", h.text_content("#update-available"));
    // released to everyone, unchanged: the same build, no longer a beta
    fx.offer("0.3", 52, &script("barley 0.3 build 52"), &fx.key, &fx.cert);
    h.click("#update-later");
    settle(&mut h, "#update-check");
    h.click("#update-check");
    settle(&mut h, "#update-available");
    let said = h.text_content("#update-available");
    assert!(said.contains("Barley 0.3 is available") && !said.contains("beta"), "{said}");
    // the beta address not there: the other still answers
    {
        let mut f = fx.files.lock().unwrap();
        f.remove("/beta/barley.release");
    }
    h.click("#update-later");
    settle(&mut h, "#update-check");
    h.click("#update-check");
    settle(&mut h, "#update-available");
    // but a beta file that is there and wrong is said, not passed over
    let stranger = SecretKey::generate("Stranger").unwrap();
    let stranger_cert = Certificate::issue(&stranger, &stranger.public(), &["release"]).unwrap();
    fx.offer_at("beta", "0.4", 53, &script("x"), &stranger, &stranger_cert);
    h.click("#update-later");
    settle(&mut h, "#update-check");
    h.click("#update-check");
    settle(&mut h, "#update-error");
    assert!(h.text_content("#update-error").contains("isn't signed by the Barley project"), "{}", h.text_content("#update-error"));
    // back to how it was
    h.click("#update-beta");
    h.pump();
    assert!(!update::Prefs::load(&store).beta);
    {
        let mut f = fx.files.lock().unwrap();
        f.retain(|k, _| !k.starts_with("/beta/"));
    }
    fx.offer("0.1.0", 50, &script("x"), &fx.key, &fx.cert);
    h.click("#update-check");
    settle(&mut h, "#update-newest");

    // signed by someone else, even one whose key and root the user trusts
    let other = SecretKey::generate("Someone's library").unwrap();
    std::fs::write(store.trust_path(), format!("{}\n{}\n{}\n", fx.root.public().to_root_line(), other.public().to_root_line(), other.public().to_line())).unwrap();
    let theirs = Certificate::issue(&other, &other.public(), &["release"]).unwrap();
    fx.offer("9.0.0", 900, &script("x"), &other, &theirs);
    h.click("#update-check");
    settle(&mut h, "#update-error");
    assert!(h.text_content("#update-error").contains("isn't signed by the Barley project"), "{}", h.text_content("#update-error"));

    // a program that isn't the build the signed file names, doesn't run,
    // or isn't there; and a download that was swapped
    fx.offer("0.2.0", 51, &script("barley 0.1.0 build 12"), &fx.key, &fx.cert);
    refused(&fx, &mut h, "says it is “barley 0.1.0 build 12”");
    fx.offer("0.2.0", 51, "#!/bin/sh\nexit 3\n", &fx.key, &fx.cert);
    refused(&fx, &mut h, "doesn't run on this computer");
    fx.offer("0.2.0", 51, "", &fx.key, &fx.cert);
    refused(&fx, &mut h, "no program in it");
    let new = script("barley 0.2.0 build 51");
    fx.offer("0.2.0", 51, &new, &fx.key, &fx.cert);
    fx.files.lock().unwrap().insert("/up/Barley-x.tar.gz".into(), archive(&script("evil")));
    refused(&fx, &mut h, "couldn't be downloaded");

    // a folder Barley can't write (installed by the system) is said before
    // the download, not after
    fx.offer("0.2.0", 51, &new, &fx.key, &fx.cert);
    std::fs::set_permissions(fx.d.join("bin"), std::fs::Permissions::from_mode(0o555)).unwrap();
    h.click("#update-check");
    settle(&mut h, "#update-install");
    fx.asked.lock().unwrap().clear();
    h.click("#update-install");
    settle(&mut h, "#update-error");
    assert!(h.text_content("#update-error").contains("Update it the way it was installed"));
    assert!(fx.asked.lock().unwrap().is_empty());
    std::fs::set_permissions(fx.d.join("bin"), std::fs::Permissions::from_mode(0o755)).unwrap();

    // looking by itself is off until chosen; then once a day, and it says so
    assert!(!Prefs::load(&store).auto);
    assert!(h.query("#update-auto.on").is_none());
    h.click("#update-auto-label");
    h.pump();
    assert!(h.query("#update-auto.on").is_some());
    let p = Prefs::load(&store);
    assert!(p.auto && !p.due(), "it has just looked");
    Prefs { checked: 0, ..p }.save(&store).unwrap();
    drop(h);
    let mut h = open(&lib);
    settle(&mut h, "#update-bar");
    assert!(h.text_content("#update-bar").contains("Barley 0.2.0 is available"));
    // it stays until answered, and leads to the update
    h.click("#update-see");
    h.pump();
    assert!(h.query("#update-install").is_some() && h.query("#update-bar").is_none());
    h.click("#menu-btn");
    h.click("#menu-settings"); // back to reading
    h.pump();
    assert!(h.query("#settings").is_none());
    h.click("#menu-btn");
    assert!(h.query("#menu-update").is_some());
    h.click("#menu-settings");
    h.pump();
    assert!(h.text_content("#update-available").contains("Barley can update itself."));
    // put off: the menu stops mentioning it, and Check finds it again
    h.click("#update-later");
    h.pump();
    h.click("#menu-btn");
    assert!(h.query("#menu-settings").is_some() && h.query("#menu-update").is_none());
    h.click_at(1190.0, 790.0); // beside the menu, which closes it
    assert!(h.query("#menu-settings").is_none());

    // from files, as on a stick: the same checks, and nothing is fetched
    let stick = fx.d.join("stick");
    let (rel, tgz) = (stick.join("barley.release"), stick.join("Barley-x.tar.gz"));
    let put = |path: &Path, bytes: &[u8]| {
        std::fs::create_dir_all(&stick).unwrap();
        std::fs::write(path, bytes).unwrap();
    };
    let served = |name: &str| fx.files.lock().unwrap()[name].clone();
    fx.asked.lock().unwrap().clear();
    let choose = |files: &[&Path]| {
        update::from_files(barley_core::Store::for_library(&lib), files.iter().map(|f| f.to_path_buf()).collect());
        while update::busy() {
            std::thread::sleep(Duration::from_millis(10));
        }
        update::state()
    };
    let why = |files: &[&Path]| match choose(files) {
        State::Failed(e) => e,
        s => panic!("{s:?}"),
    };
    let (good_rel, good_tgz) = (served("/up/barley.release"), served("/up/Barley-x.tar.gz"));
    put(&tgz, &good_tgz);
    assert!(why(&[&tgz]).contains("Choose barley.release together"));
    put(&rel, &good_rel);
    std::fs::remove_file(&tgz).unwrap();
    assert!(why(&[&rel]).contains("choose Barley-x.tar.gz together"));
    put(&tgz, &archive(&script("evil")));
    assert!(why(&[&rel]).contains("another version, incomplete or altered"));
    fx.offer("9.0.0", 900, &script("x"), &other, &theirs);
    put(&rel, &served("/up/barley.release"));
    assert!(why(&[&rel, &tgz]).contains("isn't signed by the Barley project"));
    fx.offer("0.1.0", 50, &new, &fx.key, &fx.cert);
    put(&rel, &served("/up/barley.release"));
    assert!(why(&[&rel, &tgz]).contains("nothing newer to install"));
    // either file will do when they are side by side
    put(&rel, &good_rel);
    put(&tgz, &good_tgz);
    assert!(matches!(choose(&[&tgz]), State::Available(f) if f.file.is_some()));
    // renamed by copying; and then changed after it was checked
    let renamed = stick.join("Barley-x (1).tar.gz");
    std::fs::rename(&tgz, &renamed).unwrap();
    assert!(matches!(choose(&[&renamed, &rel]), State::Available(f) if f.file.as_deref() == Some(&renamed)));
    drop(h);
    let mut h = open(&lib);
    settings(&mut h);
    assert_eq!(h.text_content("#update-install"), "Install");
    put(&renamed, &archive(&script("evil")));
    h.click("#update-install");
    settle(&mut h, "#update-error");
    assert!(h.text_content("#update-error").contains("The update wasn't used"));
    assert_eq!(std::fs::read_to_string(fx.program()).unwrap(), "the old program");
    put(&renamed, &good_tgz);
    choose(&[&renamed, &rel]);
    drop(h);
    let mut h = open(&lib);
    settings(&mut h);
    h.click("#update-install");
    settle(&mut h, "#update-installed");
    assert!(fx.asked.lock().unwrap().is_empty(), "nothing is fetched");
    assert!(renamed.exists(), "the stick is left as it was");
    assert_eq!(std::fs::read_to_string(fx.program()).unwrap(), new);
    assert_ne!(std::fs::metadata(fx.program()).unwrap().permissions().mode() & 0o100, 0);
    assert_eq!(std::fs::read_to_string(fx.d.join("bin/barley.previous")).unwrap(), "the old program");
    assert_eq!(fx.beside(), ["barley", "barley.previous", "barley.starting"]);
    assert!(!store.data_dir.join("updates").exists(), "the download isn't kept");
    // the version that installed it closes: that says nothing of the new one
    let marker = fx.d.join("bin/barley.starting");
    update::started();
    assert_eq!(std::fs::read_to_string(&marker).unwrap(), "0 0.2.0");
    // the new one starts, and its window opens
    update::on_start();
    assert_eq!(std::fs::read_to_string(&marker).unwrap(), "1 0.2.0");
    update::started();
    assert!(!marker.exists());
    assert!(!update::restart_wanted());
    h.click("#update-restart");
    assert!(update::restart_wanted());
    std::fs::remove_dir_all(&fx.d).unwrap();
}

/// The built program itself: it says which build it is, and an update that
/// twice didn't get through its start is undone.
#[test]
fn a_new_version_that_does_not_start_is_undone() {
    let barley = env!("CARGO_BIN_EXE_barley");
    let out = std::process::Command::new(barley).arg(update::BUILD_INFO).output().unwrap();
    assert_eq!(String::from_utf8(out.stdout).unwrap().trim(), update::build_info(update::version(), update::build()));

    let d = std::env::temp_dir().join(format!("barley-undo-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let program = d.join("barley");
    std::fs::copy(barley, &program).unwrap();
    std::fs::write(d.join("barley.starting"), "2 0.2.0").unwrap();
    let old = "#!/bin/sh\necho \"old: $BARLEY_WENT_BACK: $*\"\n";
    std::fs::write(d.join("barley.previous"), old).unwrap();
    std::fs::set_permissions(d.join("barley.previous"), std::fs::Permissions::from_mode(0o755)).unwrap();
    // no display: if it tried to open a window it would fail, not hang
    let out = std::process::Command::new(&program).args(["--library", "/some where", "--open", "John 3"]).env_remove("WAYLAND_DISPLAY").env_remove("DISPLAY").output().unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "old: 0.2.0: --library /some where --open John 3");
    assert_eq!(std::fs::read_to_string(&program).unwrap(), old);
    assert!(!d.join("barley.previous").exists() && !d.join("barley.starting").exists());
    std::fs::remove_dir_all(&d).unwrap();
}

/// A Debian package built by `dpkg-deb`, as `tools/release-linux.sh` builds
/// Barley's: `Package`, `Version` and a program that says `says`.
fn deb(d: &Path, name: &str, package: &str, version: &str, says: &str) -> PathBuf {
    let stage = d.join(format!("{name}-stage"));
    std::fs::create_dir_all(stage.join("DEBIAN")).unwrap();
    std::fs::create_dir_all(stage.join("usr/bin")).unwrap();
    std::fs::write(stage.join("DEBIAN/control"), format!("Package: {package}\nVersion: {version}\nArchitecture: amd64\nMaintainer: Test <test@example.org>\nDescription: test\n")).unwrap();
    let program = stage.join("usr/bin/barley");
    std::fs::write(&program, script(says)).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    let out = d.join(format!("{name}.deb"));
    let status = std::process::Command::new("dpkg-deb").args(["--root-owner-group", "-Zgzip", "--build"]).arg(&stage).arg(&out).stdout(std::process::Stdio::null()).status();
    assert!(status.expect("dpkg-deb, from dpkg (Debian, Ubuntu)").success());
    out
}

#[test]
fn a_debian_package_must_be_barley_at_the_promised_version_and_build() {
    use barley::update::deb::{check, package_version};
    let d = std::env::temp_dir().join(format!("barley-deb-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    assert_eq!(package_version("1.1", 55), "1.1-55");

    let good = deb(&d, "good", "barley", "1.1-55", "barley 1.1 build 55");
    assert_eq!(check(&good, "1.1", 55), Ok(()));
    assert!(!good.with_extension("program").exists(), "the program tried out is removed");

    let e = check(&deb(&d, "other", "barley-evil", "1.1-55", "barley 1.1 build 55"), "1.1", 55).unwrap_err();
    assert!(e.contains("“barley-evil”, not Barley"), "{e}");
    let e = check(&deb(&d, "older", "barley", "1.1-54", "barley 1.1 build 55"), "1.1", 55).unwrap_err();
    assert!(e.contains("version 1.1-54, not 1.1-55"), "{e}");
    let e = check(&deb(&d, "lies", "barley", "1.1-55", "barley 1.1 build 12"), "1.1", 55).unwrap_err();
    assert!(e.contains("says it is “barley 1.1 build 12”"), "{e}");
    let e = check(&good, "1.2", 56).unwrap_err();
    assert!(e.contains("not 1.2-56"), "{e}");

    let junk = d.join("junk.deb");
    std::fs::write(&junk, b"this is no package").unwrap();
    assert!(check(&junk, "1.1", 55).unwrap_err().contains("isn't a Debian package"));
    let _ = std::fs::remove_dir_all(&d);
}
