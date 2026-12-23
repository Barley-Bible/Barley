//! Reading plans and reading progress.
//!
//! - **Chapters read:** any chapter can be marked read (or unread again);
//!   each mark keeps when it was made. Progress by book counts the chapters
//!   marked read.
//! - **Plans:** a plan is a list of days, each one or more passages of
//!   whole chapters. The built-in plans are made here from the KJV chapter
//!   and verse counts (the navigation scheme), balanced by verses so a day
//!   with Psalm 119 isn't also a day with five other chapters; no third-party
//!   plan text is used. A started plan remembers its first day; a passage is
//!   done when all its chapters were marked read since the plan was started,
//!   so marking a chapter read in the reader ticks it in every plan that has
//!   it, and restarting a plan begins with nothing done.
//!
//! Kept in `progress.json` beside the library, written by rename with a
//! `.bak` like the notes. Marks and plans keep their change times, and
//! unmarking or stopping leaves a record, so two copies can later be merged
//! (newer wins) as notes are.
//!
//! Days are counted in the user's local calendar: the app passes "today" as
//! a day number ([`day_number`]), so this module never reads the clock's
//! time zone itself.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sheaf_refs::Book;
use sheaf_refs::v11n::KJV;

use crate::{Error, Place, Result};

pub const FILE_NAME: &str = "progress.json";
const FORMAT: u32 = 1;

/// Whole chapters of one book, `first..=last`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Passage {
    pub book: &'static Book,
    pub first: u32,
    pub last: u32,
}

impl Passage {
    /// "Genesis 1–3", "Psalm 119" style: the book's name and chapters.
    pub fn label(&self) -> String {
        if self.first == self.last {
            format!("{} {}", self.book.name, self.first)
        } else {
            format!("{} {}–{}", self.book.name, self.first, self.last)
        }
    }

    /// Its first chapter, to open.
    pub fn place(&self) -> Place {
        Place { book: self.book, chapter: self.first, verse: None }
    }

    pub fn chapters(&self) -> impl Iterator<Item = (&'static Book, u32)> + '_ {
        (self.first..=self.last).map(|c| (self.book, c))
    }
}

/// A reading plan: what to read on each day.
#[derive(Debug, Clone)]
pub struct Plan {
    pub id: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    pub days: Vec<Vec<Passage>>,
}

impl Plan {
    pub fn chapter_count(&self) -> usize {
        self.days.iter().flatten().map(|p| (p.last - p.first + 1) as usize).sum()
    }
}

/// The built-in plans.
pub fn plans() -> &'static [Plan] {
    static PLANS: OnceLock<Vec<Plan>> = OnceLock::new();
    PLANS.get_or_init(|| {
        let books: Vec<&'static Book> = KJV.books().collect();
        let (ot, nt) = books.split_at(39);
        let named = |names: &[&str]| names.iter().map(|n| sheaf_refs::book(n).expect("a known book")).collect::<Vec<_>>();
        vec![
            Plan { id: "bible-year", name: "The Bible in a year", about: "Genesis to Revelation in order, about three or four chapters a day.", days: split(&books, 365) },
            Plan { id: "bible-two-years", name: "The Bible in two years", about: "Genesis to Revelation in order, about two chapters a day.", days: split(&books, 730) },
            Plan { id: "nt-90", name: "The New Testament in 90 days", about: "Matthew to Revelation, about three chapters a day.", days: split(nt, 90) },
            Plan { id: "ot-year", name: "The Old Testament in a year", about: "Genesis to Malachi, about two or three chapters a day.", days: split(ot, 365) },
            Plan { id: "gospels-30", name: "The Gospels in 30 days", about: "Matthew, Mark, Luke and John, about three chapters a day.", days: split(&named(&["Matt", "Mark", "Luke", "John"]), 30) },
            Plan {
                id: "psalms-proverbs-31",
                name: "Psalms and Proverbs in a month",
                about: "Each day about five psalms and one chapter of Proverbs.",
                days: together(&[split(&named(&["Ps"]), 31), split(&named(&["Prov"]), 31)]),
            },
        ]
    })
}

pub fn plan(id: &str) -> Option<&'static Plan> {
    plans().iter().find(|p| p.id == id)
}

/// Split the books' chapters into `days` days of whole chapters in order,
/// balanced by verse count; every day gets at least one chapter.
fn split(books: &[&'static Book], days: usize) -> Vec<Vec<Passage>> {
    let chapters: Vec<(&'static Book, u32, u64)> =
        books.iter().flat_map(|&b| KJV.chapters(b).unwrap_or_default().iter().enumerate().map(move |(i, &v)| (b, i as u32 + 1, v as u64))).collect();
    assert!(chapters.len() >= days, "a plan needs a chapter a day");
    let total: u64 = chapters.iter().map(|c| c.2).sum();
    let mut out = Vec::with_capacity(days);
    let (mut i, mut so_far) = (0usize, 0u64);
    for d in 0..days {
        let target = total * (d as u64 + 1) / days as u64;
        let mut day: Vec<(&'static Book, u32)> = vec![];
        let left_after = |i: usize| chapters.len() - i;
        while let Some(&(b, c, v)) = chapters.get(i) {
            let must = day.is_empty();
            let last_day = d + 1 == days;
            // leave at least one chapter for each day after this one
            let room = left_after(i + 1) >= days - d - 1;
            // take it if its middle falls before the day's end
            if must || last_day || (room && (so_far + v / 2) < target) {
                day.push((b, c));
                so_far += v;
                i += 1;
            } else {
                break;
            }
        }
        out.push(group(&day));
    }
    out
}

/// Consecutive chapters of a book as one passage.
fn group(chapters: &[(&'static Book, u32)]) -> Vec<Passage> {
    let mut out: Vec<Passage> = vec![];
    for &(b, c) in chapters {
        match out.last_mut() {
            Some(p) if p.book.osis == b.osis && p.last + 1 == c => p.last = c,
            _ => out.push(Passage { book: b, first: c, last: c }),
        }
    }
    out
}

/// Several plans of the same length read side by side.
fn together(streams: &[Vec<Vec<Passage>>]) -> Vec<Vec<Passage>> {
    let n = streams.iter().map(Vec::len).max().unwrap_or(0);
    (0..n).map(|d| streams.iter().filter_map(|s| s.get(d)).flatten().copied().collect()).collect()
}

/// The local day number (days since 1970-01-01 in local time) of a moment,
/// given the local time's offset from UTC in seconds.
pub fn day_number(unix_secs: i64, utc_offset_secs: i64) -> i64 {
    (unix_secs + utc_offset_secs).div_euclid(86_400)
}

/// The calendar date (year, month, day) of a day number.
pub fn date(day: i64) -> (i64, u32, u32) {
    // Howard Hinnant's civil_from_days
    let z = day + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// "Friday 4 December 2026".
pub fn day_label(day: i64) -> String {
    const DAYS: [&str; 7] = ["Thursday", "Friday", "Saturday", "Sunday", "Monday", "Tuesday", "Wednesday"];
    format!("{} {}", DAYS[day.rem_euclid(7) as usize], date_label(day))
}

/// "4 December 2026".
pub fn date_label(day: i64) -> String {
    const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    let (y, m, d) = date(day);
    format!("{d} {} {y}", MONTHS[m as usize - 1])
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Mark {
    read: bool,
    at: u64,
}

/// A plan the reader started.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Started {
    /// The local day number of its day 1.
    pub start_day: i64,
    /// When it was started (chapters marked read since count).
    pub at: u64,
    /// False once stopped (kept so a merge knows).
    pub active: bool,
    pub modified: u64,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct File {
    progress_format: u32,
    #[serde(default)]
    chapters: BTreeMap<String, Mark>,
    #[serde(default)]
    plans: BTreeMap<String, Started>,
}

/// Where a started plan is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    /// Today's day in the plan, from 0 (past the end once it is over).
    pub today: i64,
    /// The first day not done yet; None when every day is done.
    pub next: Option<usize>,
    /// Days not done before today (catching up).
    pub behind: usize,
    pub chapters_done: usize,
    pub chapters: usize,
}

/// Chapters read and plans started.
#[derive(Debug, Clone)]
pub struct Progress {
    path: PathBuf,
    chapters: BTreeMap<String, Mark>,
    plans: BTreeMap<String, Started>,
}

fn key(book: &Book, chapter: u32) -> String {
    format!("{}.{chapter}", book.osis)
}

impl Progress {
    /// Read the progress file; no file means nothing read yet. A file that
    /// can't be read is an error (and is left alone).
    pub fn load(path: &Path) -> Result<Progress> {
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Progress { path: path.into(), chapters: BTreeMap::new(), plans: BTreeMap::new() }),
            Err(e) => return Err(e.into()),
        };
        let f: File = serde_json::from_str(&text).map_err(|e| Error::Invalid(format!("{} can't be read: {e}", path.display())))?;
        if f.progress_format != FORMAT {
            return Err(Error::Invalid(format!("{} is in a newer format ({}); update Barley to read it", path.display(), f.progress_format)));
        }
        Ok(Progress { path: path.into(), chapters: f.chapters, plans: f.plans })
    }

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

    /// The progress as the bytes of a progress file, for sync and backup.
    pub fn export(&self) -> Result<Vec<u8>> {
        let f = File { progress_format: FORMAT, chapters: self.chapters.clone(), plans: self.plans.clone() };
        serde_json::to_vec_pretty(&f).map_err(|e| Error::Invalid(e.to_string()))
    }

    /// Check the text of a progress file without loading it: how many
    /// chapters it marks read.
    pub fn check(exported: &[u8]) -> Result<usize> {
        let f: File = serde_json::from_slice(exported).map_err(|e| Error::Invalid(format!("the reading progress can't be read: {e}")))?;
        if f.progress_format != FORMAT {
            return Err(Error::Invalid(format!("the reading progress is in a newer format ({}); update Barley to read it", f.progress_format)));
        }
        Ok(f.chapters.values().filter(|m| m.read).count())
    }

    /// Merge another copy's progress (an [`export`](Self::export)): for each
    /// chapter and plan the newer change wins, unmarking and stopping
    /// included. Saves if anything changed; a bad file changes nothing.
    /// Returns how many chapters and plans changed here.
    pub fn merge(&mut self, exported: &[u8]) -> Result<usize> {
        let f: File = serde_json::from_slice(exported).map_err(|e| Error::Invalid(format!("the reading progress can't be read: {e}")))?;
        if f.progress_format != FORMAT {
            return Err(Error::Invalid(format!("the reading progress is in a newer format ({}); update Barley to read it", f.progress_format)));
        }
        let mut changed = 0;
        for (k, m) in f.chapters {
            if sheaf_refs::book(k.split('.').next().unwrap_or("")).is_none() {
                continue;
            }
            if self.chapters.get(&k).is_none_or(|mine| m.at > mine.at) {
                self.chapters.insert(k, m);
                changed += 1;
            }
        }
        for (id, s) in f.plans {
            if plan(&id).is_none() {
                continue;
            }
            if self.plans.get(&id).is_none_or(|mine| s.modified > mine.modified) {
                self.plans.insert(id, s);
                changed += 1;
            }
        }
        if changed > 0 {
            self.save()?;
        }
        Ok(changed)
    }

    pub fn is_read(&self, book: &Book, chapter: u32) -> bool {
        self.chapters.get(&key(book, chapter)).is_some_and(|m| m.read)
    }

    fn read_since(&self, book: &Book, chapter: u32, since: u64) -> bool {
        self.chapters.get(&key(book, chapter)).is_some_and(|m| m.read && m.at >= since)
    }

    /// Mark a chapter read or unread.
    pub fn set_read(&mut self, book: &Book, chapter: u32, read: bool) {
        self.set_read_at(book, chapter, read, now());
    }

    fn set_read_at(&mut self, book: &Book, chapter: u32, read: bool, at: u64) {
        self.chapters.insert(key(book, chapter), Mark { read, at });
    }

    /// Chapters of a book marked read, and how many it has (KJV numbering).
    pub fn book_progress(&self, book: &Book) -> (usize, usize) {
        let n = KJV.chapters(book).map_or(0, <[u16]>::len);
        ((1..=n as u32).filter(|&c| self.is_read(book, c)).count(), n)
    }

    /// Whether anything is marked read.
    pub fn any_read(&self) -> bool {
        self.chapters.values().any(|m| m.read)
    }

    /// Start a plan today (again, if it was started before: nothing done).
    pub fn start(&mut self, plan: &str, today: i64) {
        self.start_at(plan, today, 0);
    }

    /// Start a plan as if `day` (from 0) were today: the days before it are
    /// marked read, for someone already part way through it.
    pub fn start_at(&mut self, plan: &str, today: i64, day: usize) {
        let t = now();
        self.plans.insert(plan.to_string(), Started { start_day: today - day as i64, at: t, active: true, modified: t });
        if let Some(p) = self::plan(plan) {
            for passage in p.days.iter().take(day).flatten() {
                for (b, c) in passage.chapters() {
                    self.set_read_at(b, c, true, t);
                }
            }
        }
    }

    pub fn stop(&mut self, plan: &str) {
        if let Some(s) = self.plans.get_mut(plan) {
            s.active = false;
            s.modified = now();
        }
    }

    /// The plans being followed, in the order of [`plans`].
    pub fn started(&self) -> Vec<(&'static Plan, Started)> {
        plans().iter().filter_map(|p| self.plans.get(p.id).filter(|s| s.active).map(|s| (p, *s))).collect()
    }

    pub fn is_started(&self, plan: &str) -> bool {
        self.plans.get(plan).is_some_and(|s| s.active)
    }

    /// Whether a passage of a started plan is done.
    pub fn passage_done(&self, started: &Started, passage: &Passage) -> bool {
        passage.chapters().all(|(b, c)| self.read_since(b, c, started.at))
    }

    /// How many of a passage's chapters are done in a started plan.
    pub fn passage_chapters_done(&self, started: &Started, passage: &Passage) -> u32 {
        passage.chapters().filter(|&(b, c)| self.read_since(b, c, started.at)).count() as u32
    }

    /// Whether one chapter is done in a started plan.
    pub fn chapter_done(&self, started: &Started, book: &Book, chapter: u32) -> bool {
        self.read_since(book, chapter, started.at)
    }

    pub fn day_done(&self, started: &Started, day: &[Passage]) -> bool {
        day.iter().all(|p| self.passage_done(started, p))
    }

    /// Tick or untick a passage: its chapters are marked read or unread.
    pub fn set_passage(&mut self, passage: &Passage, done: bool) {
        let t = now();
        for (b, c) in passage.chapters() {
            self.set_read_at(b, c, done, t);
        }
    }

    /// Where a started plan is on `today`.
    pub fn status(&self, plan: &Plan, started: &Started, today: i64) -> Status {
        let today_i = today - started.start_day;
        let done: Vec<bool> = plan.days.iter().map(|d| self.day_done(started, d)).collect();
        let upto = today_i.clamp(0, plan.days.len() as i64) as usize;
        Status {
            today: today_i,
            next: done.iter().position(|d| !d),
            behind: done[..upto].iter().filter(|d| !**d).count(),
            chapters_done: plan.days.iter().flatten().map(|p| p.chapters().filter(|&(b, c)| self.read_since(b, c, started.at)).count()).sum(),
            chapters: plan.chapter_count(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates() {
        assert_eq!(date(0), (1970, 1, 1));
        assert_eq!(date(20_791), (2026, 12, 4));
        assert_eq!(date(-1), (1969, 12, 31));
        assert_eq!(date(11_016), (2000, 2, 29));
        assert_eq!(date_label(20_791), "4 December 2026");
        // 23:30 in UTC-8 on 3 December is 4 December in UTC
        let t = 20_791 * 86_400 + 7 * 3600 + 30 * 60;
        assert_eq!(day_number(t, -8 * 3600), 20_790);
        assert_eq!(day_number(t, 0), 20_791);
    }
}
