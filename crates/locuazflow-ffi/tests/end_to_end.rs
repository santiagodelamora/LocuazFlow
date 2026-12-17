//! Downloads the default model and transcribes its Spanish sample, through
//! the same calls the Android app makes. Ignored by default because it
//! downloads ~466 MB; run it with:
//!
//! ```sh
//! LOCUAZFLOW_MODELS_DIR=/some/dir cargo test -p locuazflow-ffi --release \
//!     --test end_to_end -- --ignored --nocapture
//! ```

use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};

use locuazflow_ffi::{Dictation, InstallListener, InstallProgress};

struct Printer(AtomicU32, Mutex<bool>);

impl InstallListener for Printer {
    fn on_progress(&self, p: InstallProgress) {
        let percent = (p.fraction.unwrap_or(0.0) * 100.0) as u32;
        if p.unpacking {
            let mut said = self.1.lock().unwrap();
            if !*said {
                eprintln!("unpacking…");
                *said = true;
            }
        } else if percent >= self.0.load(Ordering::Relaxed) + 10 {
            self.0.store(percent, Ordering::Relaxed);
            eprintln!("downloaded {percent} %");
        }
    }
}

#[test]
#[ignore = "downloads a 466 MB model"]
fn downloads_loads_and_transcribes_the_default_model() {
    let dir = std::env::var("LOCUAZFLOW_MODELS_DIR").unwrap_or_else(|_| {
        std::env::temp_dir()
            .join("locuazflow-ffi-e2e")
            .display()
            .to_string()
    });
    let d = Dictation::new(dir, 4, None);
    let id = d.default_model_id();
    d.install_model(
        id.clone(),
        Box::new(Printer(AtomicU32::new(0), Mutex::new(false))),
    )
    .expect("install");
    assert!(d.is_installed(id.clone()).unwrap());
    d.load_model(id.clone()).expect("load");
    assert_eq!(d.loaded_model(), Some(id.clone()));
    let wav = format!("{}/test_wavs/es.wav", d.model_path(id).unwrap());
    let t = d.transcribe_wav(wav).expect("transcribe");
    eprintln!("{t:?}");
    assert!(!t.text.is_empty());
}
