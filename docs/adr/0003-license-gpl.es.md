# 0003 — Licencia: GPL-3.0-or-later con firma DCO

[Read in English](0003-license-gpl.md)

- Estado: Aceptada
- Fecha: 2026-12-16

## Contexto

La promesa central de LocuazFlow es la privacidad: sin telemetría, nada sale
del dispositivo. Una licencia permisiva (MIT/Apache-2.0) permitiría a
cualquiera distribuir un fork cerrado que añada rastreo. También necesitamos
una forma sencilla de aceptar contribuciones.

## Decisión

- Todo el código se publica bajo **GPL-3.0-or-later**.
- Quienes contribuyen firman sus commits bajo el **Developer Certificate of
  Origin** (`git commit -s`) en lugar de firmar un CLA.
- Las dependencias deben ser compatibles con la GPL; `cargo deny` aplica la
  lista de licencias permitidas de `deny.toml`.
- Los pesos de los modelos no forman parte del repositorio y conservan sus
  propias licencias (MIT para Whisper, CC-BY-4.0 para Parakeet). El catálogo
  de modelos registra la licencia de cada uno y la atribución que exige.

## Consecuencias

- Los forks y redistribuciones deben seguir siendo software libre bajo la
  GPL.
- Las empresas que quieran integrar el núcleo en productos cerrados no
  pueden hacerlo. Si eso llega a ser importante, un ADR futuro podría
  relicenciar crates concretos (por ejemplo el núcleo bajo MPL-2.0), lo que
  requiere el acuerdo de sus contribuidores.
- Tiendas de apps: F-Droid y Google Play aceptan apps GPL. Algunos proyectos
  han considerado históricamente problemáticos para el código GPL los
  términos de la App Store de Apple; lo revisaremos antes de la fase 4.
