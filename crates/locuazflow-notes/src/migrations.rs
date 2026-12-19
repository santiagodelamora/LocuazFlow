//! Embedded, numbered SQLite schema migrations.
//!
//! Schema changes must append a new [`Migration`] rather than editing an
//! existing one so user databases survive every update cleanly.

use rusqlite::Connection;

use crate::NotesError;

/// Latest schema version supported by this crate.
pub const SCHEMA_VERSION: u32 = 1;

struct Migration {
    version: u32,
    sql: &'static str,
}

const MIGRATIONS: &[Migration] = &[Migration {
    version: 1,
    sql: r#"
CREATE TABLE entries (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    kind TEXT NOT NULL CHECK (kind IN ('history', 'note', 'recording')),
    title TEXT,
    text TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    language TEXT,
    model_id TEXT,
    audio_seconds REAL,
    pinned INTEGER NOT NULL DEFAULT 0 CHECK (pinned IN (0, 1))
);

CREATE INDEX idx_entries_kind_created
    ON entries (kind, created_at DESC, id DESC);

CREATE INDEX idx_entries_pinned_created
    ON entries (pinned DESC, created_at DESC, id DESC);

CREATE TABLE entry_tags (
    entry_id INTEGER NOT NULL REFERENCES entries(id) ON DELETE CASCADE,
    tag TEXT NOT NULL,
    PRIMARY KEY (entry_id, tag)
);

CREATE INDEX idx_entry_tags_tag
    ON entry_tags (tag);

CREATE TABLE entry_segments (
    entry_id INTEGER NOT NULL REFERENCES entries(id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    start_ms INTEGER NOT NULL,
    end_ms INTEGER NOT NULL,
    text TEXT NOT NULL,
    PRIMARY KEY (entry_id, position)
);

CREATE VIRTUAL TABLE entries_fts USING fts5(
    title,
    text,
    tags,
    tokenize = 'unicode61 remove_diacritics 2'
);
"#,
}];

/// Reads SQLite's `PRAGMA user_version`.
pub(crate) fn current_version(conn: &Connection) -> Result<u32, NotesError> {
    let version: u32 = conn.pragma_query_value(None, "user_version", |row| row.get(0))?;
    Ok(version)
}

/// Applies every pending migration inside a transaction.
pub(crate) fn migrate(conn: &mut Connection) -> Result<(), NotesError> {
    let found = current_version(conn)?;
    if found > SCHEMA_VERSION {
        return Err(NotesError::UnsupportedSchema {
            found,
            supported: SCHEMA_VERSION,
        });
    }
    if found == SCHEMA_VERSION {
        return Ok(());
    }

    for migration in MIGRATIONS {
        if migration.version > found {
            let tx = conn.transaction()?;
            tx.execute_batch(migration.sql)?;
            tx.pragma_update(None, "user_version", migration.version)?;
            tx.commit()?;
        }
    }
    Ok(())
}
