# 0004 — Notas: un notetaker local para las transcripciones

[Read in English](0004-notes.md)

- Estado: Aceptada
- Fecha: 2026-12-17

## Contexto

Hoy un dictado se pega en otra app y se olvida: si cae en la ventana
equivocada, o quieres el texto otra vez mañana, ya no está. Además queremos
que LocuazFlow sirva por sí solo para tomar notas por voz: ideas, notas
largas y grabaciones como reuniones o clases. La app móvil ya estaba pensada
como app de notas por voz (fase 3), así que la misma función debe servir en
escritorio y en móvil.

## Decisión

Añadir una sección de **Notas** a las apps de escritorio y móvil, respaldada
por un crate nuevo, `locuazflow-notes`, compartido por ambas. No tiene
interfaz ni acceso a red, como el resto del núcleo.

Guarda tres tipos de entradas:

| Tipo | Se crea | Se conserva |
|---|---|---|
| Historial de dictados | Cada dictado con el atajo o el teclado, automáticamente | Hasta que vence el periodo de retención (ajuste: desactivado, 7 días, 30 días, siempre; activado por defecto con 30 días) |
| Nota | Dictando dentro de Notas, o convirtiendo una entrada del historial | Hasta que la borras |
| Grabación | Una sesión larga (reunión, clase) dividida en segmentos con marca de tiempo | Hasta que la borras |

Qué se puede hacer con ellas:

- **Buscar** en todo el texto al instante, sin importar tildes ni mayúsculas
  ("canción" encuentra "cancion").
- **Editar** una nota, ponerle título y etiquetas, fijarla y seguir dictando
  en ella (el texto nuevo se inserta donde está el cursor).
- **Copiar, compartir o exportar** a Markdown (con fecha, idioma y modelo en
  el encabezado) o texto plano; las grabaciones también se exportan como
  subtítulos SRT/VTT.
- **Pausar el historial** un momento, o desactivarlo del todo.

Almacenamiento (elegido por el mantenedor el 2026-12-17): un archivo
SQLite, `notes.sqlite`, en el directorio de datos privado de la app,
mediante `rusqlite` con SQLite incluido (MIT; SQLite es de dominio público).
La búsqueda de texto completo usa FTS5 de SQLite con el tokenizador
`unicode61 remove_diacritics 2`. El esquema tiene migraciones numeradas
dentro del binario. `secure_delete` está activado, para que las notas
borradas no queden en el archivo.

Cada entrada guarda: id, tipo, título, texto, fechas de creación y
modificación, idioma, id del modelo, duración del audio, etiquetas, si está
fijada y, en las grabaciones, los segmentos (inicio, fin, texto). **No**
guarda en qué app se pegó el texto.

El audio no se conserva por defecto. Una grabación puede optar por guardarlo,
para volver a transcribirla más adelante con un modelo mejor.

## Fases

- **Fase 2 (escritorio 1.0):** el crate, el historial de dictados, las notas,
  la búsqueda, la edición, la exportación a Markdown y texto, y una pestaña
  Notas en la app de escritorio.
- **Fases 3 y 4 (Android, iOS):** Notas pasa a ser la pantalla principal de
  la app móvil; se exporta con el menú de compartir del sistema. Los dictados
  del teclado también se guardan en el historial.
- **Fase 5 (extras):** grabaciones largas con segmentos en vivo y exportación
  SRT/VTT, conservar el audio para volver a transcribir, contraseña opcional
  (por ejemplo SQLCipher; se decidió esperar a esta fase), resúmenes opcionales con un LLM local e
  investigación sobre quién habla (diarización).

## Fuera de alcance

- Sincronización en la nube y cuentas. Puedes exportar las notas o, más
  adelante, exportarlas a una carpeta que sincronices tú (por ejemplo con
  Syncthing).
- Importar notas de otras apps.

## Consecuencias

- Las apps pasan a escribir texto del usuario en disco. PRIVACY.md debe
  explicar qué se guarda, dónde y cómo borrarlo antes de publicar la función.
- El cifrado en reposo depende del sistema operativo (BitLocker, FileVault,
  LUKS, cifrado por archivos de Android, Data Protection de iOS) hasta que
  llegue la contraseña opcional.
- `rusqlite` con SQLite incluido compila código C y añade cerca de 1 MB a cada
  binario. Compila para Android e iOS, y sus licencias ya están permitidas en
  `deny.toml`.
- Los cambios de esquema necesitan migraciones y pruebas, porque los datos
  del usuario deben sobrevivir a cada actualización.
