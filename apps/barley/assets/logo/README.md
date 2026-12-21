# Barley's logo

A barley ear as a quill, writing in an open book, on a green tile (chosen 2026-12-05). Our own artwork, under the project's licence (MIT OR Apache-2.0).

- `barley.svg`: the full icon (the tile).
- `barley-foreground.svg`: the book and quill alone, scaled into the middle 66% for Android's adaptive icon (its background is the colour #4B6B3A).
- `barley-256.png`, `barley-512.png`: the desktop icon (Linux).
- `../../android-res/`: the Android launcher icon, copied into the generated Gradle project by `tools/release-apk.sh`: `mipmap-*/ic_launcher.png` (the full icon at 48, 72, 96, 144 and 192 px), `mipmap-*/ic_launcher_foreground.png` (the foreground at 108, 162, 216, 324 and 432 px), the adaptive icon and its background colour.

The PNGs are rendered from the SVGs with resvg (any SVG renderer will do) at those sizes; render them again after changing an SVG.
