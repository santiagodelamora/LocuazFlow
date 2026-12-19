# Privacidad

[Read in English](PRIVACY.md)

LocuazFlow está hecho para que tu voz y tu texto se queden en tu dispositivo.

## Lo que hacen las apps

- Graban audio solo mientras dictas, lo mantienen en memoria y lo descartan
  después de transcribirlo. No se guarda audio en disco salvo que guardes una
  grabación de forma explícita (por ejemplo con `locuazflow record`).
- Ejecutan el modelo de voz en local, en tu CPU o GPU.
- Guardan la configuración en local.
- En escritorio, guardan en local tu historial de dictados y tus notas en la
  pestaña **Notas** (ver abajo).

## Notas e historial de dictados

La app de escritorio guarda el historial de dictados y las notas en local en tu
dispositivo ([ADR 0004](docs/adr/0004-notes.es.md); la integración en móvil
llegará en las fases 3 y 4):

- **Qué se guarda:** texto transcrito, título y etiquetas opcionales, fechas,
  código de idioma, identificador del modelo, duración del audio y si la
  entrada está fijada. **Nunca** registra en qué aplicación se pegó el texto y
  no conserva el audio.
- **Dónde se guarda:** en un único archivo SQLite local, `notes.sqlite`, dentro
  del directorio de datos privado de la app:
  - Windows: `%LOCALAPPDATA%\LocuazFlow\notes.sqlite`
  - macOS: `~/Library/Application Support/LocuazFlow/notes.sqlite`
  - Linux: `$XDG_DATA_HOME/locuazflow/notes.sqlite` (`~/.local/share/locuazflow/notes.sqlite`)
  - Las exportaciones manuales (`.md` o `.txt`) solo se escriben cuando pulsas
    Exportar, en `Documents/LocuazFlow/`.
- **Durante cuánto tiempo se conserva:** el historial automático de dictados
  viene activado por defecto con **30 días de retención** y las entradas
  caducadas se purgan solas. Puedes cambiar el periodo en **Ajustes**
  (Desactivado, 7 días, 30 días o Siempre) o pausarlo temporalmente en la
  pestaña **Notas**. Las notas guardadas se conservan hasta que las borras.
- **Cómo borrarlo:** borra entradas individuales en la pestaña **Notas**, pulsa
  **Borrar historial** en **Ajustes** o elimina directamente `notes.sqlite`.
  SQLite se abre con `secure_delete` activado (y modo de diario `DELETE`) para
  que el texto borrado no quede residual en el archivo.
- **Cifrado en reposo:** depende del cifrado de disco del sistema operativo
  (BitLocker, FileVault, LUKS) hasta que llegue la contraseña opcional en la
  fase 5. Nada sale del dispositivo salvo las exportaciones que hagas tú.

## Lo que las apps nunca hacen

- Enviar audio, texto, datos de uso, reportes de errores o identificadores a
  ningún sitio.
- Buscar actualizaciones, cargar configuración remota o mostrar anuncios.

## La única conexión de red

Descargar un modelo. Solo ocurre cuando tú la inicias, desde la URL que
figura en [`models/catalog.toml`](models/catalog.toml), y el archivo se
comprueba con el SHA-256 de ese catálogo antes de usarlo. También puedes
descargar los modelos por tu cuenta e indicarle a la app dónde están; así las
apps no hacen ninguna conexión.

El código de descarga está detrás de la feature de Cargo `download` de
`locuazflow-models`. Envía un `GET` HTTPS simple con el agente de usuario
`LocuazFlow` y nada más: ni identificadores ni cookies. Usa el almacén de
certificados de tu sistema operativo (en Android, los certificados raíz de
Mozilla incluidos en la app) y respeta la variable de entorno
`HTTPS_PROXY`. Una compilación sin esa feature (por ejemplo
`cargo build -p locuazflow-cli --no-default-features --features sherpa`)
no contiene ningún código de red.

## Cómo comprobarlo

- Lee el código: el código de red solo puede estar en
  `crates/locuazflow-models`.
- La CI ejecuta `cargo deny`, que rechaza crates conocidos de telemetría y de
  reporte de errores (ver `deny.toml`).
- Ejecuta la app con la red bloqueada (por ejemplo con `unshare -n` en Linux,
  o con Little Snitch o una regla de cortafuegos en otros sistemas) y
  confirma que el dictado sigue funcionando.
- En Android, la variante de compilación sin conexión se publicará sin el
  permiso `INTERNET`.

Si encuentras algo que contradiga este documento, repórtalo como problema de
seguridad (ver [SECURITY.es.md](SECURITY.es.md)).
