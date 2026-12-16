//! Per-user directories, from environment variables only.
//!
//! These follow each platform's conventions without pulling in a crate:
//!
//! | OS      | Data (models)                       | Config                              |
//! |---------|-------------------------------------|-------------------------------------|
//! | Linux   | `$XDG_DATA_HOME` or `~/.local/share` | `$XDG_CONFIG_HOME` or `~/.config`   |
//! | macOS   | `~/Library/Application Support`     | `~/Library/Application Support`     |
//! | Windows | `%LOCALAPPDATA%`                    | `%APPDATA%`                         |
//!
//! Each function appends the app's folder: `locuazflow` on Linux and
//! `LocuazFlow` on macOS and Windows.

use std::path::PathBuf;

/// Folder name used under the platform directories.
pub const APP_DIR: &str = if cfg!(any(target_os = "macos", target_os = "windows")) {
    "LocuazFlow"
} else {
    "locuazflow"
};

fn env_dir(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
}

fn home() -> Option<PathBuf> {
    env_dir("HOME").or_else(|| env_dir("USERPROFILE"))
}

/// Where large per-user data (models) goes, or `None` if the environment
/// names no home directory.
pub fn data_dir() -> Option<PathBuf> {
    let base = if cfg!(target_os = "windows") {
        env_dir("LOCALAPPDATA")
    } else if cfg!(target_os = "macos") {
        home().map(|h| h.join("Library/Application Support"))
    } else {
        env_dir("XDG_DATA_HOME").or_else(|| home().map(|h| h.join(".local/share")))
    };
    base.map(|b| b.join(APP_DIR))
}

/// Where settings go, or `None` if the environment names no home directory.
pub fn config_dir() -> Option<PathBuf> {
    let base = if cfg!(target_os = "windows") {
        env_dir("APPDATA")
    } else if cfg!(target_os = "macos") {
        home().map(|h| h.join("Library/Application Support"))
    } else {
        env_dir("XDG_CONFIG_HOME").or_else(|| home().map(|h| h.join(".config")))
    };
    base.map(|b| b.join(APP_DIR))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn directories_end_with_the_app_folder() {
        // CI always has a home directory.
        assert!(data_dir().unwrap().ends_with(APP_DIR));
        assert!(config_dir().unwrap().ends_with(APP_DIR));
    }
}
