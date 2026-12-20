# Notas para agentes de programación con IA

[Read in English](AGENTS.md)

Este archivo es para agentes de IA (y personas nuevas) que retoman
LocuazFlow. Resume las reglas, el estado actual y lo que ya se probó, para que
no tengas que redescubrirlo. Léelo junto con [README.es.md](README.es.md),
[CONTRIBUTING.es.md](CONTRIBUTING.es.md) y los [ADR](docs/adr/README.es.md).
Si este archivo y esos documentos no coinciden, mandan ellos; corrige este
archivo. Si las versiones en inglés y español difieren, manda la inglesa.

## Qué es el proyecto

Dictado por voz (voz a texto) para escritorio (Windows, macOS, Linux) y móvil
(Android, iOS), escrito en Rust. **Todo se ejecuta en el dispositivo**: sin
nube, sin cuentas y sin telemetría. El único acceso a la red permitido es la
descarga de un modelo que inicia el usuario, comprobada con su hash SHA-256.
Licencia GPL-3.0-or-later con firma DCO.

Decisiones principales (ver `docs/adr/`):

- Motor: sherpa-onnx con Parakeet TDT 0.6B v3 INT8 por defecto; modelos
  Whisper (ONNX) en el catálogo; whisper.cpp como backend opcional
  ([ADR 0001](docs/adr/0001-speech-engines.es.md)).
- Interfaz: Slint (opción GPLv3) en escritorio y móvil; los teclados de
  Android e iOS son Kotlin/Swift sobre el núcleo en Rust mediante UniFFI
  (`crates/locuazflow-ffi`, [ADR 0002](docs/adr/0002-ui-slint.es.md)).
- Notas / notetaker: SQLite + FTS5 (`crates/locuazflow-notes`), exportación a
  Markdown y texto plano, historial activado por defecto con 30 días de
  retención ([ADR 0004](docs/adr/0004-notes.es.md); crate y pestaña **Notas**
  de escritorio implementados, app de Notas móvil pendiente).

## Reglas para cada cambio

1. **Ramas.** `stable` es la rama por defecto y solo recibe lanzamientos
   estables y funcionales. `develop` es la rama de integración. Crea una rama
   por característica o arreglo **desde `develop`** y abre el pull request
   **contra `develop`**. Nunca abras un PR de característica contra `stable`.
2. **Commits.** Usa Conventional Commits (`feat:`, `fix:`, `docs:`, `ci:`…) y
   firma cada commit con `git commit -s` (DCO). Fírmalo desde el primer
   commit: corregirlo después con amend y force-push es fácil de estropear.
3. **Autoría.** El mantenedor pide que los commits hechos por un agente
   vayan a su nombre y que no figure el agente como coautor:

   ```sh
   git -c user.name="Santiago" \
       -c user.email="172657715+santiagodelamora@users.noreply.github.com" \
       commit -s
   ```

4. **Documentación bilingüe.** Cada `NOMBRE.md` tiene un `NOMBRE.es.md`
   enlazado arriba. Actualiza los dos; si difieren, manda el inglés. Los
   issues y PR pueden ir en inglés o en español. El mantenedor trabaja en
   español.
5. **Sin nuevo acceso a la red ni telemetría.** La lógica va en `crates/`;
   las apps solo dibujan la interfaz y hablan con el sistema operativo. Los
   cambios grandes (motor, framework, licencia) necesitan antes un ADR.
6. **Antes de hacer push:**

   ```sh
   cargo fmt --all
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   ```

   `deny.toml` (cargo-deny) limita las licencias: por ejemplo se evitó el
   crate `dirs` porque su dependencia `option-ext` es MPL-2.0; las rutas por
   usuario están en `locuazflow_core::paths`. La única excepción MPL-2.0 es
   UniFFI (sus crates están listados uno a uno en `deny.toml`).

## Estado por fases

La hoja de ruta está en el [README](README.es.md). A diciembre de 2026:

| Fase | Estado |
|---|---|
| 0 — Cimientos | Hecha: repo, CI, archivos de comunidad, prototipo CLI, [benchmark](docs/benchmarks/phase-0.es.md). |
| 1 — MVP de escritorio | Hecha en `develop`: atajo global → grabar → transcribir → pegar, gestor de modelos, instalador de Windows (Inno Setup + zip portable generados en CI). [Benchmark](docs/benchmarks/phase-1.es.md): Parakeet v3 1,4 % de WER en español, ~24× tiempo real en 4 núcleos de CPU. |
| 2 — Escritorio 1.0 | En curso: Notas (`crates/locuazflow-notes` + pestaña **Notas** en escritorio), diccionario personal y comandos de voz ampliados hechos en `develop`, además de los bindings UniFFI del núcleo (`crates/locuazflow-ffi`) adelantados para Android. Pendiente: texto parcial en vivo, botón circular flotante (pequeño círculo siempre visible para iniciar/detener la grabación como alternativa al atajo global, sin robar el foco), icono en la bandeja, instaladores firmados, `locuazflow-ui`. |
| 3 — Android | Empezada: teclado de dictado (InputMethodService) + pantalla de configuración en Kotlin en `apps/android`; CI compila el APK y lo prueba en un emulador; el dictado funciona en el teléfono del mantenedor. App de Notas (Slint) sin empezar. Ver [apps/android/README.es.md](apps/android/README.es.md). |
| 4 — iOS | Un prototipo en Slint corre en el simulador de iOS en CI (ver abajo). Extensión de teclado y compilación para dispositivo real sin empezar. |
| 5 — Extras | Solo ideas. |

El mantenedor tiene además un documento de planificación fuera del
repositorio; pídeselo si necesitas más contexto del que dan el README y los
ADR.

## Compilar

- La versión mínima es **Rust 1.95** (la exige Slint 1.19).
- Paquetes en Linux: `libfontconfig1-dev libxkbcommon-dev libasound2-dev`.
- `sherpa-onnx-sys` descarga bibliotecas estáticas precompiladas de GitHub al
  compilar. Sin conexión o detrás de un proxy que intercepta TLS, descarga tú
  `sherpa-onnx-v<versión>-<plataforma>-static-lib.tar.bz2` y define
  `SHERPA_ONNX_ARCHIVE_DIR` con su carpeta.
- El modo de enlace se elige por target en `crates/locuazflow-engine`:
  `static` en escritorio, `shared` en iOS/Android (ahí sherpa-onnx solo trae
  bibliotecas compartidas).
- En Windows se compila con `+crt-static` porque sherpa-onnx usa `/MT`.
- **Trampa de la caché en CI:** un acierto parcial de `Swatinem/rust-cache`
  puede restaurar la salida de `sherpa-onnx-sys` sin sus `.a` ("could not
  find native static library sherpa-onnx-c-api"). Los workflows borran
  `target/*/build/sherpa-onnx-sys-*`, sus fingerprints y
  `target/sherpa-onnx-prebuilt` tras restaurar la caché. Conserva ese paso si
  los editas. **Cargo reciente** (visto en diciembre de 2026 con el stable de
  CI) guarda los build scripts en `build/<crate>/<hash>/` en vez de
  `build/<crate>-<hash>/`, así que el patrón antiguo `sherpa-onnx-sys-*` ya no
  coincide; `android.yml` borra todo lo que se llame `sherpa-onnx-sys*` dentro
  de `target/` (error de enlace en Android: "unable to find library
  -lsherpa-onnx-c-api"). Puede que los demás workflows necesiten lo mismo.
- Los modelos nunca se suben al repo; van a la carpeta de datos del usuario o
  a `models/downloaded/`, que está ignorada.

## Workflows

| Workflow | Qué hace |
|---|---|
| `ci.yml` | fmt, clippy (`-D warnings`), tests, compilación con whisper.cpp. |
| `windows-installer.yml` | Genera el instalador de Windows y el zip portable en cada push a `develop` (artefactos); una etiqueta `v*` publica un release. Aún sin firma de código, así que SmartScreen avisa. |
| `android.yml` | Compila el núcleo en Rust con cargo-ndk (`apps/android/build-core.sh`), el APK con Gradle y ejecuta `SelfTestActivity` en un emulador x86_64 (descarga el modelo desde la app y transcribe `test_wavs/es.wav`). Sube el APK como `LocuazFlow-android-apk` e imprime capturas pequeñas en base64 en el log. |
| `ios.yml` | Compila la app móvil para el simulador de iOS y para dispositivo (sin firmar) en runners macOS, la ejecuta en el simulador e imprime capturas pequeñas en base64 en el log. Se usa porque el mantenedor no tiene Mac. |

## Probar sin hardware

- **Escritorio de punta a punta en Linux:** ejecuta en Xvfb; usa el plugin
  `file` de ALSA en `~/.asoundrc` (archivo de entrada raw S16LE a 16 kHz)
  como micrófono virtual; una ventana pequeña de Tk como app destino; manda
  el atajo con `xdotool`. Instala `libxkbcommon-x11-0 xdotool` y llama a
  `xdotool windowfocus --sync <id>` antes de mandar teclas (sin gestor de
  ventanas un clic no da el foco). El plugin de ALSA no marca el ritmo, así
  que graba silencios largos; el corte por pausas los recorta.
- **Código solo de Windows desde Linux:** `rustup target add
  x86_64-pc-windows-msvc` y luego `cargo clippy --target
  x86_64-pc-windows-msvc` (para código que arrastra bibliotecas nativas
  sirve un crate de prueba con módulos `#[path]`).
- **iOS:** solo mediante `ios.yml`. `apps/mobile/ios/bundle.sh` arma el
  `.app` sin Xcode. La app busca los modelos en `$HOME/Documents/models`
  dentro de su contenedor; CI copia uno ahí con `simctl get_app_container`.
- **Android:** aquí solo mediante `android.yml` (este tipo de entorno a
  menudo no llega a `dl.google.com`, así que no hay SDK/NDK ni plugin de
  Gradle para Android). Aun así se puede comprobar el Kotlin en local:
  compila las fuentes con `kotlinc` contra el jar `android-all` de
  Robolectric (Maven Central) más `jna.jar`, los bindings generados (`cargo
  run -p uniffi-bindgen -- generate --library
  target/debug/liblocuazflow_ffi.so --language kotlin`) y un `R`/`BuildConfig`
  de mentira. `crates/locuazflow-ffi/tests/end_to_end.rs` (ignorado por
  defecto) ejecuta en el host el camino descarga → carga → transcripción de
  la app.
- **Audio de prueba:** los clips en español del benchmark se sintetizaron con
  Piper mediante el paquete de Python `sherpa-onnx` (en 2.0.4 hay que pasar
  los fonemas de espeak-ng en `GenerationConfig.phoneme_codepoints`).

## Lo que se probó en hardware real

- **Windows (diciembre de 2026):** el instalador funciona y el dictado
  funciona bien. Atajo por defecto `Ctrl+Alt+Space` (`Option+Space` en
  macOS); modos alternar o mantener; el pegado usa enigo + arboard y
  restaura el portapapeles.
- **Grabación del atajo:** el usuario hace clic en el recuadro y pulsa la
  combinación; `Esc` cancela; se rechazan teclas solas o solo con Shift
  (salvo las teclas F). Los errores que ve el usuario están en lenguaje
  llano; los detalles técnicos van a stderr.
- **Limitación conocida:** las combinaciones con la tecla Windows (Win+F,
  Win+Alt+…) se las queda el shell de Windows antes de que la ventana de
  Slint las vea, y `Win+Space` está reservada por Windows
  (`AlreadyRegistered`). Se probó un gancho de teclado de bajo nivel
  (`WH_KEYBOARD_LL`) y **no funcionó** en Windows real (no registraba
  teclas y el shell seguía actuando); se revirtió. **No vuelvas a intentar
  esa vía salvo que el mantenedor lo pida.**
- En Windows no hay comprobación de instancia única ni `--toggle` (la IPC
  solo usa sockets Unix). En Wayland el texto queda en el portapapeles y se
  puede asignar `locuazflow-desktop --toggle` a un atajo del compositor.
- **Simulador de iOS:** Slint (winit + Skia/Metal) arranca a pantalla
  completa; Parakeet v3 transcribe el clip de ejemplo en español igual que
  en escritorio.
- **Emulador de Android:** ver `android.yml`; el emulador no tiene
  micrófono real, así que la captura con `AudioRecord` solo se prueba en
  teléfonos.
- **Teléfono Android (diciembre de 2026):** el mantenedor instaló el APK
  de CI en su propio teléfono; dictar con el teclado y el micrófono real
  funciona bien.
- **Sin probar todavía:** micrófono real en macOS (permiso de
  Accesibilidad), Wayland nativo, micrófono en iOS, iPhone real.

## Trabajo pendiente e ideas

- Fase 2 (escritorio 1.0): texto parcial en vivo, botón circular flotante
  (pequeño círculo siempre visible para iniciar/detener la grabación como
  alternativa al atajo global, sin robar el foco de la app activa para que
  el pegado siga funcionando), icono en la bandeja, instaladores firmados,
  crate de interfaz compartida (`locuazflow-ui`).
- Android (fase 3): app de Notas en Slint; historial (ADR 0004); firma de lanzamientos con una clave secreta
  en vez de la clave pública de desarrollo; F-Droid. Nota: en Android la
  descarga del modelo usa los certificados de Mozilla (`webpki-roots`)
  porque `rustls-platform-verifier` necesita configurarse por JNI allí.
- iOS (fase 4): extensión de teclado y firma para dispositivos reales, que
  requiere una cuenta de Apple Developer. Las extensiones de teclado de iOS no pueden usar el micrófono,
  así que la grabación debe hacerse en la app principal.
- Idea: limpiar o dar formato al texto transcrito con un modelo local
  pequeño (el «formato con LLM local opcional» de la fase 5). Aún sin
  diseñar: proponlo antes en un issue o ADR.
