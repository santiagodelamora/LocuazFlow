# 0002 — Interfaz: Slint en todas partes, teclados nativos vía UniFFI

[Read in English](0002-ui-slint.md)

- Estado: Aceptada
- Fecha: 2026-12-16

## Contexto

Necesitamos una sola interfaz para Windows, macOS, Linux, Android e iOS,
idealmente en Rust. Opciones consideradas: Tauri 2 (interfaz web en un
webview), Slint (interfaz nativa declarativa, Rust), Dioxus 0.7 (estilo
React, con el soporte móvil aún madurando) e interfaces totalmente nativas
por plataforma (Compose, SwiftUI) sobre un núcleo en Rust.

## Decisión

- **Slint** para la app de escritorio y la app móvil principal, compartiendo
  componentes `.slint` (futuro crate `locuazflow-ui`).
- Los teclados del sistema son la excepción: un `InputMethodService` de
  Android y una extensión de teclado de iOS no pueden ser ventanas de Slint,
  así que son capas finas en Kotlin y Swift que llaman al mismo núcleo en
  Rust mediante **UniFFI** (futuro crate `locuazflow-ffi`).
- En iOS, las extensiones de teclado no pueden usar el micrófono y tienen
  poca memoria, así que la app principal graba y transcribe, y le pasa el
  texto al teclado a través de un App Group.

## Consecuencias

- Toda la lógica y la mayor parte de la interfaz se quedan en Rust; sin
  webview y con binarios pequeños.
- Slint se usa bajo su opción **GPLv3**, que coincide con nuestra licencia
  (ADR 0003) y no exige insignia de atribución.
- Menos contribuidores conocen `.slint` que HTML. CONTRIBUTING documenta la
  vista previa en vivo de VS Code para facilitar la entrada.
- Slint en iOS tiene menos recorrido que en Android y escritorio. La fase 1
  empieza con un prototipo pequeño de iOS en una Mac; si se queda corto, solo
  la interfaz de iOS pasa a SwiftUI, y el núcleo no se ve afectado.
- Slint no ofrece atajos globales ni inyección de texto; la app de escritorio
  usará `global-hotkey`, `enigo` y `arboard`.
- El código que genera Slint usa `unsafe`, así que el lint del workspace es
  `unsafe_code = "deny"` (se puede anular) en lugar de `forbid`.
