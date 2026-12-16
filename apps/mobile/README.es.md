# LocuazFlow móvil

[English](README.md)

La app para teléfonos, escrita en [Slint](https://slint.dev) como la de
escritorio. Por ahora es un prototipo que demuestra que el port a iOS
funciona:

1. la interfaz Slint compila para iOS y se ve a pantalla completa (Skia
   sobre Metal);
2. la biblioteca nativa de sherpa-onnx, que en iOS solo existe como
   framework compartido, se enlaza y se carga al arrancar;
3. el modelo Parakeet transcribe su grabación de prueba en español sin
   conexión.

La captura del micrófono y la descarga de modelos llegan después.

## Cómo ejecutarla

**Escritorio (para trabajar en la interfaz):** `cargo run -p
locuazflow-mobile` abre una ventana del tamaño de un teléfono. Define
`LOCUAZFLOW_MODEL_DIR` con la carpeta de un modelo Parakeet descomprimido
para transcribir su `test_wavs/es.wav` al iniciar (o `LOCUAZFLOW_WAV` para
otro archivo).

**Simulador de iOS (necesita macOS y Xcode):**

```sh
rustup target add aarch64-apple-ios-sim aarch64-apple-ios
apps/mobile/ios/bundle.sh sim          # imprime la ruta de LocuazFlow.app
xcrun simctl boot "iPhone 16"          # cualquier simulador de iPhone
xcrun simctl install booted target/aarch64-apple-ios-sim/debug/LocuazFlow.app
xcrun simctl launch --console booted io.github.santiagodelamora.locuazflow
```

La app busca el modelo en su propia carpeta `Documents/models`; cópialo ahí
con `xcrun simctl get_app_container booted
io.github.santiagodelamora.locuazflow data`.

**Sin Mac:** el [workflow de iOS](../../.github/workflows/ios.yml) hace todo
lo anterior en un runner macOS de GitHub y sube capturas y registros como el
artefacto `ios-simulator`. Ejecútalo desde la pestaña Actions o abre un pull
request que toque `apps/mobile` o `crates`.

Para un iPhone real hace falta firmar con una cuenta de desarrollador de
Apple, y eso aún no está configurado. `bundle.sh device` genera un paquete
sin firmar para comprobar que la compilación para dispositivo enlaza.
