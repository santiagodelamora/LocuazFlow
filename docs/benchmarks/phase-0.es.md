# Benchmark de la fase 0 — Español en CPU

[Read in English](phase-0.md)

**Resultado: se cumple la meta de la fase 0.** Todos los modelos
transcribieron español más rápido que en tiempo real en una CPU de 4 núcleos
sin GPU. Parakeet TDT 0.6B v3 fue a la vez el más rápido (unas 16 veces más
rápido que tiempo real) y el más preciso, así que es el modelo por defecto.

- Fecha: 2026-12-16
- Máquina: Intel Xeon @ 2,10 GHz, 4 núcleos, 15 GB de RAM, Linux, sin GPU
- Compilación: `cargo build --release`, sherpa-onnx 2.0.4 (proveedor CPU),
  4 hilos
- Comando: `locuazflow bench --models-dir <modelos> --language es --threads 4 es.wav dictado-es-mx.wav`

## Clips

| Clip | Duración | Origen | Texto de referencia |
|---|---|---|---|
| `es.wav` | 5,3 s | `test_wavs/es.wav` incluido en el paquete sherpa-onnx de Parakeet v3 (voz real) | "No preguntes qué puede hacer tu país por ti, pregunta qué puedes hacer tú por tu país." |
| `dictado-es-mx.wav` | 23,2 s | Sintetizado en local con la voz de Piper `es_MX-claude-high` (TTS de sherpa-onnx + fonemas de espeak-ng) | Un correo de trabajo de 69 palabras: "Hola, esta es una prueba del dictado por voz. Quiero escribir un correo…" |

El clip sintético es TTS limpio de un solo hablante, así que favorece a todos
los modelos; sirve para medir velocidad y detectar errores graves, no para la
precisión absoluta. La fase 1 debería añadir grabaciones reales de
voluntarios.

## Resultados

RTF = tiempo de procesamiento ÷ duración del audio (menor es mejor; por
debajo de 1,0 es más rápido que tiempo real). WER = tasa de error de palabras
frente a la referencia, tras pasar a minúsculas y quitar la puntuación. El
tiempo de carga del modelo se mide una vez por modelo; antes de las
ejecuciones cronometradas hay una de calentamiento.

| Modelo | Descarga | Carga | Clip | Procesamiento | RTF | WER |
|---|---|---|---|---|---|---|
| Parakeet TDT 0.6B v3 INT8 | 466 MB | 2,2 s | es.wav | 0,35 s | 0,065 | 5,9 % (1 palabra) |
| Parakeet TDT 0.6B v3 INT8 | 466 MB | 2,2 s | dictado-es-mx.wav | 1,38 s | 0,059 | 1,4 % |
| Whisper base (ONNX) | 198 MB | 0,6 s | es.wav | 0,64 s | 0,121 | 52,9 % |
| Whisper base (ONNX) | 198 MB | 0,6 s | dictado-es-mx.wav | 3,00 s | 0,129 | 7,2 % |
| Whisper small (ONNX) | 610 MB | 1,7 s | es.wav | 1,98 s | 0,372 | 29,4 % |
| Whisper small (ONNX) | 610 MB | 1,7 s | dictado-es-mx.wav | 10,30 s | 0,443 | 4,3 % |

El WER de `es.wav` se calcula sobre solo 17 palabras, así que una palabra
equivocada es un 5,9 %.

## Transcripciones

<details>
<summary>Salida sin procesar de los modelos</summary>

| Modelo | Clip | Salida |
|---|---|---|
| Parakeet v3 | es.wav | No preguntes qué puede hacer tu país por ti, pregunta qué puedes hacer quin por tu país. |
| Whisper base | es.wav | No preguntes que puedes hacer tu país por ti, de vuelta que puedes hacer que un corto pás. |
| Whisper small | es.wav | No preguntes que puede hacer tu país por ti. Te pregunta que puedes hacer que importe tu país. |
| Parakeet v3 | dictado-es-mx.wav | Hola esta es una prueba del dictado por vos. Quiero escribir un correo para el equipo de trabajo. Mañana a las 9 de la mañana tenemos la reunión de planeación en la sala principal. Por favor traigan sus avances y las dudas que tengan sobre el proyecto. Si alguien no puede asistir avísenme antes del mediodía para cambiar la fecha. Gracias a todos por su esfuerzo durante esta semana. |
| Whisper base | dictado-es-mx.wav | Hola a esta es una prueba del dictado por vos. Quiero escribir un correo para el equipo de trabajo, mañana a las 9 de la mañana tenemos la reunión de planación en la sala principal. Por favor traigan sus avances y las dudas que tengan sobre el proyecto. Si alguien no puede asistir a vicemerantes del mediodía para cambiar la fecha, gracias a todos por su esfuerzo durante esta semana. |
| Whisper small | dictado-es-mx.wav | Hola, esta es una prueba del dictado por vos. Quiero escribir un correo para el equipo de trabajo. Mañana a las 9 de la mañana tenemos la reunión de planeación en la sala principal. Por favor traigan sus avances y las dudas que tengan sobre el proyecto. Si alguien no puede asistir a bíceme antes del mediodía para cambiar la fecha. Gracias a todos por su esfuerzo durante esta semana. |

</details>

## Pendiente de medir

- **Backend whisper.cpp**: compila y está conectado a la CLI, pero los
  archivos de modelo GGML están alojados en Hugging Face, al que la máquina
  del benchmark no podía acceder. Ejecuta `locuazflow bench` con un archivo
  `ggml-*.bin` en la carpeta de modelos para añadirlo.
- **Teléfonos y Apple Silicon**: la fase 1 debería repetir esto en un
  teléfono Android de gama media y en una Mac con chip M.
- **Grabaciones largas**: la ficha de modelo de Parakeet recomienda cortar en
  los silencios en fragmentos de 15–20 s; la segmentación con VAD es trabajo
  de la fase 1.
