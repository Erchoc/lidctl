# Changelog

All notable changes to this project will be documented in this file.

## [0.1.1] - 2026-12-01

### Added
- `--non-interactive` (`-n`) flag and `LIDCTL_NON_INTERACTIVE=1` environment variable for `sleep`, `keep-awake`, and `restore` (uses `sudo -n` so headless/agent calls fail fast instead of hanging).
- `lidctl sleep status --json` structured JSON output.
- Bilingual documentation (`README.md` in English, `README_CN.md` in Chinese).
- AI / Agent discovery files: `llms.txt`, `AGENTS.md`, and `skills/lidctl/SKILL.md`.
- GitHub Actions CI workflow (`cargo fmt`, `cargo clippy`, `cargo test`).

## [0.1.0] - 2026-12-01

### Added
- Initial release of `lidctl` (zero external crate dependencies, pure Rust std).
- Commands: `status`, `state`, `sleep`, `keep-awake`, `restore`, `lock`, `watch`.
- macOS universal binary (`arm64` + `x86_64`) release workflow and Homebrew formula (`brew install erchoc/tap/lidctl`).
