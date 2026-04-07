# Contributing

This document is a short practical guide for contributing to Crustacean.

## Development Setup

Crustacean is a Rust workspace. From the repository root, the main development commands are:

```bash
cargo check
cargo test
cargo run -p crustc -- check examples/hello.crs
cargo run -p crustc -- emit-ts examples/v0_3.crs
cargo run -p crustc -- fmt examples/v0_3.crs --check
```

## Before Sending Changes

Please run these checks from the workspace root:

```bash
cargo check
cargo test
```

If you changed example source formatting or formatter behavior, also run:

```bash
cargo run -p crustc -- fmt <path> --check
```

## Contribution Expectations

Try to keep changes aligned with the current compiler architecture:

- parse into AST first
- lower through typed HIR
- keep semantics portable across backends
- prefer explicit, canonical syntax over clever shortcuts

If you change the language surface, also update the relevant spec and examples:

- `outline.md` for the core source-language description
- `V0_2_SPEC.md` or `V0_3_PRE_SPEC.md` when the change belongs to those versioned features
- `LANGUAGE_ROADMAP.md` if the change affects future direction
- `examples/` with at least one focused example when the feature is user-visible

If you change backend output, update or add the corresponding backend and CLI snapshot tests.

## Style Notes

- Keep the surface language easy for beginners and easy for LLMs to generate reliably.
- Prefer one obvious syntax for each concept.
- Keep types explicit at boundaries even when local inference is allowed.
- Avoid backend-specific semantics leaking into the source language.

## Licensing

This repository is dual-licensed as `MIT OR Apache-2.0`.

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in Crustacean is dual-licensed as `MIT OR Apache-2.0`.
