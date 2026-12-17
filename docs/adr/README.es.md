# Registros de decisiones de arquitectura (ADR)

[Read in English](README.md)

Cada archivo registra una decisión: el contexto, qué elegimos y qué cuesta.
Para cambiar una decisión, añade un ADR nuevo que reemplace al anterior en
lugar de reescribir la historia.

| # | Decisión | Estado |
|---|---|---|
| [0001](0001-speech-engines.es.md) | sherpa-onnx (Parakeet v3) como motor por defecto, whisper.cpp como opción | Aceptada |
| [0002](0002-ui-slint.es.md) | Slint para la interfaz de escritorio y móvil; teclados nativos vía UniFFI | Aceptada |
| [0003](0003-license-gpl.es.md) | GPL-3.0-or-later, contribuciones bajo DCO | Aceptada |
| [0004](0004-notes.es.md) | Notas: historial de dictados, notas y grabaciones, locales y con búsqueda | Propuesta |

Plantilla: copia un ADR existente, dale el siguiente número y mantenlo por
debajo de una página. Puedes escribir el ADR nuevo en español o en inglés;
la traducción al otro idioma puede llegar en otro pull request.
