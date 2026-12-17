# Privacidad

[Read in English](PRIVACY.md)

LocuazFlow está hecho para que tu voz y tu texto se queden en tu dispositivo.

## Lo que hacen las apps

- Graban audio solo mientras dictas, lo mantienen en memoria y lo descartan
  después de transcribirlo. No se escribe nada en disco salvo que guardes
  una grabación de forma explícita (por ejemplo con `locuazflow record`).
- Ejecutan el modelo de voz en local, en tu CPU o GPU.
- Guardan la configuración en local.

## Previsto: Notas

La sección de Notas prevista ([ADR 0004](docs/adr/0004-notes.es.md)) será la
primera función que guarde tu texto en disco: un historial de dictados, tus
notas y grabaciones, en un archivo dentro del directorio de datos privado de
la app. Antes de publicarla, este documento dirá exactamente qué se guarda,
durante cuánto tiempo y cómo borrarlo. El plan ya se compromete a: un
historial activado por defecto que puedes pausar o desactivar, un periodo de
retención que eliges tú (30 días por defecto), no registrar en qué app se pegó el texto, no conservar audio salvo que
lo pidas, y que ninguna copia salga del dispositivo salvo las exportaciones
que hagas tú.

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
