//! Where downloaded models live on disk.

use std::path::{Path, PathBuf};

use crate::ModelEntry;

/// Environment variable that overrides [`ModelStore::default_root`].
pub const MODELS_DIR_ENV: &str = "LOCUAZFLOW_MODELS_DIR";

/// A directory that holds installed models, one sub-directory (or file) per
/// catalog entry.
///
/// Installing is atomic: a download is unpacked under `.partial/` and only
/// renamed into place once its hash matched, so anything found at
/// [`ModelStore::path_of`] is complete.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelStore {
    root: PathBuf,
}

impl ModelStore {
    /// A store rooted at `root`. Nothing is created until a model is
    /// installed.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// The per-user default location:
    ///
    /// | OS      | Path                                                  |
    /// |---------|-------------------------------------------------------|
    /// | Linux   | `$XDG_DATA_HOME/locuazflow/models` (`~/.local/share`) |
    /// | macOS   | `~/Library/Application Support/LocuazFlow/models`     |
    /// | Windows | `%LOCALAPPDATA%\LocuazFlow\models`                    |
    ///
    /// `LOCUAZFLOW_MODELS_DIR` overrides it. Falls back to `./models` if the
    /// OS reports no data directory.
    pub fn default_root() -> PathBuf {
        if let Some(dir) = std::env::var_os(MODELS_DIR_ENV).filter(|d| !d.is_empty()) {
            return PathBuf::from(dir);
        }
        let app = if cfg!(any(target_os = "macos", target_os = "windows")) {
            "LocuazFlow"
        } else {
            "locuazflow"
        };
        dirs::data_local_dir()
            .map(|d| d.join(app).join("models"))
            .unwrap_or_else(|| PathBuf::from("models"))
    }

    /// A store at [`ModelStore::default_root`].
    pub fn default_location() -> Self {
        Self::new(Self::default_root())
    }

    /// The store's directory.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Where `entry` is (or would be) installed: its unpacked directory for
    /// archives, or the downloaded file's name otherwise.
    pub fn path_of(&self, entry: &ModelEntry) -> PathBuf {
        self.root.join(entry.install_name())
    }

    /// Whether `entry` is installed in this store.
    pub fn is_installed(&self, entry: &ModelEntry) -> bool {
        self.path_of(entry).exists()
    }

    /// Deletes an installed model. Does nothing if it is not installed.
    ///
    /// # Errors
    ///
    /// Returns the I/O error if the files cannot be removed.
    pub fn remove(&self, entry: &ModelEntry) -> std::io::Result<()> {
        let path = self.path_of(entry);
        if path.is_dir() {
            std::fs::remove_dir_all(path)
        } else if path.exists() {
            std::fs::remove_file(path)
        } else {
            Ok(())
        }
    }

    /// Scratch directory for downloads in progress.
    pub(crate) fn partial_dir(&self) -> PathBuf {
        self.root.join(".partial")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Catalog;

    #[test]
    fn archive_models_install_to_their_unpacked_dir() {
        let catalog = Catalog::bundled();
        let entry = catalog.get("parakeet-tdt-0.6b-v3-int8").unwrap();
        let store = ModelStore::new("/tmp/store");
        assert_eq!(
            store.path_of(entry),
            Path::new("/tmp/store/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8")
        );
    }

    #[test]
    fn install_state_follows_the_files() {
        let root = std::env::temp_dir().join(format!("locuazflow-store-{}", std::process::id()));
        let store = ModelStore::new(&root);
        let catalog = Catalog::bundled();
        let entry = catalog.get("whisper-tiny-onnx").unwrap();
        assert!(!store.is_installed(entry));
        std::fs::create_dir_all(store.path_of(entry)).unwrap();
        std::fs::write(store.path_of(entry).join("tokens.txt"), b"x").unwrap();
        assert!(store.is_installed(entry));
        store.remove(entry).unwrap();
        assert!(!store.is_installed(entry));
        store.remove(entry).unwrap();
        std::fs::remove_dir_all(root).ok();
    }
}
