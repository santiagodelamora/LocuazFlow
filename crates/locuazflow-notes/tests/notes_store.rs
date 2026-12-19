//! Integration tests for `locuazflow-notes`: CRUD, FTS5 search, retention,
//! schema migrations, `secure_delete` on disk, and exporters.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use locuazflow_core::Transcript;
use locuazflow_notes::export::{to_markdown, to_plain_text, to_srt, to_vtt, write_markdown};
use locuazflow_notes::{
    EntryKind, EntryUpdate, ListFilter, NewEntry, NotesError, NotesStore, Retention,
    SCHEMA_VERSION, Segment,
};

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_db_path(label: &str) -> PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir()
        .join(format!("locuazflow-notes-test-{}-{n}", std::process::id()))
        .join(format!("{label}.sqlite"))
}

fn cleanup_parent(path: &std::path::Path) {
    if let Some(dir) = path.parent() {
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn crud_round_trip_for_all_entry_kinds() {
    let mut store = NotesStore::open_in_memory().unwrap();
    assert_eq!(store.schema_version().unwrap(), SCHEMA_VERSION);

    let mut note = NewEntry::note(Some("  Ideas del proyecto  ".into()), "Primera idea.");
    note.created_at = Some(1_797_600_000);
    note.language = Some("es".into());
    note.model_id = Some("parakeet-tdt-0.6b-v3-int8".into());
    note.audio_seconds = Some(4.5);
    note.tags = vec![
        " trabajo ".into(),
        "Trabajo".into(),
        "".into(),
        "ideas".into(),
    ];
    note.pinned = true;

    let saved = store.insert(&note).unwrap();
    assert_eq!(saved.kind, EntryKind::Note);
    assert_eq!(saved.title.as_deref(), Some("Ideas del proyecto"));
    assert_eq!(saved.tags, vec!["trabajo", "ideas"]);
    assert!(saved.pinned);

    let fetched = store.get(saved.id).unwrap().unwrap();
    assert_eq!(fetched.id, saved.id);
    assert_eq!(fetched.title, saved.title);
    assert_eq!(fetched.text, "Primera idea.");
    assert_eq!(fetched.tags, vec!["ideas", "trabajo"]);
    assert_eq!(fetched.audio_seconds, Some(4.5));

    let recording = NewEntry::recording(
        Some("Reunión semanal".into()),
        vec![
            Segment {
                start_ms: 0,
                end_ms: 2_500,
                text: "Bienvenidos a la reunión.".into(),
            },
            Segment {
                start_ms: 2_500,
                end_ms: 6_100,
                text: "Revisamos la fase dos.".into(),
            },
        ],
    );
    let saved_rec = store.insert(&recording).unwrap();
    let fetched_rec = store.get(saved_rec.id).unwrap().unwrap();
    assert_eq!(fetched_rec.kind, EntryKind::Recording);
    assert_eq!(fetched_rec.segments.len(), 2);
    assert_eq!(
        fetched_rec.text,
        "Bienvenidos a la reunión.\nRevisamos la fase dos."
    );

    assert_eq!(store.list_tags().unwrap(), vec!["ideas", "trabajo"]);

    assert!(store.delete(saved.id).unwrap());
    assert!(!store.delete(saved.id).unwrap());
    assert!(store.get(saved.id).unwrap().is_none());
}

#[test]
fn update_insert_text_at_and_promote_to_note() {
    let mut store = NotesStore::open_in_memory().unwrap();

    let mut hist = NewEntry::history("¿Cómo estás?");
    hist.created_at = Some(1_000);
    let entry = store.insert(&hist).unwrap();

    // Insert inside multi-byte UTF-8 text (after "¿Cómo ").
    let after_insert = store.insert_text_at(entry.id, 6, "te ").unwrap();
    assert_eq!(after_insert.text, "¿Cómo te estás?");

    // Out-of-bounds offset appends cleanly to the end.
    let appended = store.insert_text_at(entry.id, 999, " Bien.").unwrap();
    assert_eq!(appended.text, "¿Cómo te estás? Bien.");

    // Promote history entry to a permanent note with a title.
    let promoted = store
        .promote_to_note(entry.id, Some("Saludo guardado"))
        .unwrap();
    assert_eq!(promoted.kind, EntryKind::Note);
    assert_eq!(promoted.title.as_deref(), Some("Saludo guardado"));

    // Update clears title and updates tags & pin state.
    let updated = store
        .update(
            entry.id,
            &EntryUpdate {
                title: Some(None),
                tags: Some(vec!["personal".into()]),
                pinned: Some(true),
                updated_at: Some(2_000),
                ..EntryUpdate::default()
            },
        )
        .unwrap();
    assert_eq!(updated.title, None);
    assert_eq!(updated.tags, vec!["personal"]);
    assert!(updated.pinned);
    assert_eq!(updated.created_at, 1_000);
    assert_eq!(updated.updated_at, 2_000);

    // Unknown IDs return NotFound.
    assert!(matches!(
        store.update(99_999, &EntryUpdate::default()),
        Err(NotesError::NotFound(99_999))
    ));
    assert!(matches!(
        store.promote_to_note(99_999, None),
        Err(NotesError::NotFound(99_999))
    ));
    assert!(matches!(
        store.set_pinned(99_999, true),
        Err(NotesError::NotFound(99_999))
    ));
}

#[test]
fn fts5_search_ignores_diacritics_case_and_handles_punctuation() {
    let mut store = NotesStore::open_in_memory().unwrap();

    let mut a = NewEntry::note(
        Some("Canción de otoño".into()),
        "El pingüino camina rápido por el árbol.",
    );
    a.tags = vec!["música".into()];
    a.created_at = Some(100);
    let a = store.insert(&a).unwrap();

    let mut b = NewEntry::history("Nota simple en espanol sin tildes.");
    b.created_at = Some(200);
    let b = store.insert(&b).unwrap();

    // Accent-insensitive and case-insensitive search (ADR 0004 example).
    let by_plain = store
        .list(&ListFilter {
            query: Some("cancion".into()),
            ..ListFilter::default()
        })
        .unwrap();
    assert_eq!(by_plain.len(), 1);
    assert_eq!(by_plain[0].id, a.id);

    let by_accent = store
        .list(&ListFilter {
            query: Some("ESPAÑOL".into()),
            ..ListFilter::default()
        })
        .unwrap();
    assert_eq!(by_accent.len(), 1);
    assert_eq!(by_accent[0].id, b.id);

    // Prefix search and tag search.
    let by_tag = store
        .list(&ListFilter {
            query: Some("musica".into()),
            ..ListFilter::default()
        })
        .unwrap();
    assert_eq!(by_tag.len(), 1);
    assert_eq!(by_tag[0].id, a.id);

    let by_prefix = store
        .list(&ListFilter {
            query: Some("pingu".into()),
            ..ListFilter::default()
        })
        .unwrap();
    assert_eq!(by_prefix.len(), 1);
    assert_eq!(by_prefix[0].id, a.id);

    // Special characters and FTS5 operators must not error.
    let weird = store
        .list(&ListFilter {
            query: Some("C++ (NOT OR) \"cancion\"???".into()),
            ..ListFilter::default()
        })
        .unwrap();
    assert!(weird.is_empty());

    let punctuation_only = store
        .list(&ListFilter {
            query: Some("??? --- !!!".into()),
            ..ListFilter::default()
        })
        .unwrap();
    assert!(punctuation_only.is_empty());

    // Updating text refreshes the FTS5 index.
    store
        .update(
            a.id,
            &EntryUpdate {
                text: Some("Texto completamente distinto sobre arquitectura.".into()),
                ..EntryUpdate::default()
            },
        )
        .unwrap();
    assert!(
        store
            .list(&ListFilter {
                query: Some("pinguino".into()),
                ..ListFilter::default()
            })
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        store
            .list(&ListFilter {
                query: Some("arquitectura".into()),
                ..ListFilter::default()
            })
            .unwrap()
            .len(),
        1
    );

    // Deleting removes the row from FTS5 as well.
    store.delete(a.id).unwrap();
    assert!(
        store
            .list(&ListFilter {
                query: Some("arquitectura".into()),
                ..ListFilter::default()
            })
            .unwrap()
            .is_empty()
    );
}

#[test]
fn list_filters_by_kind_tag_pinned_and_pagination() {
    let mut store = NotesStore::open_in_memory().unwrap();

    let mut n1 = NewEntry::note(Some("Uno".into()), "Primero");
    n1.created_at = Some(100);
    n1.tags = vec!["rust".into()];
    let n1 = store.insert(&n1).unwrap();

    let mut n2 = NewEntry::note(Some("Dos".into()), "Segundo");
    n2.created_at = Some(200);
    n2.pinned = true;
    n2.tags = vec!["rust".into(), "audio".into()];
    let n2 = store.insert(&n2).unwrap();

    let mut h1 = NewEntry::history("Dictado reciente");
    h1.created_at = Some(300);
    let h1 = store.insert(&h1).unwrap();

    // Pinned entries always come before unpinned ones, then newest first.
    let all = store.list(&ListFilter::default()).unwrap();
    let ids: Vec<i64> = all.iter().map(|e| e.id).collect();
    assert_eq!(ids, vec![n2.id, h1.id, n1.id]);

    let only_notes = store
        .list(&ListFilter {
            kind: Some(EntryKind::Note),
            ..ListFilter::default()
        })
        .unwrap();
    assert_eq!(only_notes.len(), 2);

    let by_tag = store
        .list(&ListFilter {
            tag: Some("RUST".into()),
            ..ListFilter::default()
        })
        .unwrap();
    assert_eq!(by_tag.len(), 2);

    let pinned = store
        .list(&ListFilter {
            pinned_only: true,
            ..ListFilter::default()
        })
        .unwrap();
    assert_eq!(pinned.len(), 1);
    assert_eq!(pinned[0].id, n2.id);

    let paged = store
        .list(&ListFilter {
            limit: Some(1),
            offset: 1,
            ..ListFilter::default()
        })
        .unwrap();
    assert_eq!(paged.len(), 1);
    assert_eq!(paged[0].id, h1.id);
}

#[test]
fn automatic_history_respects_pause_retention_and_clear() {
    let mut store = NotesStore::open_in_memory().unwrap();

    let transcript = Transcript {
        text: "Hola mundo desde el micrófono.".into(),
        language: Some("es".into()),
        audio_seconds: 2.4,
        processing_seconds: 0.1,
    };

    // Paused or Off writes nothing.
    assert!(
        store
            .record_dictation(
                &transcript,
                Some("parakeet-tdt-0.6b-v3-int8"),
                Retention::Days30,
                true
            )
            .unwrap()
            .is_none()
    );
    assert!(
        store
            .record_dictation(
                &transcript,
                Some("parakeet-tdt-0.6b-v3-int8"),
                Retention::Off,
                false
            )
            .unwrap()
            .is_none()
    );

    // Whitespace-only transcript is ignored.
    let blank = Transcript {
        text: "   \n ".into(),
        ..transcript.clone()
    };
    assert!(
        store
            .record_dictation(&blank, None, Retention::Days30, false)
            .unwrap()
            .is_none()
    );

    // Enabled + unpaused stores history.
    let saved = store
        .record_dictation(
            &transcript,
            Some("parakeet-tdt-0.6b-v3-int8"),
            Retention::default(),
            false,
        )
        .unwrap()
        .unwrap();
    assert_eq!(saved.kind, EntryKind::History);
    assert_eq!(saved.language.as_deref(), Some("es"));
    assert_eq!(saved.model_id.as_deref(), Some("parakeet-tdt-0.6b-v3-int8"));
    assert_eq!(saved.audio_seconds, Some(2.4));

    // Prune test with explicit timestamps.
    let now = 100 * 86_400;
    let mut old_history = NewEntry::history("Dictado de hace 40 días");
    old_history.created_at = Some(now - 40 * 86_400);
    let old_history = store.insert(&old_history).unwrap();

    let mut mid_history = NewEntry::history("Dictado de hace 10 días");
    mid_history.created_at = Some(now - 10 * 86_400);
    let mid_history = store.insert(&mid_history).unwrap();

    let mut old_note = NewEntry::note(Some("Antigua".into()), "Esta nota no debe borrarse.");
    old_note.created_at = Some(now - 400 * 86_400);
    let old_note = store.insert(&old_note).unwrap();

    // Forever and Off prune nothing.
    assert_eq!(store.prune_history(Retention::Forever, now).unwrap(), 0);
    assert_eq!(store.prune_history(Retention::Off, now).unwrap(), 0);

    // 30-day retention deletes the 40-day-old history entry only.
    assert_eq!(store.prune_history(Retention::Days30, now).unwrap(), 1);
    assert!(store.get(old_history.id).unwrap().is_none());
    assert!(store.get(mid_history.id).unwrap().is_some());
    assert!(store.get(old_note.id).unwrap().is_some());

    // 7-day retention deletes the 10-day-old history entry, still keeping the note.
    assert_eq!(store.prune_history(Retention::Days7, now).unwrap(), 1);
    assert!(store.get(mid_history.id).unwrap().is_none());
    assert!(store.get(old_note.id).unwrap().is_some());

    // Clear history removes remaining history entries, never notes.
    let cleared = store.clear_history().unwrap();
    assert_eq!(cleared, 1); // `saved` from record_dictation
    assert!(store.get(old_note.id).unwrap().is_some());
}

#[test]
fn persistence_migrations_and_secure_delete_on_disk() {
    let path = temp_db_path("privacy");
    let secret = "SECRETO_CONFIDENCIAL_LOCUAZFLOW_987654321";

    {
        let mut store = NotesStore::open(&path).unwrap();
        let inserted = store.insert(&NewEntry::note(None, secret)).unwrap();
        assert_eq!(store.schema_version().unwrap(), SCHEMA_VERSION);
        assert!(store.delete(inserted.id).unwrap());
    }

    // Reopening is idempotent and leaves the database clean.
    {
        let store = NotesStore::open(&path).unwrap();
        assert!(store.list(&ListFilter::default()).unwrap().is_empty());
    }

    // Because `secure_delete = ON` and `journal_mode = DELETE`, the deleted
    // secret must not linger in the raw SQLite file bytes on disk.
    let bytes = std::fs::read(&path).unwrap();
    assert!(
        !bytes.windows(secret.len()).any(|w| w == secret.as_bytes()),
        "deleted note content lingered in notes.sqlite"
    );

    // A future schema version must be rejected cleanly.
    {
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.pragma_update(None, "user_version", SCHEMA_VERSION + 1)
            .unwrap();
    }
    assert!(matches!(
        NotesStore::open(&path),
        Err(NotesError::UnsupportedSchema { found, supported })
            if found == SCHEMA_VERSION + 1 && supported == SCHEMA_VERSION
    ));

    cleanup_parent(&path);
}

#[test]
fn exports_markdown_plain_text_srt_and_vtt() {
    let mut store = NotesStore::open_in_memory().unwrap();

    let mut note = NewEntry::note(
        Some("Resumen: reunión \"Q4\"".into()),
        "Acordamos lanzar la versión 1.0.",
    );
    note.created_at = Some(1_797_613_812); // 2026-12-18T17:10:12Z
    note.language = Some("es".into());
    note.model_id = Some("parakeet-tdt-0.6b-v3-int8".into());
    note.audio_seconds = Some(12.5);
    note.tags = vec!["proyecto".into(), "fase:2".into()];
    note.pinned = true;

    let entry = store.insert(&note).unwrap();
    let md = to_markdown(&entry);
    assert!(md.starts_with("---\n"));
    assert!(md.contains("title: \"Resumen: reunión \\\"Q4\\\"\"\n"));
    assert!(md.contains("kind: note\n"));
    assert!(md.contains("created: 2026-12-18T17:10:12Z\n"));
    assert!(md.contains("language: es\n"));
    assert!(md.contains("model: parakeet-tdt-0.6b-v3-int8\n"));
    assert!(md.contains("audio_seconds: 12.50\n"));
    assert!(md.contains("  - proyecto\n"));
    assert!(md.contains("  - \"fase:2\"\n"));
    assert!(md.contains("pinned: true\n"));
    assert!(md.contains("# Resumen: reunión \"Q4\"\n\nAcordamos lanzar la versión 1.0.\n"));

    let plain = to_plain_text(&entry);
    assert_eq!(
        plain,
        "Resumen: reunión \"Q4\"\n\nAcordamos lanzar la versión 1.0.\n"
    );

    // File export helper.
    let export_path = temp_db_path("export").with_extension("md");
    write_markdown(&entry, &export_path).unwrap();
    assert_eq!(std::fs::read_to_string(&export_path).unwrap(), md);
    cleanup_parent(&export_path);

    // Recording SRT / WebVTT export.
    let rec = store
        .insert(&NewEntry::recording(
            Some("Clase 1".into()),
            vec![
                Segment {
                    start_ms: 0,
                    end_ms: 2_340,
                    text: "Hola a todos.".into(),
                },
                Segment {
                    start_ms: 2_500,
                    end_ms: 65_000,
                    text: "Hoy vemos SQLite FTS5.".into(),
                },
            ],
        ))
        .unwrap();

    let srt = to_srt(&rec);
    assert_eq!(
        srt,
        "1\n00:00:00,000 --> 00:00:02,340\nHola a todos.\n\n\
         2\n00:00:02,500 --> 00:01:05,000\nHoy vemos SQLite FTS5.\n"
    );

    let vtt = to_vtt(&rec);
    assert_eq!(
        vtt,
        "WEBVTT\n\n00:00:00.000 --> 00:00:02.340\nHola a todos.\n\n\
         00:00:02.500 --> 00:01:05.000\nHoy vemos SQLite FTS5.\n"
    );

    let rec_md = to_markdown(&rec);
    assert!(rec_md.contains("- **[00:00:00.000]** Hola a todos.\n"));
    assert!(rec_md.contains("- **[00:00:02.500]** Hoy vemos SQLite FTS5.\n"));
}

#[test]
fn retention_round_trips_through_toml() {
    #[derive(Debug, PartialEq, serde::Serialize, serde::Deserialize)]
    struct Wrapper {
        retention: Retention,
    }

    assert_eq!(Retention::default(), Retention::Days30);

    for (retention, expected) in [
        (Retention::Off, "off"),
        (Retention::Days7, "7-days"),
        (Retention::Days30, "30-days"),
        (Retention::Forever, "forever"),
    ] {
        let encoded = toml::to_string(&Wrapper { retention }).unwrap();
        assert_eq!(encoded.trim(), format!("retention = \"{expected}\""));
        let decoded: Wrapper = toml::from_str(&encoded).unwrap();
        assert_eq!(decoded.retention, retention);
    }
}
