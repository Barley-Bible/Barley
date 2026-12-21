//! usage: blitz-shot <file.html> <out.png> [width=900] [scale=1.0] [max_height=20000]
use anyrender::{AntiAliasing, PaintScene as _, render_to_buffer};
use anyrender_vello_cpu::VelloCpuImageRenderer;
use blitz_dom::{DocumentConfig, util::Color};
use blitz_html::HtmlDocument;
use blitz_net::Provider;
use blitz_paint::paint_scene;
use blitz_traits::shell::{ColorScheme, Viewport};
use peniko::Fill;
use peniko::kurbo::Rect;
use std::{sync::Arc, time::Instant};

#[tokio::main]
async fn main() {
    let a: Vec<String> = std::env::args().collect();
    let path = std::fs::canonicalize(&a[1]).unwrap();
    let out = &a[2];
    let width: u32 = a.get(3).and_then(|s| s.parse().ok()).unwrap_or(900);
    let scale: f64 = a.get(4).and_then(|s| s.parse().ok()).unwrap_or(1.0);
    let maxh: f64 = a.get(5).and_then(|s| s.parse().ok()).unwrap_or(20000.0);
    let url = url::Url::from_file_path(&path).unwrap().to_string();
    let html = std::fs::read_to_string(&path).unwrap();
    let t0 = Instant::now();
    let net = Arc::new(Provider::new(None));
    let mut doc = HtmlDocument::from_html(
        &html,
        DocumentConfig {
            base_url: Some(url),
            net_provider: Some(Arc::clone(&net) as _),
            viewport: Some(Viewport::new((width as f64 * scale) as u32, (800.0 * scale) as u32, scale as f32, ColorScheme::Light)),
            ..Default::default()
        },
    );
    let t_parse = t0.elapsed();
    let tf = Instant::now();
    doc.resolve(0.0);
    let t_first_resolve = tf.elapsed();
    println!("first_resolve(style+layout)={:?}", t_first_resolve);
    for _ in 0..40 {
        doc.resolve(0.0);
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
    while !net.is_empty() { doc.resolve(0.0); std::thread::sleep(std::time::Duration::from_millis(15)); }
    doc.resolve(0.0);
    let t_assets = t0.elapsed();
    // pure relayout timing with fonts loaded: change viewport width, time resolve
    let tl = Instant::now();
    doc.set_viewport(Viewport::new((width as f64 * scale) as u32 - 20, (800.0 * scale) as u32, scale as f32, ColorScheme::Light));
    doc.resolve(0.0);
    let t_relayout = tl.elapsed();
    doc.set_viewport(Viewport::new((width as f64 * scale) as u32, (800.0 * scale) as u32, scale as f32, ColorScheme::Light));
    doc.resolve(0.0);
    // second resolve timing (after assets loaded, invalidate nothing -> cheap); first full layout cost is within loop
    let h = doc.as_ref().root_element().final_layout().size.height as f64;
    let rw = (width as f64 * scale) as u32;
    let rh = ((h.max(100.0)).min(maxh) * scale) as u32;
    let t1 = Instant::now();
    let buf = render_to_buffer::<VelloCpuImageRenderer, _>(
        |scene| {
            scene.fill(Fill::NonZero, Default::default(), Color::WHITE, Default::default(), &Rect::new(0.0, 0.0, rw as f64, rh as f64), AntiAliasing::Enabled);
            paint_scene(scene, doc.as_mut(), scale, rw, rh, 0, 0);
        },
        rw, rh,
    );
    let t_paint = t1.elapsed();
    let f = std::fs::File::create(out).unwrap();
    let mut enc = png::Encoder::new(f, rw, rh);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut w = enc.write_header().unwrap();
    w.write_image_data(&buf).unwrap();
    w.finish().unwrap();
    println!("{} relayout_after_width_change={:?} parse={:?} total_incl_15ms_sleeps={:?} paint(cpu {}x{})={:?} doc_height={}", a[1], t_relayout, t_parse, t_assets, rw, rh, t_paint, h);
}
