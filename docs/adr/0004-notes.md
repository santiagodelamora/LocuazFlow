# 0004 — Notes: a local notetaker for transcriptions

[Leer en español](0004-notes.es.md)

- Status: Accepted
- Date: 2026-12-17

## Context

Today a dictation is pasted into another app and then forgotten: if the
paste lands in the wrong window, or you want the text again tomorrow, it is
gone. We also want LocuazFlow to work as a voice notetaker on its own, for
ideas, long notes and recordings such as meetings or classes. The mobile
app was already planned as a voice-notes app (phase 3), so the same feature
should serve desktop and mobile.

## Decision

Add a **Notes** section to the desktop and mobile apps, backed by a new
crate, `locuazflow-notes`, that both apps share. It has no UI and no network
access, like the rest of the core.

It stores three kinds of entries:

| Kind | Created by | Kept |
|---|---|---|
| Dictation history | Every shortcut or keyboard dictation, automatically | Until the retention period ends (setting: off, 7 days, 30 days, forever; on by default with 30 days) |
| Note | Dictating inside the Notes section, or promoting a history entry | Until you delete it |
| Recording | A long session (meeting, class) split into timestamped segments | Until you delete it |

What you can do with them:

- **Search** all text instantly, ignoring accents and case
  ("canción" finds "cancion").
- **Edit** a note, give it a title and tags, pin it, and keep dictating into
  it (new text is appended where the cursor is).
- **Copy, share or export** to Markdown (with date, language and model in
  the front matter) or plain text; recordings also export to SRT/VTT
  subtitles.
- **Pause history** for a moment, or turn it off entirely.

Storage (chosen by the maintainer on 2026-12-17): one SQLite file,
`notes.sqlite`, in the app's private data directory, through `rusqlite` with
its bundled SQLite (MIT; SQLite is public domain). Full-text search uses
SQLite's FTS5 with the `unicode61 remove_diacritics 2` tokenizer. The
schema has numbered migrations embedded in the binary. `secure_delete` is
on, so deleted notes do not linger in the file.

Each entry records: id, kind, title, text, created and updated times,
language, model id, audio length, tags, pinned flag and, for recordings,
segments (start, end, text). It does **not** record which app the text was
pasted into.

Audio is not kept by default. A recording can opt in to keeping its audio,
so it can be transcribed again later with a better model.

## Phases

- **Phase 2 (desktop 1.0):** the crate, dictation history, notes, search,
  editing, export to Markdown and text, and a Notes tab in the desktop app.
- **Phases 3 and 4 (Android, iOS):** the Notes section becomes the main
  screen of the mobile app; export through the system share sheet.
  Keyboard dictations are saved to history too.
- **Phase 5 (extras):** long recordings with live segments and SRT/VTT
  export, keeping audio for re-transcription, an optional passphrase
  (for example SQLCipher; decided to wait until this phase), optional summaries with a local LLM, and research
  into speaker labels (diarization).

## Out of scope

- Cloud sync and accounts. You can export notes, or later point exports at a
  folder that you sync yourself (for example with Syncthing).
- Importing notes from other apps.

## Consequences

- The apps now write user text to disk. PRIVACY.md must say what is stored,
  where, and how to delete it, before this ships.
- Encryption at rest relies on the operating system (BitLocker, FileVault,
  LUKS, Android file-based encryption, iOS Data Protection) until the
  optional passphrase arrives.
- `rusqlite` with bundled SQLite compiles C code and adds roughly 1 MB to
  each binary. It builds for Android and iOS, and its licences are already
  allowed by `deny.toml`.
- Schema changes need migrations and tests, because user data must survive
  every update.
