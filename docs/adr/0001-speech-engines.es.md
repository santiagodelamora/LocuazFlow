# 0001 — Motores de voz: sherpa-onnx por defecto, whisper.cpp opcional

[Read in English](0001-speech-engines.md)

- Estado: Aceptada
- Fecha: 2026-12-16

## Contexto

LocuazFlow debe transcribir español e inglés en el dispositivo, en CPUs de
escritorio sin GPU y en teléfonos, desde Rust. Los principales candidatos en
2026:

- **sherpa-onnx** (k2-fsa, Apache-2.0): ONNX Runtime con bibliotecas
  estáticas precompiladas para Windows, macOS, Linux, Android e iOS, y un
  crate oficial de Rust. Ejecuta NVIDIA Parakeet TDT, Whisper, Moonshine,
  Silero VAD y más.
- **whisper.cpp** mediante `whisper-rs` (MIT / Unlicense): la familia Whisper
  en GGML/GGUF, con aceleración Metal, CUDA y Vulkan.
- **candle** (Hugging Face): Rust puro, pero hoy más lento en CPUs móviles.

## Decisión

- Las interfaces dependen solo del trait `SpeechEngine` de
  `locuazflow-engine`.
- El backend por defecto es **sherpa-onnx** (feature `sherpa`), y el modelo
  por defecto es **Parakeet TDT 0.6B v3 INT8**.
- **whisper.cpp** es un backend opcional (feature `whisper-cpp`) para quien
  quiera modelos GGML/GGUF o aceleración por GPU con Metal/CUDA/Vulkan.
- Los modelos Whisper en ONNX (tiny/base/small) cubren los idiomas que
  Parakeet no tiene y los dispositivos con poca memoria.

## Evidencia

Benchmark de la fase 0 en una CPU Xeon de 4 núcleos, sin GPU
([detalles](../benchmarks/phase-0.es.md)): Parakeet v3 transcribió 23 s de
español en 1,4 s (RTF 0,06) con el mejor resultado de los tres modelos;
Whisper base tardó 3,0 s (RTF 0,13) y Whisper small 10,3 s (RTF 0,44).

## Consecuencias

- Las compilaciones descargan de GitHub las bibliotecas precompiladas de
  sherpa-onnx (o usan `SHERPA_ONNX_ARCHIVE_DIR` sin conexión). Esto ocurre
  solo al compilar; las apps nunca se conectan a la red para ello.
- Los pesos de Parakeet son CC-BY-4.0: la app debe mostrar la atribución a
  NVIDIA.
- Parakeet empeora con clips largos de una sola pieza. Su ficha de modelo
  recomienda cortar el audio en los silencios en fragmentos de 15–20 s, así
  que la fase 1 añade segmentación con Silero VAD antes del reconocimiento.
- Dos backends nativos implican dos conjuntos de requisitos de compilación;
  la CI compila ambos.
