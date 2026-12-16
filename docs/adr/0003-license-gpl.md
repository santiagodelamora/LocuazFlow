# 0003 — Licence: GPL-3.0-or-later with DCO sign-off

[Leer en español](0003-license-gpl.es.md)

- Status: Accepted
- Date: 2026-12-16

## Context

LocuazFlow's core promise is privacy: no telemetry, nothing leaves the
device. A permissive licence (MIT/Apache-2.0) would let anyone ship a closed
fork that adds tracking. We also need a simple way to accept contributions.

## Decision

- All code is licensed **GPL-3.0-or-later**.
- Contributors sign off commits under the **Developer Certificate of Origin**
  (`git commit -s`) instead of signing a CLA.
- Dependencies must be GPL-compatible; `cargo deny` enforces the allow-list
  in `deny.toml`.
- Model weights are not part of the repository and keep their own licences
  (MIT for Whisper, CC-BY-4.0 for Parakeet). The model catalog records each
  licence and required attribution.

## Consequences

- Forks and redistributions must stay open source under the GPL.
- Companies that want to embed the core in closed products cannot. If that
  becomes important, a future ADR could relicense specific crates (for
  example the core under MPL-2.0), which requires agreement from their
  contributors.
- App stores: GPL apps are accepted on F-Droid and Google Play. The Apple App
  Store's terms have historically been considered problematic for GPL code by
  some projects; we will review this before phase 4.
