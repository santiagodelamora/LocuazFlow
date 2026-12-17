# Privacy

[Leer en español](PRIVACY.es.md)

LocuazFlow is built so that your voice and your text stay on your device.

## What the apps do

- Record audio only while you are dictating, keep it in memory and discard
  it after transcription. Nothing is written to disk unless you explicitly
  save a recording (for example with `locuazflow record`).
- Run the speech model locally, on your CPU or GPU.
- Store settings locally.

## Planned: Notes

The planned Notes section ([ADR 0004](docs/adr/0004-notes.md)) will be the
first feature that keeps your text on disk: a dictation history, your notes
and recordings, in a file inside the app's private data directory. Before it
ships, this document will say exactly what is stored, for how long, and how
to delete it. The plan already commits to: history that is on by default
but that you can pause or turn off, a retention period you choose (30 days
by default), no record of which app received
the text, no audio kept unless you ask for it, and no copy leaving the
device except the exports you make yourself.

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
