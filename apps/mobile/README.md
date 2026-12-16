# LocuazFlow mobile

[Español](README.es.md)

The phone app, written in [Slint](https://slint.dev) like the desktop app.
Right now it is a prototype that proves the iOS port works:

1. the Slint UI compiles for iOS and runs full screen (Skia on Metal);
2. the native sherpa-onnx library, which iOS only gets as a shared
   framework, is linked and loads at run time;
3. the Parakeet model transcribes its Spanish test recording offline.

Microphone capture and model downloads come later.

## Running it

**Desktop (for UI work):** `cargo run -p locuazflow-mobile` opens a
phone-sized window. Set `LOCUAZFLOW_MODEL_DIR` to an unpacked Parakeet model
to transcribe its `test_wavs/es.wav` on start (or `LOCUAZFLOW_WAV` for
another file).

**iOS simulator (needs macOS and Xcode):**

```sh
rustup target add aarch64-apple-ios-sim aarch64-apple-ios
apps/mobile/ios/bundle.sh sim          # prints the path of LocuazFlow.app
xcrun simctl boot "iPhone 16"          # any iPhone simulator
xcrun simctl install booted target/aarch64-apple-ios-sim/debug/LocuazFlow.app
xcrun simctl launch --console booted io.github.santiagodelamora.locuazflow
```

The app looks for the model in its own `Documents/models` folder; copy it
there with `xcrun simctl get_app_container booted
io.github.santiagodelamora.locuazflow data`.

**Without a Mac:** the [iOS workflow](../../.github/workflows/ios.yml) does
all of the above on a GitHub macOS runner and uploads screenshots and logs as
the `ios-simulator` artifact. Run it from the Actions tab or open a pull
request that touches `apps/mobile` or `crates`.

Running on a real iPhone needs signing with an Apple developer account and
is not set up yet. `bundle.sh device` builds an unsigned bundle to check that
the device build links.
