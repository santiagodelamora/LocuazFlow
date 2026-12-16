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
        /// Only run models whose directory or file name contains this text.
        #[arg(long)]
        only: Option<String>,
        /// Leave the transcripts out of the table.
        #[arg(long)]
        no_text: bool,
        /// WAV files to transcribe. A `.txt` file with the same name, if
        /// present, is the reference text used to compute the WER.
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
            only,
            no_text,
            files,
        } => bench(
            &models_dir,
            &BenchOptions {
                language,
                threads,
                only,
                show_text: !no_text,
            },
            &files,
        )?,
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

struct BenchOptions {
    language: String,
    threads: u16,
    only: Option<String>,
    show_text: bool,
}

struct Clip {
    name: String,
    audio: locuazflow_audio::AudioBuffer,
    reference: Option<String>,
}

/// Runs every model over every clip, the way the desktop app does
/// (silence trimmed, long audio cut at pauses), and prints Markdown tables:
/// one row per clip, then one summary row per model.
fn bench(models_dir: &Path, options: &BenchOptions, files: &[PathBuf]) -> Result<()> {
    let mut models = discover_models(models_dir)?;
    if let Some(only) = &options.only {
        models.retain(|(_, path)| path.to_string_lossy().contains(only.as_str()));
    }
    if models.is_empty() {
        bail!("no models found in {}", models_dir.display());
    }
    let clips = files
        .iter()
        .map(|f| {
            let audio = read_wav(f).with_context(|| format!("reading {}", f.display()))?;
            let reference = std::fs::read_to_string(f.with_extension("txt")).ok();
            let name = f
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            Ok(Clip {
                name,
                audio,
                reference,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    let segment = SegmentOptions::default();

    let text_header = if options.show_text { " Texto |" } else { "" };
    let text_rule = if options.show_text { "---|" } else { "" };
    println!("| Modelo | Archivo | Audio (s) | Carga (s) | Proceso (s) | RTF | WER |{text_header}");
    println!("|---|---|---|---|---|---|---|{text_rule}");
    let mut summary = Vec::new();
    for (kind, path) in models {
        let engine_options = EngineOptions {
            language: Some(options.language.clone()),
            threads: options.threads,
        };
        let load_start = std::time::Instant::now();
        let engine: Box<dyn SpeechEngine> =
            match locuazflow_engine::load(kind, &path, &engine_options) {
                Ok(e) => e,
                Err(e) => {
                    eprintln!("omitido {}: {e}", path.display());
                    continue;
                }
            };
        let load_seconds = load_start.elapsed().as_secs_f32();
        // Warm-up run so the first measured clip is not penalised by lazy init.
        if let Some(clip) = clips.first() {
            engine.transcribe_segmented(&clip.audio, &segment)?;
        }
        let (mut audio_total, mut processing_total) = (0.0_f32, 0.0_f32);
        let (mut errors_total, mut words_total) = (0_usize, 0_usize);
        for clip in &clips {
            let t = engine.transcribe_segmented(&clip.audio, &segment)?;
            audio_total += t.audio_seconds;
            processing_total += t.processing_seconds;
            let wer = clip.reference.as_deref().map(|r| {
                let (errors, words) = locuazflow_text::wer::word_errors(r, &t.text);
                errors_total += errors;
                words_total += words;
                format_wer(errors, words)
            });
            let text = if options.show_text {
                format!(" {} |", t.text.replace('|', "\\|"))
            } else {
                String::new()
            };
            println!(
                "| {} | {} | {:.1} | {:.1} | {:.2} | {:.3} | {} |{text}",
                engine.name(),
                clip.name,
                t.audio_seconds,
                load_seconds,
                t.processing_seconds,
                t.real_time_factor().unwrap_or(f32::NAN),
                wer.unwrap_or_else(|| "–".into()),
            );
        }
        summary.push(format!(
            "| {} | {:.1} | {:.1} | {:.1} | {:.3} | {} |",
            engine.name(),
            load_seconds,
            audio_total,
            processing_total,
            if audio_total > 0.0 {
                processing_total / audio_total
            } else {
                f32::NAN
            },
            if words_total > 0 {
                format_wer(errors_total, words_total)
            } else {
                "–".into()
            }
        ));
    }
    println!();
    println!("| Modelo | Carga (s) | Audio total (s) | Proceso total (s) | RTF | WER total |");
    println!("|---|---|---|---|---|---|");
    for row in summary {
        println!("{row}");
    }
    Ok(())
}

fn format_wer(errors: usize, words: usize) -> String {
    format!(
        "{:.1} % ({errors}/{words})",
        100.0 * errors as f32 / words.max(1) as f32
    )
}
