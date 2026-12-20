# Privacy

[Leer en español](PRIVACY.es.md)

LocuazFlow is built so that your voice and your text stay on your device.

## What the apps do

- Record audio only while you are dictating, keep it in memory and discard
  it after transcription. No audio is written to disk unless you explicitly
  save a recording (for example with `locuazflow record`).
- Run the speech model locally, on your CPU or GPU.
- Store settings locally.
- On desktop, keep your dictation history and notes locally in the **Notes**
  tab (see below).

## Notes and dictation history

The desktop app stores dictation history and notes locally on your device
([ADR 0004](docs/adr/0004-notes.md); mobile integration is planned for phases
3 and 4):

- **What is stored:** transcribed text, optional title and tags, timestamps,
  language code, model identifier, audio duration, and pinned status. It
  **never** records which application received pasted text, and it does not
  keep audio.
- **Where it is stored:** a single local SQLite file, `notes.sqlite`, in the
  app's private data directory:
  - Windows: `%LOCALAPPDATA%\LocuazFlow\notes.sqlite`
  - macOS: `~/Library/Application Support/LocuazFlow/notes.sqlite`
  - Linux: `$XDG_DATA_HOME/locuazflow/notes.sqlite` (`~/.local/share/locuazflow/notes.sqlite`)
  - Manual exports (`.md` or `.txt`) are only written when you click Export,
    to `Documents/LocuazFlow/`.
- **How long it is kept:** automatic dictation history is enabled by default
  with **30-day retention** and expired entries are pruned automatically. You
  can change the retention period in **Settings** (Off, 7 days, 30 days, or
  Forever) or pause history temporarily in the **Notes** tab. Saved notes are
  kept until you delete them.
- **How to delete it:** delete individual entries in the **Notes** tab, click
  **Clear history** in **Settings**, or delete `notes.sqlite` directly.
  SQLite's `secure_delete` pragma is enabled (with `DELETE` journal mode) so
  deleted entries do not linger in the database file.
- **Encryption at rest:** relies on your operating system's disk encryption
  (BitLocker, FileVault, LUKS) until an optional passphrase arrives in phase 5.
  Nothing ever leaves the device unless you export it yourself.

## What the apps never do

- Send audio, text, usage data, crash reports or identifiers anywhere.
- Check for updates, load remote configuration or show ads.

## The one network connection

Downloading a model. It only happens when you start it, from the URL listed
in [`models/catalog.toml`](models/catalog.toml), and the file is checked
against the SHA-256 in that catalog before use. You can also download models
yourself and point the app at them; then the apps make no connection at all.

The download code lives behind the `download` Cargo feature of
`locuazflow-models`. It sends a plain HTTPS `GET` with the user agent
`LocuazFlow` and nothing else: no identifiers, no cookies. It uses your
operating system's certificate store (on Android, Mozilla's root
certificates built into the app) and honours the `HTTPS_PROXY` environment
variable. A build without the feature (for example
`cargo build -p locuazflow-cli --no-default-features --features sherpa`)
contains no network code at all.

## How to verify

- Read the code: network code may only live in `crates/locuazflow-models`.
- CI runs `cargo deny`, which rejects known telemetry and crash-reporting
  crates (see `deny.toml`).
- Run the app with networking blocked (for example `unshare -n` on Linux, or
  Little Snitch / a firewall rule elsewhere) and confirm dictation still works.
- On Android, the offline build variant will ship without the `INTERNET`
  permission.

If you find anything that contradicts this document, please report it as a
security issue (see [SECURITY.md](SECURITY.md)).
