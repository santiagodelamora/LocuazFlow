//! LocuazFlow mobile app — phase 1 prototype.
//!
//! A single Slint screen for phones. It proves three things on iOS and
//! Android before the real app is built on top of it:
//!
//! 1. the Slint UI compiles and runs on the platform;
//! 2. the native sherpa-onnx library is linked and loads at run time;
//! 3. a bundled test recording can be transcribed fully offline.
//!
//! The model is looked up in the app's own `Documents/models` folder (on iOS
//! `HOME` is the app's data container). `LOCUAZFLOW_MODEL_DIR` and
//! `LOCUAZFLOW_WAV` override the paths, which is handy on desktop.
//! Microphone capture arrives later.

use std::path::{Path, PathBuf};

use locuazflow_engine::{EngineKind, EngineOptions};

mod ui {
    //! Rust code generated from `ui/app.slint`.
    #![allow(missing_docs, clippy::all)]
    slint::include_modules!();
}

use slint::ComponentHandle;
use ui::AppWindow;

/// Folder name of the default model, as unpacked from its archive.
const DEFAULT_MODEL: &str = "sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8";

fn main() -> Result<(), slint::PlatformError> {
    let window = AppWindow::new()?;

    let engine_info = locuazflow_engine::sherpa::native_versions();
    println!("LOCUAZFLOW engine: {engine_info}");
    window.set_engine_info(engine_info.into());

    let model_dir = env_path("LOCUAZFLOW_MODEL_DIR")
        .unwrap_or_else(|| documents_dir().join("models").join(DEFAULT_MODEL));
    let wav = env_path("LOCUAZFLOW_WAV").unwrap_or_else(|| model_dir.join("test_wavs/es.wav"));

    if model_dir.is_dir() && wav.is_file() {
        window.set_busy(true);
        window.set_status("Transcribiendo el audio de prueba…".into());
        let weak = window.as_weak();
        std::thread::spawn(move || {
            let result = transcribe(&model_dir, &wav);
            match &result {
                Ok((text, status)) => {
                    println!("LOCUAZFLOW transcript: {text}\nLOCUAZFLOW {status}")
                }
                Err(err) => println!("LOCUAZFLOW error: {err}"),
            }
            let _ = weak.upgrade_in_event_loop(move |window| {
                match result {
                    Ok((text, status)) => {
                        window.set_transcript(text.into());
                        window.set_status(status.into());
                    }
                    Err(err) => window.set_status(format!("Error: {err}").into()),
                }
                window.set_busy(false);
            });
        });
    } else {
        println!("LOCUAZFLOW no model at {}", model_dir.display());
        window.set_status("Sin modelo descargado todavía.".into());
    }

    window.run()
}

fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).map(PathBuf::from)
}

/// The app's `Documents` folder: inside the sandbox on iOS, under the home
/// directory elsewhere.
fn documents_dir() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default()
        .join("Documents")
}

fn transcribe(model_dir: &Path, wav: &Path) -> Result<(String, String), String> {
    let audio = locuazflow_audio::read_wav(wav).map_err(|e| e.to_string())?;
    let started = std::time::Instant::now();
    let engine =
        locuazflow_engine::load(EngineKind::Parakeet, model_dir, &EngineOptions::default())
            .map_err(|e| e.to_string())?;
    let load_seconds = started.elapsed().as_secs_f32();
    let t = engine.transcribe(&audio).map_err(|e| e.to_string())?;
    let text = locuazflow_text::postprocess(&t.text, &Default::default());
    let status = format!(
        "Modelo cargado en {load_seconds:.1} s. {:.1} s de audio transcritos en {:.2} s, sin conexión.",
        t.audio_seconds, t.processing_seconds
    );
    Ok((text, status))
}
