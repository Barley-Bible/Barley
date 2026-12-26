//! Pictures in resources (SPEC.md §15, PLAN.md D43): a figure's picture
//! before its caption, and the full-screen viewer a tap on it opens.
//!
//! Pictures are given to Blitz as `data:` URLs (dioxus-native's `data-uri`
//! feature): nothing is fetched from anywhere. Those shown in the text are
//! made at most [`IN_TEXT_SIDE`] pixels a side, so a section with many large
//! pictures doesn't hold them all at full size; the viewer shows the
//! picture as the resource has it.

use std::cell::RefCell;
use std::collections::HashMap;
use std::io::Cursor;
use std::path::PathBuf;

use base64::Engine as _;
use barley_core::library::Entry;
use barley_core::media::{Media, MediaType};

use super::*;

/// The largest side of a picture shown in the text, in pixels.
pub const IN_TEXT_SIDE: u32 = 1200;

/// Pictures made ready to show, kept for the next time they are drawn.
const KEPT: usize = 48;

/// A picture ready to show.
#[derive(Debug, PartialEq)]
pub struct Pic {
    pub url: String,
    pub width: u32,
    pub height: u32,
    pub alt: String,
    /// Who made it and on what terms, when the picture says so itself.
    pub credit: Option<String>,
}

/// The viewer's state: the picture at full size, and whether it is zoomed.
#[derive(Clone, PartialEq)]
pub struct Viewing {
    /// Always `Ok`: only a picture that could be made is viewed.
    pub pic: Rc<Result<Pic, String>>,
    pub zoomed: bool,
    /// The work pane it was opened from (None: the main reading area): a
    /// pane popped out into its own window shows it there.
    pub from: Option<usize>,
}

impl Viewing {
    /// Is this shown in the window of `pane` (None: the main window)?
    pub fn shown_in(&self, ui: Ui, pane: Option<usize>) -> bool {
        let popped = |k: usize| ui.work.peek().get(k).is_some_and(|p| p.popped);
        match (self.from.filter(|&k| popped(k)), pane) {
            (None, None) => true,
            (Some(a), Some(b)) => a == b,
            _ => false,
        }
    }
}

/// The file, when it was last changed (a resource updated in place shows
/// its new pictures), the picture and whether at full size.
type Key = (PathBuf, Option<std::time::SystemTime>, String, bool);
/// Pictures made, and the order they were made in (the oldest goes first).
type Ready = (HashMap<Key, Rc<Result<Pic, String>>>, Vec<Key>);

thread_local! {
    static READY: RefCell<Ready> = RefCell::new(Default::default());
}

/// A picture of `e`, at full size or as shown in the text. Errors are
/// shown where the picture would be (D6: loud, never quietly left out).
pub fn load(e: &Entry, id: &str, full: bool) -> Rc<Result<Pic, String>> {
    let changed = std::fs::metadata(&e.path).and_then(|m| m.modified()).ok();
    let key = (e.path.clone(), changed, id.to_string(), full);
    if let Some(p) = READY.with(|r| r.borrow().0.get(&key).cloned()) {
        return p;
    }
    let made = Rc::new(make(e, id, full));
    READY.with(|r| {
        let (map, order) = &mut *r.borrow_mut();
        if order.len() >= KEPT {
            let old = order.remove(0);
            map.remove(&old);
        }
        order.push(key.clone());
        map.insert(key, made.clone());
    });
    made
}

fn make(e: &Entry, id: &str, full: bool) -> Result<Pic, String> {
    let m = e.picture(id).map_err(|err| format!("The picture “{id}” of {} could not be read: {err}", e.title))?.ok_or_else(|| format!("{} has no picture “{id}”.", e.title))?;
    let credit = match (&m.attribution, &m.license) {
        (Some(a), Some(l)) => Some(format!("{a} ({l})")),
        (Some(a), None) => Some(a.clone()),
        (None, Some(l)) => Some(l.clone()),
        (None, None) => None,
    };
    let (mime, data, width, height) = if full || (m.width <= IN_TEXT_SIDE && m.height <= IN_TEXT_SIDE) {
        (mime(m.kind), m.data.clone(), m.width, m.height)
    } else {
        smaller(&m).map_err(|err| format!("The picture “{id}” of {} could not be shown: {err}", e.title))?
    };
    Ok(Pic { url: format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(&data)), width, height, alt: m.alt.clone(), credit })
}

fn mime(k: MediaType) -> &'static str {
    match k {
        MediaType::Png => "image/png",
        MediaType::Jpeg => "image/jpeg",
    }
}

/// The picture made at most [`IN_TEXT_SIDE`] a side, in its own kind.
fn smaller(m: &Media) -> Result<(&'static str, Vec<u8>, u32, u32), String> {
    let mut reader = image::ImageReader::new(Cursor::new(&m.data[..]));
    reader.set_format(match m.kind {
        MediaType::Png => image::ImageFormat::Png,
        MediaType::Jpeg => image::ImageFormat::Jpeg,
    });
    // the header was checked against the file's columns (SPEC §15); this
    // keeps a decoder from going further than they allow
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(barley_core::media::MAX_SIDE);
    limits.max_image_height = Some(barley_core::media::MAX_SIDE);
    limits.max_alloc = Some(barley_core::media::MAX_PIXELS * 8);
    reader.limits(limits);
    let img = reader.decode().map_err(|e| e.to_string())?.thumbnail(IN_TEXT_SIDE, IN_TEXT_SIDE);
    let mut out = Vec::new();
    let mime = match m.kind {
        MediaType::Jpeg => {
            let enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 85);
            img.to_rgb8().write_with_encoder(enc).map_err(|e| e.to_string())?;
            "image/jpeg"
        }
        MediaType::Png => {
            img.write_to(&mut Cursor::new(&mut out), image::ImageFormat::Png).map_err(|e| e.to_string())?;
            "image/png"
        }
    };
    Ok((mime, out, img.width(), img.height()))
}

/// The picture a line begins, when it is the first line of a figure's
/// caption (`prev`: the line before it, if any).
pub fn begun(prev: Option<&[barley_core::Run]>, line: &[barley_core::Run]) -> Option<String> {
    let f = line.first()?.figure.as_ref()?;
    match prev.and_then(|p| p.last()) {
        Some(r) if r.figure.as_ref() == Some(f) => None,
        _ => Some(f.clone()),
    }
}

/// Is this line part of a figure's caption?
pub fn caption(line: &[barley_core::Run]) -> bool {
    line.first().is_some_and(|r| r.figure.is_some())
}

/// A figure's picture, in the text: tap it to see it full screen.
pub fn figure(ui: Ui, e: &Entry, id: &str) -> Element {
    let pic = load(e, id, false);
    let pic = match &*pic {
        Ok(p) => p,
        Err(err) => return rsx! { div { class: "message pic-error", "{err}" } },
    };
    let (path, id) = (e.path.clone(), id.to_string());
    rsx! {
        div { class: "pic",
            img {
                class: "pic-img",
                id: "pic-{id}",
                src: "{pic.url}",
                alt: "{pic.alt}",
                width: "{pic.width}",
                height: "{pic.height}",
                onclick: move |_| open(ui, &path, &id),
            }
        }
    }
}

/// Open a picture of the resource at `path` in the viewer.
fn open(ui: Ui, path: &std::path::Path, id: &str) {
    let lib = ui.lib();
    let Some(e) = lib.commentaries.iter().chain(&lib.dictionaries).chain(&lib.books).find(|e| e.path == path) else { return };
    let pic = load(e, id, true);
    if let Err(err) = &*pic {
        let mut m = ui.message;
        m.set(Some(err.clone()));
        return;
    }
    let mut v = ui.picture;
    v.set(Some(Viewing { pic, zoomed: false, from: *ui.pane_at.peek() }));
}

/// The full-screen viewer: the picture fitted to the screen; a tap shows it
/// larger, to be moved about, and another fits it again.
pub fn viewer(ui: Ui, window: Option<usize>) -> Element {
    let Some(v) = ui.picture.read().clone().filter(|v| v.shown_in(ui, window)) else { return rsx! {} };
    let Ok(pic) = &*v.pic else { return rsx! {} };
    rsx! {
        div { class: "pic-view", id: "pic-view",
            div { class: "pic-bar",
                span { class: "pic-alt", "{pic.alt}" }
                button {
                    class: "pic-close",
                    id: "pic-close",
                    title: "Close (Back or Escape)",
                    onclick: move |_| { let mut p = ui.picture; p.set(None); },
                    "×"
                }
            }
            div { class: if v.zoomed { "pic-stage zoomed" } else { "pic-stage" }, id: "pic-stage",
                img {
                    id: "pic-full",
                    src: "{pic.url}",
                    alt: "{pic.alt}",
                    width: "{pic.width}",
                    height: "{pic.height}",
                    onclick: move |_| {
                        let mut p = ui.picture;
                        let now = p.peek().clone();
                        if let Some(mut now) = now {
                            now.zoomed = !now.zoomed;
                            p.set(Some(now));
                        }
                    },
                }
            }
            div { class: "pic-foot",
                if v.zoomed { "Tap to fit the screen" } else { "Tap to enlarge" }
                if let Some(c) = &pic.credit {
                    " · {c}"
                }
            }
        }
    }
}

/// The resource an entry is in.
pub fn entry_of<'a>(lib: &'a Library, h: &TextEntry) -> Option<&'a Entry> {
    match h {
        TextEntry::Commentary(c) => lib.commentaries.get(c.commentary),
        TextEntry::Dictionary(d) => lib.dictionaries.get(d.dictionary),
        TextEntry::Book(b) => lib.books.get(b.section.book),
    }
}

/// A line's class, with `caption` added when it is part of a figure's caption.
pub fn class(line: &[barley_core::Run], class: &str) -> String {
    if caption(line) { format!("{class} {}", caption_class(line)) } else { class.to_string() }
}

/// `caption`, and `short` for a caption short enough to centre.
pub fn caption_class(line: &[barley_core::Run]) -> &'static str {
    if line.iter().map(|r| r.text.chars().count() + r.after.chars().count()).sum::<usize>() < 100 { "caption short" } else { "caption" }
}

/// A line of runs, as the views split them.
pub trait Line {
    fn runs(&self) -> &[barley_core::Run];
}

impl Line for Vec<barley_core::Run> {
    fn runs(&self) -> &[barley_core::Run] {
        self
    }
}

impl Line for (bool, &[barley_core::Run]) {
    fn runs(&self) -> &[barley_core::Run] {
        self.1
    }
}

/// Each line with the picture it begins, if any (see [`begun`]).
pub fn with_pictures<L: Line>(lines: impl IntoIterator<Item = L>) -> Vec<(Option<String>, L)> {
    let mut out: Vec<(Option<String>, L)> = Vec::new();
    for l in lines {
        let p = begun(out.last().map(|(_, p)| p.runs()), l.runs());
        out.push((p, l));
    }
    out
}
