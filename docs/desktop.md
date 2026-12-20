# Desktop app

[Leer en español](desktop.es.md)

The desktop app (Windows, macOS, Linux) lets you dictate into any app: press
a global shortcut, speak, press it again, and the text appears where your
cursor is. Speech is recognised on your computer; nothing is uploaded.

![Dictation tab](images/desktop-phase1.png)

## First run

1. Open the **Models** tab and press **Download** next to a model.
   Parakeet TDT 0.6B v3 is the default and the best choice for Spanish and
   other European languages; Whisper covers about 99 languages. The download
   is the only network access LocuazFlow makes. The file is checked against
   the SHA-256 in [`models/catalog.toml`](../models/catalog.toml) before it
   is unpacked, and you can cancel at any time.
2. The first model you download is selected and loaded automatically
   (about 2 s for Parakeet). Use **Use** to switch and **Delete** to free
   disk space.

![Models tab](images/desktop-phase1-models.png)

Models are stored in:

| OS      | Folder                                            |
|---------|---------------------------------------------------|
| Linux   | `~/.local/share/locuazflow/models`                |
| macOS   | `~/Library/Application Support/LocuazFlow/models` |
| Windows | `%LOCALAPPDATA%\LocuazFlow\models`                |

Set `LOCUAZFLOW_MODELS_DIR` to use another folder. Models you unpacked
yourself work too if the folder has the catalog's name.

## Dictating

- **Global shortcut** (default `Ctrl+Alt+Space`, `Option+Space` on macOS):
  works from any app without switching windows. A short tone marks the
  start and the end of the recording.
- **Toggle** (default): press once to start and again to stop.
  **Hold to talk**: record while the shortcut is held. Change it in
  **Settings → Mode**.
- When you stop, the audio is trimmed, split at pauses into chunks of up to
  20 s and transcribed. The text is then **pasted** into the active app and
  your previous clipboard is restored half a second later. Alternatives in
  **Settings → When done**: type the text key by key (leaves the clipboard
  alone, slower) or only copy it.
- The **Dictate** button in the window records too, but then the text stays
  in the window (use **Copy text**), because the window has the focus.
- **Voice commands** (turn them off in **Settings**): line and paragraph
  breaks ("nueva línea", "punto y aparte", "nuevo párrafo", "new line", "new
  paragraph"), punctuation ("punto y seguido", "punto final", "dos puntos",
  "punto y coma", "abrir/cerrar paréntesis", "abrir/cerrar comillas",
  "abrir/cerrar interrogación", "abrir/cerrar exclamación", and English
  equivalents such as "semicolon", "question mark", "exclamation mark",
  "open/close parenthesis", "open/close quote"), and editing ("borrar última
  palabra" / "delete last word").

Settings are saved to `settings.toml` in `~/.config/locuazflow` (Linux),
`~/Library/Application Support/LocuazFlow` (macOS) or
`%APPDATA%\LocuazFlow` (Windows).

## Personal dictionary

Fix proper nouns, acronyms or words the speech model tends to mishear in
**Settings → Personal dictionary**:

- Type the spoken phrase (for example `locuaz flow`) and the written form
  (`LocuazFlow`), then press **Add** (or Enter).
- Adding an existing spoken phrase again updates its replacement; press
  **Remove** to delete an entry.
- Matching is case-insensitive on whole word boundaries and preserves your
  exact casing (such as `LocuazFlow`, `iPhone` or `API`).
- Entries are saved locally in `settings.toml` alongside your other settings.

## Notes and history

The **Notes** tab keeps a local, searchable log of your dictations and lets
you write longer notes by voice:

- **Automatic history:** enabled by default with **30-day retention**; older
  history entries are pruned automatically. You can pause it temporarily with
  **Pause automatic history** in the **Notes** tab, or change the retention
  period (**Off**, **7 days**, **30 days**, **Forever**) or press **Clear
  history** in **Settings → Notes and history** (clearing history keeps saved
  notes).
- **Search and filter:** full-text, accent-insensitive search across titles,
  tags and bodies, with filters for **All**, **Notes** and **History**.
- **Edit and organise:** create a **New note**, promote a history item with
  **Save as note**, add a title and tags, **Pin** important entries, or append
  more speech directly with **Dictate here**.
- **Export and delete:** copy text, export any entry to `.md` or `.txt` (saved
  under `Documents/LocuazFlow/`), or delete individual entries. Everything is
  stored locally in `notes.sqlite` with SQLite's `secure_delete` enabled so
  deleted text does not linger on disk. See [PRIVACY.md](../PRIVACY.md) for
  details and exact file locations.

## Platform notes

**macOS.** The first recording asks for microphone access. Pasting into
other apps needs **Accessibility** permission: System Settings → Privacy &
Security → Accessibility → enable LocuazFlow (or your terminal, when running
with `cargo run`).

**Windows.** Nothing special. Apps running as administrator do not accept
pasted keystrokes from a normal app; run LocuazFlow as administrator too if
you need that.

**Linux on X11.** Everything works out of the box.

**Linux on Wayland.** Wayland does not let apps grab global shortcuts or
send keystrokes to other apps. LocuazFlow detects Wayland and:

- copies the text to the clipboard instead of pasting it (press `Ctrl+V`);
- offers `locuazflow-desktop --toggle`, which starts or stops a dictation in
  the running window. Bind it to a key in your desktop's keyboard settings
  (GNOME: Settings → Keyboard → Custom Shortcuts; KDE: System Settings →
  Shortcuts → Custom Shortcuts).

The shortcut set inside LocuazFlow still works while an X11 (XWayland) app
has the focus.

## Single instance

Starting `locuazflow-desktop` again while it runs brings the existing window
forward instead of opening a second one (Linux and macOS). The instances
talk over a Unix socket in `$XDG_RUNTIME_DIR` that only your user can open;
no network is involved.

## Known limitations

- No tray icon yet: closing the window quits the app.
- No live text while you speak; the text appears when you stop.
- Typing mode on Linux and pasting on Wayland depend on the limitations
  above.
