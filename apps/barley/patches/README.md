# Patched upstream crates

Copies of crates.io crates with a small change, used through `[patch.crates-io]`
in `../Cargo.toml`. Each keeps its upstream licence (stated in its
`Cargo.toml`). When the pinned Blitz moves to a newer version of a crate, drop
the copy or redo the change on the new version.

## anyrender_vello_gpu 0.12.0 (MIT OR Apache-2.0)

From crates.io (https://github.com/dioxuslabs/anyrender). Three changes:

1. `src/common/options.rs`: `glyph_caching` defaults to `true` (below).
2. `src/lib.rs` `frame_stats` and `src/wgpu/window_renderer.rs`: each frame's
   stage times are kept (the last 2400) for Barley's scrolling test in
   Settings (`apps/barley/src/scrolltest.rs`), which shows them on the
   device itself, no computer needed.
3. `src/wgpu/window_renderer.rs` `render`: one frame in flight. Upstream
   waited for each frame's GPU work right after presenting it, so CPU and GPU
   took turns and a frame cost the sum of both. On a Pixel 8a (120 Hz,
   OpenGL ES) that was ~6 ms CPU + ~5 ms GPU = 11 ms against an 8.3 ms
   budget: half the frames were late (scrolling test, 2026-12-06). Now it
   waits for the *previous* frame's work after submitting the next.

Why: the GPU renderer (vello_gpu) flattens every glyph's outline on the CPU
each frame unless glyphs are cached in its atlas, and Blitz offers no way to
turn the cache on (`dioxus_native::RendererOptions` has no such field, as of
Blitz main on 2026-12-04). Barley's pages are almost all text, so scrolling
spent most of its CPU time redrawing letters. Measured with the `frame-times`
feature on the Android emulator, Psalm 119 scrolling (median per frame):

| | scene building (CPU) | GPU submit |
|---|---|---|
| cache off | 5.8 ms | 1.0 ms |
| cache on | 1.6 ms | 2.2 ms |

On a phone CPU the "off" figure is roughly doubled, past the 8.3 ms a 120 Hz
screen allows per frame. Text was checked to look the same (Latin, italics,
pointed Hebrew in the interlinear) on Vulkan and OpenGL ES. Vello calls the
cache experimental; if text ever draws wrongly, this patch is the first
suspect.
