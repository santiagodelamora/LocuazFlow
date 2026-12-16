# Benchmark de la fase 1: Whisper frente a Parakeet para dictar en español

[Read in English](phase-1.md)

**Resultado: Parakeet TDT 0.6B v3 sigue siendo el modelo por defecto.** En
una CPU de 4 núcleos sin GPU tuvo la menor tasa de error por palabra
(1,4 %) y fue el más rápido (24 veces más rápido que tiempo real). Whisper
large-v3-turbo se acercó en precisión (2,0 %), pero fue 7 veces más lento y
usó casi el doble de memoria; ahora está en el catálogo como la mejor opción
para los idiomas que Parakeet no cubre. Whisper tiny y base son rápidos,
pero cometen demasiados errores en español para dictar.

- Fecha: 2026-12-16
- Equipo: Intel Xeon a 2,10 GHz, 4 núcleos, 15 GB de RAM, Linux, sin GPU
- Compilación: `cargo build --release`, sherpa-onnx 2.0.4 (proveedor CPU), 4 hilos
- Comando, una vez por modelo:
  `/usr/bin/time -v locuazflow bench --models-dir <modelos> --only <modelo> --language es --threads 4 <audios>`
- Cada audio sigue el mismo camino que en la app de escritorio: se recorta
  el silencio y el audio de más de 20 s se corta en las pausas
  (`SpeechEngine::transcribe_segmented`).

## Resumen

| Modelo | Descarga | RAM máxima | Carga | WER (500 palabras) | Velocidad (RTF) | Dictado de 15 s |
|---|---|---|---|---|---|---|
| **Parakeet TDT 0.6B v3 INT8** | 466 MB | 1,3 GB | 1,5 s | **1,4 %** | **0,042** (24× tiempo real) | **0,6 s** |
| Whisper large-v3-turbo | 538 MB | 2,5 GB | 2,1 s | 2,0 % | 0,300 (3,3×) | 4,5 s |
| Whisper small | 610 MB | 1,2 GB | 1,1 s | 4,6 % | 0,393 (2,5×) | 6,7 s |
| Whisper base | 198 MB | 0,6 GB | 0,5 s | 11,0 % | 0,105 (9,5×) | 1,7 s |
| Whisper tiny | 111 MB | 0,5 GB | 0,4 s | 17,8 % | 0,056 (18×) | 0,9 s |

- **WER**: tasa de error por palabra sobre los 7 audios (500 palabras de
  referencia), tras pasar a minúsculas y quitar la puntuación. Las tildes
  cuentan: "tu" en vez de "tú" es un error. Menos es mejor.
- **RTF**: tiempo de proceso ÷ duración del audio, sobre los 154 s de audio.
- **Dictado de 15 s**: tiempo medio para transcribir los tres audios de
  13 a 16 s, que es la espera después de dejar de hablar.
- **RAM máxima**: tamaño residente máximo del proceso completo.

## Audios

Siete audios, 154 s en total. Uno es una voz real; el resto son textos de
dictado originales leídos por tres voces de Piper con acentos distintos, dos
de ellos también con ruido añadido.

| Audio | Duración | Voz | Contenido |
|---|---|---|---|
| `voz-real-es` | 5,3 s | Persona real (`test_wavs/es.wav` de Parakeet) | "No preguntes qué puede hacer tu país por ti…" |
| `voz-real-es-ruido10db` | 5,3 s | El mismo, con ruido rosa a 10 dB de SNR | |
| `correo-es_ES` | 14,9 s | Piper `es_ES-davefx-medium` (España) | Correo sobre una reunión, 53 palabras |
| `mensaje-es_MX` | 16,3 s | Piper `es_MX-ald-medium` (México) | Mensaje con un nombre y una pregunta, 47 palabras |
| `mensaje-es_MX-ruido10db` | 16,3 s | El mismo, con ruido rosa a 10 dB de SNR | |
| `notas-es_AR` | 12,9 s | Piper `es_AR-daniela-high` (Argentina) | Notas de una llamada, 49 palabras |
| `memo-largo-es_ES` | 83,5 s | Piper `es_ES-davefx-medium` | Memo de proyecto de 270 palabras (prueba el corte en pausas) |

Las voces sintéticas son limpias y regulares, así que favorecen a todos los
modelos: los números absolutos son optimistas y lo útil es el orden. La única
voz real es un audio de 17 palabras, donde una palabra mal es un 5,9 %.

## WER por audio

| Audio | Parakeet v3 | Whisper turbo | Whisper small | Whisper base | Whisper tiny |
|---|---|---|---|---|---|
| voz-real-es | 5,9 % | 5,9 % | 29,4 % | 52,9 % | 35,3 % |
| voz-real-es-ruido10db | 0,0 % | 0,0 % | 17,6 % | 41,2 % | 52,9 % |
| correo-es_ES | 1,9 % | 3,8 % | 5,7 % | 3,8 % | 15,1 % |
| mensaje-es_MX | 0,0 % | 0,0 % | 0,0 % | 10,6 % | 17,0 % |
| mensaje-es_MX-ruido10db | 0,0 % | 0,0 % | 6,4 % | 19,1 % | 31,9 % |
| notas-es_AR | 6,1 % | 6,1 % | 6,1 % | 10,2 % | 18,4 % |
| memo-largo-es_ES | 0,7 % | 1,5 % | 2,2 % | 6,7 % | 12,6 % |

## Tiempo de proceso por audio

| Audio | Parakeet v3 | Whisper turbo | Whisper small | Whisper base | Whisper tiny |
|---|---|---|---|---|---|
| voz-real-es (5,3 s) | 0,27 s | 1,36 s | 1,54 s | 0,47 s | 0,26 s |
| correo-es_ES (14,9 s) | 0,69 s | 4,44 s | 5,75 s | 1,71 s | 0,96 s |
| mensaje-es_MX (16,3 s) | 0,62 s | 4,69 s | 6,98 s | 1,66 s | 0,92 s |
| notas-es_AR (12,9 s) | 0,54 s | 4,51 s | 7,40 s | 1,59 s | 0,80 s |
| memo-largo-es_ES (83,5 s) | 3,53 s | 25,13 s | 30,31 s | 8,77 s | 4,65 s |

## Observaciones

- **Ruido (10 dB de SNR)**: no añadió errores a Parakeet ni a turbo. En el
  mensaje mexicano llevó a Whisper small de 0 a 6,4 %, a base de 10,6 a
  19,1 % y a tiny de 17,0 a 31,9 %. (En el audio real de 17 palabras los
  cambios van en los dos sentidos y son demasiado pequeños para sacar
  conclusiones).
- **Audio largo**: al cortar el memo de 83 s en las pausas, Parakeet mantuvo
  un 0,7 % de error (2 de 270 palabras) y la misma velocidad.
- **Errores compartidos**: todos los modelos escribieron "de mal" en vez de
  "anual" en `notas-es_AR`, y Parakeet y turbo escribieron "fusione" en vez
  de "funcione". La voz sintética argentina pronuncia esas palabras de forma
  poco clara, así que esto dice más del audio que de los modelos.
- **Errores típicos**: Parakeet y turbo fallan una palabra en el audio real
  ("quin" / "quién" en vez de "tú"). Whisper base y tiny inventan palabras y
  pierden los límites entre frases.
- **Memoria**: turbo necesita unos 2,5 GB, demasiado para muchos teléfonos;
  el 1,3 GB de Parakeet cabe en uno de gama media (la fase 3 lo medirá).

## Pendiente de medir

- **Personas reales**: necesitamos grabaciones de voluntarios con distintos
  acentos, micrófonos y salas. Si puedes, comparte alguna (ver CONTRIBUTING).
- **Whisper large-v3 y medium** (descargas de 1 a 1,9 GB): se espera que sean
  más lentos que turbo en CPU sin ser más precisos en español.
- **Backend whisper.cpp**: sus modelos GGML están en Hugging Face, al que el
  equipo del benchmark no puede acceder.
- **Apple Silicon, portátiles con Windows y teléfonos.**

## Cómo reproducirlo

Los comandos están en la [versión en inglés](phase-1.md#reproduce). En
resumen: descarga los modelos con `locuazflow models --download`, genera los
audios con `docs/benchmarks/phase-1/make_clips.py` (necesita Python con
`numpy` y `sherpa-onnx`, y `espeak-ng`), añade el ruido con
`add_noise.py` y ejecuta `locuazflow bench`. El archivo `.txt` con el mismo
nombre que cada WAV es su texto de referencia.
