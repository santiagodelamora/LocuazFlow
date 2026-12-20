# Notes for AI coding agents

[Leer en español](AGENTS.es.md)

This file is for AI agents (and new humans) picking up LocuazFlow. It sums up
the rules, the current state and what has already been tried, so you don't
have to rediscover it. Read it together with [README.md](README.md),
[CONTRIBUTING.md](CONTRIBUTING.md) and the [ADRs](docs/adr/README.md). If this
file and those documents disagree, they win; please fix this file.

## What the project is

Voice dictation (speech to text) for desktop (Windows, macOS, Linux) and
mobile (Android, iOS), written in Rust. **Everything runs on the device**: no
cloud, no account, no telemetry. The only network access the apps may make
is a model download that the user starts, checked against a SHA-256 hash.
Licence GPL-3.0-or-later with DCO sign-off.

Main decisions (see `docs/adr/`):

- Engine: sherpa-onnx with Parakeet TDT 0.6B v3 INT8 by default; Whisper
  (ONNX) models in the catalog; whisper.cpp as an optional backend
  ([ADR 0001](docs/adr/0001-speech-engines.md)).
- UI: Slint (GPLv3 option) on desktop and mobile; Android and iOS keyboards
  are Kotlin/Swift on top of the Rust core through UniFFI
  (`crates/locuazflow-ffi`, [ADR 0002](docs/adr/0002-ui-slint.md)).
- Notes / notetaker: SQLite + FTS5 (`crates/locuazflow-notes`), Markdown and
  plain-text export, history on by default with 30-day retention
  ([ADR 0004](docs/adr/0004-notes.md); crate and desktop **Notes** tab
  implemented, mobile Notes app pending).

## Rules for every change

1. **Branches.** `stable` is the default branch and only receives stable,
   working releases. `develop` is the integration branch. Create one branch
   per feature or fix **from `develop`** and open the pull request **against
   `develop`**. Never open a feature pull request against `stable`.
2. **Commits.** Use Conventional Commits (`feat:`, `fix:`, `docs:`, `ci:`…)
   and sign off every commit with `git commit -s` (DCO). Sign off from the
   first commit: amending and force-pushing later is easy to get wrong.
3. **Author.** The maintainer asks that commits made by an agent are
   authored in the maintainer's name and do not list the agent as co-author:

   ```sh
   git -c user.name="Santiago" \
       -c user.email="172657715+santiagodelamora@users.noreply.github.com" \
       commit -s
   ```

4. **Bilingual docs.** Every `NAME.md` has a `NAME.es.md` linked at the
   top. Update both; if they disagree, English is the reference. Issues and
   pull requests can be in English or Spanish. The maintainer works in
   Spanish.
5. **No new network access or telemetry.** Logic lives in `crates/`; the
   apps only draw the UI and talk to the OS. Big changes (engine, framework,
   licence) need an ADR first.
6. **Before pushing:**

   ```sh
   cargo fmt --all
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   ```

   `deny.toml` (cargo-deny) restricts licences: for example the `dirs` crate
   was avoided because its dependency `option-ext` is MPL-2.0; per-user paths
   live in `locuazflow_core::paths`. The only MPL-2.0 exception is UniFFI
   (its crates are listed one by one in `deny.toml`).

## State by phase

The roadmap is in the [README](README.md#roadmap). As of December 2026:

| Phase | State |
|---|---|
| 0 — Foundations | Done: repo, CI, community files, CLI prototype, [benchmark](docs/benchmarks/phase-0.md). |
| 1 — Desktop MVP | Done in `develop`: global shortcut → record → transcribe → paste, model manager, Windows installer (Inno Setup + portable zip built by CI). [Benchmark](docs/benchmarks/phase-1.md): Parakeet v3 1.4 % WER in Spanish, ~24× real time on 4 CPU cores. |
| 2 — Desktop 1.0 | In progress: Notes (`crates/locuazflow-notes` + desktop **Notes** tab), personal dictionary and expanded voice commands done in `develop`, plus UniFFI core bindings (`crates/locuazflow-ffi`) done early for Android. Remaining: live partial text, floating dictation button (small always-on-top circle to start/stop recording as an alternative to the global shortcut, without stealing focus), tray icon, signed installers, `locuazflow-ui`. |
| 3 — Android | Started: dictation keyboard (InputMethodService) + Kotlin setup screen in `apps/android`, APK built by CI and self-tested in an emulator; dictation works on the maintainer's phone. Notes app (Slint) not started. See [apps/android/README.md](apps/android/README.md). |
| 4 — iOS | A Slint prototype runs in the iOS simulator in CI (see below). Keyboard extension and real-device build not started. |
| 5 — Extras | Ideas only. |

There is also a planning document kept by the maintainer outside the
repository; ask them for it if you need more context than the README and
ADRs give.

## Building

- MSRV is **Rust 1.95** (required by Slint 1.19).
- Linux packages: `libfontconfig1-dev libxkbcommon-dev libasound2-dev`.
- `sherpa-onnx-sys` downloads prebuilt static libraries from GitHub at build
  time. Offline or behind a TLS-intercepting proxy, download
  `sherpa-onnx-v<version>-<platform>-static-lib.tar.bz2` yourself and set
  `SHERPA_ONNX_ARCHIVE_DIR` to its folder.
- Link mode is chosen per target in `crates/locuazflow-engine`: `static` on
  desktop, `shared` on iOS/Android (sherpa-onnx only ships shared libraries
  there).
- Windows builds use `+crt-static` because sherpa-onnx is built with `/MT`.
- **CI cache gotcha:** a partial `Swatinem/rust-cache` hit can restore
  `sherpa-onnx-sys`'s build output without its `.a` files ("could not find
  native static library sherpa-onnx-c-api"). The workflows delete
  `target/*/build/sherpa-onnx-sys-*`, its fingerprints and
  `target/sherpa-onnx-prebuilt` after restoring the cache. Keep that step if
  you edit them. **Newer Cargo** (seen in December 2026 on CI's stable
  toolchain) keeps build scripts in `build/<crate>/<hash>/` instead of
  `build/<crate>-<hash>/`, so the old `sherpa-onnx-sys-*` pattern no longer
  matches; `android.yml` deletes everything named `sherpa-onnx-sys*` under
  `target/` (Android link error: "unable to find library
  -lsherpa-onnx-c-api"). The other workflows may need the same fix.
- Models are never committed; they go to the user data folder or to the
  ignored `models/downloaded/`.

## Workflows

| Workflow | What it does |
|---|---|
| `ci.yml` | fmt, clippy (`-D warnings`), tests, whisper.cpp build. |
| `windows-installer.yml` | Builds the Windows installer and portable zip on every push to `develop` (artifacts); a `v*` tag publishes a release. No code signing yet, so SmartScreen warns. |
| `android.yml` | Builds the Rust core with cargo-ndk (`apps/android/build-core.sh`), the APK with Gradle, and runs `SelfTestActivity` in an x86_64 emulator (downloads the model through the app, transcribes `test_wavs/es.wav`). Uploads the APK as `LocuazFlow-android-apk` and prints small base64 screenshots to the log. |
| `ios.yml` | Builds the mobile app for the iOS simulator and device (unsigned) on macOS runners, runs it in the simulator and prints small base64 screenshots to the log. Used because the maintainer has no Mac. |

## Testing without hardware

- **Desktop end to end on Linux:** run under Xvfb; use the ALSA `file`
  plugin in `~/.asoundrc` (raw S16LE 16 kHz input file) as a virtual
  microphone; use a small Tk window as the target app; send the shortcut
  with `xdotool`. Install `libxkbcommon-x11-0 xdotool`, and call
  `xdotool windowfocus --sync <id>` before sending keys (without a window
  manager a click doesn't focus). The ALSA plugin doesn't pace input, so it
  records long silences; the pause-based cut trims them.
- **Windows-only code from Linux:** `rustup target add
  x86_64-pc-windows-msvc`, then `cargo clippy --target
  x86_64-pc-windows-msvc` (a small test crate with `#[path]` modules works
  for code that pulls in native libraries).
- **iOS:** only through `ios.yml`. `apps/mobile/ios/bundle.sh` builds the
  `.app` without Xcode. The app looks for models in
  `$HOME/Documents/models` inside its container; CI copies one there with
  `simctl get_app_container`.
- **Android:** only through `android.yml` here (this kind of sandbox often
  cannot reach `dl.google.com`, so no SDK/NDK or Android Gradle plugin).
  Kotlin can still be type-checked locally: compile the sources with
  `kotlinc` against Robolectric's `android-all` jar from Maven Central plus
  `jna.jar`, the generated bindings (`cargo run -p uniffi-bindgen -- generate
  --library target/debug/liblocuazflow_ffi.so --language kotlin`) and a stub
  `R`/`BuildConfig`. `crates/locuazflow-ffi/tests/end_to_end.rs` (ignored by
  default) runs the app's download → load → transcribe path on the host.
- **Test audio:** Spanish clips for the benchmark were synthesised with
  Piper through the `sherpa-onnx` Python package (in 2.0.4, pass espeak-ng
  phonemes via `GenerationConfig.phoneme_codepoints`).

## What was tried on real hardware

- **Windows (December 2026):** the installer works and dictation works well.
  Default shortcut `Ctrl+Alt+Space` (`Option+Space` on macOS); modes toggle
  or hold; pasting uses enigo + arboard and restores the clipboard.
- **Shortcut recorder:** the user clicks the box and presses the
  combination; `Esc` cancels; single keys or Shift-only combinations are
  rejected (except F keys). Errors shown to the user are plain language;
  technical details go to stderr.
- **Known limitation:** combinations with the Windows key (Win+F, Win+Alt+…)
  are taken by the Windows shell before the Slint window sees them, and
  `Win+Space` is reserved by Windows (`AlreadyRegistered`). A low-level
  keyboard hook (`WH_KEYBOARD_LL`) was tried and **did not work** on real
  Windows (no keys registered, the shell still acted); it was reverted.
  **Do not try that approach again unless the maintainer asks.**
- On Windows there is no single-instance check and no `--toggle` (the IPC
  is Unix sockets only). On Wayland the text stays in the clipboard and
  `locuazflow-desktop --toggle` can be bound to a compositor shortcut.
- **iOS simulator:** Slint (winit + Skia/Metal) starts full screen;
  Parakeet v3 transcribes the sample Spanish clip like on desktop.
- **Android emulator:** see `android.yml`; the emulator has no real
  microphone, so `AudioRecord` capture is only tested on phones.
- **Android phone (December 2026):** the maintainer installed the CI APK
  on their own phone; dictating with the keyboard and the real microphone
  works well.
- **Not tested yet:** real microphone on macOS (Accessibility permission),
  native Wayland, iOS microphone, real iPhone.

## Open work and ideas

- Phase 2 (desktop 1.0): live partial text, floating dictation button
  (small always-on-top circle to start/stop recording as an alternative to
  the global shortcut, without stealing focus from the active app so pasting
  still works), tray icon, signed installers, shared UI crate
  (`locuazflow-ui`).
- Android (phase 3): Notes app in Slint;
  history (ADR 0004); release signing with a secret key instead of the
  public development key; F-Droid. Note: on Android the model download uses
  Mozilla's roots (`webpki-roots`) because `rustls-platform-verifier` needs
  JNI set-up there.
- iOS (phase 4): keyboard extension and signing for real devices, which
  needs an Apple Developer account. iOS keyboard extensions cannot use the microphone, so recording must
  happen in the main app.
- Idea: clean up or format the transcribed text with a small local model
  (phase 5 "optional local LLM formatting"). Not designed yet: propose it
  in an issue or ADR first.
