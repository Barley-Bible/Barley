# Blitz rendering spike for a Bible study app (Linux + Android)

## Verdict

Blitz is good enough to start on now for this content, if the layout stays within block, flex and inline text, and a webview renderer stays available as a fallback.

The hard part, Hebrew with points and cantillation, polytonic Greek and interlinear cards, rendered essentially identically to Firefox 160. Three gaps matter:

1. Inline bidi isolates and overrides are not implemented.
2. Inline-span margin and padding are not implemented.
3. `<ruby>` is not implemented.

All three have workarounds because we generate our own HTML.

Android is the biggest unknown. I could not test it.

## Method and versions

- Blitz: DioxusLabs/blitz `main` at `c3b584e2f976271684da45fe20cebcae58ae0da3` (2026-11-27), crate version 0.3.0-beta.6. It is in `blitz-checkout/` and unmodified.
- Toolchain: rustc/cargo 1.100.0, x86_64 Linux (Wayland session).
- Build scripts: the only `build.rs` in the Blitz repo is `packages/blitz-dom/src/layout/inline/build.rs`. That is a source module, not a Cargo build script. Dependency build scripts were not audited beyond what cargo ran.
- Headless renderer: my own harness, `harness/` (`blitz-shot`). It uses path dependencies on `blitz-dom`, `blitz-html`, `blitz-paint` and `blitz-net`, plus `anyrender_vello_cpu` (the Vello CPU renderer). It is modelled on `blitz-checkout/examples/screenshot.rs`, so a headless CPU path exists upstream and works.
  - It renders the whole document at 900 px width and scale 1.0 to PNG.
  - Usage: `harness/target/release/blitz-shot content/X.html shots/Y.png 900`
  - It reuses Blitz's `Cargo.lock`.
  - The Linux build needs `fontconfig.pc`. `libfontconfig-dev` is not installed here and I had no sudo, so I used a pkg-config shim in `/tmp/fcshim` (a `.pc` file plus a `libfontconfig.so` symlink). On a normal dev box, install `libfontconfig-dev`.
- Reference engine: Firefox 160.0 (`firefox --headless --screenshot`), at window size 900 wide. Its screenshots are window-height, so pages taller than the window are cropped. No Chromium or wkhtmltoimage is installed.
- Fonts in `fonts/`, all loaded through `@font-face` from `file://` URLs. Each is OFL 1.1.

| Font | Source | License |
|---|---|---|
| Ezra SIL (`SILEOT.ttf`, `SILEOTSR.ttf`) v2.51 | software.sil.org/downloads/r/ezra/EzraSIL-2.51.zip | SIL OFL 1.1. The Hebrew layout tables are MIT/X11 (Hancock/Hudson); see the bundled `Licenses.txt`. |
| Gentium 7.000 (Regular, Italic, Bold) | github.com/silnrsi/font-gentium release v7.000 | SIL OFL 1.1 (SIL Global, 2003-2025). This is the successor to Gentium Plus and covers polytonic Greek. |
| Noto Serif Hebrew Regular | Copied from the local system package at `/usr/share/fonts/truetype/noto/` | OFL 1.1 (Noto Authors). Not downloaded from upstream. |

- Text sources:
  - Hebrew is WLC from OSHB/MorphHB `wlc/Gen.xml` (public domain), Gen 1:1-5, fetched from raw.githubusercontent.com. I re-added maqaf by heuristic: a word with no cantillation mark is joined to the next with U+05BE. Sof pasuq was added at verse end.
  - Greek is John 1:1-3 typed in Nestle-1904 style.
  - KJV Psalm 119 and Psalm 23 came from bible-api.com.
  - Strong's numbers and glosses in the interlinear were typed by hand for the demo. They are illustrative.
- Generator: `content/gen.py` produces the HTML pages.

## Results

Screenshot names follow `shots/blitz-<page>.png` and `shots/firefox-<page>.png`. Interactive tests could not be run (see below).

| # | Item | Verdict | Screenshots |
|---|---|---|---|
| 1 | Hebrew with points and cantillation, `dir=rtl`, `lang=he` (Ezra SIL, Noto Serif Hebrew, system serif fallback, justified, 90 px) | PASS | `blitz-01-hebrew.png` vs `firefox-01-hebrew.png` |
| 2 | Polytonic Greek (Gentium, fallback, NFD input) | PASS | `blitz-02-greek.png` |
| 3 | Mixed bidi, base LTR or RTL | PARTIAL | `blitz-03-bidi.png`, `blitz-03b-bidi-workaround.png`, `blitz-09-repros.png` |
| 4 | Stacked interlinear cards (flex `dir=rtl`, `row-reverse`, inline-block, wrapping, Greek) | PASS | `blitz-04-interlinear.png` |
| 5 | Footnote links, red letters, headings, poetry with hanging indents, footnotes list | PASS with minor diffs | `blitz-05-footnotes-poetry.png` |
| 6 | Psalm 119 (176 verses) | PASS | `blitz-06-psalm119.png` (900x9232) |
| 7 | CSS `ruby` | FAIL (not supported) | `blitz-07-ruby.png` |
| - | Font fallback | PASS | See the notes on test 1 and test 2 below. |

### Notes per item

1. Hebrew (test 1)
   - Blitz is visually near-identical to Firefox.
   - Cantillation and vowel points sit correctly on the base letters: tipcha under shin, the stacked marks on אֱלֹהִים, and the big 90 px בְּרֵאשִׁ֖ית בָּרָ֣א. Nothing is tofu, detached or mis-stacked.
   - RTL order, right alignment, `text-align: justify` and maqaf joins are correct. Line breaks agree with Firefox except where the verse-number margin differs (see the inline-margin bug).
   - With Ezra SIL bundled, the generic `serif` fallback for Hebrew picks Noto Serif Hebrew from system fonts.
2. Greek (test 2)
   - Accents, breathings and iota subscript render correctly, for both precomposed and NFD input.
   - The system generic-serif fallback also covers polytonic Greek.
3. Bidi (test 3)
   - Pass:
     - English paragraph with inline Hebrew and Greek runs.
     - "Gen 1:1" in an RTL paragraph.
     - English words inside an RTL paragraph.
   - Fail:
     - Inline `dir=rtl` spans, `<bdi>`, `<bdo>` and `unicode-bidi` (see bugs 1 and 2).
     - Example: `compare <span dir=rtl>הַשָּׁמַיִם</span>, 7 times` renders with the comma and the 7 reordered before the Hebrew word.
   - Workaround: explicit isolate characters work. U+2067 RLI and U+2069 PDI, or U+2068 FSI and U+2069 PDI, inserted by the generator give correct output (`blitz-03b-bidi-workaround.png`, rows B and C). An RLM after the word does not fix it (row D).
4. Interlinear (test 4)
   - Pixel-for-pixel nearly the same as Firefox for all four layouts. Flex with `dir=rtl` flows right to left and wraps correctly, and `row-reverse` behaves identically.
   - Hebrew pointed words, the transliteration, Strong's and gloss stack correctly, and inline-block cards also work. Greek cards wrap correctly.
5. Footnotes and poetry (test 5)
   - Superscript links, the red-letter span colour, section headings and hanging indents (via `padding-left` plus negative `text-indent`) all render correctly.
   - Minor diffs from Firefox:
     - Blitz ignores horizontal margin on inline spans, so verse numbers sit tight against the text.
     - It does not synthesize bold for an `h3` that is bold plus italic when only Gentium Italic and Bold are loaded. The heading comes out as plain italic.
     - Lines containing `vertical-align: super` have slightly uneven line height (26/28 px versus Firefox's even 27 px).
6. Psalm 119 (test 6)
   - Layout is correct. Timing is below.
7. Ruby (test 7)
   - `<ruby>/<rt>` is treated as plain inline: the annotation sits beside the base at smaller size, with no stacking above. `display: ruby/ruby-text` is ignored too.
   - Use flex cards instead, as in test 4.

### Performance (CPU, release build, this machine)

Psalm 119 is 176 verse paragraphs and about 9,200 px tall.

| Step | Time |
|---|---|
| HTML parse | about 22 ms (every page measured about 20-30 ms) |
| First style+layout `resolve` | about 6 ms |
| Full-page CPU raster, Vello CPU, 900x9232 | about 42 ms |

The pure-relayout timing after a viewport change is not trustworthy and I did not use it. It read as about 0.3 ms, which suggests no relayout actually ran.

A windowed app paints only the viewport, so these numbers are comfortably fast. Interactive scrolling on real GPU or Skia backends was not tested.

I did not test one huge unbroken paragraph. Verse-per-paragraph was used.

## Concrete bugs and minimal repros

All were checked against Firefox 160 (`blitz-09-repros.png` and `firefox-09-repros.png`).

1. Inline bidi isolation is ignored.
   - `<span dir="rtl">` on an inline element is not isolated. Neutrals and numbers after it attach to the RTL run.
   - Repro: `<p>compare <span dir="rtl">אבג</span>, 7 times</p>` renders as `compare 7 ,אבג times`. Firefox renders `compare אבג, 7 times`.
   - Cause: `blitz-dom` passes only a paragraph-level base direction to Parley. See `packages/blitz-dom/src/stylo_to_parley.rs` and `layout/construct.rs`; there is no per-span embedding.
   - Workaround: wrap with U+2067/U+2069 (or U+2068/U+2069) characters in the generator.
2. `<bdi>`, `<bdo>` and `unicode-bidi: isolate` / `bidi-override` have no effect.
   - Repro: `<bdo dir="rtl">abc 123</bdo>` renders `abc 123`; it should render `321 cba`.
   - Repro: `<span style="direction:rtl;unicode-bidi:bidi-override">abc 123</span>` also renders `abc 123`.
   - Repro: `<bdi>אֱלֹהִים</bdi> / <span style="unicode-bidi:isolate">אלהים</span> /` swaps the order of the two words.
   - Workaround: the same explicit Unicode controls (RLO and PDF would be the override equivalents; not tested).
3. Inline margin and padding are not applied. This is known; #256 lists "Margin/border/padding for inline spans (should be bidi-aware)" as open.
   - Repro: `[<span style="margin:0 30px;background:#fcc">AB</span>]`.
   - Workaround: use `&nbsp;`, `inline-block` (works, see the cards and R7), or `letter-spacing`-style tricks.
4. `ruby` is unsupported (see test 7).
5. No synthetic bold or italic when the requested face is missing from the `@font-face` set. Minor: ship real faces.
6. Async `@font-face`: font loading is asynchronous. In my harness, a single `resolve()` plus an `is_empty()` check produced wrong output, with the font silently missing and system fallback shown. Resolving repeatedly until fonts arrive fixed it.
   - Real shells do this in their event loop. Roadmap #119 lists "Delay rendering until critical assets have loaded (Fix FOUC)" as done.
   - Still, for headless export you must pump `resolve`.
7. Not verified: whether Ezra SIL's own OpenType Hebrew layout (GPOS/GSUB for marks) is fully applied. Shaping goes through HarfBuzz-class Parley/swash. The output for Ezra matched Firefox visually, so it appears fine.

## Comparison with Firefox 160

For tests 1, 2, 4, 5 and 6, rendering is essentially identical: glyph shapes, mark placement, RTL flow and card layout. Differences are the bugs above (inline margins, bidi isolates, ruby, synthetic bold) and about 1-2 px line-height unevenness with superscripts.

## Interactive checks (not run)

I did not run a window. There is a Wayland session, but no input-synthesis tool is installed (no `xdotool`, `ydotool` or `wtype`) and no screenshot tool (no `grim`). The following were not tested: mouse selection across RTL/LTR, clipboard copy, scrolling, link clicks, touch.

What the source shows:

- Text selection exists in `blitz-dom` (`selection.rs`, `document.rs`: `get_selected_text`, `extend_text_selection_to_point`).
- Ctrl/Cmd+C copies selected text via the shell clipboard provider (`events/keyboard.rs`).
- Roadmap #119 marks text selection as done for desktop platforms only. Android is not covered.
- Selection correctness with mixed-direction text is untested. Caret motion in text inputs has `TODO: Bidi-aware` markers (`node/text.rs`).
- Keyboard scrolling in blitz-dom is an open issue (#1712).
- Link navigation: not checked in source or in a window.

These need a real-window test before you commit.

## Android

- The repo has an Android path. `apps/browser` has `MainActivity.kt`, `Dioxus.toml` with `android_main_activity`, and `android-defaults = ["skia", "cookies"]`. `blitz-shell`, `dioxus-native` and `accesskit_xplat` have `cfg(target_os = "android")` dependencies on `android-activity`, and `accesskit_android` is present.
- #119 lists "Android: Back button support" as done and "App icon support (cli)" as not done. There is no standalone Android example or build doc beyond the Dioxus CLI route. I did not find an `examples/android`. Treat `apps/browser` plus the Dioxus CLI (`dx`) as the reference.
- I did not run `cargo check --target aarch64-linux-android`. The target is not installed (only `x86_64-unknown-linux-gnu`), and the task said not to install an NDK.
- `blitz-dom` and `blitz-html` should be plausible on Android since they are pure Rust (Stylo, Taffy, Parley), but the default `system-fonts` feature uses fontique, which on Android reads the system font directories. Test it.
- Text selection and the Android IME/keyboard are the weak points.
- The browser app's Android build uses the Skia renderer. The GPU renderers (Vello, via wgpu) need Vulkan; I did not verify which is the default.

## Accessibility (AccessKit)

- A basic tree is exposed through `accesskit`. The `accesskit_xplat` package covers Linux (AT-SPI), Android and others.
- Tracking issue #262 lists as open: incremental updates, ARIA attributes, responding to accessibility events, and better text input.
- Related open issues:
  - #1498: `ActionRequested` events are ignored.
  - #1499: buttons, links and headings have no accessible name.
- Text exposure to screen readers is thin. Expect to do extra work if screen-reader support is required.

## Open issues relevant to us

- #256 Layout and Text tracking:
  - Open: inline-span margin/border/padding, improved baseline alignment, subgrid.
  - Done: `vertical-align`, sub/sup, floats, `writing-mode`, `direction`.
- #119 Roadmap, 0.3 Beta (estimated Aug 2026):
  - 1.0 backlog: more reliable font fallback, font enumeration, `unicode-range`, `font-display`, `@font-face` weight/style ranges, `text-wrap-style`, `line-clamp`, clipboard events, IME/composition, `position: sticky`.
  - Accessibility "richer tree" and text input are unchecked.
- Bidi isolate and embedding work is not tracked in a visible Blitz issue that I found (searches for "bidi" and "hebrew" returned nothing relevant). It would have to be fixed in `blitz-dom` inline construction and Parley.
- #888: `text-overflow` ellipsis.
- #1712: keyboard scrolling not implemented.

## Top risks

1. Android maturity (untested here). Rendering through Skia and the Dioxus CLI looks possible but undocumented, and selection and IME are desktop-first.
2. Inline bidi semantics are missing, so the generator must emit explicit Unicode isolates. This is workable, but libraries that emit `dir=rtl`/`<bdi>` spans will mis-render.
3. Selection, copy and search UX for mixed RTL/LTR text is unverified. A Bible app needs verse-range selection, which is likely a custom feature.
4. Accessibility is immature. If screen readers matter, it is a gap.
5. Beta churn: the project is pre-1.0 with fast-moving dependencies (Stylo, Parley, wgpu), so expect frequent breakage. The repo is already on Rust 1.100 with its own `Cargo.lock`, so pin the commit.
6. Missing CSS conveniences: inline margin/padding, ruby and synthetic bold. Design CSS to avoid them.

## Suggested next steps

1. Windowed run of `cargo run -rp browser`, or a tiny `blitz` window, on this machine with real input: selection across Hebrew/English, copy, scroll and link clicks.
2. Install the `aarch64-linux-android` target and NDK, and attempt the `apps/browser` Android build. Test Hebrew and Greek rendering with Android's system fonts and bundled fonts.
3. Keep a webview-renderer fallback behind the same HTML/CSS generator. The generator should insert U+2066-2069 isolates and avoid ruby and inline margins, so the HTML works in both engines.
