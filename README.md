# Crustacean

Crustacean is a human-readable, statically typed source language designed to be easy for both beginners and LLMs to write while still lowering cleanly into multiple target languages.

The project now has a working Rust reference compiler, a typed HIR, a formatter, semantic checking, and emitters for the current easy-tier backends.

The main design and implementation documents are:

- `outline.md`: the core source-language spec currently synced through the `v0.2` surface
- `V0_2_SPEC.md`: concrete `v0.2` language specification
- `V0_3_PRE_SPEC.md`: pre-spec that drove the current `v0.3` implementation work
- `LANGUAGE_ROADMAP.md`: planned language evolution beyond the current core
- `ir-response.md`: typed IR and lowering ideas
- `structure.md`: compiler architecture ideas
- `BACKEND_PORTABILITY.md`: backend portability contract for current and future targets

## Current Status

Crustacean is no longer just an MVP sketch. The repository currently includes:

- a Rust workspace compiler centered on `crustc`
- a lexer, recursive-descent parser, formatter, semantic lowering pass, and typed HIR
- source-span-aware diagnostics
- backend emission for `TypeScript`, `JavaScript`, `Python`, `Go`, `C#`, and `Java`
- parser, lowering, backend, formatter, and CLI snapshot tests

The implemented language surface now includes the `v0.2` core plus the planned `v0.3` additions that were important enough to stop doc drift:

- declaration-site generics
- tagged enums with single payload values
- statement-form `match`
- `use ... exposing ...`

## Current CLI Compiler

The repository now includes a working Rust CLI compiler named `crustc`.

Current commands:

- `crustc lex <path>`: print lexer tokens for a `.crs` file
- `crustc parse <path>`: parse source and print the AST
- `crustc check <path>`: parse and type-check a module
- `crustc lower <path>`: lower the AST into typed HIR and print it
- `crustc fmt <path>`: print canonical formatted Crustacean source
- `crustc fmt <path> --write`: rewrite the file in canonical format
- `crustc fmt <path> --check`: fail if the file is not already canonically formatted
- `crustc emit-cs <path>`: emit C# from the typed HIR
- `crustc emit-java <path>`: emit Java from the typed HIR
- `crustc emit-js <path>`: emit JavaScript from the typed HIR
- `crustc emit-py <path>`: emit Python from the typed HIR
- `crustc emit-ts <path>`: emit TypeScript from the typed HIR
- `crustc emit-go <path>`: emit Go from the typed HIR

If you are running from the workspace root during development, the common form is:

```bash
cargo run -p crustc -- <command> <path>
```

Examples:

```bash
cargo run -p crustc -- check examples/hello.crs
cargo run -p crustc -- parse examples/safe_divide.crs
cargo run -p crustc -- lower examples/safe_divide.crs
cargo run -p crustc -- emit-cs examples/collections.crs
cargo run -p crustc -- emit-java examples/collections.crs
cargo run -p crustc -- emit-js examples/collections.crs
cargo run -p crustc -- emit-py examples/collections.crs
cargo run -p crustc -- emit-ts examples/collections.crs
cargo run -p crustc -- emit-go examples/collections.crs
cargo run -p crustc -- fmt examples/hello.crs --check
```

## Current Compiler Pipeline

Today, the compiler supports this pipeline:

1. Load a single `.crs` file.
2. Lex it into tokens with byte-backed source spans.
3. Parse it into an AST with line and span metadata.
4. Lower it into typed HIR with semantic validation.
5. Emit a target backend from HIR or print intermediate structures for debugging.

Diagnostics currently include line and column ranges when the compiler can identify an exact source span.

## Current Language Coverage

The current compiler supports:

- modules and `use` declarations
- import aliasing and `use ... exposing ...`
- record declarations
- enum declarations, including tagged enum variants with zero or one payload value
- type aliases
- function declarations with explicit parameter and return types
- declaration-site generics on functions, records, enums, and aliases
- explicit local types plus inferred local `let`
- `let`, `set`, `if`, `while`, `for each`, `match`, and `return`
- primitive types plus named, generic, `list`, `map`, `optional`, and `result` types
- literals for integers, decimals, booleans, text, lists, and maps
- calls, member access, indexing, unary operators, and binary operators
- record literals
- qualified enum construction
- builtin helpers such as `get`, `length`, `contains`, `append`, `toText`, `isSome`, `isNone`, `valueOr`, `isOk`, and `isError`
- canonical source formatting with `fmt`, `fmt --write`, and `fmt --check`

## Current Backend Coverage

The current easy-tier backends are:

- `TypeScript`
- `JavaScript`
- `Python`
- `Go`
- `C#`
- `Java`

All six backends now emit real code for the current `v0.3` surface, including generic declarations, tagged enums, and statement-form `match`.

The best source files to inspect for the supported surface today are:

- `examples/hello.crs`
- `examples/records.crs`
- `examples/safe_divide.crs`
- `examples/status.crs`
- `examples/collections.crs`
- `examples/v0_2.crs`
- `examples/v0_3.crs`

## Immediate Scope

Use `README.md` for the current project summary.

Use `ROADMAP.md` as the implementation sequence.

Use `BACKEND_PORTABILITY.md` as the contract for backend-facing semantic decisions.

Use `LANGUAGE_ROADMAP.md` plus the version spec documents to understand where the language should grow next.

Use `CONTRIBUTING.md` for contributor workflow, validation steps, and contribution expectations.

## Suggested Near-Term Repo Shape

Once you are ready to scaffold code, a simple starting layout would be:

```text
crustacean/
├── README.md
├── MVP_DECISIONS.md
├── ROADMAP.md
├── outline.md
├── ir-response.md
├── structure.md
├── examples/
└── crates/
```

Where:

- `examples/` holds canonical `.crs` programs used for tests
- `crates/` holds the Rust workspace crates for the reference compiler

## Core Product Idea

The best version of Crustacean is not "English as code."
It is a constrained, canonical language with:

- one obvious syntax for each concept
- explicit types at boundaries
- explicit blocks
- deterministic semantics
- minimal surface area relative to the power it provides

That combination is what will make it easy for LLMs to generate reliably.

## License

This repository is dual-licensed under:

- `MIT`
- `Apache-2.0`

You may use this project under either license, at your option.

The canonical license texts live in:

- `LICENSE-MIT`
- `LICENSE-APACHE`

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in Crustacean is dual-licensed as `MIT OR Apache-2.0`.
