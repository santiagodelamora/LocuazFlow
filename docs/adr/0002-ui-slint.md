# 0002 — UI: Slint everywhere, native keyboards via UniFFI

[Leer en español](0002-ui-slint.es.md)

- Status: Accepted
- Date: 2026-12-16

## Context

We need one UI for Windows, macOS, Linux, Android and iOS, ideally in Rust.
Options considered: Tauri 2 (web UI in a webview), Slint (declarative native
UI, Rust), Dioxus 0.7 (React-like, mobile still maturing) and fully native
UIs per platform (Compose, SwiftUI) over a Rust core.

## Decision

- **Slint** for the desktop app and the main mobile app, sharing `.slint`
  components (future crate `locuazflow-ui`).
- System keyboards are the exception: an Android `InputMethodService` and an
  iOS keyboard extension cannot be Slint windows, so they are thin Kotlin and
  Swift layers calling the same Rust core through **UniFFI** (future crate
  `locuazflow-ffi`).
- On iOS, keyboard extensions cannot use the microphone and have little
  memory, so the main app records and transcribes and hands the text to the
  keyboard through an App Group.

## Consequences

- All logic and most UI stay in Rust; no webview, small binaries.
- Slint is used under its **GPLv3** option, which matches our licence (ADR
  0003) and needs no attribution badge.
- Fewer contributors know `.slint` than HTML. CONTRIBUTING documents the
  VS Code live preview to lower the barrier.
- Slint on iOS has less history than on Android and desktop. Phase 1 starts
  with a small iOS prototype on a Mac; if it falls short, only the iOS UI
  moves to SwiftUI, and the core is unaffected.
- Slint does not provide global shortcuts or text injection; the desktop app
  will use `global-hotkey`, `enigo` and `arboard`.
- Slint's generated code uses `unsafe`, so the workspace lint is
  `unsafe_code = "deny"` (overridable) rather than `forbid`.
