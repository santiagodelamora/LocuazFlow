//! LocuazFlow desktop app.
//!
//! Press the global shortcut in any app, speak, press it again: the audio is
//! transcribed on this computer and the text is pasted where the cursor is.
//! Models are downloaded from the Models tab, the only network access.
//!
//! `locuazflow-desktop --toggle` starts or stops a dictation in the running
//! instance (for desktops where global shortcuts are not available).

// Release builds on Windows are GUI apps: no console window behind the UI.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use locuazflow_audio::capture::Recorder;
use locuazflow_audio::feedback::beep;
use locuazflow_audio::segment::SegmentOptions;
use locuazflow_engine::{EngineKind, EngineOptions, SpeechEngine};
use locuazflow_models::download::{Progress, Stage, install};
use locuazflow_models::{Catalog, ModelEntry, ModelStore};
use slint::{ComponentHandle, Model, ModelRc, SharedString, Timer, TimerMode, VecModel};

#[cfg(windows)]
mod capture_windows;
mod hotkey;
mod insert;
mod ipc;
mod settings;

mod ui {
    //! Rust code generated from `ui/app.slint`.
    #![allow(missing_docs, clippy::all)]
    slint::include_modules!();
}

use insert::{Inserter, Outcome};
use settings::{DesktopSettings, HotkeyMode, InsertMode};
use ui::{AppWindow, ModelRow, Phase};

/// Recordings shorter than this are treated as an accidental key press.
const MIN_RECORDING: Duration = Duration::from_millis(300);

/// Where a dictation was started from. Text is pasted into the active app
/// only for the shortcut: after a click in our window, the window itself
/// has the focus.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Source {
    Shortcut,
    Window,
}

struct LoadedEngine {
    model_id: String,
    engine: Box<dyn SpeechEngine>,
}

struct App {
    window: slint::Weak<AppWindow>,
    settings: RefCell<DesktopSettings>,
    catalog: Catalog,
    store: ModelStore,
    engine: Arc<Mutex<Option<LoadedEngine>>>,
    /// Bumped on every engine load so a slow, outdated load is discarded.
    engine_generation: Cell<u64>,
    loading: Cell<bool>,
    recorder: RefCell<Option<(Recorder, Instant, Source)>>,
    busy: Cell<bool>,
    inserter: RefCell<Inserter>,
    hotkeys: RefCell<Option<hotkey::Hotkeys>>,
    /// Modifiers held while recording a shortcut, for the "Ctrl+Alt+…" hint.
    capture_peak: RefCell<String>,
    /// Recording reads the keyboard through the Windows hook, not the window.
    #[cfg(windows)]
    raw_capture: Cell<bool>,
    #[cfg(windows)]
    raw_mods: Cell<hotkey::Mods>,
    downloads: RefCell<HashMap<String, Arc<AtomicBool>>>,
    models: Rc<VecModel<ModelRow>>,
    level_timer: Timer,
}

thread_local! {
    static APP: RefCell<Option<Rc<App>>> = const { RefCell::new(None) };
}

/// Runs `f` with the app, on the UI thread, from any thread.
fn on_app(f: impl FnOnce(&Rc<App>) + Send + 'static) {
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(app) = APP.with(|a| a.borrow().clone()) {
            f(&app);
        }
    });
}

fn main() -> Result<(), slint::PlatformError> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!(
            "LocuazFlow: dictado por voz 100% local.\n\n\
             Uso: locuazflow-desktop [--toggle]\n\n  \
             --toggle   empieza o termina un dictado en la ventana abierta\n             \
             (para asignarlo a un atajo del escritorio en Wayland)"
        );
        return Ok(());
    }
    if args.iter().any(|a| a == "--toggle") {
        if let Err(e) = ipc::send(ipc::TOGGLE) {
            eprintln!("LocuazFlow no está abierto ({e}).");
            std::process::exit(1);
        }
        return Ok(());
    }
    // Single instance: if one is running, bring it forward and leave.
    if ipc::send(ipc::SHOW).is_ok() {
        return Ok(());
    }

    let window = AppWindow::new()?;
    let settings = DesktopSettings::load();
    let app = Rc::new(App {
        window: window.as_weak(),
        settings: RefCell::new(settings),
        catalog: Catalog::bundled(),
        store: ModelStore::default_location(),
        engine: Arc::default(),
        engine_generation: Cell::new(0),
        loading: Cell::new(false),
        recorder: RefCell::new(None),
        busy: Cell::new(false),
        inserter: RefCell::new(Inserter::new()),
        hotkeys: RefCell::new(None),
        capture_peak: RefCell::default(),
        #[cfg(windows)]
        raw_capture: Cell::new(false),
        #[cfg(windows)]
        raw_mods: Cell::default(),
        downloads: RefCell::default(),
        models: Rc::new(VecModel::default()),
        level_timer: Timer::default(),
    });
    APP.with(|a| *a.borrow_mut() = Some(app.clone()));

    app.init_window(&window);
    app.wire_callbacks(&window);
    app.refresh_models();
    app.load_engine();

    // Global shortcut (needs the main thread on macOS).
    *app.hotkeys.borrow_mut() = Some(hotkey::Hotkeys::new(|pressed| {
        on_app(move |app| app.on_shortcut(pressed));
    }));
    let spec = app.settings.borrow().hotkey.clone();
    app.apply_hotkey(&spec);

    if let Err(e) = ipc::listen(|message| {
        on_app(move |app| match message.as_str() {
            ipc::TOGGLE => app.toggle(Source::Shortcut),
            ipc::SHOW => {
                if let Some(w) = app.window.upgrade() {
                    let _ = w.show();
                }
            }
            _ => {}
        });
    }) {
        eprintln!("--toggle will not work: {e}");
    }

    window.run()
}

impl App {
    fn init_window(&self, window: &AppWindow) {
        let s = self.settings.borrow();
        window.set_hotkey_text(s.hotkey.clone().into());
        window.set_mode_index(match s.hotkey_mode {
            HotkeyMode::Toggle => 0,
            HotkeyMode::PushToTalk => 1,
        });
        window.set_insert_index(match s.insert_mode {
            InsertMode::Paste => 0,
            InsertMode::Type => 1,
            InsertMode::Clipboard => 2,
        });
        window.set_language_index(match s.common.language.as_deref() {
            Some("es") => 0,
            Some("en") => 1,
            _ => 2,
        });
        window.set_voice_commands(s.common.voice_commands);
        window.set_sounds(s.sounds);
        window.set_models(ModelRc::from(self.models.clone()));
        window.set_models_dir(self.store.root().display().to_string().into());
        window.set_platform_note(platform_note().into());
        if cfg!(windows) {
            window.set_hotkey_hint(
                "Haz clic en el recuadro y pulsa la combinación, por ejemplo Ctrl+Alt+Space o F9. \
                 Esc cancela. Evita la tecla Win: Windows usa casi todas sus combinaciones."
                    .into(),
            );
        }
    }

    fn wire_callbacks(self: &Rc<Self>, window: &AppWindow) {
        let app = Rc::downgrade(self);
        let with = move |f: fn(&Rc<App>)| {
            let app = app.clone();
            move || {
                if let Some(app) = app.upgrade() {
                    f(&app);
                }
            }
        };
        window.on_toggle_dictation(with(|app| app.toggle(Source::Window)));
        window.on_copy_transcript(with(|app| {
            if let Some(w) = app.window.upgrade() {
                let text = w.get_transcript().to_string();
                let result = app.inserter.borrow_mut().copy(&text);
                w.set_status(match result {
                    Ok(()) => "Texto copiado al portapapeles.".into(),
                    Err(e) => {
                        eprintln!("copy: {e}");
                        "No se pudo copiar al portapapeles. Inténtalo de nuevo.".into()
                    }
                });
            }
        }));
        window.on_settings_changed(with(|app| app.save_settings_from_window()));

        let app = Rc::downgrade(self);
        let with_id = move |f: fn(&Rc<App>, &str)| {
            let app = app.clone();
            move |id: SharedString| {
                if let Some(app) = app.upgrade() {
                    f(&app, id.as_str());
                }
            }
        };
        window.on_download(with_id(|app, id| app.download(id)));
        window.on_cancel_download(with_id(|app, id| {
            if let Some(flag) = app.downloads.borrow().get(id) {
                flag.store(true, Ordering::Relaxed);
            }
        }));
        window.on_remove_model(with_id(|app, id| app.remove_model(id)));
        window.on_select_model(with_id(|app, id| app.select_model(id)));
        window.on_start_hotkey_capture(with(|app| app.start_hotkey_capture()));
        window.on_cancel_hotkey_capture(with(|app| app.end_hotkey_capture(true)));
        window.on_reset_hotkey(with(|app| {
            app.end_hotkey_capture(false);
            app.apply_hotkey(settings::default_hotkey());
        }));
        let app = Rc::downgrade(self);
        window.on_hotkey_key(move |text, control, alt, shift, meta| {
            if let Some(app) = app.upgrade() {
                let mods = hotkey::Mods {
                    control,
                    alt,
                    shift,
                    meta,
                };
                app.on_hotkey_key(text.as_str(), mods);
            }
        });
        let app = Rc::downgrade(self);
        window.on_hotkey_key_up(move |control, alt, shift, meta| {
            if let Some(app) = app.upgrade() {
                let mods = hotkey::Mods {
                    control,
                    alt,
                    shift,
                    meta,
                };
                app.on_hotkey_key_up(mods);
            }
        });
    }

    // ----- Dictation -------------------------------------------------------

    fn on_shortcut(self: &Rc<Self>, pressed: bool) {
        let mode = self.settings.borrow().hotkey_mode;
        let recording = self.recorder.borrow().is_some();
        match (mode, pressed) {
            (HotkeyMode::Toggle, true) => self.toggle(Source::Shortcut),
            (HotkeyMode::PushToTalk, true) if !recording => self.start(Source::Shortcut),
            (HotkeyMode::PushToTalk, false) if recording => self.stop(),
            _ => {}
        }
    }

    fn toggle(self: &Rc<Self>, source: Source) {
        if self.recorder.borrow().is_some() {
            self.stop();
        } else {
            self.start(source);
        }
    }

    fn start(self: &Rc<Self>, source: Source) {
        let Some(window) = self.window.upgrade() else {
            return;
        };
        if self.busy.get() {
            window.set_status("Espera: todavía estoy transcribiendo lo anterior.".into());
            return;
        }
        if self.loading.get() {
            window.set_status("Espera: el modelo se está cargando.".into());
            return;
        }
        if self.engine.lock().map(|e| e.is_none()).unwrap_or(true) {
            window.set_phase(Phase::Failed);
            window.set_status("Primero descarga un modelo en la pestaña Modelos.".into());
            window.set_current_tab(1);
            return;
        }
        match Recorder::start() {
            Ok(recorder) => {
                *self.recorder.borrow_mut() = Some((recorder, Instant::now(), source));
                if self.settings.borrow().sounds {
                    beep(880.0, Duration::from_millis(90));
                }
                window.set_phase(Phase::Recording);
                window.set_status(match source {
                    Source::Shortcut => "Grabando… pulsa el atajo otra vez para terminar.".into(),
                    Source::Window => "Grabando… pulsa «Detener y transcribir» al terminar.".into(),
                });
                let app = Rc::downgrade(self);
                self.level_timer
                    .start(TimerMode::Repeated, Duration::from_millis(50), move || {
                        if let Some(app) = app.upgrade()
                            && let (Some(w), Some((rec, _, _))) =
                                (app.window.upgrade(), app.recorder.borrow().as_ref())
                        {
                            w.set_level(rec.level());
                        }
                    });
            }
            Err(e) => {
                window.set_phase(Phase::Failed);
                eprintln!("microphone: {e}");
                window.set_status(
                    "No se pudo abrir el micrófono. Comprueba que hay uno conectado y que \
                     LocuazFlow tiene permiso para usarlo."
                        .into(),
                );
            }
        }
    }

    fn stop(self: &Rc<Self>) {
        let Some((recorder, started, source)) = self.recorder.borrow_mut().take() else {
            return;
        };
        self.level_timer.stop();
        let Some(window) = self.window.upgrade() else {
            return;
        };
        window.set_level(0.0);
        if self.settings.borrow().sounds {
            beep(660.0, Duration::from_millis(90));
        }
        let audio = match recorder.stop() {
            Ok(audio) => audio,
            Err(e) => {
                window.set_phase(Phase::Failed);
                eprintln!("microphone: {e}");
                window.set_status(
                    "El micrófono dejó de responder. Vuelve a intentarlo; si sigue fallando, \
                     revisa que esté conectado."
                        .into(),
                );
                return;
            }
        };
        if started.elapsed() < MIN_RECORDING {
            window.set_phase(Phase::Idle);
            window.set_status("Grabación demasiado corta; no se transcribió.".into());
            return;
        }
        window.set_phase(Phase::Transcribing);
        window.set_status("Transcribiendo en este equipo…".into());
        self.busy.set(true);

        let engine = self.engine.clone();
        let options = locuazflow_text::Options {
            voice_commands: self.settings.borrow().common.voice_commands,
            ..Default::default()
        };
        std::thread::spawn(move || {
            let result = engine
                .lock()
                .map_err(|_| "estado interno dañado".to_owned())
                .and_then(|slot| {
                    let loaded = slot.as_ref().ok_or("no hay modelo cargado")?;
                    loaded
                        .engine
                        .transcribe_segmented(&audio, &SegmentOptions::default())
                        .map_err(|e| e.to_string())
                })
                .map(|t| {
                    let text = locuazflow_text::postprocess(&t.text, &options);
                    (text, t.processing_seconds)
                });
            on_app(move |app| app.finish(result, source));
        });
    }

    fn finish(self: &Rc<Self>, result: Result<(String, f32), String>, source: Source) {
        self.busy.set(false);
        let Some(window) = self.window.upgrade() else {
            return;
        };
        let (text, processing_s) = match result {
            Ok(r) => r,
            Err(e) => {
                window.set_phase(Phase::Failed);
                eprintln!("transcription: {e}");
                window.set_status(
                    "No se pudo transcribir la grabación. Vuelve a intentarlo; si sigue \
                     fallando, prueba otro modelo en la pestaña Modelos."
                        .into(),
                );
                return;
            }
        };
        window.set_phase(Phase::Idle);
        if text.trim().is_empty() {
            window.set_status("No se oyó nada. ¿Está bien el micrófono?".into());
            return;
        }
        window.set_transcript(text.clone().into());
        let timing = format!("transcrito en {processing_s:.1} s");
        if source == Source::Window {
            window.set_status(
                format!("Listo ({timing}). Usa «Copiar texto» para llevártelo.").into(),
            );
            return;
        }
        let mode = self.settings.borrow().insert_mode;
        let outcome = self.inserter.borrow_mut().insert(&text, mode);
        match outcome {
            Ok((Outcome::Inserted, previous)) => {
                window.set_status(format!("Texto insertado ({timing}).").into());
                if let Some(previous) = previous {
                    let app = Rc::downgrade(self);
                    Timer::single_shot(Duration::from_millis(500), move || {
                        if let Some(app) = app.upgrade() {
                            app.inserter.borrow_mut().restore(&previous);
                        }
                    });
                }
            }
            Ok((Outcome::Copied, _)) => {
                let keys = if cfg!(target_os = "macos") {
                    "Cmd+V"
                } else {
                    "Ctrl+V"
                };
                window.set_status(
                    format!("Texto copiado al portapapeles ({timing}): pégalo con {keys}.").into(),
                );
            }
            Err(e) => {
                window.set_phase(Phase::Failed);
                eprintln!("insert: {e}");
                window.set_status(
                    "No se pudo escribir el texto en la otra app. Lo tienes en la pestaña \
                     Dictado: usa «Copiar texto»."
                        .into(),
                );
            }
        }
    }

    // ----- Engine ----------------------------------------------------------

    fn active_entry(&self) -> Option<&ModelEntry> {
        let id = self.settings.borrow().common.model_id.clone();
        self.catalog.get(&id).ok()
    }

    fn load_engine(self: &Rc<Self>) {
        let Some(window) = self.window.upgrade() else {
            return;
        };
        let generation = self.engine_generation.get() + 1;
        self.engine_generation.set(generation);
        let Some(entry) = self.active_entry().cloned() else {
            window.set_model_name("ninguno".into());
            return;
        };
        if !self.store.is_installed(&entry) {
            if let Ok(mut slot) = self.engine.lock() {
                *slot = None;
            }
            window.set_model_name(format!("{} (no descargado)", entry.name).into());
            window.set_status("Descarga un modelo en la pestaña Modelos para empezar.".into());
            return;
        }
        let Some(kind) = EngineKind::parse(&entry.engine) else {
            window.set_status(
                format!(
                    "Esta versión de LocuazFlow no sabe usar {}. Elige otro modelo.",
                    entry.name
                )
                .into(),
            );
            return;
        };
        let options = {
            let s = self.settings.borrow();
            EngineOptions {
                language: s.common.language.clone(),
                threads: s.common.threads,
            }
        };
        self.loading.set(true);
        window.set_phase(Phase::Loading);
        window.set_model_name(entry.name.clone().into());
        window.set_status(format!("Cargando {}…", entry.name).into());
        let path = self.store.path_of(&entry);
        let engine = self.engine.clone();
        std::thread::spawn(move || {
            let started = Instant::now();
            let result = locuazflow_engine::load(kind, &path, &options).map_err(|e| e.to_string());
            let seconds = started.elapsed().as_secs_f32();
            on_app(move |app| {
                if app.engine_generation.get() != generation {
                    return; // A newer load superseded this one.
                }
                app.loading.set(false);
                let Some(window) = app.window.upgrade() else {
                    return;
                };
                match result {
                    Ok(loaded) => {
                        if let Ok(mut slot) = engine.lock() {
                            *slot = Some(LoadedEngine {
                                model_id: entry.id.clone(),
                                engine: loaded,
                            });
                        }
                        window.set_phase(Phase::Idle);
                        window.set_status(
                            format!("Listo. {} cargado en {seconds:.1} s.", entry.name).into(),
                        );
                    }
                    Err(e) => {
                        window.set_phase(Phase::Failed);
                        eprintln!("model load: {e}");
                        window.set_status(
                            format!(
                                "No se pudo cargar {}. Prueba a borrarlo y descargarlo de nuevo \
                                 en la pestaña Modelos.",
                                entry.name
                            )
                            .into(),
                        );
                    }
                }
            });
        });
    }

    // ----- Models tab ------------------------------------------------------

    fn refresh_models(&self) {
        let active = self.settings.borrow().common.model_id.clone();
        let downloads = self.downloads.borrow();
        let rows: Vec<ModelRow> = self
            .catalog
            .models
            .iter()
            .map(|m| ModelRow {
                id: m.id.clone().into(),
                name: m.name.clone().into(),
                details: model_details(m).into(),
                license: match &m.attribution {
                    Some(credit) => format!("Licencia {}. {credit}.", m.license),
                    None => format!("Licencia {}.", m.license),
                }
                .into(),
                installed: self.store.is_installed(m),
                active: m.id == active,
                downloading: downloads.contains_key(&m.id),
                progress: -1.0,
                progress_text: SharedString::new(),
            })
            .collect();
        self.models.set_vec(rows);
    }

    fn update_row(&self, id: &str, f: impl FnOnce(&mut ModelRow)) {
        for i in 0..self.models.row_count() {
            if let Some(mut row) = self.models.row_data(i)
                && row.id == id
            {
                f(&mut row);
                self.models.set_row_data(i, row);
                return;
            }
        }
    }

    fn download(self: &Rc<Self>, id: &str) {
        let Ok(entry) = self.catalog.get(id).cloned() else {
            return;
        };
        if self.downloads.borrow().contains_key(id) {
            return;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        self.downloads
            .borrow_mut()
            .insert(entry.id.clone(), cancel.clone());
        self.refresh_models();
        let store = self.store.clone();
        std::thread::spawn(move || {
            let mut last_update: Option<Instant> = None;
            let id = entry.id.clone();
            let result = install(&entry, &store, &cancel, |p: Progress| {
                let recent = last_update.is_some_and(|t| t.elapsed() < Duration::from_millis(200));
                if p.stage == Stage::Downloading && recent {
                    return;
                }
                last_update = Some(Instant::now());
                let id = id.clone();
                on_app(move |app| {
                    app.update_row(&id, |row| {
                        row.progress = p.fraction().unwrap_or(-1.0);
                        row.progress_text = match (p.stage, p.total) {
                            (Stage::Unpacking, _) => "Hash correcto. Descomprimiendo…".into(),
                            (Stage::Downloading, Some(total)) => {
                                format!("{} / {} MB", p.downloaded / 1_000_000, total / 1_000_000)
                                    .into()
                            }
                            (Stage::Downloading, None) => {
                                format!("{} MB", p.downloaded / 1_000_000).into()
                            }
                        };
                    });
                });
            });
            let result = result.map(|_| ()).map_err(|e| {
                eprintln!("download {}: {e}", entry.id);
                download_error(&e)
            });
            on_app(move |app| app.download_finished(&entry, result));
        });
    }

    fn download_finished(self: &Rc<Self>, entry: &ModelEntry, result: Result<(), String>) {
        let cancelled = self
            .downloads
            .borrow_mut()
            .remove(&entry.id)
            .is_some_and(|flag| flag.load(Ordering::Relaxed));
        self.refresh_models();
        let Some(window) = self.window.upgrade() else {
            return;
        };
        match result {
            Ok(()) => {
                window.set_status(format!("{} descargado y verificado.", entry.name).into());
                // First model, or the selected one just arrived: use it.
                let needs_engine = self.engine.lock().map(|e| e.is_none()).unwrap_or(false);
                if needs_engine {
                    self.select_model(&entry.id);
                }
            }
            Err(_) if cancelled => {
                window.set_status(format!("Descarga de {} cancelada.", entry.name).into());
            }
            Err(e) => {
                window.set_phase(Phase::Failed);
                window.set_status(format!("No se pudo descargar {}. {e}", entry.name).into());
            }
        }
    }

    fn remove_model(self: &Rc<Self>, id: &str) {
        let Ok(entry) = self.catalog.get(id) else {
            return;
        };
        if let Some(window) = self.window.upgrade() {
            window.set_status(match self.store.remove(entry) {
                Ok(()) => format!("{} borrado.", entry.name).into(),
                Err(e) => {
                    eprintln!("remove {}: {e}", entry.id);
                    format!(
                        "No se pudo borrar {}. Cierra otras apps que puedan estar usándolo \
                         e inténtalo de nuevo.",
                        entry.name
                    )
                    .into()
                }
            });
        }
        self.refresh_models();
    }

    fn select_model(self: &Rc<Self>, id: &str) {
        let already = self
            .engine
            .lock()
            .ok()
            .and_then(|e| e.as_ref().map(|l| l.model_id == id))
            .unwrap_or(false);
        self.settings.borrow_mut().common.model_id = id.to_owned();
        self.save_settings();
        self.refresh_models();
        if !already {
            self.load_engine();
        }
    }

    // ----- Settings --------------------------------------------------------

    fn apply_hotkey(&self, spec: &str) {
        let Some(window) = self.window.upgrade() else {
            return;
        };
        let result = match self.hotkeys.borrow_mut().as_mut() {
            Some(hotkeys) => hotkeys.set(spec),
            None => Err("Los atajos globales no están disponibles en esta sesión.".into()),
        };
        match result {
            Ok(label) => {
                window.set_hotkey_label(label.clone().into());
                window.set_hotkey_text(label.clone().into());
                let changed = self.settings.borrow().hotkey != label;
                if changed {
                    self.settings.borrow_mut().hotkey = label.clone();
                    self.save_settings();
                    let uses_win =
                        cfg!(windows) && label.split('+').any(|p| p.eq_ignore_ascii_case("win"));
                    window.set_status(
                        if uses_win {
                            format!(
                                "Atajo cambiado a {label}. Si Windows también abre algo con \
                                 esa combinación, elige otra sin la tecla Win."
                            )
                        } else {
                            format!("Atajo cambiado a {label}.")
                        }
                        .into(),
                    );
                }
            }
            Err(e) => {
                // The saved shortcut failed at start-up: there is none.
                if window.get_hotkey_label().is_empty() {
                    window.set_hotkey_label("sin atajo".into());
                    window.set_hotkey_text(SharedString::new());
                }
                window.set_status(e.into());
            }
        }
    }

    /// The user clicked the shortcut field: listen for the next combination.
    fn start_hotkey_capture(&self) {
        if let Some(hotkeys) = self.hotkeys.borrow_mut().as_mut() {
            hotkeys.suspend();
        }
        if let Some(window) = self.window.upgrade() {
            window.set_capturing_hotkey(true);
            // The status line below is a hint now, not an error.
            if window.get_phase() == Phase::Failed && !self.loading.get() {
                window.set_phase(Phase::Idle);
            }
            window.set_hotkey_preview(SharedString::new());
            window.set_status("Pulsa la combinación que quieras usar. Esc cancela.".into());
        }
        self.capture_peak.borrow_mut().clear();
        #[cfg(windows)]
        {
            self.raw_mods.set(hotkey::Mods::default());
            let hooked = capture_windows::start(|vk, pressed| {
                on_app(move |app| app.on_raw_key(vk, pressed));
            });
            if !hooked {
                eprintln!("keyboard hook unavailable; using window key events");
            }
            self.raw_capture.set(hooked);
        }
    }

    /// Stops listening; with `restore`, the old shortcut works again.
    fn end_hotkey_capture(&self, restore: bool) {
        let Some(window) = self.window.upgrade() else {
            return;
        };
        if !window.get_capturing_hotkey() {
            return;
        }
        window.set_capturing_hotkey(false);
        window.set_hotkey_preview(SharedString::new());
        self.capture_peak.borrow_mut().clear();
        #[cfg(windows)]
        if self.raw_capture.replace(false) {
            capture_windows::stop();
        }
        if restore {
            if let Some(hotkeys) = self.hotkeys.borrow_mut().as_mut() {
                hotkeys.resume();
            }
            window.set_status(format!("Atajo sin cambios: {}.", window.get_hotkey_label()).into());
        }
    }

    /// A key press from the window while recording.
    fn on_hotkey_key(&self, text: &str, mods: hotkey::Mods) {
        #[cfg(windows)]
        if self.raw_capture.get() {
            return; // The hook already reported it.
        }
        self.capture_press(text, mods);
    }

    /// A key release from the window while recording.
    fn on_hotkey_key_up(&self, mods: hotkey::Mods) {
        #[cfg(windows)]
        if self.raw_capture.get() {
            return;
        }
        self.capture_release(mods);
    }

    /// A key from the Windows keyboard hook while recording.
    #[cfg(windows)]
    fn on_raw_key(&self, vk: u32, pressed: bool) {
        if !self.raw_capture.get() {
            return;
        }
        // Keys a shortcut cannot use map to a character `capture` rejects.
        let key = hotkey::key_from_vk(vk).unwrap_or('\u{FFFD}');
        let mut mods = self.raw_mods.get();
        hotkey::update_mods(&mut mods, key, pressed);
        self.raw_mods.set(mods);
        if pressed {
            self.capture_press(&key.to_string(), mods);
        } else {
            self.capture_release(mods);
        }
    }

    fn capture_press(&self, text: &str, mods: hotkey::Mods) {
        let Some(window) = self.window.upgrade() else {
            return;
        };
        if !window.get_capturing_hotkey() {
            return;
        }
        match hotkey::capture(text, mods) {
            hotkey::Captured::Partial(held) => {
                let preview = if held.is_empty() {
                    held
                } else {
                    *self.capture_peak.borrow_mut() = held.clone();
                    format!("{held}+…")
                };
                window.set_hotkey_preview(preview.into());
            }
            hotkey::Captured::Cancel => self.end_hotkey_capture(true),
            hotkey::Captured::Invalid(reason) => {
                self.capture_peak.borrow_mut().clear();
                window.set_hotkey_preview(SharedString::new());
                window.set_status(reason.into());
            }
            hotkey::Captured::Done(spec) => {
                self.end_hotkey_capture(false);
                self.apply_hotkey(&spec);
            }
        }
    }

    /// Keeps the preview in step with the modifiers still held, so it never
    /// stays at "Win+Alt+…" after the keys are released.
    fn capture_release(&self, mods: hotkey::Mods) {
        let Some(window) = self.window.upgrade() else {
            return;
        };
        if !window.get_capturing_hotkey() {
            return;
        }
        let held = hotkey::held_label(mods);
        if !held.is_empty() {
            window.set_hotkey_preview(format!("{held}+…").into());
            return;
        }
        window.set_hotkey_preview(SharedString::new());
        let peak = std::mem::take(&mut *self.capture_peak.borrow_mut());
        if !peak.is_empty() {
            window.set_status(
                format!(
                    "Solo llegó {peak}. Mantenlas pulsadas y añade una letra, un número, \
                     Espacio o una tecla F. Esc cancela."
                )
                .into(),
            );
        }
    }

    fn save_settings_from_window(self: &Rc<Self>) {
        let Some(window) = self.window.upgrade() else {
            return;
        };
        let language_changed = {
            let mut s = self.settings.borrow_mut();
            s.hotkey_mode = if window.get_mode_index() == 1 {
                HotkeyMode::PushToTalk
            } else {
                HotkeyMode::Toggle
            };
            s.insert_mode = match window.get_insert_index() {
                1 => InsertMode::Type,
                2 => InsertMode::Clipboard,
                _ => InsertMode::Paste,
            };
            let language = match window.get_language_index() {
                0 => Some("es".to_owned()),
                1 => Some("en".to_owned()),
                _ => None,
            };
            s.common.voice_commands = window.get_voice_commands();
            s.sounds = window.get_sounds();
            let changed = s.common.language != language;
            s.common.language = language;
            changed
        };
        self.save_settings();
        // Whisper takes the language when the model is loaded.
        if language_changed
            && self
                .active_entry()
                .is_some_and(|e| e.engine.starts_with("whisper"))
        {
            self.load_engine();
        }
    }

    fn save_settings(&self) {
        if let Err(e) = self.settings.borrow().save()
            && let Some(w) = self.window.upgrade()
        {
            eprintln!("settings: {e}");
            w.set_status(
                "No se pudieron guardar los ajustes; se usarán solo hasta que cierres la app."
                    .into(),
            );
        }
    }
}

/// A download failure in words for the user (the details go to stderr).
fn download_error(error: &locuazflow_models::ModelError) -> String {
    use locuazflow_models::ModelError;
    match error {
        ModelError::Network(_) => {
            "No hubo conexión con el servidor. Comprueba tu conexión a internet e inténtalo \
             de nuevo."
                .into()
        }
        ModelError::HashMismatch { .. } => {
            "El archivo llegó dañado o incompleto, así que se descartó. Inténtalo de nuevo.".into()
        }
        ModelError::Io(_) => {
            "No se pudo guardar en el disco. Comprueba que queda espacio libre.".into()
        }
        ModelError::Archive(_) => "No se pudo descomprimir el modelo. Inténtalo de nuevo.".into(),
        ModelError::Cancelled => "Descarga cancelada.".into(),
        _ => "Algo falló durante la descarga. Inténtalo de nuevo.".into(),
    }
}

fn model_details(m: &ModelEntry) -> String {
    let languages = if m.languages.iter().any(|l| l == "*") {
        "unos 99 idiomas".to_owned()
    } else if m.languages.iter().any(|l| l == "es") {
        format!("{} idiomas, incluido el español", m.languages.len())
    } else {
        format!("{} idiomas", m.languages.len())
    };
    let device = match m.min_device.as_str() {
        "mobile-low" => "cualquier equipo",
        "mobile-high" | "desktop-low" => "equipos de gama media o superior",
        _ => "equipos potentes",
    };
    format!("{} MB · {languages} · para {device}", m.size_mb)
}

fn platform_note() -> String {
    if cfg!(target_os = "macos") {
        "macOS pedirá permiso de Micrófono y de Accesibilidad (para pegar el texto en otras apps)."
            .into()
    } else if !Inserter::keys_reach_all_apps() {
        "Sesión Wayland: el atajo global solo funciona con apps X11 y el texto se deja en el portapapeles. \
         Para dictar en cualquier app, crea en los ajustes de tu escritorio un atajo que ejecute \
         «locuazflow-desktop --toggle» y pega con Ctrl+V."
            .into()
    } else {
        String::new()
    }
}
