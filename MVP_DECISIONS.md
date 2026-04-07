# Crustacean MVP Decisions

This file turns the current design docs into a practical implementation boundary.

## Purpose

The goal of the MVP is not to prove every future feature.
The goal is to prove that Crustacean can be:

- easy to read
- easy for LLMs to generate
- easy to parse
- compilable into a real target language without semantic surprises

## Locked Source-Language Scope For `v0.1`

Implement these features first:

- one module per file
- `use` declarations
- record declarations
- enum declarations
- function declarations
- explicit parameter and return types
- `let` and `set`
- `if`, `while`, `for each`, `return`
- literals, calls, member access
- record construction with `type with`
- list literals
- map literals
- `optional T`, `some`, `none`
- `result of T or E`, `ok`, `error`

## Explicitly Deferred

Do not implement these in the first compiler milestone:

- methods
- unions
- `match`
- generics
- type aliases
- classes and inheritance
- interfaces or traits
- exceptions
- async or concurrency
- lambdas

These features are good `v0.2+` material, but they will slow down the first executable compiler too much.

## Clarifying Decisions

### 1. Authority of the Source Spec

For `v0.1`, `outline.md` is the source-language authority.

The other docs are supportive design material, not the source of truth for what the parser accepts.

### 2. Compiler Implementation Language

Build the first reference compiler in Rust.

Reason:

- the project is explicitly compiler-oriented
- strong typed modeling is useful for AST, HIR, and diagnostics
- Rust still works well if the first milestone is kept intentionally small

### 3. IR Boundary

The first compiler should still have a typed HIR, but that HIR only needs to represent `v0.1` features.

It is fine if the HIR data model is designed so that unions, methods, and generics can be added later.
It is not fine for those future features to block the first parser and checker.

### 4. Module Rule

Use a simple convention immediately:

- file path without extension maps to module path
- `examples/math/add.crs` -> `examples.math.add`
- one source file defines one module

This keeps module naming deterministic across backends.

### 5. Import Rule

For the first milestone, support `use some.module` syntax in the parser, but keep semantic resolution conservative:

- same-project module resolution only
- no selective imports yet
- no alias imports yet

### 6. Indexing Rule

The docs currently leave indexing failure behavior undefined.
That is too loose for a portable MVP.

Recommendation:

- keep indexing syntax in the grammar if you want
- do not rely on indexing in canonical examples or first backend tests
- prefer explicit helper functions later once failure semantics are defined

In other words, indexing can exist in the surface language before it becomes part of the trusted portability story.

### 7. Record Literal Rule

Canonical record construction should require newline-separated fields for the formatter and parser.

Use:

```text
user with
    id = 1
    name = "Ada"
    active = true
```

Do not treat inline whitespace-only separation as canonical.

### 8. Standard Library Rule

Keep the initial built-ins very small and explicit.

For the first compiler milestone, treat these as intrinsics:

- `length`
- `append`
- `contains`
- `toText`

Do not invent a large standard library until the core semantics are stable.

## First Executable Success Criteria

The project is "started" once the reference compiler can:

1. parse a single `.crs` file
2. build an AST for records, enums, and functions
3. type-check locals and return paths
4. lower to a typed HIR
5. emit a first backend for at least two examples

That milestone is much more valuable than sketching all future features at once.
