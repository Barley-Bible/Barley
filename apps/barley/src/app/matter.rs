//! A Bible's text outside its chapters (SPEC.md §4.2): a book's
//! introduction, opened from the top of its first chapter or the Bible's
//! tab menu, and front and back matter (a preface, a glossary), opened from
//! the tab menu. Shown over the reading, as a page of its own, closed with
//! × or Back.

use barley_core::Run;
use barley_core::sheaf_refs::Book;

use super::*;

/// What is shown: Bible `entry`'s introduction to a book, or one of its
/// parts by id.
#[derive(Clone, PartialEq, Debug)]
pub struct Shown {
    pub entry: usize,
    pub what: What,
}

#[derive(Clone, PartialEq, Debug)]
pub enum What {
    Intro(&'static Book),
    Part(String),
}

impl Ui {
    pub(super) fn show_matter(self, entry: usize, what: What) {
        let mut m = self.matter;
        m.set(Some(Shown { entry, what }));
        let mut t = self.tab_menu;
        t.set(None);
    }
}

/// Links to the introductions of `book` in the Bibles shown (`cols`), at
/// the top of its first chapter.
pub fn intro_links(ui: Ui, lib: &Library, book: &'static Book, chapter: u32, cols: &[usize]) -> Element {
    if chapter != 1 {
        return rsx! {};
    }
    let with: Vec<usize> = cols.iter().copied().filter(|&i| lib.has_intro(i, book)).collect();
    let named = with.len() > 1;
    rsx! {
        if !with.is_empty() {
            div { class: "intro-links",
                for i in with {
                    button {
                        class: "link intro-link",
                        id: "intro-{i}",
                        onclick: move |_| ui.show_matter(i, What::Intro(book)),
                        if named { "Introduction ({lib.entries[i].abbrev})" } else { "Introduction" }
                    }
                }
            }
        }
    }
}

/// The tab menu's items for Bible `entry`: the introduction to the book
/// being read, and its front and back matter.
pub fn menu_items(ui: Ui, lib: &Library, entry: usize) -> Element {
    let book = ui.place.peek().book;
    let intro = lib.has_intro(entry, book);
    let parts = lib.parts(entry).unwrap_or_default();
    rsx! {
        if intro {
            button { class: "pop-item", id: "tab-intro", onclick: move |_| ui.show_matter(entry, What::Intro(book)), "Introduction to {book.name}" }
        }
        for p in parts {
            button {
                class: "pop-item",
                id: "tab-part-{p.id}",
                onclick: { let id = p.id.clone(); move |_| ui.show_matter(entry, What::Part(id.clone())) },
                "{p.name}"
            }
        }
    }
}

/// The page shown over the reading.
pub fn view(ui: Ui) -> Element {
    let Some(m) = ui.matter.read().clone() else { return rsx! {} };
    let lib = ui.lib();
    let Some(e) = lib.entries.get(m.entry) else { return rsx! {} };
    let (title, text): (String, Result<Vec<Run>, String>) = match &m.what {
        What::Intro(b) => (format!("{}: introduction to {}", e.abbrev, b.name), lib.intro(m.entry, b).map_err(|x| x.to_string()).and_then(|r| r.ok_or_else(|| format!("{} has no introduction to {}", e.abbrev, b.name)))),
        What::Part(id) => {
            let name = lib.parts(m.entry).ok().and_then(|ps| ps.into_iter().find(|p| &p.id == id)).map_or_else(|| barley_core::matter::part_kind(id).to_string(), |p| p.name);
            (format!("{}: {name}", e.abbrev), lib.part_text(m.entry, id).map_err(|x| x.to_string()))
        }
    };
    let class = if e.rtl { "matter-text rtl" } else { "matter-text" };
    rsx! {
        div { class: "matter-view", id: "matter-view",
            div { class: "matter-bar",
                span { class: "matter-title", "{title}" }
                button {
                    class: "pic-close matter-close",
                    id: "matter-close",
                    title: "Close (Back or Escape)",
                    onclick: move |_| { let mut m = ui.matter; m.set(None); },
                    "×"
                }
            }
            div { class: "matter-body",
                div { class: "{class}", id: "matter-text",
                    match text {
                        Err(err) => rsx! { div { class: "message", "{err}" } },
                        Ok(runs) => rsx! {
                            for (indent, line) in lines(&runs) {
                                if line[0].table.is_some() {
                                    {tables::view(line, 0, &|_, r| run_view(ui, r))}
                                } else {
                                    div { class: if line[0].block.as_deref() == Some("title") { "comm-line intro-title" } else if line[0].block.as_deref() == Some("heading") { "comm-line head" } else if indent || line[0].block.as_deref() == Some("verse") { "lex-line indent" } else { "comm-line" },
                                        for r in line.iter() {
                                            {run_view(ui, r)}
                                        }
                                    }
                                }
                            }
                        },
                    }
                    div { class: "attrib", p { "{e.abbrev}: {e.title} ({e.license}). {e.attribution.clone().unwrap_or_default()}" } }
                }
            }
        }
    }
}
