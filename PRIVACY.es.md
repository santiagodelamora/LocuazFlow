# Privacidad

[Read in English](PRIVACY.md)

LocuazFlow está hecho para que tu voz y tu texto se queden en tu dispositivo.

## Lo que hacen las apps

- Graban audio solo mientras dictas, lo mantienen en memoria y lo descartan
  después de transcribirlo. No se escribe nada en disco salvo que guardes
  una grabación de forma explícita (por ejemplo con `locuazflow record`).
- Ejecutan el modelo de voz en local, en tu CPU o GPU.
- Guardan la configuración en local.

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

(El prototipo de la fase 0 no tiene código de descarga: los modelos se
descargan a mano).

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
