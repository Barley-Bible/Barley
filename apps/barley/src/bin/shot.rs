//! Headless screenshots of Barley with scripted input, for development and
//! review. Runs the real app (same components, fonts and stylesheet) in a
//! Blitz document with no window and paints it on the CPU.
//!
//! barley-shot --library DIR [--open REF] [--search Q] [--interlinear] [--hide AB] [--word AB TID]
//!             [--size WxH] [--scale S] [--click CSS]... [--click-at X,Y]...
//!             [--type CSS TEXT]... [--wait MS]... [--probe CSS]... -o out.png
//! Actions run in the order given.

use anyrender::{AntiAliasing, PaintScene as _, render_to_buffer};
use anyrender_vello_cpu::VelloCpuImageRenderer;
use barley::{AppProps, Start, headless_document};
use blitz_test_harness::Harness;
use dioxus_native::prelude::keyboard_types::{Key, NamedKey};
use peniko::kurbo::Rect;
use peniko::{Color, Fill};

enum Action {
    Probe(String),
    Click(String),
    ClickAt(f32, f32),
    Wait(u64),
    Hit(f32, f32),
    Type(String, String),
}

fn main() {
    let mut args = std::env::args().skip(1);
    let mut library = None;
    let mut start = Start::default();
    let (mut w, mut h, mut scale) = (1200u32, 820u32, 1.0f32);
    let mut out = None;
    let mut actions = Vec::new();
    while let Some(a) = args.next() {
        let mut v = || args.next().expect("missing value");
        match a.as_str() {
            "--library" => library = Some(v()),
            "--open" => start.place = Some(v()),
            "--search" => start.search = Some(v()),
            "--hide" => start.hide.push(v()),
            "--interlinear" => start.interlinear = true,
            "--word" => {
                let ab = v();
                start.word = Some((ab, args.next().expect("--word ABBREV TID")));
            }
            "--size" => {
                let s = v();
                let (a, b) = s.split_once('x').expect("--size WxH");
                (w, h) = (a.parse().unwrap(), b.parse().unwrap());
            }
            "--scale" => scale = v().parse().unwrap(),
            "--click" => actions.push(Action::Click(v())),
            "--probe" => actions.push(Action::Probe(v())),
            "--hit" => {
                let s = v();
                let (x, y) = s.split_once(',').expect("--hit X,Y");
                actions.push(Action::Hit(x.parse().unwrap(), y.parse().unwrap()));
            }
            "--wait" => actions.push(Action::Wait(v().parse().expect("--wait MS"))),
            "--click-at" => {
                let s = v();
                let (x, y) = s.split_once(',').expect("--click-at X,Y");
                actions.push(Action::ClickAt(x.parse().unwrap(), y.parse().unwrap()));
            }
            "--type" => {
                let sel = v();
                actions.push(Action::Type(sel, v()));
            }
            "-o" => out = Some(v()),
            other => panic!("unknown argument {other}"),
        }
    }
    let props = AppProps { library_dir: library.expect("--library").into(), start };
    let t = std::time::Instant::now();
    barley::style::set_scale(scale as f64);
    let mut hx = Harness::wrap(headless_document(props, (w as f32 * scale) as u32, (h as f32 * scale) as u32, scale));
    settle(&mut hx);
    eprintln!("first render {:?}", t.elapsed());
    for act in actions {
        let t = std::time::Instant::now();
        match &act {
            Action::Probe(sel) => {
                let r = hx.layout_rect(sel);
                let (x, y) = hx.center_of(sel);
                let id = hx.node(sel);
                let off = hx.base().get_node(id).map(|n| *n.scroll_offset());
                eprintln!("probe {sel}: rect {r:?} center ({x},{y}) hit {:?} scroll {off:?}", hx.hit(x, y));
            }
            Action::Click(sel) => {
                if hx.query(sel).is_none() {
                    panic!("--click {sel}: no such element");
                }
                hx.click(sel)
            }
            Action::ClickAt(x, y) => hx.click_at(*x, *y),
            Action::Hit(x, y) => {
                let hit = hx.hit(*x, *y);
                eprintln!("hit {x},{y}: {hit:?}");
                if let Some(h) = hit {
                    let doc = hx.base();
                    let mut id = Some(h.node_id);
                    while let Some(n) = id.and_then(|i| doc.get_node(i)) {
                        if let Some(el) = n.element_data() {
                            eprintln!("  <{} id={:?} class={:?}>", el.name.local, el.attr(blitz_dom::local_name!("id")), el.attr(blitz_dom::local_name!("class")));
                        } else if let Some(t) = n.text_data() {
                            eprintln!("  text {:?}", t.content.chars().take(30).collect::<String>());
                        }
                        id = n.parent;
                    }
                }
            }
            Action::Wait(ms) => {
                let end = std::time::Instant::now() + std::time::Duration::from_millis(*ms);
                while std::time::Instant::now() < end {
                    hx.pump();
                    std::thread::sleep(std::time::Duration::from_millis(20));
                }
            }
            Action::Type(sel, text) => {
                hx.click(sel);
                hx.type_text(text);
                hx.press(Key::Named(NamedKey::Enter));
            }
        }
        settle(&mut hx);
        eprintln!("{} {:?}", match &act { Action::Probe(s) => format!("probe {s}"), Action::ClickAt(x, y) => format!("click at {x},{y}"), Action::Wait(ms) => format!("wait {ms} ms"), Action::Hit(x, y) => format!("hit {x},{y}"), Action::Click(s) => format!("click {s}"), Action::Type(s, t) => format!("type {t:?} into {s}") }, t.elapsed());
    }
    let (pw, ph) = ((w as f32 * scale) as u32, (h as f32 * scale) as u32);
    let buf = {
        let mut doc = hx.base_mut();
        render_to_buffer::<VelloCpuImageRenderer, _>(
            |scene| {
                scene.fill(Fill::NonZero, Default::default(), Color::WHITE, Default::default(), &Rect::new(0.0, 0.0, pw as f64, ph as f64), AntiAliasing::Enabled);
                blitz_paint::paint_scene(scene, &mut doc, scale as f64, pw, ph, 0, 0);
            },
            pw,
            ph,
        )
    };
    let out = out.expect("-o out.png");
    let f = std::fs::File::create(&out).unwrap();
    let mut enc = png::Encoder::new(f, pw, ph);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().unwrap().write_image_data(&buf).unwrap();
    eprintln!("wrote {out}");
}

/// Let async work (fonts, mounted handlers) finish.
fn settle(hx: &mut Harness<dioxus_native::DioxusDocument>) {
    // real time passes between frames, as in a window (fonts, scroll tasks)
    for _ in 0..8 {
        hx.pump();
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
}
