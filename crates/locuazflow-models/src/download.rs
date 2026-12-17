//! Downloading and installing models (feature `download`).
//!
//! This is the only code in LocuazFlow that opens a network connection. It
//! runs only when the user asks for a model, fetches exactly the catalog's
//! URL over HTTPS, sends no identifying data beyond what any HTTP client
//! sends, and refuses the file unless its SHA-256 matches the catalog.

use std::fs::File;
use std::io::{BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use sha2::{Digest, Sha256};

use crate::{ModelEntry, ModelError, ModelStore, hex};

/// What [`install`] is doing right now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// Receiving bytes.
    Downloading,
    /// Unpacking the verified archive.
    Unpacking,
}

/// Progress reported by [`install`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Progress {
    /// Current step.
    pub stage: Stage,
    /// Bytes received so far.
    pub downloaded: u64,
    /// Total size, when the server reports it.
    pub total: Option<u64>,
}

impl Progress {
    /// Fraction done in `0.0..=1.0`, if the total size is known.
    pub fn fraction(&self) -> Option<f32> {
        match self.stage {
            Stage::Unpacking => Some(1.0),
            Stage::Downloading => self
                .total
                .filter(|&t| t > 0)
                .map(|t| (self.downloaded as f64 / t as f64).min(1.0) as f32),
        }
    }
}

const CHUNK: usize = 256 * 1024;

/// Downloads `entry`, checks its SHA-256 and installs it into `store`.
///
/// Returns the installed path (see [`ModelStore::path_of`]). If the model is
/// already installed, returns at once without touching the network.
///
/// Set `cancel` from another thread to stop; the partial download is
/// deleted and [`ModelError::Cancelled`] is returned.
///
/// # Errors
///
/// [`ModelError::Network`] for connection or HTTP errors,
/// [`ModelError::HashMismatch`] if the file is not the one the catalog
/// describes, [`ModelError::Archive`] if it cannot be unpacked, and
/// [`ModelError::Io`] for disk errors.
pub fn install(
    entry: &ModelEntry,
    store: &ModelStore,
    cancel: &AtomicBool,
    mut progress: impl FnMut(Progress),
) -> Result<PathBuf, ModelError> {
    let target = store.path_of(entry);
    if target.exists() {
        return Ok(target);
    }
    check_url(&entry.url)?;
    let partial = store.partial_dir();
    std::fs::create_dir_all(&partial)?;
    let file = partial.join(format!("{}.download", entry.id));

    let result = fetch(entry, &file, cancel, &mut progress).and_then(|()| {
        progress(Progress {
            stage: Stage::Unpacking,
            downloaded: 0,
            total: None,
        });
        place(entry, &file, &partial, &target)
    });
    let _ = std::fs::remove_file(&file);
    // Remove the scratch directory if nothing else is in flight.
    let _ = std::fs::remove_dir(&partial);
    result.map(|()| target)
}

/// Only HTTPS, except plain HTTP to the loopback interface for tests.
fn check_url(url: &str) -> Result<(), ModelError> {
    let ok = url.starts_with("https://")
        || url.starts_with("http://127.0.0.1:")
        || url.starts_with("http://localhost:");
    if ok {
        Ok(())
    } else {
        Err(ModelError::Network(format!("refusing non-HTTPS URL {url}")))
    }
}

/// Use the operating system's trust store, so corporate proxies with their
/// own root certificate work.
#[cfg(not(target_os = "android"))]
fn root_certs() -> ureq::tls::RootCerts {
    ureq::tls::RootCerts::PlatformVerifier
}

/// On Android the platform verifier has to be set up from Java with the
/// app's `Context` before first use, so the app ships Mozilla's root
/// certificates (`webpki-roots`) instead. Model downloads only go to GitHub.
#[cfg(target_os = "android")]
fn root_certs() -> ureq::tls::RootCerts {
    ureq::tls::RootCerts::WebPki
}

fn agent() -> ureq::Agent {
    let tls = ureq::tls::TlsConfig::builder()
        .root_certs(root_certs())
        .build();
    let config = ureq::Agent::config_builder()
        .tls_config(tls)
        .timeout_connect(Some(Duration::from_secs(20)))
        // No limit on the body as a whole: a 600 MB model on a slow link can
        // take a long time, and the user can always cancel.
        .timeout_recv_body(None)
        .timeout_recv_response(Some(Duration::from_secs(60)))
        .user_agent("LocuazFlow")
        .build();
    ureq::Agent::new_with_config(config)
}

fn fetch(
    entry: &ModelEntry,
    file: &Path,
    cancel: &AtomicBool,
    progress: &mut impl FnMut(Progress),
) -> Result<(), ModelError> {
    let response = agent()
        .get(&entry.url)
        .call()
        .map_err(|e| ModelError::Network(e.to_string()))?;
    let total = response.body().content_length();
    let mut reader = response.into_body().into_reader();
    let mut out = BufWriter::new(File::create(file)?);
    let mut hasher = Sha256::new();
    let mut buf = vec![0_u8; CHUNK];
    let mut downloaded = 0_u64;
    progress(Progress {
        stage: Stage::Downloading,
        downloaded,
        total,
    });
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(ModelError::Cancelled);
        }
        let n = reader
            .read(&mut buf)
            .map_err(|e| ModelError::Network(e.to_string()))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        out.write_all(&buf[..n])?;
        downloaded += n as u64;
        progress(Progress {
            stage: Stage::Downloading,
            downloaded,
            total,
        });
    }
    out.flush()?;
    let actual = hex(&hasher.finalize());
    if !actual.eq_ignore_ascii_case(&entry.sha256) {
        return Err(ModelError::HashMismatch {
            expected: entry.sha256.clone(),
            actual,
        });
    }
    Ok(())
}

/// Moves a verified download into place, unpacking archives.
fn place(entry: &ModelEntry, file: &Path, partial: &Path, target: &Path) -> Result<(), ModelError> {
    if !entry.is_archive() {
        std::fs::rename(file, target)?;
        return Ok(());
    }
    let unpack_dir = partial.join(format!("{}.unpack", entry.id));
    let _ = std::fs::remove_dir_all(&unpack_dir);
    std::fs::create_dir_all(&unpack_dir)?;
    let result = (|| {
        let decoder = bzip2::read::BzDecoder::new(std::io::BufReader::new(File::open(file)?));
        // `unpack` refuses entries that would escape `unpack_dir`.
        tar::Archive::new(decoder)
            .unpack(&unpack_dir)
            .map_err(|e| ModelError::Archive(e.to_string()))?;
        let inner = unpack_dir.join(entry.install_name());
        if !inner.is_dir() {
            return Err(ModelError::Archive(format!(
                "archive does not contain `{}`",
                entry.install_name()
            )));
        }
        std::fs::rename(&inner, target)?;
        Ok(())
    })();
    let _ = std::fs::remove_dir_all(&unpack_dir);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;

    /// Serves `body` once on a random loopback port and returns the URL.
    fn serve_once(body: Vec<u8>, name: &str) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            while reader.read_line(&mut line).unwrap() > 2 {
                line.clear();
            }
            let mut stream = stream;
            // The client may hang up early (cancel test), so ignore errors.
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(&body);
        });
        format!("http://127.0.0.1:{port}/{name}")
    }

    fn sha(bytes: &[u8]) -> String {
        hex(&Sha256::digest(bytes))
    }

    fn entry(url: String, sha256: String, unpacked_dir: Option<&str>) -> ModelEntry {
        ModelEntry {
            id: "test-model".into(),
            name: "Test".into(),
            engine: "parakeet".into(),
            url,
            sha256,
            size_mb: 1,
            unpacked_dir: unpacked_dir.map(Into::into),
            license: "MIT".into(),
            attribution: None,
            languages: vec!["es".into()],
            min_device: "mobile-low".into(),
        }
    }

    fn tar_bz2(dir: &str, files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut tar = tar::Builder::new(Vec::new());
        for (name, data) in files {
            let mut header = tar::Header::new_gnu();
            header.set_size(data.len() as u64);
            header.set_mode(0o644);
            header.set_cksum();
            tar.append_data(&mut header, format!("{dir}/{name}"), *data)
                .unwrap();
        }
        let tar = tar.into_inner().unwrap();
        let mut out = Vec::new();
        bzip2::read::BzEncoder::new(&tar[..], bzip2::Compression::fast())
            .read_to_end(&mut out)
            .unwrap();
        out
    }

    fn temp_store(tag: &str) -> ModelStore {
        let root = std::env::temp_dir().join(format!(
            "locuazflow-dl-{tag}-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        ModelStore::new(root)
    }

    #[test]
    fn installs_a_verified_archive() {
        let archive = tar_bz2(
            "modelo",
            &[("tokens.txt", b"a b c"), ("encoder.onnx", b"x")],
        );
        let url = serve_once(archive.clone(), "modelo.tar.bz2");
        let entry = entry(url, sha(&archive), Some("modelo"));
        let store = temp_store("ok");
        let mut last = None;
        let path = install(&entry, &store, &AtomicBool::new(false), |p| last = Some(p)).unwrap();
        assert_eq!(std::fs::read(path.join("tokens.txt")).unwrap(), b"a b c");
        assert!(store.is_installed(&entry));
        assert!(!store.partial_dir().exists());
        assert_eq!(last.unwrap().stage, Stage::Unpacking);
        // A second call finds it installed and does not hit the network.
        install(&entry, &store, &AtomicBool::new(false), |_| {}).unwrap();
        std::fs::remove_dir_all(store.root()).ok();
    }

    #[test]
    fn installs_a_single_file() {
        let body = b"onnx bytes".to_vec();
        let url = serve_once(body.clone(), "silero_vad.onnx");
        let entry = entry(url, sha(&body), None);
        let store = temp_store("file");
        let path = install(&entry, &store, &AtomicBool::new(false), |_| {}).unwrap();
        assert!(path.ends_with("silero_vad.onnx"));
        assert_eq!(std::fs::read(path).unwrap(), body);
        std::fs::remove_dir_all(store.root()).ok();
    }

    #[test]
    fn rejects_a_wrong_hash_and_leaves_nothing_behind() {
        let archive = tar_bz2("modelo", &[("tokens.txt", b"a")]);
        let url = serve_once(archive, "modelo.tar.bz2");
        let entry = entry(url, "0".repeat(64), Some("modelo"));
        let store = temp_store("hash");
        let err = install(&entry, &store, &AtomicBool::new(false), |_| {}).unwrap_err();
        assert!(matches!(err, ModelError::HashMismatch { .. }), "{err}");
        assert!(!store.is_installed(&entry));
        assert!(!store.partial_dir().exists());
        std::fs::remove_dir_all(store.root()).ok();
    }

    #[test]
    fn can_be_cancelled() {
        let body = vec![0_u8; 4 * CHUNK];
        let url = serve_once(body.clone(), "big.onnx");
        let entry = entry(url, sha(&body), None);
        let store = temp_store("cancel");
        let cancel = AtomicBool::new(false);
        let err = install(&entry, &store, &cancel, |p| {
            if p.downloaded > 0 {
                cancel.store(true, Ordering::Relaxed);
            }
        })
        .unwrap_err();
        assert!(matches!(err, ModelError::Cancelled));
        assert!(!store.is_installed(&entry));
        std::fs::remove_dir_all(store.root()).ok();
    }

    #[test]
    fn refuses_plain_http() {
        let entry = entry("http://example.com/x.onnx".into(), "0".repeat(64), None);
        let err = install(&entry, &temp_store("http"), &AtomicBool::new(false), |_| {});
        assert!(matches!(err, Err(ModelError::Network(_))));
    }

    #[test]
    fn progress_fraction() {
        let p = Progress {
            stage: Stage::Downloading,
            downloaded: 50,
            total: Some(200),
        };
        assert_eq!(p.fraction(), Some(0.25));
        assert_eq!(Progress { total: None, ..p }.fraction(), None);
    }
}
