//! The user's notes, bookmarks and labels on Bible passages.
//!
//! Notes are anchored to a verse range in a reference scheme, not to a
//! resource, so a note made while reading one translation shows beside every
//! other text of the same verses (PLAN.md §4.7). Barley's navigation scheme
//! is [`NAV_SCHEME`].
//!
//! They live in one JSON file (`notes.json` beside the library) that people
//! can read, back up and carry to another device. Saving writes a new file
//! and renames it into place, keeping the previous version as
//! `notes.json.bak`. A file that can't be read is an error, and is never
//! overwritten: losing someone's notes is worse than not saving a new one.
//!
//! Deleted notes leave a tombstone (id and time) so that a later merge of
//! two copies (sync, or a copy from another device) doesn't bring them back.
//!
//! Bookmarks and highlights are notes too (PLAN.md D31): a note may carry
//! labels and may have no text. Labels (name, colour, style) live in the
//! same file. Format 1 kept highlights apart, one per verse with the id
//! `hl:<verse>`; they are read as bookmarks with the default label of their
//! colour, keeping their ids so merges with old copies still match.
//!
//! Notes need not be about a verse (PLAN.md D34): a sermon or a journal
//! entry has a title and text, and may be linked to any number of passages.
//! Every note, highlight and bookmark is in one notebook; four default
//! notebooks (Quick notes, Verse notes, Highlights, Bookmarks, fixed ids)
//! take what isn't put elsewhere. Plain bookmarks are records of their own
//! (`bookmark`), so a highlight losing its last label never deletes one.
//!
//! Export writes the same format ([`Notes::export`]); import merges another
//! copy into this one ([`Notes::merge`]): the newer version of each note
//! wins, and a deletion wins over versions older than it. An imported file is
//! checked in full before anything changes.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sheaf_refs::Book;

use crate::library::NAV_SCHEME;
use crate::{Error, Place, Result, split_ref};

pub const FILE_NAME: &str = "notes.json";
/// 2 adds labels on bookmarks (D31); 3 notebooks, notes without a verse,
/// linked passages, titles and plain bookmarks (D34). Formats 1 and 2 are
/// still read.
const FORMAT: u32 = 3;
/// Larger imports are refused (about a million short notes).
pub const MAX_IMPORT_BYTES: u64 = 64 << 20;

/// A verse range: `start` and `end` are OSIS verse refs (`John.3.16`) in
/// `scheme`, with `start <= end`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Anchor {
    pub scheme: String,
    pub start: String,
    pub end: String,
}

/// A position in canonical order: (book index, chapter, verse).
type Pos = (usize, u32, u32);

fn pos(r: &str) -> Option<Pos> {
    let (b, c, v) = split_ref(r)?;
    Some((book_index(b), c, v))
}

fn book_index(b: &Book) -> usize {
    sheaf_refs::BOOKS.iter().position(|x| x.osis == b.osis).unwrap_or(usize::MAX)
}

impl Anchor {
    /// Verses `from..=to` of one chapter, in Barley's navigation scheme.
    pub fn verses(book: &Book, chapter: u32, from: u32, to: u32) -> Anchor {
        let (a, b) = (from.min(to), from.max(to));
        Anchor { scheme: NAV_SCHEME.into(), start: format!("{}.{chapter}.{a}", book.osis), end: format!("{}.{chapter}.{b}", book.osis) }
    }

    fn range(&self) -> Option<(Pos, Pos)> {
        Some((pos(&self.start)?, pos(&self.end)?))
    }

    /// Where to go to read it.
    pub fn place(&self) -> Option<Place> {
        let (b, c, v) = split_ref(&self.start)?;
        Some(Place { book: b, chapter: c, verse: Some(v) })
    }

    /// "John 3:16", "John 3:16–18", "John 3:36–4:2".
    pub fn label(&self) -> String {
        match (split_ref(&self.start), split_ref(&self.end)) {
            (Some((b, c, v)), Some((b2, c2, v2))) => {
                if b.osis == b2.osis && c == c2 && v == v2 {
                    format!("{} {c}:{v}", b.name)
                } else if b.osis == b2.osis && c == c2 {
                    format!("{} {c}:{v}–{v2}", b.name)
                } else if b.osis == b2.osis {
                    format!("{} {c}:{v}–{c2}:{v2}", b.name)
                } else {
                    format!("{} {c}:{v} – {} {c2}:{v2}", b.name, b2.name)
                }
            }
            _ => format!("{}–{}", self.start, self.end),
        }
    }

    /// Do the two ranges share a verse?
    pub fn overlaps(&self, other: &Anchor) -> bool {
        match (self.range(), other.range()) {
            (Some((s, e)), Some((s2, e2))) => s <= e2 && s2 <= e,
            _ => false,
        }
    }

    /// Does the range include any verse of this chapter?
    pub fn touches_chapter(&self, book: &Book, chapter: u32) -> bool {
        let Some((s, e)) = self.range() else { return false };
        let b = book_index(book);
        (s.0, s.1) <= (b, chapter) && (b, chapter) <= (e.0, e.1)
    }

    /// The last verse of the range within this chapter, given the chapter's
    /// verses (for showing a note after the text it is about).
    pub fn last_verse_in(&self, book: &Book, chapter: u32, verses: &[u32]) -> Option<u32> {
        let (s, e) = self.range()?;
        let b = book_index(book);
        verses.iter().copied().filter(|&v| s <= (b, chapter, v) && (b, chapter, v) <= e).max()
    }

    fn check(&self) -> Result<()> {
        if self.scheme != NAV_SCHEME {
            return Err(Error::Invalid(format!("note range {}–{} is in {}, which Barley doesn't map yet (only {NAV_SCHEME})", self.start, self.end, self.scheme)));
        }
        match self.range() {
            Some((s, e)) if s <= e => Ok(()),
            Some(_) => Err(Error::Invalid(format!("note range {}–{} runs backwards", self.start, self.end))),
            None => Err(Error::Invalid(format!("note range {}–{} is not a verse reference", self.start, self.end))),
        }
    }
}

/// A bookmark: a verse range with labels, and perhaps a note. With text it
/// is a note; with only labels, a highlight or plain bookmark (D31).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Note {
    /// Random, unique across devices (`hl:<verse>` for highlights made by
    /// notes format 1).
    pub id: String,
    /// The verses it is on (a verse note, highlight or bookmark); None for a
    /// note of its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anchor: Option<Anchor>,
    /// Other passages it is about (a sermon's texts).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<Anchor>,
    /// Its title; empty means the first line of its text stands for one.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub title: String,
    /// Its notebook's id. One that no notebook has (deleted on another
    /// device) counts as the default notebook for its kind.
    #[serde(default)]
    pub notebook: String,
    /// A plain bookmark: never takes labels or text, and stays until removed.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub bookmark: bool,
    /// Ids of its labels; ids no label has are ignored.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub labels: Vec<String>,
    /// The note; empty for a bookmark without one.
    #[serde(default)]
    pub text: String,
    /// Unix seconds.
    pub created: u64,
    pub modified: u64,
    /// When its earlier versions were made (the last [`HISTORY`]), so a
    /// merge can tell an edit of a version from a separate edit made at the
    /// same time on another device.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub history: Vec<u64>,
    /// A copy kept because the note was edited on two devices at once: the
    /// version that was not the newer one.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub conflict: bool,
}

/// How many earlier versions a note remembers.
pub const HISTORY: usize = 20;

/// What a record is, which decides its default notebook.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteKind {
    /// A note of its own, about no verse.
    Note,
    /// A note on verses.
    VerseNote,
    /// Verses with labels and no text.
    Highlight,
    Bookmark,
}

impl NoteKind {
    /// The notebook a record of this kind goes in unless put elsewhere.
    pub fn default_notebook(self) -> &'static str {
        match self {
            NoteKind::Note => QUICK_NOTES,
            NoteKind::VerseNote => VERSE_NOTES,
            NoteKind::Highlight => HIGHLIGHTS,
            NoteKind::Bookmark => BOOKMARKS,
        }
    }
}

impl Note {
    pub fn has_text(&self) -> bool {
        !self.text.trim().is_empty()
    }

    pub fn kind(&self) -> NoteKind {
        match &self.anchor {
            None => NoteKind::Note,
            Some(_) if self.bookmark => NoteKind::Bookmark,
            Some(_) if self.has_text() => NoteKind::VerseNote,
            Some(_) => NoteKind::Highlight,
        }
    }

    /// Its title, or what stands for one: the first line of its text
    /// (without Markdown marks), else its verses, else "Untitled note".
    pub fn display_title(&self) -> String {
        if !self.title.trim().is_empty() {
            return self.title.trim().to_string();
        }
        let first = self.text.lines().map(|l| l.trim().trim_start_matches(['#', '-', '*', '>', ' ']).trim()).find(|l| !l.is_empty());
        match (first, &self.anchor) {
            (Some(l), _) => {
                let l = l.replace("**", "").replace('*', "");
                if l.chars().count() > 80 { format!("{}…", l.chars().take(79).collect::<String>().trim_end()) } else { l }
            }
            (None, Some(a)) => a.label(),
            (None, None) => "Untitled note".into(),
        }
    }

    fn range(&self) -> Option<(Pos, Pos)> {
        self.anchor.as_ref().and_then(Anchor::range)
    }

    fn touches_chapter(&self, book: &Book, chapter: u32) -> bool {
        self.anchor.as_ref().is_some_and(|a| a.touches_chapter(book, chapter))
    }

    fn in_verses(&self, book: &Book, chapter: u32, verses: &[u32]) -> bool {
        self.anchor.as_ref().is_some_and(|a| a.last_verse_in(book, chapter, verses).is_some())
    }

    /// Record a change made at `t`.
    fn touch(&mut self, t: u64) {
        if self.history.last() != Some(&self.modified) {
            self.history.push(self.modified);
        }
        if self.history.len() > HISTORY {
            self.history.drain(..self.history.len() - HISTORY);
        }
        self.modified = t;
    }
}

/// If two versions of a note were edited separately (neither is an edit of
/// the other) and their texts differ, the older one as a conflict copy. Its
/// id comes from the version, so every device makes the same copy.
fn conflict_copy(a: &Note, b: &Note) -> Option<Note> {
    if a.modified == b.modified || !a.has_text() || !b.has_text() || a.text.trim() == b.text.trim() {
        return None;
    }
    // notes from before versions were remembered can't be told apart
    if a.history.is_empty() || b.history.is_empty() || a.history.contains(&b.modified) || b.history.contains(&a.modified) {
        return None;
    }
    let loser = if a.modified < b.modified { a } else { b };
    Some(Note {
        id: format!("{}~{}", loser.id, loser.modified),
        anchor: loser.anchor.clone(),
        links: loser.links.clone(),
        title: loser.title.clone(),
        notebook: loser.notebook.clone(),
        bookmark: loser.bookmark,
        labels: loser.labels.clone(),
        text: loser.text.clone(),
        created: loser.modified,
        modified: loser.modified,
        history: vec![],
        conflict: true,
    })
}

/// How a label shows on the verses it marks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Style {
    /// The verse's background.
    #[default]
    Highlight,
    /// A coloured bar beside the verse.
    Marker,
    /// A coloured line under the verse's text.
    Underline,
    /// A style from a newer Barley, shown as a highlight.
    #[serde(other)]
    Other,
}

impl Style {
    pub const ALL: [Style; 3] = [Style::Highlight, Style::Marker, Style::Underline];

    pub fn name(self) -> &'static str {
        match self {
            Style::Highlight | Style::Other => "Highlight",
            Style::Marker => "Marker",
            Style::Underline => "Underline",
        }
    }
}

/// A label for bookmarks: "Promises", "Prayer", or a plain colour.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Label {
    pub id: String,
    pub name: String,
    /// One of [`COLOURS`]; a newer Barley may add more (shown as the first).
    pub colour: String,
    #[serde(default)]
    pub style: Style,
    pub created: u64,
    pub modified: u64,
}

/// Label colours, by name (the app chooses the shades).
pub const COLOURS: &[&str] = &["yellow", "green", "teal", "pink", "purple", "orange", "red", "grey"];

/// The labels every notes file starts with (fixed ids, so two devices'
/// defaults are the same labels when merged). They can be renamed,
/// restyled or deleted like any other.
pub const DEFAULT_LABELS: &[(&str, &str)] = &[("yellow", "Yellow"), ("green", "Green"), ("pink", "Pink"), ("purple", "Purple")];

/// A notebook: notes, highlights and bookmarks kept together ("Sermon on
/// Romans 8", "Journal").
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Notebook {
    pub id: String,
    pub name: String,
    pub created: u64,
    pub modified: u64,
    /// A journal: new notes are titled with the day's date, and its notes
    /// are listed by when they were written.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub journal: bool,
}

pub const QUICK_NOTES: &str = "quick-notes";
pub const VERSE_NOTES: &str = "verse-notes";
pub const HIGHLIGHTS: &str = "highlights";
pub const BOOKMARKS: &str = "bookmarks";

/// The notebooks every notes file has (fixed ids, so two devices' defaults
/// are the same notebooks when merged). They can be renamed, not deleted:
/// they are where things go when no other notebook is chosen.
pub const DEFAULT_NOTEBOOKS: &[(&str, &str)] = &[(QUICK_NOTES, "Quick notes"), (VERSE_NOTES, "Verse notes"), (HIGHLIGHTS, "Highlights"), (BOOKMARKS, "Bookmarks")];

/// What notes, labels and notebooks share for merging.
trait Item: Clone {
    fn id(&self) -> &str;
    fn modified(&self) -> u64;
}

impl Item for Note {
    fn id(&self) -> &str {
        &self.id
    }
    fn modified(&self) -> u64 {
        self.modified
    }
}

impl Item for Label {
    fn id(&self) -> &str {
        &self.id
    }
    fn modified(&self) -> u64 {
        self.modified
    }
}

impl Item for Notebook {
    fn id(&self) -> &str {
        &self.id
    }
    fn modified(&self) -> u64 {
        self.modified
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Deleted {
    pub id: String,
    pub at: u64,
}

/// A highlight as notes format 1 stored it: one verse, one colour.
#[derive(Debug, Clone, Deserialize)]
struct OldHighlight {
    id: String,
    anchor: Anchor,
    colour: String,
    created: u64,
    modified: u64,
}

#[derive(Debug, Serialize, Deserialize)]
struct File {
    notes_format: u32,
    #[serde(default)]
    labels: Vec<Label>,
    #[serde(default)]
    notebooks: Vec<Notebook>,
    notes: Vec<Note>,
    /// Format 1 only; read and converted.
    #[serde(default, skip_serializing)]
    highlights: Vec<OldHighlight>,
    #[serde(default)]
    deleted: Vec<Deleted>,
}

/// All notes, bookmarks and labels, kept in canonical order of anchors.
#[derive(Debug, Clone)]
pub struct Notes {
    path: PathBuf,
    notes: Vec<Note>,
    labels: Vec<Label>,
    notebooks: Vec<Notebook>,
    deleted: Vec<Deleted>,
    /// Where new verse notes, highlights and bookmarks go instead of their
    /// default notebooks (this device's choice, not saved here).
    pub active: Option<String>,
}

/// How a verse is marked by its labels: the colour of each style, the
/// most recently changed bookmark winning.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VerseMarks {
    pub highlight: Option<String>,
    pub marker: Option<String>,
    pub underline: Option<String>,
    /// A plain bookmark is on it.
    pub bookmark: bool,
    /// A note is linked to it (D34; mentions in a note's text don't mark it).
    pub linked: bool,
}

/// How a note is about a passage (see [`Notes::about`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum About {
    /// The passage is one of the note's links.
    Linked,
    /// The note's text names the passage ("see Rom 8:28").
    Mentions,
}

/// The passages a text names (`Rom 8:28`, `1 Cor 13:4-7`), each within one
/// chapter, in the order written.
pub fn mentioned(text: &str) -> Vec<Anchor> {
    crate::notetext::references(text)
        .into_iter()
        .filter_map(|(start, end, p)| {
            let v = p.verse?;
            let written = &text[start..end];
            let last = if written.contains(['-', '–']) { written.rsplit(['-', '–']).next().and_then(|t| t.parse::<u32>().ok()).filter(|&l| l >= v).unwrap_or(v) } else { v };
            Some(Anchor::verses(p.book, p.chapter, v, last))
        })
        .collect()
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// 128 random-enough bits as hex. Ids only need to be unique, not secret.
fn new_id(text: &str) -> String {
    use sha2::{Digest, Sha256};
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let mut h = Sha256::new();
    let t = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    h.update(t.to_le_bytes());
    h.update(std::process::id().to_le_bytes());
    h.update(COUNTER.fetch_add(1, Ordering::Relaxed).to_le_bytes());
    // the address of a stack value varies between runs (ASLR)
    h.update((&t as *const u128 as usize).to_le_bytes());
    h.update(text.as_bytes());
    h.finalize()[..16].iter().map(|b| format!("{b:02x}")).collect()
}

/// What [`Notes::merge`] changed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Merged {
    /// Notes and bookmarks this copy didn't have.
    pub added: usize,
    /// Notes and bookmarks the other copy had a newer version of.
    pub updated: usize,
    /// Notes and bookmarks the other copy had deleted since they were last
    /// changed here.
    pub removed: usize,
    /// Notes and bookmarks left as they were.
    pub unchanged: usize,
    /// Labels added, changed or removed.
    pub labels: usize,
    /// Notebooks added, changed or removed.
    pub notebooks: usize,
    /// Notes edited on two devices at once, the other version kept as a copy.
    pub conflicts: usize,
}

impl Merged {
    pub fn changed(&self) -> bool {
        self.added + self.updated + self.removed + self.labels + self.notebooks + self.conflicts > 0
    }
}

/// Merge one kind of item: the newer version of each wins, and a deletion
/// wins over versions not newer than it. Counts (added, updated, removed,
/// unchanged).
fn merge_items<T: Item>(mine: Vec<T>, theirs: Vec<T>, deleted: &std::collections::HashMap<String, u64>) -> (Vec<T>, [usize; 4]) {
    use std::collections::HashMap;
    let gone = |t: &T| deleted.get(t.id()).is_some_and(|&at| at >= t.modified());
    let mut theirs: HashMap<String, T> = theirs.into_iter().map(|t| (t.id().to_string(), t)).collect();
    let mut counts = [0; 4];
    let mut out = Vec::with_capacity(mine.len() + theirs.len());
    for m in mine {
        let newer = theirs.remove(m.id()).filter(|t| t.modified() > m.modified());
        let updated = newer.is_some();
        let item = newer.unwrap_or(m);
        if gone(&item) {
            counts[2] += 1;
        } else {
            counts[if updated { 1 } else { 3 }] += 1;
            out.push(item);
        }
    }
    for (_, t) in theirs {
        if !gone(&t) {
            counts[0] += 1;
            out.push(t);
        }
    }
    (out, counts)
}

fn check_id(id: &str, what: &str, kind: &str) -> Result<()> {
    if id.is_empty() || id.len() > 128 {
        return Err(Error::Invalid(format!("{what} has a {kind} with a bad id {id:?}")));
    }
    Ok(())
}

fn check_colour(colour: &str) -> bool {
    !colour.is_empty() && colour.len() <= 20 && colour.bytes().all(|b| b.is_ascii_lowercase())
}

/// Parse and check a notes file (format 1 or 2), converting format 1's
/// highlights to bookmarks with the default labels. `what` names it in
/// errors.
/// Check the text of a notes file or export without loading it: how many
/// notes and bookmarks it holds.
pub fn check(text: &str, what: &str) -> Result<usize> {
    Ok(parse(text, what)?.notes.len())
}

fn parse(text: &str, what: &str) -> Result<File> {
    let mut f: File = serde_json::from_str(text).map_err(|e| Error::Invalid(format!("{what} can't be read: {e}")))?;
    if !(1..=FORMAT).contains(&f.notes_format) {
        let why = if f.notes_format > FORMAT { "newer than this Barley understands" } else { "not one Barley knows" };
        return Err(Error::Invalid(format!("{what} is notes format {}, {why} ({FORMAT})", f.notes_format)));
    }
    let mut ids = std::collections::HashSet::new();
    for h in &f.highlights {
        h.anchor.check().map_err(|e| Error::Invalid(format!("{what}: {e}")))?;
        if h.id != format!("hl:{}", h.anchor.start) || h.anchor.start != h.anchor.end {
            return Err(Error::Invalid(format!("{what} has a highlight {:?} that isn't one verse with the id hl:<verse>", h.id)));
        }
        if !check_colour(&h.colour) {
            return Err(Error::Invalid(format!("{what} has a highlight with a bad colour {:?}", h.colour)));
        }
    }
    for h in std::mem::take(&mut f.highlights) {
        f.notes.push(Note { id: h.id, anchor: Some(h.anchor), links: vec![], title: String::new(), notebook: String::new(), bookmark: false, labels: vec![h.colour], text: String::new(), created: h.created, modified: h.modified, history: vec![], conflict: false });
    }
    for note in &f.notes {
        check_id(&note.id, what, "note")?;
        if !ids.insert(note.id.as_str()) {
            return Err(Error::Invalid(format!("{what} has two notes or bookmarks with the id {}", note.id)));
        }
        for a in note.anchor.iter().chain(&note.links) {
            a.check().map_err(|e| Error::Invalid(format!("{what}: {e}")))?;
        }
        if note.links.len() > 1000 || note.title.chars().count() > 500 || note.notebook.len() > 128 {
            return Err(Error::Invalid(format!("{what} has a note {} with too many links, or too long a title or notebook id", note.id)));
        }
        if note.bookmark && (note.anchor.is_none() || note.has_text() || !note.labels.is_empty()) {
            return Err(Error::Invalid(format!("{what} has a bookmark {} that isn't on verses, or has text or labels", note.id)));
        }
        if note.labels.len() > 100 || note.labels.iter().any(|l| l.is_empty() || l.len() > 128) {
            return Err(Error::Invalid(format!("{what} has a bookmark {} with bad labels", note.id)));
        }
    }
    let mut label_ids = std::collections::HashSet::new();
    for l in &f.labels {
        check_id(&l.id, what, "label")?;
        if !label_ids.insert(l.id.as_str()) {
            return Err(Error::Invalid(format!("{what} has two labels with the id {}", l.id)));
        }
        if l.name.trim().is_empty() || l.name.chars().count() > 200 {
            return Err(Error::Invalid(format!("{what} has a label {} with a bad name", l.id)));
        }
        if !check_colour(&l.colour) {
            return Err(Error::Invalid(format!("{what} has a label with a bad colour {:?}", l.colour)));
        }
    }
    let mut book_ids = std::collections::HashSet::new();
    for b in &f.notebooks {
        check_id(&b.id, what, "notebook")?;
        if !book_ids.insert(b.id.as_str()) {
            return Err(Error::Invalid(format!("{what} has two notebooks with the id {}", b.id)));
        }
        if b.name.trim().is_empty() || b.name.chars().count() > 200 {
            return Err(Error::Invalid(format!("{what} has a notebook {} with a bad name", b.id)));
        }
    }
    // from format 2: each record in the default notebook for its kind
    for n in &mut f.notes {
        if n.notebook.is_empty() {
            n.notebook = n.kind().default_notebook().to_string();
        }
    }
    f.notes_format = FORMAT;
    Ok(f)
}

impl Notes {
    /// Read the notes file; no file means no notes yet.
    pub fn load(path: &Path) -> Result<Notes> {
        let mut n = Notes { path: path.to_path_buf(), notes: vec![], labels: vec![], notebooks: vec![], deleted: vec![], active: None };
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                n.default_labels();
                n.default_notebooks();
                return Ok(n);
            }
            Err(e) => return Err(e.into()),
        };
        let f = parse(&text, &path.display().to_string())?;
        n.notes = f.notes;
        n.labels = f.labels;
        n.notebooks = f.notebooks;
        n.deleted = f.deleted;
        n.default_labels();
        n.default_notebooks();
        n.sort();
        Ok(n)
    }

    /// Add the default notebooks that are missing, made at time 0 so any
    /// renaming on any device is newer.
    fn default_notebooks(&mut self) {
        for (i, (id, name)) in DEFAULT_NOTEBOOKS.iter().enumerate() {
            if !self.notebooks.iter().any(|b| b.id == *id) {
                self.notebooks.insert(i.min(self.notebooks.len()), Notebook { id: id.to_string(), name: name.to_string(), created: 0, modified: 0, journal: false });
            }
        }
    }

    /// Add the default labels that are neither here nor deleted. Made at
    /// time 0, so any change to them on any device is newer.
    fn default_labels(&mut self) {
        for (i, (id, name)) in DEFAULT_LABELS.iter().enumerate() {
            if !self.labels.iter().any(|l| l.id == *id) && !self.deleted.iter().any(|d| d.id == *id) {
                self.labels.insert(i.min(self.labels.len()), Label { id: id.to_string(), name: name.to_string(), colour: id.to_string(), style: Style::Highlight, created: 0, modified: 0 });
            }
        }
    }

    /// Everything as a file to keep or carry to another device (the same
    /// format as `notes.json`, deletions included so a later import
    /// elsewhere removes them too).
    pub fn export(&self) -> Result<Vec<u8>> {
        let f = File { notes_format: FORMAT, labels: self.labels.clone(), notebooks: self.notebooks.clone(), notes: self.notes.clone(), highlights: vec![], deleted: self.deleted.clone() };
        serde_json::to_vec_pretty(&f).map_err(|e| Error::Invalid(e.to_string()))
    }

    /// Merge an exported copy into these notes and save if anything changed.
    /// The whole file is checked first; a bad one changes nothing.
    pub fn merge(&mut self, exported: &[u8]) -> Result<Merged> {
        if exported.len() as u64 > MAX_IMPORT_BYTES {
            return Err(Error::Invalid(format!("the file is larger than {} MiB, too large for a notes file", MAX_IMPORT_BYTES >> 20)));
        }
        let text = std::str::from_utf8(exported).map_err(|_| Error::Invalid("the file is not text (UTF-8), so it isn't a Barley notes file".into()))?;
        let other = parse(text, "the file")?;

        use std::collections::HashMap;
        // the latest deletion of each id, from both copies
        let mut deleted: HashMap<String, u64> = HashMap::new();
        for d in self.deleted.iter().chain(&other.deleted) {
            let at = deleted.entry(d.id.clone()).or_insert(d.at);
            *at = (*at).max(d.at);
        }
        // notes edited here and there separately: keep the older version too
        let mut theirs = other.notes;
        let copies: Vec<Note> = {
            let mine: HashMap<&str, &Note> = self.notes.iter().map(|n| (n.id.as_str(), n)).collect();
            theirs.iter().filter_map(|t| mine.get(t.id.as_str()).and_then(|m| conflict_copy(m, t))).filter(|c| !mine.contains_key(c.id.as_str())).collect()
        };
        let before: std::collections::HashSet<String> = self.notes.iter().map(|n| n.id.clone()).collect();
        theirs.extend(copies);
        let (notes, [added, updated, removed, unchanged]) = merge_items(std::mem::take(&mut self.notes), theirs, &deleted);
        let (labels, [l_added, l_updated, l_removed, _]) = merge_items(std::mem::take(&mut self.labels), other.labels, &deleted);
        let (notebooks, [b_added, b_updated, b_removed, _]) = merge_items(std::mem::take(&mut self.notebooks), other.notebooks, &deleted);
        // conflict copies made here or arriving from another device
        let conflicts = notes.iter().filter(|n| n.conflict && !before.contains(&n.id)).count();
        let report = Merged { added: added - conflicts, updated, removed, unchanged, labels: l_added + l_updated + l_removed, notebooks: b_added + b_updated + b_removed, conflicts };
        // an item changed after a deletion elsewhere is kept, without its tombstone
        for id in notes.iter().map(|n| &n.id).chain(labels.iter().map(|l| &l.id)).chain(notebooks.iter().map(|b| &b.id)) {
            deleted.remove(id);
        }
        let mut deleted: Vec<Deleted> = deleted.into_iter().map(|(id, at)| Deleted { id, at }).collect();
        deleted.sort_by(|a, b| a.at.cmp(&b.at).then(a.id.cmp(&b.id)));
        let mut before = self.deleted.clone();
        before.sort_by(|a, b| a.at.cmp(&b.at).then(a.id.cmp(&b.id)));
        let tombstones_changed = deleted != before;
        self.notes = notes;
        self.labels = labels;
        self.notebooks = notebooks;
        self.deleted = deleted;
        self.default_labels();
        self.default_notebooks();
        self.sort();
        if report.changed() || tombstones_changed {
            self.save()?;
        }
        Ok(report)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn sort(&mut self) {
        self.notes.sort_by(|a, b| a.range().cmp(&b.range()).then(a.created.cmp(&b.created)).then(a.id.cmp(&b.id)));
    }

    /// Write the file: a temporary file renamed into place, the old one kept
    /// as `.bak`.
    pub fn save(&self) -> Result<()> {
        let json = self.export()?;
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = self.path.with_extension("json.tmp");
        {
            use std::io::Write;
            let mut out = std::fs::File::create(&tmp)?;
            out.write_all(&json)?;
            out.sync_all()?;
        }
        if self.path.exists() {
            std::fs::copy(&self.path, self.path.with_extension("json.bak"))?;
        }
        std::fs::rename(&tmp, &self.path)?;
        Ok(())
    }

    /// Every note and bookmark: notes of their own first, then in Bible order.
    pub fn all(&self) -> &[Note] {
        &self.notes
    }

    pub fn get(&self, id: &str) -> Option<&Note> {
        self.notes.iter().find(|n| n.id == id)
    }

    /// Notes with text about any verse of this chapter (bookmarks without
    /// text show only through their labels).
    pub fn in_chapter(&self, book: &Book, chapter: u32) -> Vec<&Note> {
        self.notes.iter().filter(|n| n.has_text() && n.touches_chapter(book, chapter)).collect()
    }

    /// Notes and bookmarks whose title, text or reference contains `query`
    /// (any case), with `label` among their labels if given; `Some("")`
    /// means those with no label. Notes of their own first, then in Bible
    /// order.
    pub fn search(&self, query: &str, label: Option<&str>) -> Vec<&Note> {
        let q = query.trim().to_lowercase();
        self.notes
            .iter()
            .filter(|n| match label {
                None => true,
                Some("") => n.labels.iter().all(|l| self.label(l).is_none()),
                Some(l) => n.labels.iter().any(|x| x == l),
            })
            .filter(|n| q.is_empty() || n.title.to_lowercase().contains(&q) || n.text.to_lowercase().contains(&q) || n.anchor.iter().chain(&n.links).any(|a| a.label().to_lowercase().contains(&q)))
            .collect()
    }

    /// Add a note and save. Returns its id.
    pub fn add(&mut self, anchor: Anchor, text: &str) -> Result<String> {
        self.add_with(anchor, text, vec![])
    }

    /// Add a note or bookmark with labels and save. It goes in the active
    /// notebook if there is one, else the default for its kind. Returns its id.
    pub fn add_with(&mut self, anchor: Anchor, text: &str, labels: Vec<String>) -> Result<String> {
        anchor.check()?;
        self.push(Some(anchor), String::new(), text, labels, None, false)
    }

    /// Add a note of its own (about no verse) to a notebook, and save.
    /// Returns its id.
    pub fn add_note(&mut self, title: &str, text: &str, notebook: &str) -> Result<String> {
        self.check_notebook(notebook)?;
        self.push(None, title.trim().to_string(), text, vec![], Some(notebook), false)
    }

    fn push(&mut self, anchor: Option<Anchor>, title: String, text: &str, labels: Vec<String>, notebook: Option<&str>, bookmark: bool) -> Result<String> {
        let t = now();
        let id = new_id(text);
        let mut n = Note { id: id.clone(), anchor, links: vec![], title, notebook: String::new(), bookmark, labels, text: text.trim_end().to_string(), created: t, modified: t, history: vec![], conflict: false };
        let active = self.active.as_deref().filter(|a| self.notebook(a).is_some());
        n.notebook = notebook.or(active).unwrap_or(n.kind().default_notebook()).to_string();
        self.notes.push(n);
        self.sort();
        self.save()?;
        Ok(id)
    }

    /// Change a note's title and text, and save.
    pub fn update_note(&mut self, id: &str, title: &str, text: &str) -> Result<()> {
        let n = self.notes.iter_mut().find(|n| n.id == id).ok_or_else(|| Error::NotFound(format!("no note {id}")))?;
        if n.bookmark {
            return Err(Error::Invalid("a bookmark has no text: add a note to the verses instead".into()));
        }
        let (title, text) = (title.trim(), text.trim_end());
        if title.chars().count() > 500 {
            return Err(Error::Invalid("a title can be at most 500 characters".into()));
        }
        if n.text != text || n.title != title {
            n.text = text.to_string();
            n.title = title.to_string();
            n.conflict = false;
            n.touch(now());
            self.save()?;
        }
        Ok(())
    }

    /// Move a note, highlight or bookmark to another notebook, and save.
    pub fn set_notebook(&mut self, id: &str, notebook: &str) -> Result<()> {
        self.check_notebook(notebook)?;
        let n = self.notes.iter_mut().find(|n| n.id == id).ok_or_else(|| Error::NotFound(format!("no note {id}")))?;
        if n.notebook != notebook {
            n.notebook = notebook.to_string();
            n.touch(now());
            self.save()?;
        }
        Ok(())
    }

    /// Link a note to a passage (or unlink it if it was), and save.
    pub fn toggle_link(&mut self, id: &str, passage: Anchor) -> Result<()> {
        passage.check()?;
        let n = self.notes.iter_mut().find(|n| n.id == id).ok_or_else(|| Error::NotFound(format!("no note {id}")))?;
        match n.links.iter().position(|a| *a == passage) {
            Some(i) => {
                n.links.remove(i);
            }
            None => {
                n.links.push(passage);
                n.links.sort_by_key(|a| a.range());
            }
        }
        n.touch(now());
        self.save()
    }

    /// Change a note's text and save.
    pub fn update(&mut self, id: &str, text: &str) -> Result<()> {
        let n = self.notes.iter_mut().find(|n| n.id == id).ok_or_else(|| Error::NotFound(format!("no note {id}")))?;
        let text = text.trim_end();
        if n.bookmark {
            return Err(Error::Invalid("a bookmark has no text: add a note to the verses instead".into()));
        }
        if n.text != text {
            n.text = text.to_string();
            // an edited conflict copy is the user's note now
            n.conflict = false;
            n.touch(now());
            self.save()?;
        }
        Ok(())
    }

    /// Set a note's or bookmark's labels and save.
    pub fn set_labels(&mut self, id: &str, labels: Vec<String>) -> Result<()> {
        let n = self.notes.iter_mut().find(|n| n.id == id).ok_or_else(|| Error::NotFound(format!("no note {id}")))?;
        if n.bookmark && !labels.is_empty() {
            return Err(Error::Invalid("a bookmark takes no labels: highlight the verses instead".into()));
        }
        if n.labels != labels {
            n.labels = labels;
            n.touch(now());
            self.save()?;
        }
        Ok(())
    }

    /// Delete a note or bookmark and save.
    pub fn delete(&mut self, id: &str) -> Result<()> {
        let i = self.notes.iter().position(|n| n.id == id).ok_or_else(|| Error::NotFound(format!("no note {id}")))?;
        self.notes.remove(i);
        self.tombstone(id);
        self.save()
    }

    fn tombstone(&mut self, id: &str) {
        self.deleted.retain(|d| d.id != id);
        self.deleted.push(Deleted { id: id.to_string(), at: now() });
    }

    // ---- notebooks ----

    /// Every notebook: Quick notes first, then the user's by name, then the
    /// other defaults (Verse notes, Highlights, Bookmarks).
    pub fn notebooks(&self) -> Vec<&Notebook> {
        let rank = |b: &Notebook| match b.id.as_str() {
            QUICK_NOTES => 0,
            VERSE_NOTES => 2,
            HIGHLIGHTS => 3,
            BOOKMARKS => 4,
            _ => 1,
        };
        let mut v: Vec<&Notebook> = self.notebooks.iter().collect();
        v.sort_by(|a, b| rank(a).cmp(&rank(b)).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())).then(a.id.cmp(&b.id)));
        v
    }

    pub fn notebook(&self, id: &str) -> Option<&Notebook> {
        self.notebooks.iter().find(|b| b.id == id)
    }

    fn check_notebook(&self, id: &str) -> Result<()> {
        self.notebook(id).map(|_| ()).ok_or_else(|| Error::NotFound(format!("no notebook {id}")))
    }

    /// The notebook a record is in: its own, or the default for its kind if
    /// that one is gone.
    pub fn notebook_of<'a>(&self, n: &'a Note) -> &'a str {
        if self.notebook(&n.notebook).is_some() { &n.notebook } else { n.kind().default_notebook() }
    }

    /// What a notebook holds: notes of their own, the latest changed first,
    /// then notes, highlights and bookmarks on verses, in Bible order.
    pub fn in_notebook(&self, id: &str) -> Vec<&Note> {
        let mut own: Vec<&Note> = self.notes.iter().filter(|n| n.anchor.is_none() && self.notebook_of(n) == id).collect();
        if self.notebook(id).is_some_and(|b| b.journal) {
            own.sort_by(|a, b| b.created.cmp(&a.created).then(a.id.cmp(&b.id)));
        } else {
            own.sort_by(|a, b| b.modified.cmp(&a.modified).then(a.id.cmp(&b.id)));
        }
        own.extend(self.notes.iter().filter(|n| n.anchor.is_some() && self.notebook_of(n) == id));
        own
    }

    /// How many records each notebook holds.
    pub fn notebook_counts(&self) -> std::collections::HashMap<String, usize> {
        let mut out = std::collections::HashMap::new();
        for n in &self.notes {
            *out.entry(self.notebook_of(n).to_string()).or_default() += 1;
        }
        out
    }

    fn check_notebook_name(name: &str) -> Result<()> {
        if name.trim().is_empty() || name.chars().count() > 200 {
            return Err(Error::Invalid("a notebook needs a name (at most 200 characters)".into()));
        }
        Ok(())
    }

    /// Make a notebook and save. Returns its id.
    pub fn add_notebook(&mut self, name: &str) -> Result<String> {
        Self::check_notebook_name(name)?;
        let t = now();
        let id = new_id(name);
        self.notebooks.push(Notebook { id: id.clone(), name: name.trim().to_string(), created: t, modified: t, journal: false });
        self.save()?;
        Ok(id)
    }

    /// Rename a notebook and save.
    pub fn rename_notebook(&mut self, id: &str, name: &str) -> Result<()> {
        Self::check_notebook_name(name)?;
        let b = self.notebooks.iter_mut().find(|b| b.id == id).ok_or_else(|| Error::NotFound(format!("no notebook {id}")))?;
        if b.name != name.trim() {
            b.name = name.trim().to_string();
            b.modified = now();
            self.save()?;
        }
        Ok(())
    }

    /// Make a notebook a journal (dated notes, listed by when they were
    /// written), or an ordinary notebook again, and save.
    pub fn set_journal(&mut self, id: &str, journal: bool) -> Result<()> {
        let b = self.notebooks.iter_mut().find(|b| b.id == id).ok_or_else(|| Error::NotFound(format!("no notebook {id}")))?;
        if b.journal != journal {
            b.journal = journal;
            b.modified = now();
            self.save()?;
        }
        Ok(())
    }

    /// A notebook as Markdown, in the order it is listed: each note under
    /// its title, with its passages and labels; highlights and bookmarks
    /// by their verses. `date` names the day a note was written (a Unix
    /// time), or None to leave dates out.
    pub fn markdown(&self, id: &str, date: impl Fn(u64) -> Option<String>) -> Result<String> {
        let b = self.notebook(id).ok_or_else(|| Error::NotFound(format!("no notebook {id}")))?;
        let mut out = format!("# {}\n", b.name);
        for n in self.in_notebook(id) {
            out.push('\n');
            out.push_str(&self.entry_markdown(n, "##", &date));
        }
        Ok(out)
    }

    /// One note as Markdown, for sharing or saving: its title as the
    /// heading, then the day written, passages and labels, then its text.
    pub fn note_markdown(&self, id: &str, date: impl Fn(u64) -> Option<String>) -> Result<String> {
        let n = self.get(id).ok_or_else(|| Error::NotFound(format!("no note {id}")))?;
        Ok(self.entry_markdown(n, "#", &date))
    }

    fn entry_markdown(&self, n: &Note, hashes: &str, date: &impl Fn(u64) -> Option<String>) -> String {
        let heading = match (&n.anchor, n.kind()) {
            (None, _) => n.display_title(),
            (Some(a), NoteKind::Bookmark) => format!("Bookmark: {}", a.label()),
            (Some(a), NoteKind::Highlight) => format!("Highlight: {}", a.label()),
            (Some(a), _) if !n.title.trim().is_empty() => format!("{} ({})", n.title.trim(), a.label()),
            (Some(a), _) => a.label(),
        };
        let mut out = format!("{hashes} {heading}\n\n");
        let mut meta = vec![];
        if let Some(d) = date(n.created) {
            meta.push(format!("Written {d}"));
        }
        if !n.links.is_empty() {
            meta.push(format!("Passages: {}", n.links.iter().map(Anchor::label).collect::<Vec<_>>().join(", ")));
        }
        let labels: Vec<&str> = n.labels.iter().filter_map(|l| self.label(l)).map(|l| l.name.as_str()).collect();
        if !labels.is_empty() {
            meta.push(format!("Labels: {}", labels.join(", ")));
        }
        if !meta.is_empty() {
            out.push_str(&format!("*{}*\n\n", meta.join(" · ")));
        }
        if n.has_text() {
            out.push_str(n.text.trim_end());
            out.push('\n');
        }
        out
    }

    /// Delete a notebook (not a default one) and save. What was in it goes
    /// to the default notebook for its kind, or with `contents_too` is
    /// deleted. Returns how many records were moved or deleted.
    pub fn delete_notebook(&mut self, id: &str, contents_too: bool) -> Result<usize> {
        if DEFAULT_NOTEBOOKS.iter().any(|(d, _)| *d == id) {
            return Err(Error::Invalid("the default notebooks can't be deleted: they hold what isn't put anywhere else".into()));
        }
        let i = self.notebooks.iter().position(|b| b.id == id).ok_or_else(|| Error::NotFound(format!("no notebook {id}")))?;
        self.notebooks.remove(i);
        self.tombstone(id);
        let t = now();
        let mut count = 0;
        let mut gone = vec![];
        for n in self.notes.iter_mut().filter(|n| n.notebook == id) {
            count += 1;
            if contents_too {
                gone.push(n.id.clone());
            } else {
                n.notebook = n.kind().default_notebook().to_string();
                n.touch(t);
            }
        }
        self.notes.retain(|n| !gone.contains(&n.id));
        for g in &gone {
            self.tombstone(g);
        }
        if self.active.as_deref() == Some(id) {
            self.active = None;
        }
        self.save()?;
        Ok(count)
    }

    // ---- bookmarks ----

    /// The plain bookmark on exactly these verses.
    pub fn bookmark_on(&self, anchor: &Anchor) -> Option<&Note> {
        self.notes.iter().find(|n| n.bookmark && n.anchor.as_ref() == Some(anchor))
    }

    /// Bookmark these verses, or remove the bookmark if they have one, and
    /// save. Returns whether they are bookmarked now.
    pub fn toggle_bookmark(&mut self, anchor: Anchor) -> Result<bool> {
        anchor.check()?;
        if let Some(id) = self.bookmark_on(&anchor).map(|n| n.id.clone()) {
            self.delete(&id)?;
            return Ok(false);
        }
        self.push(Some(anchor), String::new(), "", vec![], None, true)?;
        Ok(true)
    }

    /// Verses of this chapter with a plain bookmark.
    pub fn bookmarks_in_chapter(&self, book: &Book, chapter: u32, verses: &[u32]) -> Vec<u32> {
        verses.iter().copied().filter(|&v| self.notes.iter().any(|n| n.bookmark && n.in_verses(book, chapter, &[v]))).collect()
    }

    // ---- labels ----

    /// All labels, in the user's order.
    pub fn labels(&self) -> &[Label] {
        &self.labels
    }

    pub fn label(&self, id: &str) -> Option<&Label> {
        self.labels.iter().find(|l| l.id == id)
    }

    fn check_label(name: &str, colour: &str) -> Result<()> {
        if name.trim().is_empty() || name.chars().count() > 200 {
            return Err(Error::Invalid("a label needs a name (at most 200 characters)".into()));
        }
        if !COLOURS.contains(&colour) {
            return Err(Error::Invalid(format!("{colour} is not a label colour")));
        }
        Ok(())
    }

    /// Make a label and save. Returns its id.
    pub fn add_label(&mut self, name: &str, colour: &str, style: Style) -> Result<String> {
        Self::check_label(name, colour)?;
        let t = now();
        let id = new_id(name);
        self.labels.push(Label { id: id.clone(), name: name.trim().to_string(), colour: colour.to_string(), style, created: t, modified: t });
        self.save()?;
        Ok(id)
    }

    /// Rename or restyle a label and save.
    pub fn update_label(&mut self, id: &str, name: &str, colour: &str, style: Style) -> Result<()> {
        Self::check_label(name, colour)?;
        let l = self.labels.iter_mut().find(|l| l.id == id).ok_or_else(|| Error::NotFound(format!("no label {id}")))?;
        if (l.name.as_str(), l.colour.as_str(), l.style) != (name.trim(), colour, style) {
            l.name = name.trim().to_string();
            l.colour = colour.to_string();
            l.style = style;
            l.modified = now();
            self.save()?;
        }
        Ok(())
    }

    /// Bookmarks with no text whose only label is this one: they would be
    /// left as plain bookmarks if it were deleted.
    pub fn only_label_count(&self, id: &str) -> usize {
        self.notes.iter().filter(|n| !n.has_text() && n.labels.iter().all(|l| l == id) && !n.labels.is_empty()).count()
    }

    /// Delete a label, taking it off every bookmark, and save. With
    /// `bookmarks_too`, bookmarks with no text left with no label are
    /// deleted too (notes with text never are). Returns how many were.
    pub fn delete_label(&mut self, id: &str, bookmarks_too: bool) -> Result<usize> {
        let i = self.labels.iter().position(|l| l.id == id).ok_or_else(|| Error::NotFound(format!("no label {id}")))?;
        self.labels.remove(i);
        self.tombstone(id);
        let t = now();
        let mut gone = vec![];
        for n in &mut self.notes {
            if n.labels.iter().any(|l| l == id) {
                n.labels.retain(|l| l != id);
                n.touch(t);
                if bookmarks_too && n.labels.is_empty() && !n.has_text() {
                    gone.push(n.id.clone());
                }
            }
        }
        self.notes.retain(|n| !gone.contains(&n.id));
        for g in &gone {
            self.tombstone(g);
        }
        self.save()?;
        Ok(gone.len())
    }

    /// Move a label up (`-1`) or down (`1`) the list and save.
    pub fn move_label(&mut self, id: &str, by: i32) -> Result<()> {
        let i = self.labels.iter().position(|l| l.id == id).ok_or_else(|| Error::NotFound(format!("no label {id}")))?;
        let j = (i as i64 + by as i64).clamp(0, self.labels.len() as i64 - 1) as usize;
        if i != j {
            let l = self.labels.remove(i);
            self.labels.insert(j, l);
            self.save()?;
        }
        Ok(())
    }

    // ---- bookmarks on verses ----

    fn exact(&self, anchor: &Anchor) -> Option<usize> {
        // a bookmark without text first, so a label goes on it rather than a note
        let same = |n: &&Note| !n.bookmark && n.anchor.as_ref() == Some(anchor);
        let found = self.notes.iter().filter(same).min_by_key(|n| n.has_text())?;
        self.notes.iter().position(|n| n.id == found.id)
    }

    /// The labels on the bookmark of exactly these verses.
    pub fn labels_on(&self, anchor: &Anchor) -> Vec<String> {
        self.exact(anchor).map(|i| self.notes[i].labels.clone()).unwrap_or_default()
    }

    /// Put a label on these verses, or take it off, and save. The label goes
    /// on the bookmark of exactly these verses, made if there is none; a
    /// bookmark left with no label and no text is deleted.
    pub fn toggle_label(&mut self, anchor: Anchor, label: &str) -> Result<()> {
        anchor.check()?;
        if self.label(label).is_none() {
            return Err(Error::NotFound(format!("no label {label}")));
        }
        match self.exact(&anchor) {
            Some(i) => {
                let n = &mut self.notes[i];
                if let Some(k) = n.labels.iter().position(|l| l == label) {
                    n.labels.remove(k);
                } else {
                    n.labels.push(label.to_string());
                }
                n.touch(now());
                if n.labels.is_empty() && !n.has_text() {
                    let id = n.id.clone();
                    self.notes.remove(i);
                    self.tombstone(&id);
                }
                self.save()
            }
            None => self.add_with(anchor, "", vec![label.to_string()]).map(|_| ()),
        }
    }

    /// Whether any bookmark with labels touches these verses.
    pub fn any_labels(&self, book: &Book, chapter: u32, from: u32, to: u32) -> bool {
        let verses: Vec<u32> = (from.min(to)..=from.max(to)).collect();
        self.notes.iter().any(|n| !n.labels.is_empty() && n.in_verses(book, chapter, &verses))
    }

    /// Take every label off the bookmarks touching these verses, and save;
    /// those left with no text are deleted. Returns how many were changed.
    pub fn clear_labels(&mut self, book: &Book, chapter: u32, from: u32, to: u32) -> Result<usize> {
        let verses: Vec<u32> = (from.min(to)..=from.max(to)).collect();
        let t = now();
        let mut changed = 0;
        let mut gone = vec![];
        for n in &mut self.notes {
            if !n.labels.is_empty() && n.in_verses(book, chapter, &verses) {
                n.labels.clear();
                n.touch(t);
                changed += 1;
                if !n.has_text() {
                    gone.push(n.id.clone());
                }
            }
        }
        self.notes.retain(|n| !gone.contains(&n.id));
        for g in &gone {
            self.tombstone(g);
        }
        if changed > 0 {
            self.save()?;
        }
        Ok(changed)
    }

    /// The notes about a passage, latest changed first: those linked to it,
    /// then (in the same order) those whose text names it. A note on the
    /// passage itself is left out (it is shown with the verses), as are
    /// highlights and bookmarks without text.
    pub fn about(&self, passage: &Anchor) -> Vec<(&Note, About)> {
        let mut out: Vec<(&Note, About)> = self
            .notes
            .iter()
            .filter_map(|n| {
                if n.links.iter().any(|a| a.overlaps(passage)) {
                    return Some((n, About::Linked));
                }
                if !n.has_text() || n.anchor.as_ref().is_some_and(|a| a.overlaps(passage)) {
                    return None;
                }
                mentioned(&n.text).iter().any(|a| a.overlaps(passage)).then_some((n, About::Mentions))
            })
            .collect();
        out.sort_by_key(|(n, how)| (*how == About::Mentions, std::cmp::Reverse(n.modified)));
        out
    }

    /// Notes of their own (no verse), latest changed first.
    pub fn own_notes(&self) -> Vec<&Note> {
        let mut out: Vec<&Note> = self.notes.iter().filter(|n| n.anchor.is_none()).collect();
        out.sort_by_key(|n| std::cmp::Reverse(n.modified));
        out
    }

    /// How each verse of this chapter is marked by labels.
    pub fn marks_in_chapter(&self, book: &Book, chapter: u32, verses: &[u32]) -> std::collections::HashMap<u32, VerseMarks> {
        let mut out: std::collections::HashMap<u32, VerseMarks> = Default::default();
        for &v in verses {
            if self.notes.iter().any(|n| n.bookmark && n.in_verses(book, chapter, &[v])) {
                out.entry(v).or_default().bookmark = true;
            }
            if self.notes.iter().any(|n| n.links.iter().any(|a| a.last_verse_in(book, chapter, &[v]).is_some())) {
                out.entry(v).or_default().linked = true;
            }
        }
        let mut marked: Vec<&Note> = self.notes.iter().filter(|n| !n.labels.is_empty() && n.touches_chapter(book, chapter)).collect();
        marked.sort_by_key(|n| n.modified);
        for n in marked {
            let Some((s, e)) = n.range() else { continue };
            let b = book_index(book);
            for &v in verses {
                if !(s <= (b, chapter, v) && (b, chapter, v) <= e) {
                    continue;
                }
                let labels: Vec<&Label> = n.labels.iter().filter_map(|l| self.label(l)).collect();
                if labels.is_empty() {
                    continue;
                }
                let m = out.entry(v).or_default();
                for l in labels {
                    let slot = match l.style {
                        Style::Highlight | Style::Other => &mut m.highlight,
                        Style::Marker => &mut m.marker,
                        Style::Underline => &mut m.underline,
                    };
                    *slot = Some(l.colour.clone());
                }
            }
        }
        out
    }
}

/// A file name for a notebook exported as Markdown: `sermon-romans-8.md`.
pub fn markdown_name(notebook: &str) -> String {
    let mut out = String::new();
    for c in notebook.chars().flat_map(char::to_lowercase) {
        if c.is_alphanumeric() {
            out.push(c);
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    let out: String = out.trim_end_matches('-').chars().take(60).collect();
    format!("{}.md", if out.is_empty() { "notebook" } else { out.trim_end_matches('-') })
}

/// A name for an exported copy: `barley-notes-2026-12-04.json` (UTC date).
pub fn export_name() -> String {
    export_name_at(now())
}

/// [`export_name`] for a time in Unix seconds.
pub fn export_name_at(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    // days since 1970-01-01 to a civil date (Howard Hinnant's algorithm)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("barley-notes-{y:04}-{m:02}-{d:02}.json")
}
