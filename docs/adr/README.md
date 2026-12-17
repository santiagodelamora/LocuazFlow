# Architecture decision records

[Leer en español](README.es.md)

Each file records one decision: the context, what we chose, and what it
costs. To change a decision, add a new ADR that supersedes the old one
instead of rewriting history.

| # | Decision | Status |
|---|---|---|
| [0001](0001-speech-engines.md) | sherpa-onnx (Parakeet v3) as the default engine, whisper.cpp as an option | Accepted |
| [0002](0002-ui-slint.md) | Slint for desktop and mobile UI; native keyboards via UniFFI | Accepted |
| [0003](0003-license-gpl.md) | GPL-3.0-or-later, contributions under DCO | Accepted |
| [0004](0004-notes.md) | Notes: local, searchable dictation history, notes and recordings | Accepted |

Template: copy an existing ADR, give it the next number, and keep it under a
page. You can write a new ADR in English or Spanish; the translation into the
other language can follow in a separate pull request.
