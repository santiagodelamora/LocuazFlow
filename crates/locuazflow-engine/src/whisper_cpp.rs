//! whisper.cpp backend through `whisper-rs`.

use std::path::Path;

use locuazflow_audio::{AudioBuffer, TARGET_SAMPLE_RATE};
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

use crate::{EngineError, EngineOptions, SpeechEngine};

/// A whisper.cpp model loaded from a GGML/GGUF file.
pub struct WhisperCppEngine {
    name: String,
    language: Option<String>,
    threads: u16,
    /// `WhisperContext` is `Send + Sync`; each call creates its own state.
    context: WhisperContext,
}

impl WhisperCppEngine {
    /// Loads `model` (for example `ggml-small-q5_1.bin`).
    ///
    /// # Errors
    ///
    /// Returns an error if the file is missing or whisper.cpp cannot load it.
    pub fn new(model: &Path, options: &EngineOptions) -> Result<Self, EngineError> {
        if !model.is_file() {
            return Err(EngineError::MissingFile(model.to_path_buf()));
        }
        let context = WhisperContext::new_with_params(model, WhisperContextParameters::default())
            .map_err(|e| EngineError::Load(e.to_string()))?;
        let file = model
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        Ok(Self {
            name: format!("whisper-cpp ({file})"),
            language: options.language.clone(),
            threads: options.threads.max(1),
            context,
        })
    }
}

impl SpeechEngine for WhisperCppEngine {
    fn name(&self) -> &str {
        &self.name
    }

    fn recognize(&self, audio: &AudioBuffer) -> Result<String, EngineError> {
        let audio = audio.resampled(TARGET_SAMPLE_RATE);
        let mut state = self
            .context
            .create_state()
            .map_err(|e| EngineError::Recognition(e.to_string()))?;

        let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
        params.set_language(Some(self.language.as_deref().unwrap_or("auto")));
        params.set_n_threads(i32::from(self.threads));
        params.set_print_special(false);
        params.set_print_progress(false);
        params.set_print_realtime(false);
        params.set_print_timestamps(false);

        state
            .full(params, &audio.samples)
            .map_err(|e| EngineError::Recognition(e.to_string()))?;

        let mut text = String::new();
        for segment in state.as_iter() {
            let piece = segment
                .to_str_lossy()
                .map_err(|e| EngineError::Recognition(e.to_string()))?;
            text.push_str(&piece);
        }
        Ok(text.trim().to_owned())
    }
}
