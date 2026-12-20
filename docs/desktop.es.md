# App de escritorio

[Read in English](desktop.md)

La app de escritorio (Windows, macOS y Linux) te permite dictar en cualquier
app: pulsas un atajo global, hablas, lo vuelves a pulsar y el texto aparece
donde está el cursor. La voz se reconoce en tu computadora; no se sube nada.

![Pestaña Dictado](images/desktop-phase1.png)

## Primer uso

1. Abre la pestaña **Modelos** y pulsa **Descargar** junto a un modelo.
   Parakeet TDT 0.6B v3 es el predeterminado y la mejor opción para español
   y otros idiomas europeos; Whisper cubre unos 99 idiomas. La descarga es la
   única conexión de red de LocuazFlow. El archivo se comprueba con el
   SHA-256 de [`models/catalog.toml`](../models/catalog.toml) antes de
   descomprimirlo, y puedes cancelarla cuando quieras.
2. El primer modelo que descargas se selecciona y se carga solo (unos 2 s
   para Parakeet). Usa **Usar** para cambiar de modelo y **Borrar** para
   liberar espacio.

![Pestaña Modelos](images/desktop-phase1-models.png)

Los modelos se guardan en:

| Sistema | Carpeta                                           |
|---------|---------------------------------------------------|
| Linux   | `~/.local/share/locuazflow/models`                |
| macOS   | `~/Library/Application Support/LocuazFlow/models` |
| Windows | `%LOCALAPPDATA%\LocuazFlow\models`                |

Define `LOCUAZFLOW_MODELS_DIR` para usar otra carpeta. Los modelos que
descomprimas tú mismo también sirven si la carpeta tiene el nombre del
catálogo.

## Dictar

- **Atajo global** (por defecto `Ctrl+Alt+Espacio`, `Opción+Espacio` en
  macOS): funciona desde cualquier app sin cambiar de ventana. Un tono corto
  marca el inicio y el final de la grabación.
- **Alternar** (por defecto): pulsa una vez para empezar y otra para
  terminar. **Mantener pulsado**: graba mientras mantienes el atajo. Se
  cambia en **Ajustes → Modo**.
- Al terminar, el audio se recorta, se corta en las pausas en trozos de
  hasta 20 s y se transcribe. Después el texto se **pega** en la app activa y
  tu portapapeles anterior se restaura medio segundo después. Alternativas en
  **Ajustes → Al terminar**: escribir el texto tecla a tecla (no toca el
  portapapeles, es más lento) o solo copiarlo.
- El botón **Dictar** de la ventana también graba, pero el texto se queda en
  la ventana (usa **Copiar texto**), porque la ventana tiene el foco.
- **Comandos de voz** (se desactivan en **Ajustes**): saltos de línea y
  párrafo ("nueva línea", "punto y aparte", "nuevo párrafo", "new line",
  "new paragraph"), puntuación ("punto y seguido", "punto final", "dos
  puntos", "punto y coma", "abrir/cerrar paréntesis", "abrir/cerrar
  comillas", "abrir/cerrar interrogación", "abrir/cerrar exclamación", y sus
  equivalentes en inglés como "semicolon", "question mark", "exclamation
  mark", "open/close parenthesis", "open/close quote") y edición ("borrar
  última palabra" / "delete last word").

Los ajustes se guardan en `settings.toml` dentro de `~/.config/locuazflow`
(Linux), `~/Library/Application Support/LocuazFlow` (macOS) o
`%APPDATA%\LocuazFlow` (Windows).

## Diccionario personal

Corrige nombres propios, siglas o palabras que el modelo suele transcribir
mal en **Ajustes → Diccionario personal**:

- Escribe la frase hablada (por ejemplo `locuaz flow`) y la forma escrita
  (`LocuazFlow`), y pulsa **Añadir** (o Enter).
- Volver a añadir una frase hablada existente actualiza su reemplazo; pulsa
  **Quitar** para eliminar una entrada.
- La búsqueda no distingue mayúsculas, respeta los límites de palabra y
  conserva tus mayúsculas exactas (como `LocuazFlow`, `iPhone` o `API`).
- Las entradas se guardan en local en `settings.toml` junto con el resto de
  ajustes.

## Notas e historial

La pestaña **Notas** guarda un registro local con búsqueda de tus dictados y
te permite escribir notas más largas con tu voz:

- **Historial automático:** activado por defecto con **30 días de
  retención**; las entradas caducadas se purgan solas. Puedes pausarlo
  temporalmente con **Pausar historial automático** en la pestaña **Notas**,
  o cambiar el periodo (**Desactivado**, **7 días**, **30 días**,
  **Siempre**) o pulsar **Borrar historial** en **Ajustes → Notas e
  historial** (borrar el historial conserva tus notas guardadas).
- **Búsqueda y filtros:** búsqueda de texto completo que ignora tildes en
  títulos, etiquetas y cuerpos, con filtros para **Todo**, **Notas** e
  **Historial**.
- **Editar y organizar:** crea una **Nueva nota**, convierte una entrada del
  historial con **Guardar como nota**, añade título y etiquetas, usa
  **Fijar** en las entradas importantes o añade más voz directamente con
  **Dictar aquí**.
- **Exportar y borrar:** copia el texto, exporta cualquier entrada a `.md` o
  `.txt` (en `Documents/LocuazFlow/`) o borra entradas individuales. Todo se
  guarda en local en `notes.sqlite` con `secure_delete` de SQLite activado
  para que el texto borrado no quede residual en disco. Consulta
  [PRIVACY.es.md](../PRIVACY.es.md) para ver los detalles y las rutas
  exactas.

## Notas por plataforma

**macOS.** La primera grabación pide acceso al micrófono. Para pegar en
otras apps hace falta el permiso de **Accesibilidad**: Ajustes del Sistema →
Privacidad y seguridad → Accesibilidad → activa LocuazFlow (o tu terminal, si
lo ejecutas con `cargo run`).

**Windows.** Nada especial. Las apps que se ejecutan como administrador no
aceptan pulsaciones simuladas desde una app normal; si lo necesitas, ejecuta
también LocuazFlow como administrador.

**Linux con X11.** Todo funciona sin configurar nada.

**Linux con Wayland.** Wayland no deja que las apps capturen atajos globales
ni envíen pulsaciones a otras apps. LocuazFlow detecta Wayland y:

- copia el texto al portapapeles en vez de pegarlo (pulsa `Ctrl+V`);
- ofrece `locuazflow-desktop --toggle`, que empieza o termina un dictado en
  la ventana abierta. Asígnalo a una tecla en los ajustes de teclado de tu
  escritorio (GNOME: Configuración → Teclado → Atajos personalizados; KDE:
  Preferencias del sistema → Atajos → Atajos personalizados).

El atajo configurado dentro de LocuazFlow sigue funcionando mientras una app
X11 (XWayland) tiene el foco.

## Una sola instancia

Si vuelves a abrir `locuazflow-desktop` mientras está en marcha, se muestra la
ventana existente en vez de abrir otra (Linux y macOS). Las instancias se
comunican por un socket Unix en `$XDG_RUNTIME_DIR` que solo tu usuario puede
abrir; no interviene la red.

## Limitaciones conocidas

- Todavía no hay icono en la bandeja: cerrar la ventana cierra la app.
- No hay texto en vivo mientras hablas; aparece al terminar.
- El modo de escritura en Linux y el pegado en Wayland dependen de las
  limitaciones anteriores.
