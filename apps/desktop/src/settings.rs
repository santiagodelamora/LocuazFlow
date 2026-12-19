//! Desktop settings, stored as TOML in the per-user config directory.

use std::path::PathBuf;

use locuazflow_core::Settings;
use locuazflow_notes::Retention;
use serde::{Deserialize, Serialize};

/// How the global shortcut drives a recording.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum HotkeyMode {
    /// Press once to start, again to stop.
    #[default]
    Toggle,
    /// Record while the shortcut is held down.
    PushToTalk,
}

/// What to do with the text once it is ready.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum InsertMode {
    /// Put it on the clipboard, press Ctrl+V (Cmd+V), then restore the
    /// previous clipboard. Fast and works with any text.
    #[default]
    Paste,
    /// Type it character by character. Slower, leaves the clipboard alone.
    Type,
    /// Only copy it to the clipboard; the user pastes.
    Clipboard,
}

/// Everything the desktop app remembers between runs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DesktopSettings {
    /// Settings shared with the other front ends.
    #[serde(flatten)]
    pub common: Settings,
    /// Global shortcut, in `global-hotkey` syntax (`Ctrl+Alt+Space`).
    pub hotkey: String,
    /// Toggle or push-to-talk.
    pub hotkey_mode: HotkeyMode,
    /// How the text reaches the active app.
    pub insert_mode: InsertMode,
    /// Short beeps when recording starts and stops.
    pub sounds: bool,
    /// How long automatic dictation history is kept.
    pub history_retention: Retention,
}

impl Default for DesktopSettings {
    fn default() -> Self {
        Self {
            common: Settings::default(),
            hotkey: default_hotkey().into(),
            hotkey_mode: HotkeyMode::default(),
            insert_mode: InsertMode::default(),
            sounds: true,
            history_retention: Retention::default(),
        }
    }
}

/// `Option+Space` on macOS, `Ctrl+Alt+Space` elsewhere.
pub fn default_hotkey() -> &'static str {
    if cfg!(target_os = "macos") {
        "Alt+Space"
    } else {
        "Ctrl+Alt+Space"
    }
}

impl DesktopSettings {
    /// `settings.toml` in the per-user config directory.
    pub fn path() -> Option<PathBuf> {
        locuazflow_core::paths::config_dir().map(|d| d.join("settings.toml"))
    }

    /// Loads saved settings, falling back to defaults for anything missing
    /// or unreadable.
    pub fn load() -> Self {
        Self::path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|text| toml::from_str(&text).ok())
            .unwrap_or_default()
    }

    /// Writes the settings to [`DesktopSettings::path`].
    pub fn save(&self) -> Result<(), String> {
        let path = Self::path().ok_or("no config directory")?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let text = toml::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(path, text).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_through_toml() {
        let s = DesktopSettings {
            common: Settings {
                language: None,
                ..Settings::default()
            },
            hotkey: "F9".into(),
            hotkey_mode: HotkeyMode::PushToTalk,
            insert_mode: InsertMode::Type,
            sounds: false,
            history_retention: Retention::Days7,
        };
        let text = toml::to_string_pretty(&s).unwrap();
        assert!(text.contains("hotkey_mode = \"push-to-talk\""), "{text}");
        assert!(text.contains("language = \"auto\""), "{text}");
        assert!(text.contains("history_retention = \"7-days\""), "{text}");
        assert_eq!(toml::from_str::<DesktopSettings>(&text).unwrap(), s);
    }

    #[test]
    fn missing_fields_use_defaults() {
        let s: DesktopSettings = toml::from_str("hotkey = \"F8\"").unwrap();
        assert_eq!(s.hotkey, "F8");
        assert_eq!(s.common, Settings::default());
        assert!(s.sounds);
        assert_eq!(s.history_retention, Retention::Days30);
    }
}
