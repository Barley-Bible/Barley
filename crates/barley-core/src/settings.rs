//! The reader's settings: text size, theme, font, margins and the rest.
//!
//! Kept in `settings.json` beside the library, written like the notes (a
//! temporary file renamed into place). A file that can't be read is
//! reported, and the defaults are used until the user changes a setting.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::{Error, Result};

pub const FILE_NAME: &str = "settings.json";

/// Text sizes offered, as a percentage of the normal size.
pub const TEXT_SIZES: &[u32] = &[85, 100, 115, 130, 150, 175];

/// Line spacings offered for Bible text, as a percentage of the font size.
pub const LINE_SPACINGS: &[(u32, &str)] = &[(135, "Compact"), (155, "Normal"), (180, "Relaxed"), (210, "Wide")];

/// Side margins offered for the reading: (extra space at each side in CSS
/// pixels, name).
pub const MARGINS: &[(u32, &str)] = &[(4, "Narrow"), (12, "Normal"), (28, "Wide"), (48, "Wider")];

/// The typeface of the text read: Bibles, books, commentaries and notes.
/// Hebrew and Greek keep their own fonts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Font {
    /// Gentium, bundled with Barley (the same on every device).
    #[default]
    Gentium,
    /// The system's serif typeface.
    Serif,
    /// The system's sans-serif typeface.
    Sans,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    Light,
    Dark,
    /// Whatever the system uses (where Barley can tell; otherwise light).
    System,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// A percentage of the normal size; one of [`TEXT_SIZES`].
    pub text_size: u32,
    pub theme: Theme,
    /// Words of Jesus in red, where a Bible marks them.
    pub red_letters: bool,
    /// Line height of Bible text, one of [`LINE_SPACINGS`].
    pub line_spacing: u32,
    pub font: Font,
    /// Space at each side of the reading, one of [`MARGINS`].
    pub margins: u32,
    /// Keep the screen on while Barley is open (Android).
    pub keep_awake: bool,
    /// Show a single Bible as paragraphs rather than a verse per line.
    pub paragraphs: bool,
    /// On a phone held upright, show two or more Bibles as a pane each, one
    /// above the other, instead of side by side verse by verse.
    pub upright_panes: bool,
    /// On a wide window (a computer, a tablet, a phone held sideways),
    /// books and notes open beside the Bibles instead of in their place.
    pub beside: bool,
    /// The book and chapter chooser goes on to the chapter's verses.
    pub choose_verse: bool,
    /// Show where the pages of a printed edition begin, in books and
    /// commentaries that keep them (SPEC.md §12.2).
    pub page_numbers: bool,
    /// Sizes dragged by the reader, as percentages of the reading area (0:
    /// the usual size): the word study or commentary panel beside the text
    /// (wide windows) and under it (phones), and a book or note beside the
    /// Bibles.
    pub panel_width: u32,
    pub panel_height: u32,
    pub side_width: u32,
    /// A reading reminder each day at this time, in minutes after local
    /// midnight; None for none.
    pub reminder: Option<u16>,
}

/// The smallest and largest size a pane can be dragged to (percent).
pub const PANE_SIZES: std::ops::RangeInclusive<u32> = 10..=90;

impl Default for Settings {
    fn default() -> Settings {
        Settings { text_size: 100, theme: Theme::Light, red_letters: true, line_spacing: 155, font: Font::Gentium, margins: 12, keep_awake: false, paragraphs: true, upright_panes: false, beside: true, choose_verse: true, page_numbers: false, panel_width: 0, panel_height: 0, side_width: 0, reminder: None }
    }
}

impl Settings {
    /// Read the settings; no file means the defaults.
    pub fn load(path: &Path) -> Result<Settings> {
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Settings::default()),
            Err(e) => return Err(e.into()),
        };
        Settings::parse(&text, &path.display().to_string())
    }

    /// Read settings from the text of a settings file (`what` names it in
    /// errors).
    pub fn parse(text: &str, what: &str) -> Result<Settings> {
        let s: Settings = serde_json::from_str(text).map_err(|e| Error::Invalid(format!("{what} can't be read: {e}")))?;
        if !TEXT_SIZES.contains(&s.text_size) {
            return Err(Error::Invalid(format!("{what}: text size {}% is not one Barley offers", s.text_size)));
        }
        if !LINE_SPACINGS.iter().any(|(l, _)| *l == s.line_spacing) {
            return Err(Error::Invalid(format!("{what}: line spacing {}% is not one Barley offers", s.line_spacing)));
        }
        if !MARGINS.iter().any(|(m, _)| *m == s.margins) {
            return Err(Error::Invalid(format!("{what}: margins of {}px are not ones Barley offers", s.margins)));
        }
        for (what_size, size) in [("panel width", s.panel_width), ("panel height", s.panel_height), ("width beside", s.side_width)] {
            if size != 0 && !PANE_SIZES.contains(&size) {
                return Err(Error::Invalid(format!("{what}: a {what_size} of {size}% is outside {}–{}%", PANE_SIZES.start(), PANE_SIZES.end())));
            }
        }
        if s.reminder.is_some_and(|m| m >= 24 * 60) {
            return Err(Error::Invalid(format!("{what}: a reminder at minute {} of the day", s.reminder.unwrap_or(0))));
        }
        Ok(s)
    }

    /// Write the settings.
    pub fn save(&self, path: &Path) -> Result<()> {
        if !TEXT_SIZES.contains(&self.text_size) {
            return Err(Error::Invalid(format!("text size {}% is not one Barley offers", self.text_size)));
        }
        let json = serde_json::to_vec_pretty(self).map_err(|e| Error::Invalid(e.to_string()))?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, json)?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    }
}
