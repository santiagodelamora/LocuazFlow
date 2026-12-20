//! Shared types for LocuazFlow.
//!
//! This crate has no I/O, no UI and no network access. Every other crate and
//! app depends on it, so it must stay small and dependency-light.

use serde::{Deserialize, Serialize};

pub mod paths;

/// The result of transcribing one piece of audio.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Transcript {
    /// Recognised text, already post-processed if the caller asked for it.
    pub text: String,
    /// Language code reported by the engine (for example `es`), if known.
    pub language: Option<String>,
    /// Length of the input audio, in seconds.
    pub audio_seconds: f32,
    /// Wall-clock time spent recognising it, in seconds.
    pub processing_seconds: f32,
}

impl Transcript {
    /// Real-time factor: processing time divided by audio length.
    ///
    /// Values below `1.0` mean the engine is faster than real time.
    /// Returns `None` for empty audio.
    pub fn real_time_factor(&self) -> Option<f32> {
        (self.audio_seconds > 0.0).then(|| self.processing_seconds / self.audio_seconds)
    }
}

/// Where a dictation session is in its life cycle.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum DictationState {
    /// Waiting for the user to start dictating.
    #[default]
    Idle,
    /// Capturing audio from the microphone.
    Recording,
    /// Audio captured; the engine is turning it into text.
    Transcribing,
    /// The last attempt failed; the message is shown to the user.
    Failed(String),
}

/// An event that moves a [`DictationState`] forward.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DictationEvent {
    /// The user pressed the shortcut or the microphone button.
    Start,
    /// The user released the shortcut or pressed stop.
    Stop,
    /// The engine produced text.
    Finished,
    /// Something went wrong.
    Error(String),
    /// The user dismissed an error or cancelled.
    Reset,
}

/// Returned when an event does not make sense in the current state.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[error("event {event:?} is not valid while {state:?}")]
pub struct InvalidTransition {
    /// State the session was in.
    pub state: DictationState,
    /// Event that was rejected.
    pub event: DictationEvent,
}

impl DictationState {
    /// Applies `event` and returns the next state.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidTransition`] when the event is not allowed in the
    /// current state, for example `Stop` while idle.
    pub fn apply(&self, event: DictationEvent) -> Result<Self, InvalidTransition> {
        use DictationEvent as E;
        use DictationState as S;
        match (self, &event) {
            (_, E::Error(msg)) => Ok(S::Failed(msg.clone())),
            (_, E::Reset) => Ok(S::Idle),
            (S::Idle | S::Failed(_), E::Start) => Ok(S::Recording),
            (S::Recording, E::Stop) => Ok(S::Transcribing),
            (S::Transcribing, E::Finished) => Ok(S::Idle),
            _ => Err(InvalidTransition {
                state: self.clone(),
                event,
            }),
        }
    }
}

/// One personal-dictionary replacement: turns a spoken phrase into a
/// preferred written form (for example, `"locuaz flow"` → `"LocuazFlow"`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DictionaryEntry {
    /// Phrase as the speech engine tends to transcribe it.
    pub spoken: String,
    /// Text to write instead.
    pub written: String,
}

impl DictionaryEntry {
    /// Creates a new dictionary entry with surrounding whitespace trimmed.
    pub fn new(spoken: impl Into<String>, written: impl Into<String>) -> Self {
        Self {
            spoken: spoken.into().trim().to_owned(),
            written: written.into().trim().to_owned(),
        }
    }
}

/// User settings that every front end shares.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Identifier of the model in `models/catalog.toml`.
    pub model_id: String,
    /// Preferred language code, or `None` to let the model decide.
    ///
    /// Stored as `"auto"` when `None`, because TOML has no null and a
    /// missing key means "use the default" (Spanish).
    #[serde(with = "language_serde")]
    pub language: Option<String>,
    /// Turn spoken commands such as "nueva línea" into formatting.
    pub voice_commands: bool,
    /// Number of CPU threads the engine may use.
    pub threads: u16,
    /// Personal dictionary entries applied after transcription.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dictionary: Vec<DictionaryEntry>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            model_id: "parakeet-tdt-0.6b-v3-int8".into(),
            language: Some("es".into()),
            voice_commands: true,
            threads: 4,
            dictionary: Vec::new(),
        }
    }
}

mod language_serde {
    use serde::{Deserialize, Deserializer, Serializer};

    const AUTO: &str = "auto";

    pub fn serialize<S: Serializer>(value: &Option<String>, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(value.as_deref().unwrap_or(AUTO))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
        let value = Option::<String>::deserialize(d)?;
        Ok(value.filter(|v| !v.is_empty() && v != AUTO))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn happy_path_cycle() {
        let s = DictationState::Idle;
        let s = s.apply(DictationEvent::Start).unwrap();
        assert_eq!(s, DictationState::Recording);
        let s = s.apply(DictationEvent::Stop).unwrap();
        assert_eq!(s, DictationState::Transcribing);
        let s = s.apply(DictationEvent::Finished).unwrap();
        assert_eq!(s, DictationState::Idle);
    }

    #[test]
    fn stop_while_idle_is_rejected() {
        let err = DictationState::Idle
            .apply(DictationEvent::Stop)
            .unwrap_err();
        assert_eq!(err.state, DictationState::Idle);
    }

    #[test]
    fn errors_can_be_retried() {
        let s = DictationState::Transcribing
            .apply(DictationEvent::Error("sin micrófono".into()))
            .unwrap();
        assert!(matches!(s, DictationState::Failed(_)));
        assert_eq!(
            s.apply(DictationEvent::Start).unwrap(),
            DictationState::Recording
        );
    }

    #[test]
    fn real_time_factor() {
        let t = Transcript {
            text: String::new(),
            language: None,
            audio_seconds: 10.0,
            processing_seconds: 2.5,
        };
        assert_eq!(t.real_time_factor(), Some(0.25));
        let empty = Transcript {
            audio_seconds: 0.0,
            ..t
        };
        assert_eq!(empty.real_time_factor(), None);
    }

    #[test]
    fn default_settings_prefer_spanish_and_parakeet() {
        let s = Settings::default();
        assert_eq!(s.model_id, "parakeet-tdt-0.6b-v3-int8");
        assert_eq!(s.language.as_deref(), Some("es"));
        assert!(s.dictionary.is_empty());
    }

    #[test]
    fn dictionary_entry_new_trims_whitespace() {
        let entry = DictionaryEntry::new("  locuaz flow \t", "\n LocuazFlow  ");
        assert_eq!(entry.spoken, "locuaz flow");
        assert_eq!(entry.written, "LocuazFlow");
    }
}
