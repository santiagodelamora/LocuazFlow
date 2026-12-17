# LocuazFlow para Android

[English](README.md)

Un **teclado de dictado** para Android y una pequeña app de configuración.
Elige el teclado LocuazFlow en cualquier app, toca el micrófono, habla y
vuelve a tocar: el audio se transcribe **en el teléfono** con Parakeet TDT
0.6B v3 y se escribe en el campo de texto. Después de descargar el modelo
una vez, no hace falta internet.

> Versión de desarrollo temprana (fase 3). Puede tener asperezas.

## Instalar una versión de prueba

1. Abre la última ejecución correcta del
   [workflow de Android](https://github.com/santiagodelamora/LocuazFlow/actions/workflows/android.yml)
   y descarga el artefacto `LocuazFlow-android-apk` (un zip con el APK).
2. Copia `LocuazFlow-dev-<commit>.apk` al teléfono y ábrelo. Android pide
   permitir instalar apps desde ese origen (navegador o gestor de
   archivos); permítelo para esta instalación.
3. Abre **LocuazFlow** y sigue los pasos de la pantalla:
   1. permite el micrófono;
   2. descarga el modelo (466 MB, una sola vez; mejor con wifi; deja la app
      abierta hasta que diga que el modelo está listo);
   3. activa el teclado (Android avisa de que los teclados pueden leer lo
      que escribes; LocuazFlow no guarda nada y solo usa la red para
      descargar el modelo) y elígelo;
   4. pruébalo en el campo de prueba.

Todas las compilaciones de CI se firman con la misma clave de desarrollo
(`app/dev.keystore`), así que las nuevas se instalan como actualización de
las anteriores. Esa clave es pública: solo sirve para pruebas, nunca para
lanzamientos oficiales.

## El teclado

| Tecla | Qué hace |
|---|---|
| 🎤 (botón grande) | Toca para empezar a escuchar y otra vez para transcribir y escribir. **Cancelar** descarta la grabación. |
| 🌐 | Vuelve a tu teclado anterior (mantén pulsado para ver todos). |
| `,` `.` espacio | Puntuación y espacio, para retoques. |
| ⌫ | Borrar (mantén pulsado para repetir). |
| ⏎ | Intro, o la acción del campo (enviar, buscar…). |

El modelo pone puntuación y mayúsculas por sí mismo. Los comandos de voz
funcionan como en escritorio: «nueva línea», «punto y aparte», «nuevo
párrafo» (y «new line», «new paragraph»). Se añade un espacio automático
cuando el texto quedaría pegado a la palabra anterior.

El primer dictado tras abrir el teclado puede tardar unos segundos mientras
el modelo se carga en memoria (alrededor de 1 GB de RAM mientras está
cargado).

## Cómo está hecho

```text
apps/android/
  app/src/main/java/…/locuazflow/
    Core.kt                el núcleo en Rust (uno por proceso) + estado de la descarga
    DictationKeyboard.kt   el InputMethodService
    Recorder.kt            micrófono → PCM 16 kHz mono 16 bits en memoria
    MainActivity.kt        pantalla de configuración
    SelfTestActivity.kt    prueba de punta a punta que usa CI
  build-core.sh            compila el núcleo en Rust y los bindings de Kotlin
  ci/emulator-test.sh      lo que CI ejecuta en el emulador
```

La lógica está en Rust: `crates/locuazflow-ffi` expone el catálogo, la
descarga verificada de modelos, la carga del modelo y la transcripción
mediante [UniFFI](https://mozilla.github.io/uniffi-rs/). `build-core.sh` lo
compila con [cargo-ndk](https://github.com/bbqsrc/cargo-ndk), copia al lado
`libsherpa-onnx-c-api.so` y `libonnxruntime.so` de sherpa-onnx y genera los
bindings de Kotlin (paquete `io.github.santiagodelamora.locuazflow.core`).
Kotlin solo dibuja la interfaz, graba el micrófono (`AudioRecord`) y habla
con Android.

Por ahora la pantalla de configuración usa vistas normales de Android. La
app del teléfono con Notas (fase 3) está prevista en Slint, como en
escritorio ([ADR 0002](../../docs/adr/0002-ui-slint.es.md)); el teclado
sigue en Kotlin, porque un método de entrada no puede ser una ventana de
Slint.

## Compilar en local

Necesitas Linux o macOS (o WSL en Windows), el SDK y el NDK de Android,
JDK 17, Rust con los targets de Android y cargo-ndk:

```sh
rustup target add aarch64-linux-android x86_64-linux-android
cargo install cargo-ndk
export ANDROID_NDK_HOME=/ruta/al/ndk
cd apps/android
./gradlew assembleRelease     # ejecuta antes build-core.sh
# app/build/outputs/apk/release/app-release.apk
```

`LOCUAZFLOW_ABIS="arm64-v8a"` compila solo para teléfonos (más rápido);
`x86_64` es para el emulador. Pasa `-Plocuazflow.skipCore` a Gradle si la
parte en Rust ya está compilada.

## Pruebas

`.github/workflows/android.yml` compila el APK y ejecuta
`SelfTestActivity` en un emulador x86_64 (API 34): descarga el modelo desde
la app, transcribe `test_wavs/es.wav` desde el archivo y como PCM en bruto
(el camino del teclado) y abre el teclado para una captura. Las capturas se
imprimen en base64 en el log y se suben como artefactos.

Solo el shell y el sistema pueden abrir `SelfTestActivity` (requiere el
permiso `DUMP`):

```sh
adb shell am start -n io.github.santiagodelamora.locuazflow/.SelfTestActivity
adb logcat -s LocuazFlow
```

El emulador no tiene micrófono real, así que la grabación en sí solo se
prueba en teléfonos reales.
