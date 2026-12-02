# Contributing to LightItUp

Thanks for helping! Bug reports, widget examples, and engine fixes are all welcome.

## Before you start

- For anything bigger than a small fix, open an issue first so we can agree on the approach.
- The engine is a **blank canvas**: no aesthetic presets or built-in themes. Agents choose the look.
- Native only: rendering stays in Rust (Direct2D / wgpu), no WebView or JS 3D libraries as shortcuts.

## Bend-First Workflow

Every behavioral change, invariant update, or bug fix starts in **Bend 2** (`specs/<domain>/`) before touching Rust code:

1. **Specify & prove in Bend first:** Update or add `specs/<domain>/{model,LAWS,PROOF}.bend` with universally quantified laws (zero `@unsafe`, `?TODO`, or foreign imports) and verify with the Lean-backed kernel:
   ```powershell
   wsl /home/ubuntu/.bend/bin/bend specs/<domain>/PROOF.bend --verdict
   # Must print: ALL PROOFS CHECK
   ```
2. **Implement & prove Rust conformance:** Add or update native Windows Rust conformance tests against the proven laws, fix or implement the Rust code, and run the full workspace suite:
   ```powershell
   cargo test --workspace
   cargo build --release -p lightitup-cli
   ```

CI (`.github/workflows/ci.yml`) and releases (`.github/workflows/release.yml`) enforce this order automatically: `bend-proofs` (`--verdict`) must pass before any Windows Rust build, test, or release job runs.

## Development

Requirements: Windows 10/11 (`x86_64-pc-windows-msvc`), [Rust](https://rustup.rs/) stable, Visual Studio
Build Tools / Windows SDK, and WSL with [Bend 2](https://bend-lang.com/) + Lean `v4.34.0` for `--verdict` proof checking.

## Pull requests

1. Fork and branch from `main` (`main` is protected; all changes land through PRs).
2. Start from `specs/<domain>/` — finish and verify Bend proofs (`ALL PROOFS CHECK`) before changing Rust code.
3. Keep the change focused and include conformance tests matching the proven laws.
4. Make sure both Bend `--verdict` and `cargo test --workspace` pass.
5. Use [Conventional Commits](https://www.conventionalcommits.org/) (`feat:`, `fix:`, `docs:`, `chore:` …).
6. User-visible changes get a line under `## [Unreleased]` in `CHANGELOG.md`.

By contributing you agree your work is licensed under the [MIT License](LICENSE) and that you follow
the [Code of Conduct](CODE_OF_CONDUCT.md).
