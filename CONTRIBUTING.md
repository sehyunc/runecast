# Contributing to Runecast

Thank you for your interest in Runecast. This file gives the commands and the
code standards for a change.

## Requirements

- A Mac with Apple silicon and macOS 13 or later.
- Rust stable (edition 2024) with rustfmt and clippy:
  `rustup component add rustfmt clippy`.
- Python 3.12 or later for the scripts in `scripts/` and `data_generation/`.
- The Apple command line developer tools, which provide `codesign`.

## Build, test and lint

Run these commands from the repository root. CI runs the same commands.

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- --deny warnings
cargo test --workspace
```

Run the launcher from source with a separate data directory, so that a test
run does not touch your installed copy:

```sh
cargo run --release -p rune_launcher -- --hotkey f19 --data-directory /tmp/runecast_dev
```

Build an application bundle (ad hoc signing when no identity is configured):

```sh
python3 scripts/build_application_bundle.py
```

Render the README screenshots offscreen from `docs/screenshot_states/`:

```sh
python3 scripts/render_readme_screenshots.py
```

Every script prints its usage with `--help`.

## Repository layout

| Path | Content |
| --- | --- |
| `launcher_core/` | Functional core: catalog, ranking, calculator, clipboard, emoji, state |
| `rune_launcher/` | The macOS application: the Rune views and the system services |
| `scripts/` | Bundle, disk image, screenshot and launcher switch scripts |
| `data_generation/` | Generators of the emoji and symbol tables from Unicode data |
| `docs/` | README images and the view states that produce them |

## Code standards

- Keep a functional core and an imperative shell. `launcher_core` and
  `rune_launcher/src/model` take values and return values; they do no file,
  process, clock or screen access. Put I/O in `rune_launcher/src/shell` and
  `src/main.rs`. `launcher_core` forbids `unsafe` code.
- Clippy runs with `pedantic` at deny level. Fix a finding; do not add
  `#[allow]` or `#[expect]`.
- Keep each function at 70 lines or fewer and lines at 100 columns or fewer.
- Assert arguments, return values and invariants. Aim for two assertions per
  function. Bound every loop.
- Do not discard errors: no `.unwrap()` outside tests and no `let _ =`. Use
  `.expect("why")` only for an invariant.
- Explain with names, types, assertions and tests rather than comments.
- Tests are deterministic: no wall clock, sleep, randomness, network or user
  input. Pass the clock or the seed in as a value.
- Choose precise, plain names for files, functions and variables.
- Write scripts in Python with the standard library only.
- Do not add a dependency without discussion in an issue first.

## Signing

Builds are signed ad hoc by default. To sign with your own certificate, set
`RUNECAST_SIGNING_IDENTITY` (Apple Development) or
`RUNECAST_DISTRIBUTION_IDENTITY` (Developer ID Application), or write them in a
local `code_signing.toml` at the repository root, which git ignores:

```toml
identity = "Apple Development: NAME (TEAMID)"
distribution_identity = "Developer ID Application: NAME (TEAMID)"
notary_profile = "runecast-notary"
```

`scripts/build_beta_disk_image.py` signs with the Developer ID identity,
notarizes with the notarytool keychain profile (`RUNECAST_NOTARY_PROFILE`, the
`notary_profile` key, or `runecast-notary`), and staples the result. Create the
profile once with `xcrun notarytool store-credentials runecast-notary`.

## Pull requests

- Keep a pull request to one change, with tests for new behavior.
- Make sure the three cargo commands above pass.
- Add a line to `CHANGELOG.md` under an Unreleased heading.

By contributing, you agree that your contribution is licensed under the MIT
License of this repository.
