//! Barley's engine: everything the app does that is not drawing.
//!
//! The UI crate only renders what this crate returns, so every behaviour here
//! is testable without a window and reusable by other front ends.
//!
//! - [`library`]: open a folder of `.sheaf` resources and build a
//!   navigation index in one reference scheme.
//! - [`passage`]: a chapter as parallel rows, one cell per resource, with
//!   word-level alignment links between resources.
//! - [`study`]: everything known about one word.
//! - [`lexicon`]: lexicon entries for a word, with cross-references resolved.
//! - [`search`]: word and Strong's search.
//! - [`notes`]: the user's notes, anchored to verse ranges.
//! - [`plans`]: reading plans and chapters read.
//! - [`store`]: find, verify and install signed packs and repositories.
//! - [`morph`]: readable descriptions of morphology codes.
//! - [`matter`]: a Bible's introductions, and its front and back matter.
//! - [`bidi`]: Unicode isolates for mixed-direction text (Blitz has no
//!   inline `dir` isolation, see `blitz-spike/REPORT.md`).

pub mod backup;
pub mod bidi;
pub mod book;
pub mod cited;
pub mod commentary;
pub mod dictionary;
pub mod guide;
pub mod lexicon;
pub mod library;
pub mod matter;
pub mod morph;
pub mod notes;
pub mod notetext;
pub mod passage;
pub mod plans;
pub mod reading;
pub mod reminder;
pub mod search;
pub mod settings;
pub mod store;
pub mod study;

pub use book::{ArticleHit, ArticleLookup, BookHit, BookSection, NotePart};
pub use cited::{CiteGroup, Citation};
pub use commentary::{CommentaryHit, Scope};
pub use dictionary::DictHit;
pub use guide::{Compared, Guide, GuideName, GuideWord};
pub use lexicon::{CellStart, LexEntry, MARKS, Run};
pub use library::{Entry, Library, NAV_SCHEME, Problem, ensure_search_index};
pub use notes::{About, Anchor, BOOKMARKS, DEFAULT_NOTEBOOKS, HIGHLIGHTS, Label, Merged, Note, NoteKind, Notebook, Notes, QUICK_NOTES, Style, VERSE_NOTES, VerseMarks, mentioned};
pub use passage::{Cell, Chapter, NoteMark, Row, VerseText, Word, WordKey};
pub use plans::{Passage, Plan, Progress, Started, Status};
pub use reading::Reading;
pub use settings::{Font, PANE_SIZES, Settings, Theme};
pub use search::{Mode, MorphPattern, NoteHit, Query, TagTerm, SearchHit, SearchOptions, SearchResults, SearchScope, TextEntry, TextGroup, TextHit, TextKind, form_pattern, mark_words, note_hits, terms_found};
pub use sheaf_core::SearchTerm;
/// Pictures in resources (SPEC.md §15): [`library::Entry::picture`] returns them.
pub use sheaf_core::media;
pub use store::{InstalledResource, KeyInfo, Offer, OfferState, PersonalFile, PersonalState, Source, SourceKind, Store};
pub use study::WordStudy;

pub use sheaf_refs;
use sheaf_refs::Book;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Sheaf(#[from] sheaf_core::Error),
    #[error(transparent)]
    Sql(#[from] rusqlite::Error),
    #[error(transparent)]
    Ref(#[from] sheaf_refs::RefError),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    NotFound(String),
    #[error("{0}")]
    Invalid(String),
}

pub type Result<T> = std::result::Result<T, Error>;

/// A place to read: a chapter, optionally a verse in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Place {
    pub book: &'static Book,
    pub chapter: u32,
    pub verse: Option<u32>,
}

impl Place {
    pub fn label(&self) -> String {
        match self.verse {
            Some(v) => format!("{} {}:{}", self.book.name, self.chapter, v),
            None => format!("{} {}", self.book.name, self.chapter),
        }
    }
}

/// Parse what a user types to go somewhere: `John 3`, `John 3:16`, `Jn 3`,
/// `1 Sam 3`, `Gen.1`, `Gen.1.1`, or a bare book name (chapter 1).
/// Never guesses a book: unknown names are errors.
pub fn parse_place(input: &str) -> Result<Place> {
    let s = input.trim();
    if s.contains(':') || s.matches('.').count() == 2 {
        let r = sheaf_refs::parse_verse(s)?;
        return Ok(Place { book: r.book, chapter: r.chapter, verse: Some(r.verse) });
    }
    if let Some((b, c)) = s.split_once('.')
        && let Ok(ch) = c.trim().parse::<u32>()
    {
        let book = sheaf_refs::book(b).ok_or_else(|| sheaf_refs::RefError::UnknownBook(b.into()))?;
        return Ok(Place { book, chapter: ch.max(1), verse: None });
    }
    if let Some((b, c)) = s.rsplit_once(char::is_whitespace)
        && let Ok(ch) = c.parse::<u32>()
        && let Some(book) = sheaf_refs::book(b)
    {
        if ch == 0 {
            return Err(sheaf_refs::RefError::Zero(s.into()).into());
        }
        return Ok(Place { book, chapter: ch, verse: None });
    }
    let book = sheaf_refs::book(s).ok_or_else(|| sheaf_refs::RefError::UnknownBook(s.into()))?;
    Ok(Place { book, chapter: 1, verse: None })
}

/// Split an OSIS verse ref (`Gen.1.1`, optionally with a `!a` part suffix)
/// into (book, chapter, verse).
pub fn split_ref(r: &str) -> Option<(&'static Book, u32, u32)> {
    let r = r.split_once('!').map_or(r, |(b, _)| b);
    let mut it = r.split('.');
    let (b, c, v) = (it.next()?, it.next()?, it.next()?);
    if it.next().is_some() {
        return None;
    }
    Some((sheaf_refs::BOOKS.iter().find(|x| x.osis == b)?, c.parse().ok()?, v.parse().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places() {
        assert_eq!(parse_place("John 3").unwrap().label(), "John 3");
        assert_eq!(parse_place("Jn 3:16").unwrap().label(), "John 3:16");
        assert_eq!(parse_place("1 Sam 3").unwrap().label(), "1 Samuel 3");
        assert_eq!(parse_place("Gen.1").unwrap().label(), "Genesis 1");
        assert_eq!(parse_place("Gen.1.2").unwrap().label(), "Genesis 1:2");
        assert_eq!(parse_place("Obadiah").unwrap().label(), "Obadiah 1");
        assert_eq!(parse_place("Song of Songs 2").unwrap().label(), "Song of Songs 2");
        assert!(parse_place("Hezekiah 3").is_err());
        assert!(parse_place("John 0").is_err());
        assert_eq!(split_ref("Mal.3.19!a").map(|(b, c, v)| (b.osis, c, v)), Some(("Mal", 3, 19)));
    }
}
