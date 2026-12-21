//! Where the reader is: the place last read, which columns are shown, and
//! the places visited (for Back and the Recent list).
//!
//! Kept in `reading.json` beside the library, written by rename like the
//! notes. Arrangements of tabs and panes can be saved by name as
//! **workspaces** (D35) and opened again; they change only when saved. Places are stored by OSIS book id, so they survive library
//! changes; a place whose book is unknown is dropped when read.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::{Error, Place, Result};

pub const FILE_NAME: &str = "reading.json";
/// How many visited places are kept.
pub const MAX_HISTORY: usize = 50;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct SavedPlace {
    book: String,
    chapter: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    verse: Option<u32>,
}

impl SavedPlace {
    fn of(p: &Place) -> SavedPlace {
        SavedPlace { book: p.book.osis.to_string(), chapter: p.chapter, verse: p.verse }
    }
    fn place(&self) -> Option<Place> {
        Some(Place { book: sheaf_refs::book(&self.book)?, chapter: self.chapter, verse: self.verse })
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct File {
    place: Option<SavedPlace>,
    hidden: Vec<String>,
    interlinear: bool,
    history: Vec<SavedPlace>,
    visited: Vec<SavedPlace>,
    searches: Vec<String>,
    tabs: Vec<String>,
    books: std::collections::BTreeMap<String, String>,
    notebook: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    panes: Vec<Pane>,
    #[serde(skip_serializing_if = "String::is_empty")]
    workspace: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    workspaces: Vec<SavedWorkspace>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct SavedWorkspace {
    name: String,
    /// (test build 43 kept a place with each; no longer written or used)
    #[serde(skip_serializing)]
    place: Option<SavedPlace>,
    hidden: Vec<String>,
    interlinear: bool,
    tabs: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    panes: Vec<Pane>,
}

/// The reader's state.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reading {
    /// The place last shown.
    pub place: Option<Place>,
    /// Ids of the resources whose columns are hidden.
    pub hidden: Vec<String>,
    pub interlinear: bool,
    /// Places jumped from, oldest first (Back takes the last).
    pub history: Vec<Place>,
    /// Chapters jumped to, oldest first, each once (the Recent list; Back
    /// doesn't remove them).
    pub visited: Vec<Place>,
    /// Searches made, oldest first, each once.
    pub searches: Vec<String>,
    /// Ids of the resources open as tabs, in their order (see [`open_tabs`]).
    pub tabs: Vec<String>,
    /// The section last read in each book (SPEC.md §14): resource id → key.
    pub books: std::collections::BTreeMap<String, String>,
    /// The active notebook on this device (D34): new verse notes,
    /// highlights and bookmarks go there while it is set.
    pub notebook: Option<String>,
    /// Work panes beside (or under) the main reading (D35), in order.
    pub panes: Vec<Pane>,
    /// The workspace last opened or saved (empty: none), to say whether
    /// what is on the screen has changed since.
    pub workspace: String,
    /// The workspaces saved (in no particular order).
    pub workspaces: Vec<Workspace>,
}

/// A workspace (D35): a saved arrangement of tabs, columns and panes. It
/// changes only when saved; opening it leaves the reading's place alone.
/// A pane's Bible with a place of its own keeps that place in it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Workspace {
    pub name: String,
    pub hidden: Vec<String>,
    pub interlinear: bool,
    pub tabs: Vec<String>,
    pub panes: Vec<Pane>,
}

impl Workspace {
    /// Whether `other` is the same arrangement: the same tabs, columns and
    /// panes (with the same tabs shown and sizes, following the reading or
    /// not). Where a pane's own Bible has scrolled to is not a change.
    pub fn same_layout(&self, other: &Workspace) -> bool {
        let panes = |w: &Workspace| -> Vec<(Vec<String>, Option<String>, u32, bool)> { w.panes.iter().map(|p| (p.tabs.clone(), p.shown.clone(), p.size, p.place.is_some())).collect() };
        let mut h1 = self.hidden.clone();
        let mut h2 = other.hidden.clone();
        h1.sort();
        h2.sort();
        self.tabs == other.tabs && self.interlinear == other.interlinear && h1 == h2 && panes(self) == panes(other)
    }
}

/// The most workspaces kept.
pub const MAX_WORKSPACES: usize = 20;

/// The longest name a workspace can have, in characters.
pub const MAX_WORKSPACE_NAME: usize = 60;

/// Tabs as read from a file: none empty or absurd, at most [`MAX_TABS`].
fn clean_tabs(tabs: &[String]) -> Vec<String> {
    tabs.iter().filter(|&t| !t.is_empty() && t.len() <= 200).take(MAX_TABS).cloned().collect()
}

/// Panes as read from a file: each tab in one place (the main row first,
/// then the panes in order), the shown tab one of the pane's, a known size,
/// no empty panes, at most [`MAX_PANES`].
fn clean_panes(main: &[String], panes: Vec<Pane>) -> Vec<Pane> {
    let mut seen: std::collections::HashSet<String> = main.iter().cloned().collect();
    panes
        .into_iter()
        .map(|p| {
            let tabs: Vec<String> = p.tabs.into_iter().filter(|t| !t.is_empty() && t.len() <= 200 && seen.insert(t.clone())).take(MAX_TABS).collect();
            let shown = p.shown.filter(|s| tabs.contains(s));
            let size = if crate::PANE_SIZES.contains(&p.size) { p.size } else { 0 };
            Pane { tabs, shown, size, place: p.place, ..Pane::default() }
        })
        .filter(|p| !p.tabs.is_empty())
        .take(MAX_PANES)
        .collect()
}

/// A workspace's name as typed, trimmed, if it can be one.
fn workspace_name_ok(name: &str) -> Option<String> {
    let n = name.trim();
    (!n.is_empty() && n.chars().count() <= MAX_WORKSPACE_NAME && !n.chars().any(char::is_control)).then(|| n.to_string())
}

/// A work pane (D35): its own tabs, the one shown, and its size.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pane {
    /// Ids of the resources (and `note:` tabs) open in the pane, in order.
    pub tabs: Vec<String>,
    /// The tab shown (one at a time).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shown: Option<String>,
    /// A percentage of the reading area, dragged by the reader (0: an
    /// equal share; see `Settings`' `PANE_SIZES`).
    #[serde(skip_serializing_if = "is_zero")]
    pub size: u32,
    /// A Bible in the pane with a place of its own (scrolled and turned on
    /// its own); none: it follows the main reading. A place in a book not
    /// known is dropped when read (the pane follows again).
    #[serde(skip_serializing_if = "Option::is_none", with = "pane_place")]
    pub place: Option<Place>,
    /// For this run only (never saved): an id the app gives the pane, and
    /// whether it is shown in a window of its own.
    #[serde(skip)]
    pub key: u64,
    #[serde(skip)]
    pub popped: bool,
}

/// A pane's place, stored like the others (by OSIS book id).
mod pane_place {
    use super::{Place, SavedPlace};
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer>(p: &Option<Place>, s: S) -> Result<S::Ok, S::Error> {
        p.as_ref().map(SavedPlace::of).serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Place>, D::Error> {
        Ok(Option::<SavedPlace>::deserialize(d)?.as_ref().and_then(SavedPlace::place))
    }
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

/// The most work panes kept (a computer has no other limit, D35).
pub const MAX_PANES: usize = 10;

/// The most tabs open at once.
pub const MAX_TABS: usize = 10;

/// The tabs to open, given those saved and the resources installed (by id)
/// with whether each is shown: the saved ones still installed, in their
/// order; with none saved, every resource. Then shown resources not among
/// them, while there is room. At most [`MAX_TABS`].
pub fn open_tabs(saved: &[String], installed: &[String], shown: &[bool]) -> Vec<String> {
    let mut tabs: Vec<String> = if saved.is_empty() { installed.to_vec() } else { saved.iter().filter(|t| installed.contains(t)).cloned().collect() };
    tabs.dedup();
    tabs.truncate(MAX_TABS);
    for (id, on) in installed.iter().zip(shown) {
        if *on && !tabs.contains(id) && tabs.len() < MAX_TABS {
            tabs.push(id.clone());
        }
    }
    tabs
}

/// How many searches are kept.
pub const MAX_SEARCHES: usize = 20;

impl Reading {
    /// Read the state; no file means a fresh start.
    pub fn load(path: &Path) -> Result<Reading> {
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Reading::default()),
            Err(e) => return Err(e.into()),
        };
        Reading::parse(&text, &path.display().to_string())
    }

    /// Read the state from the text of a reading file (`what` names it in
    /// errors).
    pub fn parse(text: &str, what: &str) -> Result<Reading> {
        let f: File = serde_json::from_str(text).map_err(|e| Error::Invalid(format!("{what} can't be read: {e}")))?;
        let last = f.workspace.clone();
        let places = |v: &[SavedPlace]| {
            let mut p: Vec<Place> = v.iter().filter_map(SavedPlace::place).collect();
            if p.len() > MAX_HISTORY {
                p.drain(..p.len() - MAX_HISTORY);
            }
            p
        };
        Ok(Reading {
            place: f.place.as_ref().and_then(SavedPlace::place),
            hidden: f.hidden.clone(),
            interlinear: f.interlinear,
            history: places(&f.history),
            visited: places(&f.visited),
            searches: f.searches.into_iter().filter(|s| !s.trim().is_empty() && s.chars().count() <= 200).rev().take(MAX_SEARCHES).collect::<Vec<_>>().into_iter().rev().collect(),
            tabs: clean_tabs(&f.tabs),
            books: f
                .books
                .into_iter()
                .filter(|(id, k)| !id.is_empty() && id.len() <= 200 && !k.is_empty() && k.len() <= 64 && k.split('.').all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())))
                .take(500)
                .collect(),
            notebook: f.notebook.filter(|n| !n.is_empty() && n.len() <= 128),
            panes: clean_panes(&f.tabs, f.panes.clone()),
            workspaces: {
                // names valid and each once (in any case)
                let mut names: std::collections::HashSet<String> = Default::default();
                let mut v: Vec<Workspace> = f
                    .workspaces
                    .into_iter()
                    .filter_map(|w| {
                        let name = workspace_name_ok(&w.name)?;
                        names.insert(name.to_lowercase()).then_some(())?;
                        let tabs = clean_tabs(&w.tabs);
                        Some(Workspace { name, hidden: w.hidden, interlinear: w.interlinear, panes: clean_panes(&tabs, w.panes), tabs })
                    })
                    .take(MAX_WORKSPACES)
                    .collect();
                // test build 43 kept the workspace in use only on the screen:
                // one named there and not among the saved ones is saved as it is
                if let Some(name) = workspace_name_ok(&f.workspace).filter(|n| !names.contains(&n.to_lowercase()) && n != "Main" && v.len() < MAX_WORKSPACES) {
                    let tabs = clean_tabs(&f.tabs);
                    v.push(Workspace { name, hidden: f.hidden.clone(), interlinear: f.interlinear, panes: clean_panes(&tabs, f.panes.clone()), tabs });
                }
                v
            },
            workspace: String::new(),
        })
        .map(|mut r: Reading| {
            if let Some(n) = workspace_name_ok(&last).filter(|n| r.workspaces.iter().any(|w| &w.name == n)) {
                r.workspace = n;
            }
            r
        })
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        let f = File {
            place: self.place.as_ref().map(SavedPlace::of),
            hidden: self.hidden.clone(),
            interlinear: self.interlinear,
            history: self.history.iter().map(SavedPlace::of).collect(),
            visited: self.visited.iter().map(SavedPlace::of).collect(),
            searches: self.searches.clone(),
            tabs: self.tabs.clone(),
            books: self.books.clone(),
            notebook: self.notebook.clone(),
            panes: self.panes.clone(),
            workspace: self.workspace.clone(),
            workspaces: self
                .workspaces
                .iter()
                .map(|w| SavedWorkspace {
                    name: w.name.clone(),
                    place: None,
                    hidden: w.hidden.clone(),
                    interlinear: w.interlinear,
                    tabs: w.tabs.clone(),
                    panes: w.panes.clone(),
                })
                .collect(),
        };
        let json = serde_json::to_vec_pretty(&f).map_err(|e| Error::Invalid(e.to_string()))?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, json)?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    }

    /// Remember a place being left for another (a jump, not a step to the
    /// next chapter). The same place twice in a row is kept once.
    pub fn remember(&mut self, from: Place) {
        if self.history.last() != Some(&from) {
            self.history.push(from);
        }
        if self.history.len() > MAX_HISTORY {
            self.history.remove(0);
        }
    }

    /// Note a chapter jumped to, for the Recent list.
    pub fn visit(&mut self, to: Place) {
        let chapter = Place { verse: None, ..to };
        self.visited.retain(|p| (p.book.osis, p.chapter) != (to.book.osis, to.chapter));
        self.visited.push(chapter);
        if self.visited.len() > MAX_HISTORY {
            self.visited.remove(0);
        }
    }

    /// Note a search, for the Recent searches list.
    pub fn searched(&mut self, text: &str) {
        let t = text.trim();
        if t.is_empty() || t.chars().count() > 200 {
            return;
        }
        self.searches.retain(|s| s != t);
        self.searches.push(t.to_string());
        if self.searches.len() > MAX_SEARCHES {
            self.searches.remove(0);
        }
    }

    /// Recently visited chapters, newest first.
    pub fn recent(&self, n: usize) -> Vec<Place> {
        self.visited.iter().rev().take(n).copied().collect()
    }

    /// Every workspace's name, in alphabetical order (ignoring case).
    pub fn workspace_names(&self) -> Vec<String> {
        let mut v: Vec<String> = self.workspaces.iter().map(|w| w.name.clone()).collect();
        v.sort_by_key(|n| n.to_lowercase());
        v
    }

    /// The arrangement on the screen now, as a workspace named `name`.
    pub fn layout(&self, name: &str) -> Workspace {
        Workspace { name: name.to_string(), hidden: self.hidden.clone(), interlinear: self.interlinear, tabs: self.tabs.clone(), panes: self.panes.clone() }
    }

    /// Whether the arrangement on the screen differs from the workspace
    /// last opened or saved (none: false).
    pub fn workspace_changed(&self) -> bool {
        self.workspaces.iter().find(|w| w.name == self.workspace).is_some_and(|w| !w.same_layout(&self.layout("")))
    }

    /// A name typed for a workspace, trimmed, if it can be used: not empty,
    /// not too long, and not another workspace's (`except`: the one being
    /// renamed).
    fn new_workspace_name(&self, name: &str, except: Option<&str>) -> Result<String> {
        let n = name.trim();
        if n.is_empty() {
            return Err(Error::Invalid("A workspace needs a name.".into()));
        }
        let Some(n) = workspace_name_ok(n) else {
            return Err(Error::Invalid(format!("A workspace's name can be at most {MAX_WORKSPACE_NAME} characters.")));
        };
        let taken = self.workspaces.iter().any(|o| o.name.to_lowercase() == n.to_lowercase() && except.is_none_or(|e| e != o.name));
        if taken {
            return Err(Error::Invalid(format!("There is already a workspace called {n}.")));
        }
        Ok(n)
    }

    fn missing(name: &str) -> Error {
        Error::Invalid(format!("There is no workspace called {name}."))
    }

    /// Save the arrangement on the screen as a new workspace named `name`.
    pub fn save_new_workspace(&mut self, name: &str) -> Result<()> {
        if self.workspaces.len() >= MAX_WORKSPACES {
            return Err(Error::Invalid(format!("There can be at most {MAX_WORKSPACES} workspaces: delete one first.")));
        }
        let name = self.new_workspace_name(name, None)?;
        self.workspaces.push(self.layout(&name));
        self.workspace = name;
        Ok(())
    }

    /// Save the arrangement on the screen over the workspace named `name`.
    pub fn save_workspace(&mut self, name: &str) -> Result<()> {
        let layout = self.layout(name);
        let Some(w) = self.workspaces.iter_mut().find(|w| w.name == name) else {
            return Err(Self::missing(name));
        };
        *w = layout;
        self.workspace = name.to_string();
        Ok(())
    }

    /// Put the workspace named `name`'s tabs, columns and panes on the
    /// screen (the place read stays). The workspace itself is unchanged.
    pub fn open_workspace(&mut self, name: &str) -> Result<()> {
        let Some(w) = self.workspaces.iter().find(|w| w.name == name).cloned() else {
            return Err(Self::missing(name));
        };
        self.hidden = w.hidden;
        self.interlinear = w.interlinear;
        self.tabs = w.tabs;
        self.panes = w.panes;
        self.workspace = w.name;
        Ok(())
    }

    /// Rename a workspace.
    pub fn rename_workspace(&mut self, from: &str, to: &str) -> Result<()> {
        let to = self.new_workspace_name(to, Some(from))?;
        let Some(w) = self.workspaces.iter_mut().find(|w| w.name == from) else {
            return Err(Self::missing(from));
        };
        w.name = to.clone();
        if self.workspace == from {
            self.workspace = to;
        }
        Ok(())
    }

    /// Delete a workspace (what is on the screen stays).
    pub fn delete_workspace(&mut self, name: &str) -> Result<()> {
        let before = self.workspaces.len();
        self.workspaces.retain(|w| w.name != name);
        if self.workspaces.len() == before {
            return Err(Self::missing(name));
        }
        if self.workspace == name {
            self.workspace.clear();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tab_tests {
    use super::*;

    fn ids(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn tabs_kept_in_order_new_shown_ones_added_and_capped() {
        let installed = ids(&["wlc", "gnt", "bsb", "kjv"]);
        // nothing saved yet: every resource
        assert_eq!(open_tabs(&[], &installed, &[true, false, true, false]), installed);
        // saved order kept; an uninstalled one dropped; a shown one not open added
        assert_eq!(open_tabs(&ids(&["kjv", "gone", "bsb"]), &installed, &[true, false, true, false]), ids(&["kjv", "bsb", "wlc"]));
        // a closed (not shown) one stays closed
        assert_eq!(open_tabs(&ids(&["bsb"]), &installed, &[false, false, true, false]), ids(&["bsb"]));
        let many: Vec<String> = (0..15).map(|i| format!("b{i}")).collect();
        assert_eq!(open_tabs(&[], &many, &[true; 15]).len(), MAX_TABS);
    }

    #[test]
    fn tabs_are_saved_and_read_back() {
        let d = std::env::temp_dir().join(format!("barley-tabs-{}", std::process::id()));
        let path = d.join(FILE_NAME);
        let r = Reading { tabs: ids(&["bsb", "wlc"]), ..Default::default() };
        r.save(&path).unwrap();
        assert_eq!(Reading::load(&path).unwrap().tabs, ids(&["bsb", "wlc"]));
        // files from before tabs read as none
        std::fs::write(&path, r#"{"hidden":["kjv"]}"#).unwrap();
        assert!(Reading::load(&path).unwrap().tabs.is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }
}
