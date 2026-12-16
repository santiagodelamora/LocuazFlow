# 0001 — Speech engines: sherpa-onnx by default, whisper.cpp optional

[Leer en español](0001-speech-engines.es.md)

- Status: Accepted
- Date: 2026-12-16

## Context

LocuazFlow must transcribe Spanish and English on the device, on desktop
CPUs without a GPU and on phones, from Rust. The main candidates in 2026:

- **sherpa-onnx** (k2-fsa, Apache-2.0): ONNX Runtime with prebuilt static
  libraries for Windows, macOS, Linux, Android and iOS, and an official Rust
  crate. Runs NVIDIA Parakeet TDT, Whisper, Moonshine, Silero VAD and more.
- **whisper.cpp** via `whisper-rs` (MIT / Unlicense): the Whisper family in
  GGML/GGUF, with Metal, CUDA and Vulkan acceleration.
- **candle** (Hugging Face): pure Rust, but slower on mobile CPUs today.

## Decision

- Front ends depend only on the `SpeechEngine` trait in `locuazflow-engine`.
- The default backend is **sherpa-onnx** (feature `sherpa`), and the default
  model is **Parakeet TDT 0.6B v3 INT8**.
- **whisper.cpp** is an optional backend (feature `whisper-cpp`) for users
  who want GGML/GGUF models or GPU acceleration through Metal/CUDA/Vulkan.
- Whisper ONNX models (tiny/base/small) cover languages Parakeet does not
  and low-memory devices.

## Evidence

Phase-0 benchmark on a 4-core Xeon CPU, no GPU
([details](../benchmarks/phase-0.md)): Parakeet v3 transcribed 23 s of
Spanish in 1.4 s (RTF 0.06) with the best output of the three models;
Whisper base took 3.0 s (RTF 0.13) and Whisper small 10.3 s (RTF 0.44).

## Consequences

- Builds download sherpa-onnx's prebuilt libraries from GitHub (or use
  `SHERPA_ONNX_ARCHIVE_DIR` offline). This is build-time only; the apps
  never connect to the network for it.
- Parakeet's weights are CC-BY-4.0: the app must show NVIDIA's attribution.
- Parakeet degrades on long single clips. Its model card recommends splitting
  audio at silences into 15–20 s chunks, so phase 1 adds Silero VAD
  segmentation before recognition.
- Two native backends mean two sets of build requirements; CI builds both.
