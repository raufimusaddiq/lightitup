## What

<!-- What does this change and why? Link the issue: Fixes #123 -->

## How tested

<!-- Commands run, screenshots of the widget if visual -->

## Checklist

- [ ] **Bend first:** Formal model/laws/proofs updated in `specs/<domain>/{model,LAWS,PROOF}.bend` *before* Rust implementation changes, with zero `@unsafe`/`?TODO`/foreign code
- [ ] `bend specs/<domain>/PROOF.bend --verdict` prints `ALL PROOFS CHECK`
- [ ] Rust conformance tests added/updated and `cargo test --workspace` passes
- [ ] `CHANGELOG.md` updated under `## [Unreleased]` (user-visible changes)
