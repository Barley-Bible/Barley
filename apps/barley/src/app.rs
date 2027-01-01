//! The reader: parallel texts, interlinear cards, word study and search.
//!
//! All data comes from `barley-core`. Blitz constraints (blitz-spike/REPORT.md):
//! no inline padding or margin, no CSS ruby (interlinear uses flex cards), and
//! mixed-direction text inside a line is wrapped in Unicode isolates.

mod ask;
mod matter;
mod pictures;
mod tables;
mod updates;
use ask::AskTab;
use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;

use barley_core::bidi::isolate;
use barley_core::passage::gloss_from_links;
use barley_core::search::SearchHit;
use barley_core::{ArticleLookup, Progress, Mode, SearchOptions, SearchScope, Settings, Font, Style, Theme, VerseMarks, Anchor, Cell, Chapter, CiteGroup, Citation, InstalledResource, TextEntry, TextGroup, TextHit, TextKind, SearchTerm, KeyInfo, Note, Notes, Library, Offer, OfferState, PersonalFile, PersonalState, Place, Problem, Query, Row, SearchResults, Source, SourceKind, Store, VerseText, Word, WordKey, WordStudy, parse_place};
use dioxus_native::prelude::*;

use crate::style::CSS;

/// How the app opens. Also used by tests and the screenshot tool.
#[derive(Clone, PartialEq, Default, Debug)]
pub struct Start {
    pub place: Option<String>,
    pub search: Option<String>,
    /// A word to open in the study panel: (resource abbreviation, token id).
    pub word: Option<(String, String)>,
    pub interlinear: bool,
    /// Resource abbreviations whose columns start hidden.
    pub hide: Vec<String>,
    /// Run the scrolling test with the app scrolling itself, and print the
    /// results (development: `barley --scroll-test`).
    pub scroll_test: bool,
    /// Pop the first work pane out into a window of its own once started
    /// (development: `barley --pop-out`).
    pub pop_out: bool,
}

#[derive(Props, Clone, PartialEq)]
pub struct AppProps {
    pub library_dir: PathBuf,
    #[props(default)]
    pub start: Start,
}

type Shared<T> = Option<Result<Rc<T>, String>>;

/// All UI state. Every field is a copyable handle, so event handlers can
/// capture the whole thing.
#[derive(Clone, Copy, PartialEq)]
struct Ui {
    /// The work pane this is the state of (D35), or None for the main
    /// reading area. A pane has its own book, contents, search and notes
    /// state; the library, notes, place and settings are shared.
    pane_at: CopyValue<Option<usize>>,
    /// The reading of a Bible in a work pane with a place of its own (D35):
    /// its place, chapters, scroll marks and picked verses are its own.
    own: bool,
    /// Those readers, one for each work pane by position (made at the
    /// start, in the main window, so closing a popped-out window keeps them).
    readers: CopyValue<Vec<Ui>>,
    /// The work pane whose reader has verses picked (None: the main
    /// reading's); the pick bar acts on them.
    pick_from: Signal<Option<usize>>,
    /// The work pane the chooser is choosing a place for (None: the main reading).
    choose_for: Signal<Option<usize>>,
    /// The main reading area's state and each pane's, to act where a tab is.
    reg: CopyValue<UiReg>,
    /// Work panes: their tabs, the one shown and their size.
    work: Signal<Vec<barley_core::reading::Pane>>,
    /// A pane's size while its divider is dragged (kept when the drag ends).
    work_drag: Signal<Option<(usize, u32)>>,
    /// Each work pane's box, and the marks of a Bible shown in one.
    work_el: CopyValue<Vec<Option<Rc<MountedData>>>>,
    work_refs: CopyValue<Vec<PaneRefs>>,
    /// The smaller side of the window (phones have room for one pane).
    small_side: Signal<f64>,
    lib: CopyValue<Rc<Library>>,
    place: Signal<Place>,
    /// The current chapter: the one at the top of the reader.
    chapter: Signal<Result<Rc<Chapter>, String>>,
    /// The chapters in the reader, in order (the current one and those
    /// around it, loaded as the reader nears either end).
    window: Signal<Vec<Rc<Chapter>>>,
    /// The chapter last jumped to, whose verses have plain ids (`#v3`).
    home: CopyValue<u64>,
    /// Loading a chapter into the window, or waiting for scrolling to pause
    /// before doing so.
    filling: CopyValue<bool>,
    fill_waiting: CopyValue<bool>,
    /// Counts scrolls to a verse: a newer one ends an older one still waiting.
    scroll_gen: CopyValue<u32>,
    /// Jumping somewhere from another screen (a part found by its number
    /// from Search): back in the reader, it isn't to return to its verse.
    jumped: CopyValue<bool>,
    /// Diagnostics (Settings): what moved lately, and the line showing it.
    diag: CopyValue<Diag>,
    diag_line: Signal<Option<String>>,
    /// The verse of the current chapter at the top of the reader, as last
    /// scrolled: where it returns to after another screen or a change of
    /// layout (columns, paragraphs, text size).
    top_verse: CopyValue<Option<u32>>,
    last_scroll: CopyValue<Option<std::time::Instant>>,
    selected: Signal<Option<WordKey>>,
    /// The selected word's phrase: it and the neighbours rendering the same
    /// original word(s) ("My anointed one"), all shown as selected.
    sel_phrase: CopyValue<Vec<WordKey>>,
    study: Signal<Shared<WordStudy>>,
    /// Per resource: whether its tab is shown (only open tabs are).
    visible: Signal<Vec<bool>>,
    /// Ids of the resources open as tabs, in their order (at most
    /// `barley_core::reading::MAX_TABS`); shown ones are side by side.
    tabs: Signal<Vec<String>>,
    /// The tab last tapped on, which the reference follows.
    active_tab: Signal<Option<String>>,
    /// A commentary or dictionary tab shown in place of the Bibles (by id).
    book_view: Signal<Option<String>>,
    /// Each dictionary tab's entry, and what is typed in its word box.
    dict_pos: Signal<std::collections::HashMap<String, barley_core::DictHit>>,
    dict_query: Signal<String>,
    /// Each dictionary's entries in order (loaded when first stepped through).
    dict_lists: CopyValue<std::collections::HashMap<usize, Rc<Vec<barley_core::DictHit>>>>,
    /// The dictionary tab's word box (tapping the headword focuses it).
    dict_box: CopyValue<Option<Rc<MountedData>>>,
    /// The section last read in each book (by id), kept between starts.
    book_pos: Signal<std::collections::HashMap<String, String>>,
    /// The book tab shows its contents instead of a section.
    book_toc: Signal<bool>,
    /// The study assistant (D36): its question and answer, shared by the
    /// panes it is shown in; and a counter that redraws its settings while
    /// a model downloads.
    ask: Signal<ask::AskUi>,
    ask_tick: Signal<u32>,
    /// Redraws Settings › Updates while one is looked for or installed.
    update_tick: Signal<u32>,
    /// Something to say beside the update buttons.
    update_msg: Signal<Option<String>>,
    /// An automatic check found an update: said until answered.
    update_bar: Signal<bool>,
    /// Settings was opened with an update waiting: Updates comes first.
    updates_first: Signal<bool>,
    /// The note opened under its paragraph: (run, note) in the section.
    open_note: Signal<Option<(usize, usize)>>,
    /// Words found in a book, marked in its section, with a bar to step
    /// through them.
    book_find: Signal<Option<BookFind>>,
    /// A book opened from "Cited elsewhere": (book, section, first run of
    /// the paragraph citing the passage), which stands out.
    book_cite: Signal<Option<(usize, String, usize)>>,
    /// A search in one book (above its contents), and the words typed for it.
    book_search: Signal<Option<BookSearch>>,
    book_query: Signal<String>,
    /// The book text's top and its lines (by first run), to scroll to a find.
    book_marks: CopyValue<BookMarks>,
    /// The ☰ menu, a tab's menu (by id), the list of books to open (with
    /// its category: "all" or "bibles").
    menu_open: Signal<bool>,
    /// Reading with no header or tabs (and on Android no system bars).
    fullscreen: Signal<bool>,
    tab_menu: Signal<Option<String>>,
    tab_menu_top: Signal<f64>,
    adding: Signal<Option<&'static str>>,
    /// The work pane the open list (`adding`) is for (none: the main tabs),
    /// and the one a note opened next from its notebook goes to.
    add_to: Signal<Option<usize>>,
    note_to: Signal<Option<usize>>,
    /// A tab being held (for its menu), and whether holding opened it (the
    /// tap that ends the hold then does nothing more).
    press: CopyValue<Option<(String, std::time::Instant)>>,
    long_fired: CopyValue<bool>,
    interlinear: Signal<bool>,
    search_text: Signal<String>,
    results: Signal<Shared<SearchResults>>,
    message: Signal<Option<String>>,
    /// The picture shown full screen (SPEC.md §15).
    picture: Signal<Option<pictures::Viewing>>,
    /// A Bible's introduction or front or back matter, shown over the
    /// reading (SPEC.md §4.2).
    matter: Signal<Option<matter::Shown>>,
    /// The reading pane's scroll box, window top and verse anchors.
    main_pane: CopyValue<PaneRefs>,
    /// The chooser's cell for where the reader is, and which grid it is in
    /// (scrolled into view when that grid is shown).
    chooser_on: CopyValue<Option<(ChooserGrid, Rc<MountedData>)>>,
    /// The area under the header (the reading, panes and panel), and a
    /// book or note beside the Bibles: measured when a divider is dragged.
    body_el: CopyValue<Option<Rc<MountedData>>>,
    /// The row holding the Bibles and a book beside them (the side divider's sizes are shares of it).
    row_el: CopyValue<Option<Rc<MountedData>>>,
    side_el: CopyValue<Option<Rc<MountedData>>>,
    /// The divider being dragged, and the edges it is measured from
    /// (left, top, width, height of the area; the far edge of what it sizes).
    drag: Signal<Option<Drag>>,
    drag_rect: CopyValue<Option<DragRect>>,
    /// The word whose footnotes and cross-references are open under its verse.
    pop: Signal<Option<WordKey>>,
    /// Reading aloud, if it is.
    speaking: Signal<Option<Speaking>>,
    /// Where reading aloud was stopped, for Play from a car or a headset.
    stopped_at: CopyValue<Option<Place>>,
    /// Whether the window is a phone held upright (narrow and taller than
    /// wide): then two or more Bibles are shown as panes, one above the other.
    portrait: Signal<bool>,
    /// The window is wide enough for a book or note beside the Bibles.
    wide: Signal<bool>,
    /// How many columns the window has room for, each at least
    /// [`COLUMN_WIDTH`] wide: a book goes beside the Bibles only if it and
    /// the work panes in the window all fit.
    columns: Signal<usize>,
    /// The pane beside the Bibles, and its own count of scrolls (so a book
    /// turning a page doesn't cancel the Bibles' scrolling).
    side_pane: CopyValue<Option<Rc<MountedData>>>,
    side_gen: CopyValue<u32>,
    /// Whether the reader is showing split panes now (set as it is drawn).
    split_on: CopyValue<bool>,
    /// Each split pane's scroll box, chapter top and verse anchors.
    split_panes: CopyValue<Vec<PaneRefs>>,
    /// Where a touch on the reading pane began, for swiping between chapters.
    swipe_from: CopyValue<Option<(f64, f64)>>,
    library_dir: CopyValue<PathBuf>,
    view: Signal<View>,
    problems: Signal<Vec<String>>,
    shelf: Signal<Shelf>,
    /// Verses picked in the current chapter (first, last), by tapping their numbers.
    picked: Signal<Option<(u32, u32)>>,
    /// The user's notes; an error if the file can't be read (it is then
    /// left alone, and nothing is saved).
    notes: Signal<Result<Notes, String>>,
    /// The note being written or changed, shown in the side panel.
    editing: Signal<Option<Edit>>,
    /// The outcome of exporting or importing notes, shown on the Notes screen.
    notes_msg: Signal<Option<Result<String, String>>>,
    /// Whether the labels are shown for the picked verses.
    hl_menu: Signal<bool>,
    /// The Notes screen's label filter: None for all, Some("") for no label.
    notes_filter: Signal<Option<String>>,
    /// The notebook opened on the Notes screen (None: the list of them).
    notebook_open: Signal<Option<String>>,
    /// Naming a notebook: (its id, None for a new one; the name typed).
    notebook_name: Signal<Option<(Option<String>, String)>>,
    /// Deleting the open notebook: asking what to do with what it holds.
    notebook_delete: Signal<bool>,
    /// The record whose notebook is being chosen (a note tab, or an item
    /// on the Notes screen).
    moving: Signal<Option<String>>,
    /// A note being written in its tab.
    note_draft: Signal<Option<NoteDraft>>,
    /// The passage whose notes are shown in the side panel ("Your notes").
    about: Signal<Option<Anchor>>,
    /// The comparison, or the Passage Guide, in the side panel.
    guide: Signal<Option<GuidePanel>>,
    /// The workspace last opened or saved (D35; empty: none), and the
    /// workspaces saved.
    workspace: Signal<String>,
    workspaces: Signal<Vec<barley_core::reading::Workspace>>,
    /// The Workspaces screen: a name being typed (for a new workspace, or
    /// `Some(name)`: renaming that one), the one asked about deleting, and
    /// what went wrong.
    ws_edit: Signal<Option<(Option<String>, String)>>,
    ws_delete: Signal<Option<String>>,
    ws_msg: Signal<Option<String>>,
    /// The words typed to find a note to link a passage to.
    link_filter: Signal<String>,
    /// A passage being typed into a note's Passages line.
    passage_text: Signal<String>,
    /// Whether the notes found by a search are listed (open at first).
    note_hits_open: Signal<bool>,
    /// The Notes screen's search text.
    notes_query: Signal<String>,
    /// The label being edited on the Labels screen.
    label_edit: Signal<Option<LabelEdit>>,
    /// Chapters read and plans followed; an error if the file can't be
    /// read (it is then left alone, and nothing is saved).
    progress: Signal<Result<Progress, String>>,
    /// A question the Plans screen is asking.
    plan_ask: Signal<Option<PlanAsk>>,
    /// The day shown for each plan, when moved away from the next one to read.
    plan_days: Signal<std::collections::HashMap<&'static str, usize>>,
    /// Device sync, once set up or while pairing.
    sync: Signal<Option<Rc<barley_sync::Sync>>>,
    sync_status: Signal<barley_sync::Status>,
    /// A problem starting or using sync.
    sync_msg: Signal<Option<Result<String, String>>>,
    /// The invitation being pasted.
    join_text: Signal<String>,
    /// Asking before this device stops syncing, or before removing one.
    sync_leave: Signal<bool>,
    sync_remove: Signal<Option<String>>,
    /// When the notes or progress changed and haven't been offered to sync.
    sync_dirty: CopyValue<Option<std::time::Instant>>,
    /// Which start of the service the watching loop belongs to.
    sync_gen: CopyValue<u32>,
    /// An own relay being entered: its address and certificate.
    relay_url: Signal<String>,
    relay_cert: Signal<String>,
    relay_own: Signal<bool>,
    /// The outcome of making or restoring a backup.
    backup_msg: Signal<Option<Result<String, String>>>,
    /// The scrolling test (Settings): running, or its results.
    scroll_test: Signal<ScrollTest>,
    /// A backup read and waiting for the user's choices.
    restore: Signal<Option<RestoreState>>,
    /// Text size and theme.
    settings: Signal<Settings>,
    /// A problem reading or saving the settings, shown on the Settings screen.
    settings_msg: Signal<Option<String>>,
    /// Whether the system is in dark mode (Android; false elsewhere).
    system_dark: Signal<bool>,
    /// Places jumped from, oldest first (Back takes the last).
    history: Signal<Vec<Place>>,
    /// Chapters visited, for the Recent list.
    visited: Signal<Vec<Place>>,
    /// Searches made, oldest first.
    searches: Signal<Vec<String>>,
    /// How search words combine, where to search, and whether only the
    /// Bibles shown are searched.
    search_mode: Signal<Mode>,
    search_scope: Signal<SearchScope>,
    search_shown: Signal<bool>,
    /// The book whose chapters the chooser shows; None for the book list.
    choosing: Signal<Option<&'static barley_core::sheaf_refs::Book>>,
    /// The chapter whose verses the chooser shows (with `choosing`).
    choosing_chapter: Signal<Option<u32>>,
    /// A short confirmation ("Copied …").
    notice: Signal<Option<String>>,
    /// Commentary or dictionary entries, shown in the side panel.
    commentary: Signal<Option<Comments>>,
    /// Commentaries and dictionaries holding the words searched for.
    texts: Signal<Vec<TextGroup>>,
    /// Entries of the open groups, as loaded so far: (group, hits).
    text_hits: Signal<std::collections::HashMap<usize, Vec<TextHit>>>,
}

/// The book text's top, and its lines by first run.
type BookMarks = (Option<Rc<MountedData>>, std::collections::HashMap<usize, Rc<MountedData>>);

/// Words found in a book: the section shown, its paragraphs holding them,
/// and the other sections that do.
#[derive(Clone, PartialEq)]
struct BookFind {
    book: usize,
    key: String,
    query: Query,
    /// Every section holding the words, in order (stepping goes on into them).
    keys: Vec<String>,
    /// First runs of the lines holding them, and the one shown.
    lines: Vec<usize>,
    at: usize,
    /// The search typed in the header, to go back to its results; None
    /// for a search in the book itself (its results are above the contents).
    from_search: Option<String>,
}

/// A search in one book: what was asked, the sections found, and those
/// loaded with their snippets so far.
#[derive(Clone, PartialEq)]
struct BookSearch {
    book: usize,
    query: Query,
    group: Option<TextGroup>,
    hits: Vec<TextHit>,
}

/// The panel: the entries found, with the text of the open ones.
#[derive(Clone, PartialEq)]
struct Comments {
    about: String,
    entries: Vec<(TextEntry, Shared<Vec<barley_core::Run>>)>,
    /// Other entries citing the passage, per resource, loaded when opened.
    cited: Vec<(CiteGroup, Option<Vec<Citation>>)>,
}

/// The side panel's comparison of Bibles (`full`: the whole Passage Guide).
#[derive(Clone)]
struct GuidePanel {
    passage: Anchor,
    /// Its chapter and verses.
    place: Place,
    verses: (u32, u32),
    full: bool,
    guide: Result<Rc<barley_core::Guide>, String>,
}

#[derive(Clone, PartialEq)]
struct Edit {
    /// None for a new note.
    id: Option<String>,
    anchor: Anchor,
    text: String,
    labels: Vec<String>,
    /// The text when editing began. Blitz fills a textarea from its
    /// children when it is created (a `value` set before then is lost).
    initial: String,
    confirm_delete: bool,
}

/// A note being written in its tab. Saved a moment after each change, and
/// when done.
#[derive(Clone, PartialEq)]
struct NoteDraft {
    id: String,
    title: String,
    text: String,
    /// The text when writing began (Blitz fills a textarea from its children
    /// once, when it is made).
    initial: String,
    /// Changes so far; a save waits until they stop.
    changes: u64,
    saved: u64,
    confirm_delete: bool,
    /// Bumped when Barley changes the text (a passage inserted), so the
    /// textarea is made again with it.
    rev: u32,
    /// The title Barley gave it (a journal's date): left alone, the note
    /// still counts as empty.
    auto_title: String,
}

/// Tab ids of notes: `note:` and the note's id.
const NOTE_TAB: &str = "note:";
/// The study assistant's tab (D36).
const ASK_TAB: &str = "ask";
const ASK_TITLE: &str = "Study assistant";

fn note_tab_id(note: &str) -> String {
    format!("{NOTE_TAB}{note}")
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum View {
    Reader,
    Library,
    Notes,
    Settings,
    /// Choosing a book and chapter.
    Choose,
    /// Managing labels.
    Labels,
    /// Reading plans and chapters read.
    Plans,
    /// Pairing devices and syncing.
    Sync,
    /// Searching, or going to a typed reference.
    Search,
    /// Workspaces: making, switching, renaming and deleting them.
    Workspaces,
}

/// A change on the Workspaces screen.
enum WsChange {
    Open(String),
    SaveNew(String),
    Save(String),
    Rename(String, String),
    Delete(String),
}

/// A backup being restored: what it holds and what the user chose.
#[derive(Clone)]
struct RestoreState {
    contents: Rc<barley_core::backup::Contents>,
    settings_and_place: bool,
    repositories: bool,
    /// Lines of the keys ticked to trust.
    keys: Vec<String>,
}

/// A question the Plans screen is asking about a plan.
#[derive(Clone, PartialEq)]
enum PlanAsk {
    Stop(&'static str),
    Restart(&'static str),
    /// Starting part way through: the day typed so far.
    From(&'static str, String),
}

/// Reading aloud: where, how fast, and until when.
#[derive(Clone, Copy, PartialEq)]
struct Speaking {
    book: &'static barley_core::sheaf_refs::Book,
    chapter: u32,
    /// The verse being read.
    verse: Option<u32>,
    /// The last verse queued: when it is done, the next chapter follows.
    last: u32,
    rate: f32,
    /// Stop then (the sleep timer), and the minutes it was set for.
    until: Option<(std::time::Instant, u32)>,
    /// Paused (by the Pause button, a headset or the notification): nothing
    /// is spoken, and Play goes on from `verse`.
    paused: bool,
    /// At the end, read the passage (or the chapter) again instead of going
    /// on.
    repeat: bool,
    /// Picked verses being read, rather than the chapter from a verse on.
    passage: Option<(u32, u32)>,
    /// The Bible read (an index into the library's entries).
    col: usize,
    /// Which reading this is: each start has a new one, and the one
    /// following an older start stops.
    run: u64,
}

static LISTEN_RUN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

const RATES: &[f32] = &[0.75, 1.0, 1.25, 1.5, 2.0];

/// A label being made or changed on the Labels screen.
#[derive(Clone, PartialEq)]
struct LabelEdit {
    /// None for a new label.
    id: Option<String>,
    name: String,
    colour: String,
    style: Style,
    confirm_delete: bool,
}

/// State of the Library screen.
#[derive(Default, Clone)]
struct Shelf {
    installed: Vec<InstalledResource>,
    trusted: Vec<String>,
    trust_error: Option<String>,
    trust_path: String,
    inbox: String,
    inbox_bytes: u64,
    sources: Vec<(PathBuf, Result<Source, String>)>,
    /// Folders or files the user asked to look in.
    extra: Vec<PathBuf>,
    path_text: String,
    /// Resource being installed.
    busy: Option<String>,
    confirm_remove: Option<String>,
    note: Option<Result<String, String>>,
    /// How the last install went, shown under that resource (the page may be
    /// scrolled far from the top).
    offer_note: Option<(String, Result<String, String>)>,
    /// Kind of resource shown in the lists ("all", "bible", "book", ...).
    kind: &'static str,
    /// Remote repositories: address and what its last catalogue offers.
    remotes: Vec<(String, Option<Result<Source, String>>)>,
    remote_text: String,
    use_tor: bool,
    /// Where Tor was found, or why it can't be used.
    tor_status: String,
    /// A network operation in progress, described for the user.
    net_busy: Option<String>,
    /// Unsigned `.sheaf` files the user chose or received.
    personal: Vec<(PathBuf, Result<PersonalFile, String>)>,
    /// The one whose warning is shown.
    confirm_personal: Option<PathBuf>,
    /// Publisher keys in `.pub` files the user chose or received.
    key_files: Vec<(PathBuf, Result<KeyInfo, String>)>,
    /// Keys trusted directly, which can be removed.
    keys: Vec<KeyInfo>,
    key_text: String,
    /// A key typed or pasted, waiting for the user to compare its fingerprint.
    pending_key: Option<KeyInfo>,
    /// Fingerprint of the key being removed.
    confirm_key: Option<String>,
}

/// Enter, however the platform reports it. winit on Android maps the Enter
/// key through the device key map and delivers it as the character "\n".
fn is_enter(k: &Key) -> bool {
    match k {
        Key::Named(NamedKey::Enter) => true,
        Key::Character(c) => c == "\n" || c == "\r",
        _ => false,
    }
}

/// How long a notice stays.
const NOTICE_MS: u64 = 5000;

/// Sleep without an async runtime: a thread wakes the task. Used to wait
/// for layout, which Blitz runs between polls of the app.
/// Run blocking work (a file dialog) off the UI thread, then `then` on it.
#[cfg(not(target_os = "android"))]
fn off_thread<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static, then: impl FnOnce(T) + 'static) {
    let slot: std::sync::Arc<std::sync::Mutex<Option<T>>> = Default::default();
    let s2 = slot.clone();
    std::thread::spawn(move || *s2.lock().unwrap() = Some(work()));
    spawn(async move {
        let r = loop {
            sleep_ms(100).await;
            if let Some(r) = slot.lock().unwrap().take() {
                break r;
            }
        };
        then(r);
    });
}

/// "Imported 2 new notes, 1 newer version of a note. 1 note deleted on the other
/// device was removed."
fn merged_label(m: barley_core::Merged) -> String {
    let n = |k: usize, one: &str, many: &str| format!("{k} {}", if k == 1 { one } else { many });
    if !m.changed() {
        return "Nothing to import: your notes already have everything in that file.".into();
    }
    let mut got = vec![];
    if m.added > 0 {
        got.push(n(m.added, "new note or bookmark", "new notes or bookmarks"));
    }
    if m.updated > 0 {
        got.push(n(m.updated, "newer version of a note", "newer versions of notes"));
    }
    if m.labels > 0 {
        got.push(n(m.labels, "label change", "label changes"));
    }
    let mut s = if got.is_empty() { String::new() } else { format!("Imported {}.", got.join(", ")) };
    if m.removed > 0 {
        if !s.is_empty() {
            s.push(' ');
        }
        s += &format!("{} deleted on the other device {} removed here too.", n(m.removed, "note", "notes"), if m.removed == 1 { "was" } else { "were" });
    }
    if m.conflicts > 0 {
        if !s.is_empty() {
            s.push(' ');
        }
        s += &format!("{} changed in both places: both versions are kept.", n(m.conflicts, "note was", "notes were"));
    }
    s
}

/// What an open tab is: a Bible (index into the library's Bibles), a
/// commentary, a dictionary or a book (indexes into theirs).
#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Bible(usize),
    Commentary(usize),
    Dictionary(usize),
    Book(usize),
    /// One of the user's notes (its tab id is `note:<id>`).
    Note,
    /// The study assistant (its tab id is [`ASK_TAB`]).
    Ask,
}

/// The kind of book a resource id is, in a library.
fn kind_of(lib: &Library, id: &str) -> Option<Kind> {
    if id.starts_with(NOTE_TAB) {
        return Some(Kind::Note);
    }
    if id == ASK_TAB {
        return Some(Kind::Ask);
    }
    lib.entries
        .iter()
        .position(|e| e.id == id)
        .map(Kind::Bible)
        .or_else(|| lib.commentaries.iter().position(|e| e.id == id).map(Kind::Commentary))
        .or_else(|| lib.dictionaries.iter().position(|e| e.id == id).map(Kind::Dictionary))
        .or_else(|| lib.books.iter().position(|e| e.id == id).map(Kind::Book))
}

/// A book's entry (abbreviation, title) whatever its kind; None for a note.
fn book_entry(lib: &Library, k: Kind) -> Option<&barley_core::library::Entry> {
    match k {
        Kind::Bible(i) => lib.entries.get(i),
        Kind::Commentary(i) => lib.commentaries.get(i),
        Kind::Dictionary(i) => lib.dictionaries.get(i),
        Kind::Book(i) => lib.books.get(i),
        Kind::Note | Kind::Ask => None,
    }
}

/// The tabs to open from those saved: Bibles by default (commentaries and
/// dictionaries only when opened), only installed books, at most ten, and
/// the shown Bibles. Hides Bibles that couldn't get a tab.
fn tabs_for(lib: &Library, saved: &[String], visible: &mut [bool], in_panes: &[barley_core::reading::Pane]) -> Vec<String> {
    let elsewhere = |id: &String| in_panes.iter().any(|p| p.tabs.contains(id));
    let bibles: Vec<String> = lib.entries.iter().map(|e| e.id.clone()).collect();
    let mut all: Vec<String> = bibles.iter().cloned().chain(lib.commentaries.iter().chain(&lib.dictionaries).chain(&lib.books).map(|e| e.id.clone())).collect();
    // notes' tabs stay (one whose note is gone isn't shown)
    all.extend(saved.iter().filter(|t| t.starts_with(NOTE_TAB) || *t == ASK_TAB).cloned());
    // a tab in a work pane isn't in the main row too
    let shown: Vec<bool> = all.iter().zip(visible.iter().copied().chain(std::iter::repeat(false))).map(|(id, v)| v && !elsewhere(id)).collect();
    let base: Vec<String> = if saved.is_empty() { bibles.iter().filter(|b| !elsewhere(b)).cloned().collect() } else { saved.iter().filter(|t| !elsewhere(t)).cloned().collect() };
    let tabs = barley_core::reading::open_tabs(&base, &all, &shown);
    for (v, id) in visible.iter_mut().zip(&bibles) {
        *v &= tabs.contains(id);
    }
    tabs
}

/// The work panes saved, with only the tabs still installed (notes' tabs
/// stay), and none left empty.
fn panes_for(lib: &Library, saved: &[barley_core::reading::Pane]) -> Vec<barley_core::reading::Pane> {
    saved
        .iter()
        .map(|p| {
            let tabs: Vec<String> = p.tabs.iter().filter(|t| t.starts_with(NOTE_TAB) || kind_of(lib, t).is_some()).cloned().collect();
            let shown = p.shown.clone().filter(|s| tabs.contains(s)).or_else(|| tabs.first().cloned());
            // (a place whose chapter can't be read: the pane follows the reading)
            let place = p.place.filter(|pl| lib.chapter(pl.book, pl.chapter).is_ok());
            barley_core::reading::Pane { tabs, shown, size: p.size, place, key: new_pane_key(), popped: false }
        })
        .filter(|p| !p.tabs.is_empty())
        .collect()
}

/// The reader for work pane `k` (used while it has a place of its own),
/// at its saved place if it has one.
fn new_reader(ui: Ui, k: usize) -> Ui {
    let saved = ui.work.peek().get(k).and_then(|p| p.place);
    let place = saved.unwrap_or(*ui.place.peek());
    let ch = saved.and_then(|p| ui.lib().chapter(p.book, p.chapter).ok()).map(Rc::new);
    Ui {
        own: true,
        pane_at: CopyValue::new(Some(k)),
        place: Signal::new(place),
        chapter: Signal::new(ch.clone().ok_or_else(String::new)),
        window: Signal::new(ch.into_iter().collect()),
        home: CopyValue::new(ckey(place.book, place.chapter)),
        filling: CopyValue::new(false),
        fill_waiting: CopyValue::new(false),
        scroll_gen: CopyValue::new(0),
        jumped: CopyValue::new(false),
        top_verse: CopyValue::new(saved.and_then(|p| p.verse)),
        last_scroll: CopyValue::new(None),
        main_pane: CopyValue::new(PaneRefs::default()),
        split_on: CopyValue::new(false),
        split_panes: CopyValue::new(vec![]),
        picked: Signal::new(None),
        ..ui
    }
}

/// An id for a work pane, unique in this run.
fn new_pane_key() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// How many work panes a window may have (D35): one on a phone (the
/// window's smaller side under 600, Android's rule), four on a tablet, and
/// on a computer as many as are kept.
/// The narrowest a column of reading may be (a book beside the Bibles, a
/// work pane): below it, the book is shown in place of the Bibles.
const COLUMN_WIDTH: f64 = 320.0;

/// Whether a book fits beside the Bibles and the window's work panes.
fn side_fits(columns: usize, panes: &[barley_core::reading::Pane]) -> bool {
    2 + panes.iter().filter(|p| !p.popped).count() <= columns
}

fn pane_limit(android: bool, small_side: f64) -> usize {
    match (android, small_side < 600.0) {
        (true, true) => 1,
        (true, false) => 4,
        (false, _) => barley_core::reading::MAX_PANES,
    }
}

/// The main reading area's state and each work pane's (see `Ui::pane_at`).
#[derive(Clone, Default)]
struct UiReg {
    main: Option<Ui>,
    panes: Vec<Option<Ui>>,
}

impl PartialEq for UiReg {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Ui {
    /// The open tabs' resources (indexes into the library), in tab order.
    fn order(&self) -> Vec<usize> {
        let lib = self.lib();
        self.tabs.peek().iter().filter_map(|id| lib.entries.iter().position(|e| &e.id == id)).collect()
    }

    fn entry_index(&self, id: &str) -> Option<usize> {
        self.lib().entries.iter().position(|e| e.id == id)
    }

    /// Books and notes sit beside the Bibles (a wide window, and the setting on).
    fn beside_layout(&self) -> bool {
        self.pane_at.peek().is_some() || (*self.wide.peek() && self.settings.peek().beside && side_fits(*self.columns.peek(), &self.work.peek()))
    }

    /// A book or note is shown in place of the Bibles.
    fn book_alone(&self) -> bool {
        self.pane_at.peek().is_none() && self.book_view.peek().is_some() && !self.beside_layout()
    }

    /// The pane a book or note scrolls in, and its count of scrolls.
    fn book_pane(&self) -> (Option<Rc<MountedData>>, CopyValue<u32>) {
        if self.beside_layout() { (self.side_pane.peek().clone(), self.side_gen) } else { (self.main_pane.peek().pane.clone(), self.scroll_gen) }
    }

    /// A book, dictionary or note shown at its top.
    fn scroll_book_top(self) {
        if !self.beside_layout() {
            return self.scroll_to_verse(None);
        }
        let mut count = self.side_gen;
        let mine = count.peek().wrapping_add(1);
        count.set(mine);
        spawn(async move {
            sleep_ms(20).await;
            // (a work pane's state goes with the pane: closed or popped out
            // in the meantime, there is nothing to scroll)
            let Ok(now) = self.side_gen.try_peek().map(|g| *g) else { return };
            if now != mine {
                return;
            }
            let pane = self.side_pane.try_peek().ok().and_then(|p| p.clone());
            if let Some(pane) = pane {
                let _ = pane.scroll(dioxus_native::prelude::dioxus_html::geometry::PixelsVector2D::new(0.0, 0.0), ScrollBehavior::Instant).await;
            }
        });
    }

    /// A tab tapped. A Bible: show or hide it (shown ones are side by
    /// side); a shown one becomes the active tab. Coming from a commentary or
    /// dictionary, the Bibles come back with this one shown. A commentary or
    /// dictionary: shown alone, in place of the Bibles (tapped again, back to
    /// them). The tap that ends a hold does nothing.
    fn tap_tab(mut self, id: &str) {
        let mut fired = self.long_fired;
        if *fired.peek() {
            fired.set(false);
            return;
        }
        self.results.set(None);
        match kind_of(&self.lib(), id) {
            Some(Kind::Bible(i)) => {
                let from_book = self.book_alone();
                if from_book {
                    self.book_view.set(None);
                }
                let now = {
                    let mut v = self.visible.write();
                    let Some(x) = v.get_mut(i) else { return };
                    *x = from_book || !*x;
                    *x
                };
                if now {
                    self.active_tab.set(Some(id.to_string()));
                } else if self.active_tab.peek().as_deref() == Some(id) {
                    self.active_tab.set(None);
                }
                self.keep_place();
            }
            Some(_) => {
                if self.book_view.peek().as_deref() == Some(id) {
                    self.book_view.set(None);
                    self.active_tab.set(None);
                    self.keep_place();
                } else {
                    self.show_book(id);
                }
            }
            None => {}
        }
    }

    /// A dictionary's entries in order (loaded once).
    fn dict_list(self, di: usize) -> Rc<Vec<barley_core::DictHit>> {
        if let Some(l) = self.dict_lists.peek().get(&di) {
            return l.clone();
        }
        let l = Rc::new(self.lib().dictionary_entries(di).unwrap_or_default());
        let mut lists = self.dict_lists;
        lists.write().insert(di, l.clone());
        l
    }

    /// The entry a dictionary tab shows: the one chosen last, else its first.
    fn dict_current(self, di: usize) -> Option<barley_core::DictHit> {
        let id = self.lib().dictionaries.get(di)?.id.clone();
        self.dict_pos.read().get(&id).cloned().or_else(|| self.dict_list(di).first().cloned())
    }

    fn dict_set(mut self, di: usize, h: barley_core::DictHit) {
        let Some(id) = self.lib().dictionaries.get(di).map(|e| e.id.clone()) else { return };
        self.dict_pos.write().insert(id, h);
        self.dict_query.set(String::new());
        self.scroll_book_top();
    }

    /// The previous (-1) or next (1) entry of a dictionary.
    fn dict_step(self, di: usize, by: i64) {
        let list = self.dict_list(di);
        let at = self.dict_current(di).and_then(|c| list.iter().position(|h| *h == c)).unwrap_or(0) as i64;
        let to = (at + by).clamp(0, list.len().saturating_sub(1) as i64) as usize;
        if let Some(h) = list.get(to) {
            self.dict_set(di, h.clone());
        }
    }

    fn dict_focus(self) {
        if let Some(b) = self.dict_box.peek().clone() {
            spawn(async move {
                let _ = b.set_focus(true).await;
            });
        }
    }

    /// The section a book tab shows: the one read last, else the first with
    /// text past a title page (the first section).
    fn book_current(self, bi: usize) -> Option<barley_core::BookSection> {
        let lib = self.lib();
        let id = lib.books.get(bi)?.id.clone();
        let key = self.book_pos.read().get(&id).cloned();
        key.and_then(|k| lib.book_section(bi, &k).ok().flatten()).or_else(|| lib.book_contents(bi).ok()?.into_iter().next())
    }

    /// Show a section of a book, at its top.
    fn book_set(mut self, bi: usize, key: &str) {
        let Some(id) = self.lib().books.get(bi).map(|e| e.id.clone()) else { return };
        self.book_pos.write().insert(id, key.to_string());
        self.book_toc.set(false);
        self.open_note.set(None);
        self.book_cite.set(None);
        self.scroll_book_top();
    }

    /// The section before (-1) or after (1) the one shown.
    fn book_step(self, bi: usize, by: i64) {
        let Some(cur) = self.book_current(bi) else { return };
        if let Ok(Some(s)) = self.lib().book_step(&cur, by) {
            self.book_set(bi, &s.key);
        }
    }

    /// The lines of a section holding the words (by first run), and the
    /// one where most of them stand together.
    fn found_lines(self, bi: usize, key: &str, q: &Query) -> (Vec<usize>, usize) {
        let lib = self.lib();
        let Ok(Some(s)) = lib.book_section(bi, key) else { return (vec![], 0) };
        let runs = lib.book_text(&s).unwrap_or_default();
        let terms = q.terms();
        let (mut lines, mut best) = (Vec::new(), (0, 0));
        for (at, end) in line_spans(&runs) {
            let text: String = runs[at..end].iter().map(|r| format!("{} ", r.text)).collect();
            let n = barley_core::terms_found(&text, &terms).len();
            if n > 0 {
                if n > best.0 {
                    best = (n, lines.len());
                }
                lines.push(at);
            }
        }
        (lines, best.1)
    }

    /// Open a book at a section found by search, at the paragraph where the
    /// words stand together, with them marked.
    fn open_found(mut self, bi: usize, key: &str, query: Query, keys: Vec<String>, from_search: Option<String>) {
        if !self.show_book_tab(bi) {
            return;
        }
        if let Some(id) = self.lib().books.get(bi).map(|e| e.id.clone())
            && self.ui_for(&id) != self
        {
            self.results.set(None);
            return self.ui_for(&id).open_found(bi, key, query, keys, from_search);
        }
        self.results.set(None);
        let (lines, at) = self.found_lines(bi, key, &query);
        self.book_set(bi, key);
        self.book_find.set(Some(BookFind { book: bi, key: key.to_string(), query, keys, lines, at, from_search }));
        self.scroll_to_find();
    }

    /// Open a book at a section (a devotional's reading for today), from
    /// another screen.
    fn open_section(mut self, bi: usize, key: &str) {
        self.view.set(View::Reader);
        if !self.show_book_tab(bi) {
            return;
        }
        if let Some(id) = self.lib().books.get(bi).map(|e| e.id.clone())
            && self.ui_for(&id) != self
        {
            return self.ui_for(&id).book_set(bi, key);
        }
        self.book_find.set(None);
        self.book_set(bi, key);
    }

    /// Show a book's tab, opening it if need be; false if there's no room.
    fn show_book_tab(mut self, bi: usize) -> bool {
        let Some((id, title)) = self.lib().books.get(bi).map(|e| (e.id.clone(), e.title.clone())) else { return false };
        if let Some(k) = self.tab_home(&id) {
            self.show_in_pane(k, &id);
            return true;
        }
        if self.book_view.peek().as_deref() != Some(id.as_str()) {
            if !self.tabs.peek().contains(&id) && self.tabs.peek().len() >= barley_core::reading::MAX_TABS {
                self.message.set(Some(format!("Close a tab to open {title}: at most {} can be open.", barley_core::reading::MAX_TABS)));
                return false;
            }
            self.open_tab(&id);
        }
        true
    }

    /// Open a book from "Cited elsewhere", at the paragraph citing the
    /// passage (the one holding `run`), which stands out.
    fn open_cited(mut self, bi: usize, key: &str, run: Option<usize>, note: Option<usize>) {
        if !self.show_book_tab(bi) {
            return;
        }
        // on a narrow screen the panel would cover half the book
        if !self.beside_layout() {
            self.commentary.set(None);
        }
        if let Some(id) = self.lib().books.get(bi).map(|e| e.id.clone())
            && self.ui_for(&id) != self
        {
            return self.ui_for(&id).open_cited(bi, key, run, note);
        }
        self.book_find.set(None);
        self.book_set(bi, key);
        let lib = self.lib();
        let line = run.and_then(|run| {
            let s = lib.book_section(bi, key).ok().flatten()?;
            let runs = lib.book_text(&s).ok()?;
            line_spans(&runs).into_iter().find(|(a, e)| (*a..*e).contains(&run)).map(|(a, _)| a)
        });
        if let Some(line) = line {
            self.book_cite.set(Some((bi, key.to_string(), line)));
            self.scroll_to_find();
        }
        // a citation in a footnote: that note is shown open
        if let (Some(run), Some(note)) = (run, note) {
            self.open_note.set(Some((run, note)));
        }
    }

    /// Go from Search to a part of a book found by its number ("WCF 1.6").
    fn go_to_article(mut self, h: &barley_core::ArticleHit) {
        self.search_text.set(String::new());
        self.jumped.set(true);
        self.view.set(View::Reader);
        self.open_cited(h.book, &h.key, Some(h.run), None);
    }

    /// The next (1) or previous (-1) paragraph holding the words found,
    /// going on into the next or previous section that holds them.
    fn find_step(mut self, by: i64) {
        let Some(mut f) = self.book_find.peek().clone() else { return };
        let to = f.at as i64 + by;
        if to >= 0 && (to as usize) < f.lines.len() {
            f.at = to as usize;
        } else {
            let Some(key) = f.keys.iter().position(|k| *k == f.key).and_then(|i| usize::try_from(i as i64 + by.signum()).ok()).and_then(|j| f.keys.get(j)).cloned() else { return };
            f.lines = self.found_lines(f.book, &key, &f.query).0;
            f.at = if by > 0 { 0 } else { f.lines.len().saturating_sub(1) };
            f.key = key;
            self.book_set(f.book, &f.key);
        }
        self.book_find.set(Some(f));
        self.scroll_to_find();
    }

    /// Scroll the book to the paragraph found (once it is laid out).
    fn scroll_to_find(self) {
        let (_, mut count) = self.book_pane();
        let mine = count.peek().wrapping_add(1);
        count.set(mine);
        spawn(async move {
            for attempt in 0..50 {
                sleep_ms(20).await;
                // (a work pane closed or popped out meanwhile: its state is gone)
                if self.book_view.try_peek().is_err() {
                    return;
                }
                let (pane, count) = self.book_pane();
                if *count.peek() != mine || self.book_view.peek().is_none() {
                    return;
                }
                let found = self.book_find.peek().as_ref().and_then(|f| f.lines.get(f.at).copied());
                let Some(line) = found.or_else(|| self.book_cite.peek().as_ref().map(|c| c.2)) else { return };
                let (top, el) = {
                    let m = self.book_marks.peek();
                    (m.0.clone(), m.1.get(&line).cloned())
                };
                // the last try settles for the top
                if scroll_pane_to(pane, top, el.map(|e| (e, 0.0)), attempt < 49).await {
                    return;
                }
            }
        });
    }

    /// Search the book shown for the words typed above its contents.
    fn search_book(mut self, bi: usize) {
        let text = self.book_query.peek().clone();
        let Some(query) = Query::parse_as(&text, *self.search_mode.peek()) else {
            self.book_search.set(None);
            return;
        };
        if query.verse_query().is_none_or(|v| !v.looks_for_something()) {
            self.message.set(Some("Search in a book needs a word to look for.".into()));
            return;
        }
        let lib = self.lib();
        let group = match lib.search_book(bi, &query) {
            Ok(g) => g,
            Err(e) => return self.fail(format!("The book could not be searched: {e}")),
        };
        let hits = match &group {
            Some(g) => lib.text_hits(g, &query, 0, 25).unwrap_or_default(),
            None => vec![],
        };
        self.book_search.set(Some(BookSearch { book: bi, query, group, hits }));
    }

    /// More sections found in the book.
    fn more_book_hits(mut self) {
        let Some(mut b) = self.book_search.peek().clone() else { return };
        let Some(g) = &b.group else { return };
        match self.lib().text_hits(g, &b.query, b.hits.len(), 25) {
            Ok(h) => b.hits.extend(h),
            Err(e) => return self.fail(e.to_string()),
        }
        self.book_search.set(Some(b));
    }

    /// A Bible passage linked from a commentary or dictionary: the Bibles
    /// come back, there.
    fn go_to_bible(mut self, p: Place) {
        // beside the Bibles, the book stays
        if self.book_alone() {
            self.book_view.set(None);
        }
        self.go(p);
    }

    /// Show a commentary or dictionary tab, at its top.
    fn show_book(mut self, id: &str) {
        let bi = self.lib().books.iter().position(|e| e.id == id);
        let typed = self.book_search.peek().as_ref().filter(|b| Some(b.book) == bi).map(|b| b.query.label()).unwrap_or_default();
        self.book_query.set(typed);
        self.book_view.set(Some(id.to_string()));
        self.active_tab.set(Some(id.to_string()));
        self.dict_query.set(String::new());
        self.book_toc.set(false);
        self.open_note.set(None);
        self.book_cite.set(None);
        self.scroll_book_top();
    }

    /// The main reading area's state (from a pane's, or itself).
    fn main_ui(self) -> Ui {
        self.reg.peek().main.unwrap_or(self)
    }

    /// The work pane a tab is in (None: the main row).
    fn tab_home(self, id: &str) -> Option<usize> {
        self.work.peek().iter().position(|p| p.tabs.iter().any(|t| t == id))
    }

    /// The state that shows a tab: its pane's, or the main area's.
    fn ui_for(self, id: &str) -> Ui {
        match self.tab_home(id) {
            Some(k) => self.reg.peek().panes.get(k).copied().flatten().unwrap_or(self),
            None => self.main_ui(),
        }
    }

    /// How many work panes this window may have.
    fn max_panes(self) -> usize {
        pane_limit(cfg!(target_os = "android"), *self.small_side.peek())
    }

    /// Show a tab in the work pane holding it.
    fn show_in_pane(self, k: usize, id: &str) {
        let mut work = self.work;
        if let Some(p) = work.write().get_mut(k) {
            p.shown = Some(id.to_string());
        }
        if let Some(pui) = self.reg.peek().panes.get(k).copied().flatten()
            && !matches!(kind_of(&self.lib(), id), Some(Kind::Bible(_)) | None)
            && pui.book_view.peek().as_deref() != Some(id)
        {
            pui.show_book(id);
        }
        self.keep_place();
    }

    /// A tab in a work pane tapped (not the tap ending a hold).
    fn tap_pane_tab(self, k: usize, id: &str) {
        let mut fired = self.long_fired;
        if *fired.peek() {
            fired.set(false);
            return;
        }
        self.show_in_pane(k, id);
    }

    /// Move a tab to a work pane (`None`: a new one), from the main row or
    /// another pane; there it is shown.
    fn move_to_pane(self, id: &str, to: Option<usize>) {
        let main = self.main_ui();
        let mut menu = main.tab_menu;
        menu.set(None);
        let from = self.tab_home(id);
        if from.is_some() && from == to {
            return;
        }
        if to.is_none() && self.work.peek().len() >= self.max_panes() {
            return;
        }
        match from {
            None => main.take_from_main(id),
            Some(j) => self.take_from_pane(j, id),
        }
        let mut work = self.work;
        let k = {
            let mut w = work.write();
            let k = match to {
                Some(k) if k < w.len() => k,
                _ => {
                    w.push(barley_core::reading::Pane { key: new_pane_key(), ..Default::default() });
                    w.len() - 1
                }
            };
            w[k].tabs.push(id.to_string());
            w[k].shown = Some(id.to_string());
            k
        };
        self.drop_empty_panes();
        // (a pane emptied before it moved the others down one)
        let k = self.tab_home(id).unwrap_or(k);
        self.show_in_pane(k, id);
    }

    /// Move a tab from a work pane back to the main row (shown there).
    fn move_to_main(self, id: &str) {
        let main = self.main_ui();
        let mut menu = main.tab_menu;
        menu.set(None);
        let Some(j) = self.tab_home(id) else { return };
        if main.tabs.peek().len() >= barley_core::reading::MAX_TABS {
            let mut m = main.message;
            m.set(Some(format!("Close a tab in the main row first: at most {} can be open there.", barley_core::reading::MAX_TABS)));
            return;
        }
        self.take_from_pane(j, id);
        self.drop_empty_panes();
        main.open_tab(id);
    }

    /// Take a tab out of the main row (to move it elsewhere).
    fn take_from_main(mut self, id: &str) {
        self.tabs.write().retain(|t| t != id);
        if self.book_view.peek().as_deref() == Some(id) {
            self.book_view.set(None);
        }
        if let Some(i) = self.entry_index(id)
            && let Some(x) = self.visible.write().get_mut(i)
        {
            *x = false;
        }
        if self.active_tab.peek().as_deref() == Some(id) {
            self.active_tab.set(None);
        }
    }

    /// Take a tab out of a work pane; the pane shows its next one.
    fn take_from_pane(self, k: usize, id: &str) {
        let mut work = self.work;
        if let Some(p) = work.write().get_mut(k) {
            let at = p.tabs.iter().position(|t| t == id).unwrap_or(0);
            p.tabs.retain(|t| t != id);
            if p.shown.as_deref() == Some(id) {
                p.shown = p.tabs.get(at.min(p.tabs.len().saturating_sub(1))).cloned();
            }
        }
        if let Some(pui) = self.reg.peek().panes.get(k).copied().flatten()
            && pui.book_view.peek().as_deref() == Some(id)
        {
            let mut bv = pui.book_view;
            bv.set(None);
        }
    }

    /// Close a tab in a work pane.
    fn close_pane_tab(self, k: usize, id: &str) {
        let main = self.main_ui();
        let mut menu = main.tab_menu;
        menu.set(None);
        if main.note_draft.peek().as_ref().is_some_and(|d| note_tab_id(&d.id) == id) {
            main.finish_note();
        }
        self.take_from_pane(k, id);
        self.drop_empty_panes();
        self.keep_place();
    }

    /// Close a work pane: its tabs go back to the main row (not shown),
    /// while there is room.
    fn close_pane(self, k: usize) {
        let main = self.main_ui();
        let Some(p) = self.work.peek().get(k).cloned() else { return };
        if main.note_draft.peek().as_ref().is_some_and(|d| p.tabs.contains(&note_tab_id(&d.id))) {
            main.finish_note();
        }
        let mut tabs = main.tabs;
        for t in p.tabs {
            if tabs.peek().len() < barley_core::reading::MAX_TABS && !tabs.peek().contains(&t) {
                tabs.write().push(t);
            }
        }
        let mut work = self.work;
        work.write().remove(k);
        self.forget_pane(k);
        self.keep_place();
    }

    /// Show a work pane in a window of its own (computers: to put it on
    /// another screen). Closing that window brings it back.
    fn pop_out(self, k: usize) {
        let main = self.main_ui();
        let Some(p) = self.work.peek().get(k).cloned() else { return };
        let lib = self.lib();
        let title = p.shown.as_deref().and_then(|id| kind_of(&lib, id).and_then(|kd| book_entry(&lib, kd)).map(|e| e.title.clone())).unwrap_or_else(|| "Pane".into());
        let vdom = VirtualDom::new_with_props(PoppedPane, PoppedPaneProps { ui: main, pane: p.key });
        let attrs = crate::platform_window(dioxus_native::WindowAttributes::default().with_title(format!("{title} · Barley")).with_surface_size(dioxus_native::LogicalSize::new(560.0, 820.0)));
        if crate::open_window(vdom, attrs) {
            let mut work = self.work;
            if let Some(p) = work.write().get_mut(k) {
                p.popped = true;
            }
            self.keep_place();
        }
    }

    /// A popped-out pane back into the main window (its window closes).
    fn dock_pane(self, k: usize) {
        let mut work = self.work;
        if let Some(p) = work.write().get_mut(k) {
            p.popped = false;
        }
        self.keep_place();
    }

    /// Drop work panes left with no tabs.
    fn drop_empty_panes(self) {
        loop {
            // (a statement of its own: a `while let` would hold the read
            // borrow through the body, and the write below would panic)
            let empty = self.work.peek().iter().position(|p| p.tabs.is_empty());
            let Some(k) = empty else { break };
            let mut work = self.work;
            work.write().remove(k);
            self.forget_pane(k);
        }
    }

    /// A pane was removed: the ones after it move down one.
    fn forget_pane(self, k: usize) {
        // its reader goes to the end, emptied; the ones after move down one
        let mut readers = self.readers;
        if k < readers.peek().len() {
            let r = readers.write().remove(k);
            r.clear_marks();
            let mut w = r.window;
            w.set(vec![]);
            readers.write().push(r);
            let all: Vec<Ui> = readers.peek().clone();
            for (i, r) in all.into_iter().enumerate() {
                let mut at = r.pane_at;
                at.set(Some(i));
            }
            let mut from = self.pick_from;
            let was = *from.peek();
            match was {
                Some(j) if j == k => from.set(None),
                Some(j) if j > k => from.set(Some(j - 1)),
                _ => {}
            }
        }
        let (mut refs, mut els, mut reg) = (self.work_refs, self.work_el, self.reg);
        if k < refs.peek().len() {
            refs.write().remove(k);
        }
        if k < els.peek().len() {
            els.write().remove(k);
        }
        if k < reg.peek().panes.len() {
            reg.write().panes.remove(k);
        }
    }

    /// A tab pressed: held half a second, its menu opens.
    fn tab_press(self, id: &str) {
        let started = std::time::Instant::now();
        let mut press = self.press;
        press.set(Some((id.to_string(), started)));
        let id = id.to_string();
        spawn(async move {
            sleep_ms(500).await;
            if self.press.peek().as_ref().is_some_and(|(p, t)| *p == id && *t == started) {
                let mut press = self.press;
                press.set(None);
                let mut fired = self.long_fired;
                fired.set(true);
                self.open_tab_menu(&id);
            }
        });
    }

    fn tab_release(self) {
        let mut press = self.press;
        press.set(None);
    }

    fn open_tab_menu(mut self, id: &str) {
        self.menu_open.set(false);
        self.adding.set(None);
        self.tab_menu.set(Some(id.to_string()));
    }

    fn close_tab(mut self, id: &str) {
        if self.note_draft.peek().as_ref().is_some_and(|d| note_tab_id(&d.id) == id) {
            self.finish_note();
        }
        self.tabs.write().retain(|t| t != id);
        if self.book_view.peek().as_deref() == Some(id) {
            self.book_view.set(None);
        }
        if let Some(i) = self.entry_index(id)
            && let Some(x) = self.visible.write().get_mut(i)
        {
            *x = false;
        }
        if self.active_tab.peek().as_deref() == Some(id) {
            self.active_tab.set(None);
        }
        self.tab_menu.set(None);
        self.keep_place();
    }

    /// Move a tab one place left (-1) or right (1).
    fn move_tab(mut self, id: &str, by: i64) {
        {
            let mut t = self.tabs.write();
            if let Some(i) = t.iter().position(|x| x == id) {
                let j = i as i64 + by;
                if j >= 0 && (j as usize) < t.len() {
                    t.swap(i, j as usize);
                }
            }
        }
        self.keep_place();
    }

    /// Open a book as a tab, shown and active (a commentary or dictionary
    /// in place of the Bibles).
    fn open_tab(mut self, id: &str) {
        if let Some(k) = self.tab_home(id) {
            return self.show_in_pane(k, id);
        }
        if self.pane_at.peek().is_some() {
            return self.main_ui().open_tab(id);
        }
        if self.tabs.peek().len() >= barley_core::reading::MAX_TABS {
            return;
        }
        if !self.tabs.peek().iter().any(|t| t == id) {
            self.tabs.write().push(id.to_string());
        }
        self.adding.set(None);
        self.results.set(None);
        match kind_of(&self.lib(), id) {
            Some(Kind::Bible(i)) => {
                if let Some(x) = self.visible.write().get_mut(i) {
                    *x = true;
                }
                if self.book_alone() {
                    self.book_view.set(None);
                }
                self.active_tab.set(Some(id.to_string()));
                self.keep_place();
            }
            Some(_) => self.show_book(id),
            None => {}
        }
    }

    /// Close the menus and lists over the reader; true if one was open.
    fn close_overlays(mut self) -> bool {
        let open = *self.menu_open.peek() || self.tab_menu.peek().is_some() || self.adding.peek().is_some() || self.picture.peek().is_some() || self.matter.peek().is_some();
        // the picture first: it may have been opened over the page
        let picture = self.picture.peek().is_some();
        if picture {
            self.picture.set(None);
            return true;
        }
        self.matter.set(None);
        self.menu_open.set(false);
        self.tab_menu.set(None);
        self.adding.set(None);
        open
    }

    /// A screen chosen in the ☰ menu (chosen again: back to reading).
    fn menu_go(mut self, to: View) {
        self.menu_open.set(false);
        if *self.view.peek() == to {
            self.view.set(View::Reader);
        } else if to == View::Library {
            self.open_library();
        } else {
            if to == View::Settings {
                updates::settings_opened(self);
            }
            if to == View::Plans {
                self.plan_ask.set(None);
            }
            if to == View::Workspaces {
                self.ws_edit.set(None);
                self.ws_delete.set(None);
                self.ws_msg.set(None);
            }
            self.view.set(to);
        }
    }
}

/// What the diagnostics line counts between updates: scroll events of the
/// reading pane, window size changes and inset changes (each a cause of the
/// text moving when nothing is touched).
#[derive(Default, Clone)]
struct Diag {
    scrolls: u32,
    scroll_range: Option<(f64, f64)>,
    last_scroll: f64,
    resizes: u32,
    size: (f64, f64),
    insets_changes: u32,
    insets: String,
}

impl Ui {
    /// Show or hide the diagnostics line, updated twice a second.
    fn toggle_diag(self) {
        let mut line = self.diag_line;
        if line.peek().is_some() {
            line.set(None);
            return;
        }
        line.set(Some("Diagnostics: waiting…".into()));
        spawn(async move {
            let _ = crate::scrolltest::take_frames();
            let mut d = self.diag;
            let x = d.peek().clone();
            d.set(Diag { size: x.size, insets: x.insets, last_scroll: x.last_scroll, ..Default::default() });
            loop {
                sleep_ms(500).await;
                if self.diag_line.peek().is_none() {
                    return;
                }
                let frames = if *self.scroll_test.peek() == ScrollTest::Running { 0 } else { crate::scrolltest::take_frames().len() };
                let x = d.peek().clone();
                let range = x.scroll_range.map(|(a, b)| format!(", between {a:.3} and {b:.3}")).unwrap_or_default();
                let text = format!(
                    "Scroll {:.3} ({} changes in ½ s{range}) · window {:.2}×{:.2} ({} changes) · insets {} ({} changes) · {} frames in ½ s",
                    x.last_scroll, x.scrolls, x.size.0, x.size.1, x.resizes, x.insets, x.insets_changes, frames
                );
                d.set(Diag { size: x.size, insets: x.insets, last_scroll: x.last_scroll, ..Default::default() });
                let mut line = self.diag_line;
                line.set(Some(text));
            }
        });
    }

    fn diag_scroll(self, top: f64) {
        let mut d = self.diag;
        let mut w = d.write();
        w.scrolls += 1;
        w.last_scroll = top;
        w.scroll_range = Some(w.scroll_range.map_or((top, top), |(a, b)| (a.min(top), b.max(top))));
    }
}

/// The scrolling test's state (see crate::scrolltest).
#[derive(Clone, PartialEq)]
enum ScrollTest {
    Idle,
    Running,
    Done(Vec<String>),
}

/// How the window is drawn, for the scrolling test's report.
fn renderer_name() -> String {
    let api = match std::env::var("WGPU_BACKEND").ok().as_deref() {
        Some("gl") => ", OpenGL ES",
        Some("vulkan") => ", Vulkan",
        _ => "",
    };
    let kind = if cfg!(feature = "gpu") { "GPU" } else { "CPU" };
    format!("{kind}{api}, {}", crate::syncdata::device_name())
}

impl Ui {
    /// Run the scrolling test: show the reader, record frames while the user
    /// drags the text, then show what was measured.
    fn start_scroll_test(self) {
        if *self.scroll_test.peek() == ScrollTest::Running {
            return;
        }
        let (mut test, mut view) = (self.scroll_test, self.view);
        test.set(ScrollTest::Running);
        view.set(View::Reader);
        spawn(async move {
            let _ = crate::scrolltest::take_frames();
            #[cfg_attr(not(target_os = "android"), allow(unused_mut))]
            let mut display = crate::scrolltest::Display::default();
            let steps = crate::scrolltest::SECONDS * 4;
            for _ in 0..steps {
                sleep_ms(250).await;
                #[cfg(target_os = "android")]
                if let Ok(info) = crate::picker::call_activity_string("displayInfo") {
                    display.add(&info);
                }
            }
            let frames = crate::scrolltest::take_frames();
            test.set(ScrollTest::Done(crate::scrolltest::summarize(&frames, &display, &renderer_name())));
        });
    }
}

impl Ui {
    /// `barley --scroll-test`: run the scrolling test while the reader scrolls
    /// itself smoothly up and down, then print the results.
    fn auto_scroll_test(self) {
        spawn(async move {
            sleep_ms(1500).await; // the chapter is drawn
            self.start_scroll_test();
            let start = std::time::Instant::now();
            let length = crate::scrolltest::SECONDS as f64;
            while start.elapsed().as_secs_f64() < length - 0.3 {
                sleep_ms(4).await;
                let t = start.elapsed().as_secs_f64();
                let y = 1500.0 * (1.0 - (t * std::f64::consts::TAU / 3.0).cos());
                if let Some(pane) = self.main_pane.peek().pane.clone() {
                    let _ = pane.scroll(dioxus_native::prelude::dioxus_html::geometry::PixelsVector2D::new(0.0, y), ScrollBehavior::Instant).await;
                }
            }
            loop {
                sleep_ms(100).await;
                if let ScrollTest::Done(lines) = &*self.scroll_test.peek() {
                    println!("Scrolling test results");
                    for l in lines {
                        println!("{l}");
                    }
                    break;
                }
            }
        });
    }
}

/// A chapter's place in Bible order, as a number (book, then chapter).
fn ckey(book: &barley_core::sheaf_refs::Book, chapter: u32) -> u64 {
    barley_core::sheaf_refs::book_index(book.osis).map_or(999, |i| i as u64) * 1000 + chapter as u64
}

/// A verse's place in Bible order, as a number.
fn vkey(book: &barley_core::sheaf_refs::Book, chapter: u32, verse: u32) -> u64 {
    ckey(book, chapter) * 1000 + verse as u64
}

/// Chapters further than this many screens from what is shown are dropped
/// from the reader. Far more than `AHEAD`, so that adding a chapter at one
/// end never makes one at the other end needed again (short chapters, such
/// as psalms, once loaded and dropped each other for ever).
const DROP: f64 = 8.0;

/// The most chapters the reader holds at once, however short.
const WINDOW: usize = 40;

/// How many screens of text the reader keeps loaded beyond what is shown,
/// each way. Loading happens while scrolling pauses (a chapter takes a few
/// frames to load and lay out); only a fast fling that comes within a
/// screen of the end loads one while moving.
const AHEAD: f64 = 3.0;

/// One reading pane (the only one, or a split pane): its scroll box and the
/// marks to measure positions in it by.
#[derive(Default, Clone)]
struct PaneRefs {
    pane: Option<Rc<MountedData>>,
    /// A zero-height mark above the first chapter, to measure from.
    top: Option<Rc<MountedData>>,
    /// Each verse's anchor (by `vkey`): its row, or its paragraph and how far
    /// into the paragraph's text it starts (inline text has no box of its own).
    rows: std::collections::HashMap<u64, (Rc<MountedData>, f64)>,
    /// Each chapter's start (by `ckey`).
    chapters: std::collections::HashMap<u64, Rc<MountedData>>,
    /// A mark after the last chapter.
    end: Option<Rc<MountedData>>,
    /// Where those are: measured once, again when the content's height changes.
    measured: Option<Rc<Measured>>,
    /// When Barley last scrolled this pane to follow another: its scroll
    /// events just after are that, not the user's, and move nothing.
    synced_at: Option<std::time::Instant>,
}

/// Positions in a pane, from its top mark: verse anchors and chapter starts
/// (sorted), the end, and the scroll height they were measured at.
#[derive(Default)]
struct Measured {
    height: f64,
    rows: Vec<(f64, u64)>,
    chapters: Vec<(f64, u64)>,
    end: f64,
}

/// A divider that can be dragged: between the reading and the word study
/// or commentary panel, or between the Bibles and a book or note beside them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Drag {
    Panel,
    Side,
    /// The divider before work pane k.
    Work(usize),
}

#[derive(Clone, Copy, Debug)]
struct DragRect {
    left: f64,
    top: f64,
    width: f64,
    height: f64,
    /// The right (or, under the reading, bottom) edge of what the divider sizes.
    far: f64,
    far_y: f64,
}

impl Ui {
    /// Start dragging a divider: measure the area first.
    fn start_drag(self, what: Drag) {
        let (mut d, mut r) = (self.drag, self.drag_rect);
        d.set(Some(what));
        r.set(None);
        // (a book beside the Bibles takes a share of their row; the rest, of the whole width)
        let body = if what == Drag::Side { self.row_el.peek().clone() } else { self.body_el.peek().clone() };
        let side = self.side_el.peek().clone();
        spawn(async move {
            let Some(body) = body else { return };
            let Ok(b) = body.get_client_rect().await else { return };
            let el = match what {
                Drag::Side => side,
                Drag::Work(k) => self.work_el.peek().get(k).cloned().flatten(),
                Drag::Panel => None,
            };
            let (far, far_y) = match el {
                Some(el) => match el.get_client_rect().await {
                    Ok(s) => (s.max_x(), s.max_y()),
                    Err(_) => return,
                },
                None if what == Drag::Panel => (b.max_x(), b.max_y()),
                None => return,
            };
            if b.width() > 0.0 && b.height() > 0.0 && *self.drag.peek() == Some(what) {
                let mut r = self.drag_rect;
                r.set(Some(DragRect { left: b.min_x(), top: b.min_y(), width: b.width(), height: b.height(), far, far_y }));
            }
        });
    }

    /// The pointer moved while dragging: the new size (kept when the drag ends).
    fn drag_to(self, x: f64, y: f64) {
        let (Some(what), Some(r)) = (*self.drag.peek(), *self.drag_rect.peek()) else { return };
        let pct = |v: f64| ((v * 100.0).round().max(0.0) as u32).clamp(*barley_core::PANE_SIZES.start(), *barley_core::PANE_SIZES.end());
        if let Drag::Work(k) = what {
            let size = if *self.wide.peek() { pct((r.far - x) / r.width) } else { pct((r.far_y - y) / r.height) };
            if *self.work_drag.peek() != Some((k, size)) {
                let mut d = self.work_drag;
                d.set(Some((k, size)));
            }
            return;
        }
        let mut s = *self.settings.peek();
        match what {
            Drag::Work(_) => {}
            Drag::Side => s.side_width = pct((r.far - x) / r.width),
            Drag::Panel if *self.wide.peek() => s.panel_width = pct((r.left + r.width - x) / r.width),
            Drag::Panel => s.panel_height = pct((r.top + r.height - y) / r.height),
        }
        if s != *self.settings.peek() {
            let mut st = self.settings;
            st.set(s);
        }
    }

    /// The drag ended: keep the size, and measure the verses again.
    fn end_drag(self) {
        let mut d = self.drag;
        if d.take().is_none() {
            return;
        }
        let mut wd = self.work_drag;
        if let Some((k, size)) = wd.take() {
            let mut work = self.work;
            if let Some(p) = work.write().get_mut(k) {
                p.size = size;
            }
        }
        let s = *self.settings.peek();
        self.set_settings(s);
        self.text_moved();
    }

    /// Back to the usual size (a double click or tap on the divider).
    fn reset_size(self, what: Drag) {
        if let Drag::Work(k) = what {
            let mut work = self.work;
            if let Some(p) = work.write().get_mut(k) {
                p.size = 0;
            }
            return self.text_moved();
        }
        let mut s = *self.settings.peek();
        match what {
            Drag::Work(_) => {}
            Drag::Side => s.side_width = 0,
            Drag::Panel if *self.wide.peek() => s.panel_width = 0,
            Drag::Panel => s.panel_height = 0,
        }
        self.set_settings(s);
        self.text_moved();
    }

    /// The panes changed size: their verses are measured again.
    fn text_moved(self) {
        let mut panes = self.split_panes;
        for p in panes.write().iter_mut() {
            p.measured = None;
        }
        let mut panes = self.work_refs;
        for p in panes.write().iter_mut() {
            p.measured = None;
        }
        self.pane_mut(Slot::Main, |p| p.measured = None);
    }

    /// The word study or commentary panel's size, when one was dragged.
    fn panel_style(self) -> String {
        let s = (self.settings)();
        match ((self.wide)(), s.panel_width, s.panel_height) {
            (true, w, _) if w > 0 => format!("flex: 0 0 {w}%; width: auto; max-width: none; box-sizing: border-box;"),
            (false, _, h) if h > 0 => format!("flex: 0 0 {h}%; max-height: none; box-sizing: border-box;"),
            _ => String::new(),
        }
    }
}

/// A bar between the reading and what is beside or under it, dragged to
/// change their sizes.
fn divider(ui: Ui, what: Drag) -> Element {
    let dragging = *ui.drag.read() == Some(what);
    rsx! {
        div {
            class: if dragging { "divider dragging" } else { "divider" },
            id: match what {
                Drag::Side => "side-divider".to_string(),
                Drag::Panel => "panel-divider".to_string(),
                Drag::Work(k) => format!("work-divider-{k}"),
            },
            title: "Drag to change the size; double-click for the usual size",
            onpointerdown: move |e: Event<PointerData>| {
                e.stop_propagation();
                ui.start_drag(what);
            },
            ondoubleclick: move |_| ui.reset_size(what),
            div { class: "grip" }
        }
    }
}

/// Where a chapter view registers its scroll box and marks: the single
/// reading pane, or one of the split panes.
#[derive(Clone, Copy, PartialEq)]
enum Slot {
    Main,
    Split(usize),
    /// A Bible shown in a work pane, kept on the main reading's verse.
    Work(usize),
}

impl Ui {
    fn split_pane_mut(self, i: usize, f: impl FnOnce(&mut PaneRefs)) {
        let mut panes = self.split_panes;
        let mut w = panes.write();
        if w.len() <= i {
            w.resize(i + 1, PaneRefs::default());
        }
        f(&mut w[i]);
    }

    fn pane_mut(self, slot: Slot, f: impl FnOnce(&mut PaneRefs)) {
        match slot {
            Slot::Main => {
                let mut m = self.main_pane;
                f(&mut m.write());
            }
            Slot::Split(i) => self.split_pane_mut(i, f),
            Slot::Work(i) => {
                let mut panes = self.work_refs;
                let mut w = panes.write();
                if w.len() <= i {
                    w.resize(i + 1, PaneRefs::default());
                }
                f(&mut w[i]);
            }
        }
    }

    fn with_pane<R>(self, slot: Slot, f: impl FnOnce(&PaneRefs) -> R) -> Option<R> {
        match slot {
            Slot::Main => Some(f(&self.main_pane.peek())),
            Slot::Split(i) => self.split_panes.peek().get(i).map(f),
            Slot::Work(i) => self.work_refs.peek().get(i).map(f),
        }
    }

    /// The reading panes shown now: the main area's (one, or a pane per
    /// Bible), then the work panes showing a Bible.
    fn slots(self) -> Vec<Slot> {
        if self.own {
            return vec![Slot::Main];
        }
        let mut s = if *self.split_on.peek() { (0..self.split_panes.peek().len()).map(Slot::Split).collect() } else { vec![Slot::Main] };
        s.extend(self.work_bibles().into_iter().map(|(k, _)| Slot::Work(k)));
        s
    }

    /// The work panes showing a Bible, and which.
    fn work_bibles(self) -> Vec<(usize, usize)> {
        let lib = self.lib();
        self.work
            .peek()
            .iter()
            .enumerate()
            .filter(|(_, p)| p.place.is_none())
            .filter_map(|(k, p)| match kind_of(&lib, p.shown.as_deref()?)? {
                Kind::Bible(c) => Some((k, c)),
                _ => None,
            })
            .collect()
    }

    /// The reader was drawn (again): its top mark is new. Coming back from
    /// another screen, the reader returns to its place.
    fn reg_top(self, slot: Slot, d: Rc<MountedData>) {
        self.pane_mut(slot, |p| {
            p.top = Some(d);
            p.measured = None;
        });
        if matches!(slot, Slot::Main | Slot::Split(0)) {
            self.keep_place();
        }
    }

    fn reg_end(self, slot: Slot, d: Rc<MountedData>) {
        self.pane_mut(slot, |p| {
            p.end = Some(d);
            p.measured = None;
        });
    }

    fn reg_chapter(self, slot: Slot, chapter: u64, d: Rc<MountedData>) {
        self.pane_mut(slot, |p| {
            p.chapters.insert(chapter, d);
            p.measured = None;
        });
    }

    /// Register a verse's anchor (by `vkey`): its row (`frac` 0), or its
    /// paragraph and the share of the paragraph's text before it.
    fn reg_row(self, slot: Slot, verse: u64, d: Rc<MountedData>, frac: f64) {
        self.pane_mut(slot, |p| {
            p.rows.insert(verse, (d, frac));
            p.measured = None;
        });
    }

    /// Forget the marks of chapters no longer shown (their nodes are gone,
    /// and Blitz reuses node ids).
    fn forget_chapters(self, gone: &[u64]) {
        if gone.is_empty() {
            return;
        }
        let forget = |p: &mut PaneRefs| {
            p.chapters.retain(|k, _| !gone.contains(k));
            p.rows.retain(|k, _| !gone.contains(&(k / 1000)));
            p.measured = None;
        };
        self.pane_mut(Slot::Main, forget);
        if self.own {
            return;
        }
        let mut panes = self.split_panes;
        for p in panes.write().iter_mut() {
            forget(p);
        }
        let mut panes = self.work_refs;
        for p in panes.write().iter_mut() {
            forget(p);
        }
    }

    /// Where a pane's verses and chapters are, from its top mark.
    async fn measure(self, slot: Slot) -> Option<Rc<Measured>> {
        let (pane, top, cached) = self.with_pane(slot, |p| (p.pane.clone(), p.top.clone(), p.measured.clone()))?;
        let height = pane?.get_scroll_size().await.ok()?.height;
        if let Some(m) = cached
            && m.height == height
        {
            return Some(m);
        }
        let top = top?.get_client_rect().await.ok()?.min_y();
        let (rows, chapters, end) = self.with_pane(slot, |p| {
            (
                p.rows.iter().map(|(k, (e, f))| (*k, e.clone(), *f)).collect::<Vec<_>>(),
                p.chapters.iter().map(|(k, e)| (*k, e.clone())).collect::<Vec<_>>(),
                p.end.clone(),
            )
        })?;
        let mut m = Measured { height, end: end?.get_client_rect().await.ok()?.min_y() - top, ..Default::default() };
        for (k, el, frac) in rows {
            if let Ok(r) = el.get_client_rect().await
                && r.height() > 0.0
            {
                m.rows.push((r.min_y() - top + frac * r.height(), k));
            }
        }
        for (k, el) in chapters {
            if let Ok(r) = el.get_client_rect().await {
                m.chapters.push((r.min_y() - top, k));
            }
        }
        m.rows.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        m.chapters.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let m = Rc::new(m);
        self.pane_mut(slot, |p| p.measured = Some(m.clone()));
        Some(m)
    }

    /// A reading pane scrolled to `top`: keep the split panes together, make
    /// the chapter at the top the current one, and load chapters as an end
    /// of those shown comes near.
    fn reader_scrolled(self, slot: Slot, top: f64, client: f64) {
        // a pane Barley moved to follow another: the leading one does the rest
        let followed = self.with_pane(slot, |p| p.synced_at).flatten().is_some_and(|t| t.elapsed() < std::time::Duration::from_millis(200));
        if followed {
            return;
        }
        if self.slots().len() > 1 {
            self.follow_split(slot, top);
        }
        let mut last = self.last_scroll;
        last.set(Some(std::time::Instant::now()));
        spawn(async move {
            let Some(m) = self.measure(slot).await else { return };
            self.track_chapter(&m, top);
            let here = *self.place.peek();
            let at = m.rows.partition_point(|(o, _)| *o <= top + 4.0);
            if let Some(&(_, key)) = at.checked_sub(1).and_then(|i| m.rows.get(i))
                && key / 1000 == ckey(here.book, here.chapter)
            {
                let mut tv = self.top_verse;
                tv.set(Some((key % 1000) as u32));
            }
            // close to an end: load now (even mid-fling); else once scrolling pauses
            if m.end - top - client < client || top < client {
                self.fill_window(slot);
            } else {
                self.fill_soon(slot);
            }
        });
    }

    /// The chapters are on screen to scroll (not another screen, search
    /// results or a book in their place); a work pane's own reading always is.
    fn reading_shown(self) -> bool {
        self.own || (*self.view.peek() == View::Reader && self.results.peek().is_none() && !self.book_alone())
    }

    /// The chapter at the top of the pane becomes the current one (not while
    /// verses are picked: what they offer acts on the current chapter).
    fn track_chapter(self, m: &Measured, top: f64) {
        if self.picked.peek().is_some() {
            return;
        }
        let at = m.chapters.partition_point(|(o, _)| *o <= top + 8.0);
        let Some(&(_, key)) = at.checked_sub(1).and_then(|i| m.chapters.get(i)) else { return };
        let here = *self.place.peek();
        if key == ckey(here.book, here.chapter) {
            return;
        }
        let found = self.window.peek().iter().find(|c| ckey(c.book, c.chapter) == key).cloned();
        if let Some(ch) = found {
            self.set_current(ch);
        }
    }

    /// Make a chapter in the reader the current one, without scrolling.
    fn set_current(mut self, ch: Rc<Chapter>) {
        let p = Place { book: ch.book, chapter: ch.chapter, verse: None };
        self.place.set(p);
        self.chapter.set(Ok(ch));
        self.keep_own_place(p);
    }

    /// A work pane's reader: its place is kept with the pane (for the next start).
    fn keep_own_place(self, p: Place) {
        if !self.own {
            return;
        }
        let Some(k) = *self.pane_at.peek() else { return };
        let mut work = self.work;
        let changed = work.peek().get(k).is_some_and(|w| w.place.is_some() && w.place != Some(p));
        if changed && let Some(w) = work.write().get_mut(k) {
            w.place = Some(p);
        }
    }

    /// Fill the window once scrolling pauses (loading a chapter takes a few
    /// frames' time).
    fn fill_soon(self, slot: Slot) {
        if *self.fill_waiting.peek() {
            return;
        }
        let mut waiting = self.fill_waiting;
        waiting.set(true);
        spawn(async move {
            loop {
                sleep_ms(100).await;
                if self.last_scroll.peek().is_none_or(|t| t.elapsed() >= std::time::Duration::from_millis(250)) {
                    break;
                }
            }
            let mut waiting = self.fill_waiting;
            waiting.set(false);
            self.fill_window(slot);
        });
    }

    /// Drop chapters more than `DROP` screens out of sight; then, while the
    /// pane is within `AHEAD` screens of either end of the chapters shown,
    /// add the next (or previous) chapter, one at a time. Scroll anchoring (in our Blitz)
    /// keeps the text in view still when a chapter is added or dropped above.
    fn fill_window(self, slot: Slot) {
        if *self.filling.peek() {
            return;
        }
        let mut filling = self.filling;
        filling.set(true);
        spawn(async move {
            for _ in 0..16 {
                if !self.reading_shown() {
                    break;
                }
                let Some(m) = self.measure(slot).await else { break };
                let Some(pane) = self.with_pane(slot, |p| p.pane.clone()).flatten() else { break };
                let (Ok(offset), Ok(rect)) = (pane.get_scroll_offset().await, pane.get_client_rect().await) else { break };
                let (top, client) = (offset.y, rect.height());
                let win = self.window.peek().clone();
                let (Some(first), Some(last)) = (win.first().cloned(), win.last().cloned()) else { break };
                // only a measurement of every chapter shown, laid out in order
                // (not one taken while the reader was being drawn again)
                let keys: Vec<u64> = win.iter().map(|c| ckey(c.book, c.chapter)).collect();
                let measured: Vec<u64> = m.chapters.iter().map(|c| c.1).collect();
                if client <= 0.0 || measured != keys || m.chapters.last().is_some_and(|c| c.0 > m.end) {
                    sleep_ms(60).await;
                    continue;
                }
                let here = *self.place.peek();
                let current = ckey(here.book, here.chapter);
                // first drop chapters far out of sight (never the current one)
                let ends: Vec<f64> = m.chapters.iter().skip(1).map(|c| c.0).chain([m.end]).collect();
                let keep: Vec<bool> = m
                    .chapters
                    .iter()
                    .zip(&ends)
                    .map(|(&(start, key), &end)| key == current || (end > top - DROP * client && start < top + client + DROP * client))
                    .collect();
                if keep.iter().any(|k| !k) {
                    let gone: Vec<u64> = keys.iter().zip(&keep).filter(|(_, k)| !**k).map(|(c, _)| *c).collect();
                    let w: Vec<Rc<Chapter>> = win.into_iter().zip(&keep).filter(|(_, k)| **k).map(|(c, _)| c).collect();
                    self.forget_chapters(&gone);
                    let mut window = self.window;
                    window.set(w);
                    sleep_ms(60).await;
                    continue;
                }
                // then load the next or previous one if an end is near
                let forward = if m.end - top - client < AHEAD * client {
                    true
                } else if top < AHEAD * client {
                    false
                } else {
                    break;
                };
                if win.len() >= WINDOW {
                    break;
                }
                let lib = self.lib();
                let edge = if forward { last } else { first };
                let Some((book, chapter)) = lib.step_chapter(edge.book, edge.chapter, forward) else { break };
                // a chapter that can't be read ends the window there (its
                // "Continue to" link shows the problem when tapped)
                let Ok(ch) = lib.chapter(book, chapter) else { break };
                let mut w = win;
                if forward {
                    w.push(Rc::new(ch));
                } else {
                    w.insert(0, Rc::new(ch));
                }
                let mut window = self.window;
                window.set(w);
                // drawn, laid out and its marks registered
                sleep_ms(60).await;
            }
            let mut filling = self.filling;
            filling.set(false);
        });
    }

    /// The user scrolled split pane `from` to `top`: bring the others to the
    /// same place in the text, verse by verse (translations differ in length).
    fn follow_split(self, from: Slot, top: f64) {
        spawn(async move {
            let Some(src) = self.measure(from).await else { return };
            let src = &src.rows;
            // the verse at the top, and how far into it
            let at = src.partition_point(|(o, _)| *o <= top);
            let (verse, frac) = if at == 0 {
                (src.first().map_or(0, |x| x.1), 0.0)
            } else {
                let (o1, v1) = src[at - 1];
                let next = src[at..].iter().find(|(o, _)| *o > o1);
                let f = next.map_or(0.0, |(o2, _)| ((top - o1) / (o2 - o1)).clamp(0.0, 1.0));
                (v1, f)
            };
            for i in self.slots().into_iter().filter(|&i| i != from) {
                let Some(dst) = self.measure(i).await else { continue };
                let dst = &dst.rows;
                // this verse in the other pane (or the nearest before it), and the next one
                let k = dst.partition_point(|(_, v)| *v <= verse);
                if k == 0 {
                    continue;
                }
                let (o1, _) = dst[k - 1];
                let o2 = dst[k..].iter().find(|(o, _)| *o > o1).map_or(o1, |x| x.0);
                let target = o1 + (o2 - o1) * frac;
                let pane = self.with_pane(i, |p| p.pane.clone()).flatten();
                if let Some(pane) = pane {
                    self.pane_mut(i, |p| p.synced_at = Some(std::time::Instant::now()));
                    let _ = pane.scroll(dioxus_native::prelude::dioxus_html::geometry::PixelsVector2D::new(0.0, target.max(0.0)), ScrollBehavior::Instant).await;
                }
            }
        });
    }
}

/// Scroll a reading pane so `row` (or, with none, the top) is at its top.
/// False if the pane or the row isn't laid out yet.
async fn scroll_pane_to(pane: Option<Rc<MountedData>>, top: Option<Rc<MountedData>>, row: Option<(Rc<MountedData>, f64)>, want_row: bool) -> bool {
    let Some(pane) = pane else { return false };
    let Ok(p) = pane.get_client_rect().await else { return false };
    if p.height() <= 0.0 {
        return false;
    }
    let offset = match &row {
        Some((el, frac)) => {
            let (Some(top), Ok(r)) = (top, el.get_client_rect().await) else { return false };
            let Ok(t) = top.get_client_rect().await else { return false };
            // a zero-height mark (a chapter's start) has a width once laid out
            if r.height() <= 0.0 && r.width() <= 0.0 {
                return false;
            }
            // Blitz's scroll_into_view only scrolls the root viewport, so
            // scroll the pane by the row's distance from the window's top:
            // the same however far the pane is scrolled already, whether or
            // not the rects Blitz reports move with the scroll.
            (r.min_y() - t.min_y() + frac * r.height()).max(0.0)
        }
        None if want_row => return false,
        None => 0.0,
    };
    let _ = pane.scroll(dioxus_native::prelude::dioxus_html::geometry::PixelsVector2D::new(0.0, offset), ScrollBehavior::Instant).await;
    true
}

async fn sleep_ms(ms: u64) {
    let mut started = false;
    let done = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    std::future::poll_fn(move |cx| {
        if done.load(std::sync::atomic::Ordering::Acquire) {
            return std::task::Poll::Ready(());
        }
        if !started {
            started = true;
            let (done, waker) = (done.clone(), cx.waker().clone());
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(ms));
                done.store(true, std::sync::atomic::Ordering::Release);
                waker.wake();
            });
        }
        std::task::Poll::Pending
    })
    .await
}

impl Ui {
    fn lib(&self) -> Rc<Library> {
        self.lib.read().clone()
    }

    /// Jump to a place, remembering this one for Back.
    fn go(mut self, p: Place) {
        let here = *self.place.peek();
        if (here.book.osis, here.chapter, here.verse) != (p.book.osis, p.chapter, p.verse) {
            let mut r = barley_core::Reading { history: self.history.peek().clone(), visited: self.visited.peek().clone(), ..Default::default() };
            r.remember(here);
            r.visit(here);
            r.visit(p);
            self.history.set(r.history);
            self.visited.set(r.visited);
        }
        self.view.set(View::Reader);
        self.show(p);
    }

    /// What Back does: close what is open, else return to the last place
    /// jumped from. False when there is nothing to go back to.
    fn back(mut self) -> bool {
        if self.close_overlays() {
            return true;
        }
        if *self.hl_menu.peek() {
            self.hl_menu.set(false);
        } else if self.pop.peek().is_some() {
            self.pop.set(None);
        } else if self.label_edit.peek().is_some() {
            self.label_edit.set(None);
        } else if self.editing.peek().is_some() {
            // like ×: keeps what was written
            self.save_note();
        } else if self.commentary.peek().is_some() {
            self.commentary.set(None);
        } else if self.about.peek().is_some() {
            self.about.set(None);
        } else if self.guide.peek().is_some() {
            self.guide.set(None);
        } else if self.study.peek().is_some() {
            self.close_study();
        } else if self.plan_ask.peek().is_some() {
            self.plan_ask.set(None);
        } else if *self.view.peek() == View::Choose && self.choosing_chapter.peek().is_some() {
            // a book of one chapter went straight to its verses
            if self.choosing.peek().is_some_and(|b| self.lib().chapters(b).len() == 1) {
                self.choosing.set(None);
            }
            self.choosing_chapter.set(None);
        } else if *self.view.peek() == View::Choose && self.choosing.peek().is_some() {
            self.choosing.set(None);
        } else if *self.view.peek() != View::Reader {
            self.view.set(View::Reader);
        } else if self.picked.peek().is_some() {
            self.picked.set(None);
        } else if *self.fullscreen.peek() {
            self.fullscreen.set(false);
        } else if self.results.peek().is_some() {
            self.results.set(None);
        } else if !self.history.peek().is_empty() {
            let mut h = self.history.peek().clone();
            let p = h.pop().expect("not empty");
            self.history.set(h);
            self.show(p);
        } else {
            return false;
        }
        true
    }

    fn chooser_on_cell(self, cell: Rc<MountedData>) {
        let mut on = self.chooser_on;
        on.set(Some((ChooserGrid::now(self), cell)));
    }

    /// Open the book and chapter chooser.
    fn choose(mut self) {
        self.choosing.set(None);
        self.choosing_chapter.set(None);
        self.choose_for.set(None);
        self.view.set(if *self.view.peek() == View::Choose { View::Reader } else { View::Choose });
    }

    /// Load and show a chapter without leaving the current screen.
    fn show(self, p: Place) {
        self.show_at(p, true);
    }

    /// Show a place; `scroll`: also scroll the pane to it (or, on another
    /// screen, to the top).
    fn show_at(mut self, p: Place, scroll: bool) {
        let lib = self.lib();
        // a chapter already in the reader is kept (with the others around
        // it); another starts the reader afresh
        let key = ckey(p.book, p.chapter);
        let shown = self.window.peek().iter().find(|c| ckey(c.book, c.chapter) == key).cloned();
        let ch = match shown {
            Some(c) => Ok(c),
            None => {
                let ch = lib.chapter(p.book, p.chapter).map(Rc::new).map_err(|e| e.to_string());
                let gone: Vec<u64> = self.window.peek().iter().map(|c| ckey(c.book, c.chapter)).collect();
                self.forget_chapters(&gone);
                self.window.set(ch.as_ref().ok().cloned().into_iter().collect());
                ch
            }
        };
        let mut home = self.home;
        home.set(key);
        let mut tv = self.top_verse;
        tv.set(p.verse);
        self.chapter.set(ch);
        self.place.set(p);
        self.picked.set(None);
        if self.own {
            self.keep_own_place(p);
        } else {
            self.results.set(None);
            self.message.set(None);
            self.notice.set(None);
            self.pop.set(None);
        }
        if scroll {
            self.scroll_to_verse(p.verse);
        }
    }

    /// After the reader's layout changed (or it was drawn again), return to
    /// the verse that was at the top.
    fn keep_place(self) {
        let mut jumped = self.jumped;
        if jumped.replace(false) {
            return;
        }
        let v = self.top_verse.peek().or(self.place.peek().verse);
        self.scroll_to_verse(v);
    }

    /// Scroll the reader to a verse of the current chapter (or its start)
    /// once it is laid out: the reading pane, or every split pane. Then load
    /// the chapters around it.
    /// Bring the chooser's cell for where the reader is into view, a third
    /// of the way down, when it is further down than that.
    async fn chooser_to_here(self, pane: Rc<MountedData>, mine: u32) {
        let grid = ChooserGrid::now(self);
        for _ in 0..25 {
            if *self.scroll_gen.peek() != mine || *self.view.peek() != View::Choose {
                return;
            }
            let cell = self.chooser_on.peek().as_ref().filter(|(g, _)| *g == grid).map(|(_, c)| c.clone());
            if let (Some(cell), Ok(p)) = (cell, pane.get_client_rect().await) {
                // the pane is at its top here, so the cell's distance from the
                // pane's top is how far down the grid it is
                if let Ok(r) = cell.get_client_rect().await
                    && p.height() > 0.0
                    && r.height() > 0.0
                {
                    let offset = r.min_y() - p.min_y() - p.height() / 3.0;
                    if r.max_y() > p.min_y() + p.height() * 2.0 / 3.0 && offset > 0.0 {
                        let _ = pane.scroll(dioxus_native::prelude::dioxus_html::geometry::PixelsVector2D::new(0.0, offset), ScrollBehavior::Instant).await;
                    }
                    return;
                }
            }
            sleep_ms(20).await;
        }
    }

    fn scroll_to_verse(self, verse: Option<u32>) {
        let mut count = self.scroll_gen;
        let mine = count.peek().wrapping_add(1);
        count.set(mine);
        spawn(async move {
            // wait (up to ~1 s) until the panes and the rows have been laid out
            // other screens (and search results) use the same pane: their top
            if !self.reading_shown() {
                sleep_ms(20).await;
                // a newer scroll (to words found in a book) took over
                if *self.scroll_gen.peek() != mine {
                    return;
                }
                if let Some(pane) = self.main_pane.peek().pane.clone() {
                    let _ = pane.scroll(dioxus_native::prelude::dioxus_html::geometry::PixelsVector2D::new(0.0, 0.0), ScrollBehavior::Instant).await;
                    if *self.view.peek() == View::Choose {
                        self.chooser_to_here(pane, mine).await;
                    }
                }
                return;
            }
            for attempt in 0..50 {
                sleep_ms(20).await;
                // a newer scroll took over; or another screen is shown, whose
                // nodes the reader's marks may now point at (Blitz reuses
                // them): the reader scrolls again when it is drawn again
                if *self.scroll_gen.peek() != mine || !self.reading_shown() {
                    return;
                }
                let here = *self.place.peek();
                let slots = self.slots();
                let mut all = !slots.is_empty();
                for &slot in &slots {
                    let target = self.with_pane(slot, |p| {
                        let row = match verse {
                            // (the main reading shows the verse's paragraph from its start)
                            Some(v) => p.rows.get(&vkey(here.book, here.chapter, v)).cloned().map(|(d, f)| (d, if slot == Slot::Main { 0.0 } else { f })),
                            None => p.chapters.get(&ckey(here.book, here.chapter)).map(|d| (d.clone(), 0.0)),
                        };
                        (p.pane.clone(), p.top.clone(), row)
                    });
                    let Some((pane, top, row)) = target else {
                        all = false;
                        continue;
                    };
                    // the last try settles for the top if the verse never appears
                    all &= scroll_pane_to(pane, top, row, attempt < 49).await;
                }
                if all {
                    if let Some(&slot) = slots.first() {
                        self.fill_window(slot);
                    }
                    return;
                }
            }
        });
    }

    /// The next or previous chapter (not remembered for Back).
    fn step(mut self, forward: bool) {
        let p = *self.place.peek();
        if let Some((book, chapter)) = self.lib().step_chapter(p.book, p.chapter, forward) {
            self.view.set(View::Reader);
            self.show(Place { book, chapter, verse: None });
        }
    }

    fn select(mut self, k: WordKey) {
        if *self.selected.peek() == Some(k) {
            self.selected.set(None);
            self.study.set(None);
            return;
        }
        self.commentary.set(None);
        self.about.set(None);
        self.guide.set(None);
        self.selected.set(Some(k));
        self.study.set(Some(self.lib().study(k).map(Rc::new).map_err(|e| e.to_string())));
    }

    /// Show what the installed commentaries say about the picked verses.
    /// The first entry opens; the others open when tapped (some run to
    /// tens of thousands of words, and many commentaries may be installed).
    fn open_commentary(mut self) {
        let Some((a, b)) = *self.picked.peek() else { return };
        let p = *self.place.peek();
        let lib = self.lib();
        match lib.commentary_on(p.book, p.chapter, a, b) {
            Ok(hits) => {
                self.open_entries(Anchor::verses(p.book, p.chapter, a, b).label(), hits.into_iter().map(TextEntry::Commentary).collect());
                let cited = lib.cited_in(p.book, p.chapter, a, b).unwrap_or_default();
                if let Some(c) = &mut *self.commentary.write() {
                    c.cited = cited.into_iter().map(|g| (g, None)).collect();
                }
                self.picked.set(None);
            }
            Err(e) => self.message.set(Some(e.to_string())),
        }
    }

    /// Show entries in the side panel, the first one open.
    fn open_entries(mut self, about: String, entries: Vec<TextEntry>) {
        self.about.set(None);
        self.guide.set(None);
        let lib = self.lib();
        let entries = entries
            .into_iter()
            .enumerate()
            .map(|(i, e)| {
                let text = (i == 0).then(|| entry_text(&lib, &e));
                (e, text)
            })
            .collect();
        self.close_study();
        self.commentary.set(Some(Comments { about, entries, cited: vec![] }));
    }

    /// Look a word up in the dictionaries.
    fn look_up(self, word: &str) {
        match self.lib().look_up_in_text(word) {
            Ok(h) => self.open_entries(word.to_string(), h.into_iter().map(TextEntry::Dictionary).collect()),
            Err(e) => self.fail(e.to_string()),
        }
    }

    /// Follow a link inside a dictionary.
    fn follow(self, dictionary: usize, key: &str) {
        match self.lib().follow(dictionary, key) {
            Ok(h) => self.open_entries(h.first().map_or(key.to_string(), |x| x.headword.clone()), h.into_iter().map(TextEntry::Dictionary).collect()),
            Err(e) => self.fail(e.to_string()),
        }
    }

    fn fail(mut self, e: String) {
        self.message.set(Some(e));
    }

    /// Open a group of search results, or load more of it.
    fn more_texts(mut self, i: usize) {
        let Some(g) = self.texts.peek().get(i).cloned() else { return };
        let q = match &*self.results.peek() {
            Some(Ok(r)) => r.query.clone(),
            _ => return,
        };
        let have = self.text_hits.peek().get(&i).map_or(0, Vec::len);
        match self.lib().text_hits(&g, &q, have, 25) {
            Ok(h) => self.text_hits.write().entry(i).or_default().extend(h),
            Err(e) => self.fail(e.to_string()),
        }
    }

    /// Open or close one resource's citations, or load more of them.
    fn toggle_cited(mut self, i: usize, more: bool) {
        let lib = self.lib();
        if let Some(c) = &mut *self.commentary.write()
            && let Some((g, list)) = c.cited.get_mut(i)
        {
            match list {
                Some(l) if more => l.extend(lib.citations(g, l.len(), 25).unwrap_or_default()),
                Some(_) => *list = None,
                None => *list = Some(lib.citations(g, 0, 25).unwrap_or_default()),
            }
        }
    }

    /// Open or close one entry of the commentary panel.
    fn toggle_comment(mut self, i: usize) {
        let lib = self.lib();
        if let Some(c) = &mut *self.commentary.write()
            && let Some((h, text)) = c.entries.get_mut(i)
        {
            *text = match text {
                Some(_) => None,
                None => Some(entry_text(&lib, h)),
            };
        }
    }

    fn close_study(mut self) {
        self.selected.set(None);
        self.study.set(None);
        self.about.set(None);
    }

    fn store(&self) -> Store {
        Store::for_library(&self.library_dir.read())
    }

    /// Reopen the library after installing or removing, keeping the place.
    fn reload(mut self) {
        let dir = self.library_dir.read().clone();
        match load(&dir) {
            Ok(l) => {
                let old: Vec<(String, bool)> = {
                    let lib = self.lib();
                    let vis = self.visible.peek();
                    lib.entries.iter().zip(vis.iter()).map(|(e, v)| (e.id.clone(), *v)).collect()
                };
                let mut visible: Vec<bool> = l.lib.entries.iter().map(|e| old.iter().find(|(id, _)| *id == e.id).is_none_or(|(_, v)| *v)).collect();
                // tabs stay; a newly installed Bible opens as one while there is room
                let panes = panes_for(&l.lib, &self.work.peek());
                let tabs = tabs_for(&l.lib, &self.tabs.peek(), &mut visible, &panes);
                self.work.set(panes);
                let mut libv = self.lib;
                libv.set(l.lib.clone());
                self.visible.set(visible);
                self.tabs.set(tabs);
                self.problems.set(problem_lines(&l.problems));
                self.selected.set(None);
                self.study.set(None);
                self.results.set(None);
                let p = *self.place.peek();
                let p = if l.lib.verses(p.book, p.chapter).is_empty() { first_place(&l.lib) } else { p };
                // the chapters shown hold the old library's text
                let gone: Vec<u64> = self.window.peek().iter().map(|c| ckey(c.book, c.chapter)).collect();
                self.forget_chapters(&gone);
                self.window.set(vec![]);
                // the reader goes to its place; another screen (the Library,
                // after an install) stays where it was scrolled
                self.show_at(p, *self.view.peek() == View::Reader);
            }
            Err(e) => self.message.set(Some(e)),
        }
    }

    fn refresh_shelf(mut self) {
        let store = self.store();
        let mut sh = self.shelf.peek().clone();
        sh.offer_note = None;
        // signed trust updates found nearby (USB, inbox, repositories) apply first
        let found = store.find_sources(&sh.extra);
        let updates = store.apply_trust_updates_in(&found);
        if !updates.is_empty() {
            let ok: Vec<String> = updates.iter().filter_map(|r| r.as_ref().ok().cloned()).collect();
            let bad: Vec<String> = updates.iter().filter_map(|r| r.as_ref().err().cloned()).collect();
            sh.note = Some(if bad.is_empty() { Ok(ok.join(" ")) } else { Err(format!("{} Trust update refused: {}", ok.join(" "), bad.join("; "))) });
        }
        sh.installed = store.installed().unwrap_or_default();
        match store.trust() {
            Ok(t) => {
                sh.trusted = t.roots().map(|r| format!("{} (root: vouches for publishers)", r.name)).collect();
                sh.trust_error = None;
            }
            Err(e) => {
                sh.trusted = vec![];
                sh.trust_error = Some(e.to_string());
            }
        }
        sh.keys = store.keys().unwrap_or_default();
        sh.personal = store.personal_files(&sh.extra).into_iter().map(|(p, r)| (p, r.map_err(|e| e.to_string()))).collect();
        sh.key_files = store.key_files(&sh.extra).into_iter().map(|(p, r)| (p, r.map_err(|e| e.to_string()))).collect();
        sh.trust_path = store.trust_path().display().to_string();
        sh.inbox = store.inbox_dir().display().to_string();
        sh.inbox_bytes = store.inbox_bytes();
        sh.sources = store.find_sources(&sh.extra).into_iter().map(|p| {
            let r = store.scan(&p).map_err(|e| e.to_string());
            (p, r)
        }).collect();
        sh.remotes = store.remotes().into_iter().map(|u| {
            let r = store.remote_source(&u).map(|r| r.map_err(|e| e.to_string()));
            (u, r)
        }).collect();
        sh.use_tor = store.use_tor();
        sh.tor_status = if sh.use_tor {
            match store.fetch_options() {
                Ok(o) => o.proxy.map(|p| format!("using Tor at {p}")).unwrap_or_default(),
                Err(e) => e.to_string(),
            }
        } else {
            String::new()
        };
        self.shelf.set(sh);
    }

    /// Run blocking network work off the UI thread, then refresh.
    fn network<T: Send + 'static>(mut self, what: String, work: impl FnOnce(&Store, &sheaf_fetch::Fetcher) -> Result<T, String> + Send + 'static, done: impl FnOnce(Ui, Result<T, String>) + 'static) {
        if self.shelf.peek().net_busy.is_some() {
            return;
        }
        let store = self.store();
        let tor = store.use_tor();
        self.shelf.write().net_busy = Some(if tor { format!("{what} through Tor…") } else { format!("{what}…") });
        let slot: std::sync::Arc<std::sync::Mutex<Option<Result<T, String>>>> = Default::default();
        let s2 = slot.clone();
        std::thread::spawn(move || {
            let r = crate::net::fetcher(&store).and_then(|f| work(&store, &f));
            *s2.lock().unwrap() = Some(r);
        });
        spawn(async move {
            let result = loop {
                sleep_ms(100).await;
                if let Some(r) = slot.lock().unwrap().take() {
                    break r;
                }
            };
            self.shelf.write().net_busy = None;
            done(self, result);
        });
    }

    fn add_remote(mut self, text: &str) {
        match self.store().add_remote(text) {
            Ok(url) => {
                self.shelf.write().remote_text.clear();
                self.refresh_shelf();
                self.refresh_remote(url);
            }
            Err(e) => self.shelf.write().note = Some(Err(e.to_string())),
        }
    }

    fn refresh_remote(self, url: String) {
        let u2 = url.clone();
        self.network(
            format!("Fetching the catalogue from {url}"),
            move |store, f| store.refresh_remote(&u2, f).map(|s| s.offers.len()).map_err(|e| e.to_string()),
            move |mut ui, r| {
                ui.shelf.write().note = Some(r.map(|n| format!("Catalogue from {url} checked: {n} resources listed.")));
                ui.refresh_shelf();
            },
        );
    }

    fn remove_remote(mut self, url: &str) {
        let r = self.store().remove_remote(url).map_err(|e| e.to_string());
        self.shelf.write().note = Some(r.map(|_| format!("Removed {url} and its downloaded files.")));
        self.refresh_shelf();
    }

    fn toggle_tor(mut self) {
        let store = self.store();
        let on = !store.use_tor();
        let r = store.set_use_tor(on).map_err(|e| e.to_string());
        self.shelf.write().note = Some(r.map(|_| {
            if on { "Downloads will go through the Tor running on this device.".to_string() } else { "Downloads will connect directly (still encrypted with https).".to_string() }
        }));
        self.refresh_shelf();
    }

    fn look_in(mut self, path: &str) {
        let p = PathBuf::from(path.trim());
        if path.trim().is_empty() {
            return;
        }
        if !p.exists() {
            self.shelf.write().note = Some(Err(format!("{} does not exist", p.display())));
            return;
        }
        {
            let mut sh = self.shelf.write();
            if !sh.extra.contains(&p) {
                sh.extra.push(p);
            }
            sh.path_text.clear();
            sh.note = None;
        }
        self.refresh_shelf();
    }

    /// Show the system file dialog and look in whatever is chosen.
    fn pick(mut self, kind: crate::picker::Pick) {
        #[cfg(not(target_os = "android"))]
        {
            // the dialog blocks; run it off the UI thread
            let slot: std::sync::Arc<std::sync::Mutex<Option<Vec<PathBuf>>>> = Default::default();
            let s2 = slot.clone();
            std::thread::spawn(move || *s2.lock().unwrap() = Some(crate::picker::pick_blocking(kind)));
            spawn(async move {
                let paths = loop {
                    sleep_ms(100).await;
                    if let Some(p) = slot.lock().unwrap().take() {
                        break p;
                    }
                };
                if paths.is_empty() {
                    return;
                }
                {
                    let mut sh = self.shelf.write();
                    for p in paths {
                        if !sh.extra.contains(&p) {
                            sh.extra.push(p);
                        }
                    }
                    sh.note = None;
                }
                self.refresh_shelf();
            });
        }
        #[cfg(target_os = "android")]
        if let Err(e) = crate::picker::request(kind) {
            self.shelf.write().note = Some(Err(format!("The file picker could not be opened: {e}")));
        }
    }

    /// Files chosen in the Android picker, or sent with "Open with" or
    /// "Share", arrive in the inbox; show them on the Library screen. Notes
    /// files to import, and the outcome of an export, arrive the same way.
    fn receive_picked(mut self) {
        use crate::picker::Marker;
        let inbox = self.store().inbox_dir();
        let Some(marker) = crate::picker::take_marker(&inbox) else { return };
        let result = match marker {
            Marker::Received(r) => r,
            Marker::Notes(Ok(file)) => {
                self.merge_notes_from(&file);
                // the copy MainActivity made, in its own folder in the inbox
                if let Some(dir) = file.parent().filter(|d| *d != inbox.as_path()) {
                    let _ = std::fs::remove_dir_all(dir);
                }
                return;
            }
            Marker::Notes(Err(e)) => {
                self.view.set(View::Notes);
                self.notes_msg.set(Some(Err(format!("Importing failed: {e}"))));
                return;
            }
            Marker::Update(r) => {
                updates::picked(self, r);
                return;
            }
            Marker::SyncFolder(r) => {
                self.view.set(View::Sync);
                match r {
                    Ok(tree) => self.set_sync_folder(Some(tree)),
                    Err(e) => self.sync_msg.set(Some(Err(format!("The folder can't be used: {e}")))),
                }
                return;
            }
            Marker::Exported(r) => {
                if r.as_ref().is_ok_and(|n| n.starts_with("barley-backup-")) {
                    self.view.set(View::Settings);
                    self.backup_msg.set(Some(r.map(|name| format!("Saved the backup as {name}.")).map_err(|e| format!("Saving the backup failed: {e}"))));
                    return;
                }
                // a note or notebook as Markdown: said where it was asked for
                if r.as_ref().is_ok_and(|n| n.ends_with(".md")) {
                    self.notice.set(r.ok().map(|name| format!("Saved {name}.")));
                    return;
                }
                self.view.set(View::Notes);
                self.notes_msg.set(Some(r.map(|name| format!("Exported your notes to {name}.")).map_err(|e| format!("Exporting failed: {e}"))));
                return;
            }
        };
        self.view.set(View::Library);
        self.shelf.write().note = Some(match result {
            Ok(dir) => {
                let name = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                // MainActivity puts single files in "received…", folders under their own name
                Ok(if name.starts_with("received") {
                    let n = std::fs::read_dir(&dir).map(|rd| rd.count()).unwrap_or(0);
                    format!("Received {n} file{}. Check what {} below.", if n == 1 { "" } else { "s" }, if n == 1 { "it offers" } else { "they offer" })
                } else {
                    format!("Received the folder {name}. Check what it offers below.")
                })
            }
            Err(e) => Err(format!("Receiving files failed: {e}")),
        });
        self.refresh_shelf();
    }

    /// Save all notes in one file, where the user chooses.
    fn export_notes(mut self) {
        let bytes = match &*self.notes.peek() {
            Ok(n) => n.export().map_err(|e| e.to_string()),
            Err(_) => Err("your notes file could not be read".to_string()),
        };
        let bytes = match bytes {
            Ok(b) => b,
            Err(e) => return self.notes_msg.set(Some(Err(format!("Exporting failed: {e}")))),
        };
        self.notes_msg.set(None);
        let name = barley_core::notes::export_name();
        #[cfg(not(target_os = "android"))]
        off_thread(
            move || crate::picker::save_notes_blocking(&name).map(|p| std::fs::write(&p, &bytes).map(|_| p).map_err(|e| e.to_string())),
            move |r| match r {
                None => {}
                Some(Ok(p)) => self.notes_msg.set(Some(Ok(format!("Exported your notes to {}.", p.display())))),
                Some(Err(e)) => self.notes_msg.set(Some(Err(format!("Exporting failed: {e}")))),
            },
        );
        #[cfg(target_os = "android")]
        {
            // MainActivity copies it to where the user chooses, then deletes it
            let out = self.store().inbox_dir().with_file_name("outbox");
            let file = out.join(&name);
            let r = std::fs::create_dir_all(&out).and_then(|_| std::fs::write(&file, &bytes)).map_err(|e| e.to_string()).and_then(|_| crate::picker::export_file(&file));
            if let Err(e) = r {
                self.notes_msg.set(Some(Err(format!("Exporting failed: {e}"))));
            }
        }
    }

    /// Choose an exported notes file and merge it into these notes.
    fn import_notes(mut self) {
        self.notes_msg.set(None);
        #[cfg(not(target_os = "android"))]
        off_thread(crate::picker::pick_notes_blocking, move |p| {
            if let Some(p) = p {
                self.merge_notes_from(&p);
            }
        });
        #[cfg(target_os = "android")]
        if let Err(e) = crate::picker::request_notes() {
            self.notes_msg.set(Some(Err(format!("The file picker could not be opened: {e}"))));
        }
    }

    /// Merge an exported notes file into these notes; say what changed.
    fn merge_notes_from(mut self, file: &std::path::Path) {
        // a backup chosen to restore (Android uses the same picker)
        if std::fs::metadata(file).is_ok_and(|m| m.len() <= barley_core::backup::MAX_BYTES)
            && let Ok(bytes) = std::fs::read(file)
            && barley_core::backup::is_backup(&bytes)
        {
            self.open_backup(&bytes);
            return;
        }
        self.view.set(View::Notes);
        let read = || -> Result<Vec<u8>, String> {
            let len = std::fs::metadata(file).map_err(|e| e.to_string())?.len();
            if len > barley_core::notes::MAX_IMPORT_BYTES {
                return Err(format!("the file is larger than {} MiB, too large for a notes file", barley_core::notes::MAX_IMPORT_BYTES >> 20));
            }
            std::fs::read(file).map_err(|e| e.to_string())
        };
        let r = read().and_then(|bytes| match &mut *self.notes.write() {
            Ok(n) => n.merge(&bytes).map_err(|e| e.to_string()),
            Err(_) => Err("your own notes file could not be read, so nothing was changed".into()),
        });
        self.notes_msg.set(Some(r.map(merged_label).map_err(|e| format!("Importing failed: {e}"))));
    }

    /// Save a backup of everything (notes, plans, settings, the lists of
    /// repositories, keys and resources) where the user chooses.
    fn make_backup(mut self) {
        let bytes = match barley_core::backup::make(&self.store(), &crate::syncdata::device_name()) {
            Ok(b) => b,
            Err(e) => return self.backup_msg.set(Some(Err(format!("The backup could not be made: {e}")))),
        };
        self.backup_msg.set(None);
        let name = barley_core::backup::file_name();
        #[cfg(not(target_os = "android"))]
        off_thread(
            move || crate::picker::save_backup_blocking(&name).map(|p| std::fs::write(&p, &bytes).map(|_| p).map_err(|e| e.to_string())),
            move |r| match r {
                None => {}
                Some(Ok(p)) => self.backup_msg.set(Some(Ok(format!("Saved the backup to {}.", p.display())))),
                Some(Err(e)) => self.backup_msg.set(Some(Err(format!("Saving the backup failed: {e}")))),
            },
        );
        #[cfg(target_os = "android")]
        {
            let out = self.store().inbox_dir().with_file_name("outbox");
            let file = out.join(&name);
            let r = std::fs::create_dir_all(&out).and_then(|_| std::fs::write(&file, &bytes)).map_err(|e| e.to_string()).and_then(|_| crate::picker::export_file(&file));
            if let Err(e) = r {
                self.backup_msg.set(Some(Err(format!("Saving the backup failed: {e}"))));
            }
        }
    }

    /// Choose a backup to restore.
    fn pick_backup(mut self) {
        self.backup_msg.set(None);
        #[cfg(not(target_os = "android"))]
        off_thread(crate::picker::pick_backup_blocking, move |p| {
            if let Some(p) = p {
                match std::fs::read(&p) {
                    Ok(b) => self.open_backup(&b),
                    Err(e) => self.backup_msg.set(Some(Err(format!("The backup can't be read: {e}")))),
                }
            }
        });
        #[cfg(target_os = "android")]
        if let Err(e) = crate::picker::request_notes() {
            self.backup_msg.set(Some(Err(format!("The file picker could not be opened: {e}"))));
        }
    }

    /// Check a backup and show what it holds, to choose what to restore.
    fn open_backup(mut self, bytes: &[u8]) {
        self.view.set(View::Settings);
        match barley_core::backup::read(&self.store(), bytes) {
            Ok(c) => {
                self.backup_msg.set(None);
                self.restore.set(Some(RestoreState { contents: Rc::new(c), settings_and_place: true, repositories: true, keys: vec![] }));
            }
            Err(e) => self.backup_msg.set(Some(Err(format!("This backup can't be restored, and nothing was changed: {e}")))),
        }
    }

    /// Restore the backup being shown, as chosen.
    fn do_restore(mut self) {
        let Some(rs) = self.restore.peek().clone() else { return };
        let (Ok(mut notes), Ok(mut progress)) = (self.notes.peek().clone(), self.progress.peek().clone()) else {
            self.backup_msg.set(Some(Err("Your notes or reading progress file can't be read here, so nothing was restored.".into())));
            return;
        };
        let choices = barley_core::backup::Choices { settings_and_place: rs.settings_and_place, repositories: rs.repositories, keys: rs.keys.clone() };
        match barley_core::backup::restore(&self.store(), &rs.contents, &choices, &mut notes, &mut progress) {
            Ok(r) => {
                self.notes.set(Ok(notes));
                self.progress.set(Ok(progress));
                if r.settings_and_place {
                    if let Ok(s) = Settings::load(&self.store().settings_path()) {
                        self.settings.set(s);
                    }
                    if let Ok(reading) = barley_core::Reading::load(&self.store().reading_path()) {
                        self.apply_reading(reading);
                    }
                }
                let mut said = vec![];
                if let Some(m) = &r.notes {
                    said.push(merged_label(*m));
                }
                if r.progress > 0 {
                    said.push("Reading progress restored.".into());
                }
                if r.settings_and_place {
                    said.push("Settings and reading place restored.".into());
                }
                if r.repositories > 0 {
                    said.push(format!("{} repositor{} added.", r.repositories, if r.repositories == 1 { "y" } else { "ies" }));
                }
                if r.keys > 0 {
                    said.push(format!("{} publisher key{} trusted.", r.keys, if r.keys == 1 { "" } else { "s" }));
                }
                self.restore.set(None);
                self.backup_msg.set(Some(Ok(said.join(" "))));
                self.notice.set(Some("Backup restored.".into()));
            }
            Err(e) => self.backup_msg.set(Some(Err(format!("Restoring stopped: {e}. What was restored before the problem stays.")))),
        }
    }

    /// Take on a restored reading state: shown columns, history, place.
    fn apply_reading(mut self, r: barley_core::Reading) {
        self.history.set(r.history.clone());
        self.visited.set(r.visited.clone());
        self.searches.set(r.searches.clone());
        self.workspace.set(r.workspace.clone());
        self.workspaces.set(r.workspaces.clone());
        self.use_layout(&r);
    }

    /// Where the reader is now, as `reading.json` keeps it (the effect
    /// that saves it builds the same, subscribing to each part).
    fn reading_now(self) -> barley_core::Reading {
        let lib = self.lib();
        barley_core::Reading {
            place: Some(*self.place.peek()),
            hidden: self.visible.peek().iter().zip(&lib.entries).filter(|(v, _)| !**v).map(|(_, e)| e.id.clone()).collect(),
            interlinear: *self.interlinear.peek(),
            history: self.history.peek().clone(),
            visited: self.visited.peek().clone(),
            searches: self.searches.peek().clone(),
            tabs: self.tabs.peek().clone(),
            books: self.book_pos.peek().clone().into_iter().collect(),
            notebook: self.notes.peek().as_ref().ok().and_then(|n| n.active.clone()),
            panes: self.work.peek().clone(),
            workspace: self.workspace.peek().clone(),
            workspaces: self.workspaces.peek().clone(),
        }
    }

    /// Use `r`'s tabs, columns, panes and place (a workspace switched to, or
    /// a backup restored). The panes there were go, with their windows.
    fn use_layout(mut self, r: &barley_core::Reading) {
        if self.note_draft.peek().is_some() {
            self.finish_note();
        }
        self.tab_menu.set(None);
        self.clear_marks();
        let n = self.work.peek().len();
        for k in (0..n).rev() {
            self.forget_pane(k);
        }
        self.pick_from.set(None);
        self.choose_for.set(None);
        self.book_view.set(None);
        self.active_tab.set(None);
        if self.results.peek().is_some() {
            self.results.set(None);
        }
        let lib = self.lib();
        let mut visible: Vec<bool> = lib.entries.iter().map(|e| !r.hidden.contains(&e.id)).collect();
        let panes = panes_for(&lib, &r.panes);
        let tabs = tabs_for(&lib, &r.tabs, &mut visible, &panes);
        self.work.set(panes);
        self.visible.set(visible);
        self.tabs.set(tabs);
        self.interlinear.set(r.interlinear);
        // the readers of Bibles in panes with places of their own start there
        let readers: Vec<Ui> = self.readers.peek().clone();
        let main_place = *self.place.peek();
        for (k, rd) in readers.into_iter().enumerate() {
            let saved = self.work.peek().get(k).and_then(|p| p.place);
            let place = saved.unwrap_or(main_place);
            let ch = saved.and_then(|p| lib.chapter(p.book, p.chapter).ok()).map(Rc::new);
            let (mut pl, mut c, mut w, mut h, mut t, mut ls) = (rd.place, rd.chapter, rd.window, rd.home, rd.top_verse, rd.last_scroll);
            pl.set(place);
            c.set(ch.clone().ok_or_else(String::new));
            w.set(ch.into_iter().collect());
            h.set(ckey(place.book, place.chapter));
            t.set(saved.and_then(|p| p.verse));
            ls.set(None);
        }
        if let Some(p) = r.place.filter(|p| !lib.verses(p.book, p.chapter).is_empty() && *p != main_place) {
            self.show(p);
        }
    }

    /// Save, open, rename or delete a workspace (the Workspaces screen).
    /// Opening one sets out its tabs and panes as saved (the place read
    /// stays) and goes back to reading.
    fn change_workspace(mut self, change: WsChange) {
        let mut r = self.reading_now();
        let done = match &change {
            WsChange::Open(name) => r.open_workspace(name),
            WsChange::SaveNew(name) => r.save_new_workspace(name),
            WsChange::Save(name) => r.save_workspace(name),
            WsChange::Rename(from, to) => r.rename_workspace(from, to),
            WsChange::Delete(name) => r.delete_workspace(name),
        };
        if let Err(e) = done {
            self.ws_msg.set(Some(e.to_string()));
            return;
        }
        self.ws_msg.set(None);
        self.ws_edit.set(None);
        self.ws_delete.set(None);
        self.workspace.set(r.workspace.clone());
        self.workspaces.set(r.workspaces.clone());
        if let WsChange::Open(name) = change {
            self.use_layout(&r);
            self.view.set(View::Reader);
            self.notice.set(Some(format!("Workspace: {name}")));
        }
    }

    fn install(mut self, offer: Offer) {
        if self.shelf.peek().busy.is_some() {
            return;
        }
        {
            let mut sh = self.shelf.write();
            sh.busy = Some(offer.resource_id.clone());
            sh.note = None;
        }
        let store = self.store();
        let slot: std::sync::Arc<std::sync::Mutex<Option<Result<PathBuf, String>>>> = Default::default();
        let s2 = slot.clone();
        let title = offer.title.clone();
        let id = offer.resource_id.clone();
        std::thread::spawn(move || {
            let r = if offer.needs_download() {
                crate::net::fetcher(&store).and_then(|f| store.install_with(&offer, Some(&f)).map_err(|e| e.to_string()))
            } else {
                store.install(&offer).map_err(|e| e.to_string())
            };
            *s2.lock().unwrap() = Some(r);
        });
        spawn(async move {
            let result = loop {
                sleep_ms(50).await;
                if let Some(r) = slot.lock().unwrap().take() {
                    break r;
                }
            };
            self.shelf.write().busy = None;
            self.reload();
            self.refresh_shelf();
            // after the refresh, which clears an older one
            self.shelf.write().offer_note = Some((id, result.map(|_| format!("Installed {title}. Its signatures and content were verified."))));
        });
    }

    /// Add an unsigned file after the user read the warning.
    fn add_personal(mut self, f: PersonalFile) {
        if self.shelf.peek().busy.is_some() {
            return;
        }
        {
            let mut sh = self.shelf.write();
            sh.busy = Some(f.resource_id.clone());
            sh.note = None;
        }
        let store = self.store();
        let slot: std::sync::Arc<std::sync::Mutex<Option<Result<(), String>>>> = Default::default();
        let s2 = slot.clone();
        let f2 = f.clone();
        std::thread::spawn(move || {
            let r = store.add_personal(&f2).map_err(|e| e.to_string());
            // Barley's own copy of a received file is no longer needed
            if r.is_ok() && f2.path.starts_with(store.inbox_dir()) {
                let _ = std::fs::remove_file(&f2.path);
            }
            *s2.lock().unwrap() = Some(r.map(|_| ()));
        });
        spawn(async move {
            let result = loop {
                sleep_ms(50).await;
                if let Some(r) = slot.lock().unwrap().take() {
                    break r;
                }
            };
            {
                let mut sh = self.shelf.write();
                sh.busy = None;
                sh.confirm_personal = None;
                if result.is_ok() {
                    sh.extra.retain(|p| *p != f.path);
                }
                sh.note = Some(match result {
                    Ok(()) => Ok(format!("Added {}. It is your own file: nobody has verified it.", f.title)),
                    Err(e) => Err(format!("{} was not added: {e}", f.title)),
                });
            }
            self.reload();
            self.refresh_shelf();
        });
    }

    /// Show a typed or pasted key so its fingerprint can be compared.
    fn check_key(mut self) {
        let text = self.shelf.peek().key_text.clone();
        if text.trim().is_empty() {
            return;
        }
        let r = self.store().read_key(&text).map_err(|e| e.to_string());
        let mut sh = self.shelf.write();
        match r {
            Ok(k) if k.trusted => {
                sh.note = Some(Ok(format!("{} is already trusted.", k.name)));
                sh.key_text.clear();
            }
            Ok(k) => {
                sh.pending_key = Some(k);
                sh.key_text.clear();
                sh.note = None;
            }
            Err(e) => {
                // never leave a secret key on the screen
                sh.key_text.clear();
                sh.note = Some(Err(format!("Not added: {e}.")));
            }
        }
    }

    fn add_key(mut self, k: &KeyInfo) {
        let r = self.store().add_key(k).map_err(|e| e.to_string());
        {
            let mut sh = self.shelf.write();
            sh.pending_key = None;
            sh.note = Some(match r {
                Ok(()) => Ok(format!("Barley now installs packs signed by {}.", k.name)),
                Err(e) => Err(format!("The key was not added: {e}")),
            });
        }
        self.refresh_shelf();
    }

    fn remove_key(mut self, k: &KeyInfo) {
        let r = self.store().remove_key(k).map_err(|e| e.to_string());
        {
            let mut sh = self.shelf.write();
            sh.confirm_key = None;
            sh.note = Some(r.map(|_| format!("{} is no longer trusted. What you already installed stays.", k.name)));
        }
        self.refresh_shelf();
    }

    fn remove(mut self, r: &InstalledResource) {
        let res = self.store().remove(r).map_err(|e| e.to_string());
        {
            let mut sh = self.shelf.write();
            sh.confirm_remove = None;
            sh.note = Some(res.map(|_| format!("Removed {}.", r.title)));
        }
        self.reload();
        self.refresh_shelf();
    }

    fn clear_inbox(mut self) {
        let r = self.store().clear_inbox().map_err(|e| e.to_string());
        self.shelf.write().note = Some(r.map(|_| "Received files cleared. Installed resources are not affected.".to_string()));
        self.refresh_shelf();
    }

    fn open_library(mut self) {
        self.view.set(View::Library);
        self.refresh_shelf();
    }

    /// Tap a verse number: pick it, extend the picked range to it, or
    /// (tapping the only picked verse) clear the pick.
    /// Pick a verse in a chapter shown: that chapter becomes the current one
    /// (what is picked is in the current chapter).
    fn pick_verse_in(mut self, ch: &Rc<Chapter>, v: u32) {
        let here = *self.place.peek();
        if ckey(ch.book, ch.chapter) != ckey(here.book, here.chapter) {
            self.picked.set(None);
            self.hl_menu.set(false);
            self.set_current(ch.clone());
        }
        self.pick_verse(v);
    }

    fn pick_verse(mut self, v: u32) {
        let next = match *self.picked.peek() {
            None => Some((v, v)),
            Some((a, b)) if a == v && b == v => None,
            Some((a, b)) => Some((a.min(v), b.max(v))),
        };
        self.picked.set(next);
        self.notice.set(None);
        if next.is_none() {
            self.hl_menu.set(false);
        } else {
            self.only_picker();
        }
    }

    /// Verses were picked here: none elsewhere (one pick bar acts on them).
    fn only_picker(self) {
        let me = if self.own { *self.pane_at.peek() } else { None };
        let mut from = self.pick_from;
        if *from.peek() != me {
            from.set(me);
        }
        let main = self.main_ui();
        let others: Vec<Ui> = self.readers.peek().iter().copied().chain([main]).filter(|u| u.picked != self.picked).collect();
        for u in others {
            if u.picked.peek().is_some() {
                let mut p = u.picked;
                p.set(None);
            }
        }
    }

    /// The reading whose verses are picked: the main one, or a work pane's
    /// with a place of its own.
    fn picker(self) -> Ui {
        let from = *self.pick_from.read();
        from.and_then(|k| self.reader(k)).unwrap_or(self)
    }

    /// Work pane `k`'s reader, while it has a place of its own.
    fn reader(self, k: usize) -> Option<Ui> {
        let own = self.work.peek().get(k).is_some_and(|p| p.place.is_some());
        let r = self.readers.peek().get(k).copied();
        r.filter(|_| own)
    }

    /// A Bible in work pane `k` keeps a place of its own (scrolled and
    /// turned on its own), starting where the main reading is.
    fn unlink_pane(self, k: usize) {
        let main = self.main_ui();
        let mut menu = main.tab_menu;
        menu.set(None);
        let r = self.readers.peek().get(k).copied();
        let Some(r) = r else { return };
        let here = *main.place.peek();
        let top = main.top_verse.peek().or(here.verse);
        let (mut w, mut c, mut p, mut h, mut t) = (r.window, r.chapter, r.place, r.home, r.top_verse);
        w.set(main.window.peek().clone());
        c.set(main.chapter.peek().clone());
        p.set(here);
        h.set(*main.home.peek());
        t.set(top);
        r.clear_marks();
        let mut work = self.work;
        if let Some(x) = work.write().get_mut(k) {
            x.place = Some(Place { verse: top, ..here });
        }
    }

    /// Work pane `k`'s Bible follows the main reading again.
    fn link_pane(self, k: usize) {
        let main = self.main_ui();
        let mut menu = main.tab_menu;
        menu.set(None);
        let r = self.readers.peek().get(k).copied();
        if let Some(r) = r {
            r.clear_marks();
            let mut w = r.window;
            w.set(vec![]);
        }
        let mut work = self.work;
        if let Some(x) = work.write().get_mut(k) {
            x.place = None;
        }
        // (the pane scrolls to the reading's verse when it is drawn again)
    }

    /// A reader's picked verses and scroll marks go (its pane is drawn anew).
    fn clear_marks(self) {
        let (mut picked, mut marks) = (self.picked, self.main_pane);
        if picked.peek().is_some() {
            picked.set(None);
        }
        marks.set(PaneRefs::default());
        let mut from = self.pick_from;
        if self.own && from.peek().is_some() && *from.peek() == *self.pane_at.peek() {
            from.set(None);
        }
    }

    /// Open the chooser for work pane `k`'s reader.
    fn choose_in_pane(mut self, k: usize) {
        self.choosing.set(None);
        self.choosing_chapter.set(None);
        self.choose_for.set(Some(k));
        self.view.set(View::Choose);
    }

    /// A place chosen in the chooser: for the main reading, or for the
    /// work pane it was opened for.
    fn chose(mut self, p: Place) {
        let pane = *self.choose_for.peek();
        match pane.and_then(|k| self.reader(k)) {
            Some(r) => {
                self.choose_for.set(None);
                self.view.set(View::Reader);
                r.show(p);
            }
            None => self.go(p),
        }
    }

    /// Read the shown chapter aloud from a verse (or its start), in the
    /// first Bible shown that has text here.
    fn listen(self, from: Option<u32>) {
        self.listen_passage(from, None);
    }

    /// Read the picked verses: one verse reads on from there, several are
    /// read as a passage of their own (again and again with Repeat).
    fn listen_picked(self, a: u32, b: u32) {
        self.listen_passage(Some(a), (a != b).then_some((a, b)));
    }

    /// Read aloud from verse `from` (or from the chapter's title) to the end
    /// of the chapter, or of `passage`.
    fn listen_passage(mut self, from: Option<u32>, passage: Option<(u32, u32)>) {
        let current = *self.speaking.peek();
        let rate = current.map(|s| s.rate).unwrap_or(1.0);
        let until = current.and_then(|s| s.until);
        let repeat = current.is_some_and(|s| s.repeat);
        let lib = self.lib();
        let Ok(ch) = self.chapter.peek().clone() else { return };
        let has_text = ch.entries_with_text();
        let vis = self.visible.peek().clone();
        // a translation rather than Hebrew or Greek, if one is shown
        let shown: Vec<usize> = self.order().into_iter().filter(|&i| vis.get(i).copied().unwrap_or(true) && has_text[i]).collect();
        let Some(col) = shown.iter().copied().find(|&i| lang_class(&lib, i) == "lat").or(shown.first().copied()) else {
            return self.notice.set(Some("There is no text to read here.".into()));
        };
        let mut items = vec![];
        if from.is_none() {
            items.push((format!("title:{}.{}", ch.book.osis, ch.chapter), format!("{} chapter {}", ch.book.name, ch.chapter)));
        }
        let mut last = 0;
        for row in ch.rows.iter().filter(|r| r.verse >= from.unwrap_or(0) && passage.is_none_or(|(_, b)| r.verse <= b)) {
            if let Some(t) = ch.verses_text(col, row.verse, row.verse) {
                items.push((format!("{}.{}.{}", ch.book.osis, ch.chapter, row.verse), t));
                last = row.verse;
            }
        }
        match crate::speech::start(rate, &items) {
            Ok(()) => {
                self.picked.set(None);
                let run = LISTEN_RUN.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
                let sp = Speaking { book: ch.book, chapter: ch.chapter, verse: from, last, rate, until, paused: false, repeat, passage, col, run };
                self.speaking.set(Some(sp));
                tell_session(&lib, &sp);
                self.watch_speech(run);
            }
            Err(e) => self.notice.set(Some(format!("Reading aloud failed: {e}"))),
        }
    }

    fn stop_listening(mut self) {
        crate::speech::stop();
        if let Some(sp) = *self.speaking.peek() {
            let mut at = self.stopped_at;
            at.set(Some(Place { book: sp.book, chapter: sp.chapter, verse: sp.verse }));
        }
        self.speaking.set(None);
        crate::speech::session(&crate::speech::Session::Stopped);
    }

    /// Pause: stop speaking, and keep the place for Play.
    fn pause_listening(mut self) {
        let Some(sp) = *self.speaking.peek() else { return };
        if sp.paused {
            return;
        }
        crate::speech::stop();
        let sp = Speaking { paused: true, ..sp };
        self.speaking.set(Some(sp));
        tell_session(&self.lib(), &sp);
    }

    /// Play after a pause: from the verse that was being read.
    fn resume_listening(self) {
        let Some(sp) = *self.speaking.peek() else { return };
        if !sp.paused {
            return;
        }
        let here = *self.place.peek();
        if (here.book.osis, here.chapter) != (sp.book.osis, sp.chapter) {
            self.show(Place { book: sp.book, chapter: sp.chapter, verse: sp.verse });
        }
        self.listen_passage(sp.verse, sp.passage);
    }

    /// Next: the next chapter. Previous: back to the start of the chapter
    /// (or the passage), or, from its start, the chapter before.
    fn listen_step(self, forward: bool) {
        let Some(sp) = *self.speaking.peek() else { return };
        let at_start = sp.verse.is_none_or(|v| v <= sp.passage.map(|(a, _)| a).unwrap_or(1));
        if !forward && !at_start {
            if (self.place.peek().book.osis, self.place.peek().chapter) != (sp.book.osis, sp.chapter) {
                self.show(Place { book: sp.book, chapter: sp.chapter, verse: None });
            }
            return self.listen_passage(sp.passage.map(|(a, _)| a), sp.passage);
        }
        match self.lib().step_chapter(sp.book, sp.chapter, forward) {
            Some((book, chapter)) => {
                self.show(Place { book, chapter, verse: None });
                self.listen(None);
            }
            None => {
                let mut n = self.notice;
                n.set(Some(if forward { "This is the last chapter." } else { "This is the first chapter." }.into()));
            }
        }
    }

    /// Read the passage or chapter again at its end, or go on.
    fn toggle_repeat(mut self) {
        let Some(sp) = *self.speaking.peek() else { return };
        self.speaking.set(Some(Speaking { repeat: !sp.repeat, ..sp }));
    }

    /// A button pressed on a headset, a Bluetooth device, the notification,
    /// the lock screen or a car's screen.
    fn media_command(self, c: crate::speech::Command) {
        use crate::speech::Command;
        let speaking = self.speaking.peek().is_some();
        let paused = self.speaking.peek().is_some_and(|s| s.paused);
        match c {
            Command::Play | Command::Toggle if !speaking => self.listen_here(),
            Command::Search(q) if q.is_empty() && !speaking => self.listen_here(),
            Command::Search(q) if q.is_empty() => self.resume_listening(),
            Command::Open(id) => self.listen_at(&id, &id),
            Command::Search(q) => self.listen_at(&spoken_reference(&q), &q),
            Command::Play => self.resume_listening(),
            Command::Pause => self.pause_listening(),
            Command::Toggle if paused => self.resume_listening(),
            Command::Toggle => self.pause_listening(),
            Command::Next => self.listen_step(true),
            Command::Previous => self.listen_step(false),
            Command::Stop => self.stop_listening(),
        }
    }

    /// Play with nothing being read: from the chapter shown, at the verse
    /// where reading aloud stopped here (or the verse shown).
    fn listen_here(self) {
        let here = *self.place.peek();
        let at = self.stopped_at.peek().filter(|p| (p.book.osis, p.chapter) == (here.book.osis, here.chapter));
        self.listen(at.map_or(here.verse, |p| p.verse));
    }

    /// Read aloud from a reference chosen on a car's screen or asked for by
    /// voice (`asked`, as said). One that isn't found is said where it was
    /// asked, never read from somewhere near it.
    fn listen_at(self, reference: &str, asked: &str) {
        let lib = self.lib();
        let fail = |m: String| {
            crate::speech::session(&crate::speech::Session::Error(m.clone()));
            let mut n = self.notice;
            n.set(Some(m));
        };
        match parse_place(reference) {
            Ok(p) if lib.verses(p.book, p.chapter).is_empty() => fail(format!("{} is not in your library.", p.label())),
            Ok(p) => {
                self.go(p);
                self.listen(p.verse);
            }
            Err(_) => fail(format!("Barley didn't find “{asked}”. Ask for a book and chapter, such as John 3.")),
        }
    }

    /// What a car's screen (Android Auto, Gearslip) offers to play: the
    /// place being read, then the chapters left of each reading plan's
    /// next day.
    fn car_list(self) -> Vec<(String, String, String)> {
        let here = *self.place.peek();
        // while reading, the chapter (a car's list isn't redrawn at every
        // verse); stopped, the verse it stopped at
        let speaking = *self.speaking.peek();
        let at = match speaking {
            Some(s) => Some(Place { book: s.book, chapter: s.chapter, verse: None }),
            None => *self.stopped_at.peek(),
        };
        let here = at.filter(|p| (p.book.osis, p.chapter) == (here.book.osis, here.chapter)).unwrap_or(here);
        let id = |b: &barley_core::sheaf_refs::Book, c: u32, v: Option<u32>| match v {
            Some(v) => format!("{}.{c}.{v}", b.osis),
            None => format!("{}.{c}", b.osis),
        };
        let mut items = vec![(id(here.book, here.chapter, here.verse), here.label(), "Continue reading".to_string())];
        if let Ok(p) = &*self.progress.peek() {
            let today = today();
            for (pl, s) in p.started() {
                let Some(d) = p.status(pl, &s, today).next else { continue };
                for ps in &pl.days[d] {
                    for (b, c) in ps.chapters().filter(|&(b, c)| !p.chapter_done(&s, b, c)) {
                        if (b.osis, c) != (here.book.osis, here.chapter) || here.verse.is_some() {
                            items.push((id(b, c, None), format!("{} {c}", b.name), format!("{}, day {}", pl.name, d + 1)));
                        }
                    }
                }
            }
        }
        items.truncate(20);
        items
    }

    /// Media buttons while nothing is read (the reading's own loop takes
    /// them while it reads), and the car's list kept up to date. Only on
    /// Android and in UI tests, where there are such buttons.
    fn watch_media(self) {
        if !crate::speech::has_media_buttons() {
            return;
        }
        spawn(async move {
            let mut sent: Option<Vec<(String, String, String)>> = None;
            loop {
                let list = self.car_list();
                if sent.as_ref() != Some(&list) {
                    crate::speech::browse(&list);
                    sent = Some(list);
                }
                if self.speaking.peek().is_none()
                    && let Some(c) = crate::speech::command()
                {
                    self.media_command(c);
                    continue;
                }
                sleep_ms(1000).await;
            }
        });
    }

    /// Follow the speech: mark the verse being read, go on to the next
    /// chapter at the end (or read again, with Repeat), take the media
    /// buttons, stop when the sleep timer runs out.
    fn watch_speech(self, run: u64) {
        spawn(async move {
            let mut last_verse = None;
            let started = std::time::Instant::now();
            let mut heard = false;
            loop {
                sleep_ms(300).await;
                let Some(sp) = *self.speaking.peek() else { return };
                if sp.run != run {
                    return;
                }
                if let Some(c) = crate::speech::command() {
                    self.media_command(c);
                    continue;
                }
                if sp.until.is_some_and(|(t, _)| std::time::Instant::now() >= t) {
                    self.stop_listening();
                    let mut n = self.notice;
                    n.set(Some("The sleep timer stopped the reading.".into()));
                    return;
                }
                if sp.paused {
                    continue;
                }
                // an engine that takes the text but never starts
                if !heard && started.elapsed() > std::time::Duration::from_secs(15) {
                    self.stop_listening();
                    let mut n = self.notice;
                    n.set(Some("The speech engine isn't speaking. Check it in Android's text-to-speech settings (it may need a voice installed).".into()));
                    return;
                }
                let verse_of = |id: &str| id.rsplit('.').next().and_then(|v| v.parse::<u32>().ok()).filter(|_| !id.starts_with("title:"));
                match crate::speech::state() {
                    crate::speech::State::At(id) => {
                        heard = true;
                        let v = verse_of(&id);
                        if v.is_some() && v != last_verse {
                            last_verse = v;
                            let mut s = self.speaking;
                            let now = Speaking { verse: v, ..sp };
                            s.set(Some(now));
                            tell_session(&self.lib(), &now);
                            let here = *self.place.peek();
                            if *self.view.peek() == View::Reader && (here.book.osis, here.chapter) == (sp.book.osis, sp.chapter) {
                                self.scroll_to_verse(v);
                            }
                        }
                    }
                    crate::speech::State::Done(id) if { heard = true; verse_of(&id) == Some(sp.last) } => {
                        let here = *self.place.peek();
                        let still_here = (here.book.osis, here.chapter) == (sp.book.osis, sp.chapter);
                        match sp.passage {
                            // picked verses: again, or done
                            Some((a, _)) if sp.repeat && still_here => self.listen_passage(Some(a), sp.passage),
                            Some(_) => self.stop_listening(),
                            None if sp.repeat && still_here => self.listen(None),
                            // on to the next chapter, if the reader is still there
                            None => match self.lib().step_chapter(sp.book, sp.chapter, true).filter(|_| still_here) {
                                Some((book, chapter)) => {
                                    self.show(Place { book, chapter, verse: None });
                                    self.listen(None);
                                }
                                None => self.stop_listening(),
                            },
                        }
                        return;
                    }
                    crate::speech::State::Error(e) => {
                        self.stop_listening();
                        let mut n = self.notice;
                        n.set(Some(format!("Reading aloud stopped: {e}")));
                        return;
                    }
                    _ => {}
                }
            }
        });
    }

    /// Read faster or slower, from the verse being read (or, paused, when
    /// it plays again).
    fn listen_rate(mut self, faster: bool) {
        let Some(sp) = *self.speaking.peek() else { return };
        let i = RATES.iter().position(|r| *r == sp.rate).unwrap_or(1);
        let j = if faster { (i + 1).min(RATES.len() - 1) } else { i.saturating_sub(1) };
        self.speaking.set(Some(Speaking { rate: RATES[j], ..sp }));
        if !sp.paused {
            self.listen_passage(sp.verse, sp.passage);
        }
    }

    /// The sleep timer: off, 15, 30, 60 minutes, off…
    fn sleep_timer(mut self) {
        let Some(sp) = *self.speaking.peek() else { return };
        let next = match sp.until.map(|(_, m)| m) {
            None => Some(15),
            Some(15) => Some(30),
            Some(30) => Some(60),
            _ => None,
        };
        self.speaking.set(Some(Speaking { until: next.map(|m| (std::time::Instant::now() + std::time::Duration::from_secs(m as u64 * 60), m)), ..sp }));
    }

    /// Change a setting and save.
    fn set_settings(mut self, s: Settings) {
        let before = self.settings.peek().reminder;
        self.settings.set(s);
        let path = self.store().settings_path();
        self.settings_msg.set(s.save(&path).err().map(|e| format!("Your settings could not be saved: {e}")));
        if s.reminder != before {
            if before.is_none() {
                crate::reminder::ask_permission();
            }
            self.update_reminders(true);
        }
    }

    /// Hand the coming days' reminders to the system, when they are on (or
    /// turn them off, when `changed` says they were just turned off).
    fn update_reminders(mut self, changed: bool) {
        let at = self.settings.peek().reminder;
        if at.is_none() && !changed {
            return;
        }
        let devotionals: Vec<String> = {
            let lib = self.lib();
            (0..lib.books.len()).filter(|&i| lib.is_devotional(i)).map(|i| lib.books[i].title.clone()).collect()
        };
        let days = match &*self.progress.peek() {
            Ok(p) if at.is_some() => barley_core::reminder::reminders(p, &devotionals, today(), crate::reminder::DAYS),
            _ => vec![],
        };
        let dir = self.store().settings_path().parent().map(std::path::Path::to_path_buf).unwrap_or_default();
        if let Err(e) = crate::reminder::apply(at, &days, &dir) {
            self.settings_msg.set(Some(e));
        }
    }

    /// The sync service, started if it isn't running.
    fn sync_service(mut self) -> Result<Rc<barley_sync::Sync>, String> {
        if let Some(s) = self.sync.peek().clone() {
            return Ok(s);
        }
        let s = Rc::new(barley_sync::Sync::start_with(&self.store().sync_path(), &crate::syncdata::device_name(), crate::syncfolder::options(&self.store())).map_err(|e| format!("Sync could not start: {e}"))?);
        self.sync.set(Some(s.clone()));
        self.sync_started();
        Ok(s)
    }

    /// Once the service runs: share this device's data and watch it.
    fn sync_started(self) {
        #[cfg(target_os = "android")]
        let _ = crate::picker::call_activity("setMulticast", Some("on"));
        self.offer_sync_data();
        if let Some(s) = self.sync.peek().as_ref() {
            s.sync_now();
        }
        let mut g = self.sync_gen;
        let gen_now = *g.peek() + 1;
        g.set(gen_now);
        spawn(async move {
            loop {
                if *self.sync_gen.peek() != gen_now {
                    return;
                }
                let Some(s) = self.sync.peek().clone() else { return };
                let mut status = self.sync_status;
                let now = s.status();
                if *status.peek() != now {
                    status.set(now);
                }
                self.take_synced(&s);
                let mut dirty = self.sync_dirty;
                if dirty.peek().is_some_and(|t| t.elapsed() > std::time::Duration::from_secs(3)) {
                    dirty.set(None);
                    self.offer_sync_data();
                    s.sync_now();
                }
                sleep_ms(1000).await;
            }
        });
    }

    /// What this device shares: its notes and its reading progress.
    fn offer_sync_data(self) {
        let Some(s) = self.sync.peek().clone() else { return };
        let notes = self.notes.peek();
        let progress = self.progress.peek();
        s.set_local(crate::syncdata::payload(notes.as_ref().ok(), progress.as_ref().ok()));
    }

    /// Merge what other devices sent.
    fn take_synced(mut self, s: &barley_sync::Sync) {
        for r in s.take_received() {
            let mut notes = self.notes.peek().clone().ok();
            let mut progress = self.progress.peek().clone().ok();
            let c = crate::syncdata::merge(&r.data, notes.as_mut(), progress.as_mut());
            if c.notes_changed()
                && let Some(n) = notes
            {
                self.notes.set(Ok(n));
            }
            if c.progress > 0
                && let Some(p) = progress
            {
                self.progress.set(Ok(p));
            }
            if let Some(e) = c.errors.first() {
                self.sync_msg.set(Some(Err(format!("From {}: {e}", r.from))));
            }
            let said = c.describe();
            if !said.is_empty() {
                self.notice.set(Some(format!("From {}: {}", r.from, said.join(", "))));
            }
        }
    }

    fn sync_invite(mut self) {
        let r = self.sync_service().and_then(|s| s.invite().map_err(|e| e.to_string()));
        self.sync_msg.set(r.err().map(Err));
        self.refresh_sync_status();
    }

    fn sync_cancel_invite(self) {
        if let Some(s) = self.sync.peek().as_ref() {
            s.cancel_invite();
        }
        self.refresh_sync_status();
    }

    fn sync_join(mut self) {
        let text = self.join_text.peek().clone();
        let r = self.sync_service().and_then(|s| s.join(&text).map_err(|e| e.to_string()));
        self.sync_msg.set(r.err().map(Err));
        self.refresh_sync_status();
    }

    fn sync_paste(mut self) {
        #[cfg(target_os = "android")]
        match crate::picker::call_activity_string("pasteText") {
            Ok(t) if !t.trim().is_empty() => self.join_text.set(t),
            _ => self.sync_msg.set(Some(Err("The clipboard has no text. Copy the invitation on the other device first.".into()))),
        }
        #[cfg(not(target_os = "android"))]
        self.sync_msg.set(Some(Err("Paste into the field with Ctrl+V.".into())));
    }

    fn sync_now(self) {
        self.offer_sync_data();
        if let Some(s) = self.sync.peek().as_ref() {
            s.sync_now();
        }
        self.refresh_sync_status();
    }

    fn sync_remove_device(mut self, id: &str) {
        if let Some(s) = self.sync.peek().as_ref()
            && let Err(e) = s.remove(id)
        {
            self.sync_msg.set(Some(Err(format!("The device was not removed: {e}"))));
        }
        self.sync_remove.set(None);
        self.refresh_sync_status();
    }

    fn sync_leave(mut self) {
        let r = match self.sync.peek().as_ref() {
            Some(s) => s.leave().map_err(|e| e.to_string()),
            None => Ok(()),
        };
        self.sync_leave.set(false);
        match r {
            Ok(()) => {
                self.sync.set(None);
                self.sync_status.set(Default::default());
                self.sync_msg.set(Some(Ok("This device no longer syncs.".into())));
                #[cfg(target_os = "android")]
                let _ = crate::picker::call_activity("setMulticast", Some("off"));
            }
            Err(e) => self.sync_msg.set(Some(Err(format!("Could not stop syncing: {e}")))),
        }
    }

    /// Change how other networks are reached; a running service starts again.
    fn set_relay(mut self, relay: barley_sync::Relay) {
        if let Err(e) = relay.check() {
            self.sync_msg.set(Some(Err(e.to_string())));
            return;
        }
        let running = self.sync.peek().clone();
        let r = match &running {
            Some(s) => s.set_relay(relay.clone()).map_err(|e| e.to_string()),
            None => barley_sync::state::State::load(&self.store().sync_path(), &crate::syncdata::device_name())
                .and_then(|mut st| {
                    st.relay = relay.clone();
                    st.save()
                })
                .map_err(|e| e.to_string()),
        };
        if let Err(e) = r {
            self.sync_msg.set(Some(Err(format!("The setting was not saved: {e}"))));
            return;
        }
        self.relay_own.set(false);
        self.sync_msg.set(Some(Ok(match relay {
            barley_sync::Relay::Off => "Sync now stays on the same network.".into(),
            barley_sync::Relay::Public => "Sync can now use the public relay when devices are on different networks.".into(),
            barley_sync::Relay::Own { .. } => "Sync can now use your relay when devices are on different networks.".into(),
        })));
        if running.is_some() {
            self.sync.set(None);
            drop(running);
            if let Err(e) = self.sync_service() {
                self.sync_msg.set(Some(Err(e)));
            }
        }
        self.refresh_sync_status();
    }

    /// Choose a folder to sync through (the system's picker on Android).
    fn choose_sync_folder(self) {
        #[cfg(not(target_os = "android"))]
        off_thread(crate::picker::pick_sync_folder_blocking, move |p| {
            if let Some(p) = p {
                self.set_sync_folder(Some(p.display().to_string()));
            }
        });
        #[cfg(target_os = "android")]
        if let Err(e) = crate::picker::call_activity("pickSyncFolder", None) {
            let mut m = self.sync_msg;
            m.set(Some(Err(format!("The folder picker could not be opened: {e}"))));
        }
    }

    fn set_sync_folder(mut self, folder: Option<String>) {
        let r = match self.sync.peek().as_ref() {
            Some(s) => s.set_folder(folder.clone()).map_err(|e| e.to_string()),
            None => Err("set up sync with another device first".into()),
        };
        self.sync_msg.set(Some(match r {
            Ok(()) if folder.is_some() => Ok("Barley now syncs through the folder too.".into()),
            Ok(()) => Ok("Barley no longer syncs through the folder.".into()),
            Err(e) => Err(format!("The folder can't be used: {e}")),
        }));
        self.refresh_sync_status();
    }

    fn set_sync_background(mut self, on: bool) {
        if let Some(s) = self.sync.peek().as_ref()
            && let Err(e) = s.set_background(on)
        {
            self.sync_msg.set(Some(Err(format!("The setting was not saved: {e}"))));
        }
        self.refresh_sync_status();
    }

    /// The relay setting, from the running service or the saved state.
    fn relay_setting(self) -> barley_sync::Relay {
        match self.sync.peek().as_ref() {
            Some(s) => s.status().relay_setting,
            None => barley_sync::state::State::load(&self.store().sync_path(), "").map(|st| st.relay).unwrap_or_default(),
        }
    }

    fn refresh_sync_status(mut self) {
        if let Some(s) = self.sync.peek().clone() {
            self.sync_status.set(s.status());
        }
    }

    /// Change the reading progress and save it.
    fn change_progress(mut self, f: impl FnOnce(&mut Progress)) {
        let r = match &mut *self.progress.write() {
            Ok(p) => {
                f(p);
                p.save().map_err(|e| e.to_string())
            }
            Err(_) => Err("your reading progress file could not be read, so it is left as it is".into()),
        };
        if let Err(e) = r {
            self.notice.set(Some(format!("Reading progress not saved: {e}")));
        }
        self.update_reminders(false);
    }

    /// Put a label on the picked verses or take it off (`Some`), or take
    /// every label off them (`None`).
    fn label_picked(mut self, label: Option<String>) {
        let Some((a, b)) = *self.picked.peek() else { return };
        let place = *self.place.peek();
        let r = match &mut *self.notes.write() {
            Ok(n) => match &label {
                Some(l) => n.toggle_label(Anchor::verses(place.book, place.chapter, a, b), l).map_err(|e| e.to_string()),
                None => n.clear_labels(place.book, place.chapter, a, b).map(|_| ()).map_err(|e| e.to_string()),
            },
            Err(_) => Err("your notes file could not be read, so labels can't be saved".into()),
        };
        self.hl_menu.set(false);
        match r {
            // unpicked, so the colour shows
            Ok(()) => self.picked.set(None),
            Err(e) => self.notice.set(Some(format!("Labelling failed: {e}"))),
        }
    }

    /// Save the label being edited.
    fn save_label(mut self) {
        let Some(ed) = self.label_edit.peek().clone() else { return };
        let r = match &mut *self.notes.write() {
            Err(e) => Err(e.clone()),
            Ok(n) => match &ed.id {
                None => n.add_label(&ed.name, &ed.colour, ed.style).map(|_| ()),
                Some(id) => n.update_label(id, &ed.name, &ed.colour, ed.style),
            }
            .map_err(|e| e.to_string()),
        };
        match r {
            Ok(()) => self.label_edit.set(None),
            Err(e) => self.notes_msg.set(Some(Err(format!("The label was not saved: {e}")))),
        }
    }

    /// Delete the label being edited (and, if asked, the bookmarks left with nothing).
    fn delete_label(mut self, bookmarks_too: bool) {
        let Some(LabelEdit { id: Some(id), .. }) = self.label_edit.peek().clone() else { return };
        let r = match &mut *self.notes.write() {
            Err(e) => Err(e.clone()),
            Ok(n) => n.delete_label(&id, bookmarks_too).map_err(|e| e.to_string()),
        };
        match r {
            Ok(_) => self.label_edit.set(None),
            Err(e) => self.notes_msg.set(Some(Err(format!("The label was not deleted: {e}")))),
        }
    }

    fn move_label(self, id: &str, by: i32) {
        let mut notes = self.notes;
        if let Ok(n) = &mut *notes.write()
            && let Err(e) = n.move_label(id, by)
        {
            let mut m = self.notes_msg;
            m.set(Some(Err(format!("The labels were not saved: {e}"))));
        }
    }

    /// The picked verses' text in every shown column.
    fn picked_text(&self) -> Option<(String, String)> {
        let (a, b) = (*self.picked.peek())?;
        let lib = self.lib();
        let ch = self.chapter.peek().as_ref().ok()?.clone();
        let vis = self.visible.peek();
        let cols: Vec<usize> = self.order().into_iter().filter(|&i| vis.get(i).copied().unwrap_or(true)).collect();
        let text = ch.copy_text(&lib, a, b, &cols);
        let label = Anchor::verses(ch.book, ch.chapter, a, b).label();
        (!text.is_empty()).then_some((label, text))
    }

    fn copy_picked(mut self) {
        let Some((label, text)) = self.picked_text() else {
            self.notice.set(Some("No text to copy in the shown columns.".into()));
            return;
        };
        match crate::share::copy(text) {
            Ok(()) => {
                self.notice.set(Some(format!("Copied {label}.")));
                self.picked.set(None);
            }
            Err(e) => self.message.set(Some(format!("Could not copy: {e}"))),
        }
    }

    fn share_picked(mut self) {
        if let Some((_, text)) = self.picked_text()
            && let Err(e) = crate::share::share(text)
        {
            self.message.set(Some(format!("Could not share: {e}")));
        }
    }

    /// Start a note on the picked verses.
    fn new_note(mut self) {
        let Some((a, b)) = *self.picked.peek() else { return };
        let p = *self.place.peek();
        if let Err(e) = &*self.notes.peek() {
            self.message.set(Some(format!("Notes can't be saved: {e}")));
            return;
        }
        self.close_study();
        self.editing.set(Some(Edit { id: None, anchor: Anchor::verses(p.book, p.chapter, a, b), text: String::new(), labels: vec![], initial: String::new(), confirm_delete: false }));
        self.picked.set(None);
    }

    /// Run a change on the notes and report a failure; None if it failed.
    fn with_notes<T>(mut self, f: impl FnOnce(&mut Notes) -> barley_core::Result<T>) -> Option<T> {
        let r = match &mut *self.notes.write() {
            Ok(n) => f(n).map_err(|e| e.to_string()),
            Err(e) => Err(format!("your notes file could not be read, so nothing is saved: {e}")),
        };
        match r {
            Ok(v) => Some(v),
            Err(e) => {
                self.message.set(Some(format!("Not saved: {e}")));
                None
            }
        }
    }

    /// Open a note in its tab, to read or to write.
    fn open_note_tab(mut self, note: &str, write: bool) {
        let tab = note_tab_id(note);
        // (asked for from a work pane's open list)
        let to = *self.note_to.peek();
        if to.is_some() {
            self.note_to.set(None);
        }
        if !self.tabs.peek().contains(&tab) && self.tab_home(&tab).is_none() && self.tabs.peek().len() >= barley_core::reading::MAX_TABS {
            self.message.set(Some(format!("Close a tab to open this note: at most {} can be open.", barley_core::reading::MAX_TABS)));
            return;
        }
        if self.note_draft.peek().as_ref().is_some_and(|d| d.id != note) {
            self.finish_note();
        }
        self.moving.set(None);
        self.view.set(View::Reader);
        self.open_tab(&tab);
        if let Some(k) = to {
            self.move_to_pane(&tab, Some(k));
        }
        if write {
            let Some(n) = self.notes.peek().as_ref().ok().and_then(|x| x.get(note).cloned()) else { return };
            self.note_draft.set(Some(NoteDraft { id: n.id.clone(), title: n.title.clone(), text: n.text.clone(), initial: n.text.clone(), changes: 0, saved: 0, confirm_delete: false, rev: 0, auto_title: String::new() }));
        }
    }

    /// A new note of its own, in a notebook, opened to write.
    fn new_own_note(mut self, notebook: &str) {
        // a journal's notes are titled with the day
        let journal = self.notes.peek().as_ref().ok().and_then(|n| n.notebook(notebook)).is_some_and(|b| b.journal);
        let title = if journal { barley_core::plans::day_label(today()) } else { String::new() };
        if let Some(id) = self.with_notes(|n| n.add_note(&title, "", notebook)) {
            self.open_note_tab(&id, true);
            if let Some(d) = self.note_draft.write().as_mut() {
                d.auto_title = title;
            }
        }
    }

    /// Add a passage's text (from the first Bible shown that has it) to
    /// the end of the note being written.
    fn insert_passage(mut self, a: &Anchor) {
        let (Some((b, c, v1)), Some((b2, c2, v2))) = (barley_core::split_ref(&a.start), barley_core::split_ref(&a.end)) else { return };
        if (b.osis, c) != (b2.osis, c2) {
            self.message.set(Some(format!("{} runs across chapters; only a passage within one chapter can be put in a note.", a.label())));
            return;
        }
        let lib = self.lib();
        let ch = match lib.chapter(b, c) {
            Ok(ch) => ch,
            Err(e) => return self.message.set(Some(e.to_string())),
        };
        let vis = self.visible.peek().clone();
        let Some(col) = self.order().into_iter().filter(|&i| vis.get(i).copied().unwrap_or(true)).find(|&i| ch.verses_text(i, v1, v2).is_some()) else {
            self.message.set(Some(format!("None of the Bibles shown has {}.", a.label())));
            return;
        };
        let text = ch.copy_text(&lib, v1, v2, &[col]);
        if let Some(d) = self.note_draft.write().as_mut() {
            let new = if d.text.trim().is_empty() { text } else { format!("{}\n\n{text}", d.text.trim_end()) };
            d.text = new.clone();
            d.initial = new;
            d.rev += 1;
            d.changes += 1;
        }
        self.save_note_draft();
    }

    /// Open a note found somewhere: one of its own in its tab, one on
    /// verses at those verses.
    fn open_any_note(self, id: &str) {
        let Some(n) = self.notes.peek().as_ref().ok().and_then(|n| n.get(id).cloned()) else { return };
        match n.anchor.as_ref().and_then(|a| a.place()) {
            Some(p) => self.go_to_bible(p),
            None => self.open_note_tab(&n.id, false),
        }
    }

    /// Make a notebook a journal (dated notes) or an ordinary one again.
    fn set_journal(self, id: &str, on: bool) {
        self.with_notes(|n| n.set_journal(id, on));
    }

    /// The day a note was written, for Markdown.
    fn written(t: u64) -> Option<String> {
        Some(barley_core::plans::day_label(barley_core::plans::day_number(t as i64, utc_offset(t as i64))))
    }

    /// Save a notebook as a Markdown file where the user chooses.
    fn export_notebook(mut self, id: &str) {
        let r = match &*self.notes.peek() {
            Ok(n) => n.markdown(id, Self::written).map(|md| (barley_core::notes::markdown_name(&n.notebook(id).map(|b| b.name.clone()).unwrap_or_default()), md)).map_err(|e| e.to_string()),
            Err(_) => Err("your notes file could not be read".to_string()),
        };
        match r {
            Ok((file, md)) => self.save_markdown(file, md),
            Err(e) => self.message.set(Some(format!("Exporting failed: {e}"))),
        }
    }

    /// One note as Markdown.
    fn note_markdown(mut self, id: &str) -> Option<(String, String)> {
        let r = match &*self.notes.peek() {
            Ok(n) => n.note_markdown(id, Self::written).map(|md| (barley_core::notes::markdown_name(&n.get(id).map(|x| x.display_title()).unwrap_or_default()), md)).map_err(|e| e.to_string()),
            Err(_) => Err("your notes file could not be read".to_string()),
        };
        r.map_err(|e| self.message.set(Some(format!("Exporting failed: {e}")))).ok()
    }

    /// Save one note as a Markdown file where the user chooses.
    fn export_note(self, id: &str) {
        if let Some((file, md)) = self.note_markdown(id) {
            self.save_markdown(file, md);
        }
    }

    /// Copy one note (as Markdown) to the clipboard.
    fn copy_note(mut self, id: &str) {
        let Some((_, md)) = self.note_markdown(id) else { return };
        match crate::share::copy(md) {
            Ok(()) => self.notice.set(Some("Copied the note.".into())),
            Err(e) => self.message.set(Some(format!("Could not copy: {e}"))),
        }
    }

    /// Share one note (as Markdown) with another app.
    fn share_note(mut self, id: &str) {
        let Some((_, md)) = self.note_markdown(id) else { return };
        if let Err(e) = crate::share::share(md) {
            self.message.set(Some(format!("Could not share: {e}")));
        }
    }

    /// Save Markdown as `file` where the user chooses.
    fn save_markdown(mut self, file: String, md: String) {
        #[cfg(not(target_os = "android"))]
        off_thread(
            move || crate::picker::save_markdown_blocking(&file).map(|p| std::fs::write(&p, md.as_bytes()).map(|_| p).map_err(|e| e.to_string())),
            move |r| match r {
                None => {}
                Some(Ok(p)) => self.notice.set(Some(format!("Saved {}.", p.display()))),
                Some(Err(e)) => self.message.set(Some(format!("Exporting failed: {e}"))),
            },
        );
        #[cfg(target_os = "android")]
        {
            let out = self.store().inbox_dir().with_file_name("outbox");
            let path = out.join(&file);
            let r = std::fs::create_dir_all(&out).and_then(|_| std::fs::write(&path, md.as_bytes())).map_err(|e| e.to_string()).and_then(|_| crate::picker::export_file(&path));
            if let Err(e) = r {
                self.message.set(Some(format!("Exporting failed: {e}")));
            }
        }
    }

    /// The Notes screen: the notebooks, or one opened.
    fn open_notebooks(mut self, open: Option<String>) {
        self.close_overlays();
        self.notebook_open.set(open);
        self.notes_query.set(String::new());
        self.notes_filter.set(None);
        self.notebook_name.set(None);
        self.notebook_delete.set(false);
        self.moving.set(None);
        self.view.set(View::Notes);
        self.scroll_to_verse(None);
    }

    /// The note being written changed: saved once the typing pauses.
    fn note_changed(mut self, title: Option<String>, text: Option<String>) {
        let mine = {
            let mut d = self.note_draft.write();
            let Some(d) = d.as_mut() else { return };
            if let Some(t) = title {
                d.title = t;
            }
            if let Some(t) = text {
                d.text = t;
            }
            d.changes += 1;
            d.changes
        };
        spawn(async move {
            sleep_ms(700).await;
            if self.note_draft.peek().as_ref().is_some_and(|d| d.changes == mine) {
                self.save_note_draft();
            }
        });
    }

    fn save_note_draft(mut self) {
        let Some(d) = self.note_draft.peek().clone() else { return };
        if d.saved == d.changes {
            return;
        }
        if self.with_notes(|n| n.update_note(&d.id, &d.title, &d.text)).is_some()
            && let Some(x) = self.note_draft.write().as_mut()
        {
            x.saved = d.changes;
        }
    }

    /// Done writing: save, and show the note. A note left with no title,
    /// no text and no passages is not kept.
    fn finish_note(mut self) {
        self.save_note_draft();
        let Some(d) = self.note_draft.peek().clone() else { return };
        self.note_draft.set(None);
        self.passage_text.set(String::new());
        let linked = self.notes.peek().as_ref().ok().and_then(|n| n.get(&d.id)).is_some_and(|n| !n.links.is_empty());
        let untitled = d.title.trim().is_empty() || d.title == d.auto_title;
        if untitled && d.text.trim().is_empty() && !linked && self.with_notes(|n| n.delete(&d.id)).is_some() {
            let tab = note_tab_id(&d.id);
            self.tabs.write().retain(|t| *t != tab);
            if self.book_view.peek().as_deref() == Some(tab.as_str()) {
                self.book_view.set(None);
                self.active_tab.set(None);
            }
        }
    }

    /// Delete the note being written (asked first), and close its tab.
    fn delete_own_note(mut self, id: &str) {
        if self.with_notes(|n| n.delete(id)).is_some() {
            self.note_draft.set(None);
            self.close_tab(&note_tab_id(id));
            self.notice.set(Some("Note deleted.".into()));
        }
    }

    /// Put a note, highlight or bookmark in another notebook.
    fn move_to_notebook(mut self, id: &str, notebook: &str) {
        self.save_note_draft();
        self.with_notes(|n| n.set_notebook(id, notebook));
        self.moving.set(None);
    }

    /// Make the notebook being named, or rename it.
    fn save_notebook_name(mut self) {
        let Some((id, name)) = self.notebook_name.peek().clone() else { return };
        let done = match &id {
            Some(id) => self.with_notes(|n| n.rename_notebook(id, &name)).map(|_| id.clone()),
            None => self.with_notes(|n| n.add_notebook(&name)),
        };
        if let Some(id) = done {
            self.notebook_name.set(None);
            self.notebook_open.set(Some(id));
        }
    }

    fn delete_notebook(mut self, id: &str, contents_too: bool) {
        if let Some(count) = self.with_notes(|n| n.delete_notebook(id, contents_too)) {
            self.notebook_delete.set(false);
            self.notebook_open.set(None);
            let what = if contents_too { "deleted" } else { "moved to their usual notebooks" };
            self.notice.set(Some(format!("Notebook deleted; {count} items {what}.")));
        }
    }

    /// Bookmark the verses picked, or take their bookmark off.
    fn toggle_bookmark(mut self) {
        let Some((a, b)) = *self.picked.peek() else { return };
        let p = *self.place.peek();
        let anchor = Anchor::verses(p.book, p.chapter, a, b);
        let label = anchor.label();
        if let Some(on) = self.with_notes(|n| n.toggle_bookmark(anchor)) {
            self.picked.set(None);
            self.notice.set(Some(if on { format!("Bookmarked {label}.") } else { format!("Bookmark removed from {label}.") }));
        }
    }

    /// The notebook new notes of their own go to: the active one, else
    /// Quick notes.
    fn collect_notebook(self) -> String {
        self.notes.peek().as_ref().ok().and_then(|n| n.active.clone().filter(|a| n.notebook(a).is_some())).unwrap_or_else(|| barley_core::QUICK_NOTES.to_string())
    }

    /// Make a notebook the active one (None: stop), where new notes,
    /// verse notes, highlights and bookmarks go on this device.
    fn set_active_notebook(mut self, id: Option<String>) {
        let name = match (&mut *self.notes.write(), &id) {
            (Ok(n), Some(i)) => {
                let name = n.notebook(i).map(|b| b.name.clone());
                n.active = name.as_ref().map(|_| i.clone());
                name
            }
            (Ok(n), None) => {
                n.active = None;
                None
            }
            (Err(_), _) => return,
        };
        self.notice.set(Some(match name {
            Some(b) => format!("New notes, highlights and bookmarks go to {b}."),
            None => "New notes, highlights and bookmarks go to their usual notebooks.".into(),
        }));
    }

    /// "Your notes" on the picked verses: the notes linked to them or
    /// naming them, and notes to link them to.
    fn open_about(mut self) {
        let Some((a, b)) = *self.picked.peek() else { return };
        let p = *self.place.peek();
        self.close_study();
        self.commentary.set(None);
        self.guide.set(None);
        self.link_filter.set(String::new());
        self.about.set(Some(Anchor::verses(p.book, p.chapter, a, b)));
        self.picked.set(None);
    }

    /// The picked verses in every Bible installed, or (`full`) the whole
    /// Passage Guide to them, in the side panel.
    fn open_guide(mut self, full: bool) {
        let Some((a, b)) = *self.picked.peek() else { return };
        let p = *self.place.peek();
        self.show_guide(p, (a, b), full);
        self.picked.set(None);
    }

    fn show_guide(mut self, p: Place, (a, b): (u32, u32), full: bool) {
        let passage = Anchor::verses(p.book, p.chapter, a, b);
        let lib = self.lib();
        let loaded = self.chapter.peek().as_ref().ok().filter(|ch| (ch.book.osis, ch.chapter) == (p.book.osis, p.chapter)).cloned();
        let guide = match loaded {
            Some(ch) => Ok(ch),
            None => lib.chapter(p.book, p.chapter).map(Rc::new).map_err(|e| e.to_string()),
        }
        .and_then(|ch| if full { lib.passage_guide(&ch, a, b).map_err(|e| e.to_string()) } else { Ok(barley_core::Guide { compare: lib.compare(&ch, a, b), ..Default::default() }) });
        self.close_study();
        self.commentary.set(None);
        self.guide.set(Some(GuidePanel { passage, place: p, verses: (a, b), full, guide: guide.map(Rc::new) }));
    }

    /// From the Passage Guide: "Your notes" on its verses.
    fn guide_notes(mut self, g: &GuidePanel) {
        self.guide.set(None);
        self.link_filter.set(String::new());
        self.about.set(Some(g.passage.clone()));
    }

    /// From the Passage Guide: the commentaries' entries on its verses, and
    /// what cites them, in the commentary panel.
    fn guide_commentary(mut self, g: &GuidePanel) {
        let (p, (a, b)) = (g.place, g.verses);
        let lib = self.lib();
        match lib.commentary_on(p.book, p.chapter, a, b) {
            Ok(hits) => {
                self.open_entries(g.passage.label(), hits.into_iter().map(TextEntry::Commentary).collect());
                let cited = lib.cited_in(p.book, p.chapter, a, b).unwrap_or_default();
                if let Some(c) = &mut *self.commentary.write() {
                    c.cited = cited.into_iter().map(|g| (g, None)).collect();
                }
            }
            Err(e) => self.message.set(Some(e.to_string())),
        }
    }

    /// Link the passage of "Your notes" to a note, or, if the note is
    /// linked to it (or to a passage sharing a verse with it), unlink that.
    fn toggle_about_link(mut self, note: &str) {
        let Some(a) = self.about.peek().clone() else { return };
        let linked: Vec<Anchor> = self.notes.peek().as_ref().ok().and_then(|n| n.get(note)).map(|n| n.links.iter().filter(|l| l.overlaps(&a)).cloned().collect()).unwrap_or_default();
        let done = if linked.is_empty() { vec![a] } else { linked.clone() };
        let labels = done.iter().map(Anchor::label).collect::<Vec<_>>().join(", ");
        if self.with_notes(|n| done.into_iter().try_for_each(|l| n.toggle_link(note, l))).is_some() {
            self.notice.set(Some(if linked.is_empty() { format!("{labels} linked.") } else { format!("{labels} unlinked.") }));
        }
    }

    /// A new note linked to the passage of "Your notes", opened to write.
    fn new_linked_note(mut self) {
        let Some(a) = self.about.peek().clone() else { return };
        let nb = self.collect_notebook();
        if let Some(id) = self.with_notes(|n| {
            let id = n.add_note("", "", &nb)?;
            n.toggle_link(&id, a)?;
            Ok(id)
        }) {
            self.about.set(None);
            self.open_note_tab(&id, true);
        }
    }

    /// Link the passages typed in a note's Passages line.
    fn link_typed_passages(mut self, note: &str) {
        let text = self.passage_text.peek().trim().to_string();
        if text.is_empty() {
            return;
        }
        let found = barley_core::mentioned(&text);
        if found.is_empty() {
            self.message.set(Some(format!("“{text}” is not a passage Barley can read: write it like Romans 8:28–30.")));
            return;
        }
        let have: Vec<Anchor> = self.notes.peek().as_ref().ok().and_then(|n| n.get(note)).map(|n| n.links.clone()).unwrap_or_default();
        let new: Vec<Anchor> = found.into_iter().filter(|a| !have.contains(a)).collect();
        if self.with_notes(|n| new.into_iter().try_for_each(|a| n.toggle_link(note, a))).is_some() {
            self.passage_text.set(String::new());
        }
    }

    fn edit_note(mut self, n: &Note) {
        // a note of its own is written in its tab
        let Some(anchor) = n.anchor.clone() else { return self.open_note_tab(&n.id, true) };
        self.close_study();
        self.editing.set(Some(Edit { id: Some(n.id.clone()), anchor, text: n.text.clone(), labels: n.labels.clone(), initial: n.text.clone(), confirm_delete: false }));
    }

    fn save_note(mut self) {
        let Some(ed) = self.editing.peek().clone() else { return };
        let r = match &mut *self.notes.write() {
            Err(e) => Err(e.clone()),
            Ok(notes) => match &ed.id {
                // an empty new note is simply not kept
                None if ed.text.trim().is_empty() && ed.labels.is_empty() => Ok(()),
                None => notes.add_with(ed.anchor.clone(), &ed.text, ed.labels.clone()).map(|_| ()).map_err(|e| e.to_string()),
                Some(id) => notes.update(id, &ed.text).and_then(|_| notes.set_labels(id, ed.labels.clone())).map_err(|e| e.to_string()),
            },
        };
        match r {
            Ok(()) => self.editing.set(None),
            Err(e) => self.message.set(Some(format!("The note was not saved: {e}"))),
        }
    }

    fn delete_note(mut self) {
        let Some(Edit { id: Some(id), .. }) = self.editing.peek().clone() else { return };
        let r = match &mut *self.notes.write() {
            Err(e) => Err(e.clone()),
            Ok(notes) => notes.delete(&id).map_err(|e| e.to_string()),
        };
        match r {
            Ok(()) => self.editing.set(None),
            Err(e) => self.message.set(Some(format!("The note was not deleted: {e}"))),
        }
    }

    fn search(mut self, s: &str) {
        let Some(q) = Query::parse_as(s, *self.search_mode.peek()) else { return };
        if q.verse_query().is_some_and(|v| !v.looks_for_something()) {
            self.message.set(Some("Search needs a word to look for, not only words to leave out (-word).".into()));
            return;
        }
        self.search_text.set(s.to_string());
        let mut r = barley_core::Reading { searches: self.searches.peek().clone(), ..Default::default() };
        r.searched(s);
        self.searches.set(r.searches);
        let opts = SearchOptions {
            scope: *self.search_scope.peek(),
            entries: self.search_shown.peek().then(|| self.visible.peek().iter().enumerate().filter(|(_, v)| **v).map(|(i, _)| i).collect()),
        };
        self.results.set(Some(self.lib().search_in(&q, &opts, 300).map(Rc::new).map_err(|e| e.to_string())));
        self.text_hits.write().clear();
        match self.lib().search_texts(&q) {
            Ok(t) => self.texts.set(t),
            Err(e) => {
                self.texts.set(vec![]);
                self.fail(format!("Commentaries and dictionaries could not be searched: {e}"));
            }
        }
        self.view.set(View::Reader);
        self.scroll_to_verse(None);
    }
}

fn problem_lines(p: &[Problem]) -> Vec<String> {
    p.iter().map(|p| format!("{}: {}", p.path.display(), p.error)).collect()
}

struct Loaded {
    lib: Rc<Library>,
    problems: Vec<Problem>,
}

fn load(dir: &std::path::Path) -> Result<Loaded, String> {
    if !dir.is_dir() {
        std::fs::create_dir_all(dir).map_err(|e| format!("The library folder {} could not be created: {e}", dir.display()))?;
    }
    // the inbox is where packs can be dropped; failure here is not fatal
    let store = Store::for_library(dir);
    let _ = store.ensure_dirs();
    // first run: the full-text index (SPEC §8); problems are shown, not fatal
    let mut problems = barley_core::ensure_search_index(dir).map_err(|e| e.to_string())?;
    // first run: the project's root key and library (none until they exist)
    if let Err(e) = store.ensure_defaults() {
        problems.push(Problem { path: store.trust_path(), error: format!("the default trust store could not be set up: {e}") });
    }
    let (lib, more) = Library::open_dir(dir).map_err(|e| e.to_string())?;
    problems.extend(more);
    Ok(Loaded { lib: Rc::new(lib), problems })
}

#[allow(non_snake_case)]
pub fn App(props: AppProps) -> Element {
    let loaded = use_hook(|| Rc::new(load(&props.library_dir)));
    match &*loaded {
        Err(e) => rsx! {
            style { {CSS} }
            div { class: "onboard",
                h1 { "Barley" }
                p { "{e}" }
                p { "Start Barley with --library <folder> to use another folder." }
            }
        },
        Ok(l) => rsx! {
            Reader {
                lib: LibHandle(l.lib.clone()),
                library_dir: props.library_dir.clone(),
                problems: problem_lines(&l.problems),
                start: props.start.clone(),
            }
        },
    }
}

/// The library, compared by identity so it can be a component prop.
#[derive(Clone)]
pub struct LibHandle(Rc<Library>);
impl PartialEq for LibHandle {
    fn eq(&self, o: &Self) -> bool {
        Rc::ptr_eq(&self.0, &o.0)
    }
}

fn first_place(lib: &Library) -> Place {
    // the first chapter the library has (Genesis 1 for a whole Bible)
    let book = lib.books().first().copied().unwrap_or(&barley_core::sheaf_refs::BOOKS[0]);
    Place { book, chapter: lib.chapters(book).first().copied().unwrap_or(1), verse: None }
}

#[component]
fn Reader(lib: LibHandle, library_dir: PathBuf, problems: Vec<String>, start: Start) -> Element {
    let init = use_hook(|| {
        let l = &lib.0;
        let mut message = None;
        // where the reader left off, unless told where to start
        let reading = match barley_core::Reading::load(&Store::for_library(&library_dir).reading_path()) {
            Ok(r) => r,
            Err(e) => {
                message = Some(format!("Barley could not read where you left off, so it starts afresh: {e}"));
                Default::default()
            }
        };
        let resumed = reading.place.filter(|p| !l.verses(p.book, p.chapter).is_empty());
        let place = match start.place.as_deref().map(parse_place) {
            Some(Ok(p)) if !l.verses(p.book, p.chapter).is_empty() => p,
            Some(Ok(p)) => {
                message = Some(format!("{} is not in any resource in your library", p.label()));
                first_place(l)
            }
            Some(Err(e)) => {
                message = Some(e.to_string());
                first_place(l)
            }
            None => resumed.unwrap_or_else(|| first_place(l)),
        };
        let chapter = l.chapter(place.book, place.chapter).map(Rc::new).map_err(|e| e.to_string());
        let mut visible: Vec<bool> = if start.hide.is_empty() {
            l.entries.iter().map(|e| !reading.hidden.contains(&e.id)).collect()
        } else {
            l.entries.iter().map(|e| !start.hide.contains(&e.abbrev)).collect()
        };
        // the tabs open, in their order; only open tabs are shown
        let mut reading = reading;
        reading.panes = panes_for(l, &reading.panes);
        reading.tabs = tabs_for(l, &reading.tabs, &mut visible, &reading.panes);
        // a word given as (abbrev, tid)
        let selected = start.word.as_ref().and_then(|(ab, tid)| {
            let i = l.entries.iter().position(|e| &e.abbrev == ab)?;
            l.entries[i].res.pos_of_tid(tid).ok().map(|pos| WordKey { entry: i, pos })
        });
        let study = selected.map(|k| l.study(k).map(Rc::new).map_err(|e| e.to_string()));
        let results = start.search.as_deref().and_then(Query::parse).map(|q| l.search(&q, 300).map(Rc::new).map_err(|e| e.to_string()));
        let texts = start.search.as_deref().and_then(Query::parse).and_then(|q| l.search_texts(&q).ok()).unwrap_or_default();
        (place, chapter, visible, selected, study, results, message, texts, reading)
    });
    // sync starts with the app once it is set up
    let sync_started = use_hook(|| {
        let path = Store::for_library(&library_dir).sync_path();
        match barley_sync::state::State::load(&path, "") {
            Ok(st) if st.group.is_some() => match barley_sync::Sync::start_with(&path, &crate::syncdata::device_name(), crate::syncfolder::options(&Store::for_library(&library_dir))) {
                Ok(s) => (Some(Rc::new(s)), None),
                Err(e) => (None, Some(format!("Sync could not start: {e}"))),
            },
            Ok(_) => (None, None),
            Err(e) => (None, Some(format!("Sync could not start: {e}"))),
        }
    });
    let settings_loaded = use_hook(|| Settings::load(&Store::for_library(&library_dir).settings_path()).map_err(|e| e.to_string()));
    let ui = Ui {
        pane_at: use_hook(|| CopyValue::new(None)),
        own: false,
        readers: use_hook(|| CopyValue::new(vec![])),
        pick_from: use_signal(|| None),
        choose_for: use_signal(|| None),
        reg: use_hook(|| CopyValue::new(UiReg::default())),
        work: use_signal(|| panes_for(&lib.0, &init.8.panes)),
        work_drag: use_signal(|| None),
        work_el: use_hook(|| CopyValue::new(vec![])),
        work_refs: use_hook(|| CopyValue::new(vec![])),
        small_side: use_signal(|| 1000.0),
        lib: use_hook(|| CopyValue::new(lib.0.clone())),
        place: use_signal(|| init.0),
        chapter: use_signal(|| init.1.clone()),
        window: use_signal(|| init.1.as_ref().ok().cloned().into_iter().collect()),
        home: use_hook(|| CopyValue::new(ckey(init.0.book, init.0.chapter))),
        filling: use_hook(|| CopyValue::new(false)),
        fill_waiting: use_hook(|| CopyValue::new(false)),
        scroll_gen: use_hook(|| CopyValue::new(0)),
        jumped: use_hook(|| CopyValue::new(false)),
        top_verse: use_hook(|| CopyValue::new(None)),
        diag: use_hook(|| CopyValue::new(Diag::default())),
        diag_line: use_signal(|| None),
        last_scroll: use_hook(|| CopyValue::new(None)),
        visible: use_signal(|| init.2.clone()),
        tabs: use_signal(|| init.8.tabs.clone()),
        active_tab: use_signal(|| None),
        book_view: use_signal(|| None),
        dict_pos: use_signal(Default::default),
        dict_query: use_signal(String::new),
        dict_lists: use_hook(|| CopyValue::new(Default::default())),
        dict_box: use_hook(|| CopyValue::new(None)),
        book_pos: use_signal(|| init.8.books.iter().map(|(a, b)| (a.clone(), b.clone())).collect()),
        book_toc: use_signal(|| false),
        ask: use_signal(Default::default),
        ask_tick: use_signal(|| 0),
        update_tick: use_signal(|| 0),
        update_msg: use_signal(|| None),
        update_bar: use_signal(|| false),
        updates_first: use_signal(|| false),
        open_note: use_signal(|| None),
        book_find: use_signal(|| None),
        book_cite: use_signal(|| None),
        book_search: use_signal(|| None),
        book_query: use_signal(String::new),
        book_marks: use_hook(|| CopyValue::new(Default::default())),
        menu_open: use_signal(|| false),
        fullscreen: use_signal(|| false),
        tab_menu: use_signal(|| None),
        tab_menu_top: use_signal(|| 0.0),
        adding: use_signal(|| None),
        add_to: use_signal(|| None),
        note_to: use_signal(|| None),
        press: use_hook(|| CopyValue::new(None)),
        long_fired: use_hook(|| CopyValue::new(false)),
        selected: use_signal(|| init.3),
        sel_phrase: use_hook(|| CopyValue::new(vec![])),
        study: use_signal(|| init.4.clone()),
        results: use_signal(|| init.5.clone()),
        message: use_signal(|| init.6.clone()),
        interlinear: use_signal(|| start.interlinear || init.8.interlinear),
        search_text: use_signal(|| start.search.clone().unwrap_or_default()),
        main_pane: use_hook(|| CopyValue::new(PaneRefs::default())),
        chooser_on: use_hook(|| CopyValue::new(None)),
        body_el: use_hook(|| CopyValue::new(None)),
        row_el: use_hook(|| CopyValue::new(None)),
        side_el: use_hook(|| CopyValue::new(None)),
        drag: use_signal(|| None),
        drag_rect: use_hook(|| CopyValue::new(None)),
        swipe_from: use_hook(|| CopyValue::new(None)),
        portrait: use_signal(|| false),
        wide: use_signal(|| false),
        columns: use_signal(|| 4),
        side_pane: use_hook(|| CopyValue::new(None)),
        side_gen: use_hook(|| CopyValue::new(0)),
        split_on: use_hook(|| CopyValue::new(false)),
        split_panes: use_hook(|| CopyValue::new(vec![])),
        pop: use_signal(|| None),
        speaking: use_signal(|| None),
        stopped_at: use_hook(|| CopyValue::new(None)),
        library_dir: use_hook(|| CopyValue::new(library_dir.clone())),
        view: use_signal(|| if lib.0.entries.is_empty() { View::Library } else { View::Reader }),
        problems: use_signal(|| problems.clone()),
        shelf: use_signal(Shelf::default),
        picked: use_signal(|| None),
        notes: use_signal(|| {
            let store = Store::for_library(&library_dir);
            Notes::load(&store.notes_path())
                .map(|mut n| {
                    // the active notebook is this device's choice, kept with where it is reading
                    n.active = barley_core::Reading::load(&store.reading_path()).ok().and_then(|r| r.notebook).filter(|a| n.notebook(a).is_some());
                    n
                })
                .map_err(|e| e.to_string())
        }),
        editing: use_signal(|| None),
        notes_msg: use_signal(|| None),
        hl_menu: use_signal(|| false),
        notes_filter: use_signal(|| None),
        notebook_open: use_signal(|| None),
        notebook_name: use_signal(|| None),
        notebook_delete: use_signal(|| false),
        moving: use_signal(|| None),
        note_draft: use_signal(|| None),
        about: use_signal(|| None),
        guide: use_signal(|| None),
        workspace: use_signal(|| init.8.workspace.clone()),
        workspaces: use_signal(|| init.8.workspaces.clone()),
        ws_edit: use_signal(|| None),
        ws_delete: use_signal(|| None),
        ws_msg: use_signal(|| None),
        link_filter: use_signal(String::new),
        passage_text: use_signal(String::new),
        note_hits_open: use_signal(|| true),
        notes_query: use_signal(String::new),
        label_edit: use_signal(|| None),
        progress: use_signal(|| Progress::load(&Store::for_library(&library_dir).progress_path()).map_err(|e| e.to_string())),
        plan_ask: use_signal(|| None),
        plan_days: use_signal(Default::default),
        sync: use_signal(|| sync_started.0.clone()),
        sync_status: use_signal(Default::default),
        sync_msg: use_signal(|| sync_started.1.clone().map(Err)),
        join_text: use_signal(String::new),
        sync_leave: use_signal(|| false),
        sync_remove: use_signal(|| None),
        sync_dirty: use_hook(|| CopyValue::new(None)),
        sync_gen: use_hook(|| CopyValue::new(0)),
        relay_url: use_signal(String::new),
        relay_cert: use_signal(String::new),
        relay_own: use_signal(|| false),
        backup_msg: use_signal(|| None),
        scroll_test: use_signal(|| ScrollTest::Idle),
        restore: use_signal(|| None),
        settings: use_signal(|| settings_loaded.clone().unwrap_or_default()),
        settings_msg: use_signal(|| settings_loaded.clone().err().map(|e| format!("Your settings could not be read, so Barley is using the defaults until you change one: {e}"))),
        system_dark: use_signal(|| false),
        history: use_signal(|| init.8.history.clone()),
        visited: use_signal(|| init.8.visited.clone()),
        searches: use_signal(|| init.8.searches.clone()),
        search_mode: use_signal(Mode::default),
        search_scope: use_signal(SearchScope::default),
        search_shown: use_signal(|| false),
        choosing: use_signal(|| None),
        choosing_chapter: use_signal(|| None),
        notice: use_signal(|| None),
        commentary: use_signal(|| None),
        picture: use_signal(|| None),
        matter: use_signal(|| None),
        texts: use_signal(|| init.7.clone()),
        text_hits: use_signal(Default::default),
    };
    // a new screen starts at its top; coming back, the reader returns to
    // its verse (only on a change of screen: jumps scroll by themselves,
    // and a second scroll on top of theirs would overshoot)
    let last_screen = use_hook(|| CopyValue::new((View::Reader, None::<&'static barley_core::sheaf_refs::Book>, None::<u32>)));
    use_effect(move || {
        let now = ((ui.view)(), (ui.choosing)(), (ui.choosing_chapter)());
        let mut last = last_screen;
        if *last.peek() == now {
            return;
        }
        last.set(now);
        // back in the reader: at the verse it showed (see keep_place)
        if now.0 == View::Reader {
            ui.keep_place();
        } else {
            ui.scroll_to_verse(None);
        }
    });
    // offer changed notes and progress to sync (a few seconds after the last change)
    use_effect(move || {
        let _ = ui.notes.read();
        let _ = ui.progress.read();
        let mut d = ui.sync_dirty;
        d.set(Some(std::time::Instant::now()));
    });
    use_hook(|| {
        if ui.sync.peek().is_some() {
            ui.sync_started();
        }
    });
    use_hook(|| updates::on_open(ui));
    use_hook(|| ui.watch_media());
    use_hook(|| ui.update_reminders(false));
    // read the references in books' notes a book at a time while the app is
    // idle, so the first "Cited elsewhere" doesn't wait for all of them
    use_effect(move || {
        let lib = ui.lib.read().clone();
        spawn(async move {
            sleep_ms(2000).await;
            for i in 0..lib.books.len() {
                if !Rc::ptr_eq(&lib, &ui.lib.peek()) {
                    return;
                }
                let _ = lib.prepare_citations(i);
                sleep_ms(30).await;
            }
        });
    });
    // a notice ("Copied …", "From pop-os: …") goes after a few seconds,
    // unless another has taken its place
    use_effect(move || {
        let Some(m) = (ui.notice)() else { return };
        spawn(async move {
            sleep_ms(NOTICE_MS).await;
            let mut n = ui.notice;
            if n.peek().as_deref() == Some(m.as_str()) {
                n.set(None);
            }
        });
    });
    // a note to open in a pane is chosen on the Notes screen; left
    // without one, the next note opens in the main tabs as usual
    use_effect(move || {
        let on_notes = (ui.view)() == View::Notes;
        let waiting = ui.note_to.peek().is_some();
        if !on_notes && waiting {
            let mut nt = ui.note_to;
            nt.set(None);
        }
    });
    // keep where the reader is, for the next start
    use_effect(move || {
        let lib = ui.lib();
        let r = barley_core::Reading {
            place: Some((ui.place)()),
            hidden: (ui.visible)().iter().zip(&lib.entries).filter(|(v, _)| !**v).map(|(_, e)| e.id.clone()).collect(),
            interlinear: (ui.interlinear)(),
            history: (ui.history)(),
            visited: (ui.visited)(),
            searches: (ui.searches)(),
            tabs: (ui.tabs)(),
            books: (ui.book_pos)().into_iter().collect(),
            notebook: ui.notes.read().as_ref().ok().and_then(|n| n.active.clone()),
            panes: (ui.work)(),
            workspace: (ui.workspace)(),
            workspaces: (ui.workspaces)(),
        };
        // (as `Ui::reading_now`, but read so that this runs on each change)
        if let Err(e) = r.save(&ui.store().reading_path()) {
            let mut n = ui.notice;
            n.set(Some(format!("Barley could not save where you are: {e}")));
        }
    });
    // the system Back button or gesture (not in headless documents, which have no window)
    let windowed = use_hook(|| try_consume_context::<crate::Headless>().is_none());
    if windowed {
        // Back (Android's button and gesture, mouse back buttons) and Escape
        dioxus_native::use_window_event(move |event, _| {
            use dioxus_native::winit::event::{ElementState, WindowEvent};
            use dioxus_native::winit::keyboard::{Key, NamedKey};
            if let WindowEvent::KeyboardInput { event, .. } = event
                && event.state == ElementState::Pressed
                && !event.repeat
                && event.logical_key == Key::Named(NamedKey::F11)
            {
                let on = !*ui.fullscreen.peek();
                if on {
                    let mut v = ui.view;
                    v.set(View::Reader);
                }
                let mut f = ui.fullscreen;
                f.set(on);
            } else if let WindowEvent::KeyboardInput { event, .. } = event
                && event.state == ElementState::Pressed
                && !event.repeat
                && matches!(event.logical_key, Key::Named(NamedKey::BrowserBack | NamedKey::Escape))
                && !ui.back()
            {
                #[cfg(target_os = "android")]
                let _ = crate::picker::call_activity("leave", None);
            }
        });
    }
    // Android: the space the system bars and cutouts take, as Android reports it
    #[cfg(target_os = "android")]
    let mut insets = use_signal(|| crate::style::Insets::TYPICAL);
    let dark = use_memo(move || match (ui.settings)().theme {
        Theme::Light => false,
        Theme::Dark => true,
        Theme::System => (ui.system_dark)(),
    });
    let css = use_memo(move || {
        let st = (ui.settings)();
        crate::style::page_css(&st, dark())
    });
    // fullscreen: the window fills the screen (desktop), the system bars
    // hide (Android); only while reading
    let window = use_hook(try_consume_context::<std::sync::Arc<dyn dioxus_native::winit::window::Window>>);
    use_effect(move || {
        let on = (ui.fullscreen)() && (ui.view)() == View::Reader;
        #[cfg(target_os = "android")]
        {
            let _ = &window;
            let _ = crate::picker::call_activity("setFullscreen", Some(if on { "on" } else { "off" }));
        }
        #[cfg(not(target_os = "android"))]
        if let Some(w) = &window {
            use dioxus_native::winit::monitor::Fullscreen;
            if on != w.fullscreen().is_some() {
                w.set_fullscreen(on.then_some(Fullscreen::Borderless(None)));
            }
        }
    });
    // Android: keep the screen on if asked
    use_effect(move || {
        let on = (ui.settings)().keep_awake;
        #[cfg(target_os = "android")]
        let _ = crate::picker::call_activity("setKeepAwake", Some(if on { "on" } else { "off" }));
        #[cfg(not(target_os = "android"))]
        let _ = on;
    });
    // Android: status and navigation bar icons that show on the theme
    use_effect(move || {
        let d = dark();
        #[cfg(target_os = "android")]
        let _ = crate::picker::call_activity("setBarsTheme", Some(if d { "dark" } else { "light" }));
        #[cfg(not(target_os = "android"))]
        let _ = d;
    });
    use_hook(move || {
        let mut reg = ui.reg;
        reg.write().main = Some(ui);
        let made: Vec<Ui> = (0..barley_core::reading::MAX_PANES).map(|k| new_reader(ui, k)).collect();
        let mut r = ui.readers;
        r.set(made);
    });
    let auto_scroll_test = start.scroll_test;
    let auto_pop_out = start.pop_out;
    use_hook(move || {
        if auto_pop_out && !ui.work.peek().is_empty() {
            spawn(async move {
                sleep_ms(1000).await;
                eprintln!("barley: popping out pane 1");
                ui.pop_out(0);
            });
        }
    });
    use_hook(move || {
        if auto_scroll_test {
            ui.auto_scroll_test();
        }
        ui.scroll_to_verse(init.0.verse);
        if lib.0.entries.is_empty() {
            ui.refresh_shelf();
        }
        // something sent with "Open with" before the app started
        ui.receive_picked();
        // on Android, picker results and shared files can arrive at any time
        #[cfg(target_os = "android")]
        spawn(async move {
            loop {
                sleep_ms(400).await;
                ui.receive_picked();
                let night = crate::picker::call_activity_string("nightMode").is_ok_and(|m| m == "dark");
                if night != *ui.system_dark.peek() {
                    let mut sd = ui.system_dark;
                    sd.set(night);
                }
                // rotating or a new navigation mode changes them
                if let Some(now) = crate::picker::call_activity_string("insets").ok().and_then(|s| crate::style::Insets::parse(&s))
                    && now != *insets.peek()
                {
                    let mut d = ui.diag;
                    let mut w = d.write();
                    w.insets_changes += 1;
                    w.insets = format!("{} {} {} {}", now.top, now.right, now.bottom, now.left);
                    drop(w);
                    insets.set(now);
                }
            }
        });
    });
    let libr = ui.lib();
    let n = libr.entries.len();
    let view = (ui.view)();
    let mut ui_m = ui;
    let place = (ui.place)();
    let interlinear = (ui.interlinear)();
    let visible = (ui.visible)();
    // split panes (a phone held upright, two or more Bibles): the panes scroll, not the reading area
    let split = view == View::Reader && ui.results.read().is_none() && split_cols(ui, &visible, interlinear).is_some();
    let editing = ui.editing.read().is_some();
    let comments = ui.commentary.read().is_some();
    // commentaries, and what cites the verses (dictionaries and books too)
    let has_comm = !libr.commentaries.is_empty() || !libr.dictionaries.is_empty() || !libr.books.is_empty();
    let comm_label = if libr.commentaries.is_empty() { "Cited elsewhere" } else { "Commentary" };
    let about = ui.about.read().is_some();
    let guide = ui.guide.read().is_some();
    let has_panel = ui.study.read().is_some() || editing || comments || about || guide;
    // the verses picked: in the main reading, or in a work pane's own
    let pk = ui.picker();
    let mut pk_m = pk;
    let picked = (pk.picked)();
    let pick_place = (pk.place)();
    let hl_menu = (ui.hl_menu)();
    // the verses picked have a bookmark
    // the active notebook, named on the picked verses' bar
    let collecting = ui.notes.read().as_ref().ok().and_then(|n| n.active.as_deref().and_then(|a| n.notebook(a)).map(|b| b.name.clone()));
    let bookmarked = picked.is_some_and(|(a, b)| ui.notes.read().as_ref().is_ok_and(|n| n.bookmark_on(&Anchor::verses(pick_place.book, pick_place.chapter, a, b)).is_some()));
    let speaking = (ui.speaking)();
    // the open tabs, and the shown ones' names under the reference
    // the open tabs: kind, id, abbreviation, title
    let book_view = (ui.book_view)();
    // a note's title (as typed, while it is being written)
    let draft = ui.note_draft.read().clone();
    let note_title = |id: &str| -> Option<String> {
        let note = id.strip_prefix(NOTE_TAB)?;
        let mut n = ui.notes.read().as_ref().ok()?.get(note)?.clone();
        if let Some(d) = draft.as_ref().filter(|d| d.id == note) {
            n.title = d.title.clone();
            n.text = d.text.clone();
        }
        Some(n.display_title())
    };
    let tab_list: Vec<(Kind, String, String, String)> = (ui.tabs)()
        .iter()
        .filter_map(|id| match kind_of(&libr, id)? {
            Kind::Note => note_title(id).map(|t| (Kind::Note, id.clone(), short_title(&t, 16), t)),
            Kind::Ask => Some((Kind::Ask, id.clone(), "Ask".into(), ASK_TITLE.into())),
            k => book_entry(&libr, k).map(|e| (k, id.clone(), e.abbrev.clone(), e.title.clone())),
        })
        .collect();
    let book_kind = book_view.as_deref().and_then(|id| kind_of(&libr, id)).filter(|k| !matches!(k, Kind::Bible(_)));
    // a wide window: the book or note beside the Bibles, not in their place
    let beside = book_kind.is_some() && view == View::Reader && (ui.wide)() && (ui.settings)().beside && side_fits((ui.columns)(), &ui.work.read());
    let side_width = (ui.settings)().side_width;
    // the work panes in this window (not those popped out into their own)
    let in_window: Vec<usize> = ui.work.read().iter().enumerate().filter(|(_, p)| !p.popped).map(|(k, _)| k).collect();
    let work_n = in_window.len();
    let alone_kind = if beside { None } else { book_kind };
    let dict_word = match book_kind {
        Some(Kind::Dictionary(di)) => Some(ui.dict_current(di).map(|h| h.headword).unwrap_or_default()),
        _ => None,
    };
    let section_title = match book_kind {
        Some(Kind::Book(bi)) => Some(ui.book_current(bi).map(|s| s.title).unwrap_or_default()),
        _ => None,
    };
    // a note shown: its title, and its notebook under it
    let note_head = match (book_kind, book_view.as_deref()) {
        (Some(Kind::Note), Some(tab)) => ui.notes.read().as_ref().ok().and_then(|n| {
            let note = n.get(tab.strip_prefix(NOTE_TAB)?)?;
            let nb = n.notebook_of(note).to_string();
            Some((note_title(tab).unwrap_or_default(), n.notebook(&nb).map(|b| b.name.clone()).unwrap_or_default(), nb))
        }),
        _ => None,
    };
    // words found in the book shown: a bar to step through them
    let find_bar = match book_kind {
        Some(Kind::Book(bi)) if view == View::Reader && ui.results.read().is_none() && !(ui.book_toc)() => {
            let key = ui.book_current(bi).map(|s| s.key);
            ui.book_find.read().clone().filter(|f| f.book == bi && Some(&f.key) == key.as_ref())
        }
        _ => None,
    };
    let toc_open = (ui.book_toc)();
    let (screen_id, screen_name) = match view {
        View::Library => ("library", "Library"),
        View::Notes => ("notes", "Notes"),
        View::Settings => ("settings", "Settings"),
        View::Labels => ("labels", "Labels"),
        View::Plans => ("plans", "Reading plans"),
        View::Sync => ("sync", "Sync between devices"),
        View::Search => ("search", "Search"),
        View::Workspaces => ("workspaces", "Workspaces"),
        View::Reader | View::Choose => ("reader", ""),
    };
    // the labels, and which are on exactly the picked verses
    let (all_labels, picked_labels, picked_labelled) = match (&*ui.notes.read(), picked) {
        (Ok(n), Some((a, b))) => (n.labels().to_vec(), n.labels_on(&Anchor::verses(pick_place.book, pick_place.chapter, a, b)), n.any_labels(pick_place.book, pick_place.chapter, a, b)),
        (Ok(n), None) => (n.labels().to_vec(), vec![], false),
        _ => (vec![], vec![], false),
    };
    // the main tabs: under the header, or (work panes beside the reading,
    // D35) at the top of the reading's own column, level with the panes' tabs
    let tabs_inline = view == View::Reader && n > 0 && (ui.wide)() && work_n > 0;
    let tab_row = (view == View::Reader && n > 0).then(|| rsx! {
            div { class: if ui.tab_menu.read().is_some() { "tabrow raised" } else { "tabrow" }, id: "tabs",
                for (kind, id, abbrev, title) in tab_list.iter().cloned() {
                    button {
                        class: {
                            let shown = match kind {
                                Kind::Bible(i) => (book_view.is_none() || beside) && visible.get(i).copied().unwrap_or(false),
                                _ => book_view.as_deref() == Some(id.as_str()),
                            };
                            let book = match kind { Kind::Bible(_) => "", Kind::Note => " book notetab", _ => " book" };
                            match (shown, ui.active_tab.read().as_deref() == Some(id.as_str())) {
                                (true, true) => format!("tab on active{book}"),
                                (true, false) => format!("tab on{book}"),
                                _ => format!("tab{book}"),
                            }
                        },
                        id: match kind { Kind::Note => format!("col-note-{}", id.trim_start_matches(NOTE_TAB)), _ => format!("col-{abbrev}") },
                        title: "{title}",
                        onclick: { let id = id.clone(); move |_| ui.tap_tab(&id) },
                        onpointerdown: {
                            let id = id.clone();
                            move |e: Event<PointerData>| {
                                if e.trigger_button() == Some(dioxus_native::prelude::dioxus_html::input_data::MouseButton::Secondary) {
                                    let mut fired = ui.long_fired;
                                    fired.set(true);
                                    ui.open_tab_menu(&id);
                                } else {
                                    ui.tab_press(&id);
                                }
                            }
                        },
                        onpointerup: move |_| ui.tab_release(),
                        onpointerleave: move |_| ui.tab_release(),
                        "{abbrev}"
                    }
                }
                if tab_list.len() < barley_core::reading::MAX_TABS {
                    button {
                        class: "tab plus",
                        id: "add-tab",
                        title: "Open a book",
                        onclick: move |_| {
                            ui.close_overlays();
                            ui_m.add_to.set(None);
                            ui_m.adding.set(Some("all"));
                        },
                        "+"
                    }
                }
                if let Some(id) = ui.tab_menu.read().clone().filter(|id| ui.tab_home(id).is_none()) {
                    {tab_menu_view(ui, &id)}
                }
            }
    });
    // fullscreen: the reading alone
    let full = view == View::Reader && (ui.fullscreen)();
    let tab_row = tab_row.filter(|_| !full);
    let (tabs_top, tabs_in_area) = if tabs_inline { (None, tab_row) } else { (tab_row, None) };
    // the open list for a pane in a window of its own is shown there
    let adding_popped = ui.add_to.read().is_some_and(|k| ui.work.read().get(k).is_some_and(|p| p.popped));
    // the header: across the top, or (work panes beside the reading) at
    // the top of the reading's own column, level with the panes' heads
    let hbar = rsx! {
        div { class: if tabs_inline { "hbar col-head" } else { "hbar" },
            button {
                class: "hicon",
                id: "menu-btn",
                title: "Menu",
                onclick: move |_| {
                    let open = !*ui.menu_open.peek();
                    ui.close_overlays();
                    ui_m.menu_open.set(open);
                },
                {icon_menu()}
            }
            if let (View::Reader, Some(word), Some(Kind::Dictionary(di))) = (view, dict_word.clone(), alone_kind) {
                // a dictionary: its entries one after another
                div { class: "hcenter",
                    button { class: "hnav", id: "prev", title: "Previous entry", onclick: move |_| ui.dict_step(di, -1), "‹" }
                    button { class: "htitle", id: "title-btn", title: "Find a word in this dictionary", onclick: move |_| ui.dict_focus(),
                        span { class: "hreference", id: "title", "{word}" }
                    }
                    button { class: "hnav", id: "next", title: "Next entry", onclick: move |_| ui.dict_step(di, 1), "›" }
                }
            } else if let (View::Reader, Some(title), Some(Kind::Book(bi))) = (view, section_title.clone(), alone_kind) {
                // a book: its sections one after another; the title opens the contents
                div { class: "hcenter",
                    button { class: "hnav", id: "prev", title: "Previous section", onclick: move |_| ui.book_step(bi, -1), "‹" }
                    button {
                        class: if toc_open { "htitle on" } else { "htitle" },
                        id: "title-btn",
                        title: "Contents",
                        onclick: move |_| {
                            let mut t = ui.book_toc;
                            t.set(!toc_open);
                            ui.scroll_book_top();
                        },
                        span { class: "hreference", id: "title", "{short_title(&title, 26)}" }
                    }
                    button { class: "hnav", id: "next", title: "Next section", onclick: move |_| ui.book_step(bi, 1), "›" }
                }
            } else if let (View::Reader, Some((title, _, nb)), false) = (view, note_head.clone(), beside) {
                // a note: the title opens its notebook
                div { class: "hcenter",
                    button { class: "htitle", id: "title-btn", title: "Open its notebook", onclick: move |_| ui.open_notebooks(Some(nb.clone())),
                        span { class: "hreference", id: "title", "{short_title(&title, 26)}" }
                    }
                }
            } else if view == View::Reader || view == View::Choose {
                div { class: "hcenter",
                    button { class: "hnav", id: "prev", title: "Previous chapter", onclick: move |_| ui.step(false), "‹" }
                    // (the Bibles shown are the tabs that are on)
                    button { class: "htitle", id: "title-btn", title: "Choose a book and chapter", onclick: move |_| ui.choose(),
                        span { class: "hreference", id: "title", "{place.label()}" }
                    }
                    button { class: "hnav", id: "next", title: "Next chapter", onclick: move |_| ui.step(true), "›" }
                }
            } else {
                div { class: "hcenter",
                    button {
                        class: "htitle",
                        id: "to-reader",
                        title: "Back to reading",
                        onclick: move |_| ui_m.view.set(View::Reader),
                        span { class: "hreference", "‹ {place.label()}" }
                        span { class: "hsub", id: "screen-{screen_id}", "{screen_name}" }
                    }
                }
            }
            button {
                class: if view == View::Search { "hicon on" } else { "hicon" },
                id: "search-open",
                title: "Search, or go to a reference",
                onclick: move |_| {
                    ui.close_overlays();
                    let next = if *ui.view.peek() == View::Search { View::Reader } else { View::Search };
                    ui_m.view.set(next);
                },
                {icon_search()}
            }
        }
    };
    let hbar = (!full).then_some(hbar);
    let (hbar_top, hbar_in_area) = if tabs_inline { (None, hbar) } else { (hbar, None) };
    #[cfg(target_os = "android")]
    let platform_css = insets().css();
    #[cfg(not(target_os = "android"))]
    let platform_css = String::new();

    rsx! {
        style { {css()} }
        style { {platform_css} }
        div { class: if full { "app full" } else { "app" },
            // a divider being dragged follows the pointer anywhere in the window
            onpointermove: move |e: Event<PointerData>| {
                if ui.drag.peek().is_some() {
                    // the mouse button was let go outside the window
                    if e.pointer_type() == "mouse" && e.held_buttons().is_empty() {
                        ui.end_drag();
                    } else {
                        let p = e.client_coordinates();
                        ui.drag_to(p.x, p.y);
                    }
                }
            },
            onpointerup: move |_| ui.end_drag(),
            onpointercancel: move |_| ui.end_drag(),
            // a phone held upright gets split panes for two or more Bibles
            onresize: move |e: Event<ResizeData>| {
                if let Ok(size) = e.get_border_box_size() {
                    {
                        let mut d = ui.diag;
                        let mut w = d.write();
                        w.resizes += 1;
                        w.size = (size.width, size.height);
                    }
                    let upright = size.width < 760.0 && size.height > size.width;
                    let small = size.width.min(size.height);
                    if (small - *ui.small_side.peek()).abs() > 0.5 {
                        let mut s = ui.small_side;
                        s.set(small);
                    }
                    let columns = (size.width / COLUMN_WIDTH) as usize;
                    if columns != *ui.columns.peek() {
                        let mut c = ui.columns;
                        c.set(columns);
                    }
                    if (size.width >= 760.0) != *ui.wide.peek() {
                        let mut w = ui.wide;
                        w.set(size.width >= 760.0);
                    }
                    if upright != *ui.portrait.peek() {
                        let mut p = ui.portrait;
                        p.set(upright);
                    }
                }
                // the panes' text moved: measure verse positions again
                ui.text_moved();
            },
            // documents with no window get keys only here (tests): Escape is Back
            onkeydown: move |e: Event<KeyboardData>| {
                if !windowed && e.key() == Key::Named(NamedKey::Escape) {
                    ui.back();
                }
            },
            if let Some(line) = ui.diag_line.read().clone() {
                div { class: "diag", id: "diag", "{line}" }
            }
            {hbar_top}
            {tabs_top}
            if full {
                button {
                    class: "fs-exit",
                    id: "fullscreen-exit",
                    title: "Show the header and tabs again (Back, Escape or F11)",
                    onclick: move |_| { let mut f = ui.fullscreen; f.set(false); },
                    "Exit fullscreen"
                }
            }
            if *ui.menu_open.read() || ui.tab_menu.read().is_some() || (ui.adding.read().is_some() && !adding_popped) {
                div { class: "shade", id: "shade", onclick: move |_| { ui.close_overlays(); } }
            }
            if *ui.menu_open.read() {
                {menu_view(ui, view, n > 0 && speaking.is_none())}
            }
            if let Some(kind) = ui.adding.read().filter(|_| !adding_popped) {
                {add_view(ui, kind)}
            }
            if let Some(m) = (ui.message)() {
                div { class: "message", id: "message", "{m}" }
            }
            for p in (ui.problems)().iter() {
                div { class: "message", "Not loaded: {p}" }
            }
            {matter::view(ui)}
            {pictures::viewer(ui, None)}
            match (ui.scroll_test)() {
                ScrollTest::Idle => rsx! {},
                ScrollTest::Running => rsx! {
                    div { class: "message", id: "scroll-test",
                        "Scrolling test: drag the text up and down, slowly and quickly, until the results appear here ({crate::scrolltest::SECONDS} seconds)."
                    }
                },
                ScrollTest::Done(lines) => rsx! {
                    div { class: "message", id: "scroll-test",
                        b { "Scrolling test results" }
                        for line in lines {
                            div { class: "scroll-test-line", "{line}" }
                        }
                        div { class: "group wrap",
                            button { id: "scroll-test-again", onclick: move |_| ui.start_scroll_test(), "Test again" }
                            button { id: "scroll-test-close", onclick: move |_| { let mut t = ui.scroll_test; t.set(ScrollTest::Idle); }, "Close" }
                        }
                    }
                },
            }
            div { class: format!("body{}{}{}{}", if has_panel { " with-panel" } else { "" }, if beside { " beside" } else { "" }, if work_n > 0 { " with-work" } else { "" }, if tabs_inline { " cols" } else { "" }),
                onmounted: move |e: Event<MountedData>| {
                    let mut b = ui.body_el;
                    b.set(Some(e.data()));
                },
                div { class: if beside { "reading-area two" } else { "reading-area" },
                {hbar_in_area}
                {tabs_in_area}
                div { class: "reading-row",
                    onmounted: move |e: Event<MountedData>| {
                        let mut r = ui.row_el;
                        r.set(Some(e.data()));
                    },
                div { class: if split { "main split" } else { "main" }, id: "reader-pane",
                    onmounted: move |e: Event<MountedData>| {
                        ui.pane_mut(Slot::Main, |p| {
                            p.pane = Some(e.data());
                            p.measured = None;
                        });
                    },
                    // the reader (not split): follow the chapter at the top, load more near an end
                    onscroll: move |e: Event<ScrollData>| {
                        ui.diag_scroll(e.scroll_top());
                        if *ui.view.peek() == View::Reader && ui.results.peek().is_none() && !ui.book_alone() && !*ui.split_on.peek() {
                            ui.reader_scrolled(Slot::Main, e.scroll_top(), e.client_height() as f64);
                        }
                    },
                    // swipe left or right (touch only) for the next or previous chapter
                    onpointerdown: move |e: Event<PointerData>| {
                        let mut from = ui.swipe_from;
                        let p = e.client_coordinates();
                        from.set((e.pointer_type() == "touch").then_some((p.x, p.y)));
                    },
                    onpointerup: move |e: Event<PointerData>| {
                        let mut from = ui.swipe_from;
                        let Some((x0, y0)) = from.take() else { return };
                        let p = e.client_coordinates();
                        if let Some(forward) = swipe(p.x - x0, p.y - y0)
                            && *ui.view.peek() == View::Reader
                            && ui.results.peek().is_none()
                        {
                            ui.step(forward);
                        }
                    },
                    if view == View::Library {
                        {library_view(ui)}
                    } else if view == View::Notes {
                        {notes_view(ui)}
                    } else if view == View::Settings {
                        {settings_view(ui)}
                    } else if view == View::Choose {
                        {chooser_view(ui)}
                    } else if view == View::Labels {
                        {labels_view(ui)}
                    } else if view == View::Plans {
                        {plans_view(ui)}
                    } else if view == View::Sync {
                        {sync_view(ui)}
                    } else if view == View::Search {
                        {search_view(ui)}
                    } else if view == View::Workspaces {
                        {workspaces_view(ui)}
                    } else if ui.results.read().is_some() {
                        {results_view(ui)}
                    } else if let Some(k) = alone_kind {
                        {book_kind_view(ui, k, book_view.clone().unwrap_or_default(), place)}
                    } else if n == 0 {
                        div { class: "message", "Your library is empty. Open Library to install Bibles and other resources." }
                    } else {
                        {chapter_view(ui, &visible, interlinear)}
                    }
                }
                if let (true, Some(k)) = (beside, book_kind) {
                    {divider(ui, Drag::Side)}
                    div { class: "side",
                        style: if side_width > 0 { format!("flex: 0 0 {side_width}%; width: auto; min-width: 0; max-width: none; box-sizing: border-box;") } else { String::new() },
                        onmounted: move |e: Event<MountedData>| {
                            let mut s = ui.side_el;
                            s.set(Some(e.data()));
                        },
                        {side_head_view(ui, k, dict_word.clone(), section_title.clone(), note_head.clone(), toc_open, true)}
                        div { class: "side-scroll", id: "side-pane",
                            onmounted: move |e: Event<MountedData>| {
                                let mut sp = ui.side_pane;
                                sp.set(Some(e.data()));
                            },
                            {book_kind_view(ui, k, book_view.clone().unwrap_or_default(), place)}
                        }
                    }
                }
                }
                }
                if view == View::Reader || (ui.wide)() {
                    for k in in_window.iter().copied() {
                        {divider(ui, Drag::Work(k))}
                        WorkPane { ui, k }
                    }
                }
                if (editing && view != View::Library) || ((comments || about || guide || has_panel) && view == View::Reader) {
                    {divider(ui, Drag::Panel)}
                }
                if editing && view != View::Library {
                    {note_editor_view(ui)}
                } else if comments && view == View::Reader {
                    {commentary_view(ui)}
                } else if about && view == View::Reader {
                    {about_view(ui)}
                } else if guide && view == View::Reader {
                    {guide_view(ui)}
                } else if has_panel && view == View::Reader {
                    {study_view(ui)}
                }
            }
            {updates::bar(ui)}
            // at the bottom, so the verses don't move while being picked
            if let Some(m) = (ui.notice)() {
                div { class: "notice", id: "notice", "{m}" }
            }
            if let Some(f) = find_bar {
                {find_bar_view(ui, f)}
            }
            if let Some(sp) = speaking {
                div { class: "pickbar player", id: "player",
                    span { class: "pick-label",
                        {
                            let doing = if sp.paused { "Paused at" } else { "Reading" };
                            let at = match sp.verse { Some(v) => format!("{} {}:{v}", sp.book.name, sp.chapter), None => format!("{} {}", sp.book.name, sp.chapter) };
                            match sp.passage {
                                Some((a, b)) => format!("{doing} {at} (verses {a}–{b})"),
                                None => format!("{doing} {at}"),
                            }
                        }
                    }
                    if sp.paused {
                        button { id: "listen-play", class: "primary", onclick: move |_| ui.resume_listening(), "Play" }
                    } else {
                        button { id: "listen-pause", class: "primary", onclick: move |_| ui.pause_listening(), "Pause" }
                    }
                    button { id: "listen-stop", onclick: move |_| ui.stop_listening(), "Stop" }
                    button { id: "listen-slower", onclick: move |_| ui.listen_rate(false), "Slower" }
                    span { class: "rate", "{sp.rate}×" }
                    button { id: "listen-faster", onclick: move |_| ui.listen_rate(true), "Faster" }
                    button {
                        id: "listen-repeat",
                        class: if sp.repeat { "toggle on" } else { "toggle" },
                        title: if sp.passage.is_some() { "Read these verses again at their end" } else { "Read this chapter again at its end, instead of going on" },
                        onclick: move |_| ui.toggle_repeat(),
                        "Repeat"
                    }
                    button {
                        id: "listen-sleep",
                        onclick: move |_| ui.sleep_timer(),
                        match sp.until {
                            None => "Sleep timer".to_string(),
                            Some((t, _)) => format!("Stops in {} min", t.saturating_duration_since(std::time::Instant::now()).as_secs().div_ceil(60)),
                        }
                    }
                }
            }
            if let (Some((a, b)), View::Reader) = (picked, view) {
                div { class: "pickbar", id: "pickbar",
                    span { class: "pick-label", "{Anchor::verses(pick_place.book, pick_place.chapter, a, b).label()}" }
                    if let Some(nb) = collecting.clone() {
                        span { class: "pick-label muted", id: "pick-collect", "→ {nb}" }
                    }
                    button { id: "copy", class: "primary", onclick: move |_| pk.copy_picked(), "Copy" }
                    if crate::share::CAN_SHARE {
                        button { id: "share", onclick: move |_| pk.share_picked(), "Share…" }
                    }
                    if has_comm {
                        button { id: "commentary", onclick: move |_| pk.open_commentary(), "{comm_label}" }
                    }
                    button { id: "compare", onclick: move |_| pk.open_guide(false), "Compare" }
                    button { id: "guide", onclick: move |_| pk.open_guide(true), "Guide" }
                    button { id: "note-add", onclick: move |_| pk.new_note(), "Add note" }
                    button { id: "notes-about", onclick: move |_| pk.open_about(), "Notes…" }
                    button { id: "bookmark", onclick: move |_| pk.toggle_bookmark(), if bookmarked { "Remove bookmark" } else { "Bookmark" } }
                    button { id: "listen-from", onclick: move |_| pk.listen_picked(a, b), "Listen" }
                    button {
                        id: "label-btn",
                        class: if hl_menu { "toggle on" } else { "" },
                        onclick: move |_| {
                            let open = *ui_m.hl_menu.peek();
                            ui_m.hl_menu.set(!open);
                        },
                        "Label"
                    }
                    button {
                        id: "pick-clear",
                        onclick: move |_| {
                            pk_m.picked.set(None);
                            ui_m.hl_menu.set(false);
                        },
                        "Clear"
                    }
                    if hl_menu {
                        div { class: "group wrap swatches",
                            for l in all_labels {
                                button {
                                    id: "lb-{l.id}",
                                    class: "swatch hl-{known_colour(&l.colour)}",
                                    onclick: move |_| pk.label_picked(Some(l.id.clone())),
                                    if picked_labels.contains(&l.id) { "✓ {l.name}" } else { "{l.name}" }
                                }
                            }
                            if picked_labelled {
                                button { id: "lb-clear", onclick: move |_| pk.label_picked(None), "Remove labels" }
                            }
                            button {
                                id: "lb-manage",
                                class: "link",
                                onclick: move |_| {
                                    ui_m.hl_menu.set(false);
                                    ui_m.view.set(View::Labels);
                                },
                                "Labels…"
                            }
                        }
                    }
                }
            }
        }
    }
}

/// A note under the verses it is about; tap to change it.
fn note_row_view(ui: Ui, n: Note) -> Element {
    let label = n.anchor.as_ref().map(|a| a.label()).unwrap_or_default();
    rsx! {
        div { class: "note-row", id: "note-{n.id}", onclick: move |_| ui.edit_note(&n),
            div { class: "note-ref", "Note · {label}" }
            if n.conflict {
                div { class: "conflict", {CONFLICT_NOTE} }
            }
            {note_text_view(ui, &n.text)}
        }
    }
}

/// "Your notes" on a passage, in the side panel: the notes linked to it
/// or naming it, then notes of their own to link it to.
fn about_view(ui: Ui) -> Element {
    let mut ui_m = ui;
    let Some(passage) = ui.about.read().clone() else { return rsx! {} };
    let label = passage.label();
    let filter = (ui.link_filter)().trim().to_lowercase();
    let (about, own) = match &*ui.notes.read() {
        Ok(n) => {
            let names: std::collections::HashMap<String, String> = n.notebooks().into_iter().map(|b| (b.id.clone(), b.name.clone())).collect();
            let about: Vec<(Note, barley_core::About, String)> = n.about(&passage).into_iter().map(|(x, h)| (x.clone(), h, names.get(n.notebook_of(x)).cloned().unwrap_or_default())).collect();
            let own: Vec<(String, String, Option<String>)> = n
                .own_notes()
                .into_iter()
                .filter(|x| filter.is_empty() || x.title.to_lowercase().contains(&filter) || x.text.to_lowercase().contains(&filter))
                .take(12)
                .map(|x| (x.id.clone(), x.display_title(), x.links.iter().find(|a| a.overlaps(&passage)).map(|a| a.label())))
                .collect();
            (about, own)
        }
        Err(e) => {
            let e = e.clone();
            return rsx! { div { class: "panel", id: "panel", style: ui.panel_style(), div { class: "message", "Your notes file could not be read: {e}" } } };
        }
    };
    rsx! {
        div { class: "panel", id: "panel", style: ui.panel_style(),
            div { class: "p-head",
                span { class: "note-title", id: "about-title", "Your notes · {label}" }
                button { class: "close", id: "close", onclick: move |_| ui_m.about.set(None), "×" }
            }
            if about.is_empty() {
                p { class: "muted", id: "about-none", "No note links to {label} or names it yet." }
            }
            for (n, how, nb) in about {
                div {
                    class: "res-item about-item",
                    id: "about-{n.id}",
                    onclick: {
                        let n = n.clone();
                        move |_| match n.anchor.as_ref().and_then(|a| a.place()) {
                            // a note on other verses: go there
                            Some(p) => {
                                ui_m.about.set(None);
                                ui.go_to_bible(p);
                            }
                            None => ui.open_note_tab(&n.id, false),
                        }
                    },
                    div { class: "res-title", "{n.display_title()}" }
                    div { class: "muted small",
                        match how {
                            barley_core::About::Linked => "Linked",
                            barley_core::About::Mentions => "Names it",
                        }
                        " · {nb}"
                    }
                }
            }
            div { class: "p-sec", "Link {label} to a note" }
            div { class: "group wrap",
                button { id: "link-new", class: "primary", onclick: move |_| ui.new_linked_note(), "New note" }
                span { class: "muted", "or find one:" }
                input {
                    id: "link-filter",
                    class: "field",
                    placeholder: "Find a note",
                    value: "{ui.link_filter}",
                    oninput: move |e: Event<FormData>| ui_m.link_filter.set(e.value()),
                }
            }
            if own.is_empty() {
                p { class: "muted small", id: "link-none", if filter.is_empty() { "No notes of your own yet." } else { "No note has those words." } }
            }
            for (id, title, linked) in own {
                button {
                    class: if linked.is_some() { "link-item on" } else { "link-item" },
                    id: "link-{id}",
                    onclick: { let id = id.clone(); move |_| ui.toggle_about_link(&id) },
                    match &linked {
                        Some(l) if *l != label => format!("✓ {title} · {l}"),
                        Some(_) => format!("✓ {title}"),
                        None => title.clone(),
                    }
                }
            }
        }
    }
}

/// The picked verses in every Bible, or the whole Passage Guide: also their
/// commentaries, Hebrew and Greek words, names with dictionary articles,
/// what cites them and the user's notes on them.
fn guide_view(ui: Ui) -> Element {
    let Some(gp) = ui.guide.read().clone() else { return rsx! {} };
    let mut ui_m = ui;
    let lib = ui.lib();
    let label = gp.passage.label();
    let head = if gp.full { format!("Passage Guide · {label}") } else { format!("Compare · {label}") };
    let g = match &gp.guide {
        Ok(g) => g.clone(),
        Err(e) => {
            let e = e.clone();
            return rsx! {
                div { class: "panel", id: "panel", style: ui.panel_style(),
                    div { class: "p-head",
                        span { class: "note-title", id: "guide-title", "{head}" }
                        button { class: "close", id: "close", onclick: move |_| ui_m.guide.set(None), "×" }
                    }
                    div { class: "message", id: "guide-error", "{e}" }
                }
            };
        }
    };
    let notes: Vec<(String, String)> = if gp.full {
        ui.notes.read().as_ref().ok().map(|n| n.about(&gp.passage).into_iter().map(|(x, _)| (x.id.clone(), x.display_title())).collect()).unwrap_or_default()
    } else {
        vec![]
    };
    let compare: Vec<(String, String, &'static str, &'static str, String, String)> = g
        .compare
        .iter()
        .map(|c| {
            let e = &lib.entries[c.entry];
            (e.abbrev.clone(), e.title.clone(), lang_class(&lib, c.entry), if e.rtl { "rtl" } else { "ltr" }, e.language.clone(), c.text.clone())
        })
        .collect();
    let comm: Vec<String> = g.commentaries.iter().map(|c| format!("{} · {}", c.title, c.label)).collect();
    let words: Vec<(WordKey, String, String, String)> = g
        .words
        .iter()
        .map(|w| {
            let lemma = match (&w.lemma, &w.translit) {
                (Some(l), Some(t)) => format!("{} {t}", barley_core::bidi::isolate(l)),
                (Some(l), None) => barley_core::bidi::isolate(l),
                _ => w.strongs.clone(),
            };
            let times = if w.count == 1 { format!("only here in {}", lib.entries[w.key.entry].abbrev) } else { format!("{} here, {} in {}", w.here, w.count, lib.entries[w.key.entry].abbrev) };
            (w.key, lemma, w.gloss.clone().unwrap_or_default(), format!("{} · {times}", w.strongs))
        })
        .collect();
    let names: Vec<(String, String, Vec<TextEntry>)> = g
        .names
        .iter()
        .map(|n| {
            let mut titles: Vec<String> = n.articles.iter().map(|a| a.title.clone()).collect();
            titles.dedup();
            (n.name.clone(), titles.join(", "), n.articles.iter().cloned().map(TextEntry::Dictionary).collect())
        })
        .collect();
    let cited: Vec<String> = g.cited.iter().map(|c| format!("{} ({})", c.title, c.entries.len())).collect();
    let (gp_more, gp_comm, gp_cited, gp_notes) = (gp.clone(), gp.clone(), gp.clone(), gp.clone());
    rsx! {
        div { class: "panel tall", id: "panel", style: ui.panel_style(),
            div { class: "p-head",
                span { class: "note-title", id: "guide-title", "{head}" }
                button { class: "close", id: "close", onclick: move |_| ui_m.guide.set(None), "×" }
            }
            if gp.full {
                div { class: "p-sec", "In every Bible" }
            }
            if compare.is_empty() {
                p { class: "muted", id: "compare-none", "No Bible in your library has text here." }
            }
            for (abbrev, title, class, dir, lang, text) in compare {
                div { class: "cmp-item", id: "cmp-{abbrev}",
                    div { class: "cmp-name", title: "{title}", "{abbrev}" }
                    div { class: "cmp-text {class}", dir: "{dir}", lang: "{lang}", "{text}" }
                }
            }
            if !gp.full {
                button { class: "link", id: "guide-more", onclick: move |_| ui.show_guide(gp_more.place, gp_more.verses, true), "The whole Passage Guide…" }
            } else {
                div { class: "p-sec", "Commentaries" }
                if comm.is_empty() {
                    p { class: "muted small", id: "guide-comm-none", if lib.commentaries.is_empty() { "No commentary is installed." } else { "No installed commentary has an entry on these verses." } }
                } else {
                    button { class: "link", id: "guide-comm", onclick: move |_| ui.guide_commentary(&gp_comm), "Read them ({comm.len()})" }
                    for (i, c) in comm.iter().enumerate() {
                        div { class: "muted small", id: "guide-comm-{i}", "{c}" }
                    }
                }
                div { class: "p-sec", "Hebrew and Greek words" }
                if words.is_empty() {
                    p { class: "muted small", id: "guide-words-none", "No Hebrew or Greek text with Strong's numbers has these verses." }
                }
                for (i, (k, lemma, gloss, meta)) in words.into_iter().enumerate() {
                    div { class: "res-item about-item", id: "guide-word-{i}", onclick: move |_| ui.select(k),
                        div { class: "res-title", "{lemma}" if !gloss.is_empty() { span { class: "muted", " · {gloss}" } } }
                        div { class: "muted small", "{meta}" }
                    }
                }
                if !names.is_empty() {
                    div { class: "p-sec", "Names and words in the dictionaries" }
                }
                for (i, (name, titles, entries)) in names.into_iter().enumerate() {
                    div { class: "res-item about-item", id: "guide-name-{i}", onclick: { let name = name.clone(); move |_| ui.open_entries(name.clone(), entries.clone()) },
                        div { class: "res-title", "{name}" }
                        div { class: "muted small", "{titles}" }
                    }
                }
                if !cited.is_empty() {
                    div { class: "p-sec", "Cited elsewhere" }
                    button { class: "link", id: "guide-cited", onclick: move |_| ui.guide_commentary(&gp_cited), "Open the places" }
                    for (i, c) in cited.iter().enumerate() {
                        div { class: "muted small", id: "guide-cited-{i}", "{c}" }
                    }
                }
                div { class: "p-sec", "Your notes" }
                if notes.is_empty() {
                    p { class: "muted small", id: "guide-notes-none", "No note links to these verses or names them." }
                }
                for (id, title) in notes {
                    div { class: "res-item about-item", id: "guide-note-{id}", onclick: { let id = id.clone(); move |_| ui.open_note_tab(&id, false) },
                        div { class: "res-title", "{title}" }
                    }
                }
                button { class: "link", id: "guide-notes", onclick: move |_| ui.guide_notes(&gp_notes), "Link a note…" }
            }
        }
    }
}

/// Writing or changing a note, in the side panel.
fn note_editor_view(ui: Ui) -> Element {
    let Some(ed) = ui.editing.read().clone() else { return rsx! {} };
    let mut ui_m = ui;
    let place = ed.anchor.place();
    let path = ui.notes.read().as_ref().map(|n| n.path().display().to_string()).unwrap_or_default();
    let labels: Vec<barley_core::Label> = ui.notes.read().as_ref().map(|n| n.labels().to_vec()).unwrap_or_default();
    rsx! {
        div { class: "panel", id: "panel", style: ui.panel_style(),
            div { class: "p-head",
                span { class: "note-title", if ed.id.is_some() { "Note on " } else { "New note on " }
                    button {
                        class: "link",
                        id: "note-place",
                        onclick: move |_| {
                            if let Some(p) = place {
                                ui.go(p);
                            }
                        },
                        "{ed.anchor.label()}"
                    }
                }
                button { class: "close", id: "note-close", onclick: move |_| ui.save_note(), "×" }
            }
            textarea {
                // a new element for each note, filled from its children
                key: "{ed.id.clone().unwrap_or_default()}{ed.anchor.start}{ed.anchor.end}",
                id: "note-text",
                class: "note-text",
                oninput: move |e| {
                    if let Some(ed) = ui_m.editing.write().as_mut() {
                        ed.text = e.value();
                    }
                },
                "{ed.initial}"
            }
            div { class: "group wrap note-labels",
                for l in labels {
                    button {
                        id: "note-label-{l.id}",
                        class: if ed.labels.contains(&l.id) { format!("chip on hl-{}", known_colour(&l.colour)) } else { "chip".to_string() },
                        onclick: move |_| {
                            if let Some(ed) = ui_m.editing.write().as_mut() {
                                if let Some(k) = ed.labels.iter().position(|x| *x == l.id) {
                                    ed.labels.remove(k);
                                } else {
                                    ed.labels.push(l.id.clone());
                                }
                            }
                        },
                        if ed.labels.contains(&l.id) { "✓ {l.name}" } else { "{l.name}" }
                    }
                }
            }
            div { class: "group note-actions",
                button { id: "note-save", class: "primary", onclick: move |_| ui.save_note(), "Save" }
                button { id: "note-cancel", onclick: move |_| ui_m.editing.set(None), "Cancel" }
                if let Some(id) = ed.id.clone() {
                    // saved first, then sent as Markdown
                    button {
                        id: "note-send",
                        onclick: move |_| {
                            ui.save_note();
                            if crate::share::CAN_SHARE { ui.share_note(&id) } else { ui.export_note(&id) }
                        },
                        if crate::share::CAN_SHARE { "Share…" } else { "Export…" }
                    }
                }
                if ed.id.is_some() {
                    if ed.confirm_delete {
                        button { id: "note-delete-confirm", class: "danger", onclick: move |_| ui.delete_note(), "Delete for good" }
                    } else {
                        button {
                            id: "note-delete",
                            onclick: move |_| {
                                if let Some(ed) = ui_m.editing.write().as_mut() {
                                    ed.confirm_delete = true;
                                }
                            },
                            "Delete"
                        }
                    }
                }
            }
            p { class: "muted small", "**bold**, *italic*, # heading, - list. References such as John 3:16 become links." }
            p { class: "muted small", "Notes stay on this device, in {path}. They belong to the verses, so they show beside every Bible in your library." }
        }
    }
}

/// The Notes screen: the notebooks, one opened with what it holds, or
/// every note and bookmark matching a search or a label.
fn notes_view(ui: Ui) -> Element {
    let mut ui_m = ui;
    let filter = (ui.notes_filter)();
    let query = (ui.notes_query)();
    let open = (ui.notebook_open)();
    let notes = match &*ui.notes.read() {
        Ok(n) => n.clone(),
        Err(e) => {
            let e = e.clone();
            return rsx! {
                div { class: "shelf", id: "notes",
                    h2 { "Notes" }
                    div { class: "note bad", "Your notes file could not be read, so Barley is leaving it untouched and not saving new notes: {e}" }
                }
            };
        }
    };
    let msg = ui.notes_msg.read().clone();
    let labels = notes.labels().to_vec();
    let names: std::collections::HashMap<String, (String, String)> = labels.iter().map(|l| (l.id.clone(), (l.name.clone(), l.colour.clone()))).collect();
    let searching = !query.trim().is_empty() || filter.is_some();
    let total = notes.all().len();
    let counts = notes.notebook_counts();
    let books: Vec<barley_core::Notebook> = notes.notebooks().into_iter().cloned().collect();
    let naming = ui.notebook_name.read().clone();
    let collecting = notes.active.as_deref().and_then(|a| notes.notebook(a)).map(|b| (b.id.clone(), b.name.clone()));
    rsx! {
        div { class: "shelf", id: "notes",
            h2 { "Notes" }
            match msg {
                Some(Ok(m)) => rsx! { div { class: "note ok", id: "notes-msg", "{m}" } },
                Some(Err(m)) => rsx! { div { class: "note bad", id: "notes-msg", "{m}" } },
                None => rsx! {},
            }
            if let Some((nb, name)) = collecting {
                div { class: "note ok", id: "nb-active",
                    "Collecting in "
                    button { class: "link", onclick: move |_| ui_m.notebook_open.set(Some(nb.clone())), "{name}" }
                    ": new notes, highlights and bookmarks go there. "
                    button { class: "link", id: "nb-stop", onclick: move |_| ui.set_active_notebook(None), "Stop" }
                }
            }
            div { class: "group wrap",
                button {
                    id: "notes-new-note",
                    class: "primary",
                    onclick: {
                        let open = open.clone();
                        move |_| {
                            let nb = open.clone().unwrap_or_else(|| ui.collect_notebook());
                            ui.new_own_note(&nb)
                        }
                    },
                    "New note"
                }
                button { id: "nb-new", onclick: move |_| ui_m.notebook_name.set(Some((None, String::new()))), "New notebook" }
                button { id: "labels-btn", onclick: move |_| ui_m.view.set(View::Labels), "Labels…" }
                if total > 0 {
                    button { id: "export-notes", onclick: move |_| ui.export_notes(), "Export…" }
                }
                button { id: "import-notes", onclick: move |_| ui.import_notes(), "Import…" }
            }
            if let Some((id, name)) = naming {
                div { class: "group wrap", id: "nb-naming",
                    input {
                        id: "nb-name",
                        class: "field",
                        placeholder: "Notebook name",
                        value: "{name}",
                        oninput: { let id = id.clone(); move |e: Event<FormData>| ui_m.notebook_name.set(Some((id.clone(), e.value().replace(['\n', '\r'], "")))) },
                        onkeydown: move |ev: Event<KeyboardData>| {
                            if is_enter(&ev.key()) {
                                ui.save_notebook_name();
                            }
                        },
                    }
                    button { id: "nb-save", class: "primary", onclick: move |_| ui.save_notebook_name(), if id.is_some() { "Rename" } else { "Make notebook" } }
                    button { id: "nb-cancel", onclick: move |_| ui_m.notebook_name.set(None), "Cancel" }
                }
            }
            input {
                id: "notes-search",
                class: "field wide",
                placeholder: "Search all notes",
                value: "{query}",
                oninput: move |e| ui_m.notes_query.set(e.value()),
            }
            div { class: "group wrap filters",
                for l in labels.clone() {
                    button {
                        id: "filter-{l.id}",
                        class: if filter.as_deref() == Some(l.id.as_str()) { format!("chip on hl-{}", known_colour(&l.colour)) } else { format!("chip hl-{}", known_colour(&l.colour)) },
                        onclick: move |_| {
                            let on = ui_m.notes_filter.peek().as_deref() == Some(l.id.as_str());
                            ui_m.notes_filter.set(if on { None } else { Some(l.id.clone()) });
                        },
                        "{l.name}"
                    }
                }
                if searching {
                    button { id: "filter-all", class: "chip", onclick: move |_| { ui_m.notes_filter.set(None); ui_m.notes_query.set(String::new()); }, "× Clear" }
                }
            }
            if searching {
                {
                    let items: Vec<Note> = notes.search(&query, filter.as_deref()).into_iter().cloned().collect();
                    let count = match items.len() { 1 => "1 found".to_string(), n => format!("{n} found") };
                    rsx! {
                        p { class: "muted", id: "notes-count", "{count}" }
                        for n in items {
                            {notes_item_view(ui, n, &names, &books)}
                        }
                    }
                }
            } else if let Some(b) = open.clone().and_then(|id| books.iter().find(|b| b.id == id).cloned()) {
                {notebook_view(ui, &notes, b, &names, &books)}
            } else {
                div { id: "notebooks",
                    for b in books.clone() {
                        button { class: "res-item nb-item", id: "nb-{b.id}", onclick: { let id = b.id.clone(); move |_| ui_m.notebook_open.set(Some(id.clone())) },
                            span { class: "nb-name", "{b.name}" }
                            span { class: "pop-hint", " · {counts.get(&b.id).copied().unwrap_or(0)}" }
                        }
                    }
                }
                p { class: "muted small",
                    "Export saves all your notes, notebooks, bookmarks and labels in one file, as a backup or to import on another device. Import adds the ones from such a file to yours: where both have one, the newer version is kept, and one deleted on either device stays deleted."
                }
            }
        }
    }
}

/// A notebook opened: its notes, then what it holds on verses.
fn notebook_view(ui: Ui, notes: &Notes, b: barley_core::Notebook, names: &std::collections::HashMap<String, (String, String)>, books: &[barley_core::Notebook]) -> Element {
    let mut ui_m = ui;
    let items: Vec<Note> = notes.in_notebook(&b.id).into_iter().cloned().collect();
    let default = barley_core::DEFAULT_NOTEBOOKS.iter().any(|(d, _)| *d == b.id);
    let deleting = (ui.notebook_delete)();
    let (id1, id2, id3, id4, name) = (b.id.clone(), b.id.clone(), b.id.clone(), b.id.clone(), b.name.clone());
    let active = notes.active.as_deref() == Some(b.id.as_str());
    rsx! {
        button { class: "link", id: "nb-back", onclick: move |_| ui_m.notebook_open.set(None), "‹ All notebooks" }
        h3 { class: "nb-title", id: "nb-title", "{b.name}" }
        div { class: "group wrap",
            button { id: "nb-rename", onclick: move |_| ui_m.notebook_name.set(Some((Some(id1.clone()), name.clone()))), "Rename" }
            if !default {
                button { id: "nb-delete", onclick: move |_| ui_m.notebook_delete.set(true), "Delete…" }
            }
            button {
                id: "nb-journal",
                class: if b.journal { "toggle on" } else { "" },
                onclick: { let (id, on) = (b.id.clone(), b.journal); move |_| ui.set_journal(&id, !on) },
                if b.journal { "✓ Journal" } else { "Journal" }
            }
            if !items.is_empty() {
                button { id: "nb-export", onclick: { let id = b.id.clone(); move |_| ui.export_notebook(&id) }, "Export as Markdown…" }
            }
            if active {
                button { id: "nb-collect", class: "toggle on", onclick: move |_| ui.set_active_notebook(None), "✓ Collecting here" }
            } else {
                button { id: "nb-collect", onclick: move |_| ui.set_active_notebook(Some(id4.clone())), "Collect here" }
            }
        }
        if b.journal {
            p { class: "muted small", id: "nb-journal-note", "A journal: new notes here are titled with the day, and listed in the order written." }
        }
        if active {
            p { class: "muted small", id: "nb-collect-note", "While collecting here, new notes, verse notes, highlights and bookmarks go to this notebook on this device." }
        }
        if deleting {
            div { class: "note bad", id: "nb-deleting",
                p { "Delete “{b.name}”? What it holds can go back to the usual notebooks (Quick notes, Verse notes, Highlights, Bookmarks), or be deleted with it." }
                div { class: "group wrap",
                    button { id: "nb-delete-keep", onclick: move |_| ui.delete_notebook(&id2, false), "Delete the notebook, keep its notes" }
                    button { id: "nb-delete-all", class: "danger", onclick: move |_| ui.delete_notebook(&id3, true), "Delete it and everything in it" }
                    button { id: "nb-delete-cancel", onclick: move |_| ui_m.notebook_delete.set(false), "Cancel" }
                }
            }
        }
        if items.is_empty() {
            p { class: "muted", id: "nb-empty", "Nothing here yet. New note writes one here; notes, highlights and bookmarks can be moved here from anywhere." }
        }
        for n in items {
            {notes_item_view(ui, n, names, books)}
        }
    }
}

/// The notebooks to choose from, for a record being moved.
fn notebook_picker(ui: Ui, note: &str, current: &str, books: &[barley_core::Notebook]) -> Element {
    rsx! {
        div { class: "group wrap nb-picker", id: "nb-picker",
            for b in books.iter().cloned() {
                button {
                    class: if b.id == current { "chip on" } else { "chip" },
                    id: "move-to-{b.id}",
                    onclick: { let note = note.to_string(); move |_| ui.move_to_notebook(&note, &b.id) },
                    "{b.name}"
                }
            }
        }
    }
}

/// A note, highlight or bookmark in a list: a note of its own opens in its
/// tab; one on verses goes there.
fn notes_item_view(ui: Ui, n: Note, names: &std::collections::HashMap<String, (String, String)>, books: &[barley_core::Notebook]) -> Element {
    let mut ui_m = ui;
    let place = n.anchor.as_ref().and_then(|a| a.place());
    let own = n.anchor.is_none();
    let n2 = n.clone();
    let chips: Vec<(String, String)> = n.labels.iter().filter_map(|l| names.get(l).cloned()).collect();
    let moving = ui.moving.read().as_deref() == Some(n.id.as_str());
    let current = n.notebook.clone();
    let heading = match (&n.anchor, n.bookmark) {
        (None, _) => n.display_title(),
        (Some(a), true) => format!("Bookmark · {}", a.label()),
        (Some(a), false) => a.label(),
    };
    let id = n.id.clone();
    let date = barley_core::notes::export_name_at(n.modified).trim_start_matches("barley-notes-").trim_end_matches(".json").to_string();
    rsx! {
        div { class: "item notes-item", id: "notes-{n.id}",
            div { class: "item-main",
                div { class: "group wrap",
                    button {
                        class: "link item-title",
                        id: "open-{n.id}",
                        onclick: {
                            let id = n.id.clone();
                            move |_| {
                                if own {
                                    ui.open_note_tab(&id, false);
                                } else if let Some(p) = place {
                                    ui.go(p);
                                }
                            }
                        },
                        "{heading}"
                    }
                    for (name, colour) in chips {
                        span { class: "chip small hl-{known_colour(&colour)}", "{name}" }
                    }
                }
                if n.conflict {
                    div { class: "conflict", {CONFLICT_NOTE} }
                }
                if own {
                    div { class: "muted small", "{date}" }
                }
                {note_text_view(ui, &short_title(&preview_text(&n.text), 160))}
                if moving {
                    {notebook_picker(ui, &n.id, &current, books)}
                }
            }
            div { class: "item-side",
                if !n.bookmark {
                    button {
                        class: "notes-edit",
                        id: "edit-{n.id}",
                        onclick: move |_| {
                            if let Some(p) = place {
                                ui.go(p);
                            }
                            ui.edit_note(&n2);
                        },
                        if n.has_text() || own { "Edit" } else { "Add note" }
                    }
                }
                button {
                    class: "notes-edit",
                    id: "move-{n.id}",
                    onclick: move |_| {
                        let on = ui_m.moving.peek().as_deref() == Some(id.as_str());
                        ui_m.moving.set(if on { None } else { Some(id.clone()) });
                    },
                    "Move…"
                }
                if n.has_text() || own {
                    // one note, as Markdown, to another app (Android) or a file
                    button {
                        class: "notes-edit",
                        id: "share-{n.id}",
                        onclick: { let id = n.id.clone(); move |_| if crate::share::CAN_SHARE { ui.share_note(&id) } else { ui.export_note(&id) } },
                        if crate::share::CAN_SHARE { "Share…" } else { "Export…" }
                    }
                }
            }
        }
    }
}

/// A note's text on one line for a list: its lines joined, without the
/// Markdown marks that start a line (`# `, `- `), so a heading doesn't make
/// the whole preview one.
fn preview_text(text: &str) -> String {
    text.lines()
        .map(|l| {
            let l = l.trim();
            let l = l.trim_start_matches('#').trim_start();
            l.strip_prefix("- ").unwrap_or(l)
        })
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// A note of its own, in its tab: read, with its references as links, or
/// written. Its notebook can be changed here.
fn note_tab_view(ui: Ui, tab: &str) -> Element {
    let mut ui_m = ui;
    let id = tab.strip_prefix(NOTE_TAB).unwrap_or_default().to_string();
    let (note, books, current) = match &*ui.notes.read() {
        Ok(n) => {
            let note = n.get(&id).cloned();
            let current = note.as_ref().map(|x| n.notebook_of(x).to_string()).unwrap_or_default();
            (note, n.notebooks().into_iter().cloned().collect::<Vec<_>>(), current)
        }
        Err(e) => return rsx! { div { class: "message", "Your notes file could not be read: {e}" } },
    };
    let Some(note) = note else {
        let tab = tab.to_string();
        return rsx! {
            div { class: "booktab", id: "note-tab",
                p { class: "muted", "This note was deleted." }
                button { id: "note-tab-close", onclick: move |_| ui.close_tab(&tab), "Close" }
            }
        };
    };
    let draft = ui.note_draft.read().clone().filter(|d| d.id == id);
    let nb_name = books.iter().find(|b| b.id == current).map(|b| b.name.clone()).unwrap_or_default();
    let moving = ui.moving.read().as_deref() == Some(id.as_str());
    let (id1, id2, id3, id4) = (id.clone(), id.clone(), id.clone(), id.clone());
    let place = note.anchor.as_ref().and_then(|a| a.place());
    let writing = draft.is_some();
    let links = note.links.clone();
    rsx! {
        div { class: "booktab notetab", id: "note-tab",
            if let Some(d) = draft {
                input {
                    id: "note-title-input",
                    class: "field wide note-title-field",
                    placeholder: "Title",
                    value: "{d.title}",
                    oninput: move |e: Event<FormData>| ui.note_changed(Some(e.value().replace(['\n', '\r'], " ")), None),
                }
                div { class: "note-body-wrap",
                    // a new element for each note, and when Barley changes the
                    // text: Blitz fills a textarea from its children only once
                    for rev in [d.rev] {
                        textarea {
                            key: "{id}-{rev}",
                            id: "note-body",
                            class: "note-text note-body",
                            oninput: move |e: Event<FormData>| ui.note_changed(None, Some(e.value())),
                            "{d.initial}"
                        }
                    }
                }
                div { class: "group note-actions",
                    button { id: "note-done", class: "primary", onclick: move |_| ui.finish_note(), "Done" }
                    if d.confirm_delete {
                        button { id: "note-tab-delete-confirm", class: "danger", onclick: move |_| ui.delete_own_note(&id1), "Delete for good" }
                    } else {
                        button {
                            id: "note-tab-delete",
                            onclick: move |_| {
                                if let Some(d) = ui_m.note_draft.write().as_mut() {
                                    d.confirm_delete = true;
                                }
                            },
                            "Delete"
                        }
                    }
                }
                p { class: "muted small", "Saved as you write. **bold**, *italic*, # heading, - list. References such as John 3:16 become links." }
            } else {
                div { class: "toc-title note-heading", id: "note-heading", "{note.display_title()}" }
                if note.conflict {
                    div { class: "conflict", {CONFLICT_NOTE} }
                }
                if note.has_text() {
                    div { class: "note-read", id: "note-read", {note_text_view(ui, &note.text)} }
                } else {
                    p { class: "muted", id: "note-empty", "Nothing written yet." }
                }
                div { class: "group wrap",
                    button { id: "note-edit", class: "primary", onclick: move |_| ui.open_note_tab(&id2, true), "Edit" }
                    button { id: "note-copy", onclick: { let id = id.clone(); move |_| ui.copy_note(&id) }, "Copy" }
                    if crate::share::CAN_SHARE {
                        button { id: "note-share", onclick: { let id = id.clone(); move |_| ui.share_note(&id) }, "Share…" }
                    }
                    button { id: "note-export", onclick: { let id = id.clone(); move |_| ui.export_note(&id) }, "Export…" }
                }
            }
            if let Some(p) = place {
                div { class: "muted small", "On " button { class: "link", onclick: move |_| ui.go_to_bible(p), "{p.label()}" } }
            }
            div { class: "note-nb",
                span { class: "muted", "Notebook: " }
                button {
                    class: "link",
                    id: "note-notebook",
                    onclick: move |_| {
                        let on = ui_m.moving.peek().as_deref() == Some(id3.as_str());
                        ui_m.moving.set(if on { None } else { Some(id3.clone()) });
                    },
                    "{nb_name}"
                }
            }
            if moving {
                {notebook_picker(ui, &id, &current, &books)}
            }
            if writing || !links.is_empty() {
                div { class: "note-links", id: "note-links",
                    span { class: "muted", "Passages: " }
                    for (i, a) in links.into_iter().enumerate() {
                        span { class: "passage",
                            button {
                                class: "link",
                                id: "passage-{i}",
                                onclick: { let a = a.clone(); move |_| if let Some(p) = a.place() { ui.go_to_bible(p) } },
                                "{a.label()}"
                            }
                            if writing {
                                button {
                                    class: "unlink",
                                    id: "insert-{i}",
                                    title: "Put its text in the note",
                                    onclick: { let a = a.clone(); move |_| ui.insert_passage(&a) },
                                    "+ text"
                                }
                                button {
                                    class: "unlink",
                                    id: "unlink-{i}",
                                    onclick: { let (id, a) = (id.clone(), a.clone()); move |_| { ui.with_notes(|n| n.toggle_link(&id, a.clone())); } },
                                    "×"
                                }
                            }
                        }
                    }
                }
            }
            if writing {
                div { class: "group passage-add",
                    span { class: "muted", "Link a passage:" }
                    input {
                        id: "passage-input",
                        class: "field",
                        placeholder: "Romans 8:28–30",
                        value: "{ui.passage_text}",
                        oninput: move |e: Event<FormData>| ui_m.passage_text.set(e.value()),
                        onkeydown: { let id = id4.clone(); move |e: Event<KeyboardData>| if is_enter(&e.key()) { ui.link_typed_passages(&id) } },
                    }
                    button { id: "passage-add", onclick: move |_| ui.link_typed_passages(&id4), "Link" }
                }
            }
        }
    }
}

/// The arrangement on the screen and the workspaces saved, read so that
/// a component showing whether it changed follows each change.
fn layout_now(ui: Ui) -> barley_core::Reading {
    let lib = ui.lib();
    barley_core::Reading {
        hidden: ui.visible.read().iter().zip(&lib.entries).filter(|(v, _)| !**v).map(|(_, e)| e.id.clone()).collect(),
        interlinear: *ui.interlinear.read(),
        tabs: ui.tabs.read().clone(),
        panes: ui.work.read().clone(),
        workspace: ui.workspace.read().clone(),
        workspaces: ui.workspaces.read().clone(),
        ..Default::default()
    }
}

/// How many tabs and panes a layout has, in words.
fn layout_size(w: &barley_core::reading::Workspace) -> String {
    let tabs = w.tabs.len() + w.panes.iter().map(|p| p.tabs.len()).sum::<usize>();
    let mut s = if tabs == 1 { "1 tab".to_string() } else { format!("{tabs} tabs") };
    match w.panes.len() {
        0 => {}
        1 => s.push_str(" · 1 pane"),
        n => s.push_str(&format!(" · {n} panes")),
    }
    s
}

/// The Workspaces screen (D35): saved arrangements of tabs and panes,
/// opened as saved and changed only when saved.
fn workspaces_view(ui: Ui) -> Element {
    let mut ui_m = ui;
    let now = layout_now(ui);
    let names = now.workspace_names();
    let changed = now.workspace_changed();
    let last = now.workspace.clone();
    let edit = (ui.ws_edit)();
    let asking = (ui.ws_delete)();
    let msg = (ui.ws_msg)();
    let form = |renaming: Option<String>, typed: String| {
        let save_label = if renaming.is_some() { "Rename" } else { "Save" };
        let save = move || {
            let typed = ui.ws_edit.peek().as_ref().map(|e| e.1.clone()).unwrap_or_default();
            match renaming.clone() {
                Some(from) => ui.change_workspace(WsChange::Rename(from, typed)),
                None => ui.change_workspace(WsChange::SaveNew(typed)),
            }
        };
        let save2 = save.clone();
        rsx! {
            div { class: "label-form", id: "ws-form",
                input {
                    id: "ws-name",
                    class: "field wide",
                    placeholder: "Name (e.g. Sermon preparation)",
                    value: "{typed}",
                    oninput: move |e| {
                        if let Some(ed) = ui_m.ws_edit.write().as_mut() {
                            ed.1 = e.value();
                        }
                    },
                    onkeydown: move |e: Event<KeyboardData>| {
                        if is_enter(&e.key()) {
                            save2();
                        }
                    },
                }
                div { class: "group wrap",
                    button { id: "ws-save", class: "primary", onclick: move |_| save(), "{save_label}" }
                    button { id: "ws-cancel", onclick: move |_| { ui_m.ws_edit.set(None); ui_m.ws_msg.set(None); }, "Cancel" }
                }
            }
        }
    };
    rsx! {
        div { class: "shelf", id: "workspaces",
            h2 { "Workspaces" }
            if let Some(m) = msg {
                div { class: "note bad", id: "ws-msg", "{m}" }
            }
            p { class: "muted small", "A workspace is a saved arrangement of tabs and panes. Opening one sets them out as saved; your place in the Bible stays where it is. It changes only when you save it." }
            div { class: "group",
                button {
                    id: "ws-new",
                    class: "primary",
                    onclick: move |_| { ui_m.ws_edit.set(Some((None, String::new()))); ui_m.ws_delete.set(None); ui_m.ws_msg.set(None); },
                    "Save this layout as a workspace"
                }
            }
            if let Some((None, typed)) = edit.clone() {
                {form(None, typed)}
            }
            if names.is_empty() && edit.is_none() {
                p { class: "muted small", id: "ws-none", "No workspaces saved yet." }
            }
            for (i, name) in names.iter().cloned().enumerate() {
                if let Some((Some(from), typed)) = edit.clone().filter(|e| e.0.as_deref() == Some(name.as_str())) {
                    {form(Some(from), typed)}
                } else {
                    div { class: if name == last { "item on" } else { "item" }, id: "ws-{i}",
                        div { class: "item-main",
                            div { class: "item-title", id: "ws-name-{i}", "{name}" }
                            div { class: "item-sub", id: "ws-sub-{i}",
                                {now.workspaces.iter().find(|w| w.name == name).map(layout_size).unwrap_or_default()}
                                if name == last && changed { " · open, changed since saved" } else if name == last { " · open" } else { "" }
                            }
                        }
                        if name != last {
                            button { id: "ws-use-{i}", class: "primary", onclick: { let n = name.clone(); move |_| ui.change_workspace(WsChange::Open(n.clone())) }, "Open" }
                        }
                        button {
                            id: "ws-rename-{i}",
                            onclick: { let n = name.clone(); move |_| { ui_m.ws_edit.set(Some((Some(n.clone()), n.clone()))); ui_m.ws_delete.set(None); ui_m.ws_msg.set(None); } },
                            "Rename"
                        }
                        button { id: "ws-delete-{i}", onclick: { let n = name.clone(); move |_| { ui_m.ws_delete.set(Some(n.clone())); ui_m.ws_edit.set(None); } }, "Delete" }
                    }
                    if name == last && changed {
                        div { class: "group ws-changed",
                            button { id: "ws-update-{i}", class: "primary", onclick: { let n = name.clone(); move |_| ui.change_workspace(WsChange::Save(n.clone())) }, "Save changes" }
                            button { id: "ws-use-{i}", title: "Set it out as saved again", onclick: { let n = name.clone(); move |_| ui.change_workspace(WsChange::Open(n.clone())) }, "Undo changes" }
                        }
                    }
                    if asking.as_deref() == Some(name.as_str()) {
                        div { class: "note", id: "ws-ask",
                            "Delete {name}? What is on the screen now stays as it is."
                            div { class: "group",
                                button { id: "ws-delete-yes", class: "danger", onclick: { let n = name.clone(); move |_| ui.change_workspace(WsChange::Delete(n.clone())) }, "Delete" }
                                button { id: "ws-delete-no", onclick: move |_| ui_m.ws_delete.set(None), "Keep it" }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Labels: make, rename, recolour, restyle, reorder and delete them.
fn labels_view(ui: Ui) -> Element {
    let mut ui_m = ui;
    let (labels, counts) = match &*ui.notes.read() {
        Ok(n) => {
            let labels = n.labels().to_vec();
            let counts: Vec<(usize, usize)> = labels.iter().map(|l| (n.search("", Some(&l.id)).len(), n.only_label_count(&l.id))).collect();
            (labels, counts)
        }
        Err(e) => {
            let e = e.clone();
            return rsx! { div { class: "shelf", id: "labels", h2 { "Labels" } div { class: "note bad", "Your notes file could not be read: {e}" } } };
        }
    };
    let edit = (ui.label_edit)();
    let msg = ui.notes_msg.read().clone();
    rsx! {
        div { class: "shelf", id: "labels",
            h2 { "Labels" }
            if let Some(Err(m)) = msg {
                div { class: "note bad", id: "labels-msg", "{m}" }
            }
            p { class: "muted small", "Labels mark verses: pick verses, then Label. Each label has a colour and shows as a highlight, a marker beside the verse, or an underline." }
            div { class: "group",
                button {
                    id: "label-new",
                    class: "primary",
                    onclick: move |_| ui_m.label_edit.set(Some(LabelEdit { id: None, name: String::new(), colour: "teal".into(), style: Style::Highlight, confirm_delete: false })),
                    "New label"
                }
            }
            if let Some(ed) = edit.clone().filter(|e| e.id.is_none()) {
                {label_form(ui, ed, 0)}
            }
            for (i, (l, (count, only))) in labels.into_iter().zip(counts).enumerate() {
                if edit.as_ref().and_then(|e| e.id.as_deref()) == Some(l.id.as_str()) {
                    {label_form(ui, edit.clone().expect("editing"), only)}
                } else {
                    div { class: "item", id: "label-{l.id}",
                        span { class: "swatch-box hl-{known_colour(&l.colour)} mk-{known_colour(&l.colour)}", "" }
                        div { class: "item-main",
                            div { class: "item-title", "{l.name}" }
                            div { class: "item-sub", "{l.style.name()} · {bookmarks(count)}" }
                        }
                        if i > 0 {
                            button { class: "nav-small", onclick: { let id = l.id.clone(); move |_| ui.move_label(&id, -1) }, "↑" }
                        }
                        button {
                            id: "label-edit-{l.id}",
                            onclick: move |_| ui_m.label_edit.set(Some(LabelEdit { id: Some(l.id.clone()), name: l.name.clone(), colour: l.colour.clone(), style: l.style, confirm_delete: false })),
                            "Edit"
                        }
                    }
                }
            }
        }
    }
}

/// The form for a new or changed label. `only`: bookmarks that have no
/// text and no other label (deleting the label could delete them too).
fn label_form(ui: Ui, ed: LabelEdit, only: usize) -> Element {
    let mut ui_m = ui;
    let existing = ed.id.is_some();
    rsx! {
        div { class: "label-form", id: "label-form",
            input {
                id: "label-name",
                class: "field wide",
                placeholder: "Name (e.g. Promises)",
                value: "{ed.name}",
                oninput: move |e| {
                    if let Some(ed) = ui_m.label_edit.write().as_mut() {
                        ed.name = e.value();
                    }
                },
            }
            div { class: "group wrap swatches",
                for c in barley_core::notes::COLOURS.iter().copied() {
                    button {
                        id: "label-colour-{c}",
                        class: if ed.colour == c { format!("swatch on hl-{c}") } else { format!("swatch hl-{c}") },
                        onclick: move |_| {
                            if let Some(ed) = ui_m.label_edit.write().as_mut() {
                                ed.colour = c.to_string();
                            }
                        },
                        if ed.colour == c { "✓ {capitalise(c)}" } else { "{capitalise(c)}" }
                    }
                }
            }
            div { class: "group wrap",
                for st in Style::ALL {
                    button {
                        id: "label-style-{st.name()}",
                        class: if ed.style == st { "toggle on" } else { "toggle" },
                        onclick: move |_| {
                            if let Some(ed) = ui_m.label_edit.write().as_mut() {
                                ed.style = st;
                            }
                        },
                        "{st.name()}"
                    }
                }
            }
            div { class: "group wrap note-actions",
                button { id: "label-save", class: "primary", onclick: move |_| ui.save_label(), "Save" }
                button { id: "label-cancel", onclick: move |_| ui_m.label_edit.set(None), "Cancel" }
                if existing {
                    if ed.confirm_delete {
                        if only > 0 {
                            button { id: "label-delete-only", class: "danger", onclick: move |_| ui.delete_label(false), "Delete the label only" }
                            button { id: "label-delete-all", class: "danger", onclick: move |_| ui.delete_label(true), "Delete it and {bookmarks(only)}" }
                        } else {
                            button { id: "label-delete-only", class: "danger", onclick: move |_| ui.delete_label(false), "Delete for good" }
                        }
                    } else {
                        button {
                            id: "label-delete",
                            onclick: move |_| {
                                if let Some(ed) = ui_m.label_edit.write().as_mut() {
                                    ed.confirm_delete = true;
                                }
                            },
                            "Delete"
                        }
                    }
                }
            }
        }
    }
}

fn size_label(bytes: u64) -> String {
    if bytes >= 1_000_000 {
        format!("{:.1} MB", bytes as f64 / 1e6)
    } else {
        format!("{} KB", bytes.div_ceil(1000))
    }
}

/// Installed resources, trusted publishers, and what nearby sources offer.
/// The kinds of resource the Library can filter by: (profile, chip label).
const KINDS: [(&str, &str); 6] =
    [("bible", "Bibles"), ("commentary", "Commentaries"), ("dictionary", "Dictionaries"), ("lexicon", "Lexicons"), ("book", "Books"), ("other", "Other")];

/// The filter an offer falls under.
fn offer_kind(o: &Offer) -> &'static str {
    let p = o.profile.as_deref().unwrap_or("");
    KINDS.iter().map(|k| k.0).find(|k| *k == p && *k != "other").unwrap_or("other")
}

fn library_view(ui: Ui) -> Element {
    let sh = ui.shelf.read().clone();
    let mut ui_m = ui;
    // the kinds on offer, for the filter chips; a kind with nothing left shows all
    let offers = || {
        sh.sources.iter().filter_map(|(_, s)| s.as_ref().ok()).chain(sh.remotes.iter().filter_map(|(_, s)| s.as_ref()?.as_ref().ok())).flat_map(|s| s.offers.iter())
    };
    let kinds: Vec<(&'static str, &'static str)> = KINDS.iter().copied().filter(|(k, _)| offers().any(|o| offer_kind(o) == *k)).collect();
    let kind = if kinds.iter().any(|k| k.0 == sh.kind) { sh.kind } else { "all" };
    let filter = rsx! {
        if kinds.len() > 1 {
            div { class: "chips", id: "kind-chips",
                button { class: if kind == "all" { "chip on" } else { "chip" }, id: "kind-all", onclick: move |_| ui_m.shelf.write().kind = "all", "All" }
                for (k, label) in kinds.iter().copied() {
                    button { class: if kind == k { "chip on" } else { "chip" }, id: "kind-{k}", onclick: move |_| ui_m.shelf.write().kind = k, "{label}" }
                }
            }
        }
    };
    let filter2 = filter.clone();
    let offer_note = sh.offer_note.clone();
    rsx! {
        div { class: "shelf", id: "shelf",
            h2 { "Library" }
            match &sh.note {
                Some(Ok(m)) => rsx! { div { class: "note ok", id: "shelf-note", "{m}" } },
                Some(Err(m)) => rsx! { div { class: "note bad", id: "shelf-note", "{m}" } },
                None => rsx! {},
            }
            h3 { "Installed" }
            if sh.installed.is_empty() {
                p { class: "muted", "Nothing installed yet." }
            }
            for r in sh.installed.iter().cloned() {
                div { class: "item", id: "installed-{r.id}",
                    div { class: "item-main",
                        div { class: "item-title", "{r.title}" }
                        div { class: "item-sub",
                            "{r.version} · {r.license} · {size_label(r.bytes)} · "
                            if r.verified() {
                                span { class: "ok", "verified, signed by {r.signers.join(\", \")}" }
                            } else {
                                span { class: "warn", "your own file, not verified" }
                            }
                        }
                    }
                    if sh.confirm_remove.as_deref() == Some(r.id.as_str()) {
                        button {
                            class: "danger",
                            id: "confirm-remove-{r.id}",
                            onclick: {
                                let r2 = r.clone();
                                move |_| ui.remove(&r2)
                            },
                            "Remove for good"
                        }
                        button { onclick: move |_| ui_m.shelf.write().confirm_remove = None, "Keep" }
                    } else {
                        button {
                            id: "remove-{r.id}",
                            onclick: {
                                let id = r.id.clone();
                                move |_| ui_m.shelf.write().confirm_remove = Some(id.clone())
                            },
                            "Remove"
                        }
                    }
                }
            }

            h3 { "Trusted publishers" }
            if let Some(e) = &sh.trust_error {
                div { class: "note bad", "The trust file could not be read: {e}" }
            } else if sh.trusted.is_empty() && sh.keys.is_empty() {
                p { class: "muted", "No trusted publishers yet. Barley only installs packs signed by a key you trust." }
            } else {
                if !sh.trusted.is_empty() {
                    p { "{sh.trusted.join(\" · \")}" }
                }
                for k in sh.keys.iter().cloned() {
                    div { class: "item", id: "key-{k.id}",
                        div { class: "item-main",
                            div { class: "item-title", "{k.name}" }
                            div { class: "item-sub", "{k.fingerprint}" }
                        }
                        if sh.confirm_key.as_deref() == Some(k.fingerprint.as_str()) {
                            button {
                                class: "danger",
                                id: "confirm-key-{k.id}",
                                onclick: {
                                    let k2 = k.clone();
                                    move |_| ui.remove_key(&k2)
                                },
                                "Stop trusting"
                            }
                            button { onclick: move |_| ui_m.shelf.write().confirm_key = None, "Keep" }
                        } else {
                            button {
                                id: "remove-key-{k.id}",
                                onclick: {
                                    let f = k.fingerprint.clone();
                                    move |_| ui_m.shelf.write().confirm_key = Some(f.clone())
                                },
                                "Remove"
                            }
                        }
                    }
                }
            }
            p { class: "muted",
                if cfg!(target_os = "android") {
                    "To add a publisher, such as your church, choose their .pub file below with Choose files."
                } else {
                    "To add a publisher, such as your church, paste their key (a line starting with sheaf-key) or choose their .pub file below."
                }
            }
            if !cfg!(target_os = "android") {
                div { class: "group",
                    input {
                        id: "key-text",
                        class: "field wide",
                        value: "{sh.key_text}",
                        oninput: move |e| ui_m.shelf.write().key_text = e.value().replace(['\n', '\r'], ""),
                        onkeydown: move |e| {
                            if is_enter(&e.key()) {
                                ui.check_key();
                            }
                        },
                    }
                    button { id: "check-key", onclick: move |_| ui.check_key(), "Add publisher key" }
                }
            }
            if let Some(k) = sh.pending_key.clone() {
                {key_view(ui, k, true)}
            }
            for (path, k) in sh.key_files.iter().cloned() {
                match k {
                    Ok(k) if !k.trusted => rsx! { {key_view(ui, k, false)} },
                    Ok(_) => rsx! {},
                    Err(e) => rsx! { div { class: "note bad", "{file_label(&path)}: {e}" } },
                }
            }

            h3 { "Get resources" }
            p { class: "muted",
                if cfg!(target_os = "android") {
                    "Choose pack files or a folder (for example a repository on a USB stick or SD card), or open a .sheafpack with Barley from another app. Everything is checked before it is installed, wherever it came from. You can also choose files of your own that nobody signed (.sheaf, or a .sheafpack from Sheaf Converter), for example a Bible you converted."
                } else {
                    "Choose pack files or a folder, or type a path. Barley also looks on USB sticks and SD cards and in {sh.inbox}. Everything is checked before it is installed, wherever it came from. You can also choose files of your own that nobody signed (.sheaf, or a .sheafpack from Sheaf Converter), for example a Bible you converted."
                }
            }
            div { class: "group",
                button { id: "pick-files", class: "primary", onclick: move |_| ui.pick(crate::picker::Pick::Files), "Choose files…" }
                button { id: "pick-folder", onclick: move |_| ui.pick(crate::picker::Pick::Folder), "Choose folder…" }
                button { id: "refresh", onclick: move |_| ui.refresh_shelf(), "Refresh" }
            }
            if !cfg!(target_os = "android") {
            div { class: "group",
                input {
                    id: "source-path",
                    class: "field wide",
                    value: "{sh.path_text}",
                    oninput: move |e| ui_m.shelf.write().path_text = e.value().replace(['\n', '\r'], ""),
                    onkeydown: move |e| {
                        if is_enter(&e.key()) {
                            let p = ui.shelf.peek().path_text.clone();
                            ui.look_in(&p);
                        }
                    },
                }
                button { id: "look-in", onclick: move |_| { let p = ui.shelf.peek().path_text.clone(); ui.look_in(&p); }, "Look in path" }
            }
            }
            for (path, f) in sh.personal.iter().cloned() {
                {personal_view(ui, path, f, &sh)}
            }
            if sh.sources.is_empty() && sh.personal.is_empty() {
                p { class: "muted", "No packs or repositories found." }
            }
            if sh.inbox_bytes > 0 {
                div { class: "group",
                    span { class: "muted", "Received files take {size_label(sh.inbox_bytes)}." }
                    button { id: "clear-inbox", onclick: move |_| ui.clear_inbox(), "Clear received files" }
                }
            }
            if !sh.sources.is_empty() {
                {filter}
            }
            for (path, src) in sh.sources.iter().cloned() {
                {source_view(ui, path, src, sh.busy.clone(), kind, offer_note.clone())}
            }

            h3 { "Online repositories" }
            p { class: "muted",
                "Barley downloads a repository's whole catalogue, so the server never learns what you look at, and downloads a resource only when you install it. Everything is verified the same way as from a USB stick. "
                if sh.use_tor {
                    "Downloads go through the Tor running on this device, which hides who is asking."
                } else {
                    "To hide who is asking, or where Tor is blocked, run Orbot (Android, with its bridges if needed) or Tor Browser (computer) and turn Tor on. With Orbot in VPN mode, leave this off: Orbot already covers Barley."
                }
            }
            div { class: "group",
                button { id: "use-tor", class: if sh.use_tor { "toggle on" } else { "toggle" }, onclick: move |_| ui.toggle_tor(), if sh.use_tor { "Tor: on" } else { "Tor: off" } }
                if sh.use_tor {
                    span { class: "muted", id: "tor-status", "{sh.tor_status}" }
                }
            }
            div { class: "group",
                input {
                    id: "remote-url",
                    class: "field wide",
                    value: "{sh.remote_text}",
                    oninput: move |e| {
                        let v = e.value();
                        if v.contains(['\n', '\r']) {
                            let v = v.replace(['\n', '\r'], "");
                            ui.add_remote(&v);
                        } else {
                            ui_m.shelf.write().remote_text = v;
                        }
                    },
                    onkeydown: move |e| {
                        if is_enter(&e.key()) {
                            let t = ui.shelf.peek().remote_text.clone();
                            ui.add_remote(&t);
                        }
                    },
                }
                button { id: "add-remote", onclick: move |_| { let t = ui.shelf.peek().remote_text.clone(); ui.add_remote(&t); }, "Add repository" }
            }
            if let Some(b) = &sh.net_busy {
                div { class: "note ok", id: "net-busy", "{b}" }
            }
            if sh.remotes.iter().any(|(_, s)| s.is_some()) {
                {filter2}
            }
            if sh.remotes.is_empty() {
                p { class: "muted", "No online repositories yet. Add an https:// address (or an http://….onion address with Tor on)." }
            }
            for (url, src) in sh.remotes.iter().cloned() {
                div { class: "source remote",
                    div { class: "group",
                        span { class: "source-head", "{url}" }
                        button {
                            class: "refresh-remote",
                            onclick: {
                                let u = url.clone();
                                move |_| ui.refresh_remote(u.clone())
                            },
                            "Refresh"
                        }
                        button {
                            onclick: {
                                let u = url.clone();
                                move |_| ui.remove_remote(&u)
                            },
                            "Remove"
                        }
                    }
                    match src {
                        None => rsx! { p { class: "muted", "Not fetched yet: press Refresh." } },
                        Some(src) => rsx! { {source_view(ui, PathBuf::from(&url), src, sh.busy.clone(), kind, offer_note.clone())} },
                    }
                }
            }
        }
    }
}

fn file_label(p: &std::path::Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// A publisher key the user may decide to trust.
fn key_view(ui: Ui, k: KeyInfo, typed: bool) -> Element {
    let mut ui_m = ui;
    rsx! {
        div { class: "source", id: "new-key-{k.id}",
            div { class: "source-head", "Publisher key: {k.name}" }
            p { "Fingerprint: {k.fingerprint}" }
            p { class: "muted",
                "Anyone can make a key with any name. Compare the fingerprint with one the publisher gave you another way, for example in person. If you trust this key, Barley will install any pack signed by it."
            }
            if k.same_name {
                div { class: "note bad", "You already trust a different key with this name. This one may be an imitation." }
            }
            div { class: "group",
                button {
                    id: "trust-key-{k.id}",
                    class: "primary",
                    onclick: {
                        let k2 = k.clone();
                        move |_| ui.add_key(&k2)
                    },
                    "Fingerprint matches: trust this publisher"
                }
                if typed {
                    button { id: "cancel-key", onclick: move |_| ui_m.shelf.write().pending_key = None, "Cancel" }
                }
            }
        }
    }
}

/// An unsigned file of the user's own. Adding it takes two steps.
fn personal_view(ui: Ui, path: PathBuf, f: Result<PersonalFile, String>, sh: &Shelf) -> Element {
    let mut ui_m = ui;
    let f = match f {
        Ok(f) => f,
        Err(e) => return rsx! { div { class: "note bad", "{file_label(&path)}: {e}" } },
    };
    let id = f.resource_id.clone();
    let confirming = sh.confirm_personal.as_ref() == Some(&path);
    let busy = sh.busy.is_some();
    rsx! {
        div { class: "source", id: "personal-{id}",
            div { class: "item",
                div { class: "item-main",
                    div { class: "item-title", "{f.title}" }
                    div { class: "item-sub",
                        "{file_label(&path)} · {f.version} · {f.license} · {size_label(f.bytes)} · "
                        span { class: "warn", "not signed by anyone" }
                    }
                }
                if f.state != PersonalState::VerifiedInstalled && !confirming {
                    button {
                        id: "add-personal-{id}",
                        onclick: {
                            let p = path.clone();
                            move |_| ui_m.shelf.write().confirm_personal = Some(p.clone())
                        },
                        "Add my own file…"
                    }
                }
            }
            if f.state == PersonalState::VerifiedInstalled {
                p { class: "muted", "A verified copy of this resource is installed, and an unsigned file never replaces it. Remove that copy first if you want this one." }
            } else if confirming {
                div { class: "note bad",
                    "Nobody has signed this file, so Barley can't tell who made it or whether its text was changed. Add it only if you made it yourself or trust where it came from."
                    if f.state == PersonalState::Replaces {
                        " It replaces your unverified copy of the same resource."
                    }
                }
                div { class: "group",
                    button {
                        id: "confirm-personal-{id}",
                        class: "danger",
                        onclick: {
                            let f2 = f.clone();
                            move |_| if !busy { ui.add_personal(f2.clone()) }
                        },
                        if busy { "Adding…" } else { "Add it anyway" }
                    }
                    button { onclick: move |_| ui_m.shelf.write().confirm_personal = None, "Cancel" }
                }
            }
        }
    }
}

fn source_view(ui: Ui, path: PathBuf, src: Result<Source, String>, busy: Option<String>, kind: &'static str, note: Option<(String, Result<String, String>)>) -> Element {
    let src = match src {
        Ok(s) => s,
        Err(e) => {
            return rsx! {
                div { class: "source",
                    div { class: "source-head", "{path.display()}" }
                    div { class: "note bad", "{e}" }
                }
            };
        }
    };
    let head = match &src.kind {
        SourceKind::Repository { name, sequence, signers } => format!("{name} (catalogue {sequence}, signed by {})", signers.join(", ")),
        SourceKind::Packs => "Packs".to_string(),
    };
    rsx! {
        div { class: "source",
            div { class: "source-head", "{head}" }
            div { class: "source-path muted", "{path.display()}" }
            for o in src.offers.iter().filter(|o| kind == "all" || offer_kind(o) == kind).cloned() {
                {offer_view(ui, o.clone(), busy.clone(), note.as_ref().filter(|n| n.0 == o.resource_id).map(|n| n.1.clone()))}
            }
            if kind != "all" && !src.offers.iter().any(|o| offer_kind(o) == kind) {
                p { class: "muted", "Nothing of this kind here." }
            }
            for pr in src.problems.iter() {
                div { class: "note bad", "{pr}" }
            }
        }
    }
}

fn offer_view(ui: Ui, o: Offer, busy: Option<String>, note: Option<Result<String, String>>) -> Element {
    let state = match &o.state {
        OfferState::New => "not installed".to_string(),
        OfferState::Update { installed_version } => format!("update from {installed_version}"),
        OfferState::Installed => "installed".to_string(),
        OfferState::ReplacesUnverified => "replaces a copy that was not verified".to_string(),
    };
    let label = match (&o.state, o.needs_download()) {
        (OfferState::Update { .. }, true) => "Download update",
        (OfferState::Update { .. }, false) => "Update",
        (OfferState::ReplacesUnverified, _) => "Replace",
        (_, true) => "Download and install",
        _ => "Install",
    };
    let is_busy = busy.as_deref() == Some(o.resource_id.as_str());
    let can = o.can_install() && busy.is_none();
    let signer = if o.trusted() {
        format!("signed by {}", o.trusted_signers.join(", "))
    } else if o.unknown_signers.is_empty() {
        "not signed by anyone you trust".to_string()
    } else {
        format!("NOT TRUSTED: signed by unknown key {}", o.unknown_signers.join(", "))
    };
    let id = o.resource_id.clone();
    let trusted = o.trusted();
    let installable = o.can_install();
    let (title, version, license, bytes) = (o.title.clone(), o.version.clone(), o.license.clone(), o.bytes);
    rsx! {
        div { class: "item", id: "offer-{id}",
            div { class: "item-main",
                div { class: "item-title", "{title}" }
                div { class: "item-sub",
                    if trusted {
                        "{version} · {license} · {size_label(bytes)} · {state} · "
                    } else {
                        "{size_label(bytes)} · "
                    }
                    span { class: if trusted { "ok" } else { "bad" }, "{signer}" }
                }
            }
            if is_busy {
                span { class: "muted", "Installing…" }
            } else if installable {
                button {
                    id: "install-{id}",
                    class: if can { "primary" } else { "" },
                    onclick: move |_| {
                        if can {
                            ui.install(o.clone());
                        }
                    },
                    "{label}"
                }
            }
        }
        match note {
            Some(Ok(m)) => rsx! { div { class: "note ok", id: "offer-note-{id}", "{m}" } },
            Some(Err(m)) => rsx! { div { class: "note bad", id: "offer-note-{id}", "{m}" } },
            None => rsx! {},
        }
    }
}

/// The Bibles to show as split panes (chosen in Settings: a phone held
/// upright, two or more Bibles, not interlinear), or None for one reading
/// pane (side by side, verse by verse).
fn split_cols(ui: Ui, visible: &[bool], interlinear: bool) -> Option<Vec<usize>> {
    if interlinear || !(ui.portrait)() || !(ui.settings)().upright_panes {
        return None;
    }
    let ch = ui.chapter.read().as_ref().ok()?.clone();
    let has_text = ch.entries_with_text();
    let cols: Vec<usize> = ui.order().into_iter().filter(|&i| visible[i] && has_text[i]).collect();
    (cols.len() >= 2).then_some(cols)
}

fn chapter_view(ui: Ui, visible: &[bool], interlinear: bool) -> Element {
    let win = ui.window.read().clone();
    if win.is_empty() {
        return match &*ui.chapter.read() {
            Err(e) => rsx! { div { class: "message", "{e}" } },
            Ok(_) => rsx! {},
        };
    }
    let split = split_cols(ui, visible, interlinear);
    let mut on = ui.split_on;
    on.set(split.is_some());
    let Some(cols) = split else {
        return window_view(ui, &win, visible, interlinear, None, Slot::Main);
    };
    let lib = ui.lib();
    // like AndBible on a phone held upright: a pane per Bible, one above the
    // other; scrolling one brings the others to the same verse
    rsx! {
        div { class: "split",
            for (k, c) in cols.into_iter().enumerate() {
                div { class: "split-pane", key: "{lib.entries[c].id}",
                    div { class: "pane-label", "{lib.entries[c].abbrev}" }
                    div { class: "pane-scroll", id: "split-{k}",
                        onmounted: move |e: Event<MountedData>| {
                            ui.split_pane_mut(k, |p| {
                                p.pane = Some(e.data());
                                p.measured = None;
                            });
                            // the panes open where the reader was
                            if k == 0 {
                                ui.scroll_to_verse(ui.place.peek().verse);
                            }
                        },
                        // touching a pane makes it the one that leads at once
                        onpointerdown: move |_| ui.split_pane_mut(k, |p| p.synced_at = None),
                        onwheel: move |_| ui.split_pane_mut(k, |p| p.synced_at = None),
                        onscroll: move |e: Event<ScrollData>| ui.reader_scrolled(Slot::Split(k), e.scroll_top(), e.client_height() as f64),
                        {window_view(ui, &win, visible, interlinear, Some(c), Slot::Split(k))}
                    }
                }
            }
        }
    }
}

/// The chapters in one reading pane, between marks at the top and the end
/// (to measure from, and to see how near the end is).
fn window_view(ui: Ui, win: &[Rc<Chapter>], visible: &[bool], interlinear: bool, only: Option<usize>, slot: Slot) -> Element {
    let place = *ui.place.read();
    let current = ckey(place.book, place.chapter);
    let picked = *ui.picked.read();
    let home = *ui.home.peek();
    let n = win.len();
    rsx! {
        div {
            class: "pane-top",
            onmounted: move |e: Event<MountedData>| ui.reg_top(slot, e.data()),
        }
        for (i, ch) in win.iter().enumerate() {
            ChapterBody {
                key: "{ch.book.osis}.{ch.chapter}",
                ui,
                ch: ChRef(ch.clone()),
                visible: visible.to_vec(),
                order: ui.order(),
                interlinear,
                only,
                slot,
                target: if ckey(ch.book, ch.chapter) == current { place.verse } else { None },
                picked: if ckey(ch.book, ch.chapter) == current { picked } else { None },
                ids: ckey(ch.book, ch.chapter) == home,
                last: i + 1 == n,
            }
        }
        div {
            class: "window-end",
            onmounted: move |e: Event<MountedData>| ui.reg_end(slot, e.data()),
        }
    }
}

/// A chapter, compared by identity (a component's props must compare).
#[derive(Clone)]
struct ChRef(Rc<Chapter>);

impl PartialEq for ChRef {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// What drawing one chapter in one pane needs.
#[derive(Clone)]
struct Drawn {
    ch: Rc<Chapter>,
    lit: Rc<HashSet<WordKey>>,
    selected: Option<WordKey>,
    picked: Option<(u32, u32)>,
    marks: Rc<std::collections::HashMap<u32, VerseMarks>>,
    target: Option<u32>,
    slot: Slot,
    /// Plain element ids for the verses (`v3`, `vn3`): the chapter last
    /// jumped to. Others get the chapter in theirs, to stay unique.
    ids: bool,
}

impl Drawn {
    fn key(&self, verse: u32) -> u64 {
        vkey(self.ch.book, self.ch.chapter, verse)
    }

    fn id(&self, prefix: &str, verse: u32) -> String {
        if self.ids { format!("{prefix}{verse}") } else { format!("{prefix}{verse}-{}", ckey(self.ch.book, self.ch.chapter)) }
    }
}

/// One chapter in one reading pane: the given Bible alone, or all those
/// shown. A component, so that a chapter whose props are unchanged isn't
/// drawn again when another one changes.
#[allow(clippy::too_many_arguments)]
#[component]
fn ChapterBody(ui: Ui, ch: ChRef, visible: Vec<bool>, order: Vec<usize>, interlinear: bool, only: Option<usize>, slot: Slot, target: Option<u32>, picked: Option<(u32, u32)>, ids: bool, last: bool) -> Element {
    let ch = ch.0;
    let lib = ui.lib();
    let has_text = ch.entries_with_text();
    // the last chapter shown offers the next until it is loaded
    let next = if last { lib.step_chapter(ch.book, ch.chapter, true) } else { None };
    let mut cols: Vec<usize> = match only {
        Some(c) => vec![c],
        None => order.iter().copied().filter(|&i| visible[i] && has_text[i]).collect(),
    };
    // interlinear: the Hebrew or Greek above the translations, even when its
    // own tab isn't open or shown
    if interlinear
        && only.is_none()
        && !cols.iter().any(|&i| matches!(lang_class(&lib, i), "heb" | "grc"))
        && let Some(o) = (0..lib.entries.len()).find(|&i| has_text[i] && matches!(lang_class(&lib, i), "heb" | "grc"))
    {
        cols.insert(0, o);
    }
    // the selected word (if in this chapter), its phrase, and everything aligned to them
    let mut lit: HashSet<WordKey> = HashSet::new();
    let selected = *ui.selected.read();
    let phrase = selected.filter(|k| ch.word(*k).is_some()).map(|k| ch.phrase(k)).unwrap_or_default();
    for k in &phrase {
        lit.insert(*k);
        if let Some(w) = ch.word(*k) {
            lit.extend(w.links.iter().copied());
        }
    }
    if selected.is_none() || !phrase.is_empty() {
        let mut sel_phrase = ui.sel_phrase;
        sel_phrase.set(phrase);
    }
    // each note shows after the last verse of its range in this chapter
    let verses: Vec<u32> = ch.rows.iter().map(|r| r.verse).collect();
    let mut notes_after: std::collections::HashMap<u32, Vec<Note>> = Default::default();
    let mut marks = std::collections::HashMap::new();
    if let Ok(notes) = &*ui.notes.read() {
        marks = notes.marks_in_chapter(ch.book, ch.chapter, &verses);
        for n in notes.in_chapter(ch.book, ch.chapter) {
            if let Some(v) = n.anchor.as_ref().and_then(|a| a.last_verse_in(ch.book, ch.chapter, &verses)) {
                notes_after.entry(v).or_default().push(n.clone());
            }
        }
    }
    let key = ckey(ch.book, ch.chapter);
    let title = Place { book: ch.book, chapter: ch.chapter, verse: None }.label();
    let cx = Drawn { ch: ch.clone(), lit: Rc::new(lit), selected, picked, marks: Rc::new(marks), target, slot, ids };
    if (ui.settings)().paragraphs && cols.len() == 1 && !interlinear {
        let blocks = paragraph_blocks(&ch, cols[0], &notes_after, *ui.pop.read());
        return rsx! {
            div { class: "chapter",
                div {
                    class: "chapter-top",
                    id: "ch-{ch.book.osis}-{ch.chapter}",
                    onmounted: move |e: Event<MountedData>| ui.reg_chapter(slot, key, e.data()),
                }
                // one Bible: a column of comfortable width, centred (see .reading.single)
                div { class: "reading single",
                    div { class: "chapter-title", "{title}" }
                    {matter::intro_links(ui, &lib, ch.book, ch.chapter, &cols)}
                    {paragraphs_view(ui, &cx, blocks)}
                    {chapter_end_view(ui, ch.book, ch.chapter, next, ids)}
                    div { class: "attrib",
                        p { "{lib.entries[cols[0]].abbrev}: {lib.entries[cols[0]].title} ({lib.entries[cols[0]].license}). {lib.entries[cols[0]].attribution.clone().unwrap_or_default()}" }
                    }
                }
            }
        };
    }
    let hidden_with_text: Vec<&str> =
        (0..lib.entries.len()).filter(|&i| !visible[i] && has_text[i]).map(|i| lib.entries[i].abbrev.as_str()).collect();
    // one Bible (not interlinear): a column of comfortable width, centred
    let single = cols.len() == 1 && !interlinear;
    rsx! {
        div { class: "chapter",
        div {
            class: "chapter-top",
            id: "ch-{ch.book.osis}-{ch.chapter}",
            onmounted: move |e: Event<MountedData>| ui.reg_chapter(slot, key, e.data()),
        }
        div { class: match (single, interlinear) { (true, _) => "reading single", (false, true) => "reading interlinear", _ => "reading" },
        div { class: "chapter-title", "{title}" }
        {matter::intro_links(ui, &lib, ch.book, ch.chapter, &cols)}
        div { class: "colheads",
            div { class: "vnum" }
            div { class: "cells",
                for &i in cols.iter() {
                    div { class: if lib.entries[i].rtl { "colhead rtl" } else { "colhead" }, title: "{lib.entries[i].title}",
                        "{lib.entries[i].abbrev}"
                    }
                }
            }
        }
        if cols.is_empty() {
            div { class: "message", "All columns with text here are hidden: {hidden_with_text.join(\", \")}" }
        }
        for row in ch.rows.iter() {
            {row_view(ui, &cx, &lib, row, &cols, interlinear)}
            for n in notes_after.get(&row.verse).cloned().unwrap_or_default() {
                {note_row_view(ui, n)}
            }
        }
        {chapter_end_view(ui, ch.book, ch.chapter, next, ids)}
        div { class: "attrib",
            for &i in cols.iter() {
                p { "{lib.entries[i].abbrev}: {lib.entries[i].title} ({lib.entries[i].license}). {lib.entries[i].attribution.clone().unwrap_or_default()}" }
            }
        }
        }
        }
    }
}

fn row_view(ui: Ui, cx: &Drawn, lib: &Library, row: &Row, cols: &[usize], interlinear: bool) -> Element {
    let verse = row.verse;
    let ch = &cx.ch;
    let m = cx.marks.get(&verse).cloned().unwrap_or_default();
    let picked = cx.picked.is_some_and(|(a, b)| (a..=b).contains(&verse));
    let mut class = match (picked, &m.highlight, cx.target == Some(verse)) {
        (true, _, _) => "row picked".to_string(),
        (false, Some(c), _) => format!("row hl-{}", known_colour(c)),
        (false, None, true) => "row target".to_string(),
        _ => "row".to_string(),
    };
    if let Some(c) = &m.marker {
        class += &format!(" mk-{}", known_colour(c));
    }
    if ui.speaking.read().is_some_and(|s| s.verse == Some(verse) && (s.book.osis, s.chapter) == (ch.book.osis, ch.chapter)) {
        class += " speaking";
    }
    if let Some(c) = &m.underline {
        class += &format!(" ul-{}", known_colour(c));
    }
    if m.bookmark {
        class += " bmk";
    }
    if m.linked {
        class += " lnk";
    }
    let (slot, key, pick_ch) = (cx.slot, cx.key(verse), ch.clone());
    let (lit, selected) = (&*cx.lit, cx.selected);
    rsx! {
        div {
            key: "{row.nav_ref}",
            class: "{class}",
            id: cx.id("v", verse),
            onmounted: move |e: Event<MountedData>| ui.reg_row(slot, key, e.data(), 0.0),
            div { class: "vnum", id: cx.id("vn", verse), onclick: move |_| ui.pick_verse_in(&pick_ch, verse), "{row.verse}" }
            div { class: "cells",
                for &i in cols.iter() {
                    {cell_view(ui, ch, lib, i, &row.cells[i], lit, selected, interlinear, verse)}
                }
            }
        }
    }
}

/// A reference as a voice assistant hears it ("first John chapter 3 verse
/// 16") written as Barley reads references ("1 John 3:16").
fn spoken_reference(q: &str) -> String {
    let mut words: Vec<String> = q.split_whitespace().map(str::to_string).collect();
    // "the book of John 3"
    while words.first().is_some_and(|w| ["the", "book", "of"].contains(&w.to_lowercase().as_str())) {
        words.remove(0);
    }
    if let Some(n) = words.first().and_then(|w| match w.to_lowercase().as_str() {
        "first" | "1st" => Some("1"),
        "second" | "2nd" => Some("2"),
        "third" | "3rd" => Some("3"),
        _ => None,
    }) {
        words[0] = n.into();
    }
    let mut out = String::new();
    let mut verse = false;
    for w in words {
        match w.to_lowercase().as_str() {
            "chapter" => {}
            "verse" | "verses" => verse = true,
            _ if verse => {
                out.push(':');
                out.push_str(&w);
                verse = false;
            }
            _ => {
                if !out.is_empty() {
                    out.push(' ');
                }
                out.push_str(&w);
            }
        }
    }
    out
}

/// Tell the system's media controls (notification, lock screen, headset)
/// what is being read.
fn tell_session(lib: &Library, sp: &Speaking) {
    let title = match sp.verse {
        Some(v) => format!("{} {}:{v}", sp.book.name, sp.chapter),
        None => format!("{} {}", sp.book.name, sp.chapter),
    };
    let what = lib.entries.get(sp.col).map(|e| e.abbrev.clone()).unwrap_or_else(|| "Barley".into());
    crate::speech::session(&if sp.paused { crate::speech::Session::Paused(title, what) } else { crate::speech::Session::Playing(title, what) });
}

fn lang_class(lib: &Library, i: usize) -> &'static str {
    match lib.entries[i].language.as_str() {
        "hbo" | "he" | "arc" => "heb",
        "grc" => "grc",
        _ => "lat",
    }
}

#[allow(clippy::too_many_arguments)]
fn cell_view(ui: Ui, ch: &Rc<Chapter>, lib: &Library, i: usize, cell: &Cell, lit: &HashSet<WordKey>, selected: Option<WordKey>, interlinear: bool, verse: u32) -> Element {
    let e = &lib.entries[i];
    let dir = if e.rtl { "rtl" } else { "ltr" };
    let class = format!("cell {}", lang_class(lib, i));
    match cell {
        Cell::Absent => rsx! { div { class: "{class} absent", dir: "{dir}", "" } },
        Cell::Empty(refs) => rsx! { div { class: "{class} empty", dir: "ltr", "— no text for {refs.join(\", \")} in this edition" } },
        Cell::Text(texts) => {
            let original = matches!(lang_class(lib, i), "heb" | "grc");
            rsx! {
                div { class: "{class}", dir: "{dir}", lang: "{e.language}",
                    for (k, vt) in texts.iter().enumerate() {
                        {verse_text_view(ui, ch, lib, vt, lit, selected, interlinear && original, texts.len() > 1 || vt.partial, (k == 0).then_some(verse))}
                    }
                }
            }
        }
    }
}

/// One verse of one Bible in a verse-by-verse column. `num`: the verse
/// number to start it with, shown where the number column is hidden
/// (phones, see `.vn-cell`).
#[allow(clippy::too_many_arguments)]
fn verse_text_view(ui: Ui, ch: &Rc<Chapter>, lib: &Library, vt: &VerseText, lit: &HashSet<WordKey>, selected: Option<WordKey>, cards: bool, show_ref: bool, num: Option<u32>) -> Element {
    let pick_ch = ch.clone();
    // a chapter's own summary (SPEC.md §6), before its headings
    let chapter_intros: Vec<&str> = vt.words.iter().flat_map(|w| w.all("chapter.intro")).collect();
    let headings: Vec<&str> = vt.words.iter().filter_map(|w| w.get("heading.before")).collect();
    // a psalm title's notes, under the title
    let heading_notes: Vec<&str> = vt.words.iter().flat_map(|w| w.all("heading.footnote")).collect();
    let section_refs: Vec<String> = vt.words.iter().flat_map(|w| w.all("crossref.before")).map(|s| s.trim().trim_start_matches('(').trim_end_matches(')').trim().to_string()).collect();
    let words: Vec<&Word> = vt.words.iter().filter(|w| w.is_main() || w.stream == "qere").collect();
    // the footnotes and cross-references of the word whose marker is open
    let popped = (*ui.pop.read()).and_then(|k| vt.words.iter().find(|w| w.key == k)).cloned();
    // the resource's own numbering where it differs, e.g. "Mal 3:19"
    let own = barley_core::split_ref(&vt.own_ref).map(|(b, c, v)| format!("{} {c}:{v}", b.osis)).unwrap_or_else(|| vt.own_ref.clone());
    rsx! {
        for c in chapter_intros {
            div { class: "chapter-intro", {note_text_view(ui, c)} }
        }
        for h in headings {
            div { class: "heading", "{h}" }
        }
        for n in heading_notes {
            div { class: "heading-note", {note_text_view(ui, n)} }
        }
        for r in section_refs {
            div { class: "heading-xref", {note_text_view(ui, &r)} }
        }
        if let Some(v) = num.filter(|_| !cards) {
            span { class: "vn-cell", onclick: move |_| ui.pick_verse_in(&pick_ch, v), "{v} " }
        }
        if show_ref {
            span { class: "ownref", {isolate(&format!("[{own}{}] ", if vt.partial { ", part" } else { "" }))} }
        }
        if cards {
            div { class: "cards",
                for w in words {
                    {card_view(ui, ch, lib, w, lit, selected)}
                }
            }
        } else {
            span { class: "text",
                for w in words {
                    {word_view(ui, w, lit, selected)}
                }
            }
        }
        if let Some(w) = popped {
            {pop_view(ui, &w)}
        }
    }
}

/// One stretch of a verse inside a paragraph.
#[derive(Clone)]
struct Seg {
    verse: u32,
    /// Starts the verse (show its number).
    first: bool,
    words: Vec<Word>,
}

/// What paragraph mode shows, in order.
#[derive(Clone)]
enum Block {
    /// A chapter's own summary, before its first verse (SPEC.md §6).
    ChapterIntro(String),
    Heading(String),
    /// A translator's note on the heading before it (a psalm title's).
    HeadingNote(String),
    /// Parallel passages under a heading.
    Refs(String),
    /// A paragraph: its class (`p`, `q1`, `b`, `cont`…) and its stretches.
    Para(String, Vec<Seg>),
    Notes(Vec<Note>),
    Pop(Word),
}

/// The chapter in one column as paragraphs: a new one wherever the text
/// marks one (`paragraph.before`, even mid-verse) or a heading stands, and
/// after verses with notes or an open footnote (which show between).
fn paragraph_blocks(ch: &Chapter, col: usize, notes_after: &std::collections::HashMap<u32, Vec<Note>>, pop: Option<WordKey>) -> Vec<Block> {
    let mut out: Vec<Block> = vec![];
    let mut para: Option<(String, Vec<Seg>)> = None;
    let close = |out: &mut Vec<Block>, para: &mut Option<(String, Vec<Seg>)>| {
        if let Some((c, segs)) = para.take()
            && !segs.is_empty()
        {
            out.push(Block::Para(c, segs));
        }
    };
    for row in &ch.rows {
        let Cell::Text(texts) = &row.cells[col] else { continue };
        let mut first = true;
        let mut popped = None;
        for vt in texts {
            for w in vt.words.iter().filter(|w| w.is_main() || w.stream == "qere") {
                for c in w.all("chapter.intro") {
                    close(&mut out, &mut para);
                    out.push(Block::ChapterIntro(c.to_string()));
                }
                for h in w.all("heading.before") {
                    close(&mut out, &mut para);
                    out.push(Block::Heading(h.to_string()));
                }
                for n in w.all("heading.footnote") {
                    out.push(Block::HeadingNote(n.to_string()));
                }
                for r in w.all("crossref.before") {
                    close(&mut out, &mut para);
                    out.push(Block::Refs(r.trim().trim_start_matches('(').trim_end_matches(')').trim().to_string()));
                }
                if let Some(c) = w.get("paragraph.before") {
                    close(&mut out, &mut para);
                    para = Some((c.replace(|ch: char| !ch.is_ascii_alphanumeric(), ""), vec![]));
                }
                let (_, segs) = para.get_or_insert_with(|| ("cont".into(), vec![]));
                match segs.last_mut() {
                    Some(s) if s.verse == row.verse => s.words.push(w.clone()),
                    _ => segs.push(Seg { verse: row.verse, first, words: vec![w.clone()] }),
                }
                first = false;
                if Some(w.key) == pop {
                    popped = Some(w.clone());
                }
            }
        }
        let notes = notes_after.get(&row.verse).cloned().unwrap_or_default();
        if popped.is_some() || !notes.is_empty() {
            close(&mut out, &mut para);
            if let Some(w) = popped {
                out.push(Block::Pop(w));
            }
            if !notes.is_empty() {
                out.push(Block::Notes(notes));
            }
        }
    }
    close(&mut out, &mut para);
    out
}

/// Paragraph classes that are lines of poetry: USFM q1, q2, q3 (KJV, WEB…)
/// and the BSB's own: indent1stline (a stanza's first line), indent1,
/// indent2, indentred1/2, list1stline, list1 and selah. A verse's lines are
/// shown together, without a paragraph's gap.
fn is_poetry(class: &str) -> bool {
    class.starts_with("indent")
        || class.starts_with("list1")
        || matches!(class, "q" | "q1" | "q2" | "q3" | "q4" | "qr" | "qc" | "qm1" | "qm2" | "selah")
}

fn paragraphs_view(ui: Ui, cx: &Drawn, blocks: Vec<Block>) -> Element {
    // poems are grouped (with the headings, psalm titles and notes inside or
    // just before them) so that a wide window can centre each as a block
    let poem_part = |b: &Block| match b {
        Block::Para(class, _) => Some(is_poetry(class) || matches!(class.as_str(), "pshdg" | "d" | "b" | "qa" | "qs")),
        _ => None,
    };
    let mut next_is_poem = vec![false; blocks.len() + 1];
    for i in (0..blocks.len()).rev() {
        next_is_poem[i] = poem_part(&blocks[i]).unwrap_or(next_is_poem[i + 1]);
    }
    let mut groups: Vec<(bool, Vec<Block>)> = vec![];
    for (i, b) in blocks.into_iter().enumerate() {
        let poem = poem_part(&b).unwrap_or(next_is_poem[i + 1]);
        match groups.last_mut() {
            Some((p, g)) if *p == poem => g.push(b),
            _ => groups.push((poem, vec![b])),
        }
    }
    rsx! {
        div { class: "paras",
            for (poem, group) in groups {
                if poem {
                    div { class: "poem",
                        div { class: "poem-inner",
                            for b in group {
                                {block_view(ui, cx, b)}
                            }
                        }
                    }
                } else {
                    for b in group {
                        {block_view(ui, cx, b)}
                    }
                }
            }
        }
    }
}

fn block_view(ui: Ui, cx: &Drawn, b: Block) -> Element {
    match b {
        Block::ChapterIntro(c) => rsx! { div { class: "chapter-intro", {note_text_view(ui, &c)} } },
        Block::Heading(h) => rsx! { div { class: "heading para-heading", "{h}" } },
        Block::Refs(r) => rsx! { div { class: "heading-xref", {note_text_view(ui, &r)} } },
        Block::HeadingNote(n) => rsx! { div { class: "heading-note", {note_text_view(ui, &n)} } },
        Block::Notes(ns) => rsx! {
            for n in ns {
                {note_row_view(ui, n)}
            }
        },
        Block::Pop(w) => pop_view(ui, &w),
        Block::Para(class, segs) => {
            // each verse starting here, and the share of the paragraph's text before it
            let len = |s: &Seg| s.words.iter().map(|w| w.text.chars().count() + w.after.chars().count()).sum::<usize>();
            let total = segs.iter().map(len).sum::<usize>().max(1) as f64;
            let mut before = 0usize;
            let mut starts: Vec<(u64, f64)> = vec![];
            for s in &segs {
                if s.first {
                    starts.push((cx.key(s.verse), before as f64 / total));
                }
                before += len(s);
            }
            let slot = cx.slot;
            rsx! {
                div {
                    class: if is_poetry(&class) { "para poetry para-{class}" } else { "para para-{class}" },
                    // scrolling to a verse goes to its paragraph (inline text has no box of its own)
                    onmounted: move |e: Event<MountedData>| {
                        let d = e.data();
                        for &(v, frac) in &starts {
                            // the reading pane scrolls to a verse's paragraph;
                            // split panes follow each other verse by verse
                            ui.reg_row(slot, v, d.clone(), frac);
                        }
                    },
                    for seg in segs {
                        {seg_view(ui, cx, seg)}
                    }
                }
            }
        }
    }
}

fn seg_view(ui: Ui, cx: &Drawn, seg: Seg) -> Element {
    let verse = seg.verse;
    let (picked, target, selected, lit) = (cx.picked, cx.target, cx.selected, &*cx.lit);
    let m = cx.marks.get(&verse).cloned().unwrap_or_default();
    let mut class = String::from("seg");
    let here = &cx.ch;
    let spoken = ui.speaking.read().is_some_and(|s| s.verse == Some(verse) && (s.book.osis, s.chapter) == (here.book.osis, here.chapter));
    if spoken {
        class += " speaking";
    }
    if picked.is_some_and(|(a, b)| (a..=b).contains(&verse)) {
        class += " picked";
    } else if let Some(c) = &m.highlight {
        class += &format!(" hl-{}", known_colour(c));
    } else if target == Some(verse) {
        class += " target";
    }
    if let Some(c) = &m.underline {
        class += &format!(" ul-{}", known_colour(c));
    }
    if m.bookmark {
        class += " bmk";
    }
    if m.linked {
        class += " lnk";
    }
    let num_class = match &m.marker {
        Some(c) => format!("vn-inline mk-text-{}", known_colour(c)),
        None => "vn-inline".to_string(),
    };
    let pick_ch = cx.ch.clone();
    rsx! {
        span { class: "{class}",
            if seg.first {
                span { class: "{num_class}", id: cx.id("vn", verse), onclick: move |_| ui.pick_verse_in(&pick_ch, verse), "{verse} " }
            }
            for w in seg.words.iter() {
                {word_view(ui, w, lit, selected)}
            }
            " "
        }
    }
}

/// A word's footnotes and cross-references, opened from its marker.
fn pop_view(ui: Ui, w: &Word) -> Element {
    // each note with its marks (SPEC §12.3), where it has any
    let notes: Vec<(String, Vec<barley_core::NoteMark>)> =
        w.all("footnote").enumerate().map(|(i, n)| (n.to_string(), w.marks.iter().filter(|m| &*m.layer == "footnote" && m.index == i).cloned().collect())).collect();
    let refs: Vec<String> = w.all("crossref").map(str::to_string).collect();
    rsx! {
        div { class: "pop", id: "pop",
            for (n, marks) in notes {
                if marks.is_empty() {
                    div { class: "pop-item", {note_text_view(ui, &n)} }
                } else {
                    div { class: "pop-item", {note_view(ui, ui.lib().note_parts(&n, &marks))} }
                }
            }
            if !refs.is_empty() {
                div { class: "pop-item",
                    span { class: "pop-k", "See " }
                    {note_text_view(ui, &refs.join("; "))}
                }
            }
            button { class: "link pop-close", onclick: move |_| { let mut p = ui.pop; p.set(None); }, "Close" }
        }
    }
}

fn word_class(w: &Word, lit: &HashSet<WordKey>, selected: Option<WordKey>, phrase: &[WordKey]) -> String {
    let mut c = String::from("w");
    if Some(w.key) == selected || phrase.contains(&w.key) {
        c.push_str(" sel");
    } else if lit.contains(&w.key) {
        c.push_str(" lit");
    }
    if w.stream == "qere" {
        c.push_str(" qere");
    }
    if w.get("oshb.ketiv") == Some("1") {
        c.push_str(" ketiv");
    }
    if w.get("bsb.supplied") == Some("1") || w.get("supplied") == Some("1") {
        c.push_str(" supplied");
    }
    if w.get("wj") == Some("1") {
        c.push_str(" wj");
    }
    // the Bible's character styles (SPEC.md §6): the divine name in small capitals and so on
    let (mut b, mut i, mut sc) = (false, false, false);
    for st in w.all("style") {
        let (sb, si, ssc) = barley_core::matter::char_style(st);
        (b, i, sc) = (b || sb, i || si, sc || ssc);
    }
    for (on, name) in [(b, " b"), (i, " i"), (sc, " sc")] {
        if on {
            c.push_str(name);
        }
    }
    mark_classes(&mut c, w.all("style"));
    c
}

/// A class for each style drawn by one of its own (underline, superscript…:
/// `barley_core::MARKS`), as ` s-sup` and so on.
fn mark_classes<'a>(class: &mut String, styles: impl Iterator<Item = &'a str>) {
    for s in styles.filter(|s| barley_core::MARKS.contains(s)) {
        class.push_str(" s-");
        class.push_str(s);
    }
}

/// A word's text in small capitals, where its style says so: drawn as
/// smaller capitals (see `.sc`).
fn small_caps(w: &Word, text: String) -> String {
    if w.all("style").any(|s| barley_core::matter::char_style(s).2) { text.to_uppercase() } else { text }
}

fn word_view(ui: Ui, w: &Word, lit: &HashSet<WordKey>, selected: Option<WordKey>) -> Element {
    let key = w.key;
    let class = word_class(w, lit, selected, &ui.sel_phrase.peek());
    let note = w.get("footnote").is_some();
    let xref = w.get("crossref").is_some();
    let text = small_caps(w, if w.stream == "qere" { format!("[{}]", w.text) } else { w.text.clone() });
    let toggle = move |_| {
        let mut pop = ui.pop;
        let open = *pop.peek() == Some(key);
        pop.set(if open { None } else { Some(key) });
    };
    rsx! {
        span { class: "{class}", "data-pos": "{key.pos}", "data-entry": "{key.entry}", onclick: move |_| ui.select(key), "{text}" }
        if note {
            sup { class: "fn", id: "fn-{key.entry}-{key.pos}", onclick: toggle, "*" }
        }
        if xref {
            sup { class: "fn xr", id: "xr-{key.entry}-{key.pos}", onclick: toggle, "†" }
        }
        "{w.after}"
    }
}

fn card_view(ui: Ui, ch: &Rc<Chapter>, lib: &Library, w: &Word, lit: &HashSet<WordKey>, selected: Option<WordKey>) -> Element {
    let key = w.key;
    let class = word_class(w, lit, selected, &ui.sel_phrase.peek()).replacen('w', "card", 1);
    let gloss = w.get("gloss.en").map(str::to_string).or_else(|| gloss_from_links(ch, w, lib)).unwrap_or_default();
    let translit = w.get("translit").unwrap_or("");
    let strongs = w.strongs().join(" ");
    let morph = w.morph().unwrap_or("");
    rsx! {
        div { class: "{class}", "data-pos": "{key.pos}", "data-entry": "{key.entry}", onclick: move |_| ui.select(key),
            div { class: "c-word", "{w.text}" }
            if !translit.is_empty() {
                div { class: "c-translit", dir: "ltr", "{translit}" }
            }
            div { class: "c-gloss", dir: "ltr", "{gloss}" }
            div { class: "c-strongs", dir: "ltr", "{strongs}" }
            div { class: "c-morph", dir: "ltr", "{morph}" }
        }
    }
}

fn entry_text(lib: &Library, e: &TextEntry) -> Result<Rc<Vec<barley_core::Run>>, String> {
    match e {
        TextEntry::Commentary(h) => lib.commentary_text(h),
        TextEntry::Dictionary(h) => lib.dictionary_text(h),
        TextEntry::Book(h) => lib.book_text(&h.section),
    }
    .map(Rc::new)
    .map_err(|e| e.to_string())
}

/// Title of the resource, label of the entry, and its credit.
fn entry_head(e: &TextEntry) -> (String, String, Option<String>) {
    match e {
        TextEntry::Commentary(h) => (h.title.clone(), h.label.clone(), h.attribution.clone()),
        TextEntry::Dictionary(h) => (h.title.clone(), h.headword.clone(), h.attribution.clone()),
        TextEntry::Book(h) => (h.title.clone(), h.section.title.clone(), h.attribution.clone()),
    }
}

/// Commentary or dictionary entries.
fn commentary_view(ui: Ui) -> Element {
    let Some(c) = ui.commentary.read().clone() else { return rsx! {} };
    let mut ui_m = ui;
    rsx! {
        div { class: "panel tall", id: "panel", style: ui.panel_style(),
            div { class: "p-head",
                span { class: "s-word", id: "comm-about", "{c.about}" }
                button { class: "close", id: "close", onclick: move |_| ui_m.commentary.set(None), "×" }
            }
            if c.entries.is_empty() && c.cited.is_empty() {
                p { class: "muted", id: "comm-none", "Nothing in your library comments on this or cites it." }
            } else if c.entries.is_empty() && !ui.lib().commentaries.is_empty() {
                p { class: "muted", "No installed commentary has an entry on this." }
            }
            for (i, (h, text)) in c.entries.iter().cloned().enumerate() {
                if i == 0 || entry_head(&c.entries[i - 1].0).0 != entry_head(&h).0 {
                    div { class: "p-sec", {entry_head(&h).0} }
                }
                button { class: "link comm-label", id: "comm-{i}", onclick: move |_| ui.toggle_comment(i), {format!("{} {}", if text.is_some() { "−" } else { "+" }, entry_head(&h).1)} }
                match text {
                    None => rsx! {},
                    Some(Err(e)) => rsx! { div { class: "message", "{e}" } },
                    Some(Ok(runs)) => rsx! {
                        div { class: "lex-def", id: "comm-text-{i}",
                            for (pic, line) in pictures::with_pictures(comment_lines(&runs)) {
                                if let Some(id) = pic
                                    && let Some(e) = pictures::entry_of(&ui.lib(), &h)
                                {
                                    {pictures::figure(ui, e, &id)}
                                }
                                if line[0].table.is_some() {
                                    {tables::view(&line, 0, &|_, r| run_view(ui, r))}
                                } else {
                                div { class: pictures::class(&line, comment_line_class(&line)),
                                    for r in line.iter() {
                                        if let (TextEntry::Dictionary(d), Some(key)) = (&h, r.entry.clone()) {
                                            span { class: "lex-run xref", onclick: { let i = d.dictionary; move |_| ui.follow(i, &key) }, "{r.text}" }
                                            "{r.after}"
                                        } else {
                                            {run_view(ui, r)}
                                        }
                                    }
                                }
                                }
                            }
                        }
                        if let Some(a) = entry_head(&h).2 {
                            div { class: "lex-attr", "{a}" }
                        }
                    },
                }
            }
            if !c.cited.is_empty() {
                div { class: "p-sec cited-head", id: "cited", "Cited elsewhere" }
            }
            for (i, (g, list)) in c.cited.iter().cloned().enumerate() {
                button { class: "link comm-label cited-group", id: "cited-{i}", onclick: move |_| ui.toggle_cited(i, false), {format!("{} {} ({})", if list.is_some() { "−" } else { "+" }, g.title, g.entries.len())} }
                if let Some(list) = list.clone() {
                    for (k, cite) in list.iter().cloned().enumerate() {
                        div { class: "hit",
                            button {
                                class: "link",
                                id: "cite-{i}-{k}",
                                onclick: {
                                    let (e, run, note) = (cite.entry.clone(), cite.run, cite.note);
                                    move |_| match &e {
                                        TextEntry::Book(b) => ui.open_cited(b.section.book, &b.section.key, run, note),
                                        _ => ui.open_entries(entry_head(&e).1, vec![e.clone()]),
                                    }
                                },
                                {entry_head(&cite.entry).1}
                            }
                            div { class: "hit-text small",
                                for (t, m) in cite.snippet.iter() {
                                    if *m { b { "{t}" } } else { "{t}" }
                                }
                            }
                        }
                    }
                    if list.len() < g.entries.len() {
                        button { class: "link", onclick: move |_| ui.toggle_cited(i, true), "Show more ({g.entries.len() - list.len()})" }
                    }
                }
            }
        }
    }
}

/// Lines of a commentary entry. The Bible text it quotes before explaining
/// it is left out: that is what the reader shows beside the panel.
fn comment_lines(runs: &[barley_core::Run]) -> Vec<Vec<barley_core::Run>> {
    let shown: Vec<barley_core::Run> = runs.iter().filter(|r| r.block.as_deref() != Some("passage")).cloned().collect();
    lines(&shown).into_iter().map(|(_, l)| l.to_vec()).collect()
}

/// A commentary's or dictionary's line: a heading, a poem's line (set in
/// further where the poem sets it in), or text.
fn comment_line_class(line: &[barley_core::Run]) -> &'static str {
    match (line[0].block.as_deref(), line[0].break_before.as_deref()) {
        (Some("heading"), _) => "comm-line head",
        (Some("verse"), Some("indent")) => "lex-line indent more",
        (Some("verse"), _) => "lex-line indent",
        (_, Some("indent")) => "lex-line indent",
        _ => "comm-line",
    }
}

fn study_view(ui: Ui) -> Element {
    let st = match &*ui.study.read() {
        Some(Ok(s)) => s.clone(),
        Some(Err(e)) => {
            let e = e.clone();
            return rsx! { div { class: "panel", id: "panel", style: ui.panel_style(), div { class: "message", "{e}" } } };
        }
        None => return rsx! {},
    };
    let word_class = if st.rtl { "s-word heb" } else if st.abbrev == "NA28" || st.strongs.first().is_some_and(|s| s.starts_with('G')) && st.lemma.is_some() { "s-word grc" } else { "s-word" };
    let total: usize = st.renderings.iter().map(|r| r.1).sum();
    // the whole phrase the word belongs to ("My anointed one"), when it's in this chapter
    let title = ui.window.read().iter().find(|ch| ch.word(st.key).is_some()).map(|ch| ch.phrase_text(st.key)).filter(|t| !t.is_empty()).unwrap_or_else(|| st.text.clone());
    rsx! {
        div { class: "panel", id: "panel", style: ui.panel_style(),
            div { class: "p-head",
                span { class: "{word_class}", id: "study-word", "{title}" }
                button { class: "close", id: "close", onclick: move |_| ui.close_study(), "×" }
            }
            div { class: "p-sub", "{st.abbrev} · {ref_label(&st.own_ref)}" }
            if let Some(l) = &st.lemma {
                div { class: "p-row", span { class: "p-k", "Lemma" } span { class: "p-v grc", {isolate(l)} } }
            }
            if let Some(t) = &st.translit {
                div { class: "p-row", span { class: "p-k", "Transliteration" } span { class: "p-v", "{t}" } }
            }
            if let Some(g) = &st.gloss {
                div { class: "p-row", span { class: "p-k", "Gloss" } span { class: "p-v", "{g}" } }
            }
            if !st.strongs.is_empty() {
                div { class: "p-row",
                    span { class: "p-k", "Strong's" }
                    for s in st.strongs.clone() {
                        button { class: "link", id: "strongs-{s}", onclick: move |_| ui.search(&s), "{s}" }
                    }
                }
            }
            if let Some((layer, code, desc)) = &st.morph {
                div { class: "p-row", span { class: "p-k", "Grammar" } span { class: "p-v", "{desc.clone().unwrap_or_default()}" } }
                div { class: "p-code",
                    "{code} · "
                    button { class: "link", id: "search-form", onclick: { let q = format!("@{}", barley_core::form_pattern(layer, code)); move |_| ui.search(&q) }, "find this form" }
                    if let Some(s) = st.strongs.first() {
                        " · "
                        button { class: "link", id: "search-word-form", onclick: { let q = format!("{s}@{}", barley_core::form_pattern(layer, code)); move |_| ui.search(&q) }, "this word in this form" }
                    }
                }
            }
            if !st.aligned.is_empty() {
                div { class: "p-row",
                    span { class: "p-k", "Aligned" }
                    span { class: "p-v",
                        {aligned_label(&st)}
                    }
                }
            }
            for (k, v) in st.notes.iter() {
                div { class: "p-row note", span { class: "p-k", "{k}" } span { class: "p-v", "{v}" } }
            }
            if ui.lib().look_up_in_text(&st.text).is_ok_and(|h| !h.is_empty()) {
                div { class: "p-row",
                    span { class: "p-k", "Dictionaries" }
                    button { class: "link", id: "look-up", onclick: { let w = st.text.clone(); move |_| ui.look_up(&w) }, "{st.text}" }
                }
            }
            for e in st.lexicon.iter() {
                {lexicon_view(ui, e)}
            }
            if !st.occurrences.is_empty() {
                div { class: "p-row",
                    span { class: "p-k", "Occurs" }
                    span { class: "p-v", {st.occurrences.iter().map(|(a, n)| format!("{a} {n}")).collect::<Vec<_>>().join(" · ")} }
                }
            }
            if !st.renderings.is_empty() {
                div { class: "p-sec", "Translated in {st.renderings_source.clone().unwrap_or_default()} as" }
                div { class: "renderings",
                    for (r, c) in st.renderings.iter().take(12) {
                        div { class: "rend",
                            span { class: "rend-t", "{r}" }
                            span { class: "rend-n", "{c}" }
                        }
                    }
                    if st.renderings.len() > 12 {
                        div { class: "rend more", "and {st.renderings.len() - 12} other renderings ({total} in all)" }
                    }
                }
            }
            if !st.details.is_empty() {
                div { class: "p-sec", "Details" }
                for (k, v) in st.details.iter() {
                    div { class: "p-row small", span { class: "p-k", {layer_label(k)} } span { class: "p-v", {isolate(v)} } }
                }
            }
        }
    }
}

/// A layer's name as a label that fits its column: words split at `_`, and
/// a line may break after each `.` (`tagnt.spelling_variants`).
fn layer_label(id: &str) -> String {
    id.replace('_', " ").replace('.', ".\u{200b}")
}

/// `Gen.1.1` → "Genesis 1:1".
/// One lexicon entry: headword line, then the definition with its styles,
/// line breaks and cross-references (tappable when the library can map
/// them to a verse).
fn lexicon_view(ui: Ui, e: &barley_core::LexEntry) -> Element {
    // the headword's own letters say its script (keys need not be Strong's numbers)
    let hebrew = e.lemma.as_deref().unwrap_or(&e.key).chars().any(|c| ('\u{0590}'..='\u{05FF}').contains(&c));
    let script = if hebrew || (e.lemma.is_none() && e.key.starts_with('H')) { "heb" } else { "grc" };
    let pos = e.morph.as_deref().map(barley_core::morph::stepbible_pos).unwrap_or_default();
    let also = e.also.iter().map(|(k, g)| format!("{g} ({k})")).collect::<Vec<_>>().join(" · ");
    // a key like G25 or H1254a means something to readers; a source's own id (UBS) doesn't
    let strongs_like = {
        let mut c = e.key.chars();
        matches!(c.next(), Some('G' | 'H')) && c.as_str().chars().next().is_some_and(|d| d.is_ascii_digit()) && e.key.len() <= 7
    };
    let heading = if strongs_like { format!("{} · {}", e.lexicon, e.key) } else { e.lexicon.clone() };
    rsx! {
        div { class: "p-sec", id: "lex-{e.key}", "{heading}" }
        div { class: "lex-head",
            if let Some(l) = &e.lemma {
                span { class: "lex-lemma {script}", {isolate(l)} }
            }
            if let Some(t) = &e.translit {
                span { class: "lex-translit", " {t}" }
            }
            if let Some(g) = &e.gloss {
                span { class: "lex-gloss", " · {g}" }
            }
        }
        if !pos.is_empty() {
            div { class: "lex-pos", "{pos}" }
        }
        if !also.is_empty() {
            div { class: "lex-pos", "Also: {also}" }
        }
        // one block per line: Blitz's inline hit-testing loses its place across <br>
        div { class: "lex-def",
            for (indent, line) in lines(&e.runs) {
                div { class: if indent { "lex-line indent" } else { "lex-line" },
                    for r in line {
                        {run_view(ui, r)}
                    }
                }
            }
        }
        if let Some(a) = &e.attribution {
            div { class: "lex-attr", "{a}" }
        }
    }
}

/// Where each line starts and ends, split at breaks. A table is one line
/// (drawn by `tables::view`).
fn line_spans(runs: &[barley_core::Run]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut start = 0;
    for i in 0..runs.len() {
        if i > start && tables::breaks(runs, i) {
            out.push((start, i));
            start = i;
        }
    }
    if start < runs.len() {
        out.push((start, runs.len()));
    }
    out
}

/// Split runs into lines at their breaks: (indented, runs). A table is one
/// line (drawn by `tables::view`).
fn lines(runs: &[barley_core::Run]) -> Vec<(bool, &[barley_core::Run])> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut indent = false;
    for (i, r) in runs.iter().enumerate() {
        if i > start && tables::breaks(runs, i) {
            out.push((indent, &runs[start..i]));
            start = i;
        }
        if i == start {
            indent = r.break_before.as_deref() == Some("indent");
        }
    }
    if start < runs.len() {
        out.push((indent, &runs[start..]));
    }
    out
}

fn run_view(ui: Ui, r: &barley_core::Run) -> Element {
    let mut class = String::from("lex-run");
    if r.bold {
        class.push_str(" b");
    }
    if r.italic {
        class.push_str(" i");
    }
    if r.small_caps {
        class.push_str(" sc");
    }
    mark_classes(&mut class, r.marks.iter().map(String::as_str));
    let text = if barley_core::bidi::is_rtl(&r.text) { isolate(&r.text) } else if r.small_caps { r.text.to_uppercase() } else { r.text.clone() };
    // notes in brackets after their word, with their styles and links
    let notes: Vec<Vec<barley_core::NotePart>> = if r.footnotes.is_empty() {
        Vec::new()
    } else {
        let lib = ui.lib();
        r.footnotes.iter().enumerate().map(|(i, n)| lib.note_parts(n, r.note_marks(i))).collect()
    };
    let after = r.after.clone();
    let word = match r.place {
        Some(p) => {
            class.push_str(" xref");
            rsx! { span { class: "{class}", onclick: move |_| ui.go_to_bible(p), "{text}" } }
        }
        None => rsx! { span { class: "{class}", "{text}" } },
    };
    rsx! {
        {tables::pages(ui, r)}
        {word}
        for parts in notes {
            " ["
            {note_view(ui, parts)}
            "]"
        }
        "{after}"
    }
}

/// A footnote's text with its styles, languages and links (SPEC §12.3).
fn note_view(ui: Ui, parts: Vec<barley_core::NotePart>) -> Element {
    rsx! {
        for part in parts {
            {note_part_view(ui, part)}
        }
    }
}

fn note_part_view(ui: Ui, part: barley_core::NotePart) -> Element {
    let mut class = String::from("lex-run");
    if part.bold {
        class.push_str(" b");
    }
    if part.italic {
        class.push_str(" i");
    }
    if part.small_caps {
        class.push_str(" sc");
    }
    mark_classes(&mut class, part.marks.iter().map(String::as_str));
    let text = if barley_core::bidi::is_rtl(&part.text) { isolate(&part.text) } else if part.small_caps { part.text.to_uppercase() } else { part.text };
    let lang = part.lang.unwrap_or_default();
    match part.place {
        Some(p) => {
            class.push_str(" xref");
            rsx! { span { class: "{class}", lang: "{lang}", onclick: move |_| ui.go_to_bible(p), "{text}" } }
        }
        None if class == "lex-run" && lang.is_empty() => rsx! { "{text}" },
        None => rsx! { span { class: "{class}", lang: "{lang}", "{text}" } },
    }
}

fn ref_label(r: &str) -> String {
    barley_core::split_ref(r).map(|(b, c, v)| format!("{} {c}:{v}", b.name)).unwrap_or_else(|| r.to_string())
}

/// "BSB: In the beginning · NA28: …", in reading order per resource.
fn aligned_label(st: &WordStudy) -> String {
    let mut groups: Vec<(String, Vec<String>)> = Vec::new();
    for a in &st.aligned {
        match groups.iter_mut().find(|g| g.0 == a.abbrev) {
            Some(g) => g.1.push(a.text.clone()),
            None => groups.push((a.abbrev.clone(), vec![a.text.clone()])),
        }
    }
    groups.into_iter().map(|(ab, w)| format!("{ab}: {}", isolate(&w.join(" ")))).collect::<Vec<_>>().join(" · ")
}

fn results_view(ui: Ui) -> Element {
    let lib = ui.lib();
    let r = match &*ui.results.read() {
        Some(Ok(r)) => r.clone(),
        Some(Err(e)) => {
            let e = e.clone();
            return rsx! { div { class: "message", "{e}" } };
        }
        None => return rsx! {},
    };
    let total: usize = r.counts.iter().map(|c| c.1).sum();
    let mut ui_m = ui;
    let note_hits = ui.notes.read().as_ref().ok().map(|n| barley_core::note_hits(n, &r.query)).unwrap_or_default();
    let notes_open = (ui.note_hits_open)();
    rsx! {
        div { class: "results-head", id: "results-head",
            button {
                class: "link",
                id: "back",
                onclick: move |_| {
                    ui_m.results.set(None);
                    ui.scroll_to_verse(ui.place.peek().verse);
                },
                "‹ Back to {ui.place.read().label()}"
            }
            span { " {total} verses for “{r.query.label()}”: " }
            span { {r.counts.iter().map(|(a, n)| format!("{a} {n}")).collect::<Vec<_>>().join(" · ")} }
            if r.truncated {
                span { class: "muted", " (showing the first {r.hits.len()})" }
            }
        }
        {search_options_view(ui)}
        if !note_hits.is_empty() {
            div { class: "texts", id: "note-hits",
                div { class: "text-group",
                    button {
                        class: "link",
                        id: "notes-group",
                        onclick: move |_| {
                            let open = *ui_m.note_hits_open.peek();
                            ui_m.note_hits_open.set(!open);
                        },
                        {format!("{} Your notes ({})", if notes_open { "−" } else { "+" }, note_hits.len())}
                    }
                    if notes_open {
                        for h in note_hits.iter().cloned() {
                            div { class: "hit",
                                button { class: "link", id: "note-hit-{h.id}", onclick: move |_| ui.open_any_note(&h.id), "{h.title}" }
                                div { class: "hit-text",
                                    for (t, m) in h.snippet.iter() {
                                        if *m { b { "{t}" } } else { "{t}" }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        {texts_view(ui, &r.query)}
        if r.hits.is_empty() {
            div { class: "message", if ui.texts.read().is_empty() && note_hits.is_empty() { "Nothing found." } else { "No Bible verse matches." } }
        }
        for h in r.hits.iter() {
            {hit_view(ui, &lib, h)}
        }
    }
}

/// How to search: modes, where, which Bibles, and recent searches. A
/// change searches again.
fn search_options_view(ui: Ui) -> Element {
    let mode = (ui.search_mode)();
    let scope = (ui.search_scope)();
    let shown = (ui.search_shown)();
    let here = ui.place.read().book;
    let book_scope = match scope {
        SearchScope::Book(b) => SearchScope::Book(b),
        _ => SearchScope::Book(here),
    };
    let current = ui.search_text.read().clone();
    let recent: Vec<String> = ui.searches.read().iter().rev().filter(|s| s.as_str() != current.trim()).take(6).cloned().collect();
    let again = move || {
        let s = ui.search_text.peek().clone();
        ui.search(&s);
    };
    let words = !Query::parse(&current).is_some_and(|q| q.is_tagged());
    rsx! {
        div { class: "search-options", id: "search-options",
            if words {
                div { class: "group wrap",
                    for m in Mode::ALL {
                        button {
                            id: "mode-{m:?}",
                            class: if m == mode { "chip on" } else { "chip" },
                            onclick: move |_| {
                                let mut sm = ui.search_mode;
                                sm.set(m);
                                again();
                            },
                            "{m.name()}"
                        }
                    }
                }
            }
            div { class: "group wrap",
                for (id, sc) in [("bible", SearchScope::Bible), ("ot", SearchScope::OldTestament), ("nt", SearchScope::NewTestament), ("book", book_scope)] {
                    button {
                        id: "scope-{id}",
                        class: if sc == scope { "chip on" } else { "chip" },
                        onclick: move |_| {
                            let mut ss = ui.search_scope;
                            ss.set(sc);
                            again();
                        },
                        "{sc.label()}"
                    }
                }
                button {
                    id: "search-shown",
                    class: if shown { "chip on" } else { "chip" },
                    onclick: move |_| {
                        let mut sh = ui.search_shown;
                        sh.set(!shown);
                        again();
                    },
                    if shown { "✓ Only the Bibles shown" } else { "Only the Bibles shown" }
                }
            }
            if words {
                p { class: "muted small", "Tip: \"exact words\" in quotes, -word to leave a word out, lov* for love, loved, loving…, recieve~ for words spelt nearly so, \"God light\"~10 for words within ten of each other. Hebrew and Greek: H430, @aorist+imperative, G25@V-AAM*." }
            } else {
                p { class: "muted small", "Tip: H430 H1254 for both in a verse; a form as words, @aorist+imperative or @qal+perfect, or as a code, @V-AAM-2P, with * and ?; G25@V-AAM* for one word in one form." }
            }
            if !recent.is_empty() {
                div { class: "group wrap",
                    span { class: "muted small", "Recent:" }
                    for q in recent {
                        button {
                            class: "link recent-search",
                            onclick: move |_| ui.search(&q),
                            "{q}"
                        }
                    }
                }
            }
        }
    }
}

/// Search results from dictionaries and commentaries, above the verses:
/// entries with exactly this headword, then one closed group per resource.
fn texts_view(ui: Ui, q: &Query) -> Element {
    let groups = ui.texts.read().clone();
    let loaded = ui.text_hits.read().clone();
    let words = q.label();
    let exact = match q {
        Query::Words { .. } => ui.lib().look_up(&words).unwrap_or_default().len(),
        Query::Strongs(_) | Query::Tagged { .. } => 0,
    };
    if groups.is_empty() && exact == 0 {
        return rsx! {};
    }
    rsx! {
        div { class: "texts", id: "texts",
            if exact > 0 {
                button { class: "link", id: "dict-exact", onclick: move |_| ui.look_up(&words), "Dictionary: {q.label()} ({exact})" }
            }
            for (i, g) in groups.iter().cloned().enumerate() {
                div { class: "text-group",
                    button {
                        class: "link",
                        id: "text-group-{i}",
                        onclick: move |_| {
                            let mut hits = ui.text_hits;
                            if hits.peek().contains_key(&i) {
                                hits.write().remove(&i);
                            } else {
                                ui.more_texts(i);
                            }
                        },
                        {format!("{} {} ({})", if loaded.contains_key(&i) { "−" } else { "+" }, g.title, g.keys.len())}
                    }
                    span { class: "muted", match g.kind { TextKind::Dictionary => " dictionary", TextKind::Commentary => " commentary", TextKind::Book => " book" } }
                    if let Some(hits) = loaded.get(&i) {
                        for (k, h) in hits.iter().cloned().enumerate() {
                            div { class: "hit",
                                button {
                                    class: "link",
                                    id: "text-hit-{i}-{k}",
                                    onclick: {
                                        let (e, q, keys) = (h.entry.clone(), q.clone(), g.keys.clone());
                                        move |_| match &e {
                                            TextEntry::Book(b) => ui.open_found(g.index, &b.section.key, q.clone(), keys.clone(), Some(ui.search_text.peek().clone())),
                                            _ => ui.open_entries(entry_head(&e).1, vec![e.clone()]),
                                        }
                                    },
                                    {entry_head(&h.entry).1}
                                }
                                div { class: "hit-text",
                                    for (t, m) in h.snippet.iter() {
                                        if *m { b { "{t}" } } else { "{t}" }
                                    }
                                }
                            }
                        }
                        if hits.len() < g.keys.len() {
                            button { class: "link", id: "text-more-{i}", onclick: move |_| ui.more_texts(i), "Show more ({g.keys.len() - hits.len()})" }
                        }
                    }
                }
            }
        }
    }
}

fn hit_view(ui: Ui, lib: &Library, h: &SearchHit) -> Element {
    let e = &lib.entries[h.entry];
    let dir = if e.rtl { "rtl" } else { "ltr" };
    let label = h.place.map(|p| p.label()).unwrap_or_else(|| h.own_ref.clone());
    let place = h.place;
    let class = format!("hit-text {}", lang_class(lib, h.entry));
    rsx! {
        div { class: "hit",
            div { class: "hit-ref",
                button {
                    class: "link",
                    onclick: move |_| {
                        if let Some(p) = place {
                            ui.go(p);
                        }
                    },
                    "{label}"
                }
                span { class: "muted", " {e.abbrev}" }
            }
            div { class: "{class}", dir: "{dir}",
                for w in h.words.iter() {
                    if h.hits.contains(&w.key.pos) {
                        b { "{w.text}" }
                    } else {
                        "{w.text}"
                    }
                    "{w.after}"
                }
            }
        }
    }
}

/// "yellow" → "Yellow".
fn capitalise(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// The end of a chapter: mark it read, and go on to the next.
fn chapter_end_view(ui: Ui, book: &'static barley_core::sheaf_refs::Book, chapter: u32, next: Option<(&'static barley_core::sheaf_refs::Book, u32)>, ids: bool) -> Element {
    let read = ui.progress.read().as_ref().is_ok_and(|p| p.is_read(book, chapter));
    // (unique ids: the chapter last jumped to has the plain one)
    let mark_id = if ids { "mark-read".to_string() } else { format!("mark-read-{}", ckey(book, chapter)) };
    rsx! {
        div { class: "next-chapter",
            button {
                id: "{mark_id}",
                class: if read { "toggle on" } else { "toggle" },
                title: if read { "Marked read; tap to unmark" } else { "Mark this chapter read" },
                onclick: move |_| ui.change_progress(|p| p.set_read(book, chapter, !read)),
                if read { "✓ Read" } else { "Mark as read" }
            }
            if let Some((nb, nc)) = next {
                button { id: "next-chapter", class: "link", onclick: move |_| ui.step(true), "Continue to {nb.name} {nc} ›" }
            }
        }
    }
}

/// Today's local day number.
pub(crate) fn today() -> i64 {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    barley_core::plans::day_number(secs, utc_offset(secs))
}

/// The local time's offset from UTC at a moment, from the C library (which
/// knows the system's time zone on Linux and Android).
#[cfg(unix)]
fn utc_offset(secs: i64) -> i64 {
    let t = secs as libc::time_t;
    // SAFETY: localtime_r only writes the tm it is given.
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    if unsafe { libc::localtime_r(&t, &mut tm) }.is_null() { 0 } else { tm.tm_gmtoff as i64 }
}

#[cfg(not(unix))]
fn utc_offset(_secs: i64) -> i64 {
    0
}

/// Reading plans being followed, plans to start, and chapters read by book.
fn plans_view(ui: Ui) -> Element {
    let today = today();
    let ask = ui.plan_ask.read().clone();
    let progress = ui.progress.read();
    let p = match &*progress {
        Ok(p) => p,
        Err(e) => {
            return rsx! {
                div { class: "shelf", id: "plans",
                    h2 { "Reading plans" }
                    div { class: "note bad", "Your reading progress could not be read, so it is left as it is and nothing new is saved: {e}" }
                }
            };
        }
    };
    let started = p.started();
    let to_start: Vec<&'static barley_core::Plan> = barley_core::plans::plans().iter().filter(|pl| !p.is_started(pl.id)).collect();
    // each following plan: its status and the day to read next, with each passage's state
    let following: Vec<_> = started
        .iter()
        .map(|(pl, s)| {
            let st = p.status(pl, s, today);
            let shown = ui.plan_days.read().get(pl.id).copied().filter(|&d| d < pl.days.len());
            let day = shown.or(st.next).map(|d| (d, p.day_done(s, &pl.days[d]), pl.days[d].iter().map(|ps| (*ps, p.passage_done(s, ps), p.passage_chapters_done(s, ps))).collect::<Vec<_>>()));
            (*pl, *s, st, day)
        })
        .collect();
    let books: Vec<(&'static barley_core::sheaf_refs::Book, usize, usize)> =
        barley_core::sheaf_refs::v11n::KJV.books().map(|b| { let (r, n) = p.book_progress(b); (b, r, n) }).filter(|(_, r, _)| *r > 0).collect();
    let testament = |range: std::ops::Range<usize>| {
        barley_core::sheaf_refs::v11n::KJV.books().enumerate().filter(|(i, _)| range.contains(i)).map(|(_, b)| p.book_progress(b)).fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1))
    };
    let (ot, nt) = (testament(0..39), testament(39..66));
    drop(progress);
    // today's readings in the devotionals (books read by the calendar), by book
    let (year, month, mday) = barley_core::plans::date(today);
    // (book, its title, [(section key, label)])
    type Readings = Vec<(usize, String, Vec<(String, String)>)>;
    let mut devotionals: Readings = Vec::new();
    for (s, part) in ui.lib().devotionals_on(year, month, mday).unwrap_or_default() {
        // "Morning" says enough under today's date; else the section's title
        let label = part.map(|p| format!("{}{}", p[..1].to_uppercase(), &p[1..])).unwrap_or_else(|| s.title.clone());
        match devotionals.last_mut() {
            Some(d) if d.0 == s.book => d.2.push((s.key, label)),
            _ => devotionals.push((s.book, ui.lib().books.get(s.book).map(|e| e.title.clone()).unwrap_or_default(), vec![(s.key, label)])),
        }
    }
    rsx! {
        div { class: "shelf", id: "plans",
            h2 { "Reading plans" }
            if !devotionals.is_empty() {
                div { class: "plan", id: "today",
                    h3 { "Today, {barley_core::plans::date_label(today)}" }
                    for (i, (bi, book, readings)) in devotionals.into_iter().enumerate() {
                        div { class: "devotional",
                            p { class: "plan-meta", "{book}" }
                            div { class: "group wrap",
                                for (j, (key, label)) in readings.into_iter().enumerate() {
                                    button { id: "devotional-{i}-{j}", onclick: move |_| ui.open_section(bi, &key), "{label}" }
                                }
                            }
                        }
                    }
                }
            }
            for (pl, s, st, day) in following {
                div { class: "plan", id: "plan-{pl.id}",
                    h3 { "{pl.name}" }
                    p { class: "plan-meta", id: "plan-{pl.id}-status",
                        {plan_status(pl, &s, &st)}
                    }
                    div { class: "meter",
                        div { class: "meter-fill", style: "width: {st.chapters_done * 100 / st.chapters.max(1)}%" }
                    }
                    p { class: "plan-meta", "{st.chapters_done} of {st.chapters} chapters" }
                    if let Some((d, day_done, passages)) = day {
                        div { class: "group plan-day",
                            button {
                                id: "plan-prev-{pl.id}",
                                class: "nav-small",
                                disabled: d == 0,
                                onclick: move |_| { let mut pd = ui.plan_days; pd.write().insert(pl.id, d.saturating_sub(1)); },
                                "‹"
                            }
                            h4 { id: "plan-day-{pl.id}",
                                {format!("Day {}{}{}", d + 1, if d as i64 == st.today { " (today)" } else { "" }, if day_done { " · done" } else { "" })}
                            }
                            button {
                                id: "plan-next-{pl.id}",
                                class: "nav-small",
                                disabled: d + 1 >= pl.days.len(),
                                onclick: move |_| { let mut pd = ui.plan_days; pd.write().insert(pl.id, d + 1); },
                                "›"
                            }
                        }
                        for (i, (ps, done, some)) in passages.into_iter().enumerate() {
                            div { class: "plan-reading",
                                button {
                                    id: "tick-{pl.id}-{i}",
                                    class: if done { "tick on" } else { "tick" },
                                    title: if done { "Done; tap to undo" } else { "Mark done" },
                                    onclick: move |_| ui.change_progress(|p| p.set_passage(&ps, !done)),
                                    if done { "✓" } else { "" }
                                }
                                button { id: "read-{pl.id}-{i}", class: "link", onclick: move |_| ui.go(ps.place()), "{ps.label()}" }
                                if !done && some > 0 {
                                    span { class: "plan-meta", id: "part-{pl.id}-{i}", "{some} of {ps.last - ps.first + 1} read" }
                                }
                            }
                        }
                    } else {
                        p { "Every day is done. Well done!" }
                    }
                    match ask.clone() {
                        Some(PlanAsk::Stop(id)) if id == pl.id => rsx! {
                            div { class: "note",
                                p { "Stop following {pl.name}? Chapters stay marked read; starting it again begins at day 1." }
                                div { class: "group",
                                    button { id: "plan-stop-yes", class: "danger", onclick: move |_| { ui.change_progress(|p| p.stop(id)); let mut a = ui.plan_ask; a.set(None); }, "Stop following" }
                                    button { onclick: move |_| { let mut a = ui.plan_ask; a.set(None); }, "Keep" }
                                }
                            }
                        },
                        Some(PlanAsk::Restart(id)) if id == pl.id => rsx! {
                            div { class: "note",
                                p { "Start {pl.name} again from day 1 today? Chapters stay marked read, but the plan's days begin undone." }
                                div { class: "group",
                                    button { id: "plan-restart-yes", class: "danger", onclick: move |_| { ui.change_progress(|p| p.start(id, today)); let mut a = ui.plan_ask; a.set(None); }, "Start again" }
                                    button { onclick: move |_| { let mut a = ui.plan_ask; a.set(None); }, "Keep" }
                                }
                            }
                        },
                        _ => rsx! {
                            div { class: "group plan-actions",
                                button { id: "plan-restart-{pl.id}", onclick: move |_| { let mut a = ui.plan_ask; a.set(Some(PlanAsk::Restart(pl.id))); }, "Start again" }
                                button { id: "plan-stop-{pl.id}", onclick: move |_| { let mut a = ui.plan_ask; a.set(Some(PlanAsk::Stop(pl.id))); }, "Stop" }
                            }
                        },
                    }
                }
            }
            if !to_start.is_empty() {
                h3 { if started.is_empty() { "Start a plan" } else { "More plans" } }
            }
            for pl in to_start {
                div { class: "plan", id: "plan-{pl.id}",
                    p { b { "{pl.name}" } }
                    p { class: "plan-meta", "{pl.about} {pl.days.len()} days, {pl.chapter_count()} chapters." }
                    match ask.clone() {
                        Some(PlanAsk::From(id, text)) if id == pl.id => {
                            let day: Option<usize> = text.trim().parse().ok().filter(|d| (1..=pl.days.len()).contains(d));
                            rsx! {
                                div { class: "group wrap",
                                    span { "I'm on day" }
                                    input {
                                        id: "plan-from-day",
                                        class: "field",
                                        r#type: "number",
                                        value: "{text}",
                                        oninput: move |e| { let mut a = ui.plan_ask; a.set(Some(PlanAsk::From(id, e.value()))); },
                                    }
                                    button {
                                        id: "plan-from-start",
                                        class: "primary",
                                        disabled: day.is_none(),
                                        onclick: move |_| {
                                            if let Some(d) = day {
                                                ui.change_progress(|p| p.start_at(id, today, d - 1));
                                                let mut a = ui.plan_ask;
                                                a.set(None);
                                            }
                                        },
                                        "Start there"
                                    }
                                    button { onclick: move |_| { let mut a = ui.plan_ask; a.set(None); }, "Cancel" }
                                }
                                p { class: "plan-meta", "Days before it are marked read." }
                            }
                        }
                        _ => rsx! {
                            div { class: "group",
                                button { id: "plan-start-{pl.id}", class: "primary", onclick: move |_| ui.change_progress(|p| p.start(pl.id, today)), "Start today" }
                                button { id: "plan-from-{pl.id}", onclick: move |_| { let mut a = ui.plan_ask; a.set(Some(PlanAsk::From(pl.id, String::new()))); }, "Already part way…" }
                            }
                        },
                    }
                }
            }
            h3 { "Chapters read" }
            p { class: "plan-meta", id: "read-totals", "Old Testament: {ot.0} of {ot.1}. New Testament: {nt.0} of {nt.1}." }
            if books.is_empty() {
                p { class: "plan-meta", "Mark a chapter read at its end, or tick a plan's reading. Read chapters are shown in the chapter chooser." }
            }
            for (b, r, n) in books {
                div { class: "book-progress",
                    button {
                        class: "link",
                        onclick: move |_| {
                            let (mut c, mut cc, mut v) = (ui.choosing, ui.choosing_chapter, ui.view);
                            c.set(Some(b));
                            cc.set(None);
                            v.set(View::Choose);
                        },
                        "{b.name}"
                    }
                    span { class: "plan-meta", "{r} of {n}" }
                    div { class: "meter small",
                        div { class: "meter-fill", style: "width: {r * 100 / n.max(1)}%" }
                    }
                }
            }
        }
    }
}

/// "Day 12 of 365 · 3 days behind · started 4 December 2026".
fn plan_status(pl: &barley_core::Plan, s: &barley_core::Started, st: &barley_core::Status) -> String {
    let len = pl.days.len() as i64;
    let day = if st.today < 0 {
        format!("Begins {}", barley_core::plans::date_label(s.start_day))
    } else if st.today >= len {
        format!("{len} days, ended {}", barley_core::plans::date_label(s.start_day + len - 1))
    } else {
        format!("Day {} of {len}", st.today + 1)
    };
    let pace = match st.next {
        None => "finished".to_string(),
        Some(_) if st.behind > 0 => format!("{} behind", days(st.behind)),
        Some(n) if (n as i64) > st.today + 1 => format!("{} ahead", days((n as i64 - st.today - 1) as usize)),
        Some(_) => "on schedule".to_string(),
    };
    format!("{day} · {pace} · started {}", barley_core::plans::date_label(s.start_day))
}

fn days(n: usize) -> String {
    if n == 1 { "1 day".into() } else { format!("{n} days") }
}

/// What a backup holds, with the choices for restoring it.
fn restore_view(ui: Ui) -> Element {
    let Some(rs) = ui.restore.read().clone() else { return rsx! {} };
    let c = rs.contents.clone();
    let b = &c.backup;
    let made = barley_core::plans::date_label(barley_core::plans::day_number(b.made as i64, utc_offset(b.made as i64)));
    let new_keys: Vec<barley_core::KeyInfo> = c.keys.iter().filter(|k| !k.trusted).cloned().collect();
    let missing: Vec<String> = c.missing.iter().map(|r| r.title.clone()).collect();
    let set = move |f: &dyn Fn(&mut RestoreState)| {
        let mut r = ui.restore;
        if let Some(st) = &mut *r.write() {
            f(st);
        }
    };
    rsx! {
        div { class: "note", id: "restore-panel",
            p { b { "Backup from {b.device}, made {made}" } }
            p { "{c.notes} notes and bookmarks and {c.chapters_read} chapters read, merged with yours (the newer version of each wins)." }
            div { class: "group wrap",
                button {
                    id: "restore-settings",
                    class: if rs.settings_and_place { "toggle on wrap-btn" } else { "toggle wrap-btn" },
                    onclick: move |_| set(&|s| s.settings_and_place = !s.settings_and_place),
                    "Settings and reading place too"
                }
            }
            if !c.new_repositories.is_empty() {
                div { class: "group wrap",
                    button {
                        id: "restore-repos",
                        class: if rs.repositories { "toggle on wrap-btn" } else { "toggle wrap-btn" },
                        onclick: move |_| set(&|s| s.repositories = !s.repositories),
                        {format!("Add the repositories: {}", c.new_repositories.join(", "))}
                    }
                }
            }
            if !new_keys.is_empty() {
                p { class: "plan-meta", "Publisher keys in the backup. Trusting a key lets resources it signed install here, so tick only keys you recognise; compare fingerprints with the publisher if unsure." }
                for (i, k) in new_keys.into_iter().enumerate() {
                    div { class: "group wrap",
                        button {
                            id: "restore-key-{i}",
                            class: if rs.keys.contains(&k.line) { "toggle on wrap-btn" } else { "toggle wrap-btn" },
                            onclick: {
                                let line = k.line.clone();
                                move |_| set(&|s| if let Some(j) = s.keys.iter().position(|l| *l == line) { s.keys.remove(j); } else { s.keys.push(line.clone()); })
                            },
                            "Trust {k.name}"
                        }
                        span { class: "plan-meta", "{k.fingerprint}" }
                    }
                }
            }
            if !missing.is_empty() {
                p { class: "plan-meta", id: "restore-missing", {format!("Not installed here (install them from the Library): {}.", missing.join(", "))} }
            }
            div { class: "group plan-actions",
                button { id: "restore-go", class: "primary", onclick: move |_| ui.do_restore(), "Restore" }
                button { onclick: move |_| { let mut r = ui.restore; r.set(None); }, "Cancel" }
            }
        }
    }
}

/// Text size and theme.
/// A warning while the system won't show Barley's notifications. Checked
/// again each second: the answer to Android's question comes after the
/// reminder was turned on, and the user may change it in the phone's settings.
#[component]
fn ReminderBlocked() -> Element {
    let mut allowed = use_signal(crate::reminder::notifications_allowed);
    use_hook(|| {
        spawn(async move {
            loop {
                sleep_ms(1000).await;
                let now = crate::reminder::notifications_allowed();
                let was = *allowed.peek();
                if now != was {
                    allowed.set(now);
                }
            }
        })
    });
    if allowed() {
        return rsx! {};
    }
    rsx! {
        div { class: "note bad", id: "reminder-blocked", "Notifications from Barley are turned off in the phone's settings, so reminders can't be shown." }
    }
}

fn settings_view(ui: Ui) -> Element {
    let s = (ui.settings)();
    let msg = ui.settings_msg.read().clone();
    let themes: &[(Theme, &str, &str)] = if cfg!(target_os = "android") {
        &[(Theme::Light, "theme-light", "Light"), (Theme::Dark, "theme-dark", "Dark"), (Theme::System, "theme-system", "Match the phone")]
    } else {
        &[(Theme::Light, "theme-light", "Light"), (Theme::Dark, "theme-dark", "Dark")]
    };
    rsx! {
        div { class: "shelf", id: "settings",
            h2 { "Settings" }
            if let Some(m) = msg {
                div { class: "note bad", id: "settings-msg", "{m}" }
            }
            if (ui.updates_first)() {
                {updates::updates_settings(ui)}
            }
            h3 { "Text size" }
            div { class: "group wrap",
                for size in barley_core::settings::TEXT_SIZES.iter().copied() {
                    button {
                        id: "size-{size}",
                        class: if s.text_size == size { "toggle on" } else { "toggle" },
                        onclick: move |_| ui.set_settings(Settings { text_size: size, ..s }),
                        "{size}%"
                    }
                }
            }
            div { class: "sample", "In the beginning God created the heaven and the earth." }
            h3 { "Reading" }
            div { class: "group wrap",
                button {
                    id: "red-letters",
                    class: if s.red_letters { "toggle on" } else { "toggle" },
                    onclick: move |_| ui.set_settings(Settings { red_letters: !s.red_letters, ..s }),
                    "Words of Jesus in red"
                }
                button {
                    id: "paragraphs",
                    class: if s.paragraphs { "toggle on" } else { "toggle" },
                    onclick: move |_| ui.set_settings(Settings { paragraphs: !s.paragraphs, ..s }),
                    "Paragraphs (when one Bible is shown)"
                }
                button {
                    id: "upright-panes",
                    class: if s.upright_panes { "toggle on" } else { "toggle" },
                    title: "Otherwise they are side by side, verse by verse",
                    onclick: move |_| ui.set_settings(Settings { upright_panes: !s.upright_panes, ..s }),
                    "Phone held upright: a pane for each Bible"
                }
                button {
                    id: "beside",
                    class: if s.beside { "toggle on" } else { "toggle" },
                    title: "On a computer, a tablet or a phone held sideways",
                    onclick: move |_| ui.set_settings(Settings { beside: !s.beside, ..s }),
                    "Wide screens: books and notes beside the Bibles"
                }
                button {
                    id: "choose-verse",
                    class: if s.choose_verse { "toggle on" } else { "toggle" },
                    title: "Otherwise a chapter opens at its start",
                    onclick: move |_| ui.set_settings(Settings { choose_verse: !s.choose_verse, ..s }),
                    "Chooser: pick a verse after the chapter"
                }
                button {
                    id: "page-numbers",
                    class: if s.page_numbers { "toggle on" } else { "toggle" },
                    title: "In books and commentaries that keep the pages of a printed edition",
                    onclick: move |_| ui.set_settings(Settings { page_numbers: !s.page_numbers, ..s }),
                    "Printed page numbers"
                }
                if cfg!(target_os = "android") {
                    button {
                        id: "keep-awake",
                        class: if s.keep_awake { "toggle on" } else { "toggle" },
                        onclick: move |_| ui.set_settings(Settings { keep_awake: !s.keep_awake, ..s }),
                        "Keep the screen on"
                    }
                }
            }
            div { class: "group wrap",
                span { class: "muted small", "Line spacing:" }
                for (ls, name) in barley_core::settings::LINE_SPACINGS.iter().copied() {
                    button {
                        id: "spacing-{ls}",
                        class: if s.line_spacing == ls { "toggle on" } else { "toggle" },
                        onclick: move |_| ui.set_settings(Settings { line_spacing: ls, ..s }),
                        "{name}"
                    }
                }
            }
            div { class: "group wrap",
                span { class: "muted small", "Font:" }
                for (f, id, name) in [(Font::Gentium, "font-gentium", "Gentium"), (Font::Serif, "font-serif", "System serif"), (Font::Sans, "font-sans", "System sans-serif")] {
                    button {
                        id: "{id}",
                        class: if s.font == f { "toggle on" } else { "toggle" },
                        onclick: move |_| ui.set_settings(Settings { font: f, ..s }),
                        "{name}"
                    }
                }
            }
            div { class: "group wrap",
                span { class: "muted small", "Margins:" }
                for (m, name) in barley_core::settings::MARGINS.iter().copied() {
                    button {
                        id: "margins-{m}",
                        class: if s.margins == m { "toggle on" } else { "toggle" },
                        onclick: move |_| ui.set_settings(Settings { margins: m, ..s }),
                        "{name}"
                    }
                }
            }
            h3 { "Reading reminder" }
            if crate::reminder::supported() {
                div { class: "group wrap",
                    button {
                        id: "reminder-off",
                        class: if s.reminder.is_none() { "toggle on" } else { "toggle" },
                        onclick: move |_| ui.set_settings(Settings { reminder: None, ..s }),
                        "Off"
                    }
                    button {
                        id: "reminder-on",
                        class: if s.reminder.is_some() { "toggle on" } else { "toggle" },
                        onclick: move |_| ui.set_settings(Settings { reminder: Some(s.reminder.unwrap_or(7 * 60 + 30)), ..s }),
                        "Each day"
                    }
                }
                if let Some(at) = s.reminder {
                    div { class: "group wrap",
                        for (id, by, name) in [("reminder-back-hour", -60, "−1 h"), ("reminder-back", -15, "−15 min")] {
                            button { id: "{id}", onclick: move |_| ui.set_settings(Settings { reminder: Some(((at as i32 + by).rem_euclid(1440)) as u16), ..s }), "{name}" }
                        }
                        span { class: "reminder-time", id: "reminder-time", {barley_core::reminder::time_label(at)} }
                        for (id, by, name) in [("reminder-on-15", 15, "+15 min"), ("reminder-on-hour", 60, "+1 h")] {
                            button { id: "{id}", onclick: move |_| ui.set_settings(Settings { reminder: Some(((at as i32 + by).rem_euclid(1440)) as u16), ..s }), "{name}" }
                        }
                    }
                    p { class: "plan-meta", "At {barley_core::reminder::time_label(at)} each day, a notification with your reading plans' readings for the day and the devotionals you have, even with Barley closed. None on a day whose readings are done." }
                    ReminderBlocked {}
                }
            } else {
                p { class: "plan-meta", "Not available on this system yet." }
            }
            h3 { "Backup and restore" }
            p { class: "plan-meta", "A backup is one file with your notes, bookmarks, labels, reading plans and settings, and the lists of your repositories, trusted keys and resources. Restoring merges it with what is here." }
            div { class: "group wrap",
                button { id: "backup-make", onclick: move |_| ui.make_backup(), "Make a backup…" }
                button { id: "backup-restore", onclick: move |_| ui.pick_backup(), "Restore from a backup…" }
            }
            if let Some(m) = ui.backup_msg.read().clone() {
                div { class: if m.is_ok() { "note" } else { "note bad" }, id: "backup-msg", {m.clone().unwrap_or_else(|e| e)} }
            }
            if ui.restore.read().is_some() {
                {restore_view(ui)}
            }
            if cfg!(feature = "gpu") {
                h3 { "Scrolling test" }
                p { class: "plan-meta", "Measures how smoothly Barley scrolls on this device: you drag the text for a few seconds, then it shows the display's refresh rate and how long each frame took to draw. A screenshot of the results helps find what to improve." }
                div { class: "group wrap",
                    button { id: "scroll-test-start", onclick: move |_| ui.start_scroll_test(), "Start the scrolling test" }
                }
            }
            if !(ui.updates_first)() {
                {updates::updates_settings(ui)}
            }
            h3 { "Diagnostics" }
            p { class: "plan-meta", "A line at the bottom of the screen showing what changed in the last half second: the reading position (to fractions of a pixel), the window's size, the space kept for the system bars, and how many frames were drawn. If the text moves when you aren't touching it, a screenshot of this line shows why." }
            div { class: "group wrap",
                button { id: "diag-toggle", class: if ui.diag_line.read().is_some() { "toggle on" } else { "toggle" }, onclick: move |_| ui.toggle_diag(), "Show what moves" }
            }
            {crash_log_view(ui)}
            {ask::assistant_settings(ui)}
            h3 { "Sync" }
            div { class: "group wrap",
                button { id: "sync-btn", onclick: move |_| { let mut v = ui.view; v.set(View::Sync); }, "Sync between devices…" }
            }
            h3 { "Theme" }
            div { class: "group wrap",
                for &(theme, id, label) in themes {
                    button {
                        id: "{id}",
                        class: if s.theme == theme { "toggle on" } else { "toggle" },
                        onclick: move |_| ui.set_settings(Settings { theme, ..s }),
                        "{label}"
                    }
                }
            }
        }
    }
}

/// Shown on a conflict copy of a note.
const CONFLICT_NOTE: &str = "This note was edited on two devices at once; this is the other version. Edit it to keep it, or delete it.";

/// "just now", "5 minutes ago", "3 hours ago", or the date.
fn ago(secs: u64) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let d = now.saturating_sub(secs);
    match d {
        0..60 => "just now".into(),
        60..120 => "a minute ago".into(),
        120..3600 => format!("{} minutes ago", d / 60),
        3600..7200 => "an hour ago".into(),
        7200..86_400 => format!("{} hours ago", d / 3600),
        _ => barley_core::plans::date_label(barley_core::plans::day_number(secs as i64, utc_offset(secs as i64))),
    }
}

/// A QR code as rows of dark and light runs (black on white in both
/// themes, so scanners read it).
fn qr_view(text: &str) -> Element {
    let Ok(code) = qrcode::QrCode::with_error_correction_level(text.as_bytes(), qrcode::EcLevel::M) else {
        return rsx! { div { class: "note bad", "The invitation is too long for a QR code; copy the text instead." } };
    };
    let w = code.width();
    let colors = code.to_colors();
    let rows: Vec<Vec<(bool, usize)>> = colors
        .chunks(w)
        .map(|row| {
            let mut runs: Vec<(bool, usize)> = vec![];
            for c in row {
                let dark = *c == qrcode::Color::Dark;
                match runs.last_mut() {
                    Some((d, n)) if *d == dark => *n += 1,
                    _ => runs.push((dark, 1)),
                }
            }
            runs
        })
        .collect();
    rsx! {
        div { class: "qr", id: "sync-qr", style: "background: #ffffff; padding: 16px;",
            for row in rows {
                div { class: "qr-row",
                    for (dark, n) in row {
                        div { style: if dark { format!("width: {}px; height: 4px; background: #000000;", n * 4) } else { format!("width: {}px; height: 4px;", n * 4) } }
                    }
                }
            }
        }
    }
}

/// How devices on different networks reach each other (off unless chosen).
fn relay_view(ui: Ui, connected: Option<String>) -> Element {
    use barley_sync::Relay;
    let setting = ui.relay_setting();
    let own_open = (ui.relay_own)();
    let is = |r: &Relay| std::mem::discriminant(r) == std::mem::discriminant(&setting);
    rsx! {
        h3 { "Away from home" }
        p { class: "plan-meta", "When your devices are on different networks, a relay can pass the encrypted data between them. It can't read your notes, but it sees your devices' internet addresses." }
        div { class: "group wrap",
            button { id: "relay-off", class: if is(&Relay::Off) { "toggle on" } else { "toggle" }, onclick: move |_| ui.set_relay(Relay::Off), "Same network only" }
            button { id: "relay-public", class: if is(&Relay::Public) { "toggle on" } else { "toggle" }, onclick: move |_| ui.set_relay(Relay::Public), "Public relay (iroh)" }
            button {
                id: "relay-own",
                class: if is(&Relay::Own { url: String::new(), cert_pem: None }) { "toggle on" } else { "toggle" },
                onclick: move |_| {
                    let (mut o, mut u, mut c) = (ui.relay_own, ui.relay_url, ui.relay_cert);
                    if let Relay::Own { url, cert_pem } = ui.relay_setting() {
                        u.set(url);
                        c.set(cert_pem.unwrap_or_default());
                    }
                    o.set(true);
                },
                "My own relay…"
            }
        }
        if let Relay::Own { url, .. } = &setting {
            p { class: "plan-meta", id: "relay-own-url", "Your relay: {url}" }
        }
        if !matches!(setting, Relay::Off) && ui.sync.read().is_some() {
            p { class: "plan-meta", id: "relay-state",
                {match &connected { Some(u) => format!("Connected to the relay ({u})."), None => "Not connected to the relay yet.".to_string() }}
            }
        }
        if own_open {
            div { class: "note",
                p { "The address of your iroh relay, starting with https://" }
                input {
                    id: "relay-url-field",
                    class: "field wide",
                    placeholder: "https://relay.example.org",
                    value: "{ui.relay_url}",
                    oninput: move |e| { let mut u = ui.relay_url; u.set(e.value()); },
                }
                p { class: "plan-meta", "Only if its certificate is self-signed: paste the certificate (PEM text). A certificate from a public authority such as Let's Encrypt needs nothing here." }
                textarea {
                    id: "relay-cert-field",
                    class: "note-text",
                    value: "{ui.relay_cert}",
                    oninput: move |e| { let mut c = ui.relay_cert; c.set(e.value()); },
                }
                div { class: "group",
                    button {
                        id: "relay-own-save",
                        class: "primary",
                        onclick: move |_| {
                            let url = ui.relay_url.peek().trim().to_string();
                            let cert = ui.relay_cert.peek().trim().to_string();
                            ui.set_relay(Relay::Own { url, cert_pem: (!cert.is_empty()).then_some(cert) });
                        },
                        "Use this relay"
                    }
                    button { onclick: move |_| { let mut o = ui.relay_own; o.set(false); }, "Cancel" }
                }
            }
        }
    }
}

/// Syncing through a shared folder as well (Syncthing, a USB stick, …).
fn folder_view(ui: Ui, st: &barley_sync::Status) -> Element {
    let shown = st.folder.as_deref().map(crate::syncfolder::display);
    let state = match &st.folder_result {
        None => "Not checked yet.".to_string(),
        Some(Ok(t)) => format!("Checked {}.", ago(*t)),
        Some(Err(e)) => format!("Problem: {e}"),
    };
    let bad = matches!(st.folder_result, Some(Err(_)));
    rsx! {
        h3 { "Sync folder" }
        p { class: "plan-meta", "Also sync through a folder that something else copies between your devices, such as Syncthing or a USB stick: choose that shared folder on each device. Barley keeps its own encrypted files in \u{201c}Barley sync\u{201d} inside it." }
        if let Some(name) = shown {
            p { id: "sync-folder", "Folder: {name}" }
            p { class: if bad { "note bad" } else { "plan-meta" }, id: "sync-folder-state", "{state}" }
            div { class: "group wrap",
                button { id: "sync-folder-choose", onclick: move |_| ui.choose_sync_folder(), "Choose another folder…" }
                button { id: "sync-folder-stop", onclick: move |_| ui.set_sync_folder(None), "Stop using the folder" }
            }
        } else {
            button { id: "sync-folder-choose", onclick: move |_| ui.choose_sync_folder(), "Choose a folder…" }
        }
    }
}

/// Pairing devices and syncing with them.
fn sync_view(ui: Ui) -> Element {
    let st = ui.sync_status.read().clone();
    let msg = ui.sync_msg.read().clone();
    let leave = (ui.sync_leave)();
    let removing = ui.sync_remove.read().clone();
    let join_text = ui.join_text.read().clone();
    rsx! {
        div { class: "shelf", id: "sync",
            h2 { "Sync between devices" }
            p { class: "plan-meta", "Notes, bookmarks, labels and reading plans go directly between your devices, encrypted: on the same network, or anywhere if you choose a relay below. Where you are reading stays on each device." }
            if let Some(m) = msg {
                div { class: if m.is_ok() { "note" } else { "note bad" }, id: "sync-msg", {m.clone().unwrap_or_else(|e| e)} }
            }
            if let Some(m) = st.message.clone() {
                div { class: if m.is_ok() { "note" } else { "note bad" }, id: "sync-status-msg", {m.clone().unwrap_or_else(|e| e)} }
            }
            if let Some(inv) = st.inviting.clone() {
                h3 { "Add a device" }
                p { "On the other device, open Barley, then Settings, Sync between devices, and paste this invitation (or scan the code). It works once, for ten minutes, and both devices need to be on the same network." }
                {qr_view(&inv.text)}
                div { class: "invite-text", id: "sync-invite-text", "{inv.text}" }
                div { class: "group",
                    button {
                        id: "sync-copy",
                        onclick: move |_| {
                            let t = inv.text.clone();
                            let mut n = ui.notice;
                            n.set(Some(match crate::share::copy(t) { Ok(()) => "Invitation copied".into(), Err(e) => format!("Copying failed: {e}") }));
                        },
                        "Copy"
                    }
                    if crate::share::CAN_SHARE {
                        button { id: "sync-share", onclick: { let t = st.inviting.clone().map(|i| i.text).unwrap_or_default(); move |_| { let _ = crate::share::share(t.clone()); } }, "Share" }
                    }
                    button { id: "sync-cancel", onclick: move |_| ui.sync_cancel_invite(), "Cancel" }
                }
                p { class: "plan-meta", "Waiting for the other device…" }
            } else if st.paired {
                h3 { "Your devices" }
                p { class: "plan-meta", id: "sync-this", "This device: {st.name}" }
                if st.devices.is_empty() {
                    p { "No other devices yet. Choose Add a device to show an invitation." }
                }
                for d in st.devices.clone() {
                    div { class: "device-row",
                        b { "{d.name}" }
                        span { class: "plan-meta",
                            {match (d.last_sync, d.reached) {
                                (_, Some(false)) => format!("not reachable now{}", d.last_sync.map(|t| format!(" · last synced {}", ago(t))).unwrap_or_default()),
                                (Some(t), _) => format!("synced {}", ago(t)),
                                (None, _) => "not synced yet".into(),
                            }}
                        }
                        if removing.as_deref() == Some(d.id.as_str()) {
                            span { "Remove {d.name}? It keeps its own copy." }
                            button { class: "danger", id: "sync-remove-yes", onclick: { let id = d.id.clone(); move |_| ui.sync_remove_device(&id) }, "Remove" }
                            button { onclick: move |_| { let mut r = ui.sync_remove; r.set(None); }, "Keep" }
                        } else {
                            button { class: "nav-small", onclick: { let id = d.id.clone(); move |_| { let mut r = ui.sync_remove; r.set(Some(id.clone())); } }, "Remove" }
                        }
                    }
                }
                div { class: "group plan-actions",
                    button {
                        id: "sync-now",
                        class: "primary",
                        disabled: st.syncing,
                        onclick: move |_| ui.sync_now(),
                        if st.syncing { "Syncing…" } else { "Sync now" }
                    }
                    button { id: "sync-add", onclick: move |_| ui.sync_invite(), "Add a device" }
                }
                {relay_view(ui, st.relay.clone())}
                {folder_view(ui, &st)}
                if cfg!(not(target_os = "android")) {
                    h3 { "When Barley closes" }
                    div { class: "group wrap",
                        button {
                            id: "sync-background",
                            class: if st.background { "toggle on" } else { "toggle" },
                            onclick: move |_| ui.set_sync_background(!st.background),
                            "Keep syncing after Barley closes"
                        }
                    }
                    p { class: "plan-meta", "Barley goes on syncing without a window until you open it again, so your other devices can reach this computer while it is on." }
                }
                h3 { "Stop syncing" }
                if leave {
                    p { "Stop syncing on this device? Its notes and plans stay here; the other devices keep theirs." }
                    div { class: "group",
                        button { class: "danger", id: "sync-leave-yes", onclick: move |_| ui.sync_leave(), "Stop syncing" }
                        button { onclick: move |_| { let mut l = ui.sync_leave; l.set(false); }, "Keep syncing" }
                    }
                } else {
                    button { id: "sync-leave", onclick: move |_| { let mut l = ui.sync_leave; l.set(true); }, "Stop syncing on this device…" }
                }
            } else {
                h3 { "Add a device" }
                p { "Show an invitation here, then open it on your other device." }
                button { id: "sync-add", class: "primary", onclick: move |_| ui.sync_invite(), "Show an invitation" }
                h3 { "Join a device" }
                p { "On the device that already has your notes, choose Show an invitation. Then paste it here:" }
                div { class: "group wrap",
                    input {
                        id: "sync-join-field",
                        class: "field wide",
                        placeholder: "barley-pair1:…",
                        value: "{join_text}",
                        oninput: move |e| { let mut j = ui.join_text; j.set(e.value()); },
                    }
                    if cfg!(target_os = "android") {
                        button { id: "sync-paste", onclick: move |_| ui.sync_paste(), "Paste" }
                    }
                    button {
                        id: "sync-join",
                        class: "primary",
                        disabled: st.joining || join_text.trim().is_empty(),
                        onclick: move |_| ui.sync_join(),
                        if st.joining { "Joining…" } else { "Join" }
                    }
                }
                {relay_view(ui, st.relay.clone())}
            }
        }
    }
}

/// A highlight colour Barley can show; one from a newer Barley shows as the first.
fn known_colour(c: &str) -> &str {
    if barley_core::notes::COLOURS.contains(&c) { c } else { barley_core::notes::COLOURS[0] }
}

/// Which of the chooser's grids is shown: the books, a book's chapters or a
/// chapter's verses.
#[derive(Clone, Copy, PartialEq, Eq)]
struct ChooserGrid(Option<&'static str>, Option<u32>);

impl ChooserGrid {
    fn now(ui: Ui) -> ChooserGrid {
        ChooserGrid((*ui.choosing.peek()).map(|b| b.osis), *ui.choosing_chapter.peek())
    }
}

/// Books in three groups, then the chapters of the chosen one, then (if
/// the setting is on) the verses of the chapter.
fn chooser_view(ui: Ui) -> Element {
    let lib = ui.lib();
    // where the reading it chooses for is (the main one, or a work pane's own)
    let here = match (ui.choose_for)() {
        Some(k) => ui.reader(k).map(|r| (r.place)()).unwrap_or_else(|| (ui.place)()),
        None => (ui.place)(),
    };
    let recent: Vec<Place> = {
        let r = barley_core::Reading { visited: (ui.visited)(), ..Default::default() };
        r.recent(9).into_iter().filter(|p| (p.book.osis, p.chapter) != (here.book.osis, here.chapter)).collect()
    };
    let Some(book) = (ui.choosing)() else {
        let books = lib.books();
        let index = |b: &barley_core::sheaf_refs::Book| barley_core::sheaf_refs::book_index(b.osis).unwrap_or(usize::MAX);
        let groups: Vec<(&str, Vec<&'static barley_core::sheaf_refs::Book>)> = [
            ("Old Testament", books.iter().copied().filter(|b| index(b) < 39).collect()),
            ("New Testament", books.iter().copied().filter(|b| (39..66).contains(&index(b))).collect()),
            ("Other books", books.iter().copied().filter(|b| index(b) >= 66).collect()),
        ]
        .into_iter()
        .filter(|(_, b): &(&str, Vec<_>)| !b.is_empty())
        .collect();
        return rsx! {
            div { class: "shelf chooser", id: "chooser",
                if !recent.is_empty() {
                    h3 { "Recent" }
                    div { class: "group wrap",
                        for p in recent {
                            button { class: "recent", onclick: move |_| ui.chose(p), "{p.label()}" }
                        }
                    }
                }
                for (title, books) in groups {
                    h3 { "{title}" }
                    div { class: "grid books",
                        for b in books {
                            button {
                                id: "book-{b.osis}",
                                class: if b.osis == here.book.osis { "cell-btn on" } else { "cell-btn" },
                                onmounted: move |e: Event<MountedData>| if b.osis == here.book.osis { ui.chooser_on_cell(e.data()) },
                                title: "{b.name}",
                                onclick: move |_| {
                                    let chapters = ui.lib().chapters(b);
                                    let mut c = ui.choosing;
                                    if chapters.len() == 1 {
                                        if ui.settings.peek().choose_verse {
                                            let mut cc = ui.choosing_chapter;
                                            c.set(Some(b));
                                            cc.set(Some(chapters[0]));
                                        } else {
                                            ui.chose(Place { book: b, chapter: chapters[0], verse: None });
                                        }
                                    } else {
                                        c.set(Some(b));
                                    }
                                },
                                "{short_name(b)}"
                            }
                        }
                    }
                }
            }
        };
    };
    let chapters = lib.chapters(book);
    if let Some(chapter) = (ui.choosing_chapter)() {
        let verses = lib.verses(book, chapter);
        let one = chapters.len() == 1;
        let title = if one { book.name.to_string() } else { format!("{} {chapter}", book.name) };
        let on = move |v: u32| book.osis == here.book.osis && chapter == here.chapter && here.verse == Some(v);
        return rsx! {
            div { class: "shelf chooser", id: "chooser",
                div { class: "group",
                    button {
                        id: "choose-chapters",
                        onclick: move |_| {
                            let (mut c, mut cc) = (ui.choosing, ui.choosing_chapter);
                            cc.set(None);
                            if one {
                                c.set(None);
                            }
                        },
                        if one { "‹ Books" } else { "‹ Chapters" }
                    }
                    h3 { class: "chooser-book", "{title}" }
                    button { id: "whole-chapter", class: "link", onclick: move |_| ui.chose(Place { book, chapter, verse: None }), "Go to the chapter" }
                }
                div { class: "grid chapters",
                    for v in verses {
                        button {
                            id: "verse-{v}",
                            class: if on(v) { "cell-btn on" } else { "cell-btn" },
                            onmounted: move |e: Event<MountedData>| if on(v) { ui.chooser_on_cell(e.data()) },
                            onclick: move |_| ui.chose(Place { book, chapter, verse: Some(v) }),
                            "{v}"
                        }
                    }
                }
            }
        };
    }
    let read: HashSet<u32> = match &*ui.progress.read() {
        Ok(p) => chapters.iter().copied().filter(|&c| p.is_read(book, c)).collect(),
        Err(_) => HashSet::new(),
    };
    rsx! {
        div { class: "shelf chooser", id: "chooser",
            div { class: "group",
                button { id: "choose-books", onclick: move |_| { let mut c = ui.choosing; c.set(None); }, "‹ Books" }
                h3 { class: "chooser-book", "{book.name}" }
            }
            div { class: "grid chapters",
                for c in chapters {
                    button {
                        id: "chapter-{c}",
                        class: match (book.osis == here.book.osis && c == here.chapter, read.contains(&c)) {
                            (true, _) => "cell-btn on",
                            (false, true) => "cell-btn read",
                            _ => "cell-btn",
                        },
                        onmounted: move |e: Event<MountedData>| if book.osis == here.book.osis && c == here.chapter { ui.chooser_on_cell(e.data()) },
                        title: if read.contains(&c) { "Read" } else { "" },
                        onclick: move |_| {
                            if ui.settings.peek().choose_verse {
                                let mut cc = ui.choosing_chapter;
                                cc.set(Some(c));
                            } else {
                                ui.chose(Place { book, chapter: c, verse: None });
                            }
                        },
                        "{c}"
                    }
                }
            }
        }
    }
}

/// "Gen", "1 Sam", "Song": the OSIS id, spaced after a leading number.
fn short_name(b: &barley_core::sheaf_refs::Book) -> String {
    let id = b.osis;
    match id.chars().next() {
        Some(d) if d.is_ascii_digit() => format!("{d} {}", &id[1..]),
        _ => id.to_string(),
    }
}

/// A note's text: headings, bullets, bold and italic, and Bible references
/// that open their verse (without also opening the note around them).
fn note_text_view(ui: Ui, text: &str) -> Element {
    use barley_core::notetext::{LineKind, format};
    let lines = format(text);
    rsx! {
        for line in lines {
            div {
                class: match line.kind {
                    LineKind::Heading => "note-line note-heading",
                    LineKind::Bullet => "note-line note-bullet",
                    LineKind::Text => "note-line",
                },
                if line.kind == LineKind::Bullet {
                    span { class: "bullet", "• " }
                }
                for sp in line.spans {
                    if let Some(p) = sp.place {
                        span {
                            class: "note-ref-link",
                            onclick: move |e: Event<MouseData>| {
                                e.stop_propagation();
                                ui.go(p);
                            },
                            "{sp.text}"
                        }
                    } else {
                        span {
                            class: match (sp.bold, sp.italic) {
                                (true, true) => "b i",
                                (true, false) => "b",
                                (false, true) => "i",
                                _ => "",
                            },
                            "{sp.text}"
                        }
                    }
                }
            }
        }
    }
}

/// "1 bookmark", "3 bookmarks".
fn bookmarks(n: usize) -> String {
    if n == 1 { "1 bookmark".into() } else { format!("{n} bookmarks") }
}

/// A horizontal swipe of the reading pane: Some(true) for the next chapter
/// (finger moving left), Some(false) for the previous. It must be long and
/// clearly sideways, so scrolling never turns the page.
fn swipe(dx: f64, dy: f64) -> Option<bool> {
    (dx.abs() >= 80.0 && dx.abs() >= 2.5 * dy.abs()).then_some(dx < 0.0)
}

/// Settings › Crash log: what the last crashes were, to copy into a report.
fn crash_log_view(mut ui: Ui) -> Element {
    // read again when cleared or copied (the notice changes)
    let _ = ui.notice.read();
    let dir = ui.library_dir.read().clone();
    let text = crate::crashlog::read(&dir);
    let count = text.matches("\n== ").count() + usize::from(text.starts_with("== "));
    rsx! {
        h3 { "Crash log" }
        if text.is_empty() {
            p { class: "plan-meta", id: "crash-log-empty", "No crashes recorded. If Barley closes unexpectedly, what happened is kept here for the next start." }
        } else {
            p { class: "plan-meta", "Barley crashed {count} time(s) recently. Copy this and send it along with what you were doing." }
            div { class: "group wrap",
                button {
                    id: "crash-copy",
                    onclick: move |_| {
                        let text = crate::crashlog::read(&ui.library_dir.peek());
                        let said = match crate::share::copy(text) {
                            Ok(()) => "Crash log copied.".to_string(),
                            Err(e) => format!("Could not copy: {e}"),
                        };
                        ui.notice.set(Some(said));
                    },
                    "Copy"
                }
                button {
                    id: "crash-clear",
                    onclick: move |_| {
                        let said = match crate::crashlog::clear(&ui.library_dir.peek()) {
                            Ok(()) => "Crash log cleared.".to_string(),
                            Err(e) => format!("Could not clear the crash log: {e}"),
                        };
                        ui.notice.set(Some(said));
                    },
                    "Clear"
                }
            }
            div { class: "crash-log", id: "crash-log", "{text}" }
        }
    }
}

/// A commentary tab: its entries on the chapter being read, in order.
/// Panes can be popped out into windows of their own: on computers (an
/// Android app has one window).
const CAN_POP_OUT: bool = !cfg!(target_os = "android");

/// A work pane in a window of its own (D35): the same pane, with the main
/// window's state (signals live on the one thread, so this window's
/// components follow its changes). The pane is found by its key, as panes
/// before it may close. Closing the window brings the pane back; the pane
/// closed or docked, the window closes.
#[component]
fn PoppedPane(ui: Ui, pane: u64) -> Element {
    use_hook(|| eprintln!("barley: pane {pane} in a window of its own"));
    use_drop(move || {
        eprintln!("barley: pane {pane}'s window closed");
        let mut work = ui.work;
        if let Ok(mut w) = work.try_write()
            && let Some(p) = w.iter_mut().find(|p| p.key == pane)
        {
            p.popped = false;
        }
    });
    let k = ui.work.read().iter().position(|p| p.key == pane && p.popped);
    // (no window in tests)
    let window = use_hook(try_consume_context::<std::sync::Arc<dyn dioxus_native::winit::window::Window>>);
    let id = window.map(|w| w.id());
    use_effect(move || {
        if !ui.work.read().iter().any(|p| p.key == pane && p.popped)
            && let Some(id) = id
        {
            dioxus_native::close_window(id);
        }
    });
    let st = (ui.settings)();
    let dark = match st.theme {
        Theme::Light => false,
        Theme::Dark => true,
        Theme::System => (ui.system_dark)(),
    };
    let css = crate::style::page_css(&st, dark);
    rsx! {
        style { {css} }
        div { class: "app popped",
            div { class: "body",
                if let Some(k) = k {
                    WorkPane { ui, k }
                }
            }
            if let Some(kind) = ui.adding.read().filter(|_| k.is_some() && *ui.add_to.read() == k) {
                div { class: "shade", onclick: move |_| { ui.close_overlays(); } }
                {add_view(ui, kind)}
            }
            {pictures::viewer(ui, k)}
        }
    }
}

/// A work pane (D35): its tabs (tap to show one, hold for its menu, ×
/// sends them all back to the main row) and the one shown. A Bible follows
/// the main reading, verse by verse; a book, commentary, dictionary or note
/// has the pane's own state (`pui`), so it reads on by itself.
#[component]
fn WorkPane(ui: Ui, k: usize) -> Element {
    let pui = use_hook(|| Ui {
        pane_at: CopyValue::new(Some(k)),
        book_view: Signal::new(None),
        active_tab: Signal::new(None),
        book_toc: Signal::new(false),
        open_note: Signal::new(None),
        book_find: Signal::new(None),
        book_cite: Signal::new(None),
        book_search: Signal::new(None),
        book_query: Signal::new(String::new()),
        book_marks: CopyValue::new(BookMarks::default()),
        dict_query: Signal::new(String::new()),
        dict_box: CopyValue::new(None),
        side_pane: CopyValue::new(None),
        side_gen: CopyValue::new(0),
        ..ui
    });
    // panes before this one may have closed: it is pane k now
    if *pui.pane_at.peek() != Some(k) {
        let mut at = pui.pane_at;
        at.set(Some(k));
    }
    {
        let mut reg = ui.reg;
        let mut r = reg.write();
        if r.panes.len() <= k {
            r.panes.resize(k + 1, None);
        }
        r.panes[k] = Some(pui);
    }
    let lib = ui.lib();
    let Some(state) = ui.work.read().get(k).cloned() else { return rsx! {} };
    let shown = state.shown.clone().filter(|s| state.tabs.contains(s)).or_else(|| state.tabs.first().cloned()).unwrap_or_default();
    let kind = kind_of(&lib, &shown);
    // what the pane shows is the tab chosen in it
    match kind {
        Some(Kind::Bible(_)) | None => {
            if pui.book_view.peek().is_some() {
                let mut bv = pui.book_view;
                bv.set(None);
            }
        }
        Some(_) => {
            if pui.book_view.peek().as_deref() != Some(shown.as_str()) {
                pui.show_book(&shown);
            }
        }
    }
    let notes = ui.notes.read();
    let tabs: Vec<(String, Kind, String, String)> = state
        .tabs
        .iter()
        .filter_map(|id| match kind_of(&lib, id)? {
            Kind::Note => {
                let t = notes.as_ref().ok()?.get(id.strip_prefix(NOTE_TAB)?)?.display_title();
                Some((id.clone(), Kind::Note, short_title(&t, 16), t))
            }
            Kind::Ask => Some((id.clone(), Kind::Ask, "Ask".into(), ASK_TITLE.into())),
            k => book_entry(&lib, k).map(|e| (id.clone(), k, e.abbrev.clone(), e.title.clone())),
        })
        .collect();
    let note_head = match kind {
        Some(Kind::Note) => notes.as_ref().ok().and_then(|n| {
            let note = n.get(shown.strip_prefix(NOTE_TAB)?)?;
            let nb = n.notebook_of(note).to_string();
            Some((note.display_title(), n.notebook(&nb).map(|b| b.name.clone()).unwrap_or_default(), nb))
        }),
        _ => None,
    };
    drop(notes);
    let dict_word = match kind {
        Some(Kind::Dictionary(di)) => Some(pui.dict_current(di).map(|h| h.headword).unwrap_or_default()),
        _ => None,
    };
    let section = match kind {
        Some(Kind::Book(bi)) => Some(pui.book_current(bi).map(|s| s.title).unwrap_or_default()),
        _ => None,
    };
    let toc_open = (pui.book_toc)();
    let menu = ui.tab_menu.read().clone().filter(|id| state.tabs.contains(id));
    let raised = menu.is_some();
    let tab_count = state.tabs.len();
    let size = match *ui.work_drag.read() {
        Some((j, size)) if j == k => size,
        _ => state.size,
    };
    let style = if size > 0 { format!("flex: 0 0 {size}%; box-sizing: border-box;") } else { String::new() };
    let place = (ui.place)();
    let visible = (ui.visible)();
    let win = ui.window.read().clone();
    // a Bible with a place of its own: its reader, chapters and place
    let reader = ui.readers.peek().get(k).copied().filter(|_| state.place.is_some());
    let own_win = reader.map(|r| r.window.read().clone()).unwrap_or_default();
    let own_place = reader.map(|r| (r.place)());
    let own_nav = match (reader, own_place, kind) {
        (Some(r), Some(p), Some(Kind::Bible(_))) => Some((r, p)),
        _ => None,
    };
    // its place and buttons: in a header of its own over its tabs (level
    // with the reading's header when beside it)
    let nav = match own_nav {
        Some((r, p)) => rsx! {
            div { class: "hcenter work-nav",
                button { class: "hnav", id: "work-prev-{k}", title: "Previous chapter", onclick: move |_| r.step(false), "‹" }
                button { class: "htitle", id: "work-ref-{k}", title: "Choose a place for this pane", onclick: move |_| ui.choose_in_pane(k),
                    span { class: "hreference", "{p.book.name} {p.chapter}" }
                }
                button { class: "hnav", id: "work-next-{k}", title: "Next chapter", onclick: move |_| r.step(true), "›" }
            }
        },
        // a Bible following the reading: where it is, quietly
        None if matches!(kind, Some(Kind::Bible(_))) => rsx! {
            div { class: "hcenter work-nav",
                span { class: "htitle follows", id: "work-follows-{k}", title: "Follows the main reading (hold its tab to scroll it on its own)",
                    span { class: "hreference", "{place.label()}" }
                }
            }
        },
        // a book, dictionary, commentary or note: its title and ‹ ›
        None => match kind {
            Some(bk) if !matches!(bk, Kind::Bible(_)) => rsx! {
                div { class: "hcenter work-nav", {side_nav(pui, bk, dict_word.clone(), section.clone(), note_head.clone(), toc_open, 22)} }
            },
            _ => rsx! {},
        },
    };
    let buttons = rsx! {
                if CAN_POP_OUT {
                    if state.popped {
                        button {
                            class: "close work-close",
                            id: "work-dock-{k}",
                            title: "Back into the main window",
                            onclick: move |_| ui.dock_pane(k),
                            "⇲"
                        }
                    } else {
                        button {
                            class: "close work-close",
                            id: "work-pop-{k}",
                            title: "Open this pane in a window of its own (to move it to another screen)",
                            onclick: move |_| ui.pop_out(k),
                            "⧉"
                        }
                    }
                }
                button {
                    class: if CAN_POP_OUT { "close" } else { "close work-close" },
                    id: "work-close-{k}",
                    title: "Close this pane (its tabs go back to the main row)",
                    onclick: move |_| ui.close_pane(k),
                    "×"
                }
    };
    rsx! {
        div { class: "work", id: "work-{k}", style,
            onmounted: move |e: Event<MountedData>| {
                let mut els = ui.work_el;
                let mut w = els.write();
                if w.len() <= k {
                    w.resize(k + 1, None);
                }
                w[k] = Some(e.data());
            },
            div { class: "col-head work-head",
                div { class: "head-side" }
                {nav}
                div { class: "head-side right", {buttons} }
            }
            div { class: if raised { "tabrow work-tabs raised" } else { "tabrow work-tabs" },
                for (id, tk, abbrev, title) in tabs {
                    button {
                        class: match (id == shown, tk) {
                            (true, Kind::Bible(_)) => "tab on active",
                            (true, _) => "tab on active book",
                            (false, Kind::Bible(_)) => "tab",
                            (false, _) => "tab book",
                        },
                        id: match tk { Kind::Note => format!("wtab-note-{}", id.trim_start_matches(NOTE_TAB)), _ => format!("wtab-{abbrev}") },
                        title: "{title}",
                        onclick: { let id = id.clone(); move |_| ui.tap_pane_tab(k, &id) },
                        onpointerdown: {
                            let id = id.clone();
                            move |e: Event<PointerData>| {
                                if e.trigger_button() == Some(dioxus_native::prelude::dioxus_html::input_data::MouseButton::Secondary) {
                                    let mut fired = ui.long_fired;
                                    fired.set(true);
                                    ui.open_tab_menu(&id);
                                } else {
                                    ui.tab_press(&id);
                                }
                            }
                        },
                        onpointerup: move |_| ui.tab_release(),
                        onpointerleave: move |_| ui.tab_release(),
                        "{abbrev}"
                    }
                }
                if tab_count < barley_core::reading::MAX_TABS {
                    button {
                        class: "tab plus",
                        id: "work-add-{k}",
                        title: "Open a book in this pane",
                        onclick: move |_| {
                            ui.close_overlays();
                            let (mut to, mut adding) = (ui.add_to, ui.adding);
                            to.set(Some(k));
                            adding.set(Some("all"));
                        },
                        "+"
                    }
                }
                if let Some(id) = menu {
                    {tab_menu_view(ui, &id)}
                }
            }
            match (kind, reader) {
                (Some(Kind::Bible(c)), Some(r)) => rsx! {
                    div { class: "side-scroll work-scroll own", id: "work-scroll-{k}",
                        onmounted: move |e: Event<MountedData>| {
                            // (its top mark, drawn with it, returns it to its verse)
                            r.pane_mut(Slot::Main, |p| {
                                p.pane = Some(e.data());
                                p.measured = None;
                            });
                        },
                        onscroll: move |e: Event<ScrollData>| r.reader_scrolled(Slot::Main, e.scroll_top(), e.client_height() as f64),
                        {window_view(r, &own_win, &visible, false, Some(c), Slot::Main)}
                    }
                },
                (Some(Kind::Bible(c)), None) => rsx! {
                    div { class: "side-scroll work-scroll", id: "work-scroll-{k}",
                        onmounted: move |e: Event<MountedData>| {
                            ui.pane_mut(Slot::Work(k), |p| {
                                p.pane = Some(e.data());
                                p.measured = None;
                            });
                            // it opens at the verse the reader is on
                            ui.keep_place();
                        },
                        onpointerdown: move |_| ui.pane_mut(Slot::Work(k), |p| p.synced_at = None),
                        onwheel: move |_| ui.pane_mut(Slot::Work(k), |p| p.synced_at = None),
                        onscroll: move |e: Event<ScrollData>| ui.reader_scrolled(Slot::Work(k), e.scroll_top(), e.client_height() as f64),
                        {window_view(ui, &win, &visible, false, Some(c), Slot::Work(k))}
                    }
                },
                (Some(bk), _) => rsx! {
                    div { class: "side-scroll", id: "work-scroll-{k}",
                        onmounted: move |e: Event<MountedData>| {
                            let mut sp = pui.side_pane;
                            sp.set(Some(e.data()));
                        },
                        {book_kind_view(pui, bk, shown.clone(), place)}
                    }
                },
                (None, _) => rsx! {},
            }
        }
    }
}

#[component]
fn CommentaryTab(ui: Ui, ci: usize, book: &'static str, chapter: u32) -> Element {
    let lib = ui.lib();
    let Some(e) = lib.commentaries.get(ci) else { return rsx! {} };
    let Some(b) = barley_core::sheaf_refs::book(book) else { return rsx! {} };
    let here = Place { book: b, chapter, verse: None }.label();
    let sections: Vec<(String, Result<Vec<barley_core::Run>, String>)> = match lib.commentary_chapter(ci, b, chapter) {
        Ok(hits) => hits.iter().map(|h| (h.label.clone(), lib.commentary_text(h).map_err(|e| e.to_string()))).collect(),
        Err(err) => return rsx! { div { class: "message", "{e.title} could not be read: {err}" } },
    };
    rsx! {
        div { class: "booktab", id: "comm-tab",
            div { class: "chapter-title", "{e.abbrev} · {here}" }
            if sections.is_empty() {
                p { class: "muted", id: "comm-none", "{e.title} has nothing on {here}." }
            }
            for (label, text) in sections {
                div { class: "book-sec",
                    div { class: "book-head", "{label}" }
                    match text {
                        Err(err) => rsx! { div { class: "message", "{err}" } },
                        Ok(runs) => rsx! {
                            for (pic, (indent, line)) in pictures::with_pictures(lines(&runs)) {
                                if let Some(id) = pic {
                                    {pictures::figure(ui, e, &id)}
                                }
                                if line[0].table.is_some() {
                                    {tables::view(line, 0, &|_, r| run_view(ui, r))}
                                } else {
                                div { class: pictures::class(line, if line[0].block.as_deref() == Some("heading") { "comm-line head" } else if indent { "lex-line indent" } else { "comm-line" }),
                                    for r in line.iter() {
                                        {run_view(ui, r)}
                                    }
                                }
                                }
                            }
                        },
                    }
                }
            }
            if let Some(a) = &e.attribution {
                div { class: "lex-attr", "{a}" }
            }
        }
    }
}

/// A dictionary tab: an entry, a word box to find others, ‹ › in the header
/// to step through them.
fn dictionary_tab_view(ui: Ui, di: usize) -> Element {
    let lib = ui.lib();
    let Some(e) = lib.dictionaries.get(di) else { return rsx! {} };
    let q = ui.dict_query.read().clone();
    let found = if q.trim().is_empty() { vec![] } else { lib.dictionary_find(di, &q, 40).unwrap_or_default() };
    let current = ui.dict_current(di);
    let text = current.as_ref().map(|h| lib.dictionary_text(h).map_err(|e| e.to_string()));
    let first = found.first().cloned();
    rsx! {
        div { class: "booktab", id: "dict-tab",
            div { class: "field-hint", "Find a word in {e.title}" }
            div { class: "searchbar",
                input {
                    id: "dict-word",
                    class: "searchfield",
                    placeholder: "Find a word in {e.title}",
                    value: "{q}",
                    onmounted: move |m: Event<MountedData>| {
                        let mut b = ui.dict_box;
                        b.set(Some(m.data()));
                    },
                    oninput: move |ev| {
                        let mut d = ui.dict_query;
                        d.set(ev.value().replace(['\n', '\r'], ""));
                    },
                    onkeydown: {
                        let first = first.clone();
                        move |ev: Event<KeyboardData>| {
                            if is_enter(&ev.key()) && let Some(h) = first.clone() {
                                ui.dict_set(di, h);
                            }
                        }
                    },
                }
            }
            if !q.trim().is_empty() {
                if found.is_empty() {
                    p { class: "muted", id: "dict-none", "No entry in {e.title} starts with “{q.trim()}”." }
                }
                for (k, h) in found.into_iter().enumerate() {
                    button { class: "res-item", id: "dict-hit-{k}", onclick: { let h = h.clone(); move |_| ui.dict_set(di, h.clone()) }, "{h.headword}" }
                }
            } else if let (Some(h), Some(text)) = (current, text) {
                div { class: "book-head dict-head", id: "dict-headword", "{h.headword}" }
                match text {
                    Err(err) => rsx! { div { class: "message", "{err}" } },
                    Ok(runs) => rsx! {
                        div { class: "lex-def", id: "dict-text",
                            for (pic, (indent, line)) in pictures::with_pictures(lines(&runs)) {
                                if let Some(id) = pic {
                                    {pictures::figure(ui, e, &id)}
                                }
                                if line[0].table.is_some() {
                                    {tables::view(line, 0, &|_, r| dict_run_view(ui, di, r))}
                                } else {
                                div { class: pictures::class(line, if line[0].block.as_deref() == Some("heading") { "comm-line head" } else if indent { "lex-line indent" } else { "comm-line" }),
                                    for r in line.iter() {
                                        {dict_run_view(ui, di, r)}
                                    }
                                }
                                }
                            }
                        }
                    },
                }
                if let Some(a) = &e.attribution {
                    div { class: "lex-attr", "{a}" }
                }
            } else {
                p { class: "muted", "{e.title} has no entries." }
            }
        }
    }
}

/// A run of a dictionary's entry: a link to another entry of it is
/// followed here.
fn dict_run_view(ui: Ui, di: usize, r: &barley_core::Run) -> Element {
    let Some(key) = r.entry.clone() else { return run_view(ui, r) };
    rsx! {
        span {
            class: "lex-run xref",
            onclick: move |_| {
                if let Some(h) = ui.lib().follow(di, &key).ok().and_then(|v| v.into_iter().next()) {
                    ui.dict_set(di, h);
                }
            },
            "{r.text}"
        }
        "{r.after}"
    }
}

/// A book tab: a section's text (‹ › in the header step through them), or
/// the contents when the title is tapped. Notes are numbered marks that open
/// under their paragraph; the Bible references in them can be tapped.
fn book_tab_view(ui: Ui, bi: usize) -> Element {
    let lib = ui.lib();
    let Some(e) = lib.books.get(bi) else { return rsx! {} };
    let current = ui.book_current(bi);
    if (ui.book_toc)() || current.is_none() {
        let contents = lib.book_contents(bi).unwrap_or_default();
        let here = current.as_ref().map(|c| c.key.clone());
        let author = e.res.meta("book.author").ok().flatten();
        let cover = e.res.meta(barley_core::media::COVER_META).ok().flatten();
        let typed = ui.book_query.read().clone();
        let found = ui.book_search.read().clone().filter(|b| b.book == bi);
        let title = e.title.clone();
        return rsx! {
            div { class: "booktab", id: "book-toc",
                if let Some(id) = cover {
                    div { class: "toc-cover", {pictures::figure(ui, e, &id)} }
                }
                div { class: "toc-title", "{e.title}" }
                if let Some(a) = author {
                    div { class: "toc-author", "{a}" }
                }
                div { class: "searchbar",
                    input {
                        id: "book-search",
                        class: "searchfield",
                        placeholder: "Search in this book",
                        value: "{typed}",
                        oninput: move |ev| {
                            let mut q = ui.book_query;
                            q.set(ev.value().replace(['\n', '\r'], ""));
                        },
                        onkeydown: move |ev: Event<KeyboardData>| {
                            if is_enter(&ev.key()) {
                                ui.search_book(bi);
                            }
                        },
                    }
                    button { id: "book-search-go", onclick: move |_| ui.search_book(bi), "Search" }
                }
                if let Some(b) = found {
                    {book_found_view(ui, bi, &title, b)}
                } else {
                    for (k, s) in contents.into_iter().enumerate() {
                    button {
                        class: if here.as_deref() == Some(s.key.as_str()) { "toc-item on" } else { "toc-item" },
                        id: "toc-{k}",
                        style: "padding-left: {12 + 18 * s.depth}px",
                        onclick: { let key = s.key.clone(); move |_| ui.book_set(bi, &key) },
                        "{s.title}"
                    }
                    }
                }
            }
        };
    }
    let s = current.expect("checked");
    let runs = match lib.book_text(&s) {
        Ok(r) => r,
        Err(err) => return rsx! { div { class: "message", "{e.title} could not be read: {err}" } },
    };
    let next = lib.book_step(&s, 1).ok().flatten();
    let open = (ui.open_note)();
    // words found by search, marked in this section; the paragraph shown stands out
    let find = ui.book_find.read().clone().filter(|f| f.book == bi && f.key == s.key);
    let terms = find.as_ref().map(|f| f.query.terms()).unwrap_or_default();
    let cite = ui.book_cite.read().clone().filter(|c| c.0 == bi && c.1 == s.key).map(|c| c.2);
    let here = find.as_ref().and_then(|f| f.lines.get(f.at).copied()).or(cite);
    // numbered notes, counted through the section
    let mut count = 0usize;
    let mut numbers: Vec<Vec<usize>> = Vec::with_capacity(runs.len());
    for r in &runs {
        numbers.push(r.footnotes.iter().map(|_| { count += 1; count }).collect());
    }
    rsx! {
        div { class: "booktab", id: "book-text",
            div {
                class: "bk-top",
                onmounted: move |e: Event<MountedData>| {
                    let mut m = ui.book_marks;
                    m.write().0 = Some(e.data());
                },
            }
            for (at, end) in line_spans(&runs) {
                {
                    let line = &runs[at..end];
                    let first = &line[0];
                    let class = match (first.block.as_deref(), first.break_before.as_deref()) {
                        (Some("heading"), _) => "bk-head",
                        (Some("verse"), Some("line")) => "bk-verse cont",
                        // a line the poem sets in; after a heading it opens a stanza
                        (Some("verse"), Some("indent")) if at > 0 && runs[at - 1].block.as_deref() == Some("verse") => "bk-verse cont ind",
                        (Some("verse"), Some("indent")) => "bk-verse ind",
                        (Some("verse"), _) => "bk-verse",
                        (Some("quote"), _) => "bk-quote",
                        // a catechism's questions, answers and Scripture proofs (SPEC §14.1)
                        (Some("question"), Some("line")) => "bk-q cont",
                        (Some("question"), _) => "bk-q",
                        (Some("answer"), Some("line")) => "bk-a cont",
                        (Some("answer"), _) => "bk-a",
                        (Some("proof"), _) => "bk-proof",
                        (_, Some("line")) => "bk-par cont",
                        (_, Some("indent")) => "bk-par cont ind",
                        _ => "bk-par",
                    };
                    // the note opened in this line, shown under it
                    let note = open
                        .filter(|(ri, _)| (at..at + line.len()).contains(ri))
                        .and_then(|(ri, ni)| runs[ri].footnotes.get(ni).map(|t| (numbers[ri][ni], lib.note_parts(t, runs[ri].note_marks(ni)))));
                    let pic = pictures::begun((at > 0).then(|| &runs[at - 1..at]), line);
                    let class = pictures::class(line, class);
                    let class = if here == Some(at) {
                        // a cited paragraph has no words found to mark, so it stands out itself
                        if find.is_none() { format!("{class} found-here cited-here") } else { format!("{class} found-here") }
                    } else {
                        class
                    };
                    rsx! {
                        if let Some(id) = pic {
                            {pictures::figure(ui, e, &id)}
                        }
                        div {
                            class: "{class}",
                            id: "line-{at}",
                            onmounted: move |e: Event<MountedData>| {
                                let mut m = ui.book_marks;
                                m.write().1.insert(at, e.data());
                            },
                            if line[0].table.is_some() {
                                {tables::view(line, at, &|k, r| book_run_view(ui, bi, r, k, &numbers[k], open, &terms))}
                            } else {
                                for (j, r) in line.iter().enumerate() {
                                    {book_run_view(ui, bi, r, at + j, &numbers[at + j], open, &terms)}
                                }
                            }
                        }
                        if let Some((n, parts)) = note {
                            div { class: "bk-note", id: "note-open",
                                span { class: "bk-note-n", "{n}. " }
                                {note_view(ui, parts)}
                            }
                        }
                    }
                }
            }
            if let Some(n) = next {
                button { class: "bk-next", id: "book-next", onclick: { let key = n.key.clone(); move |_| ui.book_set(bi, &key) }, "Next: {n.title} ›" }
            }
            if let Some(a) = &e.attribution {
                div { class: "lex-attr", "{a}" }
            }
        }
    }
}

/// A commentary, dictionary, book or note: its view, alone or beside the Bibles.
fn book_kind_view(ui: Ui, k: Kind, tab: String, place: Place) -> Element {
    match k {
        Kind::Commentary(ci) => rsx! { CommentaryTab { ui, ci, book: place.book.osis, chapter: place.chapter } },
        Kind::Dictionary(di) => dictionary_tab_view(ui, di),
        Kind::Book(bi) => book_tab_view(ui, bi),
        Kind::Note => note_tab_view(ui, &tab),
        Kind::Ask => rsx! { AskTab { ui, place } },
        Kind::Bible(_) => rsx! {},
    }
}

/// The head of the pane beside the Bibles: what the header does for a book
/// shown alone (‹ › through sections or entries, the title for the contents
/// or the notebook), and × to close the pane.
fn side_head_view(ui: Ui, k: Kind, dict_word: Option<String>, section: Option<String>, note: Option<(String, String, String)>, toc_open: bool, closes: bool) -> Element {
    rsx! {
        div { class: "side-head", id: "side-head",
            {side_nav(ui, k, dict_word, section, note, toc_open, 30)}
            if closes {
                button {
                    class: "close side-close",
                    id: "side-close",
                    title: "Close this pane (the tab stays)",
                    onclick: move |_| {
                        let (mut bv, mut at) = (ui.book_view, ui.active_tab);
                        bv.set(None);
                        at.set(None);
                    },
                    "×"
                }
            }
        }
    }
}

/// A book's, dictionary's, commentary's or note's title, with ‹ › for the
/// next section or entry: tapping it opens the contents, the word search or
/// the notebook. (Which resource it is, the tabs show.)
fn side_nav(ui: Ui, k: Kind, dict_word: Option<String>, section: Option<String>, note: Option<(String, String, String)>, toc_open: bool, max: usize) -> Element {
    let lib = ui.lib();
    let (title, hint) = match k {
        Kind::Dictionary(_) => (dict_word.unwrap_or_default(), "Find a word in this dictionary"),
        Kind::Book(_) => (section.unwrap_or_default(), "Contents"),
        Kind::Note => (note.as_ref().map(|n| n.0.clone()).unwrap_or_default(), "Open its notebook"),
        Kind::Ask => (ASK_TITLE.to_string(), ""),
        _ => (book_entry(&lib, k).map(|e| e.title.clone()).unwrap_or_default(), ""),
    };
    let steps = matches!(k, Kind::Dictionary(_) | Kind::Book(_));
    rsx! {
        if steps {
            button {
                class: "hnav",
                id: "side-prev",
                onclick: move |_| match k {
                    Kind::Dictionary(di) => ui.dict_step(di, -1),
                    Kind::Book(bi) => ui.book_step(bi, -1),
                    _ => {}
                },
                "‹"
            }
        }
        button {
            class: if toc_open && matches!(k, Kind::Book(_)) { "htitle on" } else { "htitle" },
            id: "side-title",
            title: "{hint}",
            onclick: move |_| match k {
                Kind::Dictionary(_) => ui.dict_focus(),
                Kind::Book(_) => {
                    let mut t = ui.book_toc;
                    t.set(!toc_open);
                    ui.scroll_book_top();
                }
                Kind::Note => {
                    if let Some(n) = &note {
                        ui.open_notebooks(Some(n.2.clone()));
                    }
                }
                _ => {}
            },
            span { class: "hreference", id: "side-title-text", "{short_title(&title, max)}" }
        }
        if steps {
            button {
                class: "hnav",
                id: "side-next",
                onclick: move |_| match k {
                    Kind::Dictionary(di) => ui.dict_step(di, 1),
                    Kind::Book(bi) => ui.book_step(bi, 1),
                    _ => {}
                },
                "›"
            }
        }
    }
}

/// Words found in a book: where we are among the paragraphs holding them,
/// ‹ › to step through them (on into the next section that has them), and
/// back to the results.
fn find_bar_view(ui: Ui, f: BookFind) -> Element {
    let n = f.lines.len();
    let i = f.keys.iter().position(|k| *k == f.key);
    let first = f.at == 0 && i.is_none_or(|i| i == 0);
    let last = f.at + 1 >= n && i.is_none_or(|i| i + 1 >= f.keys.len());
    let label = f.query.label();
    let place = if n == 0 { "not in the text here".to_string() } else { format!("{} of {n} here", f.at + 1) };
    let from = f.from_search.clone();
    rsx! {
        div { class: "pickbar", id: "find-bar",
            span { class: "pick-label", id: "find-label", "“{label}” {place}" }
            button { id: "find-prev", disabled: first, onclick: move |_| ui.find_step(-1), "‹" }
            button { id: "find-next", disabled: last, onclick: move |_| ui.find_step(1), "›" }
            button {
                id: "find-results",
                onclick: move |_| match &from {
                    Some(t) => ui.search(t),
                    None => {
                        let mut toc = ui.book_toc;
                        toc.set(true);
                    }
                },
                "Results"
            }
            button { id: "find-close", onclick: move |_| { let mut f = ui.book_find; f.set(None); }, "×" }
        }
    }
}

/// The sections of a book holding the words searched for, with the words
/// around them; tapping one opens it there.
fn book_found_view(ui: Ui, bi: usize, title: &str, b: BookSearch) -> Element {
    let label = b.query.label();
    let Some(g) = b.group.clone() else {
        return rsx! {
            p { class: "muted", id: "book-found-none", "No section of {title} has “{label}”." }
            button { class: "link", id: "book-search-clear", onclick: move |_| { let mut s = ui.book_search; s.set(None); }, "Show the contents" }
        };
    };
    let n = g.keys.len();
    rsx! {
        div { class: "field-hint", id: "book-found", if n == 1 { "1 section has “{label}”" } else { "{n} sections have “{label}”" } }
        for (k, h) in b.hits.iter().cloned().enumerate() {
            div { class: "hit",
                button {
                    class: "link",
                    id: "book-hit-{k}",
                    onclick: {
                        let (q, keys) = (b.query.clone(), g.keys.clone());
                        let key = match &h.entry { TextEntry::Book(x) => x.section.key.clone(), _ => String::new() };
                        move |_| ui.open_found(bi, &key, q.clone(), keys.clone(), None)
                    },
                    {entry_head(&h.entry).1}
                }
                div { class: "hit-text",
                    for (t, m) in h.snippet.iter() {
                        if *m { b { "{t}" } } else { "{t}" }
                    }
                }
            }
        }
        if b.hits.len() < n {
            button { class: "link", id: "book-found-more", onclick: move |_| ui.more_book_hits(), "Show more ({n - b.hits.len()})" }
        }
        button { class: "link", id: "book-search-clear", onclick: move |_| { let mut s = ui.book_search; s.set(None); }, "Show the contents" }
    }
}

/// A run of book text: a link to the Bible or to another section, and its
/// note marks.
fn book_run_view(ui: Ui, bi: usize, r: &barley_core::Run, at: usize, numbers: &[usize], open: Option<(usize, usize)>, terms: &[SearchTerm]) -> Element {
    let mut class = String::from("lex-run");
    if r.bold {
        class.push_str(" b");
    }
    if r.italic {
        class.push_str(" i");
    }
    if r.small_caps {
        class.push_str(" sc");
    }
    mark_classes(&mut class, r.marks.iter().map(String::as_str));
    let text = if barley_core::bidi::is_rtl(&r.text) { isolate(&r.text) } else if r.small_caps { r.text.to_uppercase() } else { r.text.clone() };
    // superscript numbers: drawn by the font, so no inline spacing is needed
    let marks: Vec<(usize, String, bool)> = numbers.iter().enumerate().map(|(ni, n)| (ni, superscript(*n), open == Some((at, ni)))).collect();
    // words found by search are marked
    let pieces = if terms.is_empty() { vec![(text, false)] } else { barley_core::mark_words(&text, terms) };
    let inner = rsx! {
        for (t, m) in pieces {
            if m { span { class: "found", "{t}" } } else { "{t}" }
        }
    };
    let body = match (r.place, r.entry.clone()) {
        (Some(p), _) => rsx! { span { class: "{class} xref", onclick: move |_| ui.go_to_bible(p), {inner} } },
        (None, Some(key)) => rsx! { span { class: "{class} xref", onclick: move |_| ui.book_set(bi, &key), {inner} } },
        _ => rsx! { span { class: "{class}", {inner} } },
    };
    rsx! {
        {tables::pages(ui, r)}
        {body}
        for (ni, n, on) in marks {
            span {
                class: if on { "bk-mark on" } else { "bk-mark" },
                id: "mark-{at}-{ni}",
                onclick: move |_| {
                    let mut o = ui.open_note;
                    o.set(if on { None } else { Some((at, ni)) });
                },
                "{n}"
            }
        }
        "{r.after}"
    }
}

/// A number in superscript digits (`12` → `¹²`).
/// A section title cut to fit the header: at a word, with an ellipsis.
fn short_title(t: &str, max: usize) -> String {
    if t.chars().count() <= max {
        return t.to_string();
    }
    let mut out = String::new();
    for w in t.split_whitespace() {
        if out.chars().count() + w.chars().count() + 1 > max {
            break;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(w);
    }
    if out.is_empty() {
        out = t.chars().take(max).collect();
    }
    let out = out.trim_end_matches([',', ';', ':', '.', '—', '-']);
    format!("{out}…")
}

fn superscript(n: usize) -> String {
    n.to_string().chars().map(|c| ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'][c.to_digit(10).unwrap_or(0) as usize]).collect()
}

/// ☰, drawn with boxes (inline SVG isn't drawn by this Blitz).
fn icon_menu() -> Element {
    rsx! {
        div { class: "ic-menu",
            div { class: "ic-bar" }
            div { class: "ic-bar" }
            div { class: "ic-bar" }
        }
    }
}

/// A magnifying glass, drawn with boxes.
fn icon_search() -> Element {
    rsx! {
        div { class: "ic-search",
            div { class: "ic-lens" }
            div { class: "ic-handle" }
        }
    }
}

/// What holding a tab (or right-clicking it) offers.
fn tab_menu_view(ui: Ui, id: &str) -> Element {
    let lib = ui.lib();
    let Some(kind) = kind_of(&lib, id) else { return rsx! {} };
    let heading = match book_entry(&lib, kind) {
        Some(e) => format!("{} · {}", e.abbrev, e.title),
        None if kind == Kind::Ask => ASK_TITLE.to_string(),
        None => ui.notes.read().as_ref().ok().and_then(|n| n.get(id.strip_prefix(NOTE_TAB)?).map(|x| x.display_title())).unwrap_or_default(),
    };
    // interlinear: the Hebrew or Greek as word cards, glossed from the
    // translations; any Bible can show it, if the original is installed
    let originals: Vec<&str> = (0..lib.entries.len()).map(|i| lang_class(&lib, i)).filter(|l| matches!(*l, "heb" | "grc")).collect();
    let is_bible = matches!(kind, Kind::Bible(_));
    let on = *ui.interlinear.read();
    let tabs = ui.tabs.read().clone();
    let at = tabs.iter().position(|t| t == id).unwrap_or(0);
    let (id1, id2, id3, id4) = (id.to_string(), id.to_string(), id.to_string(), id.to_string());
    let hint = match (originals.contains(&"heb"), originals.contains(&"grc")) {
        (true, true) => "Hebrew and Greek words, with English glosses",
        (true, false) => "Hebrew words, with English glosses (Old Testament)",
        (false, true) => "Greek words, with English glosses (New Testament)",
        (false, false) => "Needs the Hebrew (WLC) or Greek (NA28) text: get it in the Library",
    };
    let can = !originals.is_empty();
    // work panes (D35): where the tab can go
    let home = ui.tab_home(id);
    let panes = ui.work.read().len();
    let alone_in_pane = home.is_some_and(|k| ui.work.read().get(k).is_some_and(|p| p.tabs.len() == 1));
    let new_pane = panes < ui.max_panes() && !alone_in_pane;
    let others: Vec<usize> = (0..panes).filter(|j| Some(*j) != home).collect();
    let (id5, id6, id7, id8) = (id.to_string(), id.to_string(), id.to_string(), id.to_string());
    if let Some(k) = home {
        let own = ui.work.read().get(k).is_some_and(|p| p.place.is_some());
        return rsx! {
            div { class: "popover", id: "tab-menu",
                div { class: "pop-title", "{heading}" }
                if is_bible && own {
                    button { class: "pop-item", id: "tab-follow", onclick: move |_| ui.link_pane(k),
                        span { "Follow the reading" }
                        span { class: "pop-hint", "Keep this pane on the verse the main reading is on" }
                    }
                } else if is_bible {
                    button { class: "pop-item", id: "tab-own-place", onclick: move |_| ui.unlink_pane(k),
                        span { "Scroll on its own" }
                        span { class: "pop-hint", "Read another place here: this pane stops following the main reading" }
                    }
                }
                button { class: "pop-item", id: "tab-to-main", onclick: move |_| ui.move_to_main(&id5), "Move to the main tabs" }
                for j in others {
                    button { class: "pop-item", id: "tab-to-pane-{j}", onclick: { let id = id6.clone(); move |_| ui.move_to_pane(&id, Some(j)) }, "Move to pane {j + 1}" }
                }
                if new_pane {
                    button { class: "pop-item", id: "tab-new-pane", onclick: move |_| ui.move_to_pane(&id7, None), "Move to a new pane" }
                }
                button { class: "pop-item pop-close", id: "tab-close", onclick: move |_| ui.close_pane_tab(k, &id8), "Close tab" }
            }
        };
    }
    rsx! {
        div { class: "popover", id: "tab-menu",
            div { class: "pop-title", "{heading}" }
            if is_bible {
                button {
                    class: if can { "pop-item" } else { "pop-item off" },
                    id: "tab-interlinear",
                    onclick: move |_| {
                        let mut m = ui.tab_menu;
                        m.set(None);
                        if !can {
                            ui.open_library();
                            return;
                        }
                        let mut il = ui.interlinear;
                        il.set(!on);
                        // the tab it was chosen on is shown with it
                        if let Some(j) = ui.entry_index(&id1) {
                            if ui.book_alone() {
                                let mut bv = ui.book_view;
                                bv.set(None);
                            }
                            let mut v = ui.visible;
                            if let Some(x) = v.write().get_mut(j) {
                                *x = true;
                            }
                        }
                        ui.keep_place();
                    },
                    span { if on { "✓ Interlinear" } else { "Interlinear" } }
                    span { class: "pop-hint", "{hint}" }
                }
            }
            if let Kind::Bible(i) = kind {
                {matter::menu_items(ui, &lib, i)}
            }
            if at > 0 {
                button { class: "pop-item", id: "tab-left", onclick: move |_| ui.move_tab(&id2, -1), "Move left" }
            }
            if at + 1 < tabs.len() {
                button { class: "pop-item", id: "tab-right", onclick: move |_| ui.move_tab(&id3, 1), "Move right" }
            }
            for j in others {
                button { class: "pop-item", id: "tab-to-pane-{j}", onclick: { let id = id6.clone(); move |_| ui.move_to_pane(&id, Some(j)) }, "Move to pane {j + 1}" }
            }
            if new_pane {
                button { class: "pop-item", id: "tab-new-pane", onclick: move |_| ui.move_to_pane(&id7, None), "Move to a new pane" }
            }
            button { class: "pop-item pop-close", id: "tab-close", onclick: move |_| ui.close_tab(&id4), "Close tab" }
        }
    }
}

/// The ☰ menu: the other screens, and Listen.
fn menu_view(ui: Ui, view: View, can_listen: bool) -> Element {
    let item = |v: View| if view == v { "drawer-item on" } else { "drawer-item" };
    rsx! {
        div { class: "drawer", id: "menu",
            div { class: "drawer-head", "Barley" }
            button { class: item(View::Notes), id: "menu-notes", onclick: move |_| ui.menu_go(View::Notes), "Notes" }
            button { class: item(View::Labels), id: "menu-labels", onclick: move |_| ui.menu_go(View::Labels), "Labels" }
            button { class: item(View::Plans), id: "menu-plans", onclick: move |_| ui.menu_go(View::Plans), "Reading plans" }
            button { class: item(View::Workspaces), id: "menu-workspaces", onclick: move |_| ui.menu_go(View::Workspaces), "Workspaces" }
            if let Some(note) = {
                let now = layout_now(ui);
                (!now.workspace.is_empty()).then(|| if now.workspace_changed() { format!("{}, changed", now.workspace) } else { now.workspace.clone() })
            } {
                div { class: "drawer-note", id: "menu-workspace", "Open: {note}" }
            }
            if can_listen {
                button {
                    class: "drawer-item",
                    id: "menu-listen",
                    onclick: move |_| {
                        let mut m = ui.menu_open;
                        m.set(false);
                        let mut v = ui.view;
                        v.set(View::Reader);
                        ui.listen(None);
                    },
                    "Listen"
                }
            }
            button {
                class: "drawer-item",
                id: "menu-fullscreen",
                onclick: move |_| {
                    let mut m = ui.menu_open;
                    m.set(false);
                    let mut v = ui.view;
                    v.set(View::Reader);
                    let mut f = ui.fullscreen;
                    f.set(true);
                },
                "Fullscreen"
            }
            button { class: item(View::Library), id: "menu-library", onclick: move |_| ui.menu_go(View::Library), "Library" }
            div { class: "drawer-note", "Get and update Bibles, commentaries, dictionaries and books" }
            button { class: item(View::Sync), id: "menu-sync", onclick: move |_| ui.menu_go(View::Sync), "Sync between devices" }
            button { class: item(View::Settings), id: "menu-settings", onclick: move |_| ui.menu_go(View::Settings), "Settings" }
            if let Some(f) = updates::offered(ui) {
                div { class: "drawer-note", id: "menu-update", "Barley {f.release.release.version}{updates::beta_label(&f)} is available: see it there" }
            }
        }
    }
}

/// The books that can be opened as a tab, by kind (`kind`: "all" or one
/// of "bibles", "commentaries", "dictionaries", "books"), with a chip for each kind
/// once there is more than one, and a way to get more.
fn add_view(ui: Ui, kind: &'static str) -> Element {
    let lib = ui.lib();
    // for a work pane: what isn't in it (one open elsewhere moves there)
    let to = *ui.add_to.read();
    let tabs = match to {
        Some(k) => ui.work.read().get(k).map(|p| p.tabs.clone()).unwrap_or_default(),
        None => ui.tabs.read().clone(),
    };
    let open_elsewhere = |id: &str| to.is_some() && (ui.tabs.read().iter().any(|t| t == id) || ui.tab_home(id).is_some_and(|j| Some(j) != to));
    let closed = |list: &[barley_core::library::Entry]| -> Vec<(String, String, String)> {
        let mut v: Vec<(String, String, String)> =
            list.iter().filter(|e| !tabs.contains(&e.id)).map(|e| (e.id.clone(), e.abbrev.clone(), if open_elsewhere(&e.id) { format!("{} (open: moves here)", e.title) } else { e.title.clone() })).collect();
        v.sort_by(|a, b| a.2.cmp(&b.2));
        v
    };
    // (kind, chip, heading, books: id, abbreviation, title)
    type Group = (&'static str, &'static str, &'static str, Vec<(String, String, String)>);
    let groups: Vec<Group> = [
        ("bibles", "Bibles", "BIBLES", closed(&lib.entries)),
        ("commentaries", "Commentaries", "COMMENTARIES", closed(&lib.commentaries)),
        ("dictionaries", "Dictionaries", "DICTIONARIES", closed(&lib.dictionaries)),
        ("books", "Books", "BOOKS", closed(&lib.books)),
    ]
    .into_iter()
    .filter(|g| !g.3.is_empty())
    .collect();
    let kinds: Vec<(&'static str, &'static str)> = groups.iter().map(|g| (g.0, g.1)).collect();
    // a chip chosen that has nothing left shows everything
    let kind = if kinds.iter().any(|k| k.0 == kind) { kind } else { "all" };
    rsx! {
        div { class: "sheet", id: "add-list",
            div { class: "sheet-group", "NOTES" }
            button { class: "sheet-item", id: "add-new-note", onclick: move |_| { let (mut a, mut nt) = (ui.adding, ui.note_to); a.set(None); nt.set(to); let nb = ui.collect_notebook(); ui.new_own_note(&nb); },
                span { "New note  " }
                span { class: "pop-hint", "· in Quick notes" }
            }
            button { class: "sheet-item", id: "add-open-note", onclick: move |_| { let mut a = ui.adding; a.set(None); ui.open_notebooks(None); let mut nt = ui.note_to; nt.set(to); },
                span { "Open a note…  " }
                span { class: "pop-hint", "· your notebooks" }
            }
            if !tabs.iter().any(|t| t == ASK_TAB) {
                div { class: "sheet-group", "STUDY ASSISTANT" }
                button {
                    class: "sheet-item",
                    id: "add-ask",
                    onclick: move |_| match to {
                        Some(k) => {
                            let mut a = ui.adding;
                            a.set(None);
                            ui.move_to_pane(ASK_TAB, Some(k));
                        }
                        None => ui.open_tab(ASK_TAB),
                    },
                    span { "Ask  " }
                    span { class: "pop-hint", "· a question about the passage, answered from your library" }
                }
            }
            if kinds.len() > 1 {
                div { class: "chips",
                    button { class: if kind == "all" { "chip on" } else { "chip" }, id: "chip-all", onclick: move |_| { let mut a = ui.adding; a.set(Some("all")); }, "All" }
                    for (k, label) in kinds.iter().copied() {
                        button { class: if kind == k { "chip on" } else { "chip" }, id: "chip-{k}", onclick: move |_| { let mut a = ui.adding; a.set(Some(k)); }, "{label}" }
                    }
                }
            }
            for (k, _, head, books) in groups {
                if kind == "all" || kind == k {
                    div { class: "sheet-group", "{head}" }
                    for (id, abbrev, title) in books {
                        button {
                            class: "sheet-item",
                            id: "add-{abbrev}",
                            onclick: move |_| match to {
                                Some(k) => {
                                    let mut a = ui.adding;
                                    a.set(None);
                                    ui.move_to_pane(&id, Some(k));
                                }
                                None => ui.open_tab(&id),
                            },
                            span { "{abbrev}  " }
                            span { class: "pop-hint", "· {title}" }
                        }
                    }
                }
            }
            if kinds.is_empty() {
                div { class: "sheet-empty", "Every book you have is open." }
            }
            button {
                class: "sheet-more",
                id: "add-more",
                onclick: move |_| {
                    let mut a = ui.adding;
                    a.set(None);
                    ui.open_library();
                },
                "Get more books…"
            }
        }
    }
}

/// Search: words or Strong's numbers in every book, or a reference to go to.
fn search_view(ui: Ui) -> Element {
    let text = ui.search_text.read().clone();
    let lib = ui.lib();
    // a reference: where it goes, or why it can't (a book name alone is
    // offered, but Enter searches for it as a word)
    let parsed = parse_place(&text);
    // a confession's or catechism's part: WCF 1.6, HC 21
    let article = match lib.find_article(&text) {
        Ok(a) => a,
        Err(e) => ArticleLookup::Missing(format!("Could not look that up: {e}.")),
    };
    let place = parsed.as_ref().ok().copied().filter(|p| !lib.verses(p.book, p.chapter).is_empty());
    let note = match (&article, &parsed) {
        (ArticleLookup::Missing(m), _) => Some(m.clone()),
        (ArticleLookup::Found(_), _) => None,
        (_, Ok(p)) if place.is_none() => Some(format!("{} is not in any resource in your library.", p.label())),
        (_, Err(e)) if text.chars().any(|c| c.is_ascii_digit()) => Some(format!("Not a reference Barley knows: {e}.")),
        _ => None,
    };
    let found = match &article {
        ArticleLookup::Found(h) => Some(h.clone()),
        _ => None,
    };
    let searches = ui.searches.read().clone();
    let submit = move || {
        let t = ui.search_text.peek().trim().to_string();
        if t.is_empty() {
            return;
        }
        let lib = ui.lib();
        match lib.find_article(&t) {
            Ok(ArticleLookup::Found(h)) => {
                ui.go_to_article(&h);
                return;
            }
            // a book's part it doesn't have: the note above says so
            Ok(ArticleLookup::Missing(_)) => return,
            _ => {}
        }
        // a reference with a number goes there; a book name alone is searched
        // (its chapter is offered above)
        match parse_place(&t).ok().filter(|p| !lib.verses(p.book, p.chapter).is_empty()) {
            Some(p) if t.chars().any(|c| c.is_ascii_digit()) => {
                let mut s = ui.search_text;
                s.set(String::new());
                ui.go(p);
            }
            _ => ui.search(&t),
        }
    };
    rsx! {
        div { class: "searchpage", id: "search-page",
            div { class: "field-hint", "Words, Strong's numbers (H430, G26), or a reference to go to (John 3:16)" }
            div { class: "searchbar",
                input {
                    id: "search",
                    class: "searchfield",
                    placeholder: "Words, H430 / G26, or John 3:16",
                    value: "{text}",
                    onmounted: move |e: Event<MountedData>| {
                        let d = e.data();
                        spawn(async move {
                            let _ = d.set_focus(true).await;
                        });
                    },
                    oninput: move |e| {
                        let v = e.value();
                        let mut s = ui.search_text;
                        if v.contains(['\n', '\r']) {
                            s.set(v.replace(['\n', '\r'], ""));
                            submit();
                        } else {
                            s.set(v);
                        }
                    },
                    onkeydown: move |e| {
                        if is_enter(&e.key()) {
                            submit();
                        }
                    },
                }
            }
            if let Some(n) = note {
                div { class: "goto-note", id: "goto-note", "{n}" }
            }
            if let Some(h) = found {
                button {
                    class: "goto",
                    id: "goto-article",
                    onclick: move |_| {
                        ui.go_to_article(&h);
                    },
                    "Go to {h.label} ›"
                }
            }
            if let Some(p) = place {
                button {
                    class: "goto",
                    id: "goto-row",
                    onclick: move |_| {
                        let mut s = ui.search_text;
                        s.set(String::new());
                        ui.go(p);
                    },
                    "Go to {p.label()} ›"
                }
            }
            if !text.trim().is_empty() {
                button { class: "goto search-for", id: "search-btn", onclick: move |_| submit(), "Search for “{text.trim()}”" }
            }
            if !searches.is_empty() {
                div { class: "res-group", "RECENT SEARCHES" }
                for q in searches.iter().rev().cloned() {
                    button {
                        class: "res-item",
                        onclick: move |_| {
                            let mut s = ui.search_text;
                            s.set(q.clone());
                            ui.search(&q);
                        },
                        "{q}"
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod swipe_tests {
    #[test]
    fn only_long_sideways_swipes_turn_the_page() {
        assert_eq!(super::swipe(-120.0, 10.0), Some(true));
        assert_eq!(super::swipe(150.0, -30.0), Some(false));
        assert_eq!(super::swipe(-60.0, 0.0), None, "too short");
        assert_eq!(super::swipe(-120.0, 80.0), None, "a diagonal scroll");
        assert_eq!(super::swipe(0.0, -400.0), None);
    }
}

#[cfg(test)]
mod pane_tests {
    #[test]
    fn a_phone_has_one_work_pane_a_tablet_four_a_computer_more() {
        assert_eq!(super::pane_limit(true, 411.0), 1, "a phone, upright or sideways");
        assert_eq!(super::pane_limit(true, 800.0), 4, "a tablet");
        assert_eq!(super::pane_limit(false, 411.0), barley_core::reading::MAX_PANES, "a computer, however small its window");
    }
}

#[cfg(test)]
mod voice_tests {
    #[test]
    fn spoken_references_are_written_as_references() {
        use super::spoken_reference as s;
        assert_eq!(s("John 3"), "John 3");
        assert_eq!(s("John chapter 3"), "John 3");
        assert_eq!(s("first John chapter 3 verse 16"), "1 John 3:16");
        assert_eq!(s("the book of Romans 8"), "Romans 8");
        assert_eq!(s("Song of Songs 2"), "Song of Songs 2");
        assert_eq!(s("Psalm 23 verse 4"), "Psalm 23:4");
        for q in ["John 3", "John chapter 3", "first John chapter 3 verse 16", "the book of Romans 8", "Psalm 23 verse 4"] {
            assert!(barley_core::parse_place(&s(q)).is_ok(), "{q}");
        }
    }
}
