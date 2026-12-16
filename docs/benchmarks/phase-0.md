# Phase 0 benchmark — Spanish on CPU

[Leer en español](phase-0.es.md)

**Result: the phase-0 gate is met.** Every model transcribed Spanish faster
than real time on a 4-core CPU with no GPU. Parakeet TDT 0.6B v3 was both the
fastest (about 16× real time) and the most accurate, so it is the default.

- Date: 2026-12-16
- Machine: Intel Xeon @ 2.10 GHz, 4 cores, 15 GB RAM, Linux, no GPU
- Build: `cargo build --release`, sherpa-onnx 2.0.4 (CPU provider), 4 threads
- Command: `locuazflow bench --models-dir <models> --language es --threads 4 es.wav dictado-es-mx.wav`

## Clips

| Clip | Length | Source | Reference text |
|---|---|---|---|
| `es.wav` | 5.3 s | `test_wavs/es.wav` shipped with the Parakeet v3 sherpa-onnx package (real voice) | "No preguntes qué puede hacer tu país por ti, pregunta qué puedes hacer tú por tu país." |
| `dictado-es-mx.wav` | 23.2 s | Synthesised locally with the Piper voice `es_MX-claude-high` (sherpa-onnx TTS + espeak-ng phonemes) | A 69-word work e-mail: "Hola, esta es una prueba del dictado por voz. Quiero escribir un correo…" |

The synthetic clip is clean, single-speaker TTS, so it flatters every model;
it is useful for speed and for spotting gross errors, not for absolute
accuracy. Phase 1 should add real recordings from volunteers.

## Results

RTF = processing time ÷ audio length (lower is better; below 1.0 is faster
than real time). WER = word error rate against the reference, after
lowercasing and removing punctuation. Model load time is measured once per
model; a warm-up run precedes the timed runs.

| Model | Download | Load | Clip | Processing | RTF | WER |
|---|---|---|---|---|---|---|
| Parakeet TDT 0.6B v3 INT8 | 466 MB | 2.2 s | es.wav | 0.35 s | 0.065 | 5.9 % (1 word) |
| Parakeet TDT 0.6B v3 INT8 | 466 MB | 2.2 s | dictado-es-mx.wav | 1.38 s | 0.059 | 1.4 % |
| Whisper base (ONNX) | 198 MB | 0.6 s | es.wav | 0.64 s | 0.121 | 52.9 % |
| Whisper base (ONNX) | 198 MB | 0.6 s | dictado-es-mx.wav | 3.00 s | 0.129 | 7.2 % |
| Whisper small (ONNX) | 610 MB | 1.7 s | es.wav | 1.98 s | 0.372 | 29.4 % |
| Whisper small (ONNX) | 610 MB | 1.7 s | dictado-es-mx.wav | 10.30 s | 0.443 | 4.3 % |

WER on `es.wav` is computed over only 17 words, so one wrong word is 5.9 %.

## Transcripts

<details>
<summary>Raw model output</summary>

| Model | Clip | Output |
|---|---|---|
| Parakeet v3 | es.wav | No preguntes qué puede hacer tu país por ti, pregunta qué puedes hacer quin por tu país. |
| Whisper base | es.wav | No preguntes que puedes hacer tu país por ti, de vuelta que puedes hacer que un corto pás. |
| Whisper small | es.wav | No preguntes que puede hacer tu país por ti. Te pregunta que puedes hacer que importe tu país. |
| Parakeet v3 | dictado-es-mx.wav | Hola esta es una prueba del dictado por vos. Quiero escribir un correo para el equipo de trabajo. Mañana a las 9 de la mañana tenemos la reunión de planeación en la sala principal. Por favor traigan sus avances y las dudas que tengan sobre el proyecto. Si alguien no puede asistir avísenme antes del mediodía para cambiar la fecha. Gracias a todos por su esfuerzo durante esta semana. |
| Whisper base | dictado-es-mx.wav | Hola a esta es una prueba del dictado por vos. Quiero escribir un correo para el equipo de trabajo, mañana a las 9 de la mañana tenemos la reunión de planación en la sala principal. Por favor traigan sus avances y las dudas que tengan sobre el proyecto. Si alguien no puede asistir a vicemerantes del mediodía para cambiar la fecha, gracias a todos por su esfuerzo durante esta semana. |
| Whisper small | dictado-es-mx.wav | Hola, esta es una prueba del dictado por vos. Quiero escribir un correo para el equipo de trabajo. Mañana a las 9 de la mañana tenemos la reunión de planeación en la sala principal. Por favor traigan sus avances y las dudas que tengan sobre el proyecto. Si alguien no puede asistir a bíceme antes del mediodía para cambiar la fecha. Gracias a todos por su esfuerzo durante esta semana. |

</details>

## Not measured yet

- **whisper.cpp backend**: it compiles and is wired into the CLI, but GGML
  model files are hosted on Hugging Face, which the benchmark machine could
  not reach. Run `locuazflow bench` with a `ggml-*.bin` file in the models
  directory to add it.
- **Phones and Apple Silicon**: phase 1 should repeat this on a mid-range
  Android phone and an M-series Mac.
- **Long recordings**: Parakeet's model card recommends splitting at
  silences into 15–20 s chunks; VAD segmentation is phase-1 work.
