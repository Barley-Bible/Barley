# Barley

**Barley** is a free, open-source Bible study app for Android, Linux and Windows. It works fully offline and is built in Rust.

**Website: [barleybible.org](https://barleybible.org)** · [Download](https://barleybible.org/download/) · [News](https://barleybible.org/news/)

> **Barley 1.7** is the current release: [download it](https://barleybible.org/download/) for Android (arm64), Linux (x86_64, `.deb` or `.tar.gz`) or Windows (x86_64), or get it from the [latest release](https://github.com/Barley-Bible/Barley/releases/latest). Releases are signed with the project's own keys, and Barley can update itself when you ask (Settings › Updates). Barley is young and changes often: pre-releases marked "beta" bring the next version early, and Settings › Updates › "Offer beta versions too" offers them.

![Genesis 1 in Hebrew beside the Berean Standard Bible, with the study panel open on the word for God](apps/barley/shots/12-word-study.png)

- Read Hebrew, Greek and English side by side, verse by verse or in paragraphs, with interlinear cards.
- Tap any word: its aligned words light up in the other texts, and a study panel shows the Strong's number, grammar in plain words, lemma, gloss, occurrences, lexicon entries and every way the translation renders it.
- Commentaries, dictionaries, confessions and catechisms, and classic books beside the text, with their Bible references linked. Search by words in any script or by Strong's number, or go to a confession's part by its number ("WCF 1.6", "HC LD 7").
- Notes, notebooks, highlights, bookmarks and reading plans, synced directly between your own devices, encrypted end to end.
- Listen: chapters read aloud with your device's voices, with the screen off and in the car.
- An optional study assistant that answers from your own library and cites it, with a model on your computer or on a server you choose. Models make mistakes: check answers against the sources.
- No account, ads or tracking, and no Google services needed on Android. Barley goes online only when you ask it to.

More screenshots and details are in [`apps/barley/README.md`](apps/barley/README.md).

## Resources

Resources come as signed [Sheaf](https://sheafpack.org) packs. The [project library](https://barley-bible.github.io/library/) has about a hundred of them: Bibles in Hebrew, Greek and English, lexicons, commentaries, dictionaries, confessions and catechisms, and public-domain books. Barley lists it the first time it starts (Library › Refresh). Packs can also come from other repositories, a mirror or a USB stick, and their integrity is checked whatever route they took. Every resource records its licence and where it came from.

To turn your own DRM-free books, Bibles and commentaries into Sheaf files, use [Sheaf Converter](https://github.com/sheafpack/sheaf-convert).

## Status

Barley runs on Android (arm64), Linux (x86_64) and Windows (x86_64). On Windows the study assistant works with a model on a server for now. See [`PLAN.md`](PLAN.md) for the vision, the decisions log and the roadmap.

## Layout

| Path | What |
|---|---|
| [`apps/barley`](apps/barley) | The app: Dioxus UI rendered by Blitz (its own Cargo workspace) |
| [`crates/barley-core`](crates/barley-core) | The engine: library, parallel chapters, alignment, word study, search, notes, reading plans. No UI dependency |
| [`crates/barley-sync`](crates/barley-sync) | Encrypted sync between a person's own devices |
| [`crates/barley-ai`](crates/barley-ai), [`crates/barley-llm`](crates/barley-llm) | The study assistant: finding sources and checking answers, and running a model locally |
| [`crates/barley-release`](crates/barley-release) | The signed release file that updates are checked against |
| [`sheaf/`](https://github.com/sheafpack/Sheaf) | The Sheaf format and tools (git submodule) |
| [`tools/`](tools) | Release, library and book scripts |
| [`PLAN.md`](PLAN.md) | Vision, decisions, research and roadmap for Barley and Sheaf |
| [`blitz-spike/`](blitz-spike/REPORT.md) | The rendering evaluation that chose Blitz |

The website's source is in [Barley-Bible/website](https://github.com/Barley-Bible/website).

## Build

```sh
git clone --recurse-submodules https://github.com/Barley-Bible/Barley
cd Barley
cargo test --workspace                      # the engine, sync and assistant crates
cd sheaf && cargo build --release           # the sheaf tool: import and install resources
cd ../apps/barley && . ../../tools/llm-env.sh
cargo run --release -- --library <folder of .sheaf files>
```

On Linux the app needs the fontconfig development files (`libfontconfig-dev`), and cmake and libclang for the study assistant's engine (`tools/llm-env.sh` finds them in the Android SDK and NDK). To build without that engine, skip the script and use `cargo run --release --no-default-features --features gpu -- …`. For Android, see [`apps/barley/README.md`](apps/barley/README.md#android). Release builds for each platform are made by the scripts in `tools/` (`release-apk.sh`, `release-linux.sh`, `release-windows.sh`).

## License
Code: MIT OR Apache-2.0, at your option. Bundled fonts: SIL Open Font License. Bible texts and data keep their own licenses, which are recorded in each resource.
