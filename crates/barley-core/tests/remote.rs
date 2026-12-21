//! Remote repositories over HTTP: a local server stands in for a website
//! or mirror (plain http is allowed only for the local machine).

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use barley_core::{OfferState, SourceKind, Store};
use sheaf_core::{LayerDef, LayerKind, Writer};
use sheaf_fetch::{Fetcher, Options};
use sheaf_pack::{SecretKey, repo};
use sheaf_refs::parse_verse;

fn dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("barley-remote-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn sample(path: &Path, id: &str, text: &str) {
    let mut w = Writer::create(path).unwrap();
    for (k, v) in [
        ("resource.id", id),
        ("resource.version", "1"),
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

/// Serve files under `root` (which the test may switch) on 127.0.0.1.
fn serve(root: Arc<Mutex<PathBuf>>) -> u16 {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for s in l.incoming() {
            let Ok(mut s) = s else { continue };
            let root = root.lock().unwrap().clone();
            std::thread::spawn(move || {
                let mut req = Vec::new();
                let mut buf = [0u8; 1024];
                while !req.windows(4).any(|w| w == b"\r\n\r\n") {
                    match s.read(&mut buf) {
                        Ok(0) | Err(_) => return,
                        Ok(n) => req.extend_from_slice(&buf[..n]),
                    }
                }
                let line = String::from_utf8_lossy(&req).lines().next().unwrap_or("").to_string();
                let path = line.split(' ').nth(1).unwrap_or("/").trim_start_matches("/repo/").to_string();
                let resp = match std::fs::read(root.join(&path)) {
                    Ok(body) if !path.contains("..") => {
                        let mut r = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).into_bytes();
                        r.extend_from_slice(&body);
                        r
                    }
                    _ => b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec(),
                };
                let _ = s.write_all(&resp);
            });
        }
    });
    port
}

#[test]
fn refresh_list_offline_install_and_refuse_tampering() {
    let d = dir("main");
    let store = Store::new(d.join("data"));
    store.ensure_dirs().unwrap();
    let publisher = SecretKey::generate("Test Publisher").unwrap();
    let repo_key = SecretKey::generate("Test Repository").unwrap();
    std::fs::write(store.trust_path(), format!("{}\n{}\n", publisher.public().to_line(), repo_key.public().to_line())).unwrap();
    let pack = |id: &str, text: &str| {
        let s = d.join(format!("{id}.sheaf"));
        sample(&s, id, text);
        let p = d.join(format!("{id}.sheafpack"));
        sheaf_pack::pack(&s, &p, 3, 1, &[&publisher]).unwrap();
        p
    };
    let packs = [pack("test.a", "In the beginning"), pack("test.b", "For God so loved")];
    let site_new = d.join("site-new");
    repo::build(&packs, &site_new, "Online library", 5, &[&repo_key]).unwrap();
    let site_old = d.join("site-old");
    repo::build(&packs[..1], &site_old, "Online library", 3, &[&repo_key]).unwrap();

    let root = Arc::new(Mutex::new(site_new.clone()));
    let port = serve(root.clone());
    let url = format!("http://127.0.0.1:{port}/repo/");

    // addresses are checked before anything is stored
    assert!(store.add_remote("ftp://example.org/x").is_err());
    assert!(store.add_remote("not an address").is_err());
    let url = store.add_remote(&url).unwrap();
    assert_eq!(store.remotes(), std::slice::from_ref(&url));
    assert!(store.remote_source(&url).is_none(), "never fetched yet");

    let f = Fetcher::new(Options::default()).unwrap();
    let src = store.refresh_remote(&url, &f).unwrap();
    assert_eq!(src.remote.as_deref(), Some(url.as_str()));
    assert!(matches!(&src.kind, SourceKind::Repository { name, sequence: 5, .. } if name == "Online library"));
    assert_eq!(src.offers.len(), 2);
    assert!(src.offers.iter().all(|o| o.state == OfferState::New && o.trusted_signers == ["Test Publisher"]));

    // the catalogue is kept: listing works offline
    let offline = store.remote_source(&url).unwrap().unwrap();
    assert_eq!(offline.offers.len(), 2);

    // installing downloads the pack, checks it, installs it
    let a = src.offers.iter().find(|o| o.resource_id == "test.a").unwrap();
    assert!(store.install(a).is_err(), "a remote offer needs a connection");
    store.install_with(a, Some(&f)).unwrap();
    assert_eq!(store.installed().unwrap()[0].id, "test.a");

    // the server swaps test.b's pack for test.a's: refused, nothing installed
    let b = src.offers.iter().find(|o| o.resource_id == "test.b").unwrap().clone();
    let b_file = std::fs::read_dir(site_new.join("packs")).unwrap().map(|e| e.unwrap().path()).find(|p| std::fs::read(p).unwrap() != std::fs::read(&packs[0]).unwrap()).unwrap();
    let real = std::fs::read(&b_file).unwrap();
    std::fs::write(&b_file, std::fs::read(&packs[0]).unwrap()).unwrap();
    let e = store.install_with(&b, Some(&f)).unwrap_err().to_string();
    assert!(e.contains("altered or swapped"), "{e}");
    assert_eq!(store.installed().unwrap().len(), 1);
    std::fs::write(&b_file, real).unwrap();
    store.install_with(&b, Some(&f)).unwrap();
    assert_eq!(store.installed().unwrap().len(), 2);

    // the server rolls back to an older catalogue: refused, the good copy is kept
    *root.lock().unwrap() = site_old;
    let e = store.refresh_remote(&url, &f).unwrap_err().to_string();
    assert!(e.contains("old copy"), "{e}");
    assert_eq!(store.remote_source(&url).unwrap().unwrap().offers.len(), 2);

    store.remove_remote(&url).unwrap();
    assert!(store.remotes().is_empty() && store.remote_source(&url).is_none());
}

#[test]
fn tor_on_means_tor_or_a_clear_error_never_a_direct_connection() {
    let d = dir("tor");
    let store = Store::new(d.join("data"));
    store.ensure_dirs().unwrap();
    assert!(store.fetch_options().unwrap().proxy.is_none(), "off: direct");
    store.set_use_tor(true).unwrap();
    match sheaf_fetch::detect_tor() {
        // no Tor on this machine: refuse rather than connect directly
        None => assert!(store.fetch_options().unwrap_err().to_string().contains("Orbot")),
        Some(p) => assert_eq!(store.fetch_options().unwrap().proxy, Some(p)),
    }
    assert!(store.set_proxy(Some("not an address")).is_err());
    store.set_proxy(Some("127.0.0.1:9150")).unwrap();
    assert_eq!(store.fetch_options().unwrap().proxy, Some("127.0.0.1:9150".parse().unwrap()));
    store.set_proxy(None).unwrap();
    store.set_use_tor(false).unwrap();
    assert!(store.fetch_options().unwrap().proxy.is_none());
}

#[test]
fn a_device_trusting_only_a_root_installs_from_an_online_catalogue() {
    use sheaf_pack::{Certificate, ROLE_PUBLISHER, ROLE_REPOSITORY};
    let d = dir("root-only");
    let store = Store::new(d.join("data"));
    store.ensure_dirs().unwrap();
    let root = SecretKey::generate("Project Root").unwrap();
    let publisher = SecretKey::generate("Publisher 2027").unwrap();
    let repo_key = SecretKey::generate("Repository 2027").unwrap();
    std::fs::write(store.trust_path(), root.public().to_root_line() + "\n").unwrap();
    let s = d.join("a.sheaf");
    sample(&s, "test.a", "In the beginning");
    let p = d.join("a.sheafpack");
    let pc = Certificate::issue(&root, &publisher.public(), &[ROLE_PUBLISHER]).unwrap();
    sheaf_pack::pack_with_certs(&s, &p, 3, 1, &[&publisher], &[pc]).unwrap();
    let site = d.join("site");
    let rc = Certificate::issue(&root, &repo_key.public(), &[ROLE_REPOSITORY]).unwrap();
    repo::build_with_certs(&[p], &site, "Online library", 1, &[&repo_key], &[rc]).unwrap();

    let port = serve(Arc::new(Mutex::new(site)));
    let url = store.add_remote(&format!("http://127.0.0.1:{port}/repo/")).unwrap();
    let f = Fetcher::new(Options::default()).unwrap();
    let src = store.refresh_remote(&url, &f).unwrap();
    // before downloading, the catalogue's certificates show who vouches for the pack
    let a = &src.offers[0];
    assert_eq!(a.trusted_signers, ["Publisher 2027 (certified by Project Root)"], "{:?}", a.unknown_signers);
    assert!(a.can_install());
    store.install_with(a, Some(&f)).unwrap();
    assert!(store.installed().unwrap()[0].verified());
}

#[test]
fn a_library_moved_to_a_new_root_is_followed_through_its_trust_update() {
    use sheaf_pack::trust_update::{self, TrustUpdate};
    use sheaf_pack::{Certificate, ROLE_PUBLISHER, ROLE_REPOSITORY};
    let d = dir("new-root");
    let store = Store::new(d.join("data"));
    store.ensure_dirs().unwrap();
    let old_root = SecretKey::generate("Test Root").unwrap();
    let new_root = SecretKey::generate("Project Root").unwrap();
    std::fs::write(store.trust_path(), old_root.public().to_root_line() + "\n").unwrap();
    // the library as published under a root
    let site = |dir: &str, root: &SecretKey, seq: u64| {
        let publisher = SecretKey::generate("Publisher").unwrap();
        let repo_key = SecretKey::generate("Repository").unwrap();
        let s = d.join(format!("{dir}.sheaf"));
        sample(&s, "test.a", "In the beginning");
        let p = d.join(format!("{dir}.sheafpack"));
        let pc = Certificate::issue(root, &publisher.public(), &[ROLE_PUBLISHER]).unwrap();
        sheaf_pack::pack_with_certs(&s, &p, 3, seq, &[&publisher], &[pc]).unwrap();
        let rc = Certificate::issue(root, &repo_key.public(), &[ROLE_REPOSITORY]).unwrap();
        let out = d.join(dir);
        repo::build_with_certs(&[p], &out, "Online library", seq, &[&repo_key], &[rc]).unwrap();
        out
    };
    let served = Arc::new(Mutex::new(site("old", &old_root, 1)));
    let port = serve(served.clone());
    let url = store.add_remote(&format!("http://127.0.0.1:{port}/repo/")).unwrap();
    let f = Fetcher::new(Options::default()).unwrap();
    store.refresh_remote(&url, &f).unwrap();

    // republished under the new root, with a trust update from someone the
    // device doesn't trust: refused, and the trust store is unchanged
    let new = site("new", &new_root, 2);
    let tu = |signer: &SecretKey, seq: u64| {
        let u = TrustUpdate { update_format: 1, sequence: seq, note: "the new root".into(), lines: vec![new_root.public().to_root_line()] };
        let _ = std::fs::remove_file(new.join(trust_update::FILE_NAME));
        trust_update::build(&u, &[signer], &new.join(trust_update::FILE_NAME)).unwrap();
    };
    tu(&new_root, 5);
    *served.lock().unwrap() = new.clone();
    let before = std::fs::read_to_string(store.trust_path()).unwrap();
    assert!(store.refresh_remote(&url, &f).is_err());
    assert_eq!(std::fs::read_to_string(store.trust_path()).unwrap(), before);
    assert_eq!(store.remote_source(&url).unwrap().unwrap().offers[0].sequence, 1, "the old catalogue stays");

    // signed by the root the device trusts: the new root is added and the
    // new catalogue accepted
    tu(&old_root, 5);
    let src = store.refresh_remote(&url, &f).unwrap();
    assert!(store.trust().unwrap().roots().any(|r| r.name == "Project Root"));
    assert!(src.offers[0].can_install(), "{:?}", src.offers[0].unknown_signers);
    assert!(src.offers[0].trusted_signers[0].contains("certified by Project Root"));
}
