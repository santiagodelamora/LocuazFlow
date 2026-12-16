//! LocuazFlow desktop app — phase 0 skeleton.
//!
//! Opens a Slint window that transcribes a WAV file with a local Parakeet
//! model. Microphone capture, the global shortcut and pasting into other
//! apps arrive in phase 1.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use locuazflow_engine::{EngineKind, EngineOptions, SpeechEngine};

mod ui {
    //! Rust code generated from `ui/app.slint`.
    #![allow(missing_docs, clippy::all)]
    slint::include_modules!();
}

use slint::ComponentHandle;
use ui::AppWindow;

/// The loaded engine and the directory it came from, so we reload only
/// when the user points at a different model.
type EngineSlot = Arc<Mutex<Option<(PathBuf, Box<dyn SpeechEngine>)>>>;

fn main() -> Result<(), slint::PlatformError> {
    let window = AppWindow::new()?;
    if let Ok(dir) = std::env::var("LOCUAZFLOW_MODEL_DIR") {
        window.set_model_dir(dir.into());
    }

    let engine: EngineSlot = Arc::default();
    let weak = window.as_weak();
    window.on_transcribe(move || {
        let Some(window) = weak.upgrade() else { return };
        let model_dir = PathBuf::from(window.get_model_dir().as_str());
        let wav_path = PathBuf::from(window.get_wav_path().as_str());
        window.set_busy(true);
        window.set_status("Transcribiendo…".into());

        let weak = weak.clone();
        let engine = engine.clone();
        std::thread::spawn(move || {
            let result = transcribe(&engine, &model_dir, &wav_path);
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
    });

    window.run()
}

fn transcribe(
    slot: &EngineSlot,
    model_dir: &std::path::Path,
    wav_path: &std::path::Path,
) -> Result<(String, String), String> {
    let audio = locuazflow_audio::read_wav(wav_path).map_err(|e| e.to_string())?;
    let mut slot = slot
        .lock()
        .map_err(|_| "estado interno dañado".to_owned())?;
    if slot.as_ref().is_none_or(|(dir, _)| dir != model_dir) {
        let engine =
            locuazflow_engine::load(EngineKind::Parakeet, model_dir, &EngineOptions::default())
                .map_err(|e| e.to_string())?;
        *slot = Some((model_dir.to_path_buf(), engine));
    }
    let (_, engine) = slot.as_ref().expect("engine was just loaded");
    let t = engine.transcribe(&audio).map_err(|e| e.to_string())?;
    let text = locuazflow_text::postprocess(&t.text, &Default::default());
    let status = format!(
        "{:.1} s de audio transcritos en {:.2} s, sin conexión a internet.",
        t.audio_seconds, t.processing_seconds
    );
    Ok((text, status))
}
