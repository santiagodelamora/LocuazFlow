# Cómo contribuir a LocuazFlow

[Read in English](CONTRIBUTING.md)

¡Gracias por ayudar! Puedes escribir issues, pull requests y revisiones en
**español o en inglés**, en el idioma en que te sientas más cómodo. Nadie
tiene que traducir su mensaje: quien mantiene el proyecto responde en el
idioma en que se le escribió.

¿Usas un agente de programación con IA? Indícale que lea primero [AGENTS.es.md](AGENTS.es.md).

## Reglas básicas

1. **Nada sale del dispositivo.** Ni analítica, ni reportes de errores, ni
   comprobaciones de actualizaciones, ni configuración remota. No se fusionará
   un pull request que añada acceso a la red fuera de la descarga de modelos
   iniciada por el usuario.
2. **La lógica va en `crates/`, no en las interfaces.** Las apps solo deben
   dibujar la interfaz y hablar con el sistema operativo.
3. **Las decisiones grandes llevan un ADR.** Si quieres cambiar un motor, un
   framework o la licencia, abre primero un issue y propón un ADR en
   `docs/adr/`.

## Primeros pasos

```sh
git clone https://github.com/santiagodelamora/LocuazFlow
cd LocuazFlow
cargo test --workspace
```

Paquetes del sistema (Linux, nombres de Debian/Ubuntu):

| Necesario para | Paquetes |
|---|---|
| App de escritorio (Slint) | `libfontconfig1-dev libxkbcommon-dev libasound2-dev` |
| Micrófono (`--features mic`) | `libasound2-dev` |
| Backend whisper.cpp (`--features whisper-cpp`) | `cmake`, un compilador de C++ |

El backend `sherpa` descarga de GitHub las bibliotecas estáticas
precompiladas de sherpa-onnx la primera vez que se compila. Si estás detrás
de un proxy que intercepta TLS o sin conexión, descarga
`sherpa-onnx-v<versión>-<plataforma>-static-lib.tar.bz2` desde las
[versiones de sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx/releases)
y apunta `SHERPA_ONNX_ARCHIVE_DIR` a su carpeta.

Los modelos nunca se suben al repositorio. Descárgalos como indica el README
y guárdalos fuera del repositorio (o en `models/downloaded/`, que está
ignorada).

## Trabajar en la interfaz

La interfaz de escritorio está escrita en Slint (`apps/desktop/ui/*.slint`).
Instala la
[extensión de Slint para VS Code](https://marketplace.visualstudio.com/items?itemName=Slint.slint)
para tener vista previa en vivo mientras editas. Los textos visibles para el
usuario usan `@tr("...")` para poder traducirlos más adelante.

## Ramas

| Rama | Qué contiene |
|---|---|
| `stable` | Rama por defecto. Solo lanzamientos estables y funcionales. Los cambios llegan aquí fusionando `develop` cuando hay un lanzamiento listo. |
| `develop` | Rama de integración del trabajo en curso. Toda rama de característica sale de aquí. |
| `feat/…`, `fix/…`, `docs/…` | Una rama por característica o corrección, creada desde `develop`. |

```sh
git switch develop
git pull
git switch -c feat/descripcion-corta
# ...commits...
git push -u origin feat/descripcion-corta
```

Abre el pull request contra **`develop`**, nunca directamente contra
`stable`. Los pull requests hacia `stable` son solo para lanzamientos (desde
`develop`) o correcciones urgentes de una versión publicada.

## Antes de abrir un pull request

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

- Mantén los pull requests enfocados: un cambio, con pruebas cuando tenga
  sentido.
- Usa [Conventional Commits](https://www.conventionalcommits.org/es/) para los
  títulos de los commits (`feat:`, `fix:`, `docs:`, `refactor:`, `test:`,
  `ci:`). Los prefijos se quedan en inglés; el resto del título puede ir en
  español o en inglés.
- **Firma cada commit** (Developer Certificate of Origin): `git commit -s`.
  Esto añade `Signed-off-by: Tu Nombre <tu@ejemplo.com>` y certifica que
  tienes derecho a enviar el cambio bajo la licencia del proyecto. Consulta
  <https://developercertificate.org/>.

## Documentación en dos idiomas

Cada documento tiene una versión en inglés (`NOMBRE.md`) y otra en español
(`NOMBRE.es.md`), enlazadas entre sí en la primera línea. Si cambias una,
intenta actualizar también la otra. Si no puedes, dilo en el pull request y
alguien más se encarga de la traducción; no es motivo para rechazarlo. Si
las dos versiones no coinciden, la inglesa es la de referencia.

## Proponer un modelo nuevo

Abre un issue con la plantilla **Model / Modelo**. Incluye la URL de
descarga, su SHA-256, la licencia de los pesos, los idiomas que admite y, si
puedes, el resultado de `locuazflow bench` con un audio en español y otro en
inglés.

## Buenos primeros issues

Busca las etiquetas `good first issue` y `help wanted`. Si algo no está
claro, pregunta en el issue: eso también es una contribución.
