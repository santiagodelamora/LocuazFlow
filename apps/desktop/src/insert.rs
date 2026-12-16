//! Putting dictated text into whatever app has the keyboard focus.
//!
//! LocuazFlow never takes the focus when the global shortcut is used, so the
//! app the user was typing in still has it. "Paste" mode puts the text on the
//! clipboard, presses Ctrl+V (Cmd+V on macOS) and puts the previous clipboard
//! back a moment later. "Type" mode sends the characters one by one.
//!
//! Platform notes:
//! - macOS asks for the Accessibility permission the first time.
//! - Linux X11 works out of the box. Under Wayland, simulated keys only reach
//!   X11 (XWayland) apps, so the text is left on the clipboard for the user
//!   to paste and the old clipboard is not restored.

use std::time::Duration;

use enigo::{Direction, Enigo, Key, Keyboard, Settings};

use crate::settings::InsertMode;

/// What [`Inserter::insert`] managed to do, for the status line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Pasted or typed into the active app.
    Inserted,
    /// Only copied; the user has to paste.
    Copied,
}

/// Holds the clipboard and the input simulator for the app's lifetime.
///
/// On X11 the clipboard contents are served by this process, so the
/// clipboard handle must outlive the paste.
pub struct Inserter {
    clipboard: Option<arboard::Clipboard>,
    enigo: Option<Enigo>,
}

impl Inserter {
    /// Opens the clipboard and the input simulator. Either may be missing
    /// (no display, no permission); insertion then degrades gracefully.
    pub fn new() -> Self {
        let clipboard = arboard::Clipboard::new()
            .inspect_err(|e| eprintln!("clipboard unavailable: {e}"))
            .ok();
        Self {
            clipboard,
            enigo: None,
        }
    }

    /// Whether simulated key presses reach native apps in this session.
    pub fn keys_reach_all_apps() -> bool {
        !is_wayland()
    }

    /// Copies `text` to the clipboard.
    pub fn copy(&mut self, text: &str) -> Result<(), String> {
        self.clipboard
            .as_mut()
            .ok_or("no clipboard")?
            .set_text(text.to_owned())
            .map_err(|e| e.to_string())
    }

    /// Sends `text` to the focused app according to `mode`.
    ///
    /// Returns the text to put back on the clipboard after a short delay,
    /// if any; the caller schedules [`Inserter::restore`] so the UI thread
    /// is not blocked while the target app reads the clipboard.
    pub fn insert(
        &mut self,
        text: &str,
        mode: InsertMode,
    ) -> Result<(Outcome, Option<String>), String> {
        if text.is_empty() {
            return Ok((Outcome::Inserted, None));
        }
        let mode = if mode != InsertMode::Clipboard && !Self::keys_reach_all_apps() {
            // Keys would only reach XWayland apps; the clipboard reaches all.
            InsertMode::Clipboard
        } else {
            mode
        };
        match mode {
            InsertMode::Clipboard => {
                self.copy(text)?;
                Ok((Outcome::Copied, None))
            }
            InsertMode::Type => {
                let enigo = self.enigo()?;
                release_modifiers(enigo);
                enigo.text(text).map_err(|e| e.to_string())?;
                Ok((Outcome::Inserted, None))
            }
            InsertMode::Paste => {
                let previous = self.clipboard.as_mut().and_then(|c| c.get_text().ok());
                self.copy(text)?;
                // Give the clipboard owner change a moment to propagate.
                std::thread::sleep(Duration::from_millis(30));
                let enigo = self.enigo()?;
                release_modifiers(enigo);
                paste(enigo).map_err(|e| e.to_string())?;
                Ok((Outcome::Inserted, previous))
            }
        }
    }

    /// Puts `previous` back on the clipboard.
    pub fn restore(&mut self, previous: &str) {
        if let Some(clipboard) = self.clipboard.as_mut() {
            let _ = clipboard.set_text(previous.to_owned());
        }
    }

    fn enigo(&mut self) -> Result<&mut Enigo, String> {
        if self.enigo.is_none() {
            let enigo = Enigo::new(&Settings::default()).map_err(|e| {
                if cfg!(target_os = "macos") {
                    format!(
                        "{e}. Da permiso de Accesibilidad a LocuazFlow en Ajustes del Sistema → Privacidad y seguridad."
                    )
                } else {
                    e.to_string()
                }
            })?;
            self.enigo = Some(enigo);
        }
        Ok(self.enigo.as_mut().expect("just created"))
    }
}

fn is_wayland() -> bool {
    cfg!(target_os = "linux")
        && (std::env::var_os("WAYLAND_DISPLAY").is_some()
            || std::env::var("XDG_SESSION_TYPE").is_ok_and(|t| t == "wayland"))
}

/// The user may still be holding the shortcut's modifiers (Ctrl+Alt…), which
/// would turn our Ctrl+V into Ctrl+Alt+V.
fn release_modifiers(enigo: &mut Enigo) {
    for key in [Key::Control, Key::Alt, Key::Shift, Key::Meta] {
        let _ = enigo.key(key, Direction::Release);
    }
}

fn paste(enigo: &mut Enigo) -> enigo::InputResult<()> {
    let modifier = if cfg!(target_os = "macos") {
        Key::Meta
    } else {
        Key::Control
    };
    enigo.key(modifier, Direction::Press)?;
    let result = enigo.key(Key::Unicode('v'), Direction::Click);
    enigo.key(modifier, Direction::Release)?;
    result
}
