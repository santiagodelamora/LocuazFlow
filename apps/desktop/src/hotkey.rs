//! The global shortcut, through the `global-hotkey` crate.
//!
//! Works on Windows, macOS and Linux under X11. Under Wayland the compositor
//! only forwards keys to X11 (XWayland) windows, so users there bind a
//! desktop shortcut to `locuazflow-desktop --toggle` instead (see `ipc`).

use std::str::FromStr;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use global_hotkey::hotkey::HotKey;
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};

/// Owns the registration. Must be created on the main thread (macOS).
pub struct Hotkeys {
    manager: Option<GlobalHotKeyManager>,
    current: Option<HotKey>,
    current_id: Arc<AtomicU32>,
}

impl Hotkeys {
    /// Creates the manager and routes events for the registered shortcut to
    /// `on_event(pressed)`. The callback runs on a background thread on
    /// Linux and on the main thread elsewhere.
    pub fn new(on_event: impl Fn(bool) + Send + Sync + 'static) -> Self {
        let manager = GlobalHotKeyManager::new()
            .inspect_err(|e| eprintln!("global shortcuts unavailable: {e}"))
            .ok();
        let current_id = Arc::new(AtomicU32::new(0));
        let id = current_id.clone();
        GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
            if event.id == id.load(Ordering::Relaxed) {
                on_event(event.state == HotKeyState::Pressed);
            }
        }));
        Self {
            manager,
            current: None,
            current_id,
        }
    }

    /// Replaces the registered shortcut with `spec` (e.g. `Ctrl+Alt+Space`)
    /// and returns its normalised label. On failure the old one stays.
    pub fn set(&mut self, spec: &str) -> Result<String, String> {
        let manager = self
            .manager
            .as_ref()
            .ok_or("los atajos globales no están disponibles en esta sesión")?;
        let hotkey = parse(spec)?;
        if self.current == Some(hotkey) {
            return Ok(label(spec));
        }
        if let Some(old) = self.current.take() {
            let _ = manager.unregister(old);
        }
        match manager.register(hotkey) {
            Ok(()) => {
                self.current = Some(hotkey);
                self.current_id.store(hotkey.id(), Ordering::Relaxed);
                Ok(label(spec))
            }
            Err(e) => Err(format!(
                "no se pudo registrar «{spec}» (¿lo usa otra app?): {e}"
            )),
        }
    }
}

/// Parses a shortcut, accepting `Super`/`Win` as well as `global-hotkey`'s
/// own names.
pub fn parse(spec: &str) -> Result<HotKey, String> {
    let normalised = spec
        .split('+')
        .map(|part| match part.trim().to_ascii_lowercase().as_str() {
            "win" | "windows" | "super" | "cmd" | "command" => "super".to_owned(),
            "option" | "opt" => "alt".to_owned(),
            other => other.to_owned(),
        })
        .collect::<Vec<_>>()
        .join("+");
    HotKey::from_str(&normalised).map_err(|e| format!("atajo no válido «{spec}»: {e}"))
}

/// Tidies the user's text for display: `ctrl + alt+space` → `Ctrl+Alt+Space`.
pub fn label(spec: &str) -> String {
    spec.split('+')
        .map(|part| {
            let part = part.trim();
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().chain(chars).collect(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join("+")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_common_shortcuts() {
        for spec in [
            "Ctrl+Alt+Space",
            "alt+shift+d",
            "Super+H",
            "F9",
            "Win+Space",
            "Option+Space",
        ] {
            assert!(parse(spec).is_ok(), "{spec}");
        }
        assert!(parse("Ctrl+").is_err());
        assert!(parse("Ctrl+Patata").is_err());
    }

    #[test]
    fn labels_are_tidy() {
        assert_eq!(label("ctrl + alt+space"), "Ctrl+Alt+Space");
    }
}
