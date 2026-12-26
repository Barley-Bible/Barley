//! The user's library: a folder of installed `.sheaf` resources.

use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use rusqlite::params;
use sheaf_core::{LayerInfo, LayerKind, Resource};
use sheaf_refs::Book;

use crate::{Result, split_ref};

/// A passage named in a book's footnote: the word's position, then the first and last verse.
pub(crate) type NoteCite = (i64, (usize, u32, u32), (usize, u32, u32));

/// The scheme Barley navigates in. Every resource is mapped to it through
/// its own declared mappings; nothing is guessed.
pub const NAV_SCHEME: &str = "bible.kjv";

/// One opened resource.
pub struct Entry {
    pub id: String,
    /// Short label for column headers (`resource.abbreviation`, else the
    /// last part of the id upper-cased: `org.openscriptures.oshb.wlc` → WLC).
    pub abbrev: String,
    pub title: String,
    pub language: String,
    pub rtl: bool,
    pub versification: String,
    pub path: PathBuf,
    pub res: Resource,
    pub layers: Vec<LayerInfo>,
    /// Alignment layers: (layer id, target resource id).
    pub aligns: Vec<(String, String)>,
    pub attribution: Option<String>,
    pub license: String,
    /// `bible`, `lexicon`, … (`resource.profile`)
    pub profile: String,
    verse_ranges: OnceCell<Vec<(i64, i64, String)>>,
    span_reach: OnceCell<HashMap<i64, i64>>,
    pub(crate) passages: OnceCell<Vec<crate::commentary::Passage>>,
    pub(crate) headwords: OnceCell<crate::dictionary::Headwords>,
    /// A book's sections: (key, title, first, last).
    pub(crate) contents: OnceCell<Vec<(String, String, i64, i64)>>,
    /// Bible references written in a book's notes: (token the note is on,
    /// start, end), see `cited`.
    pub(crate) note_cites: OnceCell<Vec<NoteCite>>,
}

impl Entry {
    pub fn open(path: &Path) -> Result<Entry> {
        let res = Resource::open(path)?;
        let meta = |k: &str| res.meta(k);
        let id = meta("resource.id")?.unwrap_or_default();
        let abbrev = match meta("resource.abbreviation")? {
            Some(a) => a,
            None => id.rsplit('.').next().unwrap_or(&id).to_uppercase(),
        };
        let layers = res.layer_infos()?;
        let mut aligns = Vec::new();
        for l in &layers {
            if l.id.starts_with("align.")
                && let Some(t) = meta(&format!("layer.{}.target", l.id))?
            {
                aligns.push((l.id.clone(), t));
            }
        }
        Ok(Entry {
            abbrev,
            title: meta("resource.title")?.unwrap_or_default(),
            language: meta("resource.language")?.unwrap_or_default(),
            rtl: meta("text.direction")?.as_deref() == Some("rtl"),
            versification: res.versification()?,
            path: path.to_path_buf(),
            attribution: meta("license.attribution")?,
            license: meta("license.spdx")?.unwrap_or_default(),
            profile: meta("resource.profile")?.unwrap_or_default(),
            layers,
            aligns,
            id,
            res,
            verse_ranges: OnceCell::new(),
            span_reach: OnceCell::new(),
            passages: OnceCell::new(),
            headwords: OnceCell::new(),
            contents: OnceCell::new(),
            note_cites: OnceCell::new(),
        })
    }

    /// A picture of this resource (SPEC.md §15), its header checked
    /// against what the file says before it is returned. `Ok(None)` if the
    /// resource has no such picture.
    pub fn picture(&self, id: &str) -> Result<Option<sheaf_core::media::Media>> {
        Ok(self.res.media(id)?)
    }

    /// The resource's cover (`resource.cover`), if it has one.
    pub fn cover(&self) -> Result<Option<sheaf_core::media::Media>> {
        match self.res.meta(sheaf_core::media::COVER_META)? {
            Some(id) => self.picture(&id),
            None => Ok(None),
        }
    }

    pub fn layer(&self, id: &str) -> Option<&LayerInfo> {
        self.layers.iter().find(|l| l.id == id)
    }

    pub fn has_layer(&self, id: &str) -> bool {
        self.layer(id).is_some()
    }

    /// Positions (and text) of every token carrying `value` in a token layer
    /// (column value or a further value), optionally within a position
    /// range. Bulk SQL; no tid derivation.
    pub fn positions_with(&self, layer: &str, value: &str, range: Option<(i64, i64)>) -> Result<Vec<(i64, String)>> {
        let Some(l) = self.layer(layer) else { return Ok(vec![]) };
        let (lo, hi) = range.unwrap_or((i64::MIN, i64::MAX));
        let mut out: Vec<(i64, String)> = Vec::new();
        let conn = self.res.sql();
        if let Some(col) = &l.col {
            // `col` was checked against l_[a-z0-9_]+ when the layer was read
            let mut st = conn.prepare_cached(&format!("SELECT pos, text FROM sheaf_token WHERE {col} = ?1 AND pos BETWEEN ?2 AND ?3"))?;
            for r in st.query_map(params![value, lo, hi], |r| Ok((r.get(0)?, r.get(1)?)))? {
                out.push(r?);
            }
        }
        if matches!(l.kind, LayerKind::TokenCol | LayerKind::TokenAttr) {
            let mut st = conn.prepare_cached(
                "SELECT a.pos, t.text FROM sheaf_token_attr a JOIN sheaf_token t ON t.pos = a.pos
                  WHERE a.lid = ?1 AND a.value = ?2 AND a.pos BETWEEN ?3 AND ?4",
            )?;
            for r in st.query_map(params![l.lid, value, lo, hi], |r| Ok((r.get(0)?, r.get(1)?)))? {
                out.push(r?);
            }
        }
        out.sort_by_key(|(p, _)| *p);
        out.dedup_by_key(|(p, _)| *p);
        Ok(out)
    }

    /// Positions of every token whose value in a token layer passes
    /// `keep`, each distinct value tested once. Bulk SQL, in order.
    pub fn positions_where(&self, layer: &str, mut keep: impl FnMut(&str) -> bool) -> Result<Vec<i64>> {
        let Some(l) = self.layer(layer) else { return Ok(vec![]) };
        let conn = self.res.sql();
        let mut rows: Vec<(i64, String)> = Vec::new();
        if let Some(col) = &l.col {
            // `col` was checked against l_[a-z0-9_]+ when the layer was read
            let mut st = conn.prepare_cached(&format!("SELECT pos, {col} FROM sheaf_token WHERE {col} IS NOT NULL"))?;
            for r in st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))? {
                rows.push(r?);
            }
        }
        if matches!(l.kind, LayerKind::TokenCol | LayerKind::TokenAttr) {
            let mut st = conn.prepare_cached("SELECT pos, value FROM sheaf_token_attr WHERE lid = ?1")?;
            for r in st.query_map([l.lid], |r| Ok((r.get(0)?, r.get(1)?)))? {
                rows.push(r?);
            }
        }
        let mut tested: HashMap<String, bool> = HashMap::new();
        let mut out: Vec<i64> = Vec::new();
        for (pos, v) in rows {
            let ok = match tested.get(&v) {
                Some(ok) => *ok,
                None => {
                    let ok = keep(&v);
                    tested.insert(v, ok);
                    ok
                }
            };
            if ok {
                out.push(pos);
            }
        }
        out.sort_unstable();
        out.dedup();
        Ok(out)
    }

    /// The longest span (last - first) of a span layer, so overlap queries
    /// can use the (lid, first_pos) index.
    pub fn span_reach(&self, lid: i64) -> Result<i64> {
        if self.span_reach.get().is_none() {
            let mut st = self.res.sql().prepare("SELECT lid, max(last_pos - first_pos) FROM sheaf_span_attr GROUP BY lid")?;
            let m: HashMap<i64, i64> = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<std::result::Result<_, _>>()?;
            let _ = self.span_reach.set(m);
        }
        Ok(self.span_reach.get().and_then(|m| m.get(&lid)).copied().unwrap_or(0))
    }

    /// (first, last, ref) of every verse with text, in own versification,
    /// sorted by position. Loaded once.
    pub fn verse_ranges(&self) -> Result<&[(i64, i64, String)]> {
        if let Some(v) = self.verse_ranges.get() {
            return Ok(v);
        }
        let mut st = self.res.sql().prepare(
            "SELECT first_pos, last_pos, ref FROM sheaf_verse WHERE scheme = ?1 AND first_pos IS NOT NULL ORDER BY first_pos",
        )?;
        let v: Vec<(i64, i64, String)> =
            st.query_map([&self.versification], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<std::result::Result<_, _>>()?;
        Ok(self.verse_ranges.get_or_init(|| v))
    }

    /// The verse (own versification) containing a position.
    pub fn verse_at(&self, pos: i64) -> Result<Option<&(i64, i64, String)>> {
        let v = self.verse_ranges()?;
        let i = v.partition_point(|(f, _, _)| *f <= pos);
        Ok(i.checked_sub(1).map(|i| &v[i]).filter(|(_, l, _)| *l >= pos))
    }

    /// The first navigation-scheme ref an own-scheme ref maps to.
    pub fn to_nav(&self, own_ref: &str) -> Option<String> {
        self.res.map_ref(&self.versification, NAV_SCHEME, own_ref).ok()?.into_iter().next().map(|m| m.ref_)
    }
}

/// A file in the library folder that could not be opened. Reported to the
/// user, never silently dropped.
#[derive(Debug, Clone)]
pub struct Problem {
    pub path: PathBuf,
    pub error: String,
}

/// Build the verse-level full-text index (SPEC.md §8) in every `.sheaf`
/// file in `dir` that lacks one. This is the only optional index Barley
/// builds by default: it adds about 5% to a file and makes word search
/// ~50x faster; Strong's search scans and stays under 100 ms. Files that
/// can't be written (read-only media) are reported and still work, with
/// slower search. Content is never changed.
pub fn ensure_search_index(dir: &Path) -> Result<Vec<Problem>> {
    let mut problems = Vec::new();
    for e in std::fs::read_dir(dir)? {
        let path = e?.path();
        if path.extension().is_none_or(|x| x != "sheaf") {
            continue;
        }
        let has = match Resource::open(&path) {
            Ok(r) => r
                .sql()
                .query_row("SELECT count(*) FROM sqlite_master WHERE name = ?1", [sheaf_core::FTS_TABLE], |r| r.get::<_, i64>(0))
                .map(|n| n > 0)?,
            // Library::open reports unreadable files
            Err(_) => continue,
        };
        if !has {
            let plan = sheaf_core::IndexPlan { search_layers: false, layers: vec![], fts: true };
            if let Err(err) = sheaf_core::build_indexes(&path, &plan) {
                problems.push(Problem { path, error: format!("could not build the search index ({err}); search will be slower") });
            }
        }
    }
    Ok(problems)
}

pub struct Library {
    /// Bibles: the reader's columns.
    pub entries: Vec<Entry>,
    /// Lexicons (SPEC.md §11), used by word study.
    pub lexicons: Vec<Entry>,
    /// Commentaries (SPEC.md §12).
    pub commentaries: Vec<Entry>,
    /// Dictionaries (SPEC.md §13).
    pub dictionaries: Vec<Entry>,
    /// Books (SPEC.md §14).
    pub books: Vec<Entry>,
    /// book → chapter → verses, in [`NAV_SCHEME`].
    nav: BTreeMap<usize, BTreeMap<u32, BTreeSet<u32>>>,
}

fn language_rank(lang: &str) -> u8 {
    match lang {
        "hbo" | "he" | "arc" => 0,
        "grc" => 1,
        _ => 2,
    }
}

impl Library {
    /// Open every `*.sheaf` file in `dir`. Files that fail to open are
    /// returned as problems for the UI to show.
    pub fn open_dir(dir: &Path) -> Result<(Library, Vec<Problem>)> {
        let mut paths: Vec<PathBuf> = std::fs::read_dir(dir)?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "sheaf"))
            .collect();
        paths.sort();
        Self::open_files(&paths)
    }

    pub fn open_files(paths: &[PathBuf]) -> Result<(Library, Vec<Problem>)> {
        let mut entries = Vec::new();
        let mut lexicons = Vec::new();
        let mut commentaries = Vec::new();
        let mut dictionaries = Vec::new();
        let mut books = Vec::new();
        let mut problems = Vec::new();
        let mut seen = HashSet::new();
        for p in paths {
            match Entry::open(p) {
                Ok(e) if !seen.insert(e.id.clone()) => {
                    problems.push(Problem { path: p.clone(), error: format!("duplicate resource id {}", e.id) })
                }
                Ok(e) if e.profile == "lexicon" => lexicons.push(e),
                Ok(e) if e.profile == "commentary" => commentaries.push(e),
                Ok(e) if e.profile == "dictionary" => dictionaries.push(e),
                Ok(e) if e.profile == "book" => books.push(e),
                Ok(e) if e.profile == "bible" => entries.push(e),
                Ok(e) => problems.push(Problem { path: p.clone(), error: format!("{}: profile {:?} is not supported yet", e.id, e.profile) }),
                Err(err) => problems.push(Problem { path: p.clone(), error: err.to_string() }),
            }
        }
        entries.sort_by(|a, b| (language_rank(&a.language), &a.title).cmp(&(language_rank(&b.language), &b.title)));
        lexicons.sort_by(|a, b| a.title.cmp(&b.title));
        commentaries.sort_by(|a, b| a.title.cmp(&b.title));
        dictionaries.sort_by(|a, b| a.title.cmp(&b.title));
        books.sort_by(|a, b| a.title.cmp(&b.title));
        let mut lib = Library { entries, lexicons, commentaries, dictionaries, books, nav: BTreeMap::new() };
        for i in 0..lib.entries.len() {
            let refs = nav_refs(&lib.entries[i])?;
            for r in refs {
                // chapter 0 holds introductions (SPEC.md §4.2): not a chapter to read
                if let Some((b, c, v)) = split_ref(&r)
                    && c > 0
                    && let Some(bi) = sheaf_refs::book_index(b.osis)
                {
                    lib.nav.entry(bi).or_default().entry(c).or_default().insert(v);
                }
            }
        }
        Ok((lib, problems))
    }

    pub fn entry_by_id(&self, id: &str) -> Option<usize> {
        self.entries.iter().position(|e| e.id == id)
    }

    /// Books with any text, in canonical order.
    pub fn books(&self) -> Vec<&'static Book> {
        self.nav.keys().map(|&i| &sheaf_refs::BOOKS[i]).collect()
    }

    pub fn chapters(&self, book: &Book) -> Vec<u32> {
        sheaf_refs::book_index(book.osis).and_then(|i| self.nav.get(&i)).map(|m| m.keys().copied().collect()).unwrap_or_default()
    }

    pub fn verses(&self, book: &Book, chapter: u32) -> Vec<u32> {
        sheaf_refs::book_index(book.osis)
            .and_then(|i| self.nav.get(&i))
            .and_then(|m| m.get(&chapter))
            .map(|s| s.iter().copied().collect())
            .unwrap_or_default()
    }

    /// The chapter after (`forward`) or before this one, across books.
    pub fn step_chapter(&self, book: &'static Book, chapter: u32, forward: bool) -> Option<(&'static Book, u32)> {
        let bi = sheaf_refs::book_index(book.osis)?;
        let flat: Vec<(usize, u32)> = self.nav.iter().flat_map(|(b, m)| m.keys().map(move |c| (*b, *c))).collect();
        let i = flat.iter().position(|x| *x == (bi, chapter));
        let j = match (i, forward) {
            (Some(i), true) => i + 1,
            (Some(i), false) => i.checked_sub(1)?,
            // not a listed chapter: first chapter after it / last before it
            (None, true) => flat.partition_point(|x| *x <= (bi, chapter)),
            (None, false) => flat.partition_point(|x| *x < (bi, chapter)).checked_sub(1)?,
        };
        flat.get(j).map(|(b, c)| (&sheaf_refs::BOOKS[*b], *c))
    }
}

/// Every [`NAV_SCHEME`] ref this resource has text for, following the same
/// rules as `Resource::map_ref` (SPEC.md §4.3): explicit rows, plus the
/// identity default for refs no `full` row claims.
fn nav_refs(e: &Entry) -> Result<Vec<String>> {
    let conn = e.res.sql();
    let own = &e.versification;
    let own_refs: Vec<String> = {
        let mut st = conn.prepare("SELECT ref FROM sheaf_verse WHERE scheme = ?1")?;
        st.query_map([own], |r| r.get(0))?.collect::<std::result::Result<_, _>>()?
    };
    if own == NAV_SCHEME {
        return Ok(own_refs);
    }
    let mut out = Vec::new();
    let mut claimed: HashSet<String> = HashSet::new();
    let mut st = conn.prepare(
        "SELECT from_scheme, from_ref, to_ref, kind FROM sheaf_ref_map
          WHERE (from_scheme = ?1 AND to_scheme = ?2) OR (from_scheme = ?2 AND to_scheme = ?1)",
    )?;
    let rows: Vec<(String, String, String, String)> =
        st.query_map(params![own, NAV_SCHEME], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<std::result::Result<_, _>>()?;
    for (from_scheme, from_ref, to_ref, kind) in rows {
        let nav_side = if from_scheme == NAV_SCHEME { &from_ref } else { &to_ref };
        out.push(nav_side.clone());
        if kind == "full" {
            claimed.insert(from_ref);
            claimed.insert(to_ref);
        }
    }
    let identity = e.res.meta(&format!("refmap.{own}.{NAV_SCHEME}.default"))?.as_deref() == Some("identity")
        || e.res.meta(&format!("refmap.{NAV_SCHEME}.{own}.default"))?.as_deref() == Some("identity");
    if identity {
        out.extend(own_refs.into_iter().filter(|r| !claimed.contains(r)));
    }
    Ok(out)
}
