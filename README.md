# Barley

> **Barley 1.0 is out**, the first official release, for Linux (x86_64) and Android (arm64): get it from the [latest release](https://github.com/Barley-Bible/Barley/releases/latest). It is signed with the project's own keys and can update itself when you ask (Settings › Updates). Barley is still young and changes often. The pre-releases marked "test" are for trying new things before a release. On Android, moving from a test build to the official app means uninstalling the test build, which deletes its data: back up first (Settings › Backup and restore › Make a backup…), then restore in the official app.

**Barley** is a free, open-source Bible study app for Linux and Android (more platforms later). It works fully offline and is built in Rust.

![Barley word study](apps/barley/shots/01-hebrew-word-study.png)

- Read Hebrew, Greek and English side by side, verse by verse.
- Tap any word: its aligned words light up in the other texts, and a study panel shows Strong's number, readable grammar, lemma, gloss, occurrences, and every way the translation renders it.
- Interlinear cards, word and Strong's search, and a phone layout.
- Resources come as signed [Sheaf](https://github.com/sheafpack/Sheaf) packs that can be shared from a website, a mirror or a USB stick. Their integrity is checked whatever route they took.

More screenshots and details are in [`apps/barley/README.md`](apps/barley/README.md).

## Status
Barley runs on Linux (x86_64) and Android (arm64). Working now:

- parallel Bibles, interlinear, word study with lexicons, commentaries, dictionaries, books and search;
- notes, notebooks, highlights, bookmarks and reading plans, with encrypted sync directly between your devices;
- installing resources from signed packs and online repositories;
- an optional study assistant that answers from your own library and cites it, with a model on your computer or on a server you choose. Models make mistakes: check answers against the sources.

See [`PLAN.md`](PLAN.md) for the vision, the decisions log and the roadmap.

## Layout

| Path | What |
|---|---|
| [`apps/barley`](apps/barley) | The app: Dioxus UI rendered by Blitz (its own Cargo workspace) |
| [`crates/barley-core`](crates/barley-core) | The engine: library, parallel chapters, alignment, word study, search, notes. No UI dependency |
| [`crates/barley-sync`](crates/barley-sync) | Encrypted sync between a person's own devices |
| [`crates/barley-ai`](crates/barley-ai), [`crates/barley-llm`](crates/barley-llm) | The study assistant: finding sources and checking answers, and running a model locally |
| [`sheaf/`](https://github.com/sheafpack/Sheaf) | The Sheaf format and tools (git submodule) |
| [`PLAN.md`](PLAN.md) | Vision, decisions, research and roadmap for Barley and Sheaf |
| [`blitz-spike/`](blitz-spike/REPORT.md) | The rendering evaluation that chose Blitz |

## Build

```sh
git clone --recurse-submodules https://github.com/Barley-Bible/Barley
cd Barley
cargo test --workspace                      # the engine, sync and assistant crates
cd sheaf && cargo build --release           # the sheaf tool: import and install resources
cd ../apps/barley && . ../../tools/llm-env.sh
cargo run --release -- --library <folder of .sheaf files>
```

On Linux the app needs the fontconfig development files (`libfontconfig-dev`), and cmake and libclang for the study assistant's engine (`tools/llm-env.sh` finds them in the Android SDK and NDK). To build without that engine, skip the script and use `cargo run --release --no-default-features --features gpu -- …`. For Android, see [`apps/barley/README.md`](apps/barley/README.md#android).

## License
Code: MIT OR Apache-2.0, at your option. Bundled fonts: SIL Open Font License. Bible texts and data keep their own licenses, which are recorded in each resource.
