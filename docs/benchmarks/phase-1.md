# Phase 1 benchmark — Whisper vs Parakeet for Spanish dictation

[Leer en español](phase-1.es.md)

**Result: Parakeet TDT 0.6B v3 stays the default.** On a 4-core CPU with no
GPU it had the lowest word error rate (1.4 %) and was the fastest model
(24× real time). Whisper large-v3-turbo came close in accuracy (2.0 %) but
was 7× slower and used almost twice the memory; it is now in the model
catalog as the best choice for languages Parakeet does not cover. Whisper
tiny and base are fast but make too many mistakes in Spanish for dictation.

- Date: 2026-12-16
- Machine: Intel Xeon @ 2.10 GHz, 4 cores, 15 GB RAM, Linux, no GPU
- Build: `cargo build --release`, sherpa-onnx 2.0.4 (CPU provider), 4 threads
- Command, once per model:
  `/usr/bin/time -v locuazflow bench --models-dir <models> --only <model> --language es --threads 4 <clips>`
- Every clip goes through the same path as the desktop app: silence is
  trimmed and audio longer than 20 s is cut at pauses
  (`SpeechEngine::transcribe_segmented`).

## Summary

| Model | Download | Peak RAM | Load | WER (500 words) | Speed (RTF) | 15 s dictation |
|---|---|---|---|---|---|---|
| **Parakeet TDT 0.6B v3 INT8** | 466 MB | 1.3 GB | 1.5 s | **1.4 %** | **0.042** (24× real time) | **0.6 s** |
| Whisper large-v3-turbo | 538 MB | 2.5 GB | 2.1 s | 2.0 % | 0.300 (3.3×) | 4.5 s |
| Whisper small | 610 MB | 1.2 GB | 1.1 s | 4.6 % | 0.393 (2.5×) | 6.7 s |
| Whisper base | 198 MB | 0.6 GB | 0.5 s | 11.0 % | 0.105 (9.5×) | 1.7 s |
| Whisper tiny | 111 MB | 0.5 GB | 0.4 s | 17.8 % | 0.056 (18×) | 0.9 s |

- **WER**: word error rate over all 7 clips (500 reference words), after
  lowercasing and removing punctuation. Accents count: "tu" for "tú" is an
  error. Lower is better.
- **RTF**: processing time ÷ audio length, over all 154 s of audio.
- **15 s dictation**: average time to transcribe the three 13–16 s clips,
  which is the wait after you stop talking.
- **Peak RAM**: maximum resident set size of the whole process.

## Clips

Seven clips, 154 s in total. One is a real voice; the rest are original
dictation texts read by three Piper voices with different accents, two of
them also with added noise.

| Clip | Length | Voice | Content |
|---|---|---|---|
| `voz-real-es` | 5.3 s | Real speaker (Parakeet's `test_wavs/es.wav`) | "No preguntes qué puede hacer tu país por ti…" |
| `voz-real-es-ruido10db` | 5.3 s | Same, plus pink noise at 10 dB SNR | |
| `correo-es_ES` | 14.9 s | Piper `es_ES-davefx-medium` (Spain) | E-mail about a meeting, 53 words |
| `mensaje-es_MX` | 16.3 s | Piper `es_MX-ald-medium` (Mexico) | Chat message with a name and a question, 47 words |
| `mensaje-es_MX-ruido10db` | 16.3 s | Same, plus pink noise at 10 dB SNR | |
| `notas-es_AR` | 12.9 s | Piper `es_AR-daniela-high` (Argentina) | Call notes, 49 words |
| `memo-largo-es_ES` | 83.5 s | Piper `es_ES-davefx-medium` | 270-word project memo (tests cutting at pauses) |

Synthetic voices are clean and regular, so they flatter every model; treat
the absolute numbers as optimistic and the ranking as the useful part. The
only real voice is a 17-word clip, where one wrong word is 5.9 %.

## WER per clip

| Clip | Parakeet v3 | Whisper turbo | Whisper small | Whisper base | Whisper tiny |
|---|---|---|---|---|---|
| voz-real-es | 5.9 % | 5.9 % | 29.4 % | 52.9 % | 35.3 % |
| voz-real-es-ruido10db | 0.0 % | 0.0 % | 17.6 % | 41.2 % | 52.9 % |
| correo-es_ES | 1.9 % | 3.8 % | 5.7 % | 3.8 % | 15.1 % |
| mensaje-es_MX | 0.0 % | 0.0 % | 0.0 % | 10.6 % | 17.0 % |
| mensaje-es_MX-ruido10db | 0.0 % | 0.0 % | 6.4 % | 19.1 % | 31.9 % |
| notas-es_AR | 6.1 % | 6.1 % | 6.1 % | 10.2 % | 18.4 % |
| memo-largo-es_ES | 0.7 % | 1.5 % | 2.2 % | 6.7 % | 12.6 % |

## Processing time per clip

| Clip | Parakeet v3 | Whisper turbo | Whisper small | Whisper base | Whisper tiny |
|---|---|---|---|---|---|
| voz-real-es (5.3 s) | 0.27 s | 1.36 s | 1.54 s | 0.47 s | 0.26 s |
| correo-es_ES (14.9 s) | 0.69 s | 4.44 s | 5.75 s | 1.71 s | 0.96 s |
| mensaje-es_MX (16.3 s) | 0.62 s | 4.69 s | 6.98 s | 1.66 s | 0.92 s |
| notas-es_AR (12.9 s) | 0.54 s | 4.51 s | 7.40 s | 1.59 s | 0.80 s |
| memo-largo-es_ES (83.5 s) | 3.53 s | 25.13 s | 30.31 s | 8.77 s | 4.65 s |

## Observations

- **Noise (10 dB SNR)** added no errors for Parakeet or turbo. On the
  Mexican message it took Whisper small from 0 to 6.4 %, base from 10.6 to
  19.1 % and tiny from 17.0 to 31.9 %. (On the 17-word real clip the
  changes go both ways and are too small to read into.)
- **Long audio**: cutting the 83 s memo at pauses kept Parakeet's error rate
  at 0.7 % (2 of 270 words) and its speed unchanged.
- **Shared mistakes**: every model wrote "de mal" for "anual" in
  `notas-es_AR`, and Parakeet and turbo wrote "fusione" for "funcione". The
  synthetic Argentine voice pronounces those words unclearly, so this says
  more about the clip than the models.
- **Typical errors**: Parakeet and turbo miss one word in the real clip
  ("quin" / "quién" for "tú"). Whisper base and tiny invent words and drop
  sentence boundaries.
- **Memory**: turbo needs about 2.5 GB, too much for many phones;
  Parakeet's 1.3 GB fits mid-range phones (phase 3 will measure that).

## Not measured yet

- **Real speakers**: we need recordings from volunteers with different
  accents, microphones and rooms. Please share some (see CONTRIBUTING).
- **Whisper large-v3 and medium** (1–1.9 GB downloads): expected to be
  slower than turbo on CPU without being more accurate for Spanish.
- **whisper.cpp backend**: its GGML models are hosted on Hugging Face, which
  the benchmark machine cannot reach.
- **Apple Silicon, Windows laptops and phones.**

## Reproduce

```sh
# Models
for id in parakeet-tdt-0.6b-v3-int8 whisper-turbo-onnx whisper-small-onnx whisper-base-onnx whisper-tiny-onnx; do
  cargo run -q --release -p locuazflow-cli -- models --dir models/downloaded --download $id
done

# Clips (needs Python with numpy and sherpa-onnx, and espeak-ng)
mkdir -p tts clips
pip install sherpa-onnx numpy
for v in vits-piper-es_ES-davefx-medium vits-piper-es_MX-ald-medium vits-piper-es_AR-daniela-high; do
  curl -L https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/$v.tar.bz2 | tar xj -C tts
done
python3 docs/benchmarks/phase-1/make_clips.py tts clips
cp models/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8/test_wavs/es.wav clips/voz-real-es.wav
echo "No preguntes qué puede hacer tu país por ti, pregunta qué puedes hacer tú por tu país." > clips/voz-real-es.txt
python3 docs/benchmarks/phase-1/add_noise.py clips/voz-real-es.wav clips/voz-real-es-ruido10db.wav 10
python3 docs/benchmarks/phase-1/add_noise.py clips/mensaje-es_MX.wav clips/mensaje-es_MX-ruido10db.wav 10
cp clips/voz-real-es.txt clips/voz-real-es-ruido10db.txt
cp clips/mensaje-es_MX.txt clips/mensaje-es_MX-ruido10db.txt

# Benchmark: each WAV's .txt sibling is its reference
cargo run --release -p locuazflow-cli -- bench --models-dir models/downloaded --language es --no-text clips/*.wav
```
