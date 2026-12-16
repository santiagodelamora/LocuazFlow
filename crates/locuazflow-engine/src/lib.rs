//! Speech-recognition engines for LocuazFlow.
//!
//! Front ends talk only to the [`SpeechEngine`] trait. Each backend lives
//! behind a Cargo feature so builds can leave out what they do not need:
//!
//! | Feature       | Backend      | Models                                   |
//! |---------------|--------------|------------------------------------------|
//! | `sherpa`      | sherpa-onnx  | Parakeet TDT 0.6B v3, Whisper (ONNX)     |
//! | `whisper-cpp` | whisper.cpp  | Whisper GGML/GGUF                        |
//!
//! No backend opens a network connection: models are plain files that the
//! user downloaded beforehand.

use std::path::{Path, PathBuf};
use std::time::Instant;

use locuazflow_audio::AudioBuffer;
use locuazflow_core::Transcript;

#[cfg(feature = "sherpa")]
pub mod sherpa;
#[cfg(feature = "whisper-cpp")]
pub mod whisper_cpp;

/// Errors from loading a model or running recognition.
#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    /// A file the model needs is missing from its directory.
    #[error("model file not found: {0}")]
    MissingFile(PathBuf),
    /// The backend refused to load the model.
    #[error("could not load model: {0}")]
    Load(String),
    /// Recognition failed.
    #[error("recognition failed: {0}")]
    Recognition(String),
    /// The requested backend was not compiled in.
    #[error("engine `{0}` is not available in this build (missing Cargo feature)")]
    NotCompiled(&'static str),
}

/// Something that turns audio into text.
pub trait SpeechEngine: Send + Sync {
    /// Short, human-readable name, for logs and benchmarks.
    fn name(&self) -> &str;

    /// Recognises `audio` and returns the raw (not post-processed) text.
    ///
    /// Implementations resample to 16 kHz themselves if needed.
    ///
    /// # Errors
    ///
    /// Returns [`EngineError::Recognition`] if the backend fails.
    fn recognize(&self, audio: &AudioBuffer) -> Result<String, EngineError>;

    /// Recognises `audio` and measures how long it took.
    ///
    /// # Errors
    ///
    /// Same as [`SpeechEngine::recognize`].
    fn transcribe(&self, audio: &AudioBuffer) -> Result<Transcript, EngineError> {
        let start = Instant::now();
        let text = self.recognize(audio)?;
        Ok(Transcript {
            text,
            language: None,
            audio_seconds: audio.duration_seconds(),
            processing_seconds: start.elapsed().as_secs_f32(),
        })
    }
}

/// Which family of model a directory or file holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EngineKind {
    /// NVIDIA Parakeet TDT (transducer) through sherpa-onnx.
    Parakeet,
    /// OpenAI Whisper exported to ONNX, through sherpa-onnx.
    WhisperOnnx,
    /// OpenAI Whisper in GGML/GGUF format, through whisper.cpp.
    WhisperCpp,
}

impl EngineKind {
    /// Parses the names used on the command line and in the catalog.
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "parakeet" | "sherpa-parakeet" => Some(Self::Parakeet),
            "whisper-onnx" | "sherpa-whisper" => Some(Self::WhisperOnnx),
            "whisper-cpp" => Some(Self::WhisperCpp),
            _ => None,
        }
    }
}

/// Options shared by every backend.
#[derive(Clone, Debug)]
pub struct EngineOptions {
    /// Language code such as `es`, or `None` to auto-detect where supported.
    pub language: Option<String>,
    /// CPU threads to use.
    pub threads: u16,
}

impl Default for EngineOptions {
    fn default() -> Self {
        Self {
            language: None,
            threads: 4,
        }
    }
}

/// Loads the engine of `kind` from `model` (a directory for sherpa models,
/// a file for whisper.cpp).
///
/// # Errors
///
/// Returns [`EngineError::NotCompiled`] if the backend's feature is off, or
/// a load error from the backend.
pub fn load(
    kind: EngineKind,
    model: &Path,
    options: &EngineOptions,
) -> Result<Box<dyn SpeechEngine>, EngineError> {
    let _ = (model, options);
    match kind {
        #[cfg(feature = "sherpa")]
        EngineKind::Parakeet => Ok(Box::new(sherpa::SherpaEngine::parakeet(model, options)?)),
        #[cfg(feature = "sherpa")]
        EngineKind::WhisperOnnx => Ok(Box::new(sherpa::SherpaEngine::whisper(model, options)?)),
        #[cfg(not(feature = "sherpa"))]
        EngineKind::Parakeet | EngineKind::WhisperOnnx => Err(EngineError::NotCompiled("sherpa")),
        #[cfg(feature = "whisper-cpp")]
        EngineKind::WhisperCpp => Ok(Box::new(whisper_cpp::WhisperCppEngine::new(
            model, options,
        )?)),
        #[cfg(not(feature = "whisper-cpp"))]
        EngineKind::WhisperCpp => Err(EngineError::NotCompiled("whisper-cpp")),
    }
}

/// Finds the single file in `dir` whose name contains every one of `parts`,
/// preferring an `int8` variant when both exist.
pub fn find_model_file(dir: &Path, parts: &[&str]) -> Result<PathBuf, EngineError> {
    let entries =
        std::fs::read_dir(dir).map_err(|_| EngineError::MissingFile(dir.to_path_buf()))?;
    let mut matches: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|name| parts.iter().all(|part| name.contains(part)))
        })
        .collect();
    matches.sort_by_key(|p| {
        let int8 = p.to_string_lossy().contains("int8");
        (!int8, p.clone())
    });
    matches
        .into_iter()
        .next()
        .ok_or_else(|| EngineError::MissingFile(dir.join(parts.join("*"))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_engine_names() {
        assert_eq!(EngineKind::parse("parakeet"), Some(EngineKind::Parakeet));
        assert_eq!(
            EngineKind::parse("whisper-onnx"),
            Some(EngineKind::WhisperOnnx)
        );
        assert_eq!(
            EngineKind::parse("whisper-cpp"),
            Some(EngineKind::WhisperCpp)
        );
        assert_eq!(EngineKind::parse("otro"), None);
    }

    #[test]
    fn prefers_int8_files() {
        let dir = std::env::temp_dir().join(format!("locuazflow-engine-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for name in [
            "base-encoder.onnx",
            "base-encoder.int8.onnx",
            "base-tokens.txt",
        ] {
            std::fs::write(dir.join(name), b"").unwrap();
        }
        let found = find_model_file(&dir, &["encoder", ".onnx"]).unwrap();
        assert!(found.ends_with("base-encoder.int8.onnx"));
        assert!(find_model_file(&dir, &["joiner"]).is_err());
        std::fs::remove_dir_all(dir).ok();
    }
}
