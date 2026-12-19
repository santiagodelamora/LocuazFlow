//! Local, searchable store for LocuazFlow dictation history, notes and
//! recordings (see ADR 0004).
//!
//! This crate has no UI and no network access. Data lives in a single SQLite
//! file (`notes.sqlite`) inside the app's private data directory with:
//!
//! - full-text search via SQLite FTS5 (`unicode61 remove_diacritics 2`), so
//!   accents and case are ignored;
//! - numbered schema migrations embedded in the binary;
//! - `PRAGMA secure_delete = ON` so deleted notes do not linger in the file;
//! - automatic dictation history retention (`off`, `7-days`, `30-days`,
//!   `forever`; `30-days` by default);
//! - pure exporters to Markdown (with YAML front matter), plain text, SRT and
//!   WebVTT.
//!
//! The store never records which application received a pasted dictation.

use serde::{Deserialize, Serialize};

pub mod export;
pub mod migrations;
mod store;
pub mod time;

pub use migrations::SCHEMA_VERSION;
pub use store::NotesStore;

/// Environment variable that overrides [`NotesStore::default_path`].
pub const NOTES_DB_ENV: &str = "LOCUAZFLOW_NOTES_DB";

/// Default file name under the per-user data directory.
pub const DEFAULT_DB_FILE: &str = "notes.sqlite";

/// Errors returned by [`NotesStore`] and export helpers.
#[derive(Debug, thiserror::Error)]
pub enum NotesError {
    /// Could not create a directory or write an exported file.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    /// SQLite returned an error.
    #[error("database error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    /// No entry exists with this identifier.
    #[error("entry {0} not found")]
    NotFound(i64),
    /// The database file was created by a newer version of LocuazFlow.
    #[error("unsupported notes schema version {found} (this build supports up to {supported})")]
    UnsupportedSchema {
        /// Version stored in the database file.
        found: u32,
        /// Highest version this build understands.
        supported: u32,
    },
    /// A stored row had an unrecognised [`EntryKind`] value.
    #[error("invalid entry kind `{0}`")]
    InvalidKind(String),
}

/// The three kinds of entries stored in Notes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EntryKind {
    /// Saved automatically after a shortcut or keyboard dictation.
    History,
    /// Created in Notes or promoted from dictation history; kept until deleted.
    Note,
    /// A long session (meeting, class) split into timestamped segments.
    Recording,
}

impl EntryKind {
    /// Stable string representation used in SQLite and Markdown front matter.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::History => "history",
            Self::Note => "note",
            Self::Recording => "recording",
        }
    }

    /// Parses the representation returned by [`EntryKind::as_str`].
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "history" => Some(Self::History),
            "note" => Some(Self::Note),
            "recording" => Some(Self::Recording),
            _ => None,
        }
    }
}

/// How long automatic dictation history entries are kept before pruning.
///
/// Matches the setting described in ADR 0004: off, 7 days, 30 days (default),
/// or forever.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Retention {
    /// Do not save new dictations to history.
    Off,
    /// Keep dictation history for 7 days.
    #[serde(rename = "7-days")]
    Days7,
    /// Keep dictation history for 30 days (default).
    #[default]
    #[serde(rename = "30-days")]
    Days30,
    /// Keep dictation history until the user deletes it.
    Forever,
}

impl Retention {
    /// Whether automatic dictation history is enabled.
    pub fn is_enabled(self) -> bool {
        self != Self::Off
    }

    /// Maximum age in seconds for automatic pruning, or `None` when entries
    /// are not pruned automatically.
    pub fn max_age_seconds(self) -> Option<i64> {
        match self {
            Self::Days7 => Some(7 * 86_400),
            Self::Days30 => Some(30 * 86_400),
            Self::Off | Self::Forever => None,
        }
    }
}

/// One timestamped piece of a [`EntryKind::Recording`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Segment {
    /// Start offset from the beginning of the recording, in milliseconds.
    pub start_ms: u64,
    /// End offset from the beginning of the recording, in milliseconds.
    pub end_ms: u64,
    /// Transcribed text for this time range.
    pub text: String,
}

/// A stored dictation history item, note, or recording.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    /// Unique identifier assigned by SQLite.
    pub id: i64,
    /// Whether this is history, a note, or a recording.
    pub kind: EntryKind,
    /// Optional user-defined title.
    pub title: Option<String>,
    /// Full text content.
    pub text: String,
    /// Creation time as UTC Unix seconds.
    pub created_at: i64,
    /// Last modification time as UTC Unix seconds.
    pub updated_at: i64,
    /// Language code (for example `es`), if known.
    pub language: Option<String>,
    /// Catalog identifier of the model that produced the text, if known.
    pub model_id: Option<String>,
    /// Length of the original audio, in seconds, if known.
    pub audio_seconds: Option<f32>,
    /// User-defined tags.
    pub tags: Vec<String>,
    /// Whether the entry is pinned to the top of lists.
    pub pinned: bool,
    /// Timestamped segments for [`EntryKind::Recording`] entries.
    pub segments: Vec<Segment>,
}

/// Input for creating a new entry with [`NotesStore::insert`].
#[derive(Clone, Debug, PartialEq)]
pub struct NewEntry {
    /// Kind of entry to create.
    pub kind: EntryKind,
    /// Optional title (trimmed; empty becomes `None`).
    pub title: Option<String>,
    /// Entry body text.
    pub text: String,
    /// Optional explicit creation timestamp (UTC Unix seconds). Defaults to
    /// the current clock when `None`.
    pub created_at: Option<i64>,
    /// Language code, if known.
    pub language: Option<String>,
    /// Model identifier, if known.
    pub model_id: Option<String>,
    /// Original audio length in seconds, if known.
    pub audio_seconds: Option<f32>,
    /// Initial tags.
    pub tags: Vec<String>,
    /// Whether the entry starts pinned.
    pub pinned: bool,
    /// Initial segments (for recordings).
    pub segments: Vec<Segment>,
}

impl NewEntry {
    /// Convenience constructor for a dictation history entry.
    pub fn history(text: impl Into<String>) -> Self {
        Self {
            kind: EntryKind::History,
            title: None,
            text: text.into(),
            created_at: None,
            language: None,
            model_id: None,
            audio_seconds: None,
            tags: Vec::new(),
            pinned: false,
            segments: Vec::new(),
        }
    }

    /// Convenience constructor for a note.
    pub fn note(title: Option<String>, text: impl Into<String>) -> Self {
        Self {
            kind: EntryKind::Note,
            title,
            text: text.into(),
            created_at: None,
            language: None,
            model_id: None,
            audio_seconds: None,
            tags: Vec::new(),
            pinned: false,
            segments: Vec::new(),
        }
    }

    /// Convenience constructor for a timestamped recording.
    ///
    /// Builds [`NewEntry::text`] by joining non-empty segment texts with
    /// newlines so full-text search covers the whole recording.
    pub fn recording(title: Option<String>, segments: Vec<Segment>) -> Self {
        let text = segments
            .iter()
            .map(|s| s.text.trim())
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("\n");
        Self {
            kind: EntryKind::Recording,
            title,
            text,
            created_at: None,
            language: None,
            model_id: None,
            audio_seconds: None,
            tags: Vec::new(),
            pinned: false,
            segments,
        }
    }
}

/// Partial update applied by [`NotesStore::update`].
///
/// Fields left as `None` are not modified. For nullable fields (`title`,
/// `language`), `Some(None)` clears the value and `Some(Some(v))` sets it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EntryUpdate {
    /// New title, or `Some(None)` to remove the title.
    pub title: Option<Option<String>>,
    /// New body text.
    pub text: Option<String>,
    /// New language code, or `Some(None)` to clear it.
    pub language: Option<Option<String>>,
    /// Replacement tag list.
    pub tags: Option<Vec<String>>,
    /// New pinned state.
    pub pinned: Option<bool>,
    /// Replacement segment list.
    pub segments: Option<Vec<Segment>>,
    /// Optional explicit modification timestamp (UTC Unix seconds).
    pub updated_at: Option<i64>,
}

/// Filters for [`NotesStore::list`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ListFilter {
    /// Restrict results to one [`EntryKind`].
    pub kind: Option<EntryKind>,
    /// Restrict results to entries carrying this tag (case-insensitive).
    pub tag: Option<String>,
    /// Return only pinned entries.
    pub pinned_only: bool,
    /// Full-text search query (accents and case are ignored).
    pub query: Option<String>,
    /// Maximum number of entries to return.
    pub limit: Option<usize>,
    /// Number of matching entries to skip (for pagination).
    pub offset: usize,
}
