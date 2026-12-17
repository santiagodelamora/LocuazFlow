# Contributing to LocuazFlow

[Leer en español](CONTRIBUTING.es.md)

Thanks for helping! You can write issues, pull requests and reviews in
**English or Spanish** — whichever you are more comfortable with. Nobody has to translate their
message: maintainers reply in the language you wrote in.

Using an AI coding agent? Point it to [AGENTS.md](AGENTS.md) first.

## Ground rules

1. **Nothing leaves the device.** No analytics, crash reporting, update
   pings or remote config. A pull request that adds network access outside
   the user-initiated model download will not be merged.
2. **Logic goes in `crates/`, not in front ends.** Apps should only draw the
   UI and talk to the operating system.
3. **Big decisions get an ADR.** If you want to change an engine, framework or
   licence, open an issue first and propose an ADR in `docs/adr/`.

## Getting started

```sh
git clone https://github.com/santiagodelamora/LocuazFlow
cd LocuazFlow
cargo test --workspace
```

System packages (Linux, Debian/Ubuntu names):

| Needed for | Packages |
|---|---|
| Desktop app (Slint) | `libfontconfig1-dev libxkbcommon-dev libasound2-dev` |
| Microphone (`--features mic`) | `libasound2-dev` |
| whisper.cpp backend (`--features whisper-cpp`) | `cmake`, a C++ compiler |

The `sherpa` backend downloads sherpa-onnx's prebuilt static libraries
from GitHub the first time it builds. Behind a TLS-intercepting proxy or
offline, download `sherpa-onnx-v<version>-<platform>-static-lib.tar.bz2`
from the [sherpa-onnx releases](https://github.com/k2-fsa/sherpa-onnx/releases)
and set `SHERPA_ONNX_ARCHIVE_DIR` to its folder.

Models are never committed. Download them as shown in the README and keep
them outside the repository (or under `models/downloaded/`, which is
ignored).

## Working on the UI

The desktop UI is written in Slint (`apps/desktop/ui/*.slint`). Install the
[Slint extension for VS Code](https://marketplace.visualstudio.com/items?itemName=Slint.slint)
for live preview while you edit. User-visible strings use `@tr("...")` so
they can be translated later.

## Branches

| Branch | What it holds |
|---|---|
| `stable` | Default branch. Only stable, working releases. Changes reach it by merging `develop` when a release is ready. |
| `develop` | Integration branch for ongoing work. Every feature branch starts here. |
| `feat/…`, `fix/…`, `docs/…` | One branch per feature or fix, created from `develop`. |

```sh
git switch develop
git pull
git switch -c feat/short-description
# ...commit...
git push -u origin feat/short-description
```

Open the pull request against **`develop`**, never directly against
`stable`. Pull requests into `stable` are only for releases (from
`develop`) or urgent fixes to a published release.

## Before you open a pull request

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

- Keep pull requests focused: one change, with tests where it makes sense.
- Use [Conventional Commits](https://www.conventionalcommits.org/) for
  commit titles (`feat:`, `fix:`, `docs:`, `refactor:`, `test:`, `ci:`).
- **Sign off every commit** (Developer Certificate of Origin): `git commit -s`.
  This adds `Signed-off-by: Your Name <you@example.com>` and certifies that
  you have the right to submit the change under the project's licence. See
  <https://developercertificate.org/>.

## Documentation in two languages

Every document has an English version (`NAME.md`) and a Spanish one
(`NAME.es.md`), linked to each other at the top. If you change one, try to
update the other too. If you can't, say so in the pull request and someone
else will translate it; it is not a reason to reject it. If the two versions
disagree, the English one is the reference.

## Proposing a new model

Open an issue with the **Model / Modelo** template. Include the download URL, its
SHA-256, the licence of the weights, supported languages and, if you can,
the output of `locuazflow bench` on a Spanish and an English clip.

## Good first issues

Look for the `good first issue` and `help wanted` labels. If something is
unclear, ask in the issue — that is a contribution too.
