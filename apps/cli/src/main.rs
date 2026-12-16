//! `locuazflow`: command-line prototype for LocuazFlow.
//!
//! It exists to answer the phase-0 question: can each model transcribe
//! Spanish on this machine faster than real time? Everything runs locally;
//! the only command that opens a network connection is `models --download`,
//! which fetches a catalog model and checks its SHA-256.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use locuazflow_audio::read_wav;
use locuazflow_audio::segment::SegmentOptions;
use locuazflow_engine::{EngineKind, EngineOptions, SpeechEngine};
use locuazflow_models::{Catalog, ModelStore};

#[derive(Parser)]
#[command(
    name = "locuazflow",
    version,
    about = "Dictado por voz 100% local (prototipo)"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Transcribe one or more WAV files with one model.
    Transcribe {
        /// Engine: parakeet, whisper-onnx or whisper-cpp.
        #[arg(long, default_value = "parakeet")]
        engine: String,
        /// Model directory (sherpa-onnx) or file (whisper.cpp).
        #[arg(long)]
        model: PathBuf,
        /// Language code, e.g. `es`. Whisper only; Parakeet detects it.
        #[arg(long)]
        language: Option<String>,
        /// CPU threads.
        #[arg(long, default_value_t = 4)]
        threads: u16,
        /// Print the engine's text without voice commands or capitalisation.
        #[arg(long)]
        raw: bool,
        /// WAV files to transcribe.
        #[arg(required = true)]
        files: Vec<PathBuf>,
    },
    /// Run every model found in a directory over the given WAV files and
    /// print a Markdown table with speed and output.
    Bench {
        /// Directory holding unpacked model directories (and/or GGML files).
        #[arg(long)]
        models_dir: PathBuf,
        /// Language code passed to Whisper models.
        #[arg(long, default_value = "es")]
        language: String,
        /// CPU threads.
        #[arg(long, default_value_t = 4)]
        threads: u16,
        /// WAV files to transcribe.
        #[arg(required = true)]
        files: Vec<PathBuf>,
    },
    /// Record from the default microphone into a WAV file.
    #[cfg(feature = "mic")]
    Record {
        /// Seconds to record.
        #[arg(long, default_value_t = 10)]
        seconds: u64,
        /// Output WAV path.
        #[arg(long, default_value = "grabacion.wav")]
        out: PathBuf,
    },
    /// Show the bundled model catalog, download a model, or verify a file.
    Models {
        /// Verify `FILE` against the catalog hash of `ID`.
        #[arg(long, num_args = 2, value_names = ["ID", "FILE"])]
        verify: Option<Vec<String>>,
        /// Download, verify and install the model `ID` (the only command that
        /// uses the network).
        #[cfg(feature = "download")]
        #[arg(long, value_name = "ID", conflicts_with = "verify")]
        download: Option<String>,
        /// Models directory. Defaults to the per-user data directory, or
        /// `LOCUAZFLOW_MODELS_DIR`.
        #[arg(long)]
        dir: Option<PathBuf>,
    },
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::Transcribe {
            engine,
            model,
            language,
            threads,
            raw,
            files,
        } => {
            let kind =
                EngineKind::parse(&engine).with_context(|| format!("unknown engine `{engine}`"))?;
            let engine =
                locuazflow_engine::load(kind, &model, &EngineOptions { language, threads })?;
            for file in files {
                let audio =
                    read_wav(&file).with_context(|| format!("reading {}", file.display()))?;
                // Long files are cut at pauses into chunks of up to 20 s.
                let t = engine.transcribe_segmented(&audio, &SegmentOptions::default())?;
                let text = if raw {
                    t.text.clone()
                } else {
                    locuazflow_text::postprocess(&t.text, &Default::default())
                };
                println!("{text}");
                eprintln!(
                    "[{}] {}: {:.1} s de audio en {:.2} s (RTF {:.3})",
                    engine.name(),
                    file.display(),
                    t.audio_seconds,
                    t.processing_seconds,
                    t.real_time_factor().unwrap_or(f32::NAN)
                );
            }
        }
        Command::Bench {
            models_dir,
            language,
            threads,
            files,
        } => bench(&models_dir, &language, threads, &files)?,
        #[cfg(feature = "mic")]
        Command::Record { seconds, out } => {
            eprintln!("Grabando {seconds} s del micrófono predeterminado…");
            let audio = locuazflow_audio::capture::record(std::time::Duration::from_secs(seconds))?;
            locuazflow_audio::write_wav(&out, &audio.to_engine_format())?;
            eprintln!("Guardado en {}", out.display());
        }
        Command::Models {
            verify,
            #[cfg(feature = "download")]
            download,
            dir,
        } => {
            let catalog = Catalog::bundled();
            let store = dir.map_or_else(ModelStore::default_location, ModelStore::new);
            #[cfg(feature = "download")]
            if let Some(id) = download {
                let entry = catalog.get(&id)?;
                let path = download_model(entry, &store)?;
                println!("{}", path.display());
                return Ok(());
            }
            if let Some(args) = verify {
                let entry = catalog.get(&args[0])?;
                let ok = locuazflow_models::verify(entry, &args[1])?;
                println!(
                    "{}",
                    if ok {
                        "OK: el hash coincide"
                    } else {
                        "ERROR: el hash NO coincide"
                    }
                );
                if !ok {
                    std::process::exit(1);
                }
            } else {
                println!("Carpeta de modelos: {}\n", store.root().display());
                println!("| id | motor | tamaño | licencia | instalado | idiomas |");
                println!("|---|---|---|---|---|---|");
                for m in &catalog.models {
                    println!(
                        "| {} | {} | {} MB | {} | {} | {} |",
                        m.id,
                        m.engine,
                        m.size_mb,
                        m.license,
                        if store.is_installed(m) { "sí" } else { "no" },
                        m.languages.join(", ")
                    );
                }
            }
        }
    }
    Ok(())
}

/// Downloads `entry` into `store`, printing progress to stderr.
#[cfg(feature = "download")]
fn download_model(entry: &locuazflow_models::ModelEntry, store: &ModelStore) -> Result<PathBuf> {
    use locuazflow_models::download::{Stage, install};
    use std::io::Write;

    eprintln!(
        "Descargando {} ({} MB) de {}",
        entry.name, entry.size_mb, entry.url
    );
    eprintln!("Licencia: {}", entry.license);
    if let Some(credit) = &entry.attribution {
        eprintln!("Atribución: {credit}");
    }
    let cancel = std::sync::atomic::AtomicBool::new(false);
    let mut last_percent = None;
    let path = install(entry, store, &cancel, |p| match p.stage {
        Stage::Downloading => {
            let percent = p.fraction().map(|f| (f * 100.0) as u32);
            if percent != last_percent {
                last_percent = percent;
                eprint!(
                    "\r  {:>4} MB {}",
                    p.downloaded / 1_000_000,
                    percent.map(|v| format!("({v} %)")).unwrap_or_default()
                );
                let _ = std::io::stderr().flush();
            }
        }
        Stage::Unpacking => eprintln!("\n  Hash SHA-256 correcto. Descomprimiendo…"),
    })?;
    eprintln!("Instalado en {}", path.display());
    Ok(path)
}

/// Finds models under `dir` and returns `(kind, path)` pairs in a stable order.
fn discover_models(dir: &Path) -> Result<Vec<(EngineKind, PathBuf)>> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir).with_context(|| format!("reading {}", dir.display()))? {
        let path = entry?.path();
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        if path.is_dir() && name.contains("parakeet") {
            found.push((EngineKind::Parakeet, path));
        } else if path.is_dir() && name.contains("whisper") {
            found.push((EngineKind::WhisperOnnx, path));
        } else if path.is_file()
            && name.starts_with("ggml")
            && (name.ends_with(".bin") || name.ends_with(".gguf"))
        {
            found.push((EngineKind::WhisperCpp, path));
        }
    }
    found.sort_by(|a, b| a.1.cmp(&b.1));
    Ok(found)
}

fn bench(models_dir: &Path, language: &str, threads: u16, files: &[PathBuf]) -> Result<()> {
    let models = discover_models(models_dir)?;
    if models.is_empty() {
        bail!("no models found in {}", models_dir.display());
    }
    let clips = files
        .iter()
        .map(|f| {
            Ok((
                f,
                read_wav(f).with_context(|| format!("reading {}", f.display()))?,
            ))
        })
        .collect::<Result<Vec<_>>>()?;

    println!("| Modelo | Archivo | Audio (s) | Carga (s) | Proceso (s) | RTF | Texto |");
    println!("|---|---|---|---|---|---|---|");
    for (kind, path) in models {
        let options = EngineOptions {
            language: Some(language.to_owned()),
            threads,
        };
        let load_start = std::time::Instant::now();
        let engine: Box<dyn SpeechEngine> = match locuazflow_engine::load(kind, &path, &options) {
            Ok(e) => e,
            Err(e) => {
                eprintln!("omitido {}: {e}", path.display());
                continue;
            }
        };
        let load_seconds = load_start.elapsed().as_secs_f32();
        // Warm-up run so the first measured clip is not penalised by lazy init.
        if let Some((_, audio)) = clips.first() {
            engine.transcribe(audio)?;
        }
        for (file, audio) in &clips {
            let t = engine.transcribe(audio)?;
            println!(
                "| {} | {} | {:.1} | {:.1} | {:.2} | {:.3} | {} |",
                engine.name(),
                file.file_name()
                    .map(|n| n.to_string_lossy())
                    .unwrap_or_default(),
                t.audio_seconds,
                load_seconds,
                t.processing_seconds,
                t.real_time_factor().unwrap_or(f32::NAN),
                t.text.replace('|', "\\|")
            );
        }
    }
    Ok(())
}
