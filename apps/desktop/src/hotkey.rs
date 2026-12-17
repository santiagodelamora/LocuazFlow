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
    /// The shortcut in use, registered unless `suspend` was called.
    current: Option<HotKey>,
    registered: bool,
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
            registered: false,
            current_id,
        }
    }

    /// Replaces the registered shortcut with `spec` (e.g. `Ctrl+Alt+Space`)
    /// and returns its normalised label. On failure the old one stays, and
    /// the error is a sentence for the user.
    pub fn set(&mut self, spec: &str) -> Result<String, String> {
        let hotkey = parse(spec)?;
        if self.manager.is_none() {
            return Err("Los atajos globales no están disponibles en esta sesión.".into());
        }
        if self.current == Some(hotkey) {
            self.resume();
            return Ok(label(spec));
        }
        self.suspend();
        let registered = self.manager.as_ref().map(|m| m.register(hotkey));
        match registered.expect("checked above") {
            Ok(()) => {
                self.current = Some(hotkey);
                self.registered = true;
                self.current_id.store(hotkey.id(), Ordering::Relaxed);
                Ok(label(spec))
            }
            Err(e) => {
                eprintln!("could not register {spec}: {e}");
                self.resume();
                Err(friendly_error(spec, &e))
            }
        }
    }

    /// Releases the shortcut for a while, so that pressing it reaches our
    /// window (to record a new one) instead of starting a dictation.
    pub fn suspend(&mut self) {
        if let (Some(manager), Some(hotkey), true) =
            (self.manager.as_ref(), self.current, self.registered)
        {
            let _ = manager.unregister(hotkey);
            self.registered = false;
        }
    }

    /// Registers again the shortcut released by `suspend`.
    pub fn resume(&mut self) {
        if let (Some(manager), Some(hotkey), false) =
            (self.manager.as_ref(), self.current, self.registered)
        {
            self.registered = manager.register(hotkey).is_ok();
        }
    }
}

/// Explains a registration failure without the library's debug output.
fn friendly_error(spec: &str, error: &global_hotkey::Error) -> String {
    let shown = label(spec);
    let system = if cfg!(windows) {
        "Windows"
    } else if cfg!(target_os = "macos") {
        "macOS"
    } else {
        "el escritorio"
    };
    let is_super_space = parse(spec).is_ok_and(|h| {
        h.mods == global_hotkey::hotkey::Modifiers::META
            && h.key == global_hotkey::hotkey::Code::Space
    });
    match error {
        global_hotkey::Error::AlreadyRegistered(_) if cfg!(windows) && is_super_space => {
            "Windows ya usa Win+Space para cambiar el idioma del teclado. \
             Elige otra combinación, por ejemplo Ctrl+Alt+Space."
                .into()
        }
        global_hotkey::Error::AlreadyRegistered(_) | global_hotkey::Error::FailedToRegister(_) => {
            format!(
                "{system} u otra app ya usa {shown}. Elige otra combinación, \
                 por ejemplo Ctrl+Alt+Space."
            )
        }
        _ => format!("No se pudo activar el atajo {shown}. Prueba con otra combinación."),
    }
}

/// What a key press means while the user records a new shortcut.
#[derive(Debug, PartialEq, Eq)]
pub enum Captured {
    /// Only modifiers so far; the text shows them (`Ctrl+Alt+…`).
    Partial(String),
    /// A complete shortcut, ready for [`Hotkeys::set`].
    Done(String),
    /// Escape: keep the old shortcut.
    Cancel,
    /// A key that cannot be used; the text says why.
    Invalid(String),
}

/// Modifier state of a key event. On macOS Slint reports Cmd as `control`
/// and Control as `meta`; the caller passes them as received.
#[derive(Clone, Copy, Default)]
pub struct Mods {
    pub control: bool,
    pub alt: bool,
    pub shift: bool,
    pub meta: bool,
}

/// `Win` on Windows, `Cmd` on macOS, `Super` elsewhere.
fn super_name() -> &'static str {
    if cfg!(windows) {
        "Win"
    } else if cfg!(target_os = "macos") {
        "Cmd"
    } else {
        "Super"
    }
}

/// Control and Super/Cmd as the user means them (Slint swaps them on macOS).
fn user_mods(mods: Mods) -> (bool, bool) {
    if cfg!(target_os = "macos") {
        (mods.meta, mods.control)
    } else {
        (mods.control, mods.meta)
    }
}

/// Names of the modifiers held, in the order they are written.
fn held_parts(mods: Mods) -> Vec<&'static str> {
    let (ctrl, cmd) = user_mods(mods);
    let mut parts = Vec::new();
    if ctrl {
        parts.push("Ctrl");
    }
    if mods.alt {
        parts.push(if cfg!(target_os = "macos") {
            "Option"
        } else {
            "Alt"
        });
    }
    if mods.shift {
        parts.push("Shift");
    }
    if cmd {
        parts.push(super_name());
    }
    parts
}

/// The modifiers held right now, e.g. `Ctrl+Alt` (empty if none).
pub fn held_label(mods: Mods) -> String {
    held_parts(mods).join("+")
}

/// Turns a key event from the window (Slint's `KeyEvent.text` and its
/// modifiers) into a shortcut in `global-hotkey` syntax.
pub fn capture(text: &str, mods: Mods) -> Captured {
    let mut parts: Vec<&str> = held_parts(mods);
    let held = parts.join("+");
    let (ctrl, cmd) = user_mods(mods);
    let super_name = super_name();

    let Some(c) = text.chars().next() else {
        return Captured::Partial(held);
    };
    let key: String = match c {
        // Modifier keys alone (Slint's Shift, Control, Alt, AltGr, CapsLock,
        // ShiftR, ControlR, Meta, MetaR): keep waiting for the main key.
        '\u{10}'..='\u{18}' => return Captured::Partial(held),
        '\u{1b}' if parts.is_empty() => return Captured::Cancel,
        '\u{1b}' => "Escape".into(),
        ' ' => "Space".into(),
        'a'..='z' | 'A'..='Z' | '0'..='9' => c.to_ascii_uppercase().to_string(),
        // Ctrl+letter arrives as a control character on some systems.
        '\u{01}'..='\u{1a}' if c != '\u{08}' && c != '\u{09}' && c != '\u{0a}' => {
            char::from(b'A' + (c as u8 - 1)).to_string()
        }
        '\u{08}' => "Backspace".into(),
        '\u{09}' => "Tab".into(),
        '\u{0a}' => "Enter".into(),
        '\u{7f}' => "Delete".into(),
        '\u{F700}' => "Up".into(),
        '\u{F701}' => "Down".into(),
        '\u{F702}' => "Left".into(),
        '\u{F703}' => "Right".into(),
        '\u{F704}'..='\u{F71B}' => format!("F{}", c as u32 - 0xF704 + 1),
        '\u{F727}' => "Insert".into(),
        '\u{F729}' => "Home".into(),
        '\u{F72B}' => "End".into(),
        '\u{F72C}' => "PageUp".into(),
        '\u{F72D}' => "PageDown".into(),
        '\u{F730}' => "Pause".into(),
        _ => {
            return Captured::Invalid(
                "Esa tecla no sirve para un atajo. Usa una letra, un número, \
                 Espacio o una tecla F, junto con Ctrl, Alt o Shift."
                    .into(),
            );
        }
    };
    let function_key = key.len() > 1 && key.starts_with('F');
    // A plain key (or Shift+key) would fire while typing in any app.
    if !function_key && !(ctrl || mods.alt || cmd) {
        let combo = if parts.is_empty() {
            key.clone()
        } else {
            format!("{held}+{key}")
        };
        return Captured::Invalid(format!(
            "«{combo}» se activaría cada vez que escribes. Combínala con Ctrl, Alt o \
             {super_name}, o usa una tecla F."
        ));
    }
    parts.push(&key);
    Captured::Done(parts.join("+"))
}

/// Maps a Windows virtual-key code to the character Slint uses for the same
/// key, so that keys read straight from Windows go through [`capture`] too.
/// `None` for keys a shortcut cannot use.
// Used by the Windows keyboard hook; tested on every system.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn key_from_vk(vk: u32) -> Option<char> {
    Some(match vk {
        0x10 | 0xA0 => '\u{10}', // Shift
        0xA1 => '\u{15}',        // right Shift
        0x11 | 0xA2 => '\u{11}', // Control
        0xA3 => '\u{16}',        // right Control
        // Right Alt counts as Alt: RegisterHotKey does not tell them apart.
        0x12 | 0xA4 | 0xA5 => '\u{12}',
        0x5B => '\u{17}',                          // left Windows key
        0x5C => '\u{18}',                          // right Windows key
        0x14 => '\u{14}',                          // Caps Lock
        0x41..=0x5A => char::from_u32(vk + 0x20)?, // letters, as lowercase
        0x30..=0x39 => char::from_u32(vk)?,        // digits
        0x20 => ' ',
        0x70..=0x87 => char::from_u32(0xF704 + vk - 0x70)?, // F1..F24
        0x1B => '\u{1b}',
        0x0D => '\u{0a}',
        0x09 => '\u{09}',
        0x08 => '\u{08}',
        0x2E => '\u{7f}',
        0x2D => '\u{F727}', // Insert
        0x24 => '\u{F729}', // Home
        0x23 => '\u{F72B}', // End
        0x21 => '\u{F72C}', // Page Up
        0x22 => '\u{F72D}', // Page Down
        0x25 => '\u{F702}', // Left
        0x26 => '\u{F700}', // Up
        0x27 => '\u{F703}', // Right
        0x28 => '\u{F701}', // Down
        0x13 => '\u{F730}', // Pause
        _ => return None,
    })
}

/// Records a modifier key going down or up (Slint's key characters).
/// Returns whether `key` is a modifier.
// Used by the Windows keyboard hook; tested on every system.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn update_mods(mods: &mut Mods, key: char, pressed: bool) -> bool {
    match key {
        '\u{10}' | '\u{15}' => mods.shift = pressed,
        '\u{11}' | '\u{16}' => mods.control = pressed,
        '\u{12}' | '\u{13}' => mods.alt = pressed,
        '\u{17}' | '\u{18}' => mods.meta = pressed,
        '\u{14}' => {}
        _ => return false,
    }
    true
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
    HotKey::from_str(&normalised).map_err(|e| {
        eprintln!("invalid shortcut {spec}: {e}");
        format!("«{spec}» no es un atajo válido. Haz clic en el campo del atajo y pulsa otra combinación.")
    })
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

    fn mods(control: bool, alt: bool, shift: bool, meta: bool) -> Mods {
        Mods {
            control,
            alt,
            shift,
            meta,
        }
    }

    #[test]
    fn captures_combinations() {
        // On macOS Slint reports Cmd as `control`; this test checks the
        // other systems' names.
        if cfg!(target_os = "macos") {
            return;
        }
        let ctrl_alt = mods(true, true, false, false);
        assert_eq!(
            capture(" ", ctrl_alt),
            Captured::Done("Ctrl+Alt+Space".into())
        );
        assert_eq!(
            capture("d", mods(false, true, true, false)),
            Captured::Done("Alt+Shift+D".into())
        );
        assert_eq!(
            capture("\u{F70C}", Mods::default()),
            Captured::Done("F9".into())
        );
        assert_eq!(
            capture("\u{4}", mods(true, false, false, false)),
            Captured::Done("Ctrl+D".into())
        );
        assert_eq!(
            capture("\u{11}", ctrl_alt),
            Captured::Partial("Ctrl+Alt".into())
        );
        assert_eq!(capture("\u{1b}", Mods::default()), Captured::Cancel);
        assert!(matches!(
            capture("a", Mods::default()),
            Captured::Invalid(_)
        ));
        assert!(matches!(
            capture("A", mods(false, false, true, false)),
            Captured::Invalid(_)
        ));
        assert!(matches!(capture("ñ", ctrl_alt), Captured::Invalid(_)));
        for spec in ["Ctrl+Alt+Space", "Ctrl+D", "F9"] {
            assert!(parse(spec).is_ok(), "{spec}");
        }
        let Captured::Done(spec) = capture(" ", mods(false, false, false, true)) else {
            panic!("Super+Space should be captured");
        };
        assert!(parse(&spec).is_ok(), "{spec}");
    }

    #[test]
    fn windows_keys_go_through_capture() {
        if cfg!(target_os = "macos") {
            return;
        }
        let mut mods = Mods::default();
        // Ctrl (0xA2) and Alt (0xA4) down, then D (0x44).
        for vk in [0xA2, 0xA4] {
            let key = key_from_vk(vk).unwrap();
            assert!(update_mods(&mut mods, key, true));
            assert!(matches!(
                capture(&key.to_string(), mods),
                Captured::Partial(_)
            ));
        }
        assert_eq!(held_label(mods), "Ctrl+Alt");
        let d = key_from_vk(0x44).unwrap();
        assert!(!update_mods(&mut mods, d, true));
        assert_eq!(
            capture(&d.to_string(), mods),
            Captured::Done("Ctrl+Alt+D".into())
        );
        // Win (0x5B) + F (0x46) is captured too, even though the shell
        // would otherwise take it.
        let mut win = Mods::default();
        update_mods(&mut win, key_from_vk(0x5B).unwrap(), true);
        let f = key_from_vk(0x46).unwrap().to_string();
        let Captured::Done(spec) = capture(&f, win) else {
            panic!("Win+F should be captured");
        };
        assert!(spec.ends_with("+F") && parse(&spec).is_ok(), "{spec}");
        assert_eq!(
            capture(&key_from_vk(0x78).unwrap().to_string(), Mods::default()),
            Captured::Done("F9".into())
        );
        assert_eq!(key_from_vk(0xBA), None); // OEM key: layout-dependent
        // Releasing every modifier empties the preview.
        update_mods(&mut mods, key_from_vk(0xA2).unwrap(), false);
        update_mods(&mut mods, key_from_vk(0xA4).unwrap(), false);
        assert_eq!(held_label(mods), "");
    }

    #[test]
    fn errors_hide_debug_output() {
        let hotkey = parse("Ctrl+Alt+Space").unwrap();
        let message = friendly_error(
            "ctrl+alt+space",
            &global_hotkey::Error::AlreadyRegistered(hotkey),
        );
        assert!(message.contains("ya usa Ctrl+Alt+Space"), "{message}");
        assert!(!message.contains("HotKey"), "{message}");
    }

    #[test]
    fn labels_are_tidy() {
        assert_eq!(label("ctrl + alt+space"), "Ctrl+Alt+Space");
    }
}
