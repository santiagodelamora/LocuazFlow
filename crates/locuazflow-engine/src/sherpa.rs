//! sherpa-onnx backend: Parakeet TDT and Whisper exported to ONNX.

use std::path::Path;

use locuazflow_audio::{AudioBuffer, TARGET_SAMPLE_RATE};
use sherpa_onnx::{
    OfflineRecognizer, OfflineRecognizerConfig, OfflineTransducerModelConfig,
    OfflineWhisperModelConfig,
};

use crate::{EngineError, EngineOptions, SpeechEngine, find_model_file};

/// A sherpa-onnx offline recognizer.
pub struct SherpaEngine {
    name: String,
    recognizer: OfflineRecognizer,
}

// `OfflineRecognizer` is `Send + Sync` in the sherpa-onnx crate; each call
// to `recognize` uses its own stream, so the engine can be shared.

impl SherpaEngine {
    /// Loads a Parakeet TDT model from a directory with `encoder*.onnx`,
    /// `decoder*.onnx`, `joiner*.onnx` and `tokens.txt`.
    ///
    /// # Errors
    ///
    /// Returns an error if a file is missing or sherpa-onnx cannot load it.
    pub fn parakeet(dir: &Path, options: &EngineOptions) -> Result<Self, EngineError> {
        let mut config = base_config(options);
        config.model_config.transducer = OfflineTransducerModelConfig {
            encoder: Some(path_string(&find_model_file(dir, &["encoder", ".onnx"])?)),
            decoder: Some(path_string(&find_model_file(dir, &["decoder", ".onnx"])?)),
            joiner: Some(path_string(&find_model_file(dir, &["joiner", ".onnx"])?)),
        };
        config.model_config.tokens = Some(path_string(&find_model_file(dir, &["tokens.txt"])?));
        config.model_config.model_type = Some("nemo_transducer".into());
        Self::create("parakeet", dir, &config)
    }

    /// Loads a Whisper ONNX model from a directory with `*-encoder*.onnx`,
    /// `*-decoder*.onnx` and `*-tokens.txt`.
    ///
    /// # Errors
    ///
    /// Returns an error if a file is missing or sherpa-onnx cannot load it.
    pub fn whisper(dir: &Path, options: &EngineOptions) -> Result<Self, EngineError> {
        let mut config = base_config(options);
        config.model_config.whisper = OfflineWhisperModelConfig {
            encoder: Some(path_string(&find_model_file(dir, &["encoder", ".onnx"])?)),
            decoder: Some(path_string(&find_model_file(dir, &["decoder", ".onnx"])?)),
            language: options.language.clone(),
            task: Some("transcribe".into()),
            tail_paddings: -1,
            ..Default::default()
        };
        config.model_config.tokens = Some(path_string(&find_model_file(dir, &["tokens.txt"])?));
        Self::create("whisper-onnx", dir, &config)
    }

    fn create(
        kind: &str,
        dir: &Path,
        config: &OfflineRecognizerConfig,
    ) -> Result<Self, EngineError> {
        let recognizer = OfflineRecognizer::create(config)
            .ok_or_else(|| EngineError::Load(format!("sherpa-onnx rejected {}", dir.display())))?;
        let model = dir
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        Ok(Self {
            name: format!("{kind} ({model})"),
            recognizer,
        })
    }
}

impl SpeechEngine for SherpaEngine {
    fn name(&self) -> &str {
        &self.name
    }

    fn recognize(&self, audio: &AudioBuffer) -> Result<String, EngineError> {
        let audio = audio.resampled(TARGET_SAMPLE_RATE);
        let stream = self.recognizer.create_stream();
        stream.accept_waveform(TARGET_SAMPLE_RATE as i32, &audio.samples);
        self.recognizer.decode(&stream);
        let result = stream
            .get_result()
            .ok_or_else(|| EngineError::Recognition("sherpa-onnx returned no result".into()))?;
        Ok(result.text.trim().to_owned())
    }
}

/// Versions of the native sherpa-onnx and onnxruntime libraries this build
/// is linked against, for example `sherpa-onnx 1.12.0, onnxruntime 1.17.1`.
///
/// Calling it proves the native library was found and loaded, which is
/// useful on iOS and Android, where it is a separate shared library.
pub fn native_versions() -> String {
    format!(
        "sherpa-onnx {}, onnxruntime {}",
        sherpa_onnx::version(),
        sherpa_onnx::onnxruntime_version()
    )
}

fn base_config(options: &EngineOptions) -> OfflineRecognizerConfig {
    let mut config = OfflineRecognizerConfig::default();
    config.model_config.num_threads = i32::from(options.threads.max(1));
    config.model_config.provider = Some("cpu".into());
    config.decoding_method = Some("greedy_search".into());
    config
}

fn path_string(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}
