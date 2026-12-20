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
use locuazflow_core::Transcript;
use locuazflow_engine::{EngineKind, EngineOptions, SpeechEngine};
use locuazflow_models::download::{Progress, Stage, install};
use locuazflow_models::{Catalog, ModelEntry, ModelStore};
use locuazflow_notes::{
    Entry, EntryKind, EntryUpdate, ListFilter, NewEntry, NotesStore, Retention,
};
use slint::{ComponentHandle, Model, ModelRc, SharedString, Timer, TimerMode, VecModel};

mod hotkey;
mod insert;
mod ipc;
mod notes;
mod settings;

mod ui {
    //! Rust code generated from `ui/app.slint`.
    #![allow(missing_docs, clippy::all)]
    slint::include_modules!();
}

use insert::{Inserter, Outcome};
use notes::ExportFormat;
use settings::{DesktopSettings, HotkeyMode, InsertMode};
use ui::{AppWindow, DictionaryRow, ModelRow, NoteRow, Phase};

/// Recordings shorter than this are treated as an accidental key press.
const MIN_RECORDING: Duration = Duration::from_millis(300);

/// Index of the Models tab in `AppWindow`'s `TabWidget`.
const TAB_MODELS: i32 = 2;

/// Where a dictation was started from. Text is pasted into the active app
/// only for the shortcut: after a click in our window, the window itself
/// has the focus.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Source {
    Shortcut,
    Window,
    Note(i64),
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
    notes_store: RefCell<Option<NotesStore>>,
    notes_rows: Rc<VecModel<NoteRow>>,
    selected_note_id: Cell<Option<i64>>,
    note_dirty: Cell<bool>,
    history_paused: Cell<bool>,
    engine: Arc<Mutex<Option<LoadedEngine>>>,
    /// Bumped on every engine load so a slow, outdated load is discarded.
    engine_generation: Cell<u64>,
    loading: Cell<bool>,
    recorder: RefCell<Option<(Recorder, Instant, Source)>>,
    busy: Cell<bool>,
    inserter: RefCell<Inserter>,
    hotkeys: RefCell<Option<hotkey::Hotkeys>>,
    downloads: RefCell<HashMap<String, Arc<AtomicBool>>>,
    models: Rc<VecModel<ModelRow>>,
    dictionary_rows: Rc<VecModel<DictionaryRow>>,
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
    let notes_store = match NotesStore::open_default() {
        Ok(mut store) => {
            if let Err(e) = store.prune_history_now(settings.history_retention) {
                eprintln!("notes prune: {e}");
            }
            Some(store)
        }
        Err(e) => {
            eprintln!("notes store unavailable: {e}");
            None
        }
    };
    let app = Rc::new(App {
        window: window.as_weak(),
        settings: RefCell::new(settings),
        catalog: Catalog::bundled(),
        store: ModelStore::default_location(),
        notes_store: RefCell::new(notes_store),
        notes_rows: Rc::new(VecModel::default()),
        selected_note_id: Cell::new(None),
        note_dirty: Cell::new(false),
        history_paused: Cell::new(false),
        engine: Arc::default(),
        engine_generation: Cell::new(0),
        loading: Cell::new(false),
        recorder: RefCell::new(None),
        busy: Cell::new(false),
        inserter: RefCell::new(Inserter::new()),
        hotkeys: RefCell::new(None),
        downloads: RefCell::default(),
        models: Rc::new(VecModel::default()),
        dictionary_rows: Rc::new(VecModel::default()),
        level_timer: Timer::default(),
    });
    APP.with(|a| *a.borrow_mut() = Some(app.clone()));

    app.init_window(&window);
    app.wire_callbacks(&window);
    app.refresh_models();
    app.refresh_dictionary();
    app.refresh_notes();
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

    let result = window.run();
    app.flush_pending_note_edit();
    result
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
        window.set_retention_index(retention_to_index(s.history_retention));
        window.set_history_enabled(s.history_retention.is_enabled());
        window.set_notes(ModelRc::from(self.notes_rows.clone()));
        window.set_models(ModelRc::from(self.models.clone()));
        window.set_dictionary(ModelRc::from(self.dictionary_rows.clone()));
        window.set_models_dir(self.store.root().display().to_string().into());
        window.set_platform_note(platform_note().into());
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
        window.on_add_dictionary_entry(with(|app| app.add_dictionary_entry()));
        window.on_clear_history(with(|app| app.clear_history()));

        // Notes callbacks
        window.on_notes_filter_changed(with(|app| app.refresh_notes()));
        window.on_history_paused_toggled(with(|app| app.toggle_history_paused()));
        window.on_new_note(with(|app| app.new_note()));
        window.on_note_edited(with(|app| app.mark_note_dirty()));
        window.on_save_note(with(|app| app.save_selected_note(true)));
        window.on_dictate_into_note(with(|app| app.dictate_into_note()));
        window.on_promote_note(with(|app| app.promote_selected_note()));
        window.on_toggle_pin_note(with(|app| app.toggle_pin_selected_note()));
        window.on_copy_note(with(|app| app.copy_selected_note()));
        window.on_export_note_md(with(|app| app.export_selected_note(ExportFormat::Markdown)));
        window.on_export_note_txt(with(|app| {
            app.export_selected_note(ExportFormat::PlainText)
        }));
        window.on_delete_note(with(|app| app.delete_selected_note()));

        let app = Rc::downgrade(self);
        let with_id = move |f: fn(&Rc<App>, &str)| {
            let app = app.clone();
            move |id: SharedString| {
                if let Some(app) = app.upgrade() {
                    f(&app, id.as_str());
                }
            }
        };
        window.on_notes_search_changed(with_id(|app, _| app.refresh_notes()));
        window.on_select_note(with_id(|app, id| app.select_note_by_str(id)));
        window.on_download(with_id(|app, id| app.download(id)));
        window.on_cancel_download(with_id(|app, id| {
            if let Some(flag) = app.downloads.borrow().get(id) {
                flag.store(true, Ordering::Relaxed);
            }
        }));
        window.on_remove_model(with_id(|app, id| app.remove_model(id)));
        window.on_select_model(with_id(|app, id| app.select_model(id)));
        window.on_remove_dictionary_entry(with_id(|app, spoken| {
            app.remove_dictionary_entry(spoken);
        }));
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
            window.set_current_tab(TAB_MODELS);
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
                    Source::Note(_) => "Grabando para la nota… pulsa «Detener» al terminar.".into(),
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
        let (options, configured_language) = {
            let s = self.settings.borrow();
            (
                locuazflow_text::Options {
                    voice_commands: s.common.voice_commands,
                    dictionary: s.common.dictionary.clone(),
                    ..Default::default()
                },
                s.common.language.clone(),
            )
        };
        std::thread::spawn(move || {
            let result = engine
                .lock()
                .map_err(|_| "estado interno dañado".to_owned())
                .and_then(|slot| {
                    let loaded = slot.as_ref().ok_or("no hay modelo cargado")?;
                    let model_id = loaded.model_id.clone();
                    let transcript = loaded
                        .engine
                        .transcribe_segmented(&audio, &SegmentOptions::default())
                        .map_err(|e| e.to_string())?;
                    Ok((transcript, model_id))
                })
                .map(|(mut transcript, model_id)| {
                    transcript.text = locuazflow_text::postprocess(&transcript.text, &options);
                    if transcript.language.is_none() {
                        transcript.language = configured_language;
                    }
                    (transcript, model_id)
                });
            on_app(move |app| app.finish(result, source));
        });
    }

    fn finish(self: &Rc<Self>, result: Result<(Transcript, String), String>, source: Source) {
        self.busy.set(false);
        let Some(window) = self.window.upgrade() else {
            return;
        };
        let (transcript, model_id) = match result {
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
        if transcript.text.trim().is_empty() {
            window.set_status("No se oyó nada. ¿Está bien el micrófono?".into());
            return;
        }
        let timing = format!("transcrito en {:.1} s", transcript.processing_seconds);

        if let Source::Note(note_id) = source
            && self.append_dictation_to_note(note_id, &transcript.text)
        {
            window.set_status(format!("Texto añadido a la nota ({timing}).").into());
            return;
        }
        // If `Source::Note` failed, the note was deleted while recording: fall back
        // to Dictado + history.

        let text = transcript.text.clone();
        window.set_transcript(text.clone().into());
        self.record_history(&transcript, &model_id);

        if source == Source::Window || matches!(source, Source::Note(_)) {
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

    // ----- Notes tab -------------------------------------------------------

    fn record_history(&self, transcript: &Transcript, model_id: &str) {
        let retention = self.settings.borrow().history_retention;
        let paused = self.history_paused.get();
        let saved = {
            let mut slot = self.notes_store.borrow_mut();
            match slot.as_mut() {
                Some(store) => {
                    match store.record_dictation(transcript, Some(model_id), retention, paused) {
                        Ok(Some(_)) => true,
                        Ok(None) => false,
                        Err(e) => {
                            eprintln!("notes record_dictation: {e}");
                            false
                        }
                    }
                }
                None => false,
            }
        };
        if saved {
            self.refresh_notes();
        }
    }

    fn refresh_notes(&self) {
        let Some(window) = self.window.upgrade() else {
            return;
        };
        let query = window.get_notes_search().to_string();
        let kind = match window.get_notes_filter_index() {
            1 => Some(EntryKind::Note),
            2 => Some(EntryKind::History),
            _ => None,
        };
        let filter = ListFilter {
            kind,
            query: (!query.trim().is_empty()).then_some(query),
            ..ListFilter::default()
        };
        let selected_id = self.selected_note_id.get();
        let entries = {
            let slot = self.notes_store.borrow();
            match slot.as_ref() {
                Some(store) => match store.list(&filter) {
                    Ok(list) => list,
                    Err(e) => {
                        eprintln!("notes list: {e}");
                        Vec::new()
                    }
                },
                None => Vec::new(),
            }
        };
        let rows: Vec<NoteRow> = entries
            .iter()
            .map(|e| NoteRow {
                id: e.id.to_string().into(),
                title: notes::row_title(e).into(),
                meta: notes::row_meta(e).into(),
                is_note: e.kind == EntryKind::Note,
                pinned: e.pinned,
                selected: selected_id == Some(e.id),
            })
            .collect();
        self.notes_rows.set_vec(rows);
    }

    fn load_entry_into_editor(&self, entry: Option<&Entry>) {
        let Some(window) = self.window.upgrade() else {
            return;
        };
        self.note_dirty.set(false);
        window.set_note_dirty(false);
        match entry {
            Some(e) => {
                self.selected_note_id.set(Some(e.id));
                window.set_note_selected(true);
                window.set_note_title(e.title.clone().unwrap_or_default().into());
                window.set_note_tags(notes::format_tags(&e.tags).into());
                window.set_note_text(e.text.clone().into());
                window.set_note_details(notes::entry_details(e).into());
                window.set_note_is_note(e.kind == EntryKind::Note);
                window.set_note_pinned(e.pinned);
            }
            None => {
                self.selected_note_id.set(None);
                window.set_note_selected(false);
                window.set_note_title(SharedString::new());
                window.set_note_tags(SharedString::new());
                window.set_note_text(SharedString::new());
                window.set_note_details(SharedString::new());
                window.set_note_is_note(false);
                window.set_note_pinned(false);
            }
        }
    }

    fn select_note_by_str(&self, id_str: &str) {
        let Ok(id) = id_str.parse::<i64>() else {
            return;
        };
        if self.selected_note_id.get() == Some(id) {
            return;
        }
        self.flush_pending_note_edit();
        let entry = {
            let slot = self.notes_store.borrow();
            slot.as_ref().and_then(|s| s.get(id).ok().flatten())
        };
        self.load_entry_into_editor(entry.as_ref());
        self.refresh_notes();
    }

    fn new_note(&self) {
        self.flush_pending_note_edit();
        let created = {
            let mut slot = self.notes_store.borrow_mut();
            let Some(store) = slot.as_mut() else {
                if let Some(w) = self.window.upgrade() {
                    w.set_status("No se pudo abrir la base de datos de Notas.".into());
                }
                return;
            };
            let mut new = NewEntry::note(None, String::new());
            new.language = self.settings.borrow().common.language.clone();
            store.insert(&new)
        };
        match created {
            Ok(entry) => {
                // If the user was filtering by History only, switch to Notes so the new note shows up.
                if let Some(w) = self.window.upgrade() {
                    if w.get_notes_filter_index() == 2 {
                        w.set_notes_filter_index(1);
                    }
                    w.set_notes_search(SharedString::new());
                    w.set_status("Nota nueva creada. Escribe o pulsa «Dictar aquí».".into());
                }
                self.load_entry_into_editor(Some(&entry));
                self.refresh_notes();
            }
            Err(e) => {
                eprintln!("notes insert: {e}");
                if let Some(w) = self.window.upgrade() {
                    w.set_status("No se pudo crear la nota.".into());
                }
            }
        }
    }

    fn mark_note_dirty(&self) {
        self.note_dirty.set(true);
        if let Some(w) = self.window.upgrade() {
            w.set_note_dirty(true);
        }
    }

    fn flush_pending_note_edit(&self) {
        if self.note_dirty.get() {
            self.save_selected_note(false);
        }
    }

    fn save_selected_note(&self, notify: bool) {
        let Some(id) = self.selected_note_id.get() else {
            return;
        };
        let Some(window) = self.window.upgrade() else {
            return;
        };
        let title = window.get_note_title().to_string();
        let tags = notes::parse_tags(window.get_note_tags().as_str());
        let text = window.get_note_text().to_string();
        let result = {
            let mut slot = self.notes_store.borrow_mut();
            slot.as_mut().map(|store| {
                store.update(
                    id,
                    &EntryUpdate {
                        title: Some(Some(title)),
                        tags: Some(tags),
                        text: Some(text),
                        ..EntryUpdate::default()
                    },
                )
            })
        };
        match result {
            Some(Ok(updated)) => {
                self.note_dirty.set(false);
                window.set_note_dirty(false);
                window.set_note_details(notes::entry_details(&updated).into());
                self.refresh_notes();
                if notify {
                    window.set_status("Nota guardada.".into());
                }
            }
            Some(Err(e)) => {
                eprintln!("notes update: {e}");
                window.set_status("No se pudieron guardar los cambios de la nota.".into());
            }
            None => {}
        }
    }

    fn dictate_into_note(self: &Rc<Self>) {
        if self.recorder.borrow().is_some() {
            self.stop();
            return;
        }
        self.flush_pending_note_edit();
        let Some(id) = self.selected_note_id.get() else {
            return;
        };
        self.start(Source::Note(id));
    }

    fn append_dictation_to_note(&self, id: i64, addition: &str) -> bool {
        let updated = {
            let mut slot = self.notes_store.borrow_mut();
            let Some(store) = slot.as_mut() else {
                return false;
            };
            let Ok(Some(existing)) = store.get(id) else {
                return false;
            };
            let combined = notes::append_dictation(&existing.text, addition);
            store
                .update(
                    id,
                    &EntryUpdate {
                        text: Some(combined),
                        ..EntryUpdate::default()
                    },
                )
                .ok()
        };
        let Some(entry) = updated else {
            return false;
        };
        if self.selected_note_id.get() == Some(id) {
            self.load_entry_into_editor(Some(&entry));
        }
        self.refresh_notes();
        true
    }

    fn promote_selected_note(&self) {
        self.flush_pending_note_edit();
        let Some(id) = self.selected_note_id.get() else {
            return;
        };
        let result = {
            let mut slot = self.notes_store.borrow_mut();
            slot.as_mut().map(|store| store.promote_to_note(id, None))
        };
        if let Some(Ok(updated)) = result {
            self.load_entry_into_editor(Some(&updated));
            self.refresh_notes();
            if let Some(w) = self.window.upgrade() {
                w.set_status("Entrada guardada como nota permanente.".into());
            }
        }
    }

    fn toggle_pin_selected_note(&self) {
        self.flush_pending_note_edit();
        let Some(id) = self.selected_note_id.get() else {
            return;
        };
        let Some(window) = self.window.upgrade() else {
            return;
        };
        let next_pinned = !window.get_note_pinned();
        let result = {
            let mut slot = self.notes_store.borrow_mut();
            slot.as_mut().map(|store| store.set_pinned(id, next_pinned))
        };
        if let Some(Ok(updated)) = result {
            self.load_entry_into_editor(Some(&updated));
            self.refresh_notes();
            window.set_status(
                if updated.pinned {
                    "Nota fijada arriba."
                } else {
                    "Nota desfijada."
                }
                .into(),
            );
        }
    }

    fn copy_selected_note(&self) {
        let Some(window) = self.window.upgrade() else {
            return;
        };
        let text = window.get_note_text().to_string();
        let result = self.inserter.borrow_mut().copy(&text);
        window.set_status(match result {
            Ok(()) => "Texto de la nota copiado al portapapeles.".into(),
            Err(e) => {
                eprintln!("copy note: {e}");
                "No se pudo copiar al portapapeles. Inténtalo de nuevo.".into()
            }
        });
    }

    fn export_selected_note(&self, format: ExportFormat) {
        self.flush_pending_note_edit();
        let Some(id) = self.selected_note_id.get() else {
            return;
        };
        let entry = {
            let slot = self.notes_store.borrow();
            slot.as_ref().and_then(|s| s.get(id).ok().flatten())
        };
        let Some(entry) = entry else {
            return;
        };
        if let Some(window) = self.window.upgrade() {
            match notes::export_entry(&entry, format) {
                Ok(path) => {
                    window.set_status(format!("Exportado en {}.", path.display()).into());
                }
                Err(e) => {
                    eprintln!("export note: {e}");
                    window.set_status("No se pudo exportar la nota al disco.".into());
                }
            }
        }
    }

    fn delete_selected_note(&self) {
        let Some(id) = self.selected_note_id.get() else {
            return;
        };
        let result = {
            let mut slot = self.notes_store.borrow_mut();
            slot.as_mut().map(|store| store.delete(id))
        };
        if let Some(window) = self.window.upgrade() {
            match result {
                Some(Ok(true)) => {
                    self.load_entry_into_editor(None);
                    self.refresh_notes();
                    window.set_status("Entrada borrada de forma segura.".into());
                }
                Some(Ok(false)) | None => {}
                Some(Err(e)) => {
                    eprintln!("notes delete: {e}");
                    window.set_status("No se pudo borrar la entrada.".into());
                }
            }
        }
    }

    fn toggle_history_paused(&self) {
        let Some(window) = self.window.upgrade() else {
            return;
        };
        let paused = window.get_history_paused();
        self.history_paused.set(paused);
        window.set_status(
            if paused {
                "Historial automático en pausa hasta que lo reanudes o cierres la app."
            } else {
                "Historial automático reanudado."
            }
            .into(),
        );
    }

    fn clear_history(&self) {
        let selected_is_history = self
            .window
            .upgrade()
            .is_some_and(|w| w.get_note_selected() && !w.get_note_is_note());
        let result = {
            let mut slot = self.notes_store.borrow_mut();
            slot.as_mut().map(NotesStore::clear_history)
        };
        if let Some(window) = self.window.upgrade() {
            match result {
                Some(Ok(0)) => {
                    window.set_status("El historial ya estaba vacío.".into());
                }
                Some(Ok(n)) => {
                    if selected_is_history {
                        self.load_entry_into_editor(None);
                    }
                    self.refresh_notes();
                    window.set_status(
                        format!(
                            "Historial borrado ({n} {}).",
                            if n == 1 { "entrada" } else { "entradas" }
                        )
                        .into(),
                    );
                }
                Some(Err(e)) => {
                    eprintln!("notes clear_history: {e}");
                    window.set_status("No se pudo borrar el historial.".into());
                }
                None => {
                    window.set_status("La base de datos de Notas no está disponible.".into());
                }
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
                    window.set_status(format!("Atajo cambiado a {label}.").into());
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
        if restore {
            if let Some(hotkeys) = self.hotkeys.borrow_mut().as_mut() {
                hotkeys.resume();
            }
            window.set_status(format!("Atajo sin cambios: {}.", window.get_hotkey_label()).into());
        }
    }

    fn on_hotkey_key(&self, text: &str, mods: hotkey::Mods) {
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
                    format!("{held}+…")
                };
                window.set_hotkey_preview(preview.into());
            }
            hotkey::Captured::Cancel => self.end_hotkey_capture(true),
            hotkey::Captured::Invalid(reason) => {
                window.set_hotkey_preview(SharedString::new());
                window.set_status(reason.into());
            }
            hotkey::Captured::Done(spec) => {
                self.end_hotkey_capture(false);
                self.apply_hotkey(&spec);
            }
        }
    }

    fn save_settings_from_window(self: &Rc<Self>) {
        let Some(window) = self.window.upgrade() else {
            return;
        };
        let (language_changed, retention_changed, new_retention) = {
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
            let retention = index_to_retention(window.get_retention_index());
            let retention_changed = s.history_retention != retention;
            s.history_retention = retention;
            let changed = s.common.language != language;
            s.common.language = language;
            (changed, retention_changed, retention)
        };
        window.set_history_enabled(new_retention.is_enabled());
        self.save_settings();
        if retention_changed {
            let pruned = {
                let mut slot = self.notes_store.borrow_mut();
                slot.as_mut()
                    .and_then(|store| store.prune_history_now(new_retention).ok())
                    .unwrap_or(0)
            };
            if pruned > 0 {
                self.refresh_notes();
            }
        }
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

    fn refresh_dictionary(&self) {
        let rows: Vec<DictionaryRow> = self
            .settings
            .borrow()
            .common
            .dictionary
            .iter()
            .map(|entry| DictionaryRow {
                spoken: entry.spoken.clone().into(),
                written: entry.written.clone().into(),
            })
            .collect();
        self.dictionary_rows.set_vec(rows);
    }

    fn add_dictionary_entry(&self) {
        let Some(window) = self.window.upgrade() else {
            return;
        };
        let spoken = window.get_dictionary_spoken().to_string();
        let written = window.get_dictionary_written().to_string();
        let outcome = settings::upsert_dictionary_entry(
            &mut self.settings.borrow_mut().common.dictionary,
            &spoken,
            &written,
        );
        match outcome {
            None => {
                window
                    .set_status("Escribe tanto la frase hablada como cómo debe escribirse.".into());
            }
            Some(updated) => {
                window.set_dictionary_spoken(SharedString::new());
                window.set_dictionary_written(SharedString::new());
                self.refresh_dictionary();
                window.set_status(
                    if updated {
                        "Entrada del diccionario actualizada."
                    } else {
                        "Añadido al diccionario personal."
                    }
                    .into(),
                );
                self.save_settings();
            }
        }
    }

    fn remove_dictionary_entry(&self, spoken: &str) {
        let removed = settings::remove_dictionary_entry(
            &mut self.settings.borrow_mut().common.dictionary,
            spoken,
        );
        if removed {
            self.refresh_dictionary();
            if let Some(window) = self.window.upgrade() {
                window.set_status("Entrada quitada del diccionario.".into());
            }
            self.save_settings();
        }
    }
}

fn retention_to_index(retention: Retention) -> i32 {
    match retention {
        Retention::Off => 0,
        Retention::Days7 => 1,
        Retention::Days30 => 2,
        Retention::Forever => 3,
    }
}

fn index_to_retention(index: i32) -> Retention {
    match index {
        0 => Retention::Off,
        1 => Retention::Days7,
        3 => Retention::Forever,
        _ => Retention::Days30,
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
