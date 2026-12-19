//! Exporting entries to Markdown, plain text and subtitles (SRT / WebVTT).
//!
//! All exporters are pure functions: they produce strings in memory and never
//! touch the network or the file system unless the caller asks to write a
//! file.

use std::fmt::Write;
use std::path::Path;

use crate::time::{format_iso8601_utc, format_subtitle_time};
use crate::{Entry, EntryKind, NotesError};

/// Exports `entry` as Markdown with YAML front matter containing metadata
/// (date, kind, language, model, tags and duration when present).
pub fn to_markdown(entry: &Entry) -> String {
    let mut out = String::new();
    out.push_str("---\n");
    if let Some(title) = entry.title.as_deref().filter(|t| !t.is_empty()) {
        let _ = writeln!(out, "title: {}", yaml_quote(title));
    }
    let _ = writeln!(out, "kind: {}", entry.kind.as_str());
    let _ = writeln!(out, "created: {}", format_iso8601_utc(entry.created_at));
    if entry.updated_at != entry.created_at {
        let _ = writeln!(out, "updated: {}", format_iso8601_utc(entry.updated_at));
    }
    if let Some(lang) = entry.language.as_deref().filter(|l| !l.is_empty()) {
        let _ = writeln!(out, "language: {}", yaml_quote(lang));
    }
    if let Some(model) = entry.model_id.as_deref().filter(|m| !m.is_empty()) {
        let _ = writeln!(out, "model: {}", yaml_quote(model));
    }
    if let Some(secs) = entry.audio_seconds {
        let _ = writeln!(out, "audio_seconds: {secs:.2}");
    }
    if !entry.tags.is_empty() {
        out.push_str("tags:\n");
        for tag in &entry.tags {
            let _ = writeln!(out, "  - {}", yaml_quote(tag));
        }
    }
    if entry.pinned {
        out.push_str("pinned: true\n");
    }
    out.push_str("---\n\n");

    if let Some(title) = entry.title.as_deref().filter(|t| !t.is_empty()) {
        let _ = writeln!(out, "# {title}\n");
    }

    if entry.kind == EntryKind::Recording && !entry.segments.is_empty() {
        for segment in &entry.segments {
            let start = format_subtitle_time(segment.start_ms, '.');
            let _ = writeln!(out, "- **[{start}]** {}", segment.text);
        }
    } else if !entry.text.is_empty() {
        out.push_str(&entry.text);
        if !entry.text.ends_with('\n') {
            out.push('\n');
        }
    }

    out
}

/// Exports `entry` as plain text (title if present, followed by the body).
pub fn to_plain_text(entry: &Entry) -> String {
    let mut out = String::new();
    if let Some(title) = entry.title.as_deref().filter(|t| !t.is_empty()) {
        out.push_str(title);
        if !entry.text.is_empty() {
            out.push_str("\n\n");
        }
    }
    out.push_str(&entry.text);
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    out
}

/// Exports `entry`'s timestamped segments in SubRip (`.srt`) format.
///
/// Returns an empty string when `entry` has no segments.
pub fn to_srt(entry: &Entry) -> String {
    let mut out = String::new();
    for (idx, seg) in entry.segments.iter().enumerate() {
        if idx > 0 {
            out.push('\n');
        }
        let start = format_subtitle_time(seg.start_ms, ',');
        let end = format_subtitle_time(seg.end_ms, ',');
        let _ = writeln!(out, "{}", idx + 1);
        let _ = writeln!(out, "{start} --> {end}");
        let _ = writeln!(out, "{}", seg.text);
    }
    out
}

/// Exports `entry`'s timestamped segments in WebVTT (`.vtt`) format.
pub fn to_vtt(entry: &Entry) -> String {
    let mut out = String::from("WEBVTT\n");
    for seg in &entry.segments {
        let start = format_subtitle_time(seg.start_ms, '.');
        let end = format_subtitle_time(seg.end_ms, '.');
        out.push('\n');
        let _ = writeln!(out, "{start} --> {end}");
        let _ = writeln!(out, "{}", seg.text);
    }
    out
}

/// Writes `entry` to `path` as Markdown, creating parent directories if
/// needed.
///
/// # Errors
///
/// Returns [`NotesError::Io`] if the file cannot be written.
pub fn write_markdown(entry: &Entry, path: impl AsRef<Path>) -> Result<(), NotesError> {
    let path = path.as_ref();
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, to_markdown(entry))?;
    Ok(())
}

/// Double-quotes a YAML scalar when it contains characters that could be
/// misinterpreted by a YAML parser.
fn yaml_quote(s: &str) -> String {
    let needs_quotes = s.is_empty()
        || s.starts_with(' ')
        || s.ends_with(' ')
        || matches!(
            s,
            "true" | "false" | "null" | "yes" | "no" | "on" | "off" | "~"
        )
        || s.chars().any(|c| {
            matches!(
                c,
                ':' | '#'
                    | '['
                    | ']'
                    | '{'
                    | '}'
                    | ','
                    | '&'
                    | '*'
                    | '?'
                    | '|'
                    | '>'
                    | '\''
                    | '"'
                    | '%'
                    | '@'
                    | '`'
                    | '\n'
                    | '\r'
                    | '\t'
            )
        });
    if !needs_quotes {
        return s.to_owned();
    }
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}
