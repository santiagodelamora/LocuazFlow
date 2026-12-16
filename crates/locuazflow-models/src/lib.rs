//! Model catalog and integrity checks for LocuazFlow.
//!
//! The catalog (`models/catalog.toml`) lists every model the apps can offer,
//! with its download URL, SHA-256 and licence. This crate reads the catalog,
//! knows where models are installed ([`ModelStore`]) and verifies files.
//!
//! With the `download` feature it can also fetch a model ([`download`]).
//! That is the only network access in the whole project, and it always
//! starts from an explicit user action. Builds without the feature contain
//! no network code at all.

use std::io::Read;
use std::path::Path;

use serde::Deserialize;
use sha2::{Digest, Sha256};

#[cfg(feature = "download")]
pub mod download;
mod store;

pub use store::{MODELS_DIR_ENV, ModelStore};

/// The catalog that ships with this build.
pub const BUNDLED_CATALOG: &str = include_str!("../../../models/catalog.toml");

/// Errors from reading the catalog or checking a file.
#[derive(Debug, thiserror::Error)]
pub enum ModelError {
    /// The catalog is not valid TOML or misses fields.
    #[error("invalid model catalog: {0}")]
    Catalog(#[from] toml::de::Error),
    /// The file could not be read.
    #[error("could not read model file: {0}")]
    Io(#[from] std::io::Error),
    /// No model has this identifier.
    #[error("unknown model `{0}`")]
    Unknown(String),
    /// The download failed: no connection, HTTP error or interrupted.
    #[error("download failed: {0}")]
    Network(String),
    /// The downloaded file is not the one the catalog describes.
    #[error("downloaded file has SHA-256 {actual}, expected {expected}")]
    HashMismatch {
        /// Hash from the catalog.
        expected: String,
        /// Hash of what arrived.
        actual: String,
    },
    /// The archive could not be unpacked.
    #[error("could not unpack model: {0}")]
    Archive(String),
    /// The user cancelled the download.
    #[error("download cancelled")]
    Cancelled,
}

/// One downloadable model.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct ModelEntry {
    /// Stable identifier used in settings, e.g. `parakeet-tdt-0.6b-v3-int8`.
    pub id: String,
    /// Name shown to users.
    pub name: String,
    /// Engine that runs it: `parakeet`, `whisper-onnx` or `whisper-cpp`.
    pub engine: String,
    /// Archive or file to download.
    pub url: String,
    /// SHA-256 of the downloaded archive or file, lowercase hex.
    pub sha256: String,
    /// Download size in megabytes (approximate, for the UI).
    pub size_mb: u32,
    /// Directory the archive unpacks to, for archive downloads.
    pub unpacked_dir: Option<String>,
    /// SPDX identifier of the model weights' licence.
    pub license: String,
    /// Who must be credited, for licences that require attribution.
    pub attribution: Option<String>,
    /// Language codes the model supports, or `["*"]` for many.
    pub languages: Vec<String>,
    /// Smallest device class it is recommended for: `mobile-low`,
    /// `mobile-high`, `desktop-low` or `desktop-high`.
    pub min_device: String,
}

impl ModelEntry {
    /// Whether the download is a `.tar.bz2` archive to unpack.
    pub fn is_archive(&self) -> bool {
        self.url.ends_with(".tar.bz2")
    }

    /// Name of the installed directory (archives) or file (anything else).
    pub fn install_name(&self) -> String {
        match &self.unpacked_dir {
            Some(dir) if self.is_archive() => dir.clone(),
            _ => self
                .url
                .rsplit('/')
                .next()
                .filter(|n| !n.is_empty())
                .unwrap_or(&self.id)
                .to_owned(),
        }
    }
}

/// The parsed catalog.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Catalog {
    /// Every model, in display order.
    #[serde(rename = "model")]
    pub models: Vec<ModelEntry>,
}

impl Catalog {
    /// Parses a catalog from TOML text.
    ///
    /// # Errors
    ///
    /// Returns [`ModelError::Catalog`] for malformed input.
    pub fn parse(text: &str) -> Result<Self, ModelError> {
        Ok(toml::from_str(text)?)
    }

    /// The catalog compiled into this build.
    ///
    /// # Panics
    ///
    /// Never in a released build: a test checks the bundled file parses.
    pub fn bundled() -> Self {
        Self::parse(BUNDLED_CATALOG).expect("bundled catalog is valid")
    }

    /// Looks a model up by identifier.
    ///
    /// # Errors
    ///
    /// Returns [`ModelError::Unknown`] if no model has that identifier.
    pub fn get(&self, id: &str) -> Result<&ModelEntry, ModelError> {
        self.models
            .iter()
            .find(|m| m.id == id)
            .ok_or_else(|| ModelError::Unknown(id.to_owned()))
    }
}

/// Computes the lowercase hex SHA-256 of a file.
///
/// # Errors
///
/// Returns [`ModelError::Io`] if the file cannot be read.
pub fn sha256_file(path: impl AsRef<Path>) -> Result<String, ModelError> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0_u8; 1 << 20];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex(&hasher.finalize()))
}

/// Checks a downloaded file against the catalog entry's hash.
///
/// # Errors
///
/// Returns [`ModelError::Io`] if the file cannot be read.
pub fn verify(entry: &ModelEntry, path: impl AsRef<Path>) -> Result<bool, ModelError> {
    Ok(sha256_file(path)?.eq_ignore_ascii_case(&entry.sha256))
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    bytes
        .iter()
        .fold(String::with_capacity(bytes.len() * 2), |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_catalog_parses_and_has_unique_ids() {
        let catalog = Catalog::bundled();
        assert!(!catalog.models.is_empty());
        let mut ids: Vec<_> = catalog.models.iter().map(|m| &m.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), catalog.models.len());
    }

    #[test]
    fn every_entry_is_well_formed() {
        for m in Catalog::bundled().models {
            assert_eq!(m.sha256.len(), 64, "{} sha256", m.id);
            assert!(
                m.sha256.chars().all(|c| c.is_ascii_hexdigit()),
                "{} sha256",
                m.id
            );
            assert!(m.url.starts_with("https://"), "{} url", m.id);
            assert!(
                ["parakeet", "whisper-onnx", "whisper-cpp"].contains(&m.engine.as_str()),
                "{} engine",
                m.id
            );
            if m.is_archive() {
                assert!(m.unpacked_dir.is_some(), "{} needs unpacked_dir", m.id);
            }
            if m.license.starts_with("CC-BY") {
                assert!(m.attribution.is_some(), "{} needs attribution", m.id);
            }
        }
    }

    #[test]
    fn unknown_model_is_an_error() {
        assert!(matches!(
            Catalog::bundled().get("nope"),
            Err(ModelError::Unknown(_))
        ));
    }

    #[test]
    fn sha256_of_known_content() {
        let path = std::env::temp_dir().join(format!("locuazflow-sha-{}", std::process::id()));
        std::fs::write(&path, b"abc").unwrap();
        assert_eq!(
            sha256_file(&path).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        std::fs::remove_file(path).ok();
    }
}
