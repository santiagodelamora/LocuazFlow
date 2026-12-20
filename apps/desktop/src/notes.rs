//! Desktop helpers for the Notes tab: formatting list rows, parsing tags,
//! appending voice dictation into an existing note, and exporting files.

use std::path::PathBuf;

use locuazflow_notes::export::{to_markdown, to_plain_text};
use locuazflow_notes::time::format_iso8601_utc;
use locuazflow_notes::{Entry, EntryKind, NotesError};

/// Target format when exporting a note to disk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportFormat {
    /// Markdown with YAML front matter (`.md`).
    Markdown,
    /// Plain UTF-8 text (`.txt`).
    PlainText,
}

/// Formats a UTC Unix timestamp as `YYYY-MM-DD HH:MM UTC`.
pub fn format_short_date(unix_seconds: i64) -> String {
    let iso = format_iso8601_utc(unix_seconds);
    // `YYYY-MM-DDTHH:MM:SSZ` -> `YYYY-MM-DD HH:MM`
    let date = iso.get(0..10).unwrap_or(&iso);
    let hm = iso.get(11..16).unwrap_or("");
    if hm.is_empty() {
        date.to_owned()
    } else {
        format!("{date} {hm} UTC")
    }
}

/// Human-readable label for an [`EntryKind`] in the desktop UI.
pub fn kind_label(kind: EntryKind) -> &'static str {
    match kind {
        EntryKind::History => "Historial",
        EntryKind::Note => "Nota",
        EntryKind::Recording => "Grabación",
    }
}

/// Headline shown in the notes list: the entry's title, or a truncated preview
/// of its first non-empty line.
pub fn row_title(entry: &Entry) -> String {
    if let Some(title) = entry
        .title
        .as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty())
    {
        return truncate_chars(title, 48);
    }
    let first_line = entry
        .text
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty());
    match first_line {
        Some(line) => truncate_chars(line, 48),
        None => "Sin título".to_owned(),
    }
}

/// Compact metadata line shown under each item in the notes list.
pub fn row_meta(entry: &Entry) -> String {
    let mut parts = vec![
        kind_label(entry.kind).to_owned(),
        format_short_date(entry.created_at),
    ];
    if !entry.tags.is_empty() {
        parts.push(entry.tags.join(", "));
    }
    parts.join(" · ")
}

/// Detailed metadata line shown above the note editor.
pub fn entry_details(entry: &Entry) -> String {
    let mut parts = vec![
        kind_label(entry.kind).to_owned(),
        format_short_date(entry.created_at),
    ];
    if let Some(lang) = entry.language.as_deref().filter(|l| !l.is_empty()) {
        parts.push(lang.to_owned());
    }
    if let Some(model) = entry.model_id.as_deref().filter(|m| !m.is_empty()) {
        parts.push(model.to_owned());
    }
    if let Some(secs) = entry.audio_seconds.filter(|&s| s > 0.0) {
        parts.push(format!("{secs:.1} s"));
    }
    parts.join(" · ")
}

/// Parses comma-separated tags from the editor field.
pub fn parse_tags(raw: &str) -> Vec<String> {
    raw.split(',')
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Formats tags as a comma-separated string for the editor field.
pub fn format_tags(tags: &[String]) -> String {
    tags.join(", ")
}

/// Appends newly dictated text to an existing note body with sensible spacing.
pub fn append_dictation(existing: &str, addition: &str) -> String {
    let addition = addition.trim();
    if addition.is_empty() {
        return existing.to_owned();
    }
    if existing.trim().is_empty() {
        return addition.to_owned();
    }
    if existing.ends_with([' ', '\n', '\t']) {
        format!("{existing}{addition}")
    } else {
        format!("{existing} {addition}")
    }
}

/// Folder where manual note exports are written (`Documents/LocuazFlow`,
/// falling back to `<data_dir>/exports` or `./exports`).
pub fn export_dir() -> PathBuf {
    let home = std::env::var_os("HOME")
        .filter(|v| !v.is_empty())
        .or_else(|| std::env::var_os("USERPROFILE").filter(|v| !v.is_empty()))
        .map(PathBuf::from)
        .filter(|p| p.is_absolute());
    if let Some(home) = home {
        return home.join("Documents").join("LocuazFlow");
    }
    locuazflow_core::paths::data_dir()
        .map(|d| d.join("exports"))
        .unwrap_or_else(|| PathBuf::from("exports"))
}

/// Exports `entry` into [`export_dir`] and returns the written file path.
pub fn export_entry(entry: &Entry, format: ExportFormat) -> Result<PathBuf, NotesError> {
    export_entry_to(entry, format, &export_dir())
}

/// Exports `entry` into `dir` with a safe, unique file name.
pub fn export_entry_to(
    entry: &Entry,
    format: ExportFormat,
    dir: &std::path::Path,
) -> Result<PathBuf, NotesError> {
    std::fs::create_dir_all(dir)?;
    let (ext, content) = match format {
        ExportFormat::Markdown => ("md", to_markdown(entry)),
        ExportFormat::PlainText => ("txt", to_plain_text(entry)),
    };
    let path = dir.join(export_filename(entry, ext));
    std::fs::write(&path, content)?;
    Ok(path)
}

/// Builds a portable filename `YYYY-MM-DD-<id>-<slug>.<ext>`.
pub fn export_filename(entry: &Entry, ext: &str) -> String {
    let iso = format_iso8601_utc(entry.created_at);
    let date = iso.get(0..10).unwrap_or("note");
    let source = entry
        .title
        .as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .or_else(|| entry.text.lines().map(str::trim).find(|l| !l.is_empty()))
        .unwrap_or("nota");
    let slug = slugify(source, 36);
    if slug.is_empty() {
        format!("{date}-{}.{ext}", entry.id)
    } else {
        format!("{date}-{}-{slug}.{ext}", entry.id)
    }
}

fn slugify(s: &str, max_len: usize) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for ch in s.chars() {
        let lower = ch.to_ascii_lowercase();
        if lower.is_ascii_alphanumeric() {
            out.push(lower);
            prev_dash = false;
        } else if ch.is_alphabetic() {
            // Map common Spanish accented letters to ASCII for portable names.
            let mapped = match ch.to_lowercase().next() {
                Some('á' | 'à' | 'ä' | 'â') => Some('a'),
                Some('é' | 'è' | 'ë' | 'ê') => Some('e'),
                Some('í' | 'ì' | 'ï' | 'î') => Some('i'),
                Some('ó' | 'ò' | 'ö' | 'ô') => Some('o'),
                Some('ú' | 'ù' | 'ü' | 'û') => Some('u'),
                Some('ñ') => Some('n'),
                _ => None,
            };
            if let Some(m) = mapped {
                out.push(m);
                prev_dash = false;
            }
        } else if !out.is_empty() && !prev_dash {
            out.push('-');
            prev_dash = true;
        }
        if out.len() >= max_len {
            break;
        }
    }
    out.trim_matches('-').to_owned()
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    let mut chars = s.chars();
    let prefix: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{prefix}…")
    } else {
        prefix
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_entry() -> Entry {
        Entry {
            id: 7,
            kind: EntryKind::Note,
            title: Some("Reunión: diseño & plan".into()),
            text: "Primera línea de texto.".into(),
            created_at: 1_797_613_812,
            updated_at: 1_797_613_812,
            language: Some("es".into()),
            model_id: Some("parakeet-tdt-0.6b-v3-int8".into()),
            audio_seconds: Some(3.5),
            tags: vec!["trabajo".into(), "ideas".into()],
            pinned: false,
            segments: Vec::new(),
        }
    }

    #[test]
    fn parses_and_formats_tags() {
        assert_eq!(
            parse_tags(" trabajo, , ideas ,  proyecto "),
            vec!["trabajo", "ideas", "proyecto"]
        );
        assert_eq!(format_tags(&["a".into(), "b".into()]), "a, b");
    }

    #[test]
    fn appends_dictation_with_clean_spacing() {
        assert_eq!(append_dictation("", "Hola."), "Hola.");
        assert_eq!(append_dictation("Hola.", "Mundo."), "Hola. Mundo.");
        assert_eq!(append_dictation("Hola.\n", "Mundo."), "Hola.\nMundo.");
        assert_eq!(append_dictation("Hola. ", "Mundo."), "Hola. Mundo.");
    }

    #[test]
    fn generates_portable_export_filenames() {
        let entry = sample_entry();
        assert_eq!(
            export_filename(&entry, "md"),
            "2026-12-18-7-reunion-diseno-plan.md"
        );
    }

    #[test]
    fn exports_markdown_and_plain_text_to_disk() {
        let entry = sample_entry();
        let dir = std::env::temp_dir().join(format!("locuazflow-export-{}", std::process::id()));
        let md_path = export_entry_to(&entry, ExportFormat::Markdown, &dir).unwrap();
        let txt_path = export_entry_to(&entry, ExportFormat::PlainText, &dir).unwrap();
        assert!(
            std::fs::read_to_string(&md_path)
                .unwrap()
                .contains("kind: note")
        );
        assert!(
            std::fs::read_to_string(&txt_path)
                .unwrap()
                .contains("Primera línea de texto.")
        );
        let _ = std::fs::remove_dir_all(dir);
    }
}
