# LocuazFlow

**Dictado por voz que nunca sale de tu dispositivo.** LocuazFlow convierte tu
voz en texto en tu propia computadora o teléfono, con modelos de IA abiertos,
sin nube, sin cuentas y sin telemetría. Está escrito en Rust y se distribuye
bajo la licencia GPL-3.0-or-later.

[Read in English](README.md)

> **Estado: fase 1 (MVP de escritorio) hecha; fase 2 en curso; fase 3
> (Android) empezada.** La app de escritorio dicta en cualquier app con un
> atajo global, descarga sus propios modelos e incluye Notas (historial de
> dictados y notas con búsqueda), diccionario personal y comandos de voz.
> Windows tiene un instalador sin firmar que genera CI (artefactos del
> workflow "Windows installer"); en macOS y Linux se compila desde el código.
> En Android hay un teclado de dictado en pruebas: CI compila el APK
> ([guía](apps/android/README.es.md)). Consulta la hoja de ruta abajo.

![App de escritorio de LocuazFlow tras dictar en español sin conexión](docs/images/desktop-phase1.png)

## Por qué

- **100% local.** El audio se procesa en el dispositivo. La única conexión de
  red que harán las apps es la descarga de modelos que tú inicies, desde una
  URL visible y verificada con SHA-256.
- **Sin telemetría.** Ni analítica, ni reportes de errores automáticos, ni SDK
  de terceros. La CI rechaza dependencias conocidas por enviar datos.
- **Abierto.** GPL-3.0-or-later: cualquier fork también debe ser abierto.
  [PRIVACY.es.md](PRIVACY.es.md) explica cómo comprobarlo tú mismo.

## Plataformas

| Plataforma | Interfaz | Estado |
|---|---|---|
| Windows, macOS, Linux | App de escritorio (Slint) | Fase 2 en curso: atajo, pegado, descarga de modelos, Notas, diccionario personal y comandos de voz ([guía](docs/desktop.es.md)) |
| Android | Teclado de dictado (Kotlin) + app de configuración; app de Notas (Slint) más adelante | Fase 3 empezada: versiones de prueba desde CI ([guía](apps/android/README.es.md)) |
| iOS | App (Slint) + extensión de teclado (Swift) | Fase 4 |
| Cualquiera | Prototipo `locuazflow` de línea de comandos | Funciona hoy |

## Modelos

El modelo por defecto es **Parakeet TDT 0.6B v3** (466 MB, 25 idiomas europeos,
incluido el español, licencia CC-BY-4.0 de NVIDIA). También hay Whisper
large-v3-turbo, small, base y tiny en ONNX (licencia MIT de OpenAI), y
archivos GGML/GGUF de Whisper mediante el backend opcional `whisper-cpp`. En
el [benchmark de la fase 1](docs/benchmarks/phase-1.es.md), con una CPU de 4
núcleos sin GPU, Parakeet v3 tuvo la menor tasa de error en español (1,4 %)
y fue 24 veces más rápido que tiempo real; Whisper turbo llegó al 2,0 % pero
fue 7 veces más lento ([fase 0](docs/benchmarks/phase-0.es.md)).

## Probar el prototipo

Necesitas Rust 1.95 o superior (lo exige Slint 1.19). Los comandos están en el
[README en inglés](README.md#try-the-prototype); en resumen:

```sh
# Descarga el modelo (comprueba el SHA-256); es el único comando que usa la red
MODEL=$(cargo run -q --release -p locuazflow-cli -- models --download parakeet-tdt-0.6b-v3-int8)
cargo run --release -p locuazflow-cli -- transcribe --model "$MODEL" mi-audio.wav

# App de escritorio: descarga un modelo en la pestaña Modelos y pulsa
# Ctrl+Alt+Espacio (Opción+Espacio en macOS) en cualquier app
cargo run --release -p locuazflow-desktop
```

## Hoja de ruta

| Fase | Objetivo | Meta para avanzar |
|---|---|---|
| 0 — Fundaciones | Repositorio, CI, archivos de comunidad, prototipo CLI | Español más rápido que tiempo real ✅ |
| 1 — MVP escritorio | Atajo global → grabar → transcribir → pegar en cualquier app | v0.1 pública |
| 2 — Escritorio 1.0 | Texto parcial en vivo, botón circular flotante (alternativa al atajo para iniciar/detener el dictado), diccionario, comandos de voz, Notas (historial de dictados y notas con búsqueda), instaladores firmados | v1.0 estable |
| 3 — Android | App de Notas + teclado del sistema; F-Droid | Uso diario en gama media |
| 4 — iOS | App de Notas que graba + extensión de teclado | Las cuatro interfaces publicadas |
| 5 — Extras | Modelos en streaming, más idiomas, grabaciones largas (reuniones) en Notas, LLM local opcional para formato y resúmenes | Según la comunidad |

**Notas** es un notetaker local integrado en la app de escritorio (y previsto
para móvil): cada dictado queda en un historial local con búsqueda, y puedes
escribir notas más largas por voz y exportarlas a Markdown o texto plano (la
grabación de reuniones llegará en la fase 5). Nada sale del dispositivo.
Consulta el diseño en el [ADR 0004](docs/adr/0004-notes.es.md).

## Contribuir

Las contribuciones son bienvenidas, en español o en inglés: puedes abrir
issues y pull requests en cualquiera de los dos idiomas. Empieza por la
[guía para contribuir](CONTRIBUTING.es.md) y el
[Código de Conducta](CODE_OF_CONDUCT.es.md). Las decisiones de arquitectura
están en [`docs/adr/`](docs/adr/README.es.md). Para reportar un problema de
seguridad, consulta [SECURITY.es.md](SECURITY.es.md).

Ramas: `stable` es la rama por defecto y solo recibe lanzamientos estables;
`develop` es la rama de desarrollo. Cada característica o corrección va en su
propia rama creada desde `develop` (por ejemplo `feat/atajo-global`), y su
pull request apunta a `develop`, nunca directamente a `stable`.

## Licencia

LocuazFlow es software libre bajo la GNU General Public License, versión 3 o
posterior. Consulta [LICENSE](LICENSE). Los pesos de los modelos no forman
parte del repositorio y conservan sus propias licencias.
