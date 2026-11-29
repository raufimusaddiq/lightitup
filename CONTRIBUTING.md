# Contributing to LightItUp

Thanks for helping! Bug reports, widget examples, and engine fixes are all welcome.

## Before you start

- For anything bigger than a small fix, open an issue first so we can agree on the approach.
- The engine is a **blank canvas**: no aesthetic presets or built-in themes. Agents choose the look.
- Native only: rendering stays in Rust (Direct2D / wgpu), no WebView or JS 3D libraries as shortcuts.

## Development

Requirements: Windows 10/11 (`x86_64-pc-windows-msvc`), [Rust](https://rustup.rs/) stable, Visual Studio
Build Tools / Windows SDK.

```powershell
cargo test --workspace
cargo build --release -p lightitup-cli
```

## Pull requests

1. Fork and branch from `main` (`main` is protected; all changes land through PRs).
2. Keep the change focused and add a test for new logic.
3. Make sure `cargo test --workspace` passes.
4. Use [Conventional Commits](https://www.conventionalcommits.org/) (`feat:`, `fix:`, `docs:`, `chore:` …).
5. User-visible changes get a line under `## [Unreleased]` in `CHANGELOG.md`.

By contributing you agree your work is licensed under the [MIT License](LICENSE) and that you follow
the [Code of Conduct](CODE_OF_CONDUCT.md).
