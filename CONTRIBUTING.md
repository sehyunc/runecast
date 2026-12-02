# Contributing to Runecast

This file gives the requirements, the check command and the code standards for a
change.

## Requirements

- A Mac with Apple silicon and macOS 13 or later.
- Rust from `rustup`. The repository pins the toolchain in `rust-toolchain.toml`,
  and `rustup` installs it with rustfmt and clippy on the first `cargo` command.
- Python 3.12 or later for the scripts in `scripts/` and `data_generation/`.
- The Apple command line developer tools, which provide `codesign`.

## Check a change

Run this command from the repository root. CI runs the same command.

```sh
python3 scripts/check_repository.py
```

The command runs these steps in order and prints PASS or FAIL for each step:

| Step | Check |
| --- | --- |
| `rust-toolchain` | The active `rustc` is the version in `rust-toolchain.toml` |
| `rune-pins` | Each Rune git dependency, `[patch]` entry and locked package uses one rev |
| `rust-comments` | Rust source has no comments and no doc comments |
| `python-syntax` | Every Python file in `scripts/` and `data_generation/` compiles |
| `format` | `cargo fmt --all --check` |
| `lint` | `cargo clippy --workspace --all-targets --locked -- --deny warnings --deny clippy::pedantic --allow clippy::missing_errors_doc --allow clippy::missing_panics_doc` |
| `test` | `cargo test --workspace --locked` |

Run one step with `--step`, for example `python3 scripts/check_repository.py --step test`.

## Run and build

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
| `scripts/` | Check, bundle, disk image, screenshot and launcher switch scripts |
| `data_generation/` | Generators of the emoji and symbol tables from Unicode data |
| `docs/` | README images and the view states that produce them |

## Code standards

- Keep a functional core and an imperative shell. `launcher_core` and
  `rune_launcher/src/model` take values and return values; they do no file,
  process, clock or screen access. Put I/O in `rune_launcher/src/shell` and
  `src/main.rs`. `launcher_core` forbids `unsafe` code.
- Fix a clippy finding; do not add `#[allow]` or `#[expect]`.
- Keep each function at 70 lines or fewer and lines at 100 columns or fewer.
- Assert arguments, return values and invariants. Aim for two assertions per
  function. Bound every loop.
- Do not discard errors: no `.unwrap()` outside tests and no `let _ =`. Use
  `.expect("why")` only for an invariant.
- Explain with names, types, assertions and tests, not with comments.
- Tests are deterministic: no wall clock, sleep, randomness, network or user
  input. Pass the clock or the seed in as a value.
- Choose precise, plain names for files, functions and variables.
- Write scripts in Python with the standard library only.
- Open an issue before you add a dependency.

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

## License of contributions

By contributing, you agree that your contribution is licensed under the MIT
License of this repository.
