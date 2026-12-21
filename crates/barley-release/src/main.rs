//! Make and check Barley's signed release file (PLAN.md D37):
//!
//! barley-release sign --version 0.2.0 --build 2 --published 2027-01-15 --notes FILE
//!     --key release.key --cert release.cert --root root.pub
//!     [--url-base https://…/v0.2.0] --file PLATFORM=PATH... -o barley.release
//! barley-release show FILE --root root.pub [--file PLATFORM=PATH]...
//!
//! `sign` reads its own result back as a device would before writing it. With
//! `--url-base`, each download's address is that and its file name.

use std::path::PathBuf;

use barley_release::{APP, Certificate, Download, Release, SecretKey, TrustStore, read, sign};

type Res<T> = Result<T, Box<dyn std::error::Error>>;

fn main() {
    if let Err(e) = run() {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

fn run() -> Res<()> {
    let mut args = std::env::args().skip(1);
    let cmd = args.next().unwrap_or_default();
    let mut opts: Vec<(String, String)> = Vec::new();
    let mut plain = Vec::new();
    while let Some(a) = args.next() {
        match a.as_str() {
            "--version" | "--build" | "--published" | "--notes" | "--key" | "--cert" | "--root" | "--url-base" | "--file" | "-o" => {
                let v = args.next().ok_or(format!("{a} needs a value"))?;
                if a != "--file" && opts.iter().any(|(k, _)| *k == a) {
                    return Err(format!("{a} is given twice").into());
                }
                opts.push((a, v));
            }
            _ if a.starts_with('-') => return Err(format!("unknown option {a}").into()),
            _ => plain.push(a),
        }
    }
    let opt = |k: &str| opts.iter().find(|(o, _)| o == k).map(|(_, v)| v.as_str());
    let need = |k: &str| opt(k).ok_or(format!("{k} is needed"));
    let files = opts
        .iter()
        .filter(|(o, _)| o == "--file")
        .map(|(_, v)| v.split_once('=').map(|(p, f)| (p.to_string(), PathBuf::from(f))).ok_or(format!("--file {v}: write it as PLATFORM=PATH")))
        .collect::<Result<Vec<_>, _>>()?;
    let trust = {
        let t = TrustStore::load(need("--root")?.as_ref())?;
        let roots: Vec<_> = t.roots().cloned().collect();
        if roots.is_empty() {
            return Err("--root: no sheaf-root line in that file".into());
        }
        t.with_only_roots(roots)
    };
    match (cmd.as_str(), plain.as_slice()) {
        ("sign", []) => {
            let out = PathBuf::from(need("-o")?);
            if out.exists() {
                return Err(format!("{} already exists", out.display()).into());
            }
            let base = opt("--url-base").map(|b| b.trim_end_matches('/'));
            let downloads = files
                .iter()
                .map(|(p, f)| {
                    let mut d = Download::of(p, f, Vec::new())?;
                    d.urls = base.map(|b| format!("{b}/{}", d.name)).into_iter().collect();
                    Ok(d)
                })
                .collect::<barley_release::Result<Vec<_>>>()?;
            let release = Release {
                release_format: 1,
                app: APP.into(),
                version: need("--version")?.into(),
                build: need("--build")?.parse().map_err(|_| "--build needs a whole number")?,
                published: need("--published")?.into(),
                notes: std::fs::read_to_string(need("--notes")?)?.trim().into(),
                downloads,
                certificates: Vec::new(),
            };
            let bytes = sign(&release, &SecretKey::load(need("--key")?.as_ref())?, &Certificate::load(need("--cert")?.as_ref())?)?;
            let v = read(&bytes, &trust)?;
            std::fs::write(&out, &bytes)?;
            println!("wrote {}: Barley {} (build {}), signed by {}", out.display(), v.release.version, v.release.build, v.signers.join(", "));
            Ok(())
        }
        ("show", [file]) => {
            let v = read(&std::fs::read(file)?, &trust)?;
            println!("Barley {} (build {}), published {}\nsigned by {}\n\n{}\n", v.release.version, v.release.build, v.release.published, v.signers.join(", "), v.release.notes);
            for d in &v.release.downloads {
                println!("{}: {} ({} bytes)\n  sha256 {}{}", d.platform, d.name, d.size, d.sha256, d.urls.iter().map(|u| format!("\n  {u}")).collect::<String>());
            }
            for (p, f) in &files {
                v.download(p).ok_or(format!("no download for {p}"))?.check(f)?;
                println!("{} is the {p} download", f.display());
            }
            Ok(())
        }
        _ => Err("usage: barley-release sign|show … (see the top of src/main.rs)".into()),
    }
}
