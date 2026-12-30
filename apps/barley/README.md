# Barley

Bible study, offline and open. This is the first reader: parallel texts, tap-a-word study, interlinear and search, on top of Sheaf resources.

![Word study](shots/01-hebrew-word-study.png)

| | |
|---|---|
| ![Greek](shots/02-greek-word-study.png) | ![Interlinear](shots/03-interlinear.png) |
| ![Strong's search](shots/04-strongs-search.png) | ![Phone](shots/06-phone.png) |
| ![Greek lexicon](shots/09-lexicon-greek.png) | ![Hebrew lexicon](shots/10-lexicon-hebrew.png) |

Screenshots are rendered by `barley-shot` (the real app, headless, CPU renderer).

## What it does

- **Parallel reading**, verse by verse, of every resource in the library (here WLC, NA28 and BSB). Navigation uses KJV numbering, mapped through each resource's own declared mappings, so the Hebrew Mal 3:19 appears at Mal 4:1 labelled with its own number. A verse a resource omits is shown as omitted, never filled from a neighbour.
- **Tap a word**: it and every aligned word in the other columns light up. The study panel shows lemma, transliteration, gloss, Strong's (tap to search), readable grammar for OSHB and Robinson codes, aligned words, ketiv/qere, editions, footnotes, occurrence counts, and how the BSB translates that Strong's number.
- **Lexicons**: with STEPBible's TBESG (Greek, Abbott-Smith) and TBESH (Hebrew, with Strong's definitions from OSHB) installed, the study panel shows the word's entry: headword, gloss, part of speech, other senses that share the number, and the formatted definition. Its cross-references open the verse when the library can map them.
- **Interlinear** cards for Hebrew and Greek. Hebrew glosses come from the BSB alignment.
- **Search** by words in any script (`loved world`, `λόγος`, `אלהים`) or by Strong's (`H430`, `G26`). Results open at the verse.
- **Search by form** (the Hebrew and Greek's `morph.*` layers): `@aorist+imperative` or `@qal+perfect` (words of the readable grammar, `imperat*` for the start of one), `@V-AAM-2P` or `@V-?AM*` (a code, `*` and `?` as wildcards; a Hebrew pattern may match one part of a code with prefixes, so `@Vqp*` finds `HC/Vqp3ms`), `G25@V-AAM*` (a Strong's number in that form, on the same word), `H430 H1254` (both in one verse). Word study's Grammar line has "find this form" and "this word in this form" (`barley_core::form_pattern`: a Hebrew code without its prefixes and suffix).
- **Search options** (on the results): All words, Any word or Exact phrase; Whole Bible, Old Testament, New Testament or the current book; only the Bibles shown. Typed syntax works in every mode: `"exact words"`, `-word` to leave one out, `lov*` for words starting so, `recieve~` for words spelt nearly so (Sheaf's `SearchTerm`: one letter off in words of four to six letters, two in longer ones), `"God light"~10` for words within ten of one another. Recent searches are kept (`reading.json`) and listed for a tap.
- **Phone layout**: columns stack and the study panel moves to the bottom.
- **Pick, copy and share verses:** tap verse numbers to pick a range, then Copy (with headings, verse numbers and required attributions) or, on Android, Share.
- **Commentary:** with a commentary installed, pick verses and press Commentary. The panel shows entries that cover them (never a neighbour's), then chapter and book introductions. The Bible text a commentary quotes is not repeated, and cited verses open in the reader. 
- **Cited elsewhere:** below a passage's commentary entries, every other commentary or dictionary entry that cites it (the verse, a range holding it, or its chapter), with the words around the citation. Found through the `ref` value index.
- **Dictionaries:** tap a word and press its name under Dictionaries, or search for it. Only entries with exactly that headword are offered. Links between entries open in the panel.
- **Search** covers Bibles, commentaries and dictionaries. Commentaries and dictionaries are listed as closed groups above the verses, with snippets.
- **Header and tabs (2026-12-13):** ☰ on the left (Notes and bookmarks, Labels, Reading plans, Listen, Library, Sync, Settings), ‹ reference › in the middle with the shown Bibles named under it, search on the right (words, Strong's numbers, or a reference to go to). On other screens the middle is "‹ John 3", back to reading. Below, a row of tabs, one per open book (at most 10): tap to show or hide (shown ones are side by side, in tab order), hold (or right-click) for its menu (Interlinear for Hebrew and Greek, Move left/right, Close), + to open another by kind (Bibles, commentaries, dictionaries; chips filter the list) or get more from the Library. A commentary or dictionary tab is shown alone in place of the Bibles: a commentary follows the chapter (‹ › steps chapters), a dictionary has a word box (‹ › steps entries). Interlinear (from any Bible's tab) shows the installed Hebrew or Greek above, even with its tab closed. Open tabs are kept in `reading.json`. Settings › Crash log shows panics recorded beside the library (`crash.log`).
- **Getting around:** tap the chapter title for a book grid (Old Testament, New Testament, other books) and then a chapter grid, with the recently visited chapters on top. Swipe left or right on the text (touch only, long and clearly sideways) for the next or previous chapter. Reading runs on: the chapters before and after load as you scroll near either end (chapters more than eight screens away are dropped), the chapter at the top becomes the current one, and a "Continue to …" link ends the last one loaded. Back (Android's button or gesture, Escape on the desktop) closes what is open (colour menu, note editor (saving it, like ×), panels, a pick, other screens, search results), then returns to the place the last jump came from; with nothing left, Android leaves the app. Barley reopens where you left off, with the same columns shown (`reading.json` next to the library).
- **Settings:** text size (85–175%, every font size scaled) and theme: light, dark, or on Android matching the phone's dark mode as it changes. Kept in `settings.json` next to the library; the Android status and navigation bars follow the theme.
- **Reading display:** words of Jesus in red where a Bible marks them (KJV, WEB; a setting); footnotes (`*`) and cross-references (`†`) open in a box under their verse, with references as links; the BSB's parallel passages show under its headings; line spacing (Compact to Wide); the font of the text read (Gentium, bundled, or the system's serif or sans-serif; Hebrew and Greek keep their own); side margins (Narrow to Wider); **fullscreen** (☰ › Fullscreen, or F11 on a computer): no header or tabs, and on Android no system bars; Back, Escape, F11 or the small "Exit fullscreen" button bring them back; keep the screen on (Android); **paragraph mode** when one Bible is shown: verses flow as the text's paragraphs and poetry lines (`paragraph.before`, even mid-verse), with tappable verse numbers, labels, notes and footnote boxes between paragraphs.
- **Backup and restore** (Settings): one JSON file with notes, labels, plans, settings, reading place and the lists of trusted keys, repositories and resources (never the sync keys or the resources themselves). Restoring shows what the file holds first, merges notes and plans, and trusts a key only when it is ticked.
- **Sync between devices** (Settings): one device shows an invitation (a QR code and text, valid once for ten minutes); the other pastes it and joins. From then on notes, bookmarks, labels and reading progress go directly between the devices whenever both run Barley on the same network, encrypted end to end (`barley-sync`, PLAN D32), merging like notes import; where you are reading stays per device. Away from home (off unless chosen): the public iroh relay or your own (https; paste its certificate if self-signed); the relay passes only encrypted data but sees the devices' internet addresses. On the desktop, "Keep syncing after Barley closes" (on by default) leaves a windowless `barley --sync-background` running after the window closes; opening Barley stops it first. A note edited on two devices before they sync keeps both versions (the other as a marked conflict copy). Sync folder: also sync through a folder that Syncthing, a USB stick or a Nextcloud client copies between devices (choose the shared folder on each); each device writes only its own encrypted file under "Barley sync". Devices can be removed; a device can stop syncing. Android holds a Wi-Fi multicast lock while sync runs, so devices can find each other.
- **Reading plans** (Plans): seven built-in plans (the Bible in one or two years, the Bible in a year in the order of events, the Old Testament in a year, the New Testament in 90 days, the Gospels in 30 days, Psalms and Proverbs in a month), made from the KJV chapter and verse counts and balanced by verses. The order of events is our own arrangement (`plans::CHRONOLOGICAL`, a test checks every chapter is in it once): Job after Genesis 11, psalms beside David's life, the prophets beside the kings they spoke to, the letters within Acts. Day by day with ‹ ›, tick a reading or open it, ahead/behind/on schedule, start again or stop, or start part way through ("Already part way…" marks the days before as read). Days are counted in the phone's local calendar. Any chapter can be marked read at its end; read chapters show in the chapter chooser and as progress by book. Kept in `progress.json` next to the library.
- **Devotionals** (books read by the calendar, Sheaf SPEC §14 `day`): the Reading plans screen starts with "Today, 24 December 2026" and each installed devotional's readings for today (Morning, Evening), which open the book there (`Library::devotionals_on`; in a year without 29 February the 28th shows both days). `sheaf-import-sword` converts CrossWire's devotional modules; SME (Spurgeon's Morning and Evening) and Daily (Bagster's Daily Light) are in the project library.
- **Reading reminder** (Settings › Reading reminder › Each day, at a time in steps of 15 minutes): one notification a day, even with Barley closed, listing what each reading plan still has for the day ("and N days to catch up" when behind) and today's devotional readings; none on a day whose readings are all ticked. Barley works out the next 60 days (`barley_core::reminder`) and hands them to the system, updating them as readings are ticked. Android: an inexact alarm (`AlarmManager.setAndAllowWhileIdle`: Android may deliver it up to an hour late, the price of not asking for the exact-alarm permission), `ReminderReceiver` set again after a restart, an update or a clock change, and Android 13's notification question when turned on (Settings warns while notifications are off). Linux: a systemd user timer (`~/.config/systemd/user/barley-reminder.{timer,service}`) running `barley --remind <settings dir>/reminders.tsv`, which shows the day's line through `notify-send` or else `gdbus`; turning it off disables and removes them. Windows: not yet.
- **Compare and Passage Guide** (on picked verses, 2026-12-24): Compare shows the verses in every installed Bible, shown or hidden, in the side panel. Guide adds, from `barley-core::guide` (`Library::passage_guide`): the commentaries with an entry on the verses (Read them opens the commentary panel), their Hebrew and Greek words with a Strong's number (lemma, transliteration, gloss, times here and in that text, the rarest first; one opens word study at its place), capitalised words inside sentences that have dictionary articles (names, mostly), what else cites the verses, and the user's notes on them. At most 60 words and 30 names, so a guide to a whole chapter stays quick (about 0.7 s for John 3:16 with 15 resources).
- **Listen** (top row, or on picked verses): reads the chapter aloud in the first translation shown, verse by verse, marking and scrolling to the verse being read and going on into the next chapter. Pause and Play (on from the verse being read), Stop, Slower/Faster, Repeat (the chapter, or the picked verses, again at the end), a sleep timer (15, 30, 60 minutes). Several picked verses are read as a passage that ends there (or repeats). On Android it goes on with the screen off and in the background: a media notification and lock-screen controls (play/pause, previous, next, stop), headset and Bluetooth buttons, a pause when headphones are unplugged or a call comes in. Next goes to the next chapter; Previous to the start of the chapter, or from its start to the chapter before. While reading, Barley plays silence alongside the engine's voice: Android gives the media buttons to the app it hears playing, and the voice comes from the engine's own process. Android uses its own text-to-speech service with any installed engine (eSpeak NG or RHVoice from F-Droid; Barley asks for an installed one when none is the default, and asks an engine with no voices to install them); Linux uses speech-dispatcher (`spd-say`). An engine that never starts is reported after 15 seconds. **In the car (Android Auto, Gearslip):** `BrowseService` (a framework `MediaBrowserService`, exported) and the `com.google.android.gms.car.application` meta-data (`android-res/xml/automotive_app_desc.xml`) make Barley a media app on a car's screen; Gearslip, the open-source alternative to Android Auto, finds media apps the same way. Both are plain manifest entries, no Google library. (The meta-data is commented out in `AndroidManifest.xml` and turned on by `tools/release-apk.sh` after dx's first build, which lacks Barley's resources.) The car's list comes from Rust (`speech::browse`, kept in `files/listen-browse.tsv`): the place being read ("Continue reading") and the chapters left of each reading plan's next day. Choosing one reads it (`open:<id>`); a voice request ("play John 3 on Barley", `onPlayFromSearch`) is read as a reference ("first John chapter 3 verse 16" is 1 John 3:16), and one Barley can't find or doesn't have is shown on the car's screen as the player's error, never read from somewhere near it. Play with nothing being read starts where reading stopped. The media session is the process's (`BarleyMedia`), shared by the activity and the browse service. Barley must be running on the phone: the app is Rust inside the activity, so a car's Play with Barley closed tries to open it (Android allows that only sometimes from the background) and otherwise says "Open Barley on your phone, then play again"; a press Barley doesn't see within 30 seconds is dropped. Android Auto shows apps not installed from the Play Store only with its developer setting "Unknown sources" on. To try the browse service without a car: a small client that connects a `MediaBrowser` to `io.github.barley_bible.barley/dev.dioxus.main.BrowseService`, lists the root and calls `playFromMediaId`/`playFromSearch`.
- **Bookmarks and labels (D31):** pick verses, then Label: tap a label to put it on those verses (or take it off), or Remove labels. Labels have a name, one of eight colours and a style: highlight, a marker beside the verse, or an underline. Four default labels (Yellow, Green, Pink, Purple) can be renamed or deleted; **Labels…** makes, edits, reorders and deletes them (deleting asks whether bookmarks left with no label go too). A note is a bookmark with text and can carry labels too.
- **Notes:** add a note to picked verses; it shows under those verses beside every Bible, and on the Notes screen (Notes and bookmarks) in Bible order, with a search box and label filters. Note text takes light Markdown (`# heading`, `- list`, `**bold**`, `*italic*`), and references such as John 3:16 become links to the verse. Notes are kept in `notes.json` next to the library (the previous version as `notes.json.bak`). An unreadable notes file is left alone, and Barley says so instead of saving over it. **Export notes…** saves them all in one file (the same format, with deletions); **Import notes…** merges such a file in: the newer version of each note wins, a note deleted on either device stays deleted, and a bad file changes nothing.
- **Library**: install, update and remove resources from signed packs and repositories chosen with the system file picker (desktop and Android), opened with "Open with" or "Share" on Android, found on USB sticks and SD cards (`/media/$USER/…`) or in the app's inbox, or in any path you type (desktop). Everything is checked before it is shown as good and again in full at install. Altered files, packs from unknown keys and rolled-back catalogues are refused, and the reasons are shown.

Everything except drawing lives in [`crates/barley-core`](../../crates/barley-core), which has its own tests.

## Library and trust

![Library](shots/08-library.png)

Barley keeps its data in one folder (`~/.local/share/barley` on Linux, the app's private storage on Android):

```text
library/<resource id>.sheaf   installed resources, each with a .manifest.json install record
trust.keys                    publisher and repository keys you trust
inbox/                        drop packs or a repository folder here
notes.json                    your notes (readable JSON; notes.json.bak is the previous version)
repos.json                    newest catalogue seen per repository (blocks rollback)
```

Barley installs only packs signed by a key it trusts:
- a key listed in `trust.keys` (`sheaf-key …`);
- or a key certified by a listed **root** (`sheaf-root …`), whose certificate travels inside the pack or catalogue. Apps will ship a single root line, so new or replaced signing keys need no update on the device.

**Your own files and publishers** (PLAN.md D28):
- Choose a `.sheaf` file (for example a Bible you converted) and confirm the warning. Barley rebuilds it without running any SQL in it, labels it "your own file, not verified", and never lets it replace a verified resource. Unsigned *packs* are still refused.
- To trust a publisher, paste their `sheaf-key` line (desktop) or choose their `.pub` file, compare the fingerprint with them another way, and confirm. `sheaf fingerprint x.pub` shows it. Secret and root keys are refused.

A repository or pack can never make itself trusted. **Signed trust updates** (`trust.sheaftrust`), signed by a trusted root, carry revocations and new keys. Barley applies them wherever it finds them: on a USB stick, in the inbox, or in a repository. It applies each update once and never an older one.

Until the project's keys exist (`sheaf/docs/key-ceremony.md`), place a `trust.keys` yourself. Once they do, a new installation starts with the project's root key and lists the project library (`https://barley-bible.github.io/library/`, see `barley-core::store::defaults`). Barley doesn't contact it until you press Refresh, and a device that already has its own trust file or repositories is left alone.

## Online repositories and Tor

![Online repositories](shots/11-online.png)

Add a repository's address in the Library (`https://…`, or `http://….onion` with Tor). Barley:
- downloads the whole signed catalogue, so the server learns nothing about what you browse;
- keeps it, so the list also works offline;
- downloads a pack only when you install it, checks it against the catalogue's size and hash as it arrives, then installs it with the same checks as a USB stick.

HTTPS uses the system's own certificates; no bundle is shipped.

Tor is not built into Barley (PLAN.md D24). Use the Tor app you already have:
- **Android:** run [Orbot](https://guardianproject.info/apps/org.torproject.android/), which is FOSS and on F-Droid. In VPN mode it covers Barley with no setting; leave Barley's Tor switch off. In proxy mode, turn Barley's **Tor** switch on.
- **Computer:** run Tor Browser or the `tor` service and turn **Tor** on.

Barley finds Tor on `127.0.0.1:9050` or `9150` and sends host names to it unresolved, so lookups don't leak and `.onion` works. If Tor is on but not running, Barley says so and doesn't connect directly. Where Tor itself is blocked, Orbot's and Tor Browser's bridges (obfs4, Snowflake) get through.

## Updates

Settings › Updates has **Check for updates** (see D37 in `PLAN.md`). Nothing is contacted until
you press it, or tick **Check for updates automatically and tell me** (off at first; once a day while Barley is open); it goes through Tor when that is on. Barley reads a
small signed release file, and offers a build only if its number is higher than its own and the file is signed
by a release key that one of the roots Barley was shipped with has certified. Keys and roots you added yourself
don't count here. On Linux, "Download and install" then:

1. downloads the archive and checks it against the size and SHA-256 in the signed file;
2. unpacks only the program, and starts it once to ask which build it is;
3. keeps the running program as `barley.previous` and puts the new one in its place;
4. offers to restart. If the new version twice doesn't get through its start, the previous one is put back.

On Android, Barley checks the downloaded APK the same way, and that it is Barley and the build the signed file
names, then opens Android's installer with it. Android asks you to confirm, and accepts only an APK signed with
the same app key. The first time, it also asks whether Barley may install apps, before anything is downloaded.
Android closes Barley while replacing it; press Open at the end. There is no going back to an older version by
itself: Android doesn't allow it. Tested on the plain AOSP emulator (2026-12-21): updating, cancelling, a
mislabelled APK, and one signed with another key.

From the Debian package (`.deb`), Barley checks the package the same way: that it is Barley at the version and build the
signed file names, and that the program in it runs here and says so. Then it installs it with `pkexec apt-get install -y
FILE`: the system asks for your password, and Barley says how it went (cancelled, not allowed, or apt's own error, with the
`sudo apt install` line to do it by hand); restart Barley afterwards. It used to open the package with the software
installer, but COSMIC Store (and others) show a package that is already installed as installed, with only Uninstall, so an
update couldn't be installed there (found with 1.3, 2026-12-23). Without `pkexec`, the software installer still opens it.

On Windows, Barley checks the setup program against the signed file, starts it, and closes so that its files can be
replaced; the setup offers to start Barley again at the end.

**Offer beta versions too** (off at first) also looks at the newest beta: the next version, published before everyone
gets it. It is signed the same way; once it is released to everyone, it is the same files.

**Update from a file…** is for a device without internet: choose `barley.release` and the download that came with
it, from a USB stick or someone else's copy (on Android press and hold the first to choose two; on Linux one is
enough if they are side by side). They go through the same checks, and nothing is fetched.

Only the builds our release tools make (`tools/release-linux.sh`, `tools/release-apk.sh`, which set `BARLEY_RELEASE_BUILD`) update themselves; a copy built from source says to get new versions where you got it. If Barley
can't write its own program file (it was installed by the system), it says so and changes nothing. Packagers can
leave the whole thing out: `--no-default-features --features gpu,local-ai`, or `tools/release-apk.sh --no-self-update`,
which also leaves out the permission to install apps.

## Packages

`tools/release-linux.sh` makes the tarball (unpack, `./install.sh`, for the current user) and a Debian package
(`barley_<version>-<build>_amd64.deb`: double-click to install with the system's software installer, which also
uninstalls it). Both need glibc 2.39 or newer (Ubuntu and Pop!_OS 24.04, Debian 13) because they are built there. The
package's program is built with `BARLEY_PACKAGE=deb`, so it updates through the system's installer; it carries AppStream
data (`linux/io.github.barley_bible.barley.metainfo.xml`) so software centres show it.

`tools/release-windows.sh` cross-compiles for Windows on Linux with [llvm-mingw](https://github.com/mstorsjo/llvm-mingw)
(target `x86_64-pc-windows-gnullvm`; `build.rs` puts the icon and version into the `.exe` with its `windres`) and makes
`Barley-<version>-windows-x86_64-setup.exe` with NSIS (`windows/barley.nsi`). The setup installs for the current user
with no administrator rights (`%LOCALAPPDATA%\Programs\Barley`), adds a Start menu entry, and is uninstalled from
Settings › Apps. The library and notes are in `%LOCALAPPDATA%\Barley` and stay. On Windows, Listen uses Windows' own
speech, and the study assistant answers only with a model on a server (no local engine yet). The setup isn't signed with
a code-signing certificate, so Windows SmartScreen warns the first time.

## Run

```sh
# a library is a folder of .sheaf files, e.g. installed with `sheaf install` or `sheaf repo install`
cargo run --release -- --library ~/bible-library --open "John 3:16"
cargo run --release -- --help
```

With no `--library`, Barley uses `$BARLEY_LIBRARY`, or `~/.local/share/barley/library`. On first open it builds the full-text index inside each file: about +5% size, and word search becomes about 50× faster. The text is not changed, and packs never include the index.

Linux builds need the fontconfig development files (`libfontconfig-dev`). The default renderer is GPU (wgpu); `--no-default-features --features cpu` builds a CPU renderer for machines without a GPU driver.

## Test

```sh
cargo test --release            # headless UI tests: taps, typing, navigation, onboarding
cargo run --release --features shot --bin barley-shot -- \
    --library DIR --open "Gen 1" --click-at 640,105 -o shot.png
```

`barley-shot` actions run in order: `--click CSS`, `--click-at X,Y`, `--type CSS TEXT` (types, then presses Enter), `--probe CSS` (prints layout and scroll). `--size 400x800` gives a phone-sized screen.

## Blitz notes

- **Missing borders at fractional scales (worked around):** Stylo snaps border widths down to whole device pixels (a 1px border is 0.73 CSS px at 2.625, a common phone density), and Blitz then rounds layout to whole CSS pixels, so some edges become 0; when any edge is 0 and the others aren't, Blitz draws none of the border. `style::hairline` writes, for the actual scale, the smallest width that never rounds to 0 (1.1px at 2.625, exactly 1px at 1, 2 and 3); `barley-shot --scale` uses the same. Some edges come out one pixel thicker until Blitz rounds layout in device pixels. Not yet reported upstream.

Blitz is pinned to the commit tested in `blitz-spike/` (see `Cargo.toml`). Rules from the spike still apply:

- Use Unicode isolates for mixed-direction text.
- No CSS `ruby`; interlinear uses flex cards.
- No inline padding or margin.

Found while building the app:

- `scroll_into_view` only scrolls the root viewport, so the reader scrolls its own pane by measured offset.
- `mounted` runs before layout, so scrolling waits until layout has run, with a short timed retry.
- `placeholder` text is not drawn, so fields have labelled buttons (Go, Search). Phones need those anyway.
- Inline spans have no layout box. Real taps reach them through text hit-testing; tests tap cards or coordinates.
- Inline hit-testing picks the wrong `<span>` in a paragraph broken by many `<br>`, so lexicon definitions render one block per line.
- Use `flex-basis: 0` plus `min-width` for equal wrapping columns. The `flex: 1 1 18em` shorthand sized columns by their content.

## Android

Barley builds and runs on Android, with no Google services. It was tested on an Android 16 emulator (Pixel 7 profile, x86_64), first with Google APIs and then on a plain AOSP image with none (no Play Services, Play Store or GSF), as a de-Googled phone would run it. Tapping words, swiping to scroll, the on-screen keyboard, search, go-to and the study panel all work. The arm64 APK for real phones also builds.

![Android](shots/07-android.png)

Setup (once): Android SDK, NDK r30 (`sdkmanager "ndk;30.0.16248370"`), `rustup target add aarch64-linux-android x86_64-linux-android`, `cargo install dioxus-cli@0.8.0-alpha.4 --locked` (the `dx` version must match the pinned Dioxus).

```sh
export JAVA_HOME=/opt/android-studio/jbr ANDROID_HOME=~/Android/Sdk ANDROID_NDK_HOME=~/Android/Sdk/ndk/30.0.16248370
# Android picks the GPU route at start (src/lib.rs gpu_backend): OpenGL ES on Mali GPUs, Vulkan
# elsewhere, and the other one next time if a start fails (a crash, or a panic in the first
# seconds). A Pixel 8a's Mali Vulkan driver crashed in its SPIR-V compiler creating the renderer's
# pipelines (2026-12-05); OpenGL ES works there. `--renderer cpu` builds without the GPU.
dx build --android --target aarch64-linux-android --release --renderer native   # phones
dx build --android --target x86_64-linux-android --release --renderer native    # emulator
adb install -r target/dx/barley/release/android/app/app/build/outputs/apk/debug/app-debug.apk
```

Getting packs onto the phone, without `adb`:

- **Choose files…** and **Choose folder…** on the Library screen open Android's own picker (the Storage Access Framework, part of AOSP). It reaches Downloads, SD cards and USB sticks. A folder can hold a repository up to two levels down, as on a USB stick with `<folder>/<repository>`.
- **Open with / Share:** a `.sheafpack` opened from a file manager or browser, or shared from another app, goes to Barley.

`MainActivity.kt.hbs` copies what was chosen into the app's inbox (`index.sheafindex`, `trust.sheaftrust`, `*.sheafpack`, `*.sheaf` and `*.pub` only, at most 1 GiB per file) and writes a marker file that the Rust side watches. Barley verifies everything before listing it as good. **Clear received files** removes those copies; installed resources stay. `AndroidManifest.xml` is dx's default written out as plain XML (dx copies a custom manifest as-is) plus the Open with / Share filters. `MainActivity` also provides the clipboard and the share sheet for verses (winit has no clipboard on Android). Until the default trust store exists, add publishers with their `.pub` files.

Android notes:

- Android draws apps under the status and navigation bars, and Blitz has no `env(safe-area-inset-*)`. `MainActivity.insets()` reports the space the system bars and display cutouts take on each side (in dp, which are Blitz's CSS pixels), the app polls it with the picker marker, and `style::Insets::css` turns it into padding. Tested on the emulator with button and gesture navigation, in portrait and landscape (the button bar moves to the side).
- winit maps the soft keyboard's Enter to the character `"\n"`, not the Enter key, so `is_enter` accepts both.
- Dependencies are FOSS only (PLAN.md D22). Besides our Rust code, the APK contains AndroidX and Material Components (Apache-2.0), and no Google Play Services, Firebase or other proprietary libraries. `cargo deny --all-features check licenses` checks the Rust side.
- **Release APKs** for GitHub Releases (PLAN.md D25): `tools/release-apk.sh --keystore FILE [--target aarch64|x86_64]` builds one ABI, shrinks the Java side (keeping `MainActivity`, which Rust calls over JNI), aligns and signs it, and writes `dist/Barley-<version>-<abi>.apk` with its SHA-256. 21 MB for phones (arm64). The keystore is the project owner's, made once with `keytool` (command in the script) and never kept in a repository; Android accepts updates only with the same key. A throwaway `apk-test.jks` (password `testtest`) sits with the other test keys for trying the script.
- Tested on the release build (x86_64 emulator, 2026-12-03): adding an own file through the system picker, Copy (the verse reaches Android's clipboard), Share (the share sheet opens), notes kept across a restart. 2026-12-04: notes export (Android's save dialog, then the file checked) and import (a new note and a newer version merged; a pack chosen by mistake refused with nothing changed); a highlight made and kept across a restart; the chapter chooser, swiping between chapters (a vertical scroll doesn't turn the page), Back through a jump and out of the app, and reopening at the last chapter after the app was stopped. A format 1 notes file with a highlight converted on first open; a note with references whose link, tapped mid-line, opens the verse; the Label menu, Notes and Labels screens; paragraph mode (a verse number tapped mid-paragraph picks it, labels colour whole verses), a footnote box, and keep-the-screen-on (Android's flag set). Reading aloud with eSpeak NG 1.52 from F-Droid: the AOSP image has no engine (Barley says so); eSpeak, not the default and with no voices, was picked by name and its voices installed; then verses were followed and marked as read. Device sync (2026-12-04): the emulator joined a headless test peer on the host (`barley-sync`'s `peer` example) by a typed invitation; it received 4 notes and the labels, sent its merged copy back, and unmarking and marking a chapter reached the host within seconds, also after Barley was restarted (sync starts by itself once set up). 2026-12-05: switched to the public relay (connected to n0's relay at once), stopped syncing with the old group, and joined a new host peer by an invitation with no addresses, so through the relay; synced at once. Sync folder (2026-12-05): chose a folder in Android's picker (lasting permission granted); a host peer syncing only through its folder, with files copied across by hand as Syncthing would, delivered a new note to the phone, and the phone's file delivered its notes to the host. Reading plans: started on the evening of 4 December in New York (already 5 December in UTC), dated 4 December; ticking day 1, opening day 2's reading, and marking Genesis 4 read at its end counted in the plan. Some buttons were drawn without a border; see the Blitz note on hairlines below (fixed 2026-12-04).
- `AndroidManifest.xml` declares every configuration change an app may handle itself (`configChanges`). An undeclared one makes Android recreate the activity, and Barley's native loop doesn't exit when that happens, so the app freezes. Reproduced 2026-12-03 with a font-weight change before `fontWeightAdjustment` was declared. For changes an app can't declare, `MainActivity.onDestroy` opens Barley again and ends the process when Android is recreating the activity (tested: the app is back at once, no freeze). The cause, winit's Android backend ignoring `onDestroy`, is upstream (`TODO: forward onDestroy notification to application`).

## Fonts

- Ezra SIL, for Hebrew with cantillation.
- Gentium (Regular, Bold, Italic and Bold Italic, version 7.000 from SIL's release), for Greek and Latin.

Both are bundled under the SIL Open Font License. The license texts are in `assets/fonts/`.

## License

MIT OR Apache-2.0.
