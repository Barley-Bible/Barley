# Open Bible Study Platform: Plan, Decisions & Research

_Started 2026-11-29. Barley 1.0, the first official release, came out on 2026-12-22 for Linux and Android (§8); test builds go on beside it._

Project and app name: **Barley** (decided 2026-11-29; see D18 and §9). Format: **Sheaf** (`.sheaf`), decided 2026-11-29.

---

## 1. Vision

Build an **open, local-first, cross-platform Bible study ecosystem**:

1. **An open resource format** that can represent everything serious study needs: Bibles, original languages, morphology, syntax, lexicons, commentaries, books, datasets, media, and user data. The format must be able to *hold* any feature even before we have content for it, so publishers and authors can bring their material later.
2. **Converters** that bring every open, legally redistributable resource into the format.
3. **A Rust reference implementation and tools** (library, CLI, packager, repo tools, validator, AI tool server).
4. **Reference apps**, ending in a full **cross-platform Rust study app**. Linux and Android are required. Windows, macOS, iOS and web are desirable.

Non-goals: replacing Paratext or other translation *editors* (we interoperate with them instead), and anything involving DRM circumvention (see §2, D10).

---

## 2. Decisions log

| # | Decision | Rationale |
|---|---|---|
| D1 | **Build a new format rather than adopt SWORD as the native format.** SWORD stays a first-class *import* (and ideally *export*) target. | SWORD's value is its content and network effect, not its file format (see §3.3). A new format that starts with no content is dead, so we need lossless SWORD import on day one. |
| D2 | **The container is the SQLite file format, one file per resource.** | It is a stable, documented spec (a Library of Congress recommended storage format). Every language and Android can read it with no dependency on us. It gives random access, built-in FTS5, and a single file. |
| D3 | **The Rust implementation uses `rusqlite` (bundled) now.** Evaluate **Turso** (pure-Rust, SQLite-compatible, formerly Limbo) when it is mature. | The *format* is the SQLite file format, so the engine can be swapped without a format change. Bundled SQLite builds fine for Android via the NDK. |
| D4 | **Prefer pure-Rust dependencies wherever practical:** `ruzstd`, `lz4_flex` and `miniz_oxide` for compression, rustls for TLS, `arti` for Tor. Any C dependency must be justified and documented. Documented exceptions: SQLite (`rusqlite` bundled); llama.cpp (C++, MIT) in `crates/barley-llm` for the study assistant (D36: several times faster than pure-Rust engines on ARM CPUs, Vulkan GPU, current models; builds need cmake and libclang, `tools/llm-env.sh`), kept out of the root workspace and optional in the app (`local-ai` feature). | Easier cross-compiles (Android, iOS, WASM) and smaller attack surface. |
| D5 | **Core data model: words with stable IDs, plus layers of annotation that point at word ranges.** | Strong's, morph, syntax, senses, alignments, notes and apparatus all become independent queryable layers. Apps load the layers they understand and ignore the rest. This gives feature selection without format forks. |
| D6 | **References are explicit, never positional.** Reference systems are pluggable: Bible versifications are one kind, and others include Josephus, Philo, Apostolic Fathers, DSS, rabbinic texts and print pages. Versification mapping uses explicit tables. | Positional, versification-dependent storage can silently return the wrong verse when tables differ (John 3:16 read as 3:18). Errors must be loud. |
| D7 | **Packaging and metadata via Scripture Burrito.** Licenses use SPDX identifiers, plus provenance, checksums and a *permitted-uses* field (e.g. display, AI-ingest, redistribution). | Reuse the standard Bible societies and translation organisations already use. Publishers need to be able to express "no AI ingestion" or they won't participate. |
| D8 | **Security is independent of how files travel.** The repo index and every package are **signed with ed25519** and **content-addressed by hash**. HTTPS by default. Mirrors are untrusted by design. Files can come from anywhere: HTTPS, mirrors, USB/SD, nearby device swap, BitTorrent/IPFS, Tor onion services. | Primary users include people in closed countries. Model this on **F-Droid's repo design**: signed index, untrusted mirrors, Tor and nearby swap. |
| D9 | **Interoperate with translation tools; don't replace them.** Drafts stay in USFM/USJ (Paratext, Door43). We provide a compiler from USFM/USJ into the format, with alignment, checking status and back-translation as layers. | Translation needs multi-user editing and merge, which a single SQLite file is poor at. Being the publish and interchange target gets drafts into study apps immediately. |
| D10 | **No Logos (or other DRM'd) resource converter.** Ever. | Logos resources are licensed and encrypted, and conversion requires circumvention (DMCA §1201 and equivalents). Legal alternatives: convert the *user's own exported* notes, highlights and documents; source public-domain originals (CCEL, Internet Archive); partner with publishers. |
| D11 | **The format covers advanced study features even before we have content for them.** It must be able to *hold* licensed-publisher-grade content, e.g. a BDAG-class lexicon, an NA28-class apparatus, syntax and discourse databases, Factbook-class entities. | Lets us approach publishers and authors later with a ready container. |
| D12 | **Optional per-resource encryption** for commercial publishers. This is a design decision still to settle (§9). The open core never depends on it. | Commercial publishers won't participate without some protection. SWORD's cipher-key model shows this can coexist with an open ecosystem. |
| D13 | **For AI, structured data and tools come first, embeddings second.** Embeddings ship as optional, separately distributable *index packs* tagged with model name and hash. Every retrievable chunk maps back to exact word ranges, so answers can always cite their source. | A local model answering from real lookups (verse, lemma occurrences, lexicon entry, entities) hallucinates far less than one relying on training data. Embedding models change every few months, so apps should rebuild indexes locally rather than freeze them into content. |
| D14 | **No existing SWORD library is a dependency.** | They are GPL (see D16), and references here are explicit rather than positional (D6). |
| D15 | **Every importer records the license and refuses content with an unknown or unverified license.** | Legal hygiene is a feature. The licence of many third-party e-Sword/MySword modules can't be verified. |
| D16 | **Permissive licensing for all our code:** libraries, tools and apps under **MIT OR Apache-2.0** (the Rust ecosystem norm). This replaces the earlier copyleft decision (changed 2026-11-29). | The goal is adoption of the format everywhere. Permissive code lets any app, open or closed, embed our reader and tools. Consequence: we **cannot include GPL code**. Versification tables come from openly licensed texts and data, never from GPL sources such as SWORD (GPL-2.0). The SWORD importer was to be clean-room too; that part is **replaced by D27**. Content licenses (e.g. CC BY-SA resources) are separate and unaffected. |
| D17 | **The format spec is a fully open standard that any app, open or proprietary, may implement.** Spec text: **CC BY 4.0**. Plus a royalty-free patent commitment (e.g. the Open Web Foundation Final Specification Agreement, OWFa 1.0). Schemas (SQL DDL, JSON Schema) and conformance test vectors: **CC0**, so they can be embedded anywhere. | Adoption by every app, including commercial ones, is what makes it a standard. Our *code* stays copyleft (D16). Proprietary apps can always read the format directly, because it is SQLite plus a public spec. |
| D18 | **Names: the app is Barley, the format is Sheaf (`.sheaf`).** Both decided 2026-11-29. Crates are named `sheaf-*`, because the `sheaf` crate is an unrelated maths library. App-store listing: "Barley: Bible Study", to set it apart from other "Barley" apps. **No "Logos" in any name.** | Barley: Ruth gleaning sheaves at the barley harvest (Ruth 2), and the five barley loaves that fed the 5,000 (John 6:9), something small and free that feeds many. It is simple to say and spell, and it was the cleanest of every name checked (§9). The format has its own neutral name so other apps can adopt it. "Logos" is Faithlife's trademark in our field. |
| D19 | **UI: Dioxus, rendered by Blitz (Dioxus Native) as the primary renderer.** The Dioxus webview renderer is the fallback from the same UI code. Pin the Blitz commit. | The 2026-11-29 spike (§3.6, `blitz-spike/REPORT.md`) showed Hebrew with points and cantillation, polytonic Greek, interlinear cards, footnotes and poetry rendering essentially the same as Firefox. Psalm 119 lays out in about 6 ms. We get identical output on every OS, and we avoid Tauri's differences between OSes. **Since 2026-12-06 the pin is our fork Barley-Bible/blitz** (branch `barley-fling`: the pinned commit plus Android-like flings, touch resampling at each frame and scrolled content painted at whole device pixels), offered upstream once the user is happy with scrolling; we go back to DioxusLabs/blitz when upstream has it. |
| D20 | **Signed packs (implemented 2026-11-30).**
| D21 | **Barley app architecture (2026-11-30).** `crates/barley-core` holds everything that isn't drawing: library, navigation index, parallel chapters, alignment links, word study, search, morphology decoding. `apps/barley` is a thin Dioxus + Blitz UI in its own Cargo workspace, with Blitz pinned as a git dependency at the spike's commit. Navigation is in KJV numbering, derived only from each resource's declared mappings. Apps build only the full-text index by default (+5% per file); Strong's search scans. UI is tested headlessly through `blitz-test-harness`, and `barley-shot` renders screenshots with scripted taps. | Keeps the engine testable and reusable by other front ends (MCP server, a webview fallback) and keeps the format crates' build light. The FTS-only default came from measurement: Strong's and alignment indexes would add 30 MB across three Bibles to save tens of milliseconds. |
| D22 | **Everything is free and open source, with no proprietary dependencies (2026-11-30).** All our software and every dependency it ships with or needs at runtime must be FOSS. That means no Google Play Services, Firebase, Play Integrity, proprietary SDKs, analytics or crash reporters, and no closed fonts. Barley must run on de-Googled Android (LineageOS, GrapheneOS, /e/) and be accepted by F-Droid without anti-features. Build tooling should also be FOSS where a choice exists. The Android SDK and NDK are the accepted exception, as for F-Droid itself. Dependency licenses are checked by `cargo deny check licenses` in both repos, and Android builds are tested on a plain AOSP emulator image without Google APIs. **Services the user chooses (2026-12-20):** Barley never bundles, presets or recommends a non-free network service, and needs none; but where a feature talks to a server through an open protocol, the user may point it at any server they choose. First case: the study assistant's model on a server (D36), the OpenAI-style chat API, which their own computer (llama.cpp's server, Ollama, LM Studio) and services alike speak. | The user requires it. It also fits the mission: users in closed countries often have phones without Google services, and a proprietary dependency would be a point of control and failure. |
| D23 | **Lexicons (2026-11-30): a `lexicon` profile on the existing schema, and careful sources.** Entries are units in a `lexicon.strongs` scheme, definitions are tokens with style, ref and break layers, and headword fields are spans (SPEC §11), so packs, signing and installing work unchanged. Cross-references state their scheme (`bible.na28:…`, `bible.lxx:…`) because lexicons cite Septuagint numbering. Greek: STEPBible TBESG (Abbott-Smith, public domain, CC BY edits). Hebrew: TBESH headwords, glosses and parts of speech (CC BY) with **Strong's Hebrew Dictionary definitions from OSHB** (public domain text, CC BY), **not** TBESH's own definitions. Those come from an abridged BDB by Online Bible, and the file asks for Online Bible's permission before use. | License hygiene (hard rule). The format stays app-neutral and needs no schema change. Later: the full BDB from OSHB (CC BY, partly unfinished) or TBESH definitions if Online Bible grants permission; the full LSJ (TFLSJ, CC BY); the Deuterocanon and LXX versification, so the 2,438 unlinked references can resolve. |
| D24 | **Online repositories over HTTPS; Tor through the user's own Tor app, not built in (2026-12-01).** `sheaf-fetch` downloads catalogues and packs over HTTPS, using the system's certificates. It can use a SOCKS5 proxy, and Barley's "Tor" switch means "use the Tor already running on this device" (Orbot on Android; Tor Browser or the tor service on a computer), found on 127.0.0.1:9050 or 9150. With Orbot in VPN mode Barley needs no setting at all. If Tor is on but not running, Barley says so and never falls back to a direct connection. | Built-in Tor (Arti) was implemented, then dropped. It added about 10 MB to the app (2.8 MB to the download) and about 400 crates. Where Tor is blocked, plain Tor fails anyway: bridges and pluggable transports are needed, and Orbot and Tor Browser already provide and maintain them. Orbot is FOSS and on F-Droid (D22). Revisit if users need one-tap Tor without a second app. |
| D25 | **Releases go out on GitHub Releases for now, not F-Droid (2026-12-01).** Barley ships as signed APKs (and Linux builds) attached to GitHub releases of Barley-Bible/Barley. | The user prefers it to F-Droid's build and review process. D22 still holds: the app stays fully FOSS and F-Droid-acceptable, so an F-Droid listing (or a self-hosted F-Droid repository) stays possible later. | Release APKs come from `tools/release-apk.sh` (one ABI, shrunk, signed with the owner's keystore; 2026-12-03). The real app key was made on 2026-12-21 (EC P-256, certificate SHA-256 `2ec0ea1c93fc95c63589d8dda84b5d96f835608e3e56f7cda92ff98d2b15f6e3`); it is kept with the project's everyday keys and backed up offline.
| D26 | **The project library is a static repository on GitHub Pages (2026-12-01).** `Barley-Bible/library`, branch `gh-pages`, served at `https://barley-bible.github.io/library/`, published by `tools/publish-library.sh` (signing on the publisher's machine, never in CI). Each publish replaces the branch with a single commit, so old packs don't pile up in git history. Barley lists it on first run once the project's root key exists, and never contacts it until the user presses Refresh. Catalogues also carry the certificates of their packs' publishers, so a device that trusts only the root sees "certified by" before downloading (SPEC §9.2). | A Sheaf repository is plain static files and hosts are untrusted (D8), so free static hosting is enough: Pages allows sites up to 1 GB and about 100 GB of downloads a month, and the whole library is 8.9 MB (the BSB is 2.2 MB). GitHub can be blocked or watched, so the same folder is meant to be mirrored (other static hosts, an onion service, USB). Release assets (2 GiB per file, no bandwidth limit) would need the `packs/` path rule relaxed; keep them for large media later. |
| D27 | **The SWORD converter is a separate, optional tool in its own repository (2026-12-02):** `sheafpack/sheaf-import-sword`, MIT OR Apache-2.0. It is an **independent implementation** with no SWORD code opened or copied, not a strict clean room (its `docs/sword-format.md` gives the provenance), and must not be called clean-room. Neither the `sheaf` tool nor Barley includes or depends on it. | The user's decision. Most people will use the Bibles we provide, and leaving it out keeps the app small. If CrossWire objects, that repository alone can be relicensed (e.g. GPL-2.0) without affecting Sheaf or Barley. |
| D28 | **People can add their own files and publishers (2026-12-02):** Barley opens unsigned `.sheaf` files the user chooses, after a warning. They are rebuilt from the reference schema (SPEC §9.3.1), labelled "your own file, not verified", and never replace a verified resource. Users can also trust a publisher's key (a pasted line or a `.pub` file) after comparing its fingerprint, and remove it again. Root keys can't be added this way. **Changed 2026-12-24 (the user's decision):** a pack that carries no signature at all is the user's own file too, like a bare `.sheaf` (SPEC §9.3.1). It is taken only when chosen or received, never from repositories or removable media; it gets the same warning and label and never replaces a verified resource. A pack with any signature is still verified as a pack or refused. This lets Sheaf Converter save packs, about a tenth of the size. Signing with a key of the user's own was considered and left for a later "publisher" option, since it would make unverified files look verified. Before the change: unsigned packs stayed refused. | The user's decision. People may convert texts they own, and churches and groups can share their own signed packs, without our key. |
| D29 | **Commentary profile (2026-12-02, SPEC §12):** entries state the passage they cover and are found only through it (no "nearest earlier entry"), and prose is stored as runs of text, not words. | A verse must never show a neighbour's comment (D6). Matthew Henry is 7.4 million words: about 64 MB as runs, about 150 MB (estimated) one word per row. |
| D30 | **Dictionary profile and text search (2026-12-03, SPEC §13):** dictionaries are found by whole headword, never a similar one; links between entries exist only when the target does. Search covers commentaries and dictionaries too, grouped by resource; their full-text index is built on the device like a Bible's (about 5-10% more space). | The user asked for both. A wrong entry shown as the right one would mislead (D6's principle). |
| D31 | **Bookmarks, labels and notes are one record (2026-12-04, Barley user data, notes format 2):** a bookmark is a verse range (navigation scheme) with any number of labels and an optional note text; a highlight is a bookmark with a coloured label, a note one with text. Labels have a name, a colour and a style (highlight, marker, underline). Four default labels (yellow, green, pink, purple, fixed ids) replace the fixed highlight colours and can be renamed. Labels and bookmarks merge like notes (newer wins, tombstones). Format 1 files and exports are read and converted, keeping ids. Note text is plain text with light Markdown (headings, bold, italic, lists); Bible references in it are found and linked when shown, never stored as links. | AndBible's bookmark/label/StudyPad model is what the user knows; one record keeps highlights, notes and bookmarks from drifting apart, and plain text with found references stays readable in any editor and survives export. |
| D32 | **Device sync is built in, peer-to-peer and end-to-end encrypted (2026-12-04):** devices pair by QR code, which carries a random 256-bit group key. They connect directly with iroh (QUIC + TLS 1.3 via quinn and rustls, devices identified by Ed25519 keys). They exchange per-device change files encrypted with XChaCha20-Poly1305 (RustCrypto), each with a fresh random nonce, verified before parsing and refused loudly if tampered with. Notes, bookmarks, labels, plans and progress sync; the reading place stays per device, and resources are never synced. On the same network sync works without third parties. A relay, needed across networks, is opt-in: the public iroh relay or the user's own (it only passes encrypted traffic, but sees IP addresses). Cloud locations such as WebDAV and Syncthing folders come later as optional drop boxes for the same encrypted files. No new cryptography is written: only the key handling glue, kept minimal, with test vectors. A typed pairing code waits for an audited PAKE or a full-key word list. The design gets an independent review before sync is called stable. **Licence exception (the user's decision, 2026-12-04):** iroh always includes `webpki-roots`/`webpki-root-certs` (Mozilla's CA list as data, CDLA-Permissive-2.0, not OSI/FSF-approved). It is allowed for those two crates only (`deny.toml` exceptions), and its text ships in `apps/barley/assets/licenses/`. The trial is in `sync-spike/REPORT.md`. | The user has neither WebDAV nor Nextcloud and wants sync with nothing else to set up. Per-device files avoid WebDAV's missing locks and lost updates. Encryption makes relays and clouds untrusted carriers (as D8 does for packs). |
| D33 | **Books are converted to Sheaf, never opened as EPUB (2026-12-13, SPEC §14):** general books use a `book` profile (sections in the scheme `book.<name>`, keyed by outline numbers in reading order, titles in a `title` layer, notes as footnotes, Bible references as `ref` spans). `sheaf-epub` (crate `sheaf-import-epub`, also `sheaf import epub`) is a separate command-line converter for Linux, Windows and macOS, never built into Barley. It refuses books locked with DRM, asks for the licence (`--public-domain`, `--personal` for the user's own copy, or an SPDX id), leaves out scripts, styles, images and page numbers, finds Bible references in the text (`sheaf_refs::prose`, KJV numbering, loud and conservative), and makes notes footnotes (EPUB 3 noterefs, Standard Ebooks endnotes, and Project Gutenberg's layouts). Gutenberg's header and licence are dropped, so what remains is the public-domain text. The project library takes only books whose authors, translators and editors all died before 1956 (public domain in most countries, not only the US); `tools/library-books.sh` converts them reproducibly. | The user's choice: a separate tool is more work for a casual user but keeps the app clean and makes clear what is happening. Converting once gives every reader the same verified, signed, searchable file, with references linked to the Bibles, and keeps EPUB's HTML, CSS and scripts out of the app (packs stay untrusted data, D8). |
| D34 | **Notebooks: notes of their own, in notebooks, linked to passages (2026-12-14, Barley user data, notes format 3):** what AndBible calls StudyPads and Blue Letter Bible calls notes, as part of notes (D31 stays: one record for notes, highlights and bookmarks). A note need not be on verses: it has a title and text and is opened from the + button (New note, Open a note) in a tab of its own. Every record is in exactly one **notebook** (a folder); **labels** stay as tags across notebooks. Four default notebooks with fixed ids, renamable but not deletable: Quick notes (new notes), Verse notes (notes on verses), Highlights, Bookmarks. **Plain bookmarks** are records of their own (`bookmark`), with their own notebook, never deleted when a highlight comes off. Any record can be moved to another notebook. A note can be **linked to passages** (`links`): looking up a verse will list the notes linked to it or mentioning it in their text (references are found in the text, never stored as links; only explicit links mark the verse). An **active notebook** (per device) takes new verse notes, highlights and bookmarks while it is set, for sermon preparation. One level of notebooks; no notebooks inside notebooks. Older files are read and converted (each record to the default notebook for its kind). Also: inserting a passage's text into a note, journal notebooks (dated notes), notes in the search everywhere, exporting a notebook as Markdown. On any wide enough window (laptop, tablet, phone held sideways) books and notes can sit beside the Bibles (the start of workspaces). | The user's design (2026-12-14), refined together: notebooks as folders and labels as tags keep one place for each note while letting a theme cut across them; the active notebook gives StudyPads' gathering of verses without a separate feature; marks only for explicit links keep a sermon citing forty verses from cluttering the Bible. Bookmarks apart from highlights was the user's choice. Side by side by width, not by device, was the user's choice. |
| D35 | **Work panes (2026-12-15, the user's design):** beside the main reading area there can be **work panes**, each holding its own tabs (one shown at a time) and working on its own: a Bible there follows the main reading unless unlinked, when it has its own place; a book, commentary, dictionary or note keeps its own position. A tab's hold menu gets **Move to pane** (an existing pane, or a new one); closing a pane moves its tabs back. Limits: **one** work pane on a phone, **four** on a tablet, **no limit** on a computer. Phone or tablet is decided by the screen's smaller side (under 600 dp is a phone, Android's own rule); Android's desktop mode counts as a tablet until Barley can tell it apart. **The split between panes, and between the reading and the word study or commentary panel, can be dragged** to any size (e.g. 75% Bible, 25% word study), remembered per device. **On a computer a work pane can be popped out into a window of its own** (to put it on another display); this needs our Blitz fork to open windows while running (`BlitzApplication::add_window` only opens them at start). Not on Android: winit and android-activity give a native app one window per activity, so pop-out there would need a second activity and native surface, which is left for later. Built in steps: sizes, then panes in one window, then pop-out windows. **Workspaces** (2026-12-18) followed, as **saved layouts** (the user's correction the same day: a layout saved on purpose, not one that keeps changing as it is used): a workspace holds tabs, columns and panes (their sizes, and a pane's own Bible's place) and changes only when saved; opening one sets it out as saved and leaves the place read alone (the app keeps that anyway). | The user doesn't use AndBible's workspaces but wants its independent windows, sized freely, and to spread a study over several displays. Panes came before saved workspaces, which save and restore them. Test build 43 had live workspaces (each kept as it was left, with its own place); the user found that it changed the layout all the time and wanted a template instead. |
| D36 | **Local AI is a source-grounded research assistant (2026-12-17, the user's direction; spike begun 2026-12-18, `ai-spike/REPORT.md`):** like NotebookLM, it answers **only from the user's installed resources** and quotes them; it does not state things from its training as fact. **Barley retrieves, the model writes:** Barley looks up the passage, lexicon entries, the commentary sections keyed to the verses, search and (later) semantic-search hits, and gives the model a small, exact context; on phones Barley does the retrieval itself, since small models call tools unreliably; larger models may call the R1 tools themselves. **Quotes come from the library, never from the model:** the model cites, Barley inserts the real text and shows quotes apart from the model's own words; every citation is resolved and checked, one that does not resolve is shown as an error (D6); sentences with no citation are marked, and a **strict mode** drops them. **Scope** like NotebookLM's sources: this passage, chosen commentaries or books, a notebook (D34), or the whole library; when the sources do not answer, it says so. **Tasks:** questions, and **summaries and outlines** (of a passage, a chapter, a commentary section, a book section, a notebook), study guides and discussion questions built on the deterministic passage-guide data; summaries and outlines are a target of at least the computer tier. **Tiers:** phone (2–4B parameters, a fast choice of about 1.5 GB and a better one up to about 3 GB; first target a phone with 8 GB), laptop (8–14B), workstation (20–30B); Barley recommends one from the device's memory and lets the user choose. **Models** are open weights under OSI licences only (Apache-2.0, MIT; D22), so not Llama or other restricted licences; no Bible-specific fine-tune is used (unknown training data, a fixed theological stance, quoting from memory), the installed commentaries supply the traditions; a later small fine-tune of our own may teach *behaviour* only (use the lookups, cite, keep views apart, say when the library is silent), trained on openly licensed data published with it. **Engine:** llama.cpp through Rust bindings (MIT; a C++ dependency, D4: much faster on ARM CPUs than the pure-Rust candle/mistral.rs, Vulkan GPU, current models), to be confirmed by the spike; CPU and the open Vulkan GPU path only, since the Pixel's Tensor NPU is reachable only through Google's closed runtime (and not at all on the G3). **Distribution:** models are listed in the signed repository (hash, SPDX licence, provenance, memory needed, tier) and kept as plain GGUF files, **verified by hash before the engine reads a byte** (model parsers are attack surface), from any source like packs (D8); how Sheaf lists files that are not SQLite is open (§9). Resources whose permitted uses exclude AI (D7) are never put in a prompt or an index. **Saved chats** go into notebooks and **sync** like notes (D32). **A phone may use a paired computer's model over sync** (built 2026-12-20): `barley/ask/1` on the iroh connection, paired devices only, end-to-end encrypted, on the same network or through the relay chosen for sync. The phone retrieves and checks as always, so every source can be opened on it; the computer only writes, with its own copy of the system prompt (named, never sent), streaming the words back. Text between the user's own devices counts as kept on the device (only `ai-ingest` needed), unless the computer passes it to a server it uses (its Ollama, say): then the phone chooses sources as for a server, and a computer that has switched to a server since refuses a prompt that wasn't. The computer answers only with "Answer my other devices" on, while Barley is open or syncing in the background; never through a service on the internet. (Earlier plan: the laptop retrieving from its own library; changed so the phone never cites what it can't open.) **Speech:** reading aloud stays the system TTS engine (a FOSS neural engine app such as SherpaTTS, not built in: many neural voices need eSpeak NG, GPL-3.0); speaking to it uses the model's own audio input (Gemma 4 E2B/E4B) or whisper.cpp with a small Whisper model, offline. **Internet** is off by default; a web search is asked for each time, shows what will be sent, uses a FOSS backend (e.g. SearXNG, optionally over Orbot), and its results are labelled as not from the library. Research: §3.8. | The user wants a research tool that looks at sources and quotes them, private and offline, on a mid-range phone, with bigger models on bigger devices. Grounding in the user's library with checked citations is what small local models can do well, what no local Bible app does, and what Barley's word-level data makes precise. |
| D37 | **Barley can update itself (2026-12-21), always asking first.** Each release has a small **signed release file** (`crates/barley-release`): version, a build number that only goes up, what is new, and each download's size and SHA-256. Barley verifies it, refuses the same or an older build, checks the download against it, then installs. **A key of its own:** the file is signed by a key a root certified for `release` (SPEC §9.2). A key the user added directly never counts, nor does a certificate that also names another role, nor a root the user added: only a root Barley was shipped with. The device's revocations still apply. **Checking** is a button, plus an automatic check only for those who turn it on, since each check shows the server the device's internet address; it follows the Tor setting. **From a file too:** a USB stick or another person's copy goes through the same checks. Can be left out at build time, for F-Droid and Linux distributions. | On Linux that signature is all that stands between a false update and the user's computer (Android also checks the APK's own key), so it must not rest on keys that sign books or on people the user reads. No dates are checked (as in SPEC §9.2): devices may be offline for years. **Steps:** 1. the role, the release file and its tool, and the ceremony guide (done 2026-12-21); 2. Linux: check, download, swap the program keeping the old one, restart (done 2026-12-21): the new program must say which build it is before it is put in place, and one that twice doesn't get through its start is swapped back for the old one; 3. Android: `versionCode` from the build number, the system installer (done 2026-12-21): Barley checks the APK (the signed hash, that it is Barley, its build) and hands it to Android's installer, which asks the user and accepts only the same app key; the permission to install apps is asked for before the download, and is left out with the rest by `release-apk.sh --no-self-update`; 4. updating from a file (done 2026-12-21): the release file and the download are chosen together, checked the same way in Barley's own copy, and nothing is fetched; and the automatic check runs once a day while Barley is open, said in a bar that stays until answered; later, from one's own paired devices. |
| D38 | **Versions are 1.0, 1.1, 1.2, … (2026-12-22).** The first official release is 1.0; each release after it adds .1, and a major change goes to the next whole number (2.0). The build number (D37) goes up separately with every build, test ones included. | The user's choice: short numbers people can say. Cargo needs three parts, so `Cargo.toml` says `1.1.0` and Barley shows `1.1` (`update::version()`); the tag, the download names, the release file and `--build-info` all say `1.1`, since an update is refused if the new program's answer differs from its release file. | `apps/barley/Cargo.toml`, `update::version()`, the release scripts. |
| D39 | **Linux gets a Debian package and Windows a setup program (2026-12-22).** Beside the tarball, `release-linux.sh` makes a `.deb` (install and uninstall from the system's software installer, no command line), and `release-windows.sh` a Windows setup (per user, no administrator rights; uninstalled from Settings › Apps). Each updates the way it was installed: the `.deb` and the setup are checked by Barley (the signed hash; for the `.deb` also its name, version and the program in it, run once) and handed to the system's installer or run, never installed quietly. **2026-12-23:** the `.deb` is installed with `pkexec apt-get install` (the system asks for the password), as COSMIC Store showed the newer package as installed with only Uninstall; the software installer is used only without `pkexec`. | The user asked for installing and uninstalling without a command line, and for Windows. A `.deb` installs into system folders Barley can't write, so, as on Android, the system installs it. Windows is cross-compiled on Linux with free tools (llvm-mingw, NSIS), keeping D22. Not yet: a Flatpak on Flathub, a code-signing certificate for Windows (SmartScreen warns), the local model on Windows, and builds for older glibc. | `tools/release-linux.sh`, `tools/release-windows.sh`, `apps/barley/windows/`, `update::Kind`. |
| D40 | **Betas (2026-12-22).** A beta is an ordinary build, signed with the project's keys, published as a GitHub pre-release under its final tag (`v1.1`), with its release file also in the pre-release `beta-updates`. Settings › Updates has "Offer beta versions too" (off): then Barley reads both files and offers the newer build, labelled beta unless it is also the latest release. When the beta is good, the pre-release is made the latest release on GitHub, unchanged: nothing is rebuilt or signed again. A beta that needs mending is replaced by the next build (the pre-release and its tag are deleted and published again). | The user's choice: try a release on their devices before everyone gets it, and release it without a rebuild. A release file that is there but fails its checks is always reported; only an address that can't be reached is passed over when the other answers. | `update::look`, `Prefs::beta`, CLAUDE.md "Publish a beta". |
| D41 | **Websites: barleybible.org and sheafpack.org (2026-12-22).** The project owns barleybible.org/.com and sheafpack.org/.com; the `.org` names are primary and the `.com` names (and `www.`) redirect to them with a 301. Each site is a small static Astro site in its own repository (`Barley-Bible/website`, `sheafpack/website`; working copies in `~/src/barleybible.org` and `~/src/sheafpack.org`), hosted free on Cloudflare as a Worker's static files (`wrangler.jsonc`, no Worker script; Cloudflare's Create button now makes Workers, and static requests are free and unlimited), built on every push to `main`. Simple edits (news, pages, the home page, the download page's version) go through Sveltia CMS at `/admin/`, which commits to the repository; it signs in with a GitHub fine-grained token limited to that repository (Contents read and write), so no auth server is needed, and its script is pinned to one version with its SHA-384 (`scripts/update-sveltia.sh`). Downloads stay on GitHub Releases (D25); the download page builds their names from the version and build number. No analytics, cookies or third-party fonts (D22). Each setup is in the site's README. | Separate repositories keep Sheaf's site app-neutral and keep CMS commits out of the code history. Cloudflare serves static files free with no bandwidth limit and handles the redirects and certificates. Sveltia is FOSS (MIT), keeps content as Markdown and YAML in git, and its token sign-in avoids running anything; a GitHub sign-in button (a free Cloudflare Worker) can be added later. |
| D42 | **Sheaf Converter, a window for converting one's own files (2026-12-23):** `sheaf-convert`, its own repository beside `sheaf-import-sword` (MIT OR Apache-2.0), one portable program for Linux and Windows (no installing: unpack and run). It converts EPUB books (`sheaf-import-epub`), SWORD Bibles, commentaries and dictionaries (`sheaf-import-sword`; as a `.zip` or a folder, and the SWORD library Xiphos or BibleTime keep, if found), USFM Bibles (a folder or eBible.org's `.zip`) and CCEL ThML commentaries, several at once, by drag and drop or the system's file dialog. **The licence is never guessed:** each item needs a choice: the licence a SWORD module states plainly, public domain, "my own copy, for my own reading" (`LicenseRef-personal-copy`, `display` only, as `sheaf-epub --personal`), or an SPDX id with what it allows. Books with DRM and encrypted modules are refused when added. Each file is written under a temporary name, opened with `sheaf_core` (hardened) and validated, and only then given its name; a failure leaves nothing behind. UI: egui/eframe (pure Rust, wgpu; a driver that can't draw one way gets the next on a restart: DX12, Vulkan, OpenGL), bundled Noto fonts (OFL; egui's own fonts include the Ubuntu Font Licence, not OSI- or FSF-approved, so they are left out), native dialogs through `rfd` (Windows' own; on Linux the desktop portal, no GTK). Original-language data (OSHB, TAGNT, the BSB, STEPBible lexicons) stays in the `sheaf` tool: it is for building the project library, and Barley users get it from there. **0.2:** a book's sections can be left out (ticked in its contents; what's left keeps a sound outline), and its authors, translators and year corrected; a new Bible's verse numbering is checked after converting (`sheaf_core::bible::verse_shift`, the conformance tool's check, moved into the library) against a Bible in the same language from Barley's library (the KJV or BSB first) or a file the user picks, and verses that fit a neighbour better are a warning. The window tells users to look in Barley's library first: what's there is converted with more care. The library's book-specific work (dropping Strong's numbers from a Bible, the CCEL corrections) stays out. **0.3: an Android app** (`org.sheafpack.convert`, Android 8+), the same window in a phone layout, **signed with Barley's key** (the user's choice). A NativeActivity, as Barley; no permissions, no AndroidX, built without Gradle (`tools/release-apk.sh`: javac, d8, aapt2, apksigner). Files come through Android's picker or "Share" and are copied into the app's storage; a finished file goes to Barley by **Send to Barley** (a share to Barley's own-file flow, through a small read-only provider) or **Save a copy**. OpenGL ES (glow), not Vulkan, because of the Mali Vulkan crash seen with Barley. A small Java view gives the keyboard a real text connection, since a NativeActivity alone loses letters without a key of their own (é, Hebrew, Greek). No screen reader support yet: egui offers it on Android only with GameActivity. **0.3.1:** the verse check also takes a Bible's `.sheafpack` downloaded from the project library, verified against the project's root key built into the converter (Barley's `TRUST` line) and rebuilt with `sheaf_pack::install`; packs signed by anyone else, and unsigned ones, are refused. The library's web page (`tools/library-page.py`, written by `publish-library.sh`) lists every resource with a download link, `root.pub` and its fingerprint, for people who want one file without Barley. **0.3.2:** a SWORD module's title and short name can be changed (its id and language stay CrossWire's). A Bible's Strong's numbers are checked against a signed tagged Bible, the BSB first (`sheaf_core::bible::strongs_check`, any language): numbers mostly not in the same verse of the reference in more than 1% of verses, Hebrew numbers in the New Testament, or numbers on neighbouring words are a warning. Measured against the BSB: sound Bibles 0.2–0.8% of verses, CrossWire's ASV and Darby and eBible's WEB about 4% (the Psalms; the library already leaves those numbers out). **0.3.3:** numbers are compared by family (`strongs_family`: classic Strong's inflected forms such as G5209 with the dictionary form G4771, and each language's number words, since the BSB gives a numeral one number), checked verse by verse on a user's SWORD ESV against its module and the BSB; and numbers a SWORD module puts on punctuation alone go to the next word instead of being lost. **0.3.4:** the Bible the Strong's numbers are checked against can be chosen (the BSB by default, another signed tagged Bible, or none; the BSB measured better than the KJV for the ESV, the KJV better only for KJV-family texts), and the check never changes a number; nothing is left out without being listed (`sheaf-import-sword` now reports introduction text outside a heading, generated titles and figures, which it had dropped silently); "Save the report…" saves the whole report as text, the screen showing its first 40 lines. **0.4:** what it converts is saved as a pack by default (D28 as changed: no signature, added in Barley 1.5+ as the user's own file), or as a `.sheaf` file ("Save as"). Each pack is unpacked, rebuilt and validated as Barley will do before it is given its name. Packing uses C zstd at level 19 (D4; the KJV packs in 3.5 s on a computer). A pack made here can be the verse check's reference for the next items, unpacked beside the new file for the check and then removed. **0.4.1:** a `<w>` a SWORD module leaves open (a user's NASB: 26 places) no longer numbers every word after it. `sheaf-import-sword` ends it where the next `<w>` begins or with its verse, and reports each repair as mended. That NASB went from 3.2 million Strong's numbers and 16.7% of verses agreeing poorly with the BSB to 700,000 and 12 verses, each explained by translation, edition or verse-division differences. **0.4.2 (2026-12-25):** a SWORD module's resource id can be changed, because Barley keeps one resource per id and two editions can share a module name (CrossWire's NASB 1995 and 2020 are both `org.crosswire.nasb`). A `<q>` or `<transChange>` left open now ends with its verse: the same NASB's red letters ran from Matthew 9 to Revelation (42 places), and one run of italics from Mark 10:33. A verse whose entry is empty while its text begins the next entry (that NASB: 2 Chr 6:41, Isa 37:15) goes back only on the module's own evidence, and is otherwise left empty (D6). The evidence is a note marked with the empty verse's `osisID`, split at the one line mark between its notes and the next verse's, or one `<w>` opened twice in a row, which in that module occurs only at those two joins. No other module tested moves a verse. | The user wants people with their own DRM-free resources to bring them into Barley without a command line. It is separate from Barley (D33: the app never opens EPUBs or other sources itself) and from Sheaf (D27: Sheaf may not include the SWORD converter); `--no-default-features` builds it without SWORD, so it can follow if that repository is ever relicensed. egui rather than Dioxus and Blitz: a small form needs no HTML layout, and egui gives a single small program with native dialogs on both systems. |
| D43 | **Pictures in resources (2026-12-26).** Illustrations, maps, charts, facsimiles and covers are stored in the resource itself, in the optional table `sheaf_media` (`spec/schema/sheaf-0.3-media.sql`, SPEC §15), which a file has only when it holds pictures. Only PNG and JPEG, at most 8192 pixels a side, 32 Mi pixels and 16 MiB each; importers convert GIF, SVG and PDF. A picture's type and size must match its own header (checked by `sheaf validate`, at install and before a reader decodes it). The `span-attr` layer `figure` places a picture in text, its tokens being the caption (or the alt text), so text-only readers still show something; `resource.cover` names a cover. Installers create the table from its reference DDL only when a pack holds it, so packs without pictures rebuild to the same bytes (checked: all 80 packs of the project library install unchanged). Barley shows a picture before its caption, at most 1200 pixels a side in the text, a book's cover above its contents, and the picture full screen on a tap, a second tap enlarging it to move about (`apps/barley/src/app/pictures.rs`); pictures reach Blitz as `data:` URLs, and nothing is fetched. | The user wants pictures and maps, and wants back those the importers dropped (EPUB illustrations and covers, Barnes's two family trees, Tyndale's maps). One file stays one offline resource, which matters to the users in closed countries. Raster only, because SVG and PDF can hold scripts and links and need a large renderer in every reader. An optional table rather than a new schema version, so nothing already published changes; older installers refuse a pack with pictures ("unknown table") rather than install it without them. | `sheaf_core::media`, SPEC §15. |
| D44 | **Sheaf loses nothing (2026-12-26).** A resource in Sheaf holds everything its source and other formats hold, in a form at least as good; nothing is left out quietly. Importers name every field of a structured source and refuse unknown ones (the UBS importer: `deny_unknown_fields`, and fields that have always been empty fail the import if filled); anything still left out is counted and reported by kind, and said in `license.notes` when it matters. Where the format can't hold something, the format is extended (with SPEC and this log), rather than the content dropped. **Done:** the UBS dictionaries keep every field (inflections, word formation, other spellings, sub-meanings, derived domains, valencies, links to UBS's handbooks and SAHD, the Septuagint and Aramaic marks, authors, editing dates, meaning ids, the positions of cited words; packs about a fifth larger); SPEC §11 gains `lemma.alt`, `inflection`, `author`, `contributor`, `meaning.id` and `domain.source`, and says sources' own layers carry their prefix (`ubs.*`). USFM notes in headings (psalm titles: WEB 5, Darby 1), which had been run into the heading's text, are kept with their heading (`heading.footnote`, SPEC §6; Barley shows them under the title), and skipped character styles are counted. EPUB ordered lists keep their numbers (Pilgrim's Progress, 62 items), formulas their text form, and sound, video and embedded objects are counted. **Next, proposed:** tables (Tyndale's charts, about 90 tables in the library's books, ThML `td`), Bible book titles and introductions (USFM `\mt`, `\ip`: ASV, WEB, RV; SWORD introductions), and printed page numbers (EPUB page breaks, ThML `pb`). | The user: a format should be able to handle everything other formats do, and better; losing data makes no sense. Audit (2026-12-26): UBS ignored about a dozen fields, USFM garbled psalm-title notes, EPUB dropped list numbers without saying so. |
- ed25519 signatures over a manifest that carries the payload SHA-256; multiple signers allowed (publisher plus endorsers).
- Text trust stores with revocation; `sequence` numbers block rollback.
- Installers verify before parsing and **never execute SQL from a pack**: they rebuild from the reference schema, then prove the result by content hash.
- Packing is reproducible, so anyone can rebuild from public sources and compare `content_sha256`. | Users in closed contexts need certainty that the text wasn't manipulated and that a file can't attack their device. Attacks tested and refused: altered text or manifest, re-signing with another key, truncation, unknown tables, SQL injection via column names, a decompression bomb, a revoked key, rollback. |

---

## 3. Research summary

### 3.1 Existing open-source tools (as of Nov 2026)

| Tool | Platforms | Stack | Notes |
|---|---|---|---|
| AndBible | Android | Kotlin + JSword | The best open-source Bible app on Android. Offline, Strong's/morph, notes, sync. |
| BibleTime / Xiphos | Linux, Windows | C++ (Qt / GTK) + SWORD | Mature desktop SWORD front ends. They share modules with AndBible. |
| Ezra Bible App | Linux, Windows, macOS, Android | Electron + Cordova + node-sword-interface | The only single codebase that covers Android and Linux. GPLv2. Some AUR builds have had library-linking issues. |
| STEP Bible | Web / desktop | Java + JSword | Tyndale House. Strong research data (STEPBible-Data). |

**Practical setup today:** AndBible (Android) + BibleTime (Linux), sharing SWORD modules.

### 3.2 Rust ecosystem

- **rsword_chirho**: a pure-Rust SWORD port (GPL-2.0-or-later, so its code can't be used here, D16).
- **codex_lux_chirho**: a Slint app built on it.
- **yarda-studio/desktop**: Tauri 2. Partial SWORD reader (RawText and zText only). Desktop only.
- **KJV-Interlinear**: moved from egui to Tauri 2 for desktop and mobile. Uses bundled data, not modules.
- I found no Rust crates for e-Sword, MySword, theWord or Zefania formats.
- Reference parsers exist (`bibleref`, `bible-reference-rs`) but are unrelated to module formats.

### 3.3 Is SWORD a good format? No, but its ecosystem is valuable.

Strengths: decades of content, a simple repository protocol, and four independent implementations (C++, Java, Python, Rust).

Weaknesses:
- **1990s design.** Multi-file binary layout, fixed-width indexes, split per testament, block compression. It is opaque without a SWORD library.
- **It stores pages of text, not data.** Strong's and morph sit inline as markup attributes, so you must parse every verse to query them.
- **Three inconsistent markups:** OSIS, ThML and GBF.
- **Only four resource types:** Bible, commentary, lexicon and genbook. There is no home for cross-refs, entities, syntax, alignments, maps or plans.
- **No stable sub-verse addressing.** You can't anchor to "word 3 of John 3:16" across editions.
- **Versification support was added later.** Content is positional per versification.
- **No standard for user data.** Notes and highlights differ in every app.

### 3.4 Lessons for reading SWORD modules

- Check against real modules and reference tools, not only round trips of our own output.
- Versification is the main risk: a table that differs slightly returns the wrong verse with no error (D6).
- Lexicon keys come in several forms (`H430`, `00430`), and all must be found.

### 3.5 How existing apps render text (Nov 2026)

| App | Rendering |
|---|---|
| Logos | Mostly native desktop UI, plus a growing set of panels rendered by **Chromium Embedded Framework (CEF)** and shared with the Logos web app (Factbook, Notes, Home; a 2026 user report also mentions Resource panels and the Sermon Editor). The web app is HTML. |
| AndBible | Kotlin native shell. Bible text is rendered by a **Vue.js app in an Android WebView**. |
| Xiphos | **WebKitGTK**. A 2024 blank-text bug needed `WEBKIT_DISABLE_COMPOSITING_MODE=1`. |
| BibleTime | Qt, historically with **HTML display templates**. The current display technology (QtWebEngine vs QML) was not verified. |
| Ezra Bible App | Electron (Chromium) on desktop, a Cordova WebView on Android. |
| STEP Bible | Browser. |

**Takeaway:** every serious Bible app renders Scripture with an HTML engine. The reasons:
- Hebrew with vowel points and cantillation
- polytonic Greek
- mixed right-to-left and left-to-right text
- stacked interlinears
- footnotes and reflow
- selection and copy
- module-supplied CSS

This strengthens the leaning toward **Tauri 2**. Linux uses WebKitGTK, the same engine as Xiphos, and Linux WebKitGTK quality is the known weak spot. Android uses the system WebView (Chromium).

Mitigation: the Rust core produces a semantic render tree (HTML/AST), so a native renderer (e.g. Slint/egui with parley or cosmic-text shaping) could replace the webview later without touching the core.

**Bundled Rust rendering options**, which give the same output on every OS (researched 2026-11-29):

| Option | What it is | Status | Fit |
|---|---|---|---|
| **Blitz** (DioxusLabs) | A lightweight HTML/CSS engine with no JS. It combines Stylo (Firefox's CSS engine), Taffy (layout), Parley (text) and html5ever, and powers **Dioxus Native**. | 0.3.0-beta.2. Builds exist for Linux, Windows, macOS and Android. | **Best fit.** We generate the markup, and Scripture text doesn't need JS. Gaps to test: text selection, accessibility, maturity. |
| **Servo** | A full embeddable web engine in Rust (Linux Foundation). | Monthly releases, pre-1.0. Official Android `.aar` is about 38 MB. Embedding API still changing. | One engine on every OS, but heavier, and the API is still moving. |
| **Native toolkit + Rust text stack** | **Parley** (rich text layout; shaping via **HarfRust**, the official Rust port of HarfBuzz; bidi via ICU4X) or **cosmic-text**, under Xilem/Masonry, iced, Slint or egui. | Parley 0.11. Bidi work is still funded and in progress. | Most control and consistency, but we would have to build interlinear layout, selection and footnotes ourselves. |

Consistency across OSes is mostly about **fonts**. Always bundle OFL-licensed fonts (e.g. Ezra SIL, Gentium Plus, Noto Serif Hebrew/Greek), whatever the engine.

### 3.6 Blitz rendering spike (2026-11-29, full report: `blitz-spike/REPORT.md`)
Blitz pinned at `c3b584e` (0.3.0-beta.6). Rendered headlessly with the CPU renderer and compared against Firefox. Fonts: Ezra SIL, Gentium and Noto Serif Hebrew (all OFL).
- **Pass:**
  - Hebrew with points and cantillation (RTL, justified, maqaf).
  - Polytonic Greek, including decomposed (NFD) input.
  - Interlinear flex and inline-block cards in RTL and LTR, with wrapping. Practically pixel-identical to Firefox.
  - Footnotes, red letters, headings and poetry hanging indents.
  - Font fallback.
  - Psalm 119: about 22 ms to parse, about 6 ms for layout, about 42 ms for a full CPU raster.
- **Partial:** inline `dir=rtl` spans are not bidi-isolated. `<bdi>`, `<bdo>` and `unicode-bidi` are unsupported.
- **Fail:** CSS `ruby`.
- **Gaps:**
  - Padding and margin on inline spans are not applied.
  - No synthetic bold.
  - Line height is slightly uneven around superscripts.
- **Not tested:** selection and copy across mixed RTL/LTR text, scrolling, link clicks, Android (an `apps/browser` Android path exists, but roadmap #119 shows Android only partly done).
- **Accessibility:** AccessKit exposes only a basic tree (#262, #1498, #1499).

**Rules for our HTML generator, while targeting Blitz:**
- Emit explicit Unicode isolates (RLI/FSI…PDI) around mixed-direction runs.
- Never use `ruby`; use flex cards instead.
- Don't depend on inline padding or margin.
- Bundle regular, bold and italic font faces.

**Found while building Barley (2026-11-30):**
- `scroll_into_view` only scrolls the root viewport, never an inner scrolling element. Barley scrolls its reader pane by measured offset instead.
- `mounted` handlers run before layout, so measurements there are zero. Barley waits for layout with a short timed retry.
- Input `placeholder` text is not drawn. Barley labels fields with buttons.
- Inline spans have no layout box (zero rect), though hit-testing the text reaches them, so real taps work. Headless tests tap block-level elements (interlinear cards) or coordinates.
- `flex: 1 1 18em` sized columns by content; explicit `flex-basis: 0` with `min-width` gives equal, wrapping columns.
- Inline hit-testing resolves to the wrong `<span>` in a paragraph broken by many `<br>` elements, so taps on links went to plain text. Barley renders each line as its own block instead.

**Next validation:** an Android build on a device (selection, IME, scrolling), and interactive selection and copy across mixed RTL/LTR text on desktop.

### 3.7 Prior art and standards to reuse (verify current state before committing)

- **Scripture Burrito**: packaging and metadata used by Bible societies and translation organisations.
- **USFM / USX / USJ**: translation-world text formats. USJ is a candidate for our rich-text body.
- **OSIS book IDs / USFM book codes**: canonical book identifiers.
- **Text-Fabric (ETCBC), Macula (Clear Bible), STEPBible-Data**: word-level data models with stable word IDs.
- **Clear Bible alignments**: open translation-to-source word alignments.
- **F-Droid repo format**: signed index, mirrors, Tor and nearby swap.
- **Bible Multi Converter** (Java): a reference for parsing many legacy formats.

### 3.8 Local AI (2026-12-17, for D36)

- **Models (open weights, Apache-2.0):** Gemma 4 (Apache-2.0 since its April 2026 release; E2B and E4B are made for phones and take audio input for speech recognition), Qwen 3.5 small sizes, Ministral 3 3B, SmolLM3 3B (fully open training). Excluded by licence: Llama, older Gemma terms, Liquid LFM. Model cards and sizes must be checked again when the spike starts.
- **A phone with 8 GB (Tensor G3):** a 2–4B model at 4-bit fits. Published figures for Tensor-class phones (llama.cpp, CPU): about 10–12 tokens/s writing for a 3B model, about 50–80 tokens/s reading the prompt, so 1,500 tokens of excerpts take 20–30 s before the first word: retrieval must be precise. The Tensor NPU is not open to other apps (LiteRT lists Pixel as "coming soon"; a Tensor SDK beta is reported only for the Pixel 10's G5) and its runtime is closed (D22). Android may kill a backgrounded app holding a large model: unload it in the background.
- **Bible apps with local AI (late 2026, from their own listings):** Iam (Android, "Scribe", 230–810 MB model download), Miktam Bible (Android, SmolLM2-135M through llama.cpp), FaithZap and World English Bible OfflineAI (iOS, the latter Apple's built-in model), Theodia (any OpenAI-compatible server). Barley's aim is different: answers from the installed commentaries and lexicons, with checked citations.
- **Bible-specific models** (such as GemmaBible and Reformed-Christian-Bible-Expert-12B) exist. None is used: Barley works from the reader's own sources with general open models (D36).
- **NotebookLM** is the model for the experience (answers only from chosen sources, every claim cited); it puts whole sources into a very large context, which a phone cannot (2,000–4,000 tokens per question is realistic), so Barley's retrieval does that work.

---

## 4. Format specification outline

### 4.1 Container & package
- Each resource is one SQLite file. A package is the SQLite file(s) plus a **Scripture Burrito** manifest, signatures and checksums.
- Required metadata:
  - stable resource ID and semantic version
  - languages (BCP-47) and script/direction
  - SPDX license and a *permitted-uses* field
  - provenance (source URL, converter and version, source hash)
  - the profiles and layers present
- `PRAGMA application_id` and `user_version` identify the format and schema version.
- Mandatory read-only compatibility: unknown tables and layers must be ignorable.

### 4.2 Reference systems
- Pluggable reference schemes, each with an ID: e.g. `bible.kjv`, `bible.lxx`, `bible.vulg`, `bible.catholic`, `josephus.ant`, `philo`, `apfathers`, `dss`, `mishnah`, `page.<edition>`.
- **Versification mapping tables** between Bible schemes, sourced from the canonical SWORD and CrossWire data (licence check in §9) and validated against `diatheke`.
- Ranges, discontiguous references, and parsing and formatting in multiple languages.

### 4.3 Core text model
- **Tokens (words)** with stable IDs that are edition-scoped and deterministic for published texts, e.g. `{edition}:{book}{chapter}{verse}{word}` in Macula style. For drafts, IDs are insertion-friendly, or anchors attach to the *source* tokens via alignment (D9).
- Tokens carry surface text, normalised forms for search (diacritics and accents stripped), and trailing punctuation and whitespace.
- **Structure layer:** books, chapters, verses, paragraphs, sections, poetry lines, speeches (red letter), headings.
- **Rich text:** one defined markup (USJ or a constrained AST). It must cover footnotes, tables, images, lists, inline language tags and bidirectional text. No OSIS/ThML/GBF in the native format; those are converted on import.

### 4.4 Annotation layers (all span-based, all optional)

| Layer | Capability |
|---|---|
| Lemma, Strong's / extended Strong's, morphology (with a **crosswalk** between Robinson, OSHB, Macula and other code systems) | Morph search, Exegetical Guide |
| Glosses (multi-language) | Interlinear |
| **Alignment** (translation token to source token, many-to-many) | Reverse interlinear, Bible Word Study |
| **Syntax trees** (constituency and dependency) | Syntax search (Lexham, Cascadia, OpenText-class) |
| **Discourse** annotations | Lexham Discourse-class |
| **Word senses** (sense IDs plus a sense hierarchy) | Bible Sense Lexicon-class |
| Semantic domains (Louw–Nida-style) | Domain search |
| **Textual apparatus** (variation units, multiple readings, witnesses, sigla) | NA28 / SBLGNT apparatus |
| Named-entity mentions (pointing at entity datasets) | Factbook linking |
| Cross-references (weighted, typed) | TSK, Cross-references |
| **Print-page milestones** (`page.<edition>`) | Academic citation |
| Media sync (time spans to tokens/verses) | Audio Bibles, video courses |
| Translation status, back-translation, checking notes | Translation workflows (D9) |

### 4.5 Resource profiles
Each profile defines required and optional tables. Apps advertise which profiles they support.
- `bible`: a translation or original-language text.
- `commentary`: entries anchored to reference ranges. Specified in SPEC §12 (D29), without the "nearest preceding entry" rule first planned here.
- `lexicon`: entries keyed by lemma and *multiple ID systems*, with a crosswalk table (Strong's, extended Strong's, Louw–Nida, edition-specific keys) and sense structure.
- `dictionary` / `encyclopedia`: headword articles with entity links.
- `book`: general books and monographs, with a tree TOC, page milestones and arbitrary reference-scheme links.
- `dataset`: entities (people, places, events, topics), timelines, geography (coordinates and geometry), graphs.
- `media`: images, maps, audio and video, with time and region anchors.
- `plan`: reading plans and devotionals.
- `index-pack`: search and embedding indexes (D13), detachable from content.
- `userdata`: notes, highlights, tags, clippings, sermon and study documents (§4.7).

### 4.6 Links between resources
- Generic link targets: `(resource-id?, reference-scheme, reference)` or `(resource-id, token-range)`.
- Links resolve against whichever resources are installed ("open in preferred Bible").
- A "cited by" reverse index is computed locally.

### 4.7 User data
- A separate, syncable format whose anchors are independent of any one translation: a reference plus an optional source-token range plus a text-quote fallback.
- Designed for CRDT sync (candidates: Automerge or Yrs, both Rust) across devices, with no mandatory cloud.
- Anchors must be *migrated* when a resource version changes (D5 and §4.1 versioning).

### 4.8 Search
- **In-file FTS5** over normalised text, so any app in any language gets search for free.
- The Rust app may build a local Tantivy index for advanced queries.
- Search over morph and syntax layers is a structured query API in the library, not a format feature.

### 4.9 AI support (D13)
- Chunk tables map every chunk to exact token and reference ranges.
- Embedding index packs record model ID, dimension and hash, and use sqlite-vec.
- The license *permitted-uses* field gates AI ingestion.
- A plain-text rendering for LLM context.

### 4.10 Optional encryption (D12)
- Per-resource content encryption, with the key delivered out of band and the manifest stating that the resource is encrypted.
- Metadata stays readable.
- Design is still to settle (§9).

---

## 5. Distribution & security (D8)
- **Repo:** static files: a signed index (JSON), content-addressed packages and detached signatures. It can be hosted on any CDN, object storage or GitHub Pages.
- **Trust:** ed25519 publisher keys, with key rotation and revocation, and a client trust store. Verification never depends on the transport.
- **Transports:**
  - HTTPS (default)
  - mirrors
  - Tor and onion services (`arti`)
  - DNS-over-HTTPS and Encrypted Client Hello where available
  - local files (USB/SD)
  - nearby device-to-device swap
  - BitTorrent and IPFS (optional)
- **Privacy:** download the whole index rather than querying per resource. No telemetry.
- **On-device:** app lock, optional encrypted local storage, discreet mode (app concerns, planned from the start).

---

## 6. Converters (importers)

**Rule (D15):** every importer records SPDX license and provenance, and refuses content whose license is unknown. Licenses below are *believed*. **Verify each one before importing.**

### Priority 1: foundation
| Source | Format | Content | License (verify) |
|---|---|---|---|
| CrossWire SWORD repos | SWORD (zText, RawText, zCom, RawCom, zLD, RawLD, RawGenBook; OSIS, ThML, GBF, TEI) | Hundreds of Bibles, commentaries, lexicons, books | Per module (`DistributionLicense` in `.conf`) |
| STEPBible-Data (Tyndale House) | TSV | TAHOT/TAGNT tagged originals, TBESH/TBESG lexicons, TIPNR proper names, versification data | CC BY 4.0 |
| Macula Greek / Hebrew (Clear Bible) | XML/TSV | Syntax trees, word IDs, glosses, semantic data | CC BY 4.0 |
| OSHB / MorphHB | OSIS XML | WLC Hebrew with lemma and morph | WLC PD; morph CC BY 4.0 |
| SBLGNT (+ apparatus) | Text/XML | Greek NT | CC BY 4.0 |
| eBible.org | USFM / USX | Over 1,000 open translations | Per translation |
| Berean Standard Bible (+ interlinear data) | Various | English translation and tables | Public domain (since 2023) |

### Priority 2: study depth
| Source | Content | License (verify) |
|---|---|---|
| unfoldingWord / Door43 | ULT, UST, UHB, UGNT, translationNotes/Words/Questions, alignments | CC BY-SA 4.0 |
| Clear Bible alignments | Translation-to-source alignments | Per dataset |
| OpenBible.info | Cross-references, Bible geography and geocoding | CC BY |
| Theographic | People, places, events, relationships | CC BY-SA |
| UBS open-licence dictionaries (ubsicap/ubs-open-license) | Greek NT and Hebrew dictionaries with semantic domains (Louw–Nida for Greek); imported 2026-12-26 by `sheaf-import-ubs` | CC BY-SA 4.0 |
| Tyndale Open Study Notes / Open Bible Dictionary | Study notes and dictionary; converted 2026-12-26 by `sheaf import tyndale` (notes as a commentary, dictionary as a dictionary; the dictionary's pictures aren't in the package, its maps are PDF and left out) | CC BY-SA 4.0 (verified in each package's README) |
| CCEL | ThML classics: Calvin, Henry, Spurgeon, church fathers… | Underlying works PD. Check CCEL's own terms for the files. |
| Public-domain lexicons and dictionaries | BDB, Thayer, Abbott-Smith, Dodson, LSJ (Perseus), Easton, Smith, ISBE, Nave's | PD (Perseus files: CC BY-SA) |
| Perseus / Scaife, First1KGreek, Open Greek & Latin | Josephus, Philo, Apostolic Fathers, Greek and Latin texts | CC BY-SA |
| Project Gutenberg / Internet Archive | PD books and commentaries | PD (check per item) |
| Wikidata | Entity identifiers and links for datasets | CC0 |

### Priority 3: legacy and user formats
| Source | Notes |
|---|---|
| Zefania XML | Common legacy format |
| MySword / MyBible / e-Sword (SQLite-based); theWord (text) | **Only with a verified license.** The licence of many circulating modules can't be verified. |
| USFM/USJ drafts (translation teams) | The D9 compiler |
| **Logos user-data exports** (notes, highlights, documents) | The user's own data only. Find out which export formats Logos offers. **No resource conversion (D10).** |

### Exporters
- **SWORD export**, so legacy apps (AndBible, BibleTime, Xiphos, Ezra) can use new content.
- USFM/USX export for Bible texts.
- Plain text, HTML and EPUB for books.

---

## 7. Software architecture (Rust workspace, planned)

```
crates/
  fmt-core        schema, profiles, reader/writer, validation (rusqlite now, Turso later)
  fmt-refs        reference schemes, parsing/formatting, versification mapping
  fmt-text        token model, rich-text AST (USJ), normalisation
  fmt-layers      annotation layer APIs: morph, syntax, alignment, apparatus, senses…
  fmt-search      FTS5 query layer, optional Tantivy, structured morph/syntax queries
  fmt-pack        Scripture Burrito manifests, signing (ed25519), content addressing
  fmt-repo        repo index generation, mirroring, client (HTTPS/Tor/local/swap)
  fmt-userdata    anchors, CRDT sync, anchor migration
  fmt-ai          chunking, embedding index packs, MCP tool server
  (import-sword   separate repository: sheafpack/sheaf-import-sword, D27)
  (sheaf-convert  separate repository: a window for converting one's own files, D42)
  import-usfm     USFM/USX/USJ
  import-stepbible, import-macula, import-oshb, import-thml, import-zefania, import-mysword, …
  export-sword, export-usfm
  bindings        C ABI, UniFFI (Kotlin/Swift), WASM, PyO3
  cli             read / search / convert / validate / pack / repo (diatheke-like)
conformance/      real-module test corpus + golden outputs from diatheke/JSword
apps/             reference apps (§8)
```

Engineering rules:
- **Conformance tests are built from real data compared against reference tools.** Lesson from §3.4.
- Errors must be loud. Never silently return a fallback verse.
- Every crate must cross-compile for `aarch64-linux-android` in CI from the start.
- Keep C dependencies documented, and minimal per D4.

---

## 8. Roadmap

Phases overlap. Each one has exit criteria.

**Phase 0: Spec draft and spikes**
- Draft schema v0 for the `bible`, `lexicon` and `commentary` profiles, plus tokens, references and core layers.
- Spike: KJV with Strong's and morph from STEPBible and OSHB into the format, then query "all occurrences of H430".
- Spike: UI toolkit evaluation (§9). Render Hebrew with vowel points and cantillation, Greek with accents, RTL/LTR interlinear, and footnotes on Linux and Android.
- *Exit:* round trip of one Bible with morph and alignments. Toolkit decision made.

**Phase 0 progress (2026-11-29)**
- Done:
  - Toolkit decision (D19).
  - Sheaf draft 0.1: `spec/SPEC.md` and `spec/schema/sheaf-0.1.sql`.
  - Rust workspace with crates `sheaf-refs`, `sheaf-core`, `sheaf-import-oshb` and `sheaf-cli` (binary `sheaf`).
- OSHB import, from morphhb commit `db6c5c9`:
  - All 39 books: 23,213 verses, 305,507 main tokens plus 1,278 qere tokens, which equals the source's 306,785 `<w>` elements.
  - 1,260 ketiv/qere readings and 1,978 WLC→KJV mapping rows.
  - Takes 8.8 s and passes `sheaf validate`.
- Queries:
  - `find H430` gives 2,598 main-text tokens in 2,245 verses, in 9 ms.
  - KJV `Mal 4:1` resolves to WLC `Mal 3:19`.
  - KJV `1Kgs 18:33` resolves to WLC 18:33 plus part of 18:34.
  - WLC `Ps 3:1` (the psalm title) correctly fails, because the KJV has no verse number for it.
- Android:
  - `sheaf-refs` passes `cargo check --target aarch64-linux-android`.
  - `sheaf-core` needs the Android NDK (bundled SQLite is C), as expected under D3 and D4.
- **Next:**
  1. ~~**File size.**~~ **Done in schema 0.2:** integer layer IDs, an unindexed `token-data` kind, and `lang` as span runs (11 runs) brought the file from 116 MB to **71.5 MB**, with import in 4.6 s. Dictionary-encoding values (64 MB in tests) was rejected because it makes plain-SQL reading harder.
  2. ~~**Cross-check against STEPBible TAHOT.**~~ **Done:** `sheaf-conformance tahot` **passes** (see `conformance/README.md`).
     - All 23,211 shared verses align.
     - 99.78% of verses have identical consonantal text.
     - All 52 differing verses are explained by WLC notes or TAHOT variant markings; 0 are unexplained.
     - Strong's totals match within a few words.
     - It also found a real `sheaf-refs` gap, now fixed: STEPBible book codes such as `Amo`, `Sng`, `Jol` and `Pro`.
  3. **Morpheme-level tokens** for Hebrew prefixes and suffixes, since `strongs` currently ignores prefix lemmas.
  4. **WLC editorial notes:** text, plus seg typography (large, small and suspended letters).
  5. **A `bible.kjv` notion of Psalm titles** (verse 0?), so titles can map.
  6. **A decision on text normalisation** (NFC versus source) for Hebrew.
  7. ~~**A Greek NT import.**~~ **Done:** `sheaf import tagnt` (crate `sheaf-import-stepbible`) imports STEPBible TAGNT.
     - **Contents:** 27 books, 7,958 verses (NRSV versification), 137,918 NA28 words plus 4,177 words found only in other editions. The file is 47.9 MB, imports in 3.7 s and validates.
     - **Streams:** the main stream is one chosen edition (default NA28; `--edition` picks any of NA28, NA27, Tyn, SBL, WH, Treg, TR, Byz). The other editions' words sit in the `alt` stream. Edition membership is stored as span runs (cut 81 MB to 48 MB).
     - **Omitted verses** such as Matt 17:21 and Acts 8:37 exist, empty in the main text, with their TR wording in `alt`. That gives 16 verses, the classic list.
     - **Spot checks:** G26 (ἀγάπη) gives 116 occurrences, the NA28 count. 1 John 5:7 shows the Comma Johanneum as TR-only.
     - **Versification:** KJV and NA numbers come from TAGNT's brackets. `full` now means an *exact* correspondence (SPEC §4.3); for example, KJV 3 John 14 maps to NRSV 14 and 15, both partial.
     - **Source-data finding:** TAGNT omits `SBL` from Mark 16:9–20, John 7:53–8:11 and Rom 16:25–27, which the SBLGNT prints. **To do:** report this to STEPBible, and add a conformance check of TAGNT against SBLGNT/MorphGNT.
     - **License review:** TAGNT spellings follow NA28 (copyright Deutsche Bibelgesellschaft), published by STEPBible under CC BY 4.0. Confirm this is fine before commercial redistribution of NA28-main resources. A Tyndale House (`Tyn`) main edition is an alternative.
  8. ~~**English Bible with word alignments.**~~ **Done: the Berean Standard Bible** (CC0), built from the official translation tables with `sheaf import bsb` (crate `sheaf-import-bsb`).
     - **Contents:** 31,102 verses (KJV numbering; 16 empty, such as Matt 17:21), 726,930 English words, 24,913 of them supplied words.
     - **Kept:** Strong's numbers, paragraph classes (including red letter), headings, cross-references and footnotes.
     - **Alignment:** `align.wlc` and `align.gnt` are the first **cross-resource alignment layers** (SPEC §6.1). About 700,000 English words point to the exact Hebrew or Greek token they translate in our other Sheaf files.
     - **Conformance (all PASS):**
       - text identical to the publisher's `bsb.txt` in 31,101 of 31,102 verses;
       - Strong's agreement across alignments 99.05% (Hebrew) and 96.32% (Greek);
       - 0 dangling alignments.
     - **With this, the Phase 0 exit criterion is met:** a Bible with morphology and alignments round-trips, and the toolkit decision is made.
  9. ~~**File sizes.**~~ **Done: schema 0.3 plus Sheaf packs.** Conformance results are identical before and after.

     | | 0.2 installed | **0.3 installed** | **0.3 download (pack)** | SWORD equivalent |
     |---|---|---|---|---|
     | WLC + morphology | 71.5 MB | **22.5 MB** | **3.1 MB** | OSHB 3.1 MB zip / 3.3 MB installed |
     | Greek NT, 8 editions | 47.9 MB | **14.1 MB** | **1.7 MB** | – |
     | BSB + alignments | 111.8 MB | **25.1 MB** | **2.3 MB** | – |

     **What did it:**
     - Dense layers became columns of the token table (`token-col`), removing one row per value.
     - Token ids are derived from verse and position, not stored.
     - The stored search form was dropped; it is computed from the text.
     - Alignment values are relative within a verse (`!3`).
     - Indexes are optional and built on the device on demand: Strong's, morphology and full-text add about 10 MB to the WLC, taking 0.5 s. Full-text alone is about 1.7 MB and makes word search 150× faster.
     - **Sheaf packs** (`sheaf pack` / `sheaf unpack`, crate `sheaf-pack`, SPEC §9) serialise column by column with zstd. Packing uses C zstd at level 19 (build machines only). Unpacking uses pure-Rust `ruzstd`. Every unpack re-serialises and checks a SHA-256, proving the round trip is lossless.

     **Deferred: "maybe later, if needed"** (decided 2026-11-30; the savings aren't worth the added complexity for now). Measurements for reference:
     - **Layer packs:** text-only downloads are 1.1 MB (WLC), 0.35 MB (Greek NT) and 1.3 MB (BSB); study layers are added later.
     - **Patch packs:** a 20-word correction to the WLC is a **2.4 KB** zstd `--patch-from` delta versus a 3.1 MB full pack.
     - **"Lean" builds without provenance-only layers:** WLC pack 1.9 MB.

     Revisit only if real users hit download or storage limits.
  10. **Map STEPBible extended Strong's numbers** (G6000+, about 370 words) to standard Strong's via the TBESG lexicon.
  11. ~~**Packaging:**~~ **Signed packs done (D20):** `sheaf keygen | pack --key | sign | verify | install`.
     - Six security regression tests are in `crates/sheaf-pack/tests/security.rs`.
     - **Signed repositories done:** `sheaf repo build | list | verify | install` (SPEC §9.5).
       - A repository is a static folder (web, mirror, USB).
       - The index is signed with a separate repository key, packs are content-addressed, and index rollback is refused.
       - Four repository tests: a mirror swapping files, a tampered index, rollback, an unknown signer. Also a **compromised repository key** listing an attacker's pack or a path-traversal entry: both refused.
       - The three-Bible library is 6.8 MB.
     - **Next:**
       - ~~fetching repositories over HTTPS/Tor in the client~~ **done (D24):** `sheaf-fetch`, and online repositories in Barley's Library;
       - a default trust store and an offline key ceremony for the project's publisher and repository keys;
       - **trust design implemented (2026-12-01):** roots, certificates and signed trust updates are in `sheaf-pack` (SPEC §9.2) and in Barley, which applies updates it finds on USB sticks, in the inbox or in repositories. Guide: `sheaf/docs/key-ceremony.md`. **Ceremony shape (2026-12-20):** only the root is made offline; the publisher and repository keys are made on the build machine, which uses them anyway, and only their `.pub` files go to the offline machine to be certified, so no secret key crosses on a USB stick and a compromised build machine is recovered from by revoking with the root. **Done 2026-12-21:** the user made the root on an offline Tails machine and certified the publisher, repository and release keys there; Barley ships the root's line as its default trust store (fingerprint `f74e 1994 5b45 42ea ed8f c6d8 7f12 27c7`). Test builds trust the throwaway test root as well, and the test root signed a trust update adding the real one, so test installations carry on: a device that can't verify a repository's catalogue applies the trust update published with it (if a root it trusts signed it) and checks again.
       - **trust design agreed (2026-11-30):** installing stays fully offline and never depends on dates or clocks, only on who signed. Planned:
         - one long-lived **offline root key** in the app's trust store;
         - **signing-key certificates** signed by the root, so new or rotated signing keys need no device update;
         - **root endorsements of other publishers**, explicit and visible to users;
         - **overlapping signatures** (old and new key) during a key change;
         - **signed trust-file updates** that travel like packs (USB, mirrors), mainly to carry revocations to devices that are never online.
       - Scripture Burrito metadata export.
  12. **GitHub organisations:** recommended two orgs.
     - `sheaf-format` (spec, schema, reference crates, conformance) and a Barley org (app). This keeps the standard visibly neutral for other apps (as D18 does for the name), and governance of the standard can move independently later.
     - **Decided (2026-11-30):** the user owns `barley-bible` (org) and `barleybible` (user), and is creating a separate organisation for Sheaf.

**Phase 1: Core library and CLI**
- `fmt-core`, `fmt-refs` (versification validated against diatheke), `fmt-text`, `fmt-pack`, and `cli` (read, search, validate).
- *Exit:* versification conformance passes for KJV, Vulg, LXX, Catholic, Synodal and others.

**Phase 2: Importers, Priority 1**
- SWORD, STEPBible, Macula, OSHB, SBLGNT, eBible USFM, BSB.
- The SWORD exporter.
- *Exit:* the full CrossWire catalogue imports, or is cleanly rejected with a reason. Golden tests pass.

**Phase 3: Repo and distribution**
- Signed repo, mirrors, local file import, Tor support (`arti`).
- *Exit:* a public test repo exists, and installs verify from HTTPS, a mirror and USB.

**Phase 4: Reference apps**
- **R0:** the CLI, done in Phase 1.
- **R1:** MCP / local-AI tool server: verse, lemma search, lexicon, cross-refs and entities as tools.
- **R2:** a minimal reader app on Linux and Android: parallel Bibles, interlinear, lexicon popups, notes.
  - **Started 2026-11-30 (`apps/barley`, D21). Working on Linux:**
    - parallel WLC / NA28 / BSB by verse, with column toggles;
    - tap a word: it and its aligned words light up across columns; the study panel shows Strong's, readable OSHB/Robinson grammar, lemma, transliteration, gloss, ketiv/qere, editions, footnotes, occurrence counts and the BSB's renderings of that Strong's number;
    - interlinear cards (Hebrew glossed through the BSB alignment);
    - search by words in any script or by Strong's number; results open at the verse;
    - phone layout (stacked columns, panel at the bottom).
  - **Performance (real library):** chapter 40 ms (Psalm 119: 100 ms), word study 15–70 ms, searches 2–90 ms.
  - **Android works (2026-11-30):** built with NDK r30 and `dx` 0.8.0-alpha.4, and tested on an Android 16 emulator: touch taps, swipe scrolling, soft keyboard, search, go-to and the study panel. The arm64 APK for phones builds. All crates cross-compile for `aarch64-linux-android` and `x86_64-linux-android`. Workarounds: status-bar padding (no safe-area insets in Blitz), and Enter arriving as `"\n"` from winit on Android.
  - **In-app Library (2026-11-30):** install, update and remove resources from signed repositories or loose packs found on removable media, in the app's inbox, or in a chosen folder (`barley-core::store`). Packs are listed only if their file matches the signed catalogue and their payload matches the signed manifest. Untrusted packs are shown with their key IDs but can't be installed. Catalogue rollback is refused across sessions (`repos.json`). A verified pack replaces a hand-copied file. Tested end to end on Linux and on the de-Googled AOSP emulator.
    - **Filters and staying in place (2026-12-14):** chips (All, Bibles, Commentaries, Dictionaries, Lexicons, Books, Other) filter the lists of available resources. Catalogues now carry each pack's `resource_profile` and `resource_language` (optional, read from the pack's own `sheaf_meta` when the catalogue is built; display only, SPEC §9), so the filters work before anything is downloaded. Older catalogues list everything under All. Installing keeps the screen where it was, and the result appears under the item instead of at the top, so the next Install is one tap away.
  - **File picker and Open with (2026-11-30):** Android uses the system picker (Storage Access Framework, AOSP DocumentsUI) for files and whole folders, plus "Open with" and "Share" for `.sheafpack`. A small Kotlin activity copies the choice into the inbox for the Rust side to verify. Desktop uses the desktop's own dialog through xdg-desktop-portal (`rfd`, no GTK). All tested on the de-Googled emulator: picking a pack from Downloads, choosing a USB-style folder that holds a repository, and an Open-with intent. The desktop dialog itself is not yet tried by hand.
  - **Lexicons (2026-11-30, D23):** tapping a word shows its STEPBible TBESG or TBESH entry (Hebrew with Strong's definitions from OSHB): headword, transliteration, gloss, part of speech, other senses sharing the number, and the formatted definition. Cross-references open the verse when the library can map them; Septuagint-numbered ones stay plain text. Every Strong's-tagged word in the WLC, Greek NT and BSB finds an entry.
  - **Online repositories (2026-12-01, D24):**
    - Add an https:// address (or an http://….onion one, with Tor). Barley downloads and verifies the catalogue, lists it offline afterwards, and downloads a pack only on Install. The pack is checked against the catalogue's size and hash as it arrives, then installed through the verified path.
    - A swapped pack and a rolled-back catalogue are refused (tests).
    - Tor goes through Orbot or Tor Browser as a SOCKS proxy.
    - Tested on Linux and on the de-Googled emulator, including HTTPS with Android's own certificates.
  - **Verse selection, copy and notes (2026-12-01):**
    - Tap verse numbers to pick a range; a bar at the bottom offers Copy, Share (Android) and Add note. The bar sits at the bottom so the verses don't move while being picked.
    - Copy puts each shown column's text under a heading ("John 3:16–17 (BSB)"), with verse numbers for ranges, plus the attributions the licenses require (none for CC0). Desktop uses the clipboard through Blitz/winit; Android uses ClipboardManager and the system share sheet from `MainActivity` (framework APIs only).
    - Notes are anchored to verse ranges in the navigation scheme, not to a translation, so they show beside every Bible (`barley-core::notes`, PLAN §4.7). They live in `notes.json` beside the library: readable, written by rename with a `.bak`, never overwritten when unreadable, with tombstones for later merging. Shown under the verses they are about, listed in Bible order on the Notes screen, editable and deletable (with confirmation).
    - Tested headlessly (UI tests) and on the de-Googled emulator: picking, copying (system clipboard preview), the share sheet, writing and saving a note.
  - **Project library (2026-12-01, D26):** `tools/publish-library.sh` packs resources with the publisher key, updates the catalogue with `sheaf repo update` (new packs replace older ones of the same resource; going back is refused), checks the result as a root-only device would, and force-pushes the `gh-pages` branch. Tested locally with throwaway keys: all five resources (8.9 MB) list as "certified by" the root and install over HTTP on a device that trusts only the root. Fixed on the way: online offers from root-certified publishers showed as untrusted, because the certificate travelled only inside the not-yet-downloaded pack.
  - **Live (2026-12-02):** `https://barley-bible.github.io/library/` (public repo `Barley-Bible/library`, Pages from `gh-pages`), for now signed with throwaway test keys and named "Barley library (test keys)", so no real device trusts it. Checked end to end over GitHub's HTTPS: the `sheaf` tool verifies all five packs, and the Linux app and the de-Googled emulator, trusting only the test root, list everything as certified and install verified copies. The Greek NT (NA28 spellings, CC BY via STEPBible) is published freely like STEPBible does; the user confirmed this is fine for free, non-commercial distribution.
  - **USFM importer (2026-12-02):** eBible.org Bibles, with Strong's where the source has it. KJV, WEB, ASV and JPS 1917 pass the `verse-shift` check; YLT and Douay-Rheims fail it and must not be published. Darby and Webster are checked and ready for the next publish (without Strong's: Darby's source tags are wrong, Webster has none). BBE is ready but held: public domain in the US, unclear elsewhere. Geneva 1599 and the Tyndale NT have real verse shifts and are held. The Revised Version, Leeser and the Majority Standard Bible are ready too. The Majority Standard Bible now comes from the publisher's tables, with Strong's and word alignment like the BSB. Matthew Henry and Barnes (New Testament) from CCEL are in the public library (2026-12-02, test keys, the user's decision). The SWORD converter reads zCom commentaries: 14 CrossWire commentaries are built in `data/out/commentaries/`, checked; all but the Treasury of David were published on 2026-12-03 (24 resources live, test keys). Seven dictionaries (Easton, Smith, ISBE, Nave, Torrey, Hitchcock, American Tract Society) are built in `data/out/dictionaries/`, checked, and published on 2026-12-03. Darby, Webster, the Revised Version, Leeser and the Majority Standard Bible followed (37 resources live, all verified after download). `data/out/library/` holds those 37 files for the first publish with the real keys. KJV, WEB, ASV and JPS went into the public library on 2026-12-02 (9 resources, about 14 MB, test keys). WEB and ASV are published without Strong's numbers: eBible's tags for them are wrong in the source. Deuterocanonical books import but aren't reachable in Barley when a Bible has its own numbering (e.g. WEB). Numbering is mapped per book or by explicit rows: a first, per-chapter rule silently mapped seven Douay-Rheims psalms to the wrong KJV psalm.
  - **SWORD converter (D27, 2026-12-02):** in its own repository, `sheafpack/sheaf-import-sword`. Matches eBible's KJV (99.6% of verses identical; eBible's copy itself comes from CrossWire, so that isn't independent) and lines up with the BSB, which is. KJV versification, zText, OSIS or plain text only. Not yet compared with `diatheke`/JSword.
  - **Real phone (2026-12-05 on):** builds are tested on a 120 Hz phone with a Mali GPU (OpenGL ES, since its Vulkan driver crashed on the renderer's shaders) and a Linux laptop (Wayland).
  - **Key ceremony done (2026-12-21):** `barley-core::store::defaults::TRUST` holds the project's root, and the library is signed with the real keys. **Not yet:** the first official release (needs the user's own Android app key), more settings (text size and theme are done), notes sync (export and import are done, highlights included). Next: the daily-use parity list below.
- *Exit:* R2 released on GitHub (APK and a Linux package, D25).

**Compared with AndBible, Blue Letter Bible and Logos (2026-12-24)**

This replaces the AndBible-only parity list of 2026-12-04, whose work order (below, all done) is kept as the record. We take only feature ideas from these apps, never their code (AndBible is GPL-3.0) or content. Sources: AndBible's 6.0 release notes and docs, Blue Letter Bible's help pages, Logos's 2025–26 release posts.

- **What changed:** AndBible 6.0 (2026-12-19) runs on Android, iPhone and iPad, Mac, Windows and Linux (Compose Multiplatform) and syncs through Google Drive, Nextcloud, WebDAV or iCloud; its search has proximity, fuzzy and (experimental) regular expressions; it lists an AI study assistant. Logos ships a cited Study Assistant (rationed without a subscription), Smart Search, summaries, Sermon Builder and reading-plan reminders. Blue Letter Bible has devotionals, morphology search, TSK, maps, timelines and chronological plans. Being on every platform no longer sets Barley apart; privacy and study depth do.
- **Barley is ahead in:** sync between the user's own devices with no account or cloud; signed resources from any source, USB/SD install, Tor; FOSS throughout; word study (aligned words lit across Bibles, phrase selection by the original word, readable grammar, occurrence counts and renderings, ketiv/qere, interlinear cards); "Cited elsewhere"; a study assistant that runs on the user's computer, cites exact passages and has its citations checked; converted, searchable books; Listen in the car; the user's own converted files kept apart from verified ones.
- **Barley is behind in:**
  - **Bibles and languages:** about 15 English Bibles plus Hebrew and Greek, against AndBible's thousands of resources and Blue Letter Bible's ~40 translations. eBible.org offers hundreds of openly licensed translations our USFM converter reads.
  - **Compare translations** (a verse in every Bible): all three.
  - **Search:** proximity, fuzzy and regular expressions (AndBible); **morphology search** (Blue Letter Bible, Logos).
  - **A Passage Guide** (everything on a passage at once): Logos.
  - **Devotionals** (Morning and Evening, Faith's Checkbook): Blue Letter Bible.
  - **Reading plans:** chronological (Blue Letter Bible), the user's own (AndBible, Logos), reminders (Logos).
  - **People and places, maps, timelines:** Logos (Factbook, Atlas), Blue Letter Bible.
  - **Fuller lexicons** (Thayer's, Gesenius/BDB): Blue Letter Bible.
  - **iPhone and Mac:** all three. **Interface languages:** AndBible. **Cloud-drive sync** (WebDAV, Nextcloud): AndBible.
  - **Textual apparatus, sermon tools, recorded narration:** Logos.
- **Next targets (the user's choice, 2026-12-24):**
  1. A **compare view** and a **Passage Guide**. *Done 2026-12-24:* Compare and Guide on picked verses (side panel): every Bible's text; commentaries; Hebrew and Greek words, rarest first, with gloss and counts; names with dictionary articles; what cites the verses; the user's notes (`barley-core::guide`). Not yet: cross-references listed with their verse text (TSK opens as a commentary), a guide to a whole chapter from the menu.
  2. *(Later)* Many more Bibles and languages (eBible.org, with the verse check) and a language filter in the Library.
  3. **Search:** morphology (from the STEPBible tags already in our Hebrew and Greek), proximity and fuzzy matching. *Done 2026-12-24:* `@aorist+imperative` (words of the readable description), `@V-AAM-2P` or `@V-?AM*` (a code with wildcards; in Hebrew one part of a code with prefixes, `@Vqp*` finds `HC/Vqp3ms`), `G25@V-AAM*` (a Strong's number in one form), `H430 H1254` (both in a verse); from word study, "find this form" and "this word in this form". `"God light"~10` (words within ten of each other) and `recieve~` (spelt nearly so: one letter off in words of four to six letters, two beyond, none in shorter ones) are in Sheaf's `search_verses`, through the index's own words. Not yet: regular expressions; a form search with English words (verses where an aorist imperative is translated "love"); a form picker.
  4. **Daily use:** Morning and Evening as a dated devotional, a chronological reading plan, reading reminders. *Done 2026-12-24:* the chronological plan ("The Bible in a year, in the order of events", our own arrangement); devotionals as books read by the calendar (Sheaf SPEC §14: span-attr layers `day`, `--MM-DD`, and `day.part`), shown as "Today" on the Reading plans screen; `sheaf-import-sword` converts CrossWire's SME (Spurgeon's Morning and Evening) and Daily (Bagster's Daily Light). **In the project library since 2026-12-24** (the user's decision): both say "Public Domain", and the texts are (Spurgeon 1865–69, Bagster 1875); SME's markup comes from CCEL's edition, whose terms ask permission to republish, Daily's from bf.org ("Copy Freely"); the provenance in each file says so. *Reminders done 2026-12-24:* Settings › Reading reminder, one notification a day with each plan's readings left for the day and today's devotionals, none when all are ticked; the app hands the next 60 days to the system (Android: an inexact `AlarmManager` alarm, set again after restarts; Linux: a systemd user timer running `barley --remind`). Not yet on Windows.
  5. *(Later)* People and places (STEPBible's names data, OpenBible.info's places; check their licences), then maps.
  - Then: iPhone and Mac (tied to the company for the Apple account), and the study assistant on the phone.

**The AndBible parity list (2026-12-04 to 2026-12-22, all done)**

- **Work order (done):**
  1. **Getting around:** done 2026-12-04; the chooser goes on to a chapter's verses since 2026-12-14 (Settings › "Chooser: pick a verse after the chapter", on by default; "Go to the chapter" skips it, a one-chapter book goes straight to its verses, Back steps up a level, and each grid opens with where the reader is in view). **Continuous reading (2026-12-10):** the reader loads the next or previous chapter while scrolling pauses within three screens of an end (or mid-fling within one), across books, and drops chapters more than eight screens out of sight (at most 40 held; a first version held five, and with short psalms loaded and dropped chapters endlessly, which the user saw as text pulsing; found with the diagnostics line, Settings › Diagnostics, 2026-12-12); the chapter at the top becomes the current one (title, saved place, what picked verses act on; picking a verse in another chapter shown makes that one current). Each chapter starts with its name. Split panes do the same and stay together across chapters. Text added or dropped above stays still through scroll anchoring, added to our Blitz fork (`scroll_anchor.rs`, only on frames whose layout changes). Fast flings across chapters can still hitch briefly when a chapter loads while moving (54–243 ms on the emulator). The reader keeps the verse at its top across layout changes (showing or hiding a Bible, interlinear) and when coming back from another screen (2026-12-12). Reading panes take only vertical drags (`touch-action: pan-y`), for the user's report of text wiggling sideways while scrolling on the Pixel (not reproduced on the emulator). Book/chapter chooser with Recent (since 2026-12-09 the reference box lives in the chooser, opened by tapping the reference, with the keyboard up), swipe between chapters, Back (closes things first, then returns from jumps, then leaves the app), reopen where the reader left off (place, shown columns, interlinear).
  2. **Bookmarks and labels:** done 2026-12-04 (D31): labels with colour and style (highlight, marker, underline) on verse ranges, highlights folded in, a Labels screen, notes with light Markdown and linked references, search and label filters. Not yet: labels on part of a verse (selected words), StudyPads.
  3. **Search options:** done 2026-12-04: all/any/phrase modes, quoted phrases, -word, prefix*, scope (OT/NT/book), only the Bibles shown, recent searches. The phrase and exclusion checks are in Sheaf (`search_verses`), so other apps get them. Not yet: proximity and fuzzy matching, regular expressions.
  4. **Reading display:** done 2026-12-04: red letters, footnote and cross-reference boxes, parallel passages under headings, paragraph mode (one Bible shown), line spacing, keep screen on. **2026-12-22:** the font of the text read (Gentium, bundled, or the system's serif or sans-serif; Hebrew and Greek keep theirs), side margins (four widths) and fullscreen (☰ › Fullscreen or F11: no header or tabs, and on Android no system bars; Back, Escape, F11 or an "Exit fullscreen" button leave it; not kept across restarts).
     - **Since then (2026-12-05 to 2026-12-10, from the user's testing on a phone and laptop):**
       - **Smooth scrolling:** on a 120 Hz phone, about 115 frames a second with 4% late (was about 75 with half late). What did it: the glyph cache, one frame in flight, asking Android for the screen's top refresh rate, Android-like flings, touch resampling and whole-pixel painting (see D19 and `apps/barley/patches/`). Settings › Scrolling test measures it on the device itself.
       - **Paragraph mode is the default** (the user's choice) and works beside other Bibles too. Poetry has hanging indents and stanza gaps, and poems are centred as a block in wide windows.
       - **Width:** one Bible in a wide window is a centred column about as wide as a compare column; two or more sit side by side. Phones have more room at the edges for touching verse numbers.
       - **Phones:** two or more Bibles sit side by side, verse by verse, each verse starting with its number in every column (no number column) and the Bibles named at the top (the user's choice, 2026-12-12, after Blue Letter Bible's parallel view; consistent with wider screens). Interlinear keeps the cards full width. **Settings › "Phone held upright: a pane for each Bible"** keeps the earlier layout: one pane per Bible, stacked, each scrolling on its own and kept on the same verse as the one being scrolled (like AndBible); its code is the start of independent windows and workspaces.
       - **Phrase selection:** tapping a word selects every neighbouring word that translates the same Hebrew or Greek word (e.g. Ps 132:17 "for My anointed one"), from the alignment, else from identical Strong's numbers; punctuation ends a phrase.
       - Hebrew letters fall back to the bundled fonts everywhere (Android has no system fallback in Blitz); headings with HTML character references are decoded (Sheaf `decode_char_refs`; BSB and MSB republished).
  5. **Text-to-speech:** done 2026-12-04: Android's TTS service (any installed engine, picked by name when it isn't the default) and speech-dispatcher on Linux; verse following, next chapter, speed, sleep timer. **2026-12-22:** Pause and Play (on from the verse being read), Repeat (the chapter, or picked verses, which are now read as a passage that ends there), and on Android reading with the screen off and in the background: a foreground service of the media-playback kind with a media notification and lock-screen controls, headset and Bluetooth buttons (Next: the next chapter; Previous: the chapter's start, or from there the chapter before), pausing for calls (audio focus) and when headphones are unplugged. Three things had to change underneath, found on the emulator: winit's Android backend ignored wake-ups while the app was suspended and kept media keys from the system (patched copy in `apps/barley/patches/winit-android`), and Blitz dropped a suspended document's waker and didn't poll it again after a render (our fork). Android gives media buttons to the app it hears playing, and the voice comes from the engine's process, so Barley plays silence alongside it while reading. Not yet: media keys on the desktop (MPRIS on Linux, Windows' media controls), pausing mid-verse (the engine's speech can only be stopped, so Play starts the verse again). **2026-12-22, in the car:** Barley is a media app for Android Auto and for Gearslip (its open-source alternative, AGPL, no Google software; it lists media apps by the same `MediaBrowserService` and car meta-data). The car's screen offers "Continue reading" and the chapters left of the reading plans' next day, takes voice requests for a reference ("play John 3 on Barley"), and shows what can't be read as the player's error. Framework classes only (no androidx, D22). Barley must be running on the phone (Rust lives in the activity); Android Auto lists sideloaded apps only with its "Unknown sources" developer setting.
  6. **Reading plans and progress:** done 2026-12-04: six built-in plans generated from the KJV chapter and verse counts (no third-party plan text), balanced by verses; chapters marked read at their end or by ticking a reading; a plan's passage is done when its chapters were read since the plan started, so one reading counts in every plan that has it; ahead/behind, start part way through, start again, stop; read chapters in the chooser and progress by book. `progress.json` keeps change times and records unmarking and stopping, ready for sync. Not yet: importing a plan from a file, topical plans (need a source with a clear licence); reminders on Windows.
  7. **Device sync (D32)**, then full backup and restore. In order:
     - **Background sync on the desktop (2026-12-05):** when the window closes and "Keep syncing after Barley closes" is on (the default, the user's choice), Barley starts itself as `barley --sync-background`: no window, only sync, merging into the files. Opening Barley stops it first (a stop file, then SIGTERM after five seconds, only for a process that is a Barley in background mode), so one process writes the files. Not yet: starting at login (it runs from the first close after a restart).
     - **Conflict copies (2026-12-05):** each note remembers the times of its last 20 versions. When two versions differ in text and neither is an edit of the other (edited on two devices before they synced), the newer wins and the older is kept as a separate note marked as a conflict copy. The copy's id comes from the version, so every device makes the same one. Editing the copy makes it an ordinary note. Notes from before versions were remembered are merged as before.
     1. **Pairing and syncing on the same network:** done 2026-12-04. `crates/barley-sync`: invitations (QR code and text, a one-time token valid ten minutes, never the key), the group key sent over iroh's authenticated connection, sealed bundles (XChaCha20-Poly1305 with a test vector from an independent implementation), membership passed on between devices, removal. The app's Sync screen (Settings), merging notes and progress, syncing a few seconds after a change, every three minutes, and at start. Tested with three engines in one test, two app instances pairing through the UI, and the emulator against a host peer. Not yet:
        - scanning the QR code with the camera (paste the text for now);
        - a new group key when a device is removed (a removed device is refused but still knows the old key);
        - finding devices by mDNS on a real phone (the emulator can't).
     2. **Relay, for devices on different networks:** done 2026-12-05. "Away from home" on the Sync screen: same network only (the default), the public iroh relay, or the user's own relay (https, with its certificate pasted if self-signed). Devices tell each other their relay in invitations and hellos; nothing is published to a lookup service (the Minimal preset). Tested with a local relay and a self-signed certificate (pairing with no addresses and no mDNS; a device not given the certificate is refused), and on the emulator through the public relay with an invitation holding no addresses. **Fixed 2026-12-11 (found by the user, Pixel on LTE and laptop at home):** devices paired over Wi-Fi before the relay was turned on had never been told each other's relay, so neither could be found through it. A device now also tries the relays it uses itself (its own relay, or all four public ones, since each device connects to the nearest), after the one it was told. Tested with an own relay and through the public relays (an ignored test, needs the internet).
     3. **Full backup and restore:** done 2026-12-05 (`barley-core::backup`). One readable JSON file: notes, labels, plans and progress, settings, reading place, and the lists of trusted keys, repositories and installed resources. Never in it: the sync keys or the resources. The whole file is checked before anything changes. Restoring merges notes and progress, replaces settings and place only if chosen, adds repositories if chosen, and trusts keys only when each is ticked (a backup could have been changed; trust decides what installs). Android uses the notes picker (a backup is recognised by its content). Tested in core, in the UI, and on the emulator (saved through Android's dialog and restored through its picker). Not yet: an encrypted backup (passphrase), reinstalling the listed resources in one step.
     4. **Optional drop-box locations:** a folder (Syncthing, a USB stick, a Nextcloud desktop client folder), then WebDAV. They hold only encrypted files.
        - **Sync folder:** done 2026-12-05.
          - Each device writes only its own sealed file, `Barley sync/<group tag>/<device id>.barley-sync`, holding its hello and data, and reads the others'. So Syncthing never sees two writers on one file.
          - Membership passes through the folder too. A damaged file is reported and skipped.
          - Desktop: a plain folder (the background process uses it too). Android: the system folder picker with lasting permission, read and written through `MainActivity` (Android's document API; apps can't open shared folders by path).
          - Tested: two engines sharing only a folder (no direct connection); the UI. On the emulator, both ways with a host peer that synced only through a folder, files copied across by hand as Syncthing would.
        - **Not yet:**
          - WebDAV;
          - a new group key when a device is removed (a removed device that still sees the folder could read files sealed with the old key; removing it from the folder's sharing is the real revocation for now).

     **Real devices:** sync is being tested between a phone and a laptop (from 2026-12-10); before that, only on the emulator and the host.

     The Linux app keeps syncing in the background after its window closes, with a setting to stop that. Android syncs while Barley is open.
  8. **More content and languages:** converter and library work; a language filter in the Library; an interface translation framework.
- **Header and tabs (2026-12-13, the user's design after Blue Letter Bible's):** a thin header (☰ menu, ‹ reference ›, unified search that also goes to references) and a row of book tabs: tap to show or hide (shown ones side by side), hold for Interlinear, Move and Close, + to open a book (category chips once there are kinds besides Bibles), at most 10. Commentary and dictionary tabs followed the same day (2026-12-13): shown alone in place of the Bibles (a Bible tab brings them back); a commentary tab reads through the chapter being read (its chapter introduction, then sections; ‹ › steps chapters); a dictionary tab has a word box and ‹ › steps through its entries; links to verses go back to the Bibles there. Interlinear is offered on every Bible's tab and uses the installed Hebrew or Greek even when its tab is closed. The chapter chooser lost its reference box (search does it, and explains a reference it can't go to). Settings › Crash log keeps panics (message, place, backtrace) for the next start, for reports. Its first report (2026-12-13) found a Blitz bug: a button added and dropped within one update (the tab menu opening and closing) left a stale id that the next flush used; fixed in our fork, and on Android a crash now ends the process so the next start is clean. The tabs are the start of workspaces.
- **Books (2026-12-13, D33):** a book tab shows one section at a time (‹ › step through sections; the title opens the contents, with the author); notes are small raised numbers that open a box under their paragraph, and Bible references in the text and in notes go to the Bibles. Each book remembers its section (`reading.json`). Converted with `sheaf-epub`: 35 public-domain books (worldwide) plus Tozer in `data/out/books/` from Standard Ebooks and Project Gutenberg (`tools/library-books.sh`), all validated: Augustine (Confessions, City of God), Calvin's Institutes, Luther (Christian Liberty, Large Catechism), Bunyan (Pilgrim's Progress, Holy War, Grace Abounding), à Kempis, Brother Lawrence, Julian of Norwich, the Apostolic Fathers, Josephus (Antiquities, Wars), Foxe, Baxter, Rutherford, Edwards, Pascal, Ryle, Spurgeon, Murray, Bounds, Torrey, Moody, MacDonald, Chesterton, Sheldon, Milton, Dante and Boethius. Tozer's *Pursuit of God* is public domain in the US only; the user chose to include it (2026-12-13), and its licence notes say it may be under copyright elsewhere (36 books). Long sections without headings stay whole (The Holy War's narrative is 97,000 words: 0.34 s to lay out headless; not yet measured on a phone).
- **Work panes (D35, 2026-12-15):** step 1, dividers: the bar between the reading and the word study or commentary panel (beside it on wide windows, under it on phones), or a book or note beside the Bibles, is dragged to size them (10–90%, kept per device in settings; a double click gives the usual size back). Step 2, panes in one window: a tab's hold menu has Move to a new pane, Move to pane N and (in a pane) Move to the main tabs; each pane has its own row of tabs (one shown), × to send them back, and a divider. A Bible in a pane follows the main reading verse by verse, both ways (the same sync as a pane per Bible; the main reading now measures verses inside paragraphs too, so the panes meet at the verse, not the paragraph); a book, commentary, dictionary or note keeps its own place, contents and search (each pane has its own copy of that state, `Ui::pane_at`). Searches and "Cited elsewhere" open a book in the pane that holds it. Panes, their tabs and sizes are kept in `reading.json`. Phones get one pane, tablets four (Android, by the smaller side of the window); a computer up to ten. Step 3, pop-out windows (computers): ⧉ on a pane opens it in a window of its own, to put on another screen; ⇲ or closing that window brings it back, and closing the main window closes it. The window is a second Dioxus virtual dom on the same thread, reading the main window's signals (each subscriber is woken through its own virtual dom, so it follows the main window and the other way round). Our Blitz fork gained `dioxus_native::open_window`/`close_window` for it. Not on Android (one window per activity). Room: every column (the Bibles, a book beside them, each pane in the window) gets at least 320 px; a book that doesn't fit beside the Bibles and the panes is shown in their place, as on a narrow phone (a phone turned sideways with a pane open). Step 4, a place of its own: a Bible's hold menu in a pane has Scroll on its own / Follow the reading. On its own, the pane scrolls, runs on into the chapters around it and turns chapters (‹ Book N › in its tab row; the name opens the chooser for the pane) without moving the main reading, and the main reading doesn't move it. Verses picked in it get the pick bar (notes, labels, bookmarks, copy, commentary on its verses). Its place is kept with the pane in `reading.json` (`place`). Each pane position has a reader made at the start in the main window (`Ui::readers`, `own`), so it survives screens and popped-out windows. Tabs level: with panes beside the reading, each column has its own header and tab row, all one height: the reading's header (☰, ‹ place ›, search; smaller than the header across the top) and tabs over the reading's own column, and each pane's header (its ‹ place › when it has one of its own, the place it follows, muted, when it follows; ⧉ and ×) over its tabs, so the texts start at the same height. A pane under the reading (a phone held upright) has the same header over its tabs, its ‹ place › centred. Every kind of resource uses that header the same way: a book's section, a dictionary's entry, a commentary's or note's title, with ‹ › where there is a next one (the title opens the contents, the word search or the notebook, as in the main header). No line under any title in the main header or the panes: the tabs that are on say which resource it is (a note's notebook is in the note). Side by side, the headers and tab rows are tight (32 px and 34 px) so little of a sideways phone goes on them. The Bibles shown are no longer named under the title (the tabs that are on say it); books, notes and other screens keep their line there.
- **Workspaces (D35, 2026-12-18):** saved layouts. ☰ › Workspaces: Save this layout as a workspace (named; Enter or Save), and for each (alphabetically, with its tabs and panes counted): Open, Rename, Delete (asked first; the screen stays as it is). The one last opened or saved is marked open; once the screen differs from it (tabs, columns, panes, their sizes, a pane following the reading or not; not where a pane's own Bible has scrolled), it says changed since saved and offers Save changes and Undo changes (open it again). The menu says which is open ("Open: Study, changed"). Opening finishes a note being written, closes the panes there were (and their windows) and sets out the saved ones, their own Bibles at the places saved; the place read stays, and it goes back to reading. Names are trimmed, at most 60 characters, each once in any case; a bad name is said on the screen. Kept in `reading.json` (`workspaces`, and `workspace`: the one last opened), so backups carry them; checked when read. Test build 43's live workspaces are read as saved ones (the one in use then is saved as it was on the screen). Each work pane's tab row ends in its own + (2026-12-18), as the main row does: its list leaves out what is in that pane, marks what is open elsewhere ("open: moves here") and puts what is chosen in the pane; a new note, or one opened from its notebook, opens there too. A popped-out pane's list is in its own window. The chapter title in the text is smaller now, with the space between chapters at the end of the one before, so a chapter shown from its top has its title right under the header. Our Blitz fork now clips hit testing to scroll boxes as painting is (text scrolled out of a pane no longer catches taps over its header), and its test harness scrolls an element into view before clicking it, as WebDriver does.
- **Search in books (2026-12-14):** the search everywhere lists each book holding the words as a group of sections, with the words around them; a book's contents have a search box for that book alone (`Library::search_book`). Either opens the section at the paragraph where most of the words stand together, scrolled there, with the words marked (`mark_words`) and a bar at the bottom: where we are ("3 of 30 here"), ‹ › through the paragraphs and on into the next or previous section that has them, Results (back to the search) and ×. It uses the same full-text index as the Bibles (one row per section), which Barley builds in every library file, books included; nothing in the format changed. **Books in "Cited elsewhere" (2026-12-14):** the panel for a verse also lists each book that cites it, in its text (`ref` spans) or in a footnote naming it in plain words (`sheaf_refs::prose::find` over the footnote layer, scanned once per book and kept), with the words around the citation or the note itself, the reference marked. A hit opens the section at that paragraph, which stands out, with the citing note open; on a narrow screen the panel closes first. With no commentaries installed the button reads "Cited elsewhere", and a verse nothing cites says so. Books are scanned in the background a few seconds after opening, so the first panel is quick.
- **Notebooks (2026-12-14, D34), step 1 done:** notes of their own (title and Markdown text) in tabs, from + › New note (Quick notes) or + › Open a note (the notebooks); saved as you write (0.7 s after typing stops) and when done; a new note left empty is not kept. The Notes screen lists the notebooks with counts; one opened shows its notes (latest first), then what it holds on verses (Bible order); notebooks are made, renamed and deleted there (keeping or deleting what they hold), and any note, highlight or bookmark can be moved (Move…, or the Notebook line in a note's tab). Search and label filters on that screen cover everything. Bookmark on the picked verses' bar makes a plain bookmark, shown by a bold verse number. Notes format 3; formats 1 and 2 still read. **Step 2 done:** on a window at least 760 px wide (a laptop, a tablet, a phone held sideways) a book, commentary, dictionary or note opens in a pane beside the Bibles, with its own header (‹ title ›, ×), while the Bibles keep their header and tabs; narrower windows show one at a time as before. Settings › "Wide screens: books and notes beside the Bibles" (on by default). **Step 3 done:** a note's Passages line links it to passages (typed, like Romans 8:28–30; tap one to read it); linked verses have a green verse number. Notes… on the picked verses' bar shows "Your notes": the notes linked to them, then those naming them in their text, and links them to a note (find one, or New note, kept even before anything is written). Collect here on a notebook makes it the active one on this device (kept in `reading.json`): new notes, verse notes, highlights and bookmarks go there, shown on the picked verses' bar ("→ Sermon") and at the top of Notes, with Stop. **Step 4 done:** "+ text" beside a passage in a note puts its text (from the first Bible shown that has it, with its credit line) at the end of the note; a notebook can be made a **journal** (its new notes are titled with the day, "Sunday 13 December 2026", and listed in the order written; one left untouched isn't kept); the search everywhere lists **Your notes** first (title and text searched like verses: all, any, phrase, `-` words; Strong's searches find none); a notebook can be **exported as Markdown** (`sermon-romans-8.md`: each note under its title, with the day written, its passages and labels). D34 is complete.
- **Still to add** (gaps in features already built, collected from the "Not yet" notes above; the newest first; strike an item off here when it is done):
  - Pictures (D43, 2026-12-26): pinch to zoom in the viewer (now a tap enlarges it 2.5 times); covers in the library's lists; the UBS open-licence maps as a resource of their own (SVG with text: needs fonts in the converter, which now refuses SVG text); pictures in notes of their own. The photographs the Tyndale Bible Dictionary names are not in its package, and CCEL's files for Barnes's two family trees and Calvin's pictures are gone (404): restore them if copies with a known licence turn up.
  - Distribution (D39, 2026-12-22): "verified" listings. Linux: Flathub, whose verified mark COSMIC Store, GNOME Software and KDE Discover show; the app id `io.github.barley_bible.barley` is verified by owning the GitHub organisation. Flathub builds from source and updates Barley itself, so that build leaves out `self-update`. Windows: a signed setup, so SmartScreen stops warning: SignPath Foundation (free for open-source projects, signs builds made on CI, publisher shown as SignPath Foundation), or the Microsoft Store, or a paid certificate (which shows a person's or company's verified name, and still has to earn SmartScreen reputation). Also builds for older glibc (Ubuntu 22.04), and the local model on Windows.
  - Network: rustls 0.23.49 deprecates its `ring` provider (no post-quantum key exchange); `sheaf-fetch` uses it, so the lock files stay on 0.23.46 until a FOSS, Android-friendly provider with post-quantum support is chosen.
  - Search: regular expressions; forms combined with English words; a picker for forms.
  - Labels on part of a verse (selected words).
  - Listen: media keys on the desktop (MPRIS on Linux, Windows' media controls); pausing mid-verse.
  - Reading plans: import a plan from a file, topical plans (need a source with a clear licence); reminders on Windows.
  - Sync: start at login on the desktop.
  - Backup: an encrypted backup (passphrase), reinstalling the listed resources in one step.
- **Later:** study documents, memorise exercises, maps, customisable verse actions.
- **Then local AI (D36; the user wants it, not necessarily next):** local models only, grounded in the tool server (R1) and the structured data first (D13), answers citing exact passages; no cloud providers by default (D22). In order:
  1. **Spike on a phone:** llama.cpp cross-compiled into a test build; 3–4 candidate models measured for prompt and writing speed, memory, heat and battery; a set of about 50 study questions with expected citations to judge answers; Vulkan against CPU. Report in `ai-spike/REPORT.md`. *Progress (2026-12-18):* six models compared on the laptop on 26 questions (Gemma 4 E2B/E4B the most faithful, Qwen3.5-2B the fastest and smallest; SmolLM3 and Ministral 3 dropped); the Android build runs the whole pipeline on the emulator. *2026-12-19:* prompt v2 (full titles in the sources, cite by number, decline questions about works not given) ended misnaming and the outside-work trap; on 27 new questions every model still got about 1 in 15–25 wrong in a believable way, so Barley's checks (quotes beside the answer, uncited marks, strict mode) are required; about 3,000 characters of sources (35% faster) didn't hurt Gemma 4 E2B, the phone candidate. The phone measurements are next.
  2. **`barley-ai` crate:** retrieval (passages, lexicon, commentary sections by verse, dictionaries, search), prompt building within a token budget, the citation checker, strict mode; tested without a model. *Begun 2026-12-19:* passages in chosen Bibles and commentary notes (only resources whose licence has `ai-ingest`, D7; the rest listed as left out), long notes cut to the opening and the sentences with the question's words, the prompt (spike v2 plus two lessons), and the checker (citations resolved, uncited sentences, quotations found in what they cite, works named but not cited, strict mode, loops caught). *2026-12-19:* a support check: the share of a sentence's words in what it cites, and a YES/NO judge prompt for the weakly supported ones. On the saved answers it flagged 7 of the 8 wrong Qwen answers; it doesn't catch Gemma's wrong-speaker reading (ai-spike REPORT). *2026-12-20:* lexicon and dictionary entries, and questions about the whole Bible (step 4). Still to add: budgets in tokens, scopes between a passage and the whole Bible (a book, a testament).
  3. **Model distribution:** signed model entries in the repository, resumable downloads, the device's tier recommended. *Begun 2026-12-19 (desktop):* a catalogue in `barley-ai` (Gemma 4 E2B, Qwen3.5-4B, Gemma 4 E4B; Apache-2.0 GGUF files at addresses pinned to a Hugging Face commit, with size and SHA-256); Settings › Study assistant downloads one (through Tor when it is on), hashes it before the engine reads it and keeps a stamp (hash, size, time) so it isn't hashed on every start; a file put in the models folder by hand is checked before use and refused if it doesn't match. The engine is the `barley-llm` crate (llama.cpp, D4), in desktop builds only until the phone is measured. Still to add: model entries in the signed repository (§9 open question 11), the tier recommendation, the phone.
  4. **Ask pane** (a work pane, D35): an Ask action on picked verses, scopes, tappable citations, quotes from the library, saving to a notebook (synced). *Begun 2026-12-19:* an Ask tab (+ on any row of tabs) on the picked verses or the verse being read: the answer streams in, marked by the checks (uncited, weakly supported, citations that don't resolve), with strict mode, Stop, timing and the sources numbered and opening to their text. *2026-12-20:* each source number in the answer is tapped to show that source under it (what the model read; a number with no source says so), with Read in context (a Bible at the verses, a commentary's whole section in the panel beside the Bibles); Save to the notebook collecting new notes keeps the answer as a note (`barley_ai::as_note`: the question as title, who wrote it and when, the sentences the checks marked saying why, strict mode's sentences only when it is on, the sources listed), linked to the passage. *2026-12-20, word studies and the whole Bible:* with Word studies on (the reader's choice, off by default: with Gemma 4 E2B on the 53 questions they took room from the commentaries, so 45 answers were good instead of 50 and 13 were incomplete instead of 3; ai-spike REPORT), the sources also hold the lexicon entries for the passage's words the question names (a form of the word: "wrestled" for "wrestle"; the original word, its gloss and which English word it stands behind; at most two) and dictionary articles on question words that are also in the passage ("list" in "List what love is" is no topic; prose only, not lists of references); together a third of the room the Bibles leave. Read in context opens a lexicon entry as the word study of its word, a dictionary article in the panel. An empty About box (Whole Bible) asks about the whole Bible: the first Bible's verses holding the question's words in any form ("forgiveness": forgiv*) are ranked (most of its words, then most often, then shortest; at most two from a book; eight at most, in Bible order) with dictionary articles on the topic; a saved answer links the verses it cites; a question naming nothing to look for, or words no verse has, is an error that says so. *2026-12-20, a paired computer's model:* Settings › Study assistant › On your other devices: Look on my devices asks each paired device what it answers with (or why not: "couldn't be reached", "doesn't answer other devices' questions"); Use, and the Ask tab says the question goes to that device, encrypted. On the computer, "Answer my other devices" (off by default). Tested end to end: the emulator asking the desktop's Gemma 4 E2B in `--sync-background`. Sync now keeps its UDP port across restarts and puts a device's newest addresses first, so devices are found where they were on networks without mDNS. *2026-12-20, follow-up questions:* under an answer, Follow up asks about it: the earlier sources keep their numbers and the new question's are added after them (`barley_ai::follow_up`); the model is given the earlier questions and only their answers' sentences that passed the checks, as "not a source" (`ask_with`, 1,500 characters, the latest first); the earlier turns stay above, their source numbers still tappable; after three follow-ups the tab suggests a new question. Save keeps the whole conversation as one note (each question in bold before its answer; later turns are added to the same note, its passages the union of the cited ones). Measured with 12 two-step questions (ai-spike REPORT): every follow-up understood what it referred to; a whole-Bible verse that asks a question now comes with the next verse (Matthew 18:21-22), which fixed "How many times should we forgive?". Still to add: the judge prompt run on weak sentences, commentaries for whole-Bible questions.
  5. **Summaries and outlines** of a passage, chapter, commentary or book section, or notebook (at least the computer tier); study guides and discussion questions.
  6. Semantic search for books and commentaries (a small embedding model, indexes built on the device while charging, D13).
  7. Speaking to it (Gemma 4 audio or whisper.cpp).
  8. A phone using a paired laptop's model over sync. *An earlier, simpler way, 2026-12-20 (the user's idea: stronger models for weak phones, kept FOSS and private where possible):* **a model on a server the user chooses** (D22: never preset), in Settings › Study assistant › On a server: an address, a key only if the server needs one, the model found by asking the server. It speaks the OpenAI-style chat API (`barley_ai::server`; sent by `sheaf-fetch`'s `call`), so it works with the user's own computer (llama.cpp's `llama-server`, Ollama, LM Studio, LocalAI, vLLM) and with services (Proton Lumo's API, Maple, others). Plain http only to the user's own network (private and Tailscale addresses, `.local`), reached directly; https elsewhere, through Tor when it is on; redirects refused (the key would follow). Barley still retrieves and checks; only resources whose licence also has `redistribute` are sent (a licence that lets anyone pass the text on lets it go to a server); the Ask tab says where the text goes. The request asks the chat template to leave thinking out (`chat_template_kwargs`; without it Gemma 4 wrote its reasoning into the answer on llama-server), sent again without it if a strict service refuses the field. Works on Android, where models on the device wait for the phone measurements. The key is kept in `assistant.json` (owner-only, not synced or backed up). Tested against llama.cpp's own server with Gemma 4 E4B, and on Groq's free tier with the 53 questions (`ai-spike/REPORT.md`): Qwen3.8-27B made no wrong answer, gpt-oss-120b two subtle ones, at under a second to the first word. Reasoning models get extra room (their thinking counts against the limit) and their 【1】 citations are read as [1]. A saved key is never shown again (Blitz doesn't mask password fields). Still to add: Find models lists every model a service has, speech and safety models included; pairing over sync (this step), certificates of one's own for https at home.
  9. Web search with permission each time.

**Phase 5: Study depth**
- Importers, Priority 2.
- Syntax and morph search UI, Passage and Exegetical guides, word study, entity browser, maps, timelines, apparatus view, page-milestone citation, sermon/study documents, CRDT sync.

**Phase 6: The app**
- A full cross-platform Rust study app (Linux, Android, then Windows, macOS, iOS, web).
- Local AI assistant grounded in the tool server, with citations.
- Translation-team integration (USFM compile, D9).
- Publisher onboarding (optional encryption, D12).

---

## 9. Open questions

1. **Names** (D18). Checked 2026-11-29 via web, crates.io and GitHub only. No direct USPTO/EUIPO search yet.
   - **Scrollwork: taken.** scrollwork.app is a live Bible app, in exactly our field. Also a JS motion library (dockster/scrollwork) and a SCROLLWORKS mark (audio software).
   - **Sheaf: usable but not clean.** "Sheaf" is an open-source (AGPL) plural-system-tracker app on iOS and Android (Lupine Systems, sheaf.sh), a Kubernetes bundling tool (bryanl/sheaf), and a maths crate. None is in our field, and I found no registered mark, but it hurts searchability.
   - **App-name round 2** (simple words only; checked 2026-11-29 with web, crates.io and GitHub):
     - **Barley: clean.** No Bible app, no Bible repos, crate free. The two old BARLEY software trademarks are listed as dead. It pairs with Sheaf: Ruth gleaning sheaves at the barley harvest (Ruth 2), and the five barley loaves that fed the 5,000 (John 6:9).
     - **Almond:** no Bible app, but a church holds an ALMOND service mark for religion courses, and the crate is taken. Jer 1:11–12: almond (*shaqed*) and "I am watching (*shoqed*) over my word".
     - **Loaves:** clean, but an odd name for an app.
     - **Taken:** Waymark (a Bible app, plus registered marks), Wellspring (devotional apps), Ponder (a Bible app with Strong's), Lamp (crowded), Plumb (a Christian recording artist), Cedar (AWS policy language), Sycamore (a big Rust web framework).
   - **App-name round 3** (checked 2026-11-29):
     - **Patmos: clean.** No Bible app, no Bible repos, crate free. Rev 1:9–11: John, exiled "for the word of God", is told "What thou seest, write in a book". This fits users in closed countries.
     - **Rightly: clean.** No Bible app, crate free. 2 Tim 2:15: "Study to shew thyself approved… rightly dividing the word of truth".
     - **Taken or crowded:** Manna (many Bible apps), Wordwell (three vocabulary and word apps), Concord ("Concordance" Bible app, crate taken), Apollos (an academic theology imprint of IVP, plus Bible repos).
   - **App-name round 4** (checked 2026-11-29). **The user likes Patmos.**
     - **Patmos caveat:** a **registered, live US mark "PATMOS"** (reg. 7441099, Class 42 computer services) is held by Patmos Hosting, Inc., a web host. Our app would be Class 9 downloadable software (and Class 42 if we run a web version), and the two may share an audience. **Get a trademark attorney's opinion before adopting it.** A compound such as "Patmos Bible" or "Patmos Study" may reduce the risk.
     - **Clean (web, crates.io, GitHub, quick trademark search):**
       - **Ephesus:** Acts 19:9–10, Paul taught daily in the school of Tyrannus "so that all they which dwelt in Asia heard the word".
       - **Siloam:** John 9:7, "Go, wash in the pool of Siloam… and came seeing".
       - **Pisgah:** Deut 34:1, Moses sees the whole land from the top of Pisgah. Only the crate name was checked.
     - **Taken:**
       - Tabor (an existing free Bible app).
       - Horeb ("Horeb Reference Bible" Android app, plus a filed mark for a biblical-studies app).
       - Nebo (the MyScript note-taking app, from memory).
       - Antioch (church apps).
   - **Siloam trademark check** (2026-11-29; the user likes Siloam, "Sent", John 9:7). Trademarkia lists 12 US records:
     - **Live, most relevant:** SILOAM, reg. 2396556, **Class 16: "books, pamphlets, catalogs and booklets dealing with health and religious subjects"**. Owned by Plus Communications, Inc. (Lake Mary, FL; originally Strang Communications, i.e. Charisma Media's former health imprint). Registered 2000 and renewed 2021. **This is a Christian publisher, and our app distributes religious books**, so related goods are possible.
     - **Live, lower risk:**
       - SILOAM VISION (Classes 10 and 42, medical CT equipment, registered 2026).
       - SILOAM (Class 25, apparel).
       - A West Siloam Springs food hall (Class 43).
     - **Dead:** SILOAM PRESS (Class 9 audio/video, abandoned 2003), plus SILOAM marks for eyeglasses, a band and a clinic.
     - **Outside the US:** Siloam Hospitals' "MySiloam" patient app (Indonesia), Siloam Technologies (Singapore AI/edtech), Siloam Tech Co. (fintech). None is in Bible software. EUIPO and WIPO were not searched directly.
     - **No Siloam Bible app or Bible software found.**
     - **Verdict: moderate risk**, about the same as Patmos. One live mark sits in an adjacent field (Christian books versus a Patmos computer-services mark). Needs an attorney's clearance opinion before launch. A coexistence or consent letter from the mark owner is a possible route.
   - **Barley deep check** (2026-11-29). **Adopted.** Trademarkia: 325 US "barley" records, all pages reviewed.
     - **No live US mark for BARLEY covers downloadable software (Class 9) or a Bible, religious or study product.**
     - The two old software marks are dead: Plain LLC (Class 9, cancelled 2020) and Barley Sober (Class 9 mobile app, abandoned 2023).
     - **One to watch:** reg. **6540967** BARLEY, Kafuring Management USA LLC (Chicago hair and beauty brand), Class 42. Its long list of services includes "computer software design; maintenance of computer software", alongside biotech and cosmetics research. Its 6-year Section 8 declaration of use is due by 2026-10-26 to 2027-10-26 (grace period after). Unused services are likely to be dropped then. **Low risk:** design services for others in the beauty trade, a different market.
     - **Others are irrelevant:** brewing, food, hair, legal services (Barley Snyder), baseball, ink, recipes (Barley & Sage, Class 9).
     - **Unregistered uses:**
       - Barley (Toronto HR compensation SaaS), acquired by Workleap in July 2025 and being folded into Workleap. No US or Canadian mark found.
       - "Barley – Workout Tracker" (iOS, Nov 2025).
       - Farm, brewery and event apps.
       - None in Bible or study software.
     - **Canada and EU:** no BARLEY software marks found via aggregators. EUIPO and CIPO were not searched directly.
     - **Domains:**
       - `barley.app`, `barley.org`, `barley.dev` and `getbarley.app` are taken.
       - `barley.bible`, `barley.study`, `barleybible.org`, `barleystudy.org` and `barleyapp.org` had no DNS records, so they may be available; check with a registrar.
     - **To do:**
       - Attorney knock-out search, then file our own BARLEY mark in Classes 9 and 42 for Bible-study software.
       - ~~Register the domains.~~ Done: barleybible.org/.com and sheafpack.org/.com (D41).
       - Reserve the store listings, GitHub org and crates (`barley-*`).
   - **Clean candidates found:**
     - **Inkhorn** (Ezek 9:2, the scribe's writing case): no crate, no app, only tiny repos. Caveat: "inkhorn term" means a pedantic word.
     - **Hexaplar**: no crate and no repos, but it sits next to the Hexapla Institute (Septuagint research).
     - **Ostraca**: no crate, only tiny repos.
     - **Interlinea**: no crate, only tiny repos.
   - **Format name proposal: "Sheaf"**, extension `.sheaf`.
     - A sheaf is a bundle of leaves, a biblical image (Gen 37, Ruth 2, Ps 126:6).
     - In mathematics, a sheaf is data attached consistently to regions of a space, which is literally our annotation layers over word ranges.
     - The crate `sheaf` is taken (an unrelated maths library), so crates would be `sheaf-*`. `sheaves` is free. I found no existing `.sheaf` file format.
   - Earlier shortlist, checked 2026-11-29. The crates.io name is free for all of these, and I found no Bible software using them:
     - **Hexaplar**: Origen's six-column aligned Bible. Note that the Hexapla Institute and a "digital hexapla" project exist nearby.
     - **Interlinea**: Latin, "between the lines".
     - **Anagnosis**: "the reading", from 1 Tim 4:13.
     - **Scrollwork**.
     - **Ostraca**: pottery shards that carried messages; fits the distribution and repo layer.
   - Taken or crowded: Catena (a popular app), Hexapla, Lampstand (many Bible repos), Kerygma and Emmaus (apps), Selah, Berean (BSB), Verbum (a Logos brand), Lumen, Glossa, Scholia, Koinonia.
   - **Before committing:** do a trademark search (USPTO/EUIPO) and check domains and app stores.
2. **Licensing.** Code (D16: MIT OR Apache-2.0) and spec (D17) are settled. Still open:
   - **CLA or DCO.** A CLA keeps relicensing possible (e.g. future exceptions). A DCO is lighter for contributors.
   - **SWORD compatibility.** SWORD appears to be **GPL-2.0-only** (per Debian's copyright file; verify against upstream COPYING). GPL-2.0-only code **cannot** be combined with GPL-3.0 code, so no SWORD code may be ported into our repositories. The converter is a separate independent implementation (D27).
3. **UI toolkit:** settled (D19). Remaining risks below.
   - Every existing Bible app uses an HTML engine for text (§3.5).
   - **Decided (D19): Dioxus with Blitz**, and the webview as fallback. Remaining Phase 0 work: test on an Android device, check interactive selection and copy, and spot-check the webview fallback.
   - Decide after the Phase 0 spike.
4. **Rich-text body:** USJ as-is, or a constrained subset or extension for books (tables, images, page milestones).
5. **Word-ID scheme** for published texts versus drafts, and how anchors migrate across resource versions.
6. **Canonical morphology scheme**, and how the crosswalks are maintained.
7. **Optional encryption design** (D12): key delivery, what stays plaintext, and how to keep the open core independent of it.
8. **Search:** whether FTS5 alone is enough for Greek and Hebrew (needs a custom tokeniser or normalisation), or Tantivy is required for the app.
9. **Governance:** spec versioning, a registry of profiles, layers and reference schemes, and outreach to CrossWire, STEPBible, Clear Bible, unfoldingWord and the Scripture Burrito maintainers.
10. **Verify:** the current state of Turso, Scripture Burrito, USJ and Macula, and every license in §6.
11. **Local AI (D36):** how Sheaf lists files that are not SQLite (model weights) in a signed repository while staying app-neutral; how answers are judged (the question set, by tier); which model per tier after the spike.

---

## 10. Workspace contents
- `PLAN.md`: this document.
- `CLAUDE.md`: guidance for AI assistants working in this repo.
