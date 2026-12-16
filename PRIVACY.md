# Privacy

[Leer en español](PRIVACY.es.md)

LocuazFlow is built so that your voice and your text stay on your device.

## What the apps do

- Record audio only while you are dictating, keep it in memory and discard
  it after transcription. Nothing is written to disk unless you explicitly
  save a recording (for example with `locuazflow record`).
- Run the speech model locally, on your CPU or GPU.
- Store settings locally.

## What the apps never do

- Send audio, text, usage data, crash reports or identifiers anywhere.
- Check for updates, load remote configuration or show ads.

## The one network connection

Downloading a model. It only happens when you start it, from the URL listed
in [`models/catalog.toml`](models/catalog.toml), and the file is checked
against the SHA-256 in that catalog before use. You can also download models
yourself and point the app at them; then the apps make no connection at all.

(The phase-0 prototype has no download code at all: you download models by
hand.)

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
