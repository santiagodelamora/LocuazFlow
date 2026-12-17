# LocuazFlow for Android

[Español](README.es.md)

A **dictation keyboard** for Android plus a small setup app. Pick the
LocuazFlow keyboard in any app, tap the microphone, speak, tap again: the
audio is transcribed **on the phone** by Parakeet TDT 0.6B v3 and typed
into the text field. No internet is needed after the one-time model
download.

> Early development build (phase 3). Expect rough edges.

## Install a test build

1. Open the latest successful run of the
   [Android workflow](https://github.com/santiagodelamora/LocuazFlow/actions/workflows/android.yml)
   and download the `LocuazFlow-android-apk` artifact (a zip with the APK).
2. Copy `LocuazFlow-dev-<commit>.apk` to the phone and open it. Android
   asks to allow installing apps from that source (browser or file
   manager); allow it for this install.
3. Open **LocuazFlow** and follow the steps on screen:
   1. allow the microphone;
   2. download the model (466 MB, once; Wi-Fi recommended; keep the app
      open until it says the model is ready);
   3. turn on the keyboard (Android warns that keyboards can read what you
      type; LocuazFlow stores nothing and only uses the network for the
      model download), then choose it;
   4. try it in the test field.

Every CI build is signed with the same development key
(`app/dev.keystore`), so newer builds install as updates over older ones.
That key is public: it is only for testing, never for official releases.

## The keyboard

| Key | What it does |
|---|---|
| 🎤 (big button) | Tap to start listening, tap again to transcribe and type. **Cancel** discards the recording. |
| 🌐 | Back to your previous keyboard (hold to see all keyboards). |
| `,` `.` space | Punctuation and space, for touch-ups. |
| ⌫ | Delete (hold to repeat). |
| ⏎ | Enter, or the field's action (send, search…). |

The model punctuates and capitalises by itself. Spoken commands work as on
desktop: "nueva línea", "punto y aparte", "nuevo párrafo" (and "new line",
"new paragraph"). A space is added automatically when the text would stick
to the previous word.

The first dictation after the keyboard opens may wait a few seconds while
the model loads into memory (about 1 GB of RAM while it is loaded).

## How it is built

```text
apps/android/
  app/src/main/java/…/locuazflow/
    Core.kt                the Rust core (one per process) + model download state
    DictationKeyboard.kt   the InputMethodService
    Recorder.kt            microphone → 16 kHz mono 16-bit PCM in memory
    MainActivity.kt        setup screen
    SelfTestActivity.kt    end-to-end check used by CI
  build-core.sh            builds the Rust core and the Kotlin bindings
  ci/emulator-test.sh      what CI runs in the emulator
```

The logic is in Rust: `crates/locuazflow-ffi` exposes the catalog, the
verified model download, model loading and transcription through
[UniFFI](https://mozilla.github.io/uniffi-rs/). `build-core.sh` compiles it
with [cargo-ndk](https://github.com/bbqsrc/cargo-ndk), copies sherpa-onnx's
`libsherpa-onnx-c-api.so` and `libonnxruntime.so` next to it, and generates
the Kotlin bindings (package `io.github.santiagodelamora.locuazflow.core`).
Kotlin only draws the UI, records the microphone (`AudioRecord`) and talks
to Android.

The setup screen is plain Android views for now. The phone app with Notes
(phase 3) is planned in Slint, as on desktop
([ADR 0002](../../docs/adr/0002-ui-slint.md)); the keyboard stays Kotlin,
since an input method cannot be a Slint window.

## Building locally

Needs Linux or macOS (or WSL on Windows), the Android SDK and NDK, JDK 17,
Rust with the Android targets and cargo-ndk:

```sh
rustup target add aarch64-linux-android x86_64-linux-android
cargo install cargo-ndk
export ANDROID_NDK_HOME=/path/to/ndk
cd apps/android
./gradlew assembleRelease     # runs build-core.sh first
# app/build/outputs/apk/release/app-release.apk
```

`LOCUAZFLOW_ABIS="arm64-v8a"` builds only for phones (faster);
`x86_64` is for the emulator. Pass `-Plocuazflow.skipCore` to Gradle when
the Rust part is already built.

## Testing

`.github/workflows/android.yml` builds the APK and runs
`SelfTestActivity` in an x86_64 emulator (API 34): it downloads the model
through the app, transcribes `test_wavs/es.wav` both from the file and as
raw PCM (the keyboard's path), then opens the keyboard for a screenshot.
Screenshots are printed in base64 in the log and uploaded as artifacts.

Only the shell and the system can start `SelfTestActivity` (it requires the
`DUMP` permission):

```sh
adb shell am start -n io.github.santiagodelamora.locuazflow/.SelfTestActivity
adb logcat -s LocuazFlow
```

The emulator has no real microphone, so recording itself is only tested on
real phones.
