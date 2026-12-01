# AGENTS.md

Guidelines for AI coding agents working on or using `lidctl`.

## Project Constraints

- **Zero external crate dependencies**: Keep `[dependencies]` in `Cargo.toml` empty. Only use the Rust standard library (`std`) and macOS system utilities/frameworks (`/usr/sbin/ioreg`, `/usr/bin/pmset`, `/usr/sbin/sysadminctl`, `login.framework` via `dlopen`/`dlsym`).
- **macOS-only**: Target `aarch64-apple-darwin` and `x86_64-apple-darwin`.
- **Machine-readable contracts**: Keep `--json` output fields and `lidctl state` exit codes (`0` = closed, `1` = open, `2` = error) backwards-compatible.
- **Non-interactive safety**: Any privileged `pmset` call must respect `--non-interactive` and `LIDCTL_NON_INTERACTIVE=1` (`sudo -n`).

## Verification Before Committing

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Do not run `lidctl lock`, `lidctl sleep off`, or `lidctl keep-awake` during automated verification unless explicitly requested, as they lock the user's screen or mutate host power settings.

## Releasing

1. Bump `version` in `Cargo.toml` and update `CHANGELOG.md`.
2. Push tag `v<version>` to trigger `.github/workflows/release.yml` (builds macOS universal binary and publishes GitHub Release).
3. `Erchoc/homebrew-tap` picks up the new release via `bump-formulae.yml`.
