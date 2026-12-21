//! What a device believes about a new version, and what it refuses.

use barley_release::{APP, Certificate, Download, Error, Release, SecretKey, TrustStore, read, sign};
use sheaf_pack::{ROLE_PUBLISHER, ROLE_RELEASE};

struct Fx {
    root: SecretKey,
    key: SecretKey,
    cert: Certificate,
}

fn fx() -> Fx {
    let root = SecretKey::generate("Project Root").unwrap();
    let key = SecretKey::generate("Releases").unwrap();
    let cert = Certificate::issue(&root, &key.public(), &[ROLE_RELEASE]).unwrap();
    Fx { root, key, cert }
}

impl Fx {
    fn trust(&self) -> TrustStore {
        TrustStore::default().with_only_roots([self.root.public()])
    }
}

fn release() -> Release {
    Release {
        release_format: 1,
        app: APP.into(),
        version: "0.2.0".into(),
        build: 7,
        published: "2027-01-15".into(),
        notes: "Barley updates itself.".into(),
        downloads: vec![Download {
            platform: "linux-x86_64".into(),
            name: "Barley-0.2.0-linux-x86_64.tar.gz".into(),
            size: 5,
            sha256: "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824".into(), // "hello"
            urls: vec!["https://example.org/Barley-0.2.0-linux-x86_64.tar.gz".into()],
        }],
        certificates: vec![],
    }
}

/// A file signed as the real tool never would, to try on a device.
fn forge(json: &[u8], key: &SecretKey, context: &[u8]) -> Vec<u8> {
    let mut out = b"BARLEYR\x01".to_vec();
    out.extend((json.len() as u32).to_le_bytes());
    out.extend(json);
    out.extend(1u32.to_le_bytes());
    out.extend(key.public().id());
    out.extend(key.sign(&[context, json].concat()).to_bytes());
    out
}

fn json(r: &Release, cert: &Certificate) -> Vec<u8> {
    serde_json::to_vec(&Release { certificates: vec![cert.to_line()], ..r.clone() }).unwrap()
}

const CONTEXT: &[u8] = b"barley-release-v1\0";

#[test]
fn a_signed_release_is_read_and_its_download_checked() {
    let f = fx();
    let v = read(&sign(&release(), &f.key, &f.cert).unwrap(), &f.trust()).unwrap();
    assert_eq!(v.signers, ["Releases (certified by Project Root)"]);
    assert_eq!((v.release.version.as_str(), v.release.build), ("0.2.0", 7));
    // older and equal builds are not updates
    assert!(v.is_newer_than(6) && !v.is_newer_than(7) && !v.is_newer_than(8));
    assert!(v.download("android-arm64").is_none());

    let d = v.download("linux-x86_64").unwrap();
    let file = std::env::temp_dir().join(format!("barley-release-{}", std::process::id()));
    std::fs::write(&file, "hello").unwrap();
    d.check(&file).unwrap();
    for wrong in ["hellp", "hello!", ""] {
        std::fs::write(&file, wrong).unwrap();
        assert!(matches!(d.check(&file), Err(Error::WrongDownload(_))), "{wrong:?}");
    }
    std::fs::remove_file(&file).unwrap();
}

#[test]
fn any_change_to_the_file_is_refused() {
    let f = fx();
    let good = sign(&release(), &f.key, &f.cert).unwrap();
    for i in 0..good.len() {
        let mut bad = good.clone();
        bad[i] ^= 1;
        assert!(read(&bad, &f.trust()).is_err(), "byte {i}");
        assert!(read(&good[..i], &f.trust()).is_err(), "cut at {i}");
    }
    assert!(matches!(read(&[good, vec![0]].concat(), &f.trust()), Err(Error::Damaged(_))));
    assert!(matches!(read(b"<html>Not found</html>", &f.trust()), Err(Error::NotARelease)));
}

#[test]
fn only_a_release_key_certified_by_a_shipped_root_counts() {
    let f = fx();
    let good = sign(&release(), &f.key, &f.cert).unwrap();
    // someone else's root, even if the user trusts it for their library
    let other = SecretKey::generate("Someone's library").unwrap();
    let foreign = Certificate::issue(&other, &f.key.public(), &[ROLE_RELEASE]).unwrap();
    let device = TrustStore::parse(&format!("{}\n{}", f.root.public().to_root_line(), other.public().to_root_line())).unwrap();
    let theirs = sign(&release(), &f.key, &foreign).unwrap();
    assert!(matches!(read(&theirs, &device.with_only_roots([f.root.public()])), Err(Error::Untrusted(_))));
    // a publisher key the user added
    let publisher = SecretKey::generate("Publisher").unwrap();
    let as_publisher = Certificate::issue(&f.root, &publisher.public(), &[ROLE_PUBLISHER]).unwrap();
    assert!(matches!(sign(&release(), &publisher, &as_publisher), Err(Error::Key(_))));
    let forged = forge(&json(&release(), &as_publisher), &publisher, CONTEXT);
    let trusting = TrustStore::parse(&format!("{}\n{}", f.root.public().to_root_line(), publisher.public().to_line())).unwrap();
    assert!(matches!(read(&forged, &trusting), Err(Error::Untrusted(_))));
    // a release key that was withdrawn, on a device that has heard of it
    let lost = TrustStore::parse(&format!("revoked ed25519 {} stolen", f.key.public().to_line().split(' ').nth(2).unwrap())).unwrap();
    let e = read(&good, &lost.with_only_roots([f.root.public()])).unwrap_err();
    assert!(e.to_string().contains("withdrawn"), "{e}");
    // no shipped root (before the key ceremony): nothing is accepted
    assert!(matches!(read(&good, &TrustStore::default()), Err(Error::Untrusted(_))));
    // the right key, but a signature made for something else
    let replayed = forge(&json(&release(), &f.cert), &f.key, b"sheafpack-signature-v1\0");
    assert!(matches!(read(&replayed, &f.trust()), Err(Error::BadSignature(_))));
}

#[test]
fn a_signed_release_that_makes_no_sense_is_refused() {
    let f = fx();
    type Change = Box<dyn Fn(&mut Release)>;
    let bad: Vec<(&str, Change)> = vec![
        ("another app", Box::new(|r| r.app = "org.example.other".into())),
        ("a later format", Box::new(|r| r.release_format = 2)),
        ("no build", Box::new(|r| r.build = 0)),
        ("no downloads", Box::new(|r| r.downloads.clear())),
        ("the same platform twice", Box::new(|r| r.downloads.push(r.downloads[0].clone()))),
        ("a path", Box::new(|r| r.downloads[0].name = "../../.bashrc".into())),
        ("a hidden file", Box::new(|r| r.downloads[0].name = ".profile".into())),
        ("plain http", Box::new(|r| r.downloads[0].urls = vec!["http://example.org/x".into()])),
        ("no hash", Box::new(|r| r.downloads[0].sha256 = String::new())),
        ("a huge file", Box::new(|r| r.downloads[0].size = u64::MAX)),
    ];
    for (what, change) in bad {
        let mut r = release();
        change(&mut r);
        assert!(matches!(sign(&r, &f.key, &f.cert), Err(Error::Invalid(_))), "signing: {what}");
        assert!(matches!(read(&forge(&json(&r, &f.cert), &f.key, CONTEXT), &f.trust()), Err(Error::Invalid(_))), "reading: {what}");
    }
    // a field from a later version is no trouble
    let mut v: serde_json::Value = serde_json::from_slice(&json(&release(), &f.cert)).unwrap();
    v["something_new"] = "x".into();
    read(&forge(&serde_json::to_vec(&v).unwrap(), &f.key, CONTEXT), &f.trust()).unwrap();
}
