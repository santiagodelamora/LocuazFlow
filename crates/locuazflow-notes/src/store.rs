//! SQLite-backed storage and FTS5 search for LocuazFlow notes.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use locuazflow_core::Transcript;
use rusqlite::types::Value;
use rusqlite::{Connection, OptionalExtension, Transaction, params, params_from_iter};

use crate::migrations;
use crate::time::now_unix_seconds;
use crate::{
    DEFAULT_DB_FILE, Entry, EntryKind, EntryUpdate, ListFilter, NOTES_DB_ENV, NewEntry, NotesError,
    Retention, Segment,
};

/// Local SQLite store for dictation history, notes and recordings.
///
/// The store enables SQLite's `secure_delete` pragma and uses the `DELETE`
/// journal mode so deleted entries do not linger in the database file or a
/// write-ahead log.
pub struct NotesStore {
    conn: Connection,
}

impl NotesStore {
    /// Opens (or creates) the database at `path` and applies any pending
    /// schema migrations.
    ///
    /// Parent directories are created automatically.
    ///
    /// # Errors
    ///
    /// Returns [`NotesError::Io`] if parent directories cannot be created,
    /// [`NotesError::UnsupportedSchema`] if the file was created by a newer
    /// version of LocuazFlow, or [`NotesError::Sqlite`] for database errors.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, NotesError> {
        let path = path.as_ref();
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent)?;
        }
        let mut conn = Connection::open(path)?;
        configure_and_migrate(&mut conn)?;
        Ok(Self { conn })
    }

    /// Opens a fresh in-memory database, mainly for tests.
    ///
    /// # Errors
    ///
    /// Returns [`NotesError::Sqlite`] if SQLite fails to initialise.
    pub fn open_in_memory() -> Result<Self, NotesError> {
        let mut conn = Connection::open_in_memory()?;
        configure_and_migrate(&mut conn)?;
        Ok(Self { conn })
    }

    /// The per-user default database path:
    ///
    /// | OS      | Path                                                        |
    /// |---------|-------------------------------------------------------------|
    /// | Linux   | `$XDG_DATA_HOME/locuazflow/notes.sqlite` (`~/.local/share`) |
    /// | macOS   | `~/Library/Application Support/LocuazFlow/notes.sqlite`     |
    /// | Windows | `%LOCALAPPDATA%\LocuazFlow\notes.sqlite`                    |
    ///
    /// `LOCUAZFLOW_NOTES_DB` overrides it. Falls back to `./notes.sqlite` if
    /// the environment names no home directory.
    pub fn default_path() -> PathBuf {
        if let Some(path) = std::env::var_os(NOTES_DB_ENV).filter(|p| !p.is_empty()) {
            return PathBuf::from(path);
        }
        locuazflow_core::paths::data_dir()
            .map(|d| d.join(DEFAULT_DB_FILE))
            .unwrap_or_else(|| PathBuf::from(DEFAULT_DB_FILE))
    }

    /// Opens (or creates) the database at [`NotesStore::default_path`].
    ///
    /// # Errors
    ///
    /// Same as [`NotesStore::open`].
    pub fn open_default() -> Result<Self, NotesError> {
        Self::open(Self::default_path())
    }

    /// Returns the database's current schema version (`PRAGMA user_version`).
    ///
    /// # Errors
    ///
    /// Returns [`NotesError::Sqlite`] if the pragma cannot be read.
    pub fn schema_version(&self) -> Result<u32, NotesError> {
        migrations::current_version(&self.conn)
    }

    /// Inserts a new entry and returns the stored [`Entry`] with its assigned
    /// identifier.
    ///
    /// # Errors
    ///
    /// Returns [`NotesError::Sqlite`] if the write fails.
    pub fn insert(&mut self, new: &NewEntry) -> Result<Entry, NotesError> {
        let now = new.created_at.unwrap_or_else(now_unix_seconds);
        let title = normalize_optional_text(new.title.as_deref());
        let language = normalize_optional_text(new.language.as_deref());
        let model_id = normalize_optional_text(new.model_id.as_deref());
        let tags = normalize_tags(&new.tags);

        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO entries \
             (kind, title, text, created_at, updated_at, language, model_id, audio_seconds, pinned) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                new.kind.as_str(),
                title,
                new.text,
                now,
                now,
                language,
                model_id,
                new.audio_seconds.map(f64::from),
                i64::from(new.pinned),
            ],
        )?;
        let id = tx.last_insert_rowid();

        write_tags(&tx, id, &tags)?;
        write_segments(&tx, id, &new.segments)?;
        upsert_fts(&tx, id, title.as_deref(), &new.text, &tags)?;

        tx.commit()?;

        Ok(Entry {
            id,
            kind: new.kind,
            title,
            text: new.text.clone(),
            created_at: now,
            updated_at: now,
            language,
            model_id,
            audio_seconds: new.audio_seconds,
            tags,
            pinned: new.pinned,
            segments: new.segments.clone(),
        })
    }

    /// Records a completed dictation in the automatic history if history is
    /// enabled, not paused, and the transcript is non-empty.
    ///
    /// Returns `Ok(None)` without writing to disk when history is disabled,
    /// paused, or the transcript contains only whitespace.
    ///
    /// # Errors
    ///
    /// Returns [`NotesError::Sqlite`] if the write fails.
    pub fn record_dictation(
        &mut self,
        transcript: &Transcript,
        model_id: Option<&str>,
        retention: Retention,
        paused: bool,
    ) -> Result<Option<Entry>, NotesError> {
        if paused || !retention.is_enabled() || transcript.text.trim().is_empty() {
            return Ok(None);
        }
        let mut new = NewEntry::history(transcript.text.clone());
        new.language.clone_from(&transcript.language);
        new.model_id = model_id.map(str::to_owned);
        new.audio_seconds = (transcript.audio_seconds > 0.0).then_some(transcript.audio_seconds);
        self.insert(&new).map(Some)
    }

    /// Fetches a single entry by identifier, or `None` if it does not exist.
    ///
    /// # Errors
    ///
    /// Returns [`NotesError::Sqlite`] or [`NotesError::InvalidKind`] if the
    /// row cannot be read.
    pub fn get(&self, id: i64) -> Result<Option<Entry>, NotesError> {
        let row = self
            .conn
            .query_row(
                "SELECT id, kind, title, text, created_at, updated_at, \
                        language, model_id, audio_seconds, pinned \
                 FROM entries WHERE id = ?1",
                params![id],
                read_entry_base,
            )
            .optional()?;

        match row {
            Some(base) => {
                let mut entry = base?;
                entry.tags = load_tags(&self.conn, entry.id)?;
                entry.segments = load_segments(&self.conn, entry.id)?;
                Ok(Some(entry))
            }
            None => Ok(None),
        }
    }

    /// Lists entries matching `filter`, ordered with pinned entries first,
    /// then by relevance (when a search query is set) and newest first.
    ///
    /// Search uses SQLite FTS5 with `unicode61 remove_diacritics 2`, so
    /// accents and case are ignored (`"canción"` matches `"cancion"`).
    ///
    /// # Errors
    ///
    /// Returns [`NotesError::Sqlite`] or [`NotesError::InvalidKind`] if the
    /// query fails.
    pub fn list(&self, filter: &ListFilter) -> Result<Vec<Entry>, NotesError> {
        let mut sql = String::from(
            "SELECT e.id, e.kind, e.title, e.text, e.created_at, e.updated_at, \
                    e.language, e.model_id, e.audio_seconds, e.pinned \
             FROM entries e",
        );
        let mut values: Vec<Value> = Vec::new();
        let mut where_clauses: Vec<String> = Vec::new();

        let fts_query = match filter.query.as_deref().map(str::trim) {
            Some(raw) if !raw.is_empty() => match build_fts_query(raw) {
                Some(q) => Some(q),
                None => return Ok(Vec::new()),
            },
            _ => None,
        };

        if let Some(ref q) = fts_query {
            sql.push_str(" JOIN entries_fts ON entries_fts.rowid = e.id");
            values.push(Value::Text(q.clone()));
            where_clauses.push(format!("entries_fts MATCH ?{}", values.len()));
        }

        if let Some(kind) = filter.kind {
            values.push(Value::Text(kind.as_str().to_owned()));
            where_clauses.push(format!("e.kind = ?{}", values.len()));
        }

        if let Some(tag) = filter
            .tag
            .as_deref()
            .map(str::trim)
            .filter(|t| !t.is_empty())
        {
            values.push(Value::Text(tag.to_owned()));
            where_clauses.push(format!(
                "EXISTS (SELECT 1 FROM entry_tags t \
                         WHERE t.entry_id = e.id AND LOWER(t.tag) = LOWER(?{}))",
                values.len()
            ));
        }

        if filter.pinned_only {
            where_clauses.push(String::from("e.pinned = 1"));
        }

        if !where_clauses.is_empty() {
            sql.push_str(" WHERE ");
            sql.push_str(&where_clauses.join(" AND "));
        }

        if fts_query.is_some() {
            sql.push_str(
                " ORDER BY e.pinned DESC, bm25(entries_fts), e.created_at DESC, e.id DESC",
            );
        } else {
            sql.push_str(" ORDER BY e.pinned DESC, e.created_at DESC, e.id DESC");
        }

        if let Some(limit) = filter.limit {
            values.push(Value::Integer(i64::try_from(limit).unwrap_or(i64::MAX)));
            sql.push_str(&format!(" LIMIT ?{}", values.len()));
            if filter.offset > 0 {
                values.push(Value::Integer(
                    i64::try_from(filter.offset).unwrap_or(i64::MAX),
                ));
                sql.push_str(&format!(" OFFSET ?{}", values.len()));
            }
        } else if filter.offset > 0 {
            values.push(Value::Integer(
                i64::try_from(filter.offset).unwrap_or(i64::MAX),
            ));
            sql.push_str(&format!(" LIMIT -1 OFFSET ?{}", values.len()));
        }

        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(params_from_iter(values), read_entry_base)?;

        let mut entries = Vec::new();
        for row in rows {
            let mut entry = row??;
            entry.tags = load_tags(&self.conn, entry.id)?;
            entry.segments = load_segments(&self.conn, entry.id)?;
            entries.push(entry);
        }
        Ok(entries)
    }

    /// Returns every distinct tag currently used by at least one entry, sorted
    /// alphabetically.
    ///
    /// # Errors
    ///
    /// Returns [`NotesError::Sqlite`] if the query fails.
    pub fn list_tags(&self) -> Result<Vec<String>, NotesError> {
        let mut stmt = self
            .conn
            .prepare("SELECT DISTINCT tag FROM entry_tags ORDER BY LOWER(tag), tag")?;
        let rows = stmt.query_map([], |row| row.get(0))?;
        let mut tags = Vec::new();
        for tag in rows {
            tags.push(tag?);
        }
        Ok(tags)
    }

    /// Applies `changes` to the entry with `id` and returns the updated
    /// [`Entry`].
    ///
    /// # Errors
    ///
    /// Returns [`NotesError::NotFound`] if `id` does not exist, or
    /// [`NotesError::Sqlite`] if the write fails.
    pub fn update(&mut self, id: i64, changes: &EntryUpdate) -> Result<Entry, NotesError> {
        let mut entry = self.get(id)?.ok_or(NotesError::NotFound(id))?;

        if let Some(ref title) = changes.title {
            entry.title = normalize_optional_text(title.as_deref());
        }
        if let Some(ref text) = changes.text {
            entry.text.clone_from(text);
        }
        if let Some(ref language) = changes.language {
            entry.language = normalize_optional_text(language.as_deref());
        }
        if let Some(ref tags) = changes.tags {
            entry.tags = normalize_tags(tags);
        }
        if let Some(pinned) = changes.pinned {
            entry.pinned = pinned;
        }
        if let Some(ref segments) = changes.segments {
            entry.segments.clone_from(segments);
        }
        entry.updated_at = changes.updated_at.unwrap_or_else(now_unix_seconds);

        let tx = self.conn.transaction()?;
        tx.execute(
            "UPDATE entries \
             SET title = ?1, text = ?2, updated_at = ?3, language = ?4, pinned = ?5 \
             WHERE id = ?6",
            params![
                entry.title,
                entry.text,
                entry.updated_at,
                entry.language,
                i64::from(entry.pinned),
                id,
            ],
        )?;
        if changes.tags.is_some() {
            tx.execute("DELETE FROM entry_tags WHERE entry_id = ?1", params![id])?;
            write_tags(&tx, id, &entry.tags)?;
        }
        if changes.segments.is_some() {
            tx.execute(
                "DELETE FROM entry_segments WHERE entry_id = ?1",
                params![id],
            )?;
            write_segments(&tx, id, &entry.segments)?;
        }
        upsert_fts(&tx, id, entry.title.as_deref(), &entry.text, &entry.tags)?;
        tx.commit()?;

        Ok(entry)
    }

    /// Inserts `addition` into an entry's text at the given Unicode scalar
    /// (`char`) offset, clamping to the end of the text if `char_offset` is
    /// past it.
    ///
    /// Useful when continuing to dictate into an open note at the cursor
    /// position.
    ///
    /// # Errors
    ///
    /// Returns [`NotesError::NotFound`] if `id` does not exist, or
    /// [`NotesError::Sqlite`] if the write fails.
    pub fn insert_text_at(
        &mut self,
        id: i64,
        char_offset: usize,
        addition: &str,
    ) -> Result<Entry, NotesError> {
        let entry = self.get(id)?.ok_or(NotesError::NotFound(id))?;
        let byte_idx = entry
            .text
            .char_indices()
            .nth(char_offset)
            .map_or(entry.text.len(), |(idx, _)| idx);

        let mut updated_text = String::with_capacity(entry.text.len() + addition.len());
        updated_text.push_str(&entry.text[..byte_idx]);
        updated_text.push_str(addition);
        updated_text.push_str(&entry.text[byte_idx..]);

        self.update(
            id,
            &EntryUpdate {
                text: Some(updated_text),
                ..EntryUpdate::default()
            },
        )
    }

    /// Promotes a dictation history entry (or any entry) into a permanent
    /// [`EntryKind::Note`], optionally setting a title.
    ///
    /// # Errors
    ///
    /// Returns [`NotesError::NotFound`] if `id` does not exist, or
    /// [`NotesError::Sqlite`] if the write fails.
    pub fn promote_to_note(&mut self, id: i64, title: Option<&str>) -> Result<Entry, NotesError> {
        let mut entry = self.get(id)?.ok_or(NotesError::NotFound(id))?;
        entry.kind = EntryKind::Note;
        if let Some(t) = title {
            entry.title = normalize_optional_text(Some(t));
        }
        entry.updated_at = now_unix_seconds();

        let tx = self.conn.transaction()?;
        tx.execute(
            "UPDATE entries SET kind = ?1, title = ?2, updated_at = ?3 WHERE id = ?4",
            params![entry.kind.as_str(), entry.title, entry.updated_at, id],
        )?;
        upsert_fts(&tx, id, entry.title.as_deref(), &entry.text, &entry.tags)?;
        tx.commit()?;

        Ok(entry)
    }

    /// Pins or unpins an entry.
    ///
    /// # Errors
    ///
    /// Returns [`NotesError::NotFound`] if `id` does not exist, or
    /// [`NotesError::Sqlite`] if the write fails.
    pub fn set_pinned(&mut self, id: i64, pinned: bool) -> Result<Entry, NotesError> {
        self.update(
            id,
            &EntryUpdate {
                pinned: Some(pinned),
                ..EntryUpdate::default()
            },
        )
    }

    /// Deletes an entry and its associated tags, segments and search index
    /// row. Returns `true` if the entry existed.
    ///
    /// # Errors
    ///
    /// Returns [`NotesError::Sqlite`] if the delete fails.
    pub fn delete(&mut self, id: i64) -> Result<bool, NotesError> {
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM entries_fts WHERE rowid = ?1", params![id])?;
        let deleted = tx.execute("DELETE FROM entries WHERE id = ?1", params![id])?;
        tx.commit()?;
        Ok(deleted > 0)
    }

    /// Deletes dictation history entries older than `retention` relative to
    /// `now_unix` (UTC Unix seconds).
    ///
    /// Never deletes [`EntryKind::Note`] or [`EntryKind::Recording`] entries.
    /// When `retention` is [`Retention::Forever`] or [`Retention::Off`],
    /// deletes nothing (use [`NotesStore::clear_history`] to wipe existing
    /// history explicitly).
    ///
    /// Returns the number of deleted entries.
    ///
    /// # Errors
    ///
    /// Returns [`NotesError::Sqlite`] if the delete fails.
    pub fn prune_history(
        &mut self,
        retention: Retention,
        now_unix: i64,
    ) -> Result<usize, NotesError> {
        let Some(max_age) = retention.max_age_seconds() else {
            return Ok(0);
        };
        let cutoff = now_unix.saturating_sub(max_age);
        let tx = self.conn.transaction()?;
        tx.execute(
            "DELETE FROM entries_fts WHERE rowid IN \
             (SELECT id FROM entries WHERE kind = 'history' AND created_at < ?1)",
            params![cutoff],
        )?;
        let deleted = tx.execute(
            "DELETE FROM entries WHERE kind = 'history' AND created_at < ?1",
            params![cutoff],
        )?;
        tx.commit()?;
        Ok(deleted)
    }

    /// Like [`NotesStore::prune_history`], using the current system clock.
    ///
    /// # Errors
    ///
    /// Same as [`NotesStore::prune_history`].
    pub fn prune_history_now(&mut self, retention: Retention) -> Result<usize, NotesError> {
        self.prune_history(retention, now_unix_seconds())
    }

    /// Deletes every [`EntryKind::History`] entry, leaving notes and
    /// recordings intact. Returns the number of deleted entries.
    ///
    /// # Errors
    ///
    /// Returns [`NotesError::Sqlite`] if the delete fails.
    pub fn clear_history(&mut self) -> Result<usize, NotesError> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "DELETE FROM entries_fts WHERE rowid IN \
             (SELECT id FROM entries WHERE kind = 'history')",
            [],
        )?;
        let deleted = tx.execute("DELETE FROM entries WHERE kind = 'history'", [])?;
        tx.commit()?;
        Ok(deleted)
    }
}

fn configure_and_migrate(conn: &mut Connection) -> Result<(), NotesError> {
    conn.pragma_update(None, "foreign_keys", "ON")?;
    conn.pragma_update(None, "secure_delete", "ON")?;
    conn.pragma_update(None, "journal_mode", "DELETE")?;
    conn.pragma_update(None, "busy_timeout", 5_000)?;
    migrations::migrate(conn)
}

fn read_entry_base(row: &rusqlite::Row<'_>) -> rusqlite::Result<Result<Entry, NotesError>> {
    let id: i64 = row.get(0)?;
    let kind_str: String = row.get(1)?;
    let title: Option<String> = row.get(2)?;
    let text: String = row.get(3)?;
    let created_at: i64 = row.get(4)?;
    let updated_at: i64 = row.get(5)?;
    let language: Option<String> = row.get(6)?;
    let model_id: Option<String> = row.get(7)?;
    let audio_seconds: Option<f64> = row.get(8)?;
    let pinned: i64 = row.get(9)?;

    let kind = match EntryKind::parse(&kind_str) {
        Some(k) => k,
        None => return Ok(Err(NotesError::InvalidKind(kind_str))),
    };

    Ok(Ok(Entry {
        id,
        kind,
        title,
        text,
        created_at,
        updated_at,
        language,
        model_id,
        audio_seconds: audio_seconds.map(|s| s as f32),
        tags: Vec::new(),
        pinned: pinned != 0,
        segments: Vec::new(),
    }))
}

fn load_tags(conn: &Connection, entry_id: i64) -> Result<Vec<String>, NotesError> {
    let mut stmt =
        conn.prepare("SELECT tag FROM entry_tags WHERE entry_id = ?1 ORDER BY LOWER(tag), tag")?;
    let rows = stmt.query_map(params![entry_id], |row| row.get(0))?;
    let mut tags = Vec::new();
    for tag in rows {
        tags.push(tag?);
    }
    Ok(tags)
}

fn load_segments(conn: &Connection, entry_id: i64) -> Result<Vec<Segment>, NotesError> {
    let mut stmt = conn.prepare(
        "SELECT start_ms, end_ms, text FROM entry_segments \
         WHERE entry_id = ?1 ORDER BY position ASC",
    )?;
    let rows = stmt.query_map(params![entry_id], |row| {
        let start: i64 = row.get(0)?;
        let end: i64 = row.get(1)?;
        let text: String = row.get(2)?;
        Ok(Segment {
            start_ms: u64::try_from(start).unwrap_or(0),
            end_ms: u64::try_from(end).unwrap_or(0),
            text,
        })
    })?;
    let mut segments = Vec::new();
    for seg in rows {
        segments.push(seg?);
    }
    Ok(segments)
}

fn write_tags(tx: &Transaction<'_>, entry_id: i64, tags: &[String]) -> Result<(), NotesError> {
    let mut stmt = tx.prepare("INSERT INTO entry_tags (entry_id, tag) VALUES (?1, ?2)")?;
    for tag in tags {
        stmt.execute(params![entry_id, tag])?;
    }
    Ok(())
}

fn write_segments(
    tx: &Transaction<'_>,
    entry_id: i64,
    segments: &[Segment],
) -> Result<(), NotesError> {
    let mut stmt = tx.prepare(
        "INSERT INTO entry_segments (entry_id, position, start_ms, end_ms, text) \
         VALUES (?1, ?2, ?3, ?4, ?5)",
    )?;
    for (idx, seg) in segments.iter().enumerate() {
        stmt.execute(params![
            entry_id,
            i64::try_from(idx).unwrap_or(i64::MAX),
            i64::try_from(seg.start_ms).unwrap_or(i64::MAX),
            i64::try_from(seg.end_ms).unwrap_or(i64::MAX),
            seg.text,
        ])?;
    }
    Ok(())
}

fn upsert_fts(
    tx: &Transaction<'_>,
    id: i64,
    title: Option<&str>,
    text: &str,
    tags: &[String],
) -> Result<(), NotesError> {
    tx.execute("DELETE FROM entries_fts WHERE rowid = ?1", params![id])?;
    let tags_joined = tags.join(" ");
    tx.execute(
        "INSERT INTO entries_fts (rowid, title, text, tags) VALUES (?1, ?2, ?3, ?4)",
        params![id, title.unwrap_or(""), text, tags_joined],
    )?;
    Ok(())
}

fn normalize_optional_text(input: Option<&str>) -> Option<String> {
    input
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

fn normalize_tags(tags: &[String]) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for raw in tags {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        if seen.insert(trimmed.to_lowercase()) {
            out.push(trimmed.to_owned());
        }
    }
    out
}

/// Converts arbitrary user search text into a safe FTS5 `MATCH` expression.
///
/// Splits on non-alphanumeric characters (matching SQLite's `unicode61`
/// tokenizer) and wraps every token as a quoted prefix query (`"tok"*`), so
/// punctuation and FTS5 operators cannot cause syntax errors.
fn build_fts_query(raw: &str) -> Option<String> {
    let terms: Vec<String> = raw
        .split(|c: char| !c.is_alphanumeric())
        .filter(|tok| !tok.is_empty())
        .map(|tok| format!("\"{tok}\"*"))
        .collect();
    if terms.is_empty() {
        None
    } else {
        Some(terms.join(" "))
    }
}
