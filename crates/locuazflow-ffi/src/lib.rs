//! UniFFI bindings to the LocuazFlow core.
//!
//! The Android app and keyboard (Kotlin) and, later, the iOS app and
//! keyboard extension (Swift) cannot be written in Rust, but everything
//! they need besides drawing and talking to the operating system lives
//! here: the model catalog, downloading and checking models, loading an
//! engine, transcribing recorded audio and post-processing the text.
//!
//! The front end records the microphone itself (Android's `AudioRecord`,
//! iOS's `AVAudioEngine`) and hands the samples to
//! [`Dictation::transcribe_pcm16`]. Nothing here opens a network connection
//! except [`Dictation::install_model`], which the user starts.
//!
//! Generate the Kotlin bindings with:
//!
//! ```sh
//! cargo run -p uniffi-bindgen -- generate --library path/to/liblocuazflow_ffi.so \
//!     --language kotlin --out-dir out/
//! ```

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;

use locuazflow_audio::AudioBuffer;
use locuazflow_audio::segment::SegmentOptions;
use locuazflow_engine::{EngineKind, EngineOptions, SpeechEngine};
use locuazflow_models::download::{self, Stage};
use locuazflow_models::{Catalog, ModelEntry, ModelError, ModelStore};

uniffi::setup_scaffolding!();

/// Identifier of the model the apps recommend by default.
pub const DEFAULT_MODEL_ID: &str = "parakeet-tdt-0.6b-v3-int8";

/// Errors reported to the app. Each carries a message meant for logs; the
/// app shows its own wording to the user.
#[derive(Debug, thiserror::Error, uniffi::Error)]
#[uniffi(flat_error)]
pub enum DictationError {
    /// No model in the catalog has this identifier.
    #[error("unknown model `{0}`")]
    UnknownModel(String),
    /// The model has not been downloaded yet.
    #[error("model `{0}` is not installed")]
    NotInstalled(String),
    /// [`Dictation::transcribe_pcm16`] was called before a model was loaded.
    #[error("no model is loaded")]
    NoModelLoaded,
    /// The user cancelled the download.
    #[error("download cancelled")]
    Cancelled,
    /// The download failed (network, HTTP status or a hash mismatch).
    #[error("download failed: {0}")]
    Download(String),
    /// The engine could not load the model or recognise the audio.
    #[error("engine error: {0}")]
    Engine(String),
    /// A file could not be read or written.
    #[error("file error: {0}")]
    Io(String),
}

impl From<ModelError> for DictationError {
    fn from(e: ModelError) -> Self {
        match e {
            ModelError::Unknown(id) => Self::UnknownModel(id),
            ModelError::Cancelled => Self::Cancelled,
            ModelError::Io(e) => Self::Io(e.to_string()),
            other => Self::Download(other.to_string()),
        }
    }
}

/// One model from the catalog, as the app lists it.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ModelInfo {
    /// Stable identifier, e.g. `parakeet-tdt-0.6b-v3-int8`.
    pub id: String,
    /// Name shown to users.
    pub name: String,
    /// Approximate download size in megabytes.
    pub size_mb: u32,
    /// SPDX identifier of the weights' licence.
    pub license: String,
    /// Credit line the licence requires, if any.
    pub attribution: Option<String>,
    /// Supported language codes, or `["*"]` for many.
    pub languages: Vec<String>,
    /// Whether the catalog recommends it for phones.
    pub suits_phones: bool,
    /// Whether it is downloaded and ready to load.
    pub installed: bool,
}

/// Progress of [`Dictation::install_model`].
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct InstallProgress {
    /// Fraction done in `0.0..=1.0`, if the size is known.
    pub fraction: Option<f32>,
    /// Bytes received so far.
    pub downloaded_bytes: u64,
    /// Total size, if the server reported it.
    pub total_bytes: Option<u64>,
    /// `true` once the download is verified and is being unpacked.
    pub unpacking: bool,
}

/// Receives [`InstallProgress`] updates. Called from the thread that runs
/// [`Dictation::install_model`].
#[uniffi::export(callback_interface)]
pub trait InstallListener: Send + Sync {
    /// Reports progress. Keep it quick: the download waits for it.
    fn on_progress(&self, progress: InstallProgress);
}

/// Result of [`Dictation::transcribe_pcm16`].
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct Transcription {
    /// Post-processed text, ready to insert. Empty for silence.
    pub text: String,
    /// Length of the audio in seconds.
    pub audio_seconds: f32,
    /// Time spent recognising, in seconds.
    pub processing_seconds: f32,
}

struct Loaded {
    id: String,
    engine: Box<dyn SpeechEngine>,
}

/// The dictation core for one app process: the catalog, the model folder
/// and at most one loaded engine.
///
/// Every method blocks; call them off the UI thread. The object is safe to
/// share between threads, but recognition and loading take turns.
#[derive(uniffi::Object)]
pub struct Dictation {
    catalog: Catalog,
    store: ModelStore,
    options: EngineOptions,
    text: locuazflow_text::Options,
    engine: Mutex<Option<Loaded>>,
    cancel: AtomicBool,
}

#[uniffi::export]
impl Dictation {
    /// Creates the core with models kept in `models_dir` (created on first
    /// download).
    ///
    /// `threads` is how many CPU threads the engine may use (at least 1).
    /// `language` is a code such as `es`, or `None` to let the model
    /// decide; Parakeet always detects the language itself.
    #[uniffi::constructor]
    pub fn new(models_dir: String, threads: u16, language: Option<String>) -> Arc<Self> {
        Arc::new(Self {
            catalog: Catalog::bundled(),
            store: ModelStore::new(PathBuf::from(models_dir)),
            options: EngineOptions {
                language: language.filter(|l| !l.is_empty()),
                threads: threads.max(1),
            },
            text: locuazflow_text::Options::default(),
            engine: Mutex::new(None),
            cancel: AtomicBool::new(false),
        })
    }

    /// Every model in the catalog, with whether it is installed.
    pub fn models(&self) -> Vec<ModelInfo> {
        self.catalog.models.iter().map(|m| self.info(m)).collect()
    }

    /// The model the app should offer first.
    pub fn default_model_id(&self) -> String {
        DEFAULT_MODEL_ID.to_owned()
    }

    /// Whether model `id` is downloaded.
    ///
    /// # Errors
    ///
    /// [`DictationError::UnknownModel`] if the catalog has no such model.
    pub fn is_installed(&self, id: String) -> Result<bool, DictationError> {
        Ok(self.store.is_installed(self.catalog.get(&id)?))
    }

    /// Downloads model `id` over HTTPS, checks its SHA-256 against the
    /// catalog and unpacks it. Returns at once if it is already installed.
    ///
    /// This is the only call that uses the network. It blocks until done;
    /// [`Dictation::cancel_install`] stops it from another thread.
    ///
    /// # Errors
    ///
    /// [`DictationError::Cancelled`], [`DictationError::Download`] or
    /// [`DictationError::Io`].
    pub fn install_model(
        &self,
        id: String,
        listener: Box<dyn InstallListener>,
    ) -> Result<(), DictationError> {
        let entry = self.catalog.get(&id)?;
        self.cancel.store(false, Ordering::SeqCst);
        download::install(entry, &self.store, &self.cancel, |p| {
            listener.on_progress(InstallProgress {
                fraction: p.fraction(),
                downloaded_bytes: p.downloaded,
                total_bytes: p.total,
                unpacking: p.stage == Stage::Unpacking,
            });
        })?;
        Ok(())
    }

    /// Asks a running [`Dictation::install_model`] to stop. It deletes the
    /// partial download and returns [`DictationError::Cancelled`].
    pub fn cancel_install(&self) {
        self.cancel.store(true, Ordering::SeqCst);
    }

    /// Deletes model `id` from disk, unloading it first if it is loaded.
    ///
    /// # Errors
    ///
    /// [`DictationError::UnknownModel`] or [`DictationError::Io`].
    pub fn remove_model(&self, id: String) -> Result<(), DictationError> {
        let entry = self.catalog.get(&id)?;
        {
            let mut engine = self.lock();
            if engine.as_ref().is_some_and(|l| l.id == id) {
                *engine = None;
            }
        }
        self.store
            .remove(entry)
            .map_err(|e| DictationError::Io(e.to_string()))
    }

    /// Loads model `id` into memory, replacing any other loaded model.
    /// Does nothing if it is already loaded. Loading Parakeet takes a few
    /// seconds on a phone.
    ///
    /// # Errors
    ///
    /// [`DictationError::NotInstalled`] if it is not downloaded, or
    /// [`DictationError::Engine`] if it cannot be loaded.
    pub fn load_model(&self, id: String) -> Result<(), DictationError> {
        let entry = self.catalog.get(&id)?;
        let mut engine = self.lock();
        if engine.as_ref().is_some_and(|l| l.id == id) {
            return Ok(());
        }
        if !self.store.is_installed(entry) {
            return Err(DictationError::NotInstalled(id));
        }
        let kind = EngineKind::parse(&entry.engine).ok_or_else(|| {
            DictationError::Engine(format!("unsupported engine `{}`", entry.engine))
        })?;
        // Free the old model before loading the new one: phones have little
        // memory to spare.
        *engine = None;
        let loaded = locuazflow_engine::load(kind, &self.store.path_of(entry), &self.options)
            .map_err(|e| DictationError::Engine(e.to_string()))?;
        *engine = Some(Loaded { id, engine: loaded });
        Ok(())
    }

    /// Identifier of the loaded model, if any.
    pub fn loaded_model(&self) -> Option<String> {
        self.lock().as_ref().map(|l| l.id.clone())
    }

    /// Frees the loaded model's memory. The next dictation loads it again.
    pub fn unload(&self) {
        *self.lock() = None;
    }

    /// Transcribes mono 16-bit little-endian PCM (Android's
    /// `ENCODING_PCM_16BIT`) recorded at `sample_rate` Hz. Trims silence,
    /// cuts long audio at pauses, and applies spoken commands ("nueva
    /// línea") and sentence capitalisation.
    ///
    /// Takes bytes rather than a list of numbers because UniFFI passes a
    /// byte array in one copy, which matters for a minute of audio.
    ///
    /// # Errors
    ///
    /// [`DictationError::NoModelLoaded`] or [`DictationError::Engine`].
    pub fn transcribe_pcm16(
        &self,
        pcm: Vec<u8>,
        sample_rate: u32,
    ) -> Result<Transcription, DictationError> {
        self.run(&AudioBuffer {
            samples: pcm16_to_f32(&pcm),
            sample_rate,
        })
    }

    /// Transcribes a WAV file, like [`Dictation::transcribe_pcm16`]. Used by the
    /// apps' self-tests with the sample recordings that come with a model.
    ///
    /// # Errors
    ///
    /// [`DictationError::Io`] if the file cannot be read, otherwise as
    /// [`Dictation::transcribe_pcm16`].
    pub fn transcribe_wav(&self, path: String) -> Result<Transcription, DictationError> {
        let audio =
            locuazflow_audio::read_wav(&path).map_err(|e| DictationError::Io(e.to_string()))?;
        self.run(&audio)
    }

    /// Path where model `id` is (or would be) installed.
    ///
    /// # Errors
    ///
    /// [`DictationError::UnknownModel`].
    pub fn model_path(&self, id: String) -> Result<String, DictationError> {
        let entry = self.catalog.get(&id)?;
        Ok(self.store.path_of(entry).to_string_lossy().into_owned())
    }
}

impl Dictation {
    fn lock(&self) -> MutexGuard<'_, Option<Loaded>> {
        // A panic while holding the lock leaves nothing half-updated that
        // matters here, so carry on with the inner value.
        self.engine
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn info(&self, m: &ModelEntry) -> ModelInfo {
        ModelInfo {
            id: m.id.clone(),
            name: m.name.clone(),
            size_mb: m.size_mb,
            license: m.license.clone(),
            attribution: m.attribution.clone(),
            languages: m.languages.clone(),
            suits_phones: m.min_device.starts_with("mobile"),
            installed: self.store.is_installed(m),
        }
    }

    fn run(&self, audio: &AudioBuffer) -> Result<Transcription, DictationError> {
        let engine = self.lock();
        let loaded = engine.as_ref().ok_or(DictationError::NoModelLoaded)?;
        let start = Instant::now();
        let raw = loaded
            .engine
            .transcribe_segmented(audio, &SegmentOptions::default())
            .map_err(|e| DictationError::Engine(e.to_string()))?;
        Ok(Transcription {
            text: locuazflow_text::postprocess(&raw.text, &self.text),
            audio_seconds: raw.audio_seconds,
            processing_seconds: start.elapsed().as_secs_f32(),
        })
    }
}

/// Converts 16-bit little-endian PCM to samples in `-1.0..1.0`. A trailing
/// odd byte is ignored.
fn pcm16_to_f32(pcm: &[u8]) -> Vec<f32> {
    let (samples, _odd) = pcm.as_chunks::<2>();
    samples
        .iter()
        .map(|&b| f32::from(i16::from_le_bytes(b)) / 32_768.0)
        .collect()
}

/// Versions of the native sherpa-onnx and onnxruntime libraries, for the
/// app's "About" screen. Calling it also proves they were found and loaded.
#[uniffi::export]
pub fn native_versions() -> String {
    locuazflow_engine::sherpa::native_versions()
}

/// The core's own version (the workspace version).
#[uniffi::export]
pub fn core_version() -> String {
    env!("CARGO_PKG_VERSION").to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dictation(tag: &str) -> (Arc<Dictation>, PathBuf) {
        let dir =
            std::env::temp_dir().join(format!("locuazflow-ffi-test-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let d = Dictation::new(dir.to_string_lossy().into_owned(), 2, Some(String::new()));
        (d, dir)
    }

    #[test]
    fn lists_the_catalog_with_the_default_model_for_phones() {
        let (d, _) = temp_dictation("list");
        let models = d.models();
        assert!(!models.is_empty());
        let default = models
            .iter()
            .find(|m| m.id == d.default_model_id())
            .expect("default model is in the catalog");
        assert!(default.suits_phones);
        assert!(!default.installed);
    }

    #[test]
    fn empty_language_means_auto() {
        let (d, _) = temp_dictation("lang");
        assert_eq!(d.options.language, None);
    }

    #[test]
    fn unknown_models_are_reported() {
        let (d, _) = temp_dictation("unknown");
        assert!(matches!(
            d.is_installed("nope".into()),
            Err(DictationError::UnknownModel(_))
        ));
        assert!(matches!(
            d.load_model("nope".into()),
            Err(DictationError::UnknownModel(_))
        ));
    }

    #[test]
    fn loading_a_missing_model_says_it_is_not_installed() {
        let (d, _) = temp_dictation("missing");
        assert!(matches!(
            d.load_model(DEFAULT_MODEL_ID.into()),
            Err(DictationError::NotInstalled(_))
        ));
        assert_eq!(d.loaded_model(), None);
    }

    #[test]
    fn transcribing_without_a_model_fails_cleanly() {
        let (d, _) = temp_dictation("nomodel");
        assert!(matches!(
            d.transcribe_pcm16(vec![0; 32_000], 16_000),
            Err(DictationError::NoModelLoaded)
        ));
    }

    #[test]
    fn pcm16_is_scaled_to_unit_range() {
        let pcm = [0x00, 0x00, 0xff, 0x7f, 0x00, 0x80, 0x01];
        let samples = pcm16_to_f32(&pcm);
        assert_eq!(samples.len(), 3);
        assert_eq!(samples[0], 0.0);
        assert!((samples[1] - 32_767.0 / 32_768.0).abs() < f32::EPSILON);
        assert_eq!(samples[2], -1.0);
    }

    #[test]
    fn model_path_is_inside_the_models_dir() {
        let (d, dir) = temp_dictation("path");
        let path = d.model_path(DEFAULT_MODEL_ID.into()).unwrap();
        assert!(PathBuf::from(path).starts_with(dir));
    }
}
