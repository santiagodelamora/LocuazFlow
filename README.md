# LocuazFlow

**Voice dictation that never leaves your device.** LocuazFlow turns speech
into text on your own computer or phone, with open AI models and no cloud,
no account and no telemetry. It is written in Rust and licensed under the
GPL-3.0-or-later.

[Leer en español](README.es.md)

> **Status: phase 0 (foundations).** Nothing here is ready for daily use
> yet. The command-line prototype already transcribes Spanish and English
> locally, and the desktop app is a skeleton. See the [roadmap](#roadmap).

![LocuazFlow desktop skeleton transcribing Spanish offline](docs/images/desktop-phase0.png)

## Why

Most dictation tools send your voice to a server. LocuazFlow keeps the
microphone, the model and the text on the device:

- **100% local.** Audio is processed on the device. The only network access
  the apps will ever make is a model download that you start, from a URL
  shown in the app and checked against a SHA-256 hash.
- **No telemetry.** No analytics, no crash reporting, no third-party SDKs that
  phone home. CI rejects dependencies known to do so (see `deny.toml`).
- **Open.** GPL-3.0-or-later, so every fork stays open too. See
  [PRIVACY.md](PRIVACY.md) for how to check these claims yourself.

## Platforms

| Platform | Front end | Status |
|---|---|---|
| Windows, macOS, Linux | Desktop app (Slint) | Skeleton (phase 0), MVP in phase 1 |
| Android | App (Slint) + system keyboard (Kotlin) | Phase 3 |
| iOS | App (Slint) + keyboard extension (Swift) | Phase 4 |
| Any | `locuazflow` command-line prototype | Works today |

## Architecture

One Rust workspace holds all the logic; each front end is a thin layer.

```text
crates/
  locuazflow-core     shared types: dictation state machine, settings, transcripts
  locuazflow-audio    WAV loading, resampling, microphone capture (cpal)
  locuazflow-engine   SpeechEngine trait + backends: sherpa-onnx, whisper.cpp
  locuazflow-text     post-processing: voice commands, capitalisation
  locuazflow-models   model catalog (models/catalog.toml) and SHA-256 checks
apps/
  cli                 `locuazflow` prototype: transcribe, bench, record, models
  desktop             Slint desktop app
docs/adr/             architecture decision records
```

Planned crates: `locuazflow-ui` (shared `.slint` components) and
`locuazflow-ffi` (UniFFI bindings for the Android and iOS keyboards).

## Models

| Model | Engine | Download | Languages | Licence |
|---|---|---|---|---|
| Parakeet TDT 0.6B v3 (INT8) — default | sherpa-onnx | 466 MB | 25 European languages incl. Spanish | CC-BY-4.0 (NVIDIA) |
| Whisper large-v3-turbo (ONNX, INT8) | sherpa-onnx | 538 MB | ~99 | MIT (OpenAI) |
| Whisper small (ONNX) | sherpa-onnx | 610 MB | ~99 | MIT (OpenAI) |
| Whisper base (ONNX) | sherpa-onnx | 198 MB | ~99 | MIT (OpenAI) |
| Whisper tiny (ONNX) | sherpa-onnx | 111 MB | ~99 | MIT (OpenAI) |

Whisper GGML/GGUF files also work through the optional `whisper-cpp`
backend. In the [phase-1 benchmark](docs/benchmarks/phase-1.md) on a
4-core CPU with no GPU, Parakeet v3 had the lowest Spanish word error rate
(1.4 %) and ran 24× faster than real time; Whisper turbo reached 2.0 % but
was 7× slower. Earlier results: [phase 0](docs/benchmarks/phase-0.md).

## Try the prototype

You need Rust 1.95 or newer (required by Slint 1.19). On Linux, the desktop app also needs
`libfontconfig1-dev` and `libxkbcommon-dev`, and microphone capture needs
`libasound2-dev`.

```sh
# 1. Download and unpack a model (the CLI never downloads anything itself)
curl -LO https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8.tar.bz2
cargo run -p locuazflow-cli -- models --verify parakeet-tdt-0.6b-v3-int8 sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8.tar.bz2
tar xjf sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8.tar.bz2

# 2. Transcribe a WAV file
cargo run --release -p locuazflow-cli -- transcribe \
  --model sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8 \
  sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8/test_wavs/es.wav

# 3. Record 10 s from your microphone, then transcribe it
cargo run --release -p locuazflow-cli --features mic -- record --seconds 10 --out yo.wav

# 4. Desktop skeleton
LOCUAZFLOW_MODEL_DIR=$PWD/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8 \
  cargo run --release -p locuazflow-desktop
```

The first build downloads sherpa-onnx's prebuilt static libraries from its
GitHub releases. To build fully offline, download the archive for your
platform and set `SHERPA_ONNX_ARCHIVE_DIR` to the folder that holds it.

## Roadmap

| Phase | Goal | Gate to move on |
|---|---|---|
| 0 — Foundations | Repo, CI, community files, CLI prototype | Spanish faster than real time ✅ |
| 1 — Desktop MVP | Global shortcut → record → transcribe → paste into any app; model manager | Public v0.1 |
| 2 — Desktop 1.0 | Live partial text, personal dictionary, voice commands, signed installers | Stable v1.0, core exposed via UniFFI |
| 3 — Android | Voice-notes app + system keyboard; F-Droid | Usable daily on a mid-range phone |
| 4 — iOS | App that records + keyboard extension that inserts text | All four front ends published |
| 5 — Extras | Streaming models, more languages, optional local LLM formatting | Community-driven |

## Contributing

Contributions are welcome, in English or Spanish: issues and pull requests
can be written in either language, and every document has a Spanish version
(`*.es.md`). Start with
[CONTRIBUTING.md](CONTRIBUTING.md) and the
[Code of Conduct](CODE_OF_CONDUCT.md). Architecture decisions live in
[docs/adr](docs/adr).

## Licence

LocuazFlow is free software: you can redistribute it and/or modify it under
the terms of the GNU General Public License as published by the Free
Software Foundation, either version 3 of the License, or (at your option)
any later version. See [LICENSE](LICENSE).

The desktop app uses [Slint](https://slint.dev) under its GPLv3 option.
Model weights are not part of this repository and keep their own licences;
the app shows the required attribution for each model (for example, NVIDIA's
Parakeet models are CC-BY-4.0).
